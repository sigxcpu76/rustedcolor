use anyhow::{Result, bail};
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, Led, Mode, ModeColorMode, ModeFlags,
    NativeTcpTransport, NativeUdpTransport, RgbColor, RgbController, SettingsManager, TcpTransport,
    UdpTransport, Zone, ZoneType,
};
use tracing::warn;

use super::util::{JsonVal, rgb_to_openrgb_hsv};

// ============================================================================
// 7. KasaSmartController (TP-Link XOR TCP port 9999)
// ============================================================================

pub const KASA_PORT: u16 = 9999;
pub const KASA_IV: u8 = 0xAB;
pub const KASA_MODE_DIRECT: i32 = 0;
pub const KASA_MODE_OFF: i32 = 1;
pub const KASA_MODE_RAINBOW: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KasaType {
    Kl420,
    OtherLedStrip,
    Light,
}

pub struct KasaSmartController {
    kasa_type: KasaType,
    transport: Box<dyn TcpTransport>,
    state: ControllerState,
}

impl KasaSmartController {
    pub fn encrypt(request: &str) -> Vec<u8> {
        let len = request.len() as u32;
        let mut out = Vec::with_capacity(4 + request.len());
        out.extend_from_slice(&len.to_be_bytes());
        let mut key = KASA_IV;
        for &b in request.as_bytes() {
            key ^= b;
            out.push(key);
        }
        out
    }

    pub fn decrypt(encrypted_payload: &[u8]) -> String {
        let mut key = KASA_IV;
        let mut out = Vec::with_capacity(encrypted_payload.len());
        for &b in encrypted_payload {
            let plain = key ^ b;
            key = b;
            out.push(plain);
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    pub fn with_transport(
        ip: &str,
        name: &str,
        mut transport: Box<dyn TcpTransport>,
    ) -> Result<Self> {
        transport.connect()?;
        let query = r#"{"system": {"get_sysinfo": {}}}"#;
        let enc = Self::encrypt(query);
        transport.write(&enc)?;

        let mut buf = [0u8; 4096];
        let n = transport.read_timeout(&mut buf, 1000)?;
        let _ = transport.close();
        if n <= 4 {
            bail!("KasaSmart: empty sysinfo response");
        }
        let json_str = Self::decrypt(&buf[4..n]);
        let parsed = JsonVal::parse(&json_str)
            .ok_or_else(|| anyhow::anyhow!("KasaSmart: invalid sysinfo JSON"))?;
        let sysinfo = parsed
            .get("system")
            .and_then(|s| s.get("get_sysinfo"))
            .ok_or_else(|| anyhow::anyhow!("KasaSmart: missing get_sysinfo"))?;

        let dev_type_str = sysinfo
            .get("type")
            .or_else(|| sysinfo.get("mic_type"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !dev_type_str.contains("smartbulb") {
            bail!("KasaSmart: device is not a smartbulb ({dev_type_str})");
        }
        if let Some(is_color) = sysinfo.get("is_color").and_then(|v| v.as_i64())
            && is_color != 1
        {
            bail!("KasaSmart: smartbulb does not support color");
        }
        let model = sysinfo
            .get("model")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("KasaSmart: missing model"))?;
        let sw_ver = sysinfo.get("sw_ver").and_then(|v| v.as_str()).unwrap_or("");
        let dev_id = sysinfo
            .get("deviceId")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let (kasa_type, device_type) = if model.contains("KL420") {
            (KasaType::Kl420, DeviceType::LedStrip)
        } else if model.contains("KL4") {
            (KasaType::OtherLedStrip, DeviceType::LedStrip)
        } else {
            (KasaType::Light, DeviceType::Light)
        };

        let mut modes = vec![Mode {
            name: "Direct".into(),
            value: KASA_MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
        if kasa_type == KasaType::Kl420 {
            modes.push(Mode {
                name: "Rainbow".into(),
                value: KASA_MODE_RAINBOW,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
        }
        modes.push(Mode {
            name: "Off".into(),
            value: KASA_MODE_OFF,
            flags: ModeFlags::empty(),
            color_mode: ModeColorMode::None,
            ..Default::default()
        });

        let mut state = ControllerState {
            name: format!("Kasa Smart {name}"),
            vendor: "Kasa Smart".into(),
            description: "Kasa Smart Device".into(),
            version: format!("{model} {sw_ver}"),
            serial: dev_id.to_string(),
            location: format!("IP: {ip}"),
            device_type,
            flags: ControllerFlags::LOCAL,
            modes,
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

        Ok(Self {
            kasa_type,
            transport,
            state,
        })
    }

    pub fn kasa_type(&self) -> KasaType {
        self.kasa_type
    }

    fn send_cmd(&mut self, json_cmd: &str) -> Result<()> {
        self.transport.connect()?;
        let enc = Self::encrypt(json_cmd);
        self.transport.write(&enc)?;
        self.transport.close()?;
        Ok(())
    }

    fn turn_off(&mut self) -> Result<()> {
        let cmd = match self.state.device_type {
            DeviceType::LedStrip => {
                r#"{"smartlife.iot.lightStrip": {"set_light_state": {"transition": 0, "on_off":0, "mode":"normal"}}}"#
            }
            _ => {
                r#"{"smartlife.iot.smartbulb.lightingservice": {"transition_light_state": {"transition_period": 0, "on_off":0, "mode":"normal"}}}"#
            }
        };
        self.send_cmd(cmd)
    }
}

impl RgbController for KasaSmartController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value != KASA_MODE_DIRECT {
            return Ok(());
        }
        let c = self.state.colors.first().copied().unwrap_or_default();
        let hsv = rgb_to_openrgb_hsv(c);
        let sat = (hsv.saturation as u32 * 100) / 255;
        let val = (hsv.value as u32 * 100) / 255;
        if sat == 0 && val == 0 {
            return self.turn_off();
        }
        let cmd = match self.state.device_type {
            DeviceType::LedStrip => format!(
                r#"{{"smartlife.iot.lightStrip": {{"set_light_state": {{"transition": 0, "on_off":1, "mode":"normal", "hue": {}, "saturation": {}, "brightness": {}, "color_temp": 0}}}}}}"#,
                hsv.hue, sat, val
            ),
            _ => format!(
                r#"{{"smartlife.iot.smartbulb.lightingservice": {{"transition_light_state": {{"transition_period": 0, "on_off":1, "mode":"normal", "hue": {}, "saturation": {}, "brightness": {}, "color_temp": 0}}}}}}"#,
                hsv.hue, sat, val
            ),
        };
        self.send_cmd(&cmd)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        match self.state.modes[self.state.active_mode].value {
            KASA_MODE_OFF => self.turn_off(),
            KASA_MODE_RAINBOW => self.send_cmd(
                r#"{"smartlife.iot.lighting_effect":{"set_lighting_effect":{"custom":0,"direction":1,"duration":0,"enable":1,"expansion_strategy":1,"name":"Rainbow","repeat_times":0,"segments":[0],"sequence":[[0,100,100],[100,100,100],[200,100,100],[300,100,100]],"spread":12,"transition":1500,"type":"sequence"}}}}"#,
            ),
            _ => Ok(()),
        }
    }
}

pub fn detect_kasa_smart(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("KasaSmartDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let Some(ip) = entry.get("ip").and_then(|v| v.as_str()) else {
            continue;
        };
        if ip.is_empty() {
            continue;
        }
        let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let transport = NativeTcpTransport::new(format!("{ip}:{KASA_PORT}"));
        match KasaSmartController::with_transport(ip, name, Box::new(transport)) {
            Ok(ctrl) => out.push(Box::new(ctrl)),
            Err(e) => warn!("KasaSmart failed to init {ip}: {e}"),
        }
    }
    out
}

// ============================================================================
// 8. LIFXController (UDP port 56700 binary protocol)
// ============================================================================

pub const LIFX_UDP_PORT: u16 = 56700;
pub const LIFX_PROTOCOL: u16 = 1024;
pub const LIFX_HEADER_LEN: usize = 36;
pub const LIFX_PKT_SET_COLOR: u16 = 102;
pub const LIFX_PKT_SET_COLOR_ZONES: u16 = 501;
pub const LIFX_PKT_GET_COLOR_ZONES: u16 = 502;
pub const LIFX_PKT_STATE_ZONE: u16 = 503;
pub const LIFX_PKT_SET_EXTENDED_COLOR_ZONES: u16 = 510;
pub const LIFX_DEFAULT_KELVIN: u16 = 3500;

pub struct LifxController {
    ip: String,
    multizone: bool,
    extended_multizone: bool,
    zone_count: u32,
    sequence: u8,
    cached_colors: Vec<RgbColor>,
    transport: Box<dyn UdpTransport>,
    state: ControllerState,
}

impl LifxController {
    pub fn with_transport(
        ip: &str,
        name: &str,
        multizone: bool,
        extended_multizone: bool,
        transport: Box<dyn UdpTransport>,
        fetch_zones: bool,
    ) -> Self {
        let mut sequence = 0u8;
        let mut zone_count = 1u32;

        if multizone && fetch_zones {
            sequence = sequence.wrapping_add(1);
            let mut req = vec![0u8; LIFX_HEADER_LEN + 2];
            Self::write_header(&mut req, LIFX_PKT_GET_COLOR_ZONES, sequence);
            req[LIFX_HEADER_LEN] = 0; // start_index
            req[LIFX_HEADER_LEN + 1] = 0; // end_index
            let _ = transport.send_to(&format!("{ip}:{LIFX_UDP_PORT}"), &req);

            let mut resp = [0u8; LIFX_HEADER_LEN + 10];
            if let Ok((n, _)) = transport.recv_timeout(&mut resp, 500)
                && n >= LIFX_HEADER_LEN + 10
            {
                let proto = u16::from_le_bytes([resp[2], resp[3]]) & 0x0FFF;
                let pkt_type = u16::from_le_bytes([resp[32], resp[33]]);
                if proto == LIFX_PROTOCOL && pkt_type == LIFX_PKT_STATE_ZONE {
                    zone_count = (resp[LIFX_HEADER_LEN] as u32).max(1);
                }
            }
        }

        let (zones, leds) = if zone_count <= 1 {
            (
                vec![Zone {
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
                vec![Led {
                    name: "RGB Light".into(),
                    value: 0,
                }],
            )
        } else {
            let mut leds = Vec::with_capacity(zone_count as usize);
            for i in 0..zone_count {
                leds.push(Led {
                    name: format!("LED {i}"),
                    value: i,
                });
            }
            (
                vec![Zone {
                    name: "RGB Light Strip".into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: zone_count,
                    leds_min: 1,
                    leds_max: zone_count,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                }],
                leds,
            )
        };

        let mut state = ControllerState {
            name: format!("LIFX {name}"),
            vendor: "LIFX".into(),
            description: "LIFX Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("IP: {ip}"),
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
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            ip: ip.to_string(),
            multizone,
            extended_multizone,
            zone_count,
            sequence,
            cached_colors: vec![RgbColor::from_raw(0x00FF_FFFF); zone_count as usize],
            transport,
            state,
        }
    }

    fn write_header(buf: &mut [u8], packet_type: u16, sequence: u8) {
        let size = buf.len() as u16;
        buf[0..2].copy_from_slice(&size.to_le_bytes());
        buf[2] = (LIFX_PROTOCOL & 0xFF) as u8;
        buf[3] = 0x10 | (((LIFX_PROTOCOL >> 8) & 0x0F) as u8); // addressable = true
        buf[4..8].copy_from_slice(&2u32.to_le_bytes()); // source = 2
        buf[23] = sequence;
        buf[32..34].copy_from_slice(&packet_type.to_le_bytes());
    }

    pub fn rgb_to_hsbk(c: RgbColor) -> [u16; 4] {
        let hsv = rgb_to_openrgb_hsv(c);
        let hue = (hsv.hue as u32 * (u16::MAX as u32 / 360)) as u16;
        let sat = (hsv.saturation as u32 * (u16::MAX as u32 / 256)) as u16;
        let bri = (hsv.value as u32 * (u16::MAX as u32 / 256)) as u16;
        [hue, sat, bri, LIFX_DEFAULT_KELVIN]
    }

    fn write_hsbk(dst: &mut [u8], hsbk: [u16; 4]) {
        dst[0..2].copy_from_slice(&hsbk[0].to_le_bytes());
        dst[2..4].copy_from_slice(&hsbk[1].to_le_bytes());
        dst[4..6].copy_from_slice(&hsbk[2].to_le_bytes());
        dst[6..8].copy_from_slice(&hsbk[3].to_le_bytes());
    }

    fn target_addr(&self) -> String {
        format!("{}:{}", self.ip, LIFX_UDP_PORT)
    }
}

impl RgbController for LifxController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let target = self.target_addr();
        if !self.multizone {
            self.sequence = self.sequence.wrapping_add(1);
            let mut pkt = vec![0u8; LIFX_HEADER_LEN + 13];
            Self::write_header(&mut pkt, LIFX_PKT_SET_COLOR, self.sequence);
            let hsbk = Self::rgb_to_hsbk(self.state.colors.first().copied().unwrap_or_default());
            Self::write_hsbk(&mut pkt[LIFX_HEADER_LEN + 1..LIFX_HEADER_LEN + 9], hsbk);
            self.transport.send_to(&target, &pkt)?;
            return Ok(());
        }

        if self.extended_multizone {
            self.sequence = self.sequence.wrapping_add(1);
            let mut pkt = vec![0u8; LIFX_HEADER_LEN + 664];
            Self::write_header(&mut pkt, LIFX_PKT_SET_EXTENDED_COLOR_ZONES, self.sequence);
            pkt[LIFX_HEADER_LEN + 4] = 1; // apply = 1
            let count = self.state.colors.len().min(82);
            pkt[LIFX_HEADER_LEN + 7] = count as u8;
            for (i, &c) in self.state.colors.iter().take(count).enumerate() {
                let hsbk = Self::rgb_to_hsbk(c);
                let off = LIFX_HEADER_LEN + 8 + i * 8;
                Self::write_hsbk(&mut pkt[off..off + 8], hsbk);
            }
            self.transport.send_to(&target, &pkt)?;
            return Ok(());
        }

        for i in 0..self.zone_count as usize {
            let Some(&c) = self.state.colors.get(i) else {
                break;
            };
            if self.cached_colors.get(i).copied() == Some(c) {
                continue;
            }
            self.sequence = self.sequence.wrapping_add(1);
            let mut pkt = vec![0u8; LIFX_HEADER_LEN + 15];
            Self::write_header(&mut pkt, LIFX_PKT_SET_COLOR_ZONES, self.sequence);
            pkt[LIFX_HEADER_LEN] = i as u8;
            pkt[LIFX_HEADER_LEN + 1] = i as u8;
            let hsbk = Self::rgb_to_hsbk(c);
            Self::write_hsbk(&mut pkt[LIFX_HEADER_LEN + 2..LIFX_HEADER_LEN + 10], hsbk);
            pkt[LIFX_HEADER_LEN + 14] = 1; // apply
            self.transport.send_to(&target, &pkt)?;
            if let Some(slot) = self.cached_colors.get_mut(i) {
                *slot = c;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_lifx(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("LIFXDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let Some(ip) = entry.get("ip").and_then(|v| v.as_str()) else {
            continue;
        };
        if ip.is_empty() {
            continue;
        }
        let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let multizone = entry
            .get("multizone")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let extended_multizone = entry
            .get("extended_multizone")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let remote = format!("{ip}:{LIFX_UDP_PORT}");
        match NativeUdpTransport::bind("0.0.0.0:0") {
            Ok(sock) => out.push(Box::new(LifxController::with_transport(
                ip,
                name,
                multizone,
                extended_multizone,
                Box::new(sock),
                true,
            ))),
            Err(e) => warn!("LIFX failed to open UDP socket for {remote}: {e}"),
        }
    }
    out
}

// ============================================================================
// 11. PhilipsWizController (UDP JSON port 38899)
// ============================================================================

pub const WIZ_UDP_PORT: u16 = 38899;

const WIZ_SCENES: &[(i32, &str)] = &[
    (11, "Warm White"),
    (12, "Daylight"),
    (13, "Cool White"),
    (1, "Ocean"),
    (2, "Romance"),
    (3, "Sunset"),
    (4, "Party"),
    (5, "Fireplace"),
    (6, "Cozy"),
    (7, "Forest"),
    (8, "Pastel Colors"),
    (9, "Wake up"),
    (10, "Bedtime"),
    (14, "Night light"),
    (15, "Focus"),
    (16, "Relax"),
    (17, "True colors"),
    (18, "TV time"),
    (19, "Plantgrowth"),
    (20, "Spring"),
    (21, "Summer"),
    (22, "Fall"),
    (23, "Deepdive"),
    (24, "Jungle"),
    (25, "Mojito"),
    (26, "Club"),
    (27, "Christmas"),
    (28, "Halloween"),
    (29, "Candlelight"),
    (30, "Golden white"),
    (31, "Pulse"),
    (32, "Steampunk"),
];

pub struct PhilipsWizController {
    ip: String,
    use_cool_white: bool,
    use_warm_white: bool,
    white_strategy: String,
    transport: Box<dyn UdpTransport>,
    state: ControllerState,
}

impl PhilipsWizController {
    pub fn with_transport(
        ip: &str,
        use_cool_white: bool,
        use_warm_white: bool,
        white_strategy: &str,
        transport: Box<dyn UdpTransport>,
        probe_config: bool,
    ) -> Self {
        let mut firmware_version = String::new();
        let mut module_name = String::new();
        let mut module_mac = String::new();

        if probe_config {
            let query = br#"{"method":"getSystemConfig"}"#;
            let _ = transport.send_to(&format!("{ip}:{WIZ_UDP_PORT}"), query);
            let mut buf = [0u8; 1024];
            if let Ok((n, _)) = transport.recv_timeout(&mut buf, 500)
                && n > 0
            {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(parsed) = JsonVal::parse(&text)
                    && parsed.get("method").and_then(|v| v.as_str()) == Some("getSystemConfig")
                    && let Some(res) = parsed.get("result")
                {
                    if let Some(s) = res.get("fwVersion").and_then(|v| v.as_str()) {
                        firmware_version = s.to_string();
                    }
                    if let Some(s) = res.get("moduleName").and_then(|v| v.as_str()) {
                        module_name = s.to_string();
                    }
                    if let Some(s) = res.get("mac").and_then(|v| v.as_str()) {
                        module_mac = s.to_string();
                    }
                }
            }
        }

        let mut modes = vec![Mode {
            name: "Direct".into(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 10,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        if module_name.contains("RGB") {
            for &(val, scene_name) in WIZ_SCENES {
                modes.push(Mode {
                    name: scene_name.into(),
                    value: val,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    brightness_min: 10,
                    brightness_max: 100,
                    brightness: 100,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                });
            }
        }

        let mut state = ControllerState {
            name: "Philips Wiz".into(),
            vendor: "Philips".into(),
            description: "Philips Wiz Device".into(),
            version: format!("{module_name} {firmware_version}"),
            serial: module_mac,
            location: format!("IP: {ip}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes,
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
            ip: ip.to_string(),
            use_cool_white,
            use_warm_white,
            white_strategy: white_strategy.to_string(),
            transport,
            state,
        }
    }

    pub fn format_set_color(&self, mut r: u8, mut g: u8, mut b: u8, dimming: u8) -> String {
        let white = match self.white_strategy.as_str() {
            "Average" => ((r as u16 + g as u16 + b as u16) / 3) as u8,
            "Minimum" => {
                let w = r.min(g).min(b);
                if self.use_cool_white || self.use_warm_white {
                    r -= w;
                    g -= w;
                    b -= w;
                }
                w
            }
            _ => 0,
        };
        let c_val = if self.use_cool_white { white } else { 0 };
        let w_val = if self.use_warm_white { white } else { 0 };
        let state_on = !(r == 0 && g == 0 && b == 0 && white == 0);
        format!(
            r#"{{"method":"setPilot","params":{{"r":{r},"g":{g},"b":{b},"c":{c_val},"w":{w_val},"dimming":{dimming},"state":{state_on}}}}}"#
        )
    }

    pub fn format_set_scene(scene_id: i32, dimming: u8) -> String {
        format!(
            r#"{{"method":"setPilot","params":{{"sceneId":{scene_id},"dimming":{dimming}}}}}"#
        )
    }
}

impl RgbController for PhilipsWizController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.value != 0 {
            return Ok(());
        }
        let c = self.state.colors.first().copied().unwrap_or_default();
        let cmd = self.format_set_color(c.r(), c.g(), c.b(), mode.brightness as u8);
        self.transport
            .send_to(&format!("{}:{WIZ_UDP_PORT}", self.ip), cmd.as_bytes())?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.value != 0 {
            let cmd = Self::format_set_scene(mode.value, mode.brightness as u8);
            self.transport
                .send_to(&format!("{}:{WIZ_UDP_PORT}", self.ip), cmd.as_bytes())?;
        }
        Ok(())
    }
}

pub fn detect_philips_wiz(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("PhilipsWizDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let Some(ip) = entry.get("ip").and_then(|v| v.as_str()) else {
            continue;
        };
        if ip.is_empty() {
            continue;
        }
        let cool = entry
            .get("use_cool_white")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let warm = entry
            .get("use_warm_white")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let strategy = entry
            .get("selected_white_strategy")
            .and_then(|v| v.as_str())
            .unwrap_or("Average");
        let remote = format!("{ip}:{WIZ_UDP_PORT}");
        match NativeUdpTransport::bind("0.0.0.0:0") {
            Ok(sock) => out.push(Box::new(PhilipsWizController::with_transport(
                ip,
                cool,
                warm,
                strategy,
                Box::new(sock),
                true,
            ))),
            Err(e) => warn!("PhilipsWiz failed to open UDP socket for {remote}: {e}"),
        }
    }
    out
}
