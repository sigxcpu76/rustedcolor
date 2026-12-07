use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, Led, MatrixMap, Mode, ModeColorMode,
    ModeFlags, NativeUdpTransport, RgbColor, RgbController, SettingsManager, UdpTransport, Zone,
    ZoneType,
};
use tracing::warn;

use super::util::{JsonVal, base64_decode, base64_encode, json_escape};

pub const GOVEE_SCAN_MULTICAST: &str = "239.255.255.250:4001";
pub const GOVEE_SCAN_LISTEN_PORT: u16 = 4002;
pub const GOVEE_CMD_PORT: u16 = 4003;

pub const GOVEE_MODE_STATIC: i32 = 0;
pub const GOVEE_MODE_DIRECT: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoveeZoneLayout {
    Linear,
    Serpentine,
    SplitBars,
}

#[derive(Clone, Copy, Debug)]
pub struct GoveeDeviceInfo {
    pub led_count: u32,
    pub layout: GoveeZoneLayout,
    pub matrix_row_len: u32,
    pub gap_columns: u32,
    pub supports_razer: bool,
}

const GOVEE_DEVICE_TABLE: &[(&str, GoveeDeviceInfo)] = &[
    (
        "H6022",
        GoveeDeviceInfo {
            led_count: 132,
            layout: GoveeZoneLayout::Serpentine,
            matrix_row_len: 12,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
    (
        "H6046",
        GoveeDeviceInfo {
            led_count: 20,
            layout: GoveeZoneLayout::SplitBars,
            matrix_row_len: 0,
            gap_columns: 10,
            supports_razer: true,
        },
    ),
    (
        "H612F",
        GoveeDeviceInfo {
            led_count: 12,
            layout: GoveeZoneLayout::Linear,
            matrix_row_len: 0,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
    (
        "H6159",
        GoveeDeviceInfo {
            led_count: 1,
            layout: GoveeZoneLayout::Linear,
            matrix_row_len: 0,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
    (
        "H619A",
        GoveeDeviceInfo {
            led_count: 20,
            layout: GoveeZoneLayout::Linear,
            matrix_row_len: 0,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
    (
        "H70B1",
        GoveeDeviceInfo {
            led_count: 20,
            layout: GoveeZoneLayout::Linear,
            matrix_row_len: 0,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
    (
        "H607C",
        GoveeDeviceInfo {
            led_count: 174,
            layout: GoveeZoneLayout::Linear,
            matrix_row_len: 0,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
    (
        "H6069",
        GoveeDeviceInfo {
            led_count: 20,
            layout: GoveeZoneLayout::Linear,
            matrix_row_len: 0,
            gap_columns: 0,
            supports_razer: true,
        },
    ),
];

pub fn lookup_govee_device_info(sku: &str) -> GoveeDeviceInfo {
    for &(entry_sku, info) in GOVEE_DEVICE_TABLE {
        if entry_sku == sku {
            return info;
        }
    }
    GoveeDeviceInfo {
        led_count: 1,
        layout: GoveeZoneLayout::Linear,
        matrix_row_len: 1,
        gap_columns: 10,
        supports_razer: false,
    }
}

pub fn xor_checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, &b| acc ^ b)
}

pub struct GoveeController {
    ip_address: String,
    sku: String,
    razer_supported: bool,
    razer_active: bool,
    gradient: bool,
    power_known: bool,
    power_on: bool,
    static_initialized: bool,
    last_static_color: RgbColor,
    last_static_brightness: u32,
    direct_brightness_initialized: bool,
    last_direct_brightness: u32,
    transport: Box<dyn UdpTransport>,
    state: ControllerState,
}

impl GoveeController {
    pub fn with_transport(
        ip: &str,
        transport: Box<dyn UdpTransport>,
        probe_scan: bool,
    ) -> Self {
        let mut sku = String::new();
        let mut module_mac = String::new();
        let mut ble_hw = String::new();
        let mut ble_sw = String::new();
        let mut wifi_hw = String::new();
        let mut wifi_sw = String::new();
        let mut razer_status_supported = false;
        let mut razer_initially_armed = false;
        let mut initial_state: Option<(bool, u32, RgbColor)> = None;

        if probe_scan {
            let _ = transport.join_multicast_v4("239.255.255.250", "0.0.0.0");
            let scan_cmd = Self::format_scan_command();
            let _ = transport.send_to(GOVEE_SCAN_MULTICAST, scan_cmd.as_bytes());
            let _ = transport.send_to(&format!("{ip}:4001"), scan_cmd.as_bytes());

            let status_cmd = Self::format_query_status("status");
            let _ = transport.send_to(&format!("{ip}:{GOVEE_CMD_PORT}"), status_cmd.as_bytes());

            let dev_status_cmd = Self::format_query_status("devStatus");
            let _ = transport.send_to(&format!("{ip}:{GOVEE_CMD_PORT}"), dev_status_cmd.as_bytes());

            let mut buf = [0u8; 1024];
            for _ in 0..4 {
                let Ok((n, src)) = transport.recv_timeout(&mut buf, 100) else {
                    break;
                };
                if n == 0 {
                    continue;
                }
                let src_ip = src
                    .rsplit_once(':')
                    .map(|(h, _)| h)
                    .unwrap_or(&src)
                    .trim_matches(|c| c == '[' || c == ']');
                let raw = std::str::from_utf8(&buf[..n])
                    .unwrap_or("")
                    .trim_end_matches('\0');
                let Some(parsed) = JsonVal::parse(raw) else {
                    continue;
                };
                let Some(msg) = parsed.get("msg") else {
                    continue;
                };
                let cmd = msg.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
                let Some(data) = msg.get("data") else {
                    continue;
                };
                let data_ip = data.get("ip").and_then(|v| v.as_str());
                if src_ip != ip && data_ip != Some(ip) {
                    continue;
                }
                match cmd {
                    "scan" => {
                        if let Some(s) = data.get("sku").and_then(|v| v.as_str()) {
                            sku = s.to_string();
                        }
                        if let Some(s) = data.get("device").and_then(|v| v.as_str()) {
                            module_mac = s.to_string();
                        }
                        if let Some(s) = data.get("bleVersionHard").and_then(|v| v.as_str()) {
                            ble_hw = s.to_string();
                        }
                        if let Some(s) = data.get("bleVersionSoft").and_then(|v| v.as_str()) {
                            ble_sw = s.to_string();
                        }
                        if let Some(s) = data.get("wifiVersionHard").and_then(|v| v.as_str()) {
                            wifi_hw = s.to_string();
                        }
                        if let Some(s) = data.get("wifiVersionSoft").and_then(|v| v.as_str()) {
                            wifi_sw = s.to_string();
                        }
                    }
                    "status" => {
                        if let Some(pt_str) = data.get("pt").and_then(|v| v.as_str())
                            && let Some(pt) = base64_decode(pt_str)
                            && pt.len() == 6
                            && pt[0] == 0xBB
                            && pt[1] == 0x00
                            && pt[2] == 0x01
                            && pt[3] == 0xB2
                            && pt[4] <= 1
                            && xor_checksum(&pt[..5]) == pt[5]
                        {
                            razer_status_supported = true;
                            razer_initially_armed = pt[4] == 1;
                        }
                    }
                    "devStatus" => {
                        if let (Some(on_off), Some(bri), Some(color_obj)) = (
                            data.get("onOff").and_then(|v| v.as_i64()),
                            data.get("brightness").and_then(|v| v.as_i64()),
                            data.get("color"),
                        ) && let (Some(r), Some(g), Some(b)) = (
                            color_obj.get("r").and_then(|v| v.as_i64()),
                            color_obj.get("g").and_then(|v| v.as_i64()),
                            color_obj.get("b").and_then(|v| v.as_i64()),
                        ) && (0..=255).contains(&r)
                            && (0..=255).contains(&g)
                            && (0..=255).contains(&b)
                            && (0..=100).contains(&bri)
                            && (0..=1).contains(&on_off)
                        {
                            initial_state = Some((
                                on_off != 0,
                                bri as u32,
                                RgbColor::from_rgb(r as u8, g as u8, b as u8),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }

        let hw = lookup_govee_device_info(&sku);
        let razer_supported = hw.supports_razer || razer_status_supported;

        let name = if sku.is_empty() {
            "Govee ".to_string()
        } else {
            format!("Govee {sku}")
        };
        let version = format!(
            "BLE Hardware Version: {ble_hw}\r\nBLE Software Version: {ble_sw}\r\nWiFi Hardware Version: {wifi_hw}\r\nWiFi Software Version: {wifi_sw}\r\n"
        );

        let mut static_mode = Mode {
            name: "Static".into(),
            value: GOVEE_MODE_STATIC,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK],
            ..Default::default()
        };
        let mut direct_mode = Mode {
            name: "Direct".into(),
            value: GOVEE_MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        };

        let mut power_known = false;
        let mut power_on = false;
        let mut static_initialized = false;
        let mut last_static_color = RgbColor::BLACK;
        let mut last_static_brightness = 0;

        if let Some((on, bri, col)) = initial_state {
            static_mode.colors[0] = col;
            static_mode.brightness = if on { bri } else { 0 };
            direct_mode.brightness = static_mode.brightness;
            last_static_color = col;
            last_static_brightness = bri;
            static_initialized = on;
            power_known = true;
            power_on = on;
        }

        let (zone, leds) = Self::build_zone_and_leds(hw, razer_supported);

        let mut state = ControllerState {
            name,
            vendor: "Govee".into(),
            description: "Govee Device".into(),
            version,
            serial: module_mac,
            location: format!("IP: {ip}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes: vec![static_mode, direct_mode],
            active_mode: 0,
            zones: vec![zone],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            ip_address: ip.to_string(),
            sku,
            razer_supported,
            razer_active: razer_supported && razer_initially_armed,
            gradient: false,
            power_known,
            power_on,
            static_initialized,
            last_static_color,
            last_static_brightness,
            direct_brightness_initialized: false,
            last_direct_brightness: 0,
            transport,
            state,
        }
    }

    fn build_zone_and_leds(mut hw: GoveeDeviceInfo, razer_supported: bool) -> (Zone, Vec<Led>) {
        if !razer_supported {
            hw.led_count = 1;
            hw.layout = GoveeZoneLayout::Linear;
        } else if hw.layout == GoveeZoneLayout::SplitBars && hw.led_count % 2 != 0 {
            hw.layout = GoveeZoneLayout::Linear;
        }

        let (zone_name, zone_type, matrix_map) = match hw.layout {
            GoveeZoneLayout::Linear => ("Govee Strip".to_string(), ZoneType::Linear, None),
            GoveeZoneLayout::SplitBars => {
                let bar_leds = hw.led_count / 2;
                let width = hw.gap_columns + 2;
                let height = bar_leds;
                let mut map = vec![u32::MAX; (width * height) as usize];
                for y in 0..height {
                    map[(y * width) as usize] = bar_leds + y;
                    map[(y * width + (width - 1)) as usize] = y;
                }
                (
                    "Light Bars".to_string(),
                    ZoneType::Matrix,
                    Some(MatrixMap {
                        height,
                        width,
                        map,
                    }),
                )
            }
            GoveeZoneLayout::Serpentine => {
                let width = hw.matrix_row_len.max(1);
                let height = hw.led_count.div_ceil(width);
                let mut map = vec![u32::MAX; (width * height) as usize];
                for y in 0..height {
                    let led_y = (height - 1) - y;
                    for x in 0..width {
                        let led_x = if (led_y & 1) != 0 {
                            x
                        } else {
                            (width - 1) - x
                        };
                        let led_idx = led_y * width + led_x;
                        if led_idx < hw.led_count {
                            map[(y * width + x) as usize] = led_idx;
                        }
                    }
                }
                (
                    "Govee Matrix".to_string(),
                    ZoneType::Matrix,
                    Some(MatrixMap {
                        height,
                        width,
                        map,
                    }),
                )
            }
        };

        let mut leds = Vec::with_capacity(hw.led_count as usize);
        for led_idx in 0..hw.led_count {
            let lname = if hw.layout == GoveeZoneLayout::SplitBars {
                let bar_leds = hw.led_count / 2;
                if led_idx < bar_leds {
                    format!("Right Bar LED {}", led_idx + 1)
                } else {
                    format!("Left Bar LED {}", led_idx - (bar_leds - 1))
                }
            } else {
                format!("Govee LED {led_idx}")
            };
            leds.push(Led {
                name: lname,
                value: led_idx,
            });
        }

        (
            Zone {
                name: zone_name,
                zone_type,
                start_idx: 0,
                leds_count: hw.led_count,
                leds_min: hw.led_count,
                leds_max: hw.led_count,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            },
            leds,
        )
    }

    pub fn format_scan_command() -> &'static str {
        r#"{"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}"#
    }

    pub fn format_query_status(cmd: &str) -> String {
        format!(r#"{{"msg":{{"cmd":{},"data":{{}}}}}}"#, json_escape(cmd))
    }

    pub fn format_turn_command(enabled: bool) -> String {
        format!(
            r#"{{"msg":{{"cmd":"turn","data":{{"value":{}}}}}}}"#,
            if enabled { 1 } else { 0 }
        )
    }

    pub fn format_brightness_command(brightness: u32) -> String {
        let val = brightness.clamp(1, 100);
        format!(r#"{{"msg":{{"cmd":"brightness","data":{{"value":{val}}}}}}}"#)
    }

    pub fn format_color_command(r: u8, g: u8, b: u8) -> String {
        format!(
            r#"{{"msg":{{"cmd":"colorwc","data":{{"color":{{"r":{r},"g":{g},"b":{b}}},"colorTemInKelvin":0}}}}}}"#
        )
    }

    pub fn encode_razer_data_pt(colors: &[RgbColor], gradient: bool) -> String {
        let count = colors.len().min(255);
        let payload_len = (2 + 3 * count) as u16;
        let mut pkt = Vec::with_capacity(7 + 3 * count);
        pkt.push(0xBB);
        pkt.push(((payload_len >> 8) & 0xFF) as u8);
        pkt.push((payload_len & 0xFF) as u8);
        pkt.push(0xB0);
        pkt.push(if gradient { 0x01 } else { 0x00 });
        pkt.push(count as u8);
        for c in &colors[..count] {
            pkt.push(c.r());
            pkt.push(c.g());
            pkt.push(c.b());
        }
        pkt.push(xor_checksum(&pkt));
        base64_encode(&pkt)
    }

    pub fn format_razer_data_command(colors: &[RgbColor], gradient: bool) -> String {
        let pt = Self::encode_razer_data_pt(colors, gradient);
        format!(
            r#"{{"msg":{{"cmd":"razer","data":{{"pt":{}}}}}}}"#,
            json_escape(&pt)
        )
    }

    pub fn format_razer_enable_command() -> String {
        let pt = base64_encode(&[0xBB, 0x00, 0x01, 0xB1, 0x01, 0x0A]);
        format!(
            r#"{{"msg":{{"cmd":"razer","data":{{"pt":{}}}}}}}"#,
            json_escape(&pt)
        )
    }

    pub fn format_razer_disable_command() -> String {
        let pt = base64_encode(&[0xBB, 0x00, 0x01, 0xB1, 0x00, 0x0B]);
        format!(
            r#"{{"msg":{{"cmd":"razer","data":{{"pt":{}}}}}}}"#,
            json_escape(&pt)
        )
    }

    pub fn sku(&self) -> &str {
        &self.sku
    }

    fn send_cmd(&self, cmd: &str) -> Result<()> {
        let target = format!("{}:{}", self.ip_address, GOVEE_CMD_PORT);
        self.transport.send_to(&target, cmd.as_bytes())?;
        Ok(())
    }

    fn update_power(&mut self, brightness: u32) -> Result<()> {
        let enabled = brightness > 0;
        if !self.power_known || self.power_on != enabled {
            if !enabled && self.razer_active {
                self.send_cmd(&Self::format_razer_disable_command())?;
                self.razer_active = false;
            }
            self.send_cmd(&Self::format_turn_command(enabled))?;
            self.power_known = true;
            self.power_on = enabled;
            if !enabled {
                self.static_initialized = false;
                self.direct_brightness_initialized = false;
            }
        }
        Ok(())
    }

    fn update_static(&mut self, force: bool) -> Result<()> {
        let (color, brightness) = {
            let m = &self.state.modes[self.state.active_mode];
            (
                m.colors.first().copied().unwrap_or_default(),
                m.brightness,
            )
        };
        let mut force = force;
        if self.razer_active {
            self.send_cmd(&Self::format_razer_disable_command())?;
            self.razer_active = false;
            self.power_known = false;
            force = true;
        }
        self.update_power(brightness)?;
        if brightness == 0 {
            return Ok(());
        }
        if force || !self.static_initialized || color != self.last_static_color {
            self.send_cmd(&Self::format_color_command(color.r(), color.g(), color.b()))?;
            self.last_static_color = color;
        }
        if force || !self.static_initialized || brightness != self.last_static_brightness {
            self.send_cmd(&Self::format_brightness_command(brightness))?;
            self.last_static_brightness = brightness;
        }
        self.static_initialized = true;
        Ok(())
    }

    fn update_direct(&mut self) -> Result<()> {
        if self.state.colors.is_empty() {
            return Ok(());
        }
        let brightness = self.state.modes[self.state.active_mode].brightness;
        self.update_power(brightness)?;
        if brightness == 0 {
            return Ok(());
        }
        if self.razer_supported {
            if !self.razer_active {
                self.send_cmd(&Self::format_razer_enable_command())?;
                self.razer_active = true;
            }
            let cmd = Self::format_razer_data_command(&self.state.colors, self.gradient);
            self.send_cmd(&cmd)?;
            if !self.direct_brightness_initialized || brightness != self.last_direct_brightness {
                self.send_cmd(&Self::format_brightness_command(brightness))?;
                self.last_direct_brightness = brightness;
                self.direct_brightness_initialized = true;
            }
        } else {
            if self.razer_active {
                self.send_cmd(&Self::format_razer_disable_command())?;
                self.razer_active = false;
                self.power_known = false;
                self.update_power(brightness)?;
            }
            let c = self.state.colors[0];
            if !self.static_initialized || c != self.last_static_color {
                self.send_cmd(&Self::format_color_command(c.r(), c.g(), c.b()))?;
                self.last_static_color = c;
            }
            if !self.static_initialized || brightness != self.last_static_brightness {
                self.send_cmd(&Self::format_brightness_command(brightness))?;
                self.last_static_brightness = brightness;
            }
            self.static_initialized = true;
        }
        Ok(())
    }
}

impl RgbController for GoveeController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == GOVEE_MODE_STATIC {
            self.update_static(false)
        } else {
            self.update_direct()
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == GOVEE_MODE_STATIC {
            self.update_static(true)
        } else {
            self.direct_brightness_initialized = false;
            self.update_direct()
        }
    }
}

pub fn detect_govee(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("GoveeDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        if let Some(ip) = entry.get("ip").and_then(|v| v.as_str())
            && !ip.is_empty()
        {
            let sock = NativeUdpTransport::bind(&format!("0.0.0.0:{GOVEE_SCAN_LISTEN_PORT}"))
                .or_else(|_| NativeUdpTransport::bind("0.0.0.0:0"));
            match sock {
                Ok(sock) => {
                    let _ = sock.join_multicast_v4("239.255.255.250", "0.0.0.0");
                    out.push(Box::new(GoveeController::with_transport(
                        ip,
                        Box::new(sock),
                        true,
                    )));
                }
                Err(e) => warn!("Govee failed to bind UDP socket for {ip}: {e}"),
            }
        }
    }
    out
}
