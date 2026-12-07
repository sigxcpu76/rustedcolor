use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, NativeSerialPort, NativeUdpTransport, RgbColor, RgbController,
    SerialTransport, SettingsManager, UdpTransport, Zone, ZoneType,
};
use tracing::warn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedProtocol {
    KeyboardVisualizer,
    Adalight,
    Tpm2,
    BasicI2c,
}

pub enum LedStripBackend {
    Serial(Box<dyn SerialTransport>),
    Udp {
        transport: Box<dyn UdpTransport>,
        client: String,
        port: String,
    },
    I2c {
        transport: Box<dyn I2cTransport>,
        addr: u8,
    },
}

pub struct LedStripController {
    protocol: LedProtocol,
    backend: LedStripBackend,
    state: ControllerState,
}

impl LedStripController {
    pub fn with_backend(
        name: &str,
        num_leds: u32,
        protocol: LedProtocol,
        backend: LedStripBackend,
    ) -> Self {
        let location = match &backend {
            LedStripBackend::Serial(s) => format!("COM: {}", s.port_name()),
            LedStripBackend::Udp { client, port, .. } => format!("UDP: {client}:{port}"),
            LedStripBackend::I2c { transport, addr } => {
                format!("I2C: {}, Address {}", transport.bus_name(), addr)
            }
        };

        let leds = (0..num_leds)
            .map(|i| Led {
                name: format!("LED Strip, LED {i}"),
                value: i,
            })
            .collect();

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: String::new(),
            description: "Serial LED Strip Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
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
                name: "LED Strip".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: num_leds,
                leds_min: num_leds,
                leds_max: num_leds,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            protocol,
            backend,
            state,
        }
    }

    pub fn build_keyboard_visualizer_packet(colors: &[RgbColor]) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(colors.len() * 3 + 3);
        pkt.push(0xAA);
        for &c in colors {
            pkt.push(c.r());
            pkt.push(c.g());
            pkt.push(c.b());
        }
        let sum: u16 = pkt.iter().map(|&b| b as u16).sum();
        pkt.push((sum >> 8) as u8);
        pkt.push((sum & 0xFF) as u8);
        pkt
    }

    pub fn build_adalight_packet(colors: &[RgbColor]) -> Vec<u8> {
        let count = colors.len() as u16;
        let hi = (count >> 8) as u8;
        let lo = (count & 0xFF) as u8;
        let chk = hi ^ lo ^ 0x55;
        let mut pkt = Vec::with_capacity(colors.len() * 3 + 6);
        pkt.extend_from_slice(&[0x41, 0x64, 0x61, hi, lo, chk]);
        for &c in colors {
            pkt.push(c.r());
            pkt.push(c.g());
            pkt.push(c.b());
        }
        pkt
    }

    pub fn build_tpm2_packet(colors: &[RgbColor]) -> Vec<u8> {
        let payload_len = (colors.len() * 3) as u16;
        let mut pkt = Vec::with_capacity(colors.len() * 3 + 5);
        pkt.push(0xC9);
        pkt.push(0xDA);
        pkt.push((payload_len >> 8) as u8);
        pkt.push((payload_len & 0xFF) as u8);
        for &c in colors {
            pkt.push(c.r());
            pkt.push(c.g());
            pkt.push(c.b());
        }
        pkt.push(0x36);
        pkt
    }
}

impl RgbController for LedStripController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        match self.protocol {
            LedProtocol::KeyboardVisualizer => {
                let pkt = Self::build_keyboard_visualizer_packet(&self.state.colors);
                match &mut self.backend {
                    LedStripBackend::Serial(s) => {
                        s.write(&pkt)?;
                    }
                    LedStripBackend::Udp {
                        transport,
                        client,
                        port,
                    } => {
                        transport.send_to(&format!("{client}:{port}"), &pkt)?;
                    }
                    LedStripBackend::I2c { .. } => {}
                }
            }
            LedProtocol::Adalight => {
                let pkt = Self::build_adalight_packet(&self.state.colors);
                if let LedStripBackend::Serial(s) = &mut self.backend {
                    s.write(&pkt)?;
                }
            }
            LedProtocol::Tpm2 => {
                let pkt = Self::build_tpm2_packet(&self.state.colors);
                if let LedStripBackend::Serial(s) = &mut self.backend {
                    s.write(&pkt)?;
                }
            }
            LedProtocol::BasicI2c => {
                if let LedStripBackend::I2c { transport, addr } = &mut self.backend {
                    let mut buf = [0u8; 30];
                    let mut index = 0usize;
                    let mut offset = 0u8;
                    for &c in &self.state.colors {
                        buf[index] = c.r();
                        buf[index + 1] = c.g();
                        buf[index + 2] = c.b();
                        index += 3;
                        if index >= 30 {
                            transport.write_block_data(*addr, offset, &buf[..30])?;
                            offset = offset.wrapping_add(30);
                            index = 0;
                        }
                    }
                    if index > 0 {
                        transport.write_block_data(*addr, offset, &buf[..index])?;
                    }
                    transport.write_byte(*addr, 0xFF)?;
                }
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_led_strip(
    settings: &SettingsManager,
    i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("LEDStripDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };

    for entry in devices {
        let name = entry
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("LED Strip");
        let port = entry.get("port").and_then(|v| v.as_str()).unwrap_or("");
        let baud = entry.get("baud").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let num_leds = entry.get("num_leds").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let proto_str = entry
            .get("protocol")
            .and_then(|v| v.as_str())
            .unwrap_or("keyboard_visualizer");

        let protocol = match proto_str {
            "keyboard_visualizer" => LedProtocol::KeyboardVisualizer,
            "adalight" => LedProtocol::Adalight,
            "tpm2" => LedProtocol::Tpm2,
            "basic_i2c" => LedProtocol::BasicI2c,
            other => {
                warn!("[LEDStripController] '{}' is not a valid protocol", other);
                break;
            }
        };

        if port.is_empty() || baud == 0 || num_leds == 0 {
            break;
        }

        if let Some(host) = port.strip_prefix("udp:") {
            let remote = format!("{host}:{baud}");
            match NativeUdpTransport::bind("0.0.0.0:0") {
                Ok(sock) => {
                    out.push(Box::new(LedStripController::with_backend(
                        name,
                        num_leds,
                        protocol,
                        LedStripBackend::Udp {
                            transport: Box::new(sock),
                            client: host.to_string(),
                            port: baud.to_string(),
                        },
                    )));
                }
                Err(e) => warn!("LEDStrip UDP failed for {remote}: {e}"),
            }
        } else if protocol == LedProtocol::BasicI2c {
            let addr = baud as u8;
            if addr < 128
                && let Some(bus_info) = i2c_buses.iter().find(|b| b.name == port)
            {
                match LinuxI2cBus::open(bus_info.clone()) {
                    Ok(bus) => {
                        out.push(Box::new(LedStripController::with_backend(
                            name,
                            num_leds,
                            protocol,
                            LedStripBackend::I2c {
                                transport: Box::new(bus),
                                addr,
                            },
                        )));
                    }
                    Err(e) => warn!("LEDStrip I2C failed for {}: {e}", bus_info.dev_path.display()),
                }
            }
        } else {
            match NativeSerialPort::open_baud(port, baud) {
                Ok(sp) => {
                    out.push(Box::new(LedStripController::with_backend(
                        name,
                        num_leds,
                        protocol,
                        LedStripBackend::Serial(Box::new(sp)),
                    )));
                }
                Err(e) => warn!("LEDStrip serial failed for {port}: {e}"),
            }
        }
    }
    out
}
