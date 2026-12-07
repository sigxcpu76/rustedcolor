use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, Led, Mode, ModeColorMode, ModeFlags,
    NativeTcpTransport, RgbController, SettingsManager, TcpTransport, Zone, ZoneType,
};

use super::util::{JsonVal, rgb_to_openrgb_hsv};

pub const ELGATO_PORT: u16 = 9123;

pub struct ElgatoKeyLightController {
    transport: Box<dyn TcpTransport>,
    state: ControllerState,
}

impl ElgatoKeyLightController {
    pub fn with_transport(ip: &str, transport: Box<dyn TcpTransport>) -> Self {
        let mut state = ControllerState {
            name: "Elgato KeyLight".into(),
            vendor: "Elgato".into(),
            description: "Elgato KeyLight Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("IP: {ip}"),
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Static".into(),
                value: 0,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Keylight".into(),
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
                name: "Keylight".into(),
                value: 0,
            }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Self { transport, state }
    }

    pub fn hsv_to_kelvin(hue: u32) -> u32 {
        match hue {
            0..=60 => 2900,
            61..=120 => 4000,
            121..=180 => 5000,
            181..=240 => 6000,
            _ => 7000,
        }
    }

    pub fn format_put_request(brightness: u8, temperature: u32) -> String {
        let body = format!(
            r#"{{"lights":[{{"brightness":{},"on":1,"temperature":{}}}],"numberOfLights":1}}"#,
            brightness, temperature
        );
        format!(
            "PUT /elgato/lights HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}\r\n\r\n",
            body.len(),
            body
        )
    }
}

impl RgbController for ElgatoKeyLightController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let color = self.state.colors.first().copied().unwrap_or_default();
        let hsv = rgb_to_openrgb_hsv(color);
        let kelvin = Self::hsv_to_kelvin(hsv.hue);
        let req = Self::format_put_request(hsv.value, kelvin);
        self.transport.connect()?;
        self.transport.write(req.as_bytes())?;
        self.transport.close()?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct ElgatoLightStripController {
    transport: Box<dyn TcpTransport>,
    state: ControllerState,
}

impl ElgatoLightStripController {
    pub fn with_transport(ip: &str, mut transport: Box<dyn TcpTransport>) -> Self {
        let mut displayname = "Elgato LightStrip".to_string();
        let mut firmware_version = String::new();
        let mut serialnumber = String::new();

        if transport.connect().is_ok() {
            let req = b"GET /elgato/accessory-info HTTP/1.1\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n";
            if transport.write(req).is_ok() {
                let mut buf = [0u8; 1024];
                if let Ok(n) = transport.read_timeout(&mut buf, 1000)
                    && n > 0
                {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    let json_part = text
                        .split("\r\n\r\n")
                        .nth(1)
                        .or_else(|| text.split("\n\n").nth(1))
                        .unwrap_or(&text);
                    if let Some(parsed) = JsonVal::parse(json_part) {
                        if let Some(s) = parsed.get("firmwareVersion").and_then(|v| v.as_str()) {
                            firmware_version = s.to_string();
                        }
                        if let Some(s) = parsed.get("serialNumber").and_then(|v| v.as_str()) {
                            serialnumber = s.to_string();
                        }
                        if let Some(s) = parsed.get("displayName").and_then(|v| v.as_str())
                            && !s.is_empty()
                        {
                            displayname = s.to_string();
                        }
                    }
                }
            }
            let _ = transport.close();
        }

        let mut state = ControllerState {
            name: displayname,
            vendor: "Elgato".into(),
            description: "Elgato LightStrip Device".into(),
            version: firmware_version,
            serial: serialnumber,
            location: format!("IP: {ip}"),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Lightstrip".into(),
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
                name: "Lightstrip".into(),
                value: 0,
            }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Self { transport, state }
    }

    pub fn format_put_request(hue: u32, saturation: u8, brightness: u8) -> String {
        let hue = hue.min(360);
        let saturation = saturation.min(100);
        let brightness = brightness.min(100);
        let body = format!(
            r#"{{"lights":[{{"brightness":{},"hue":{},"on":1,"saturation":{}}}],"numberOfLights":1}}"#,
            brightness, hue, saturation
        );
        format!(
            "PUT /elgato/lights HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}\r\n\r\n",
            body.len(),
            body
        )
    }
}

impl RgbController for ElgatoLightStripController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let color = self.state.colors.first().copied().unwrap_or_default();
        let hsv = rgb_to_openrgb_hsv(color);
        let sat = ((hsv.saturation as u32 * 100) / 255).min(100) as u8;
        let brightness = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.brightness.min(100) as u8)
            .unwrap_or(100);
        let req = Self::format_put_request(hsv.hue, sat, brightness);
        self.transport.connect()?;
        self.transport.write(req.as_bytes())?;
        self.transport.close()?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_elgato_keylight(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("ElgatoKeyLightDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        if let Some(ip) = entry.get("ip").and_then(|v| v.as_str())
            && !ip.is_empty()
        {
            let transport = NativeTcpTransport::new(format!("{ip}:{ELGATO_PORT}"));
            out.push(Box::new(ElgatoKeyLightController::with_transport(
                ip,
                Box::new(transport),
            )));
        }
    }
    out
}

pub fn detect_elgato_lightstrip(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("ElgatoLightStripDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        if let Some(ip) = entry.get("ip").and_then(|v| v.as_str())
            && !ip.is_empty()
        {
            let transport = NativeTcpTransport::new(format!("{ip}:{ELGATO_PORT}"));
            out.push(Box::new(ElgatoLightStripController::with_transport(
                ip,
                Box::new(transport),
            )));
        }
    }
    out
}
