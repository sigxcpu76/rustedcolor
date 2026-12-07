use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, Led, Mode, ModeColorMode, ModeFlags,
    NativeTcpTransport, RgbController, SettingsManager, TcpTransport, Zone, ZoneType,
};

use super::util::json_escape;

pub const YEELIGHT_PORT: u16 = 55443;

pub struct EspurnaController {
    client_name: String,
    apikey: String,
    transport: Box<dyn TcpTransport>,
    state: ControllerState,
}

impl EspurnaController {
    pub fn with_transport(
        ip: &str,
        port: &str,
        apikey: &str,
        transport: Box<dyn TcpTransport>,
    ) -> Self {
        let mut state = ControllerState {
            name: "Espurna".into(),
            vendor: String::new(),
            description: "Espurna Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("TCP: {ip}:{port}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "RGB Light".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led {
                name: "RGB Light".into(),
                value: 0,
            }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Self {
            client_name: ip.to_string(),
            apikey: apikey.to_string(),
            transport,
            state,
        }
    }

    pub fn format_request(&self, r: u8, g: u8, b: u8) -> String {
        format!(
            "GET /api/rgb?apikey={}&value=%23{:02X}{:02X}{:02X} HTTP/1.1\r\nHost: {}\r\n\r\n",
            self.apikey, r, g, b, self.client_name
        )
    }
}

impl RgbController for EspurnaController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or_default();
        let req = self.format_request(c.r(), c.g(), c.b());
        self.transport.connect()?;
        self.transport.write(req.as_bytes())?;
        self.transport.close()?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

struct AcceptedTcpStream {
    stream: TcpStream,
}

impl TcpTransport for AcceptedTcpStream {
    fn connect(&mut self) -> Result<()> {
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<usize> {
        Ok(self.stream.write(data)?)
    }

    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize> {
        self.stream
            .set_read_timeout(Some(Duration::from_millis(timeout_ms as u64)))?;
        Ok(self.stream.read(buf)?)
    }

    fn close(&mut self) -> Result<()> {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        Ok(())
    }
}

pub struct YeelightController {
    music_mode: bool,
    host_ip: String,
    music_mode_port: u16,
    transport: Box<dyn TcpTransport>,
    music_transport: Option<Box<dyn TcpTransport>>,
    state: ControllerState,
}

impl YeelightController {
    pub fn with_transport(
        ip: &str,
        host_ip: &str,
        mut music_mode: bool,
        mut transport: Box<dyn TcpTransport>,
        mut music_transport: Option<Box<dyn TcpTransport>>,
        send_init_power: bool,
    ) -> Self {
        let mut music_mode_port = 55444u16;
        if send_init_power {
            let power_cmd = Self::format_set_power();
            if transport.connect().is_ok() {
                let _ = transport.write(power_cmd.as_bytes());
                let _ = transport.close();
            }
            if music_mode && music_transport.is_none() {
                let mut bound_listener: Option<(TcpListener, u16)> = None;
                for port in 55444u16..=65535u16 {
                    if let Ok(listener) = TcpListener::bind(("0.0.0.0", port)) {
                        let _ = listener.set_nonblocking(true);
                        bound_listener = Some((listener, port));
                        music_mode_port = port;
                        break;
                    }
                }
                if let Some((listener, port)) = bound_listener {
                    let music_cmd = Self::format_set_music(
                        if host_ip.is_empty() {
                            "127.0.0.1"
                        } else {
                            host_ip
                        },
                        port,
                    );
                    if transport.connect().is_ok() {
                        let _ = transport.write(music_cmd.as_bytes());
                        let _ = transport.close();
                    }
                    let deadline = Instant::now() + Duration::from_millis(250);
                    while Instant::now() < deadline {
                        match listener.accept() {
                            Ok((stream, _)) => {
                                let _ = stream.set_nonblocking(false);
                                music_transport = Some(Box::new(AcceptedTcpStream { stream }));
                                break;
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                std::thread::sleep(Duration::from_millis(5));
                            }
                            Err(_) => break,
                        }
                    }
                    if music_transport.is_none() {
                        music_mode = false;
                    }
                } else {
                    music_mode = false;
                }
            } else if music_mode {
                let music_cmd = Self::format_set_music(
                    if host_ip.is_empty() {
                        "127.0.0.1"
                    } else {
                        host_ip
                    },
                    music_mode_port,
                );
                if transport.connect().is_ok() {
                    let _ = transport.write(music_cmd.as_bytes());
                    let _ = transport.close();
                }
            }
        }

        let mode_name = if music_mode { "Direct" } else { "Static" };
        let mut state = ControllerState {
            name: "Yeelight".into(),
            vendor: "Yeelight".into(),
            description: "Yeelight Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("IP: {ip}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: mode_name.into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "RGB Light".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led {
                name: "RGB Light".into(),
                value: 0,
            }],
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            music_mode,
            host_ip: host_ip.to_string(),
            music_mode_port,
            transport,
            music_transport,
            state,
        }
    }

    pub fn format_set_power() -> &'static str {
        "{\"id\":1,\"method\":\"set_power\",\"params\":[\"on\",\"sudden\",0,2]}\r\n"
    }

    pub fn format_set_music(host_ip: &str, port: u16) -> String {
        format!(
            "{{\"id\":1,\"method\":\"set_music\",\"params\":[1,{},{}]}}\r\n",
            json_escape(host_ip),
            port
        )
    }

    pub fn format_set_color(red: u8, green: u8, blue: u8) -> String {
        let max_c = red.max(green).max(blue) as f32;
        let bright = (100.0 * (max_c / 255.0)) as u32;
        let rgb = ((red as u32) << 16) | ((green as u32) << 8) | (blue as u32);
        let cf = format!("50,1,{rgb},{bright}");
        format!(
            "{{\"id\":1,\"method\":\"start_cf\",\"params\":[1,1,{}]}}\r\n",
            json_escape(&cf)
        )
    }

    pub fn music_mode_enabled(&self) -> bool {
        self.music_mode
    }

    pub fn host_ip(&self) -> &str {
        &self.host_ip
    }

    pub fn music_mode_port(&self) -> u16 {
        self.music_mode_port
    }
}

impl RgbController for YeelightController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or_default();
        let cmd = Self::format_set_color(c.r(), c.g(), c.b());
        if self.music_mode
            && let Some(ref mut music) = self.music_transport
        {
            music.write(cmd.as_bytes())?;
            return Ok(());
        }
        self.transport.connect()?;
        self.transport.write(cmd.as_bytes())?;
        self.transport.close()?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_espurna(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("EspurnaDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let ip = entry.get("ip").and_then(|v| v.as_str()).unwrap_or("");
        if ip.is_empty() {
            continue;
        }
        let port = match entry.get("port") {
            Some(v) if v.is_string() => v.as_str().unwrap_or("80").to_string(),
            Some(v) if v.is_u64() => v.as_u64().unwrap_or(80).to_string(),
            _ => "80".to_string(),
        };
        let apikey = entry.get("apikey").and_then(|v| v.as_str()).unwrap_or("");
        let transport = NativeTcpTransport::new(format!("{ip}:{port}"));
        out.push(Box::new(EspurnaController::with_transport(
            ip,
            &port,
            apikey,
            Box::new(transport),
        )));
    }
    out
}

pub fn detect_yeelight(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("YeelightDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let ip = entry.get("ip").and_then(|v| v.as_str()).unwrap_or("");
        if ip.is_empty() {
            continue;
        }
        let host_ip = entry
            .get("host_ip")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let music_mode = entry
            .get("music_mode")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let transport = NativeTcpTransport::new(format!("{ip}:{YEELIGHT_PORT}"));
        out.push(Box::new(YeelightController::with_transport(
            ip,
            host_ip,
            music_mode,
            Box::new(transport),
            None,
            true,
        )));
    }
    out
}
