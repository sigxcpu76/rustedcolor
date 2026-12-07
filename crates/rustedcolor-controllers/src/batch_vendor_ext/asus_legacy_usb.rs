use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const ASUS_CERBERUS_VID: u16 = 0x195D;
pub const ASUS_CERBERUS_PID: u16 = 0x2047;
pub const ASUS_STRIX_CLAW_PID: u16 = 0x1016;
pub const ASUS_SAGARIS_VID: u16 = 0x0B05;
pub const ASUS_SAGARIS_PID: u16 = 0x1835;

pub const ASUS_LEGACY_USB_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ASUS_CERBERUS_VID), Some(ASUS_CERBERUS_PID)),
    (Some(ASUS_SAGARIS_VID), Some(ASUS_SAGARIS_PID)),
    (Some(ASUS_CERBERUS_VID), Some(ASUS_STRIX_CLAW_PID)),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AsusLegacyKind {
    CerberusMech,
    SagarisGk1100,
    StrixClaw,
}

pub struct AsusLegacyUsbController {
    dev: Box<dyn HidTransport>,
    kind: AsusLegacyKind,
    state: ControllerState,
}

impl AsusLegacyUsbController {
    pub fn open(dev: Box<dyn HidTransport>, kind: AsusLegacyKind, location: String) -> Result<Self> {
        let (name, device_type, zones, modes) = match kind {
            AsusLegacyKind::CerberusMech => (
                "ASUS Cerberus Mech",
                DeviceType::Keyboard,
                vec![Zone {
                    name: "Keyboard".into(),
                    zone_type: ZoneType::Matrix,
                    leds_count: 105,
                    leds_min: 105,
                    leds_max: 105,
                    ..Default::default()
                }],
                vec![
                    Mode { name: "Custom".into(), value: 7, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() },
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Reactive".into(), value: 2, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Explosion".into(), value: 3, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Spectrum Cycle".into(), value: 4, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Rainbow Wave".into(), value: 6, flags: ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                ],
            ),
            AsusLegacyKind::SagarisGk1100 => (
                "ASUS Sagaris GK1100",
                DeviceType::Keyboard,
                vec![],
                vec![
                    Mode { name: "Off".into(), value: 0, flags: ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Spiral".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 3, speed: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 4, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 3, speed: 1, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                ],
            ),
            AsusLegacyKind::StrixClaw => (
                "ASUS ROG Strix Claw",
                DeviceType::Mouse,
                vec![
                    Zone { name: "Scroll Wheel".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                    Zone { name: "Logo".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                ],
                vec![
                    Mode { name: "On".into(), value: 1, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Off".into(), value: 0, flags: ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                ],
            ),
        };

        let mut state = ControllerState {
            name: name.into(),
            vendor: "ASUS".into(),
            description: format!("ASUS Legacy USB Device ({kind:?})"),
            location,
            device_type,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, kind, state })
    }
}

impl RgbController for AsusLegacyUsbController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.kind {
            AsusLegacyKind::CerberusMech => {
                if mode.value == 7 {
                    self.dev.send_feature_report(&[0x07, 0x03, 0x01, 0, 0, 0, 0, 0])?;
                    for (k, &c) in self.state.colors.iter().enumerate() {
                        self.dev.send_feature_report(&[0x07, 0x0D, 0x01, k as u8, c.r(), c.g(), c.b(), 0])?;
                    }
                    self.dev.send_feature_report(&[0x07, 0x0D, 0x01, 255, 0, 0, 0, 0])?;
                    for i in 0..4u8 {
                        self.dev.send_feature_report(&[0x07, 0x0E, 0x01, i, 0xFF, 0xFF, 0xFF, 0xFF])?;
                    }
                    Ok(())
                } else {
                    self.device_update_mode()
                }
            }
            AsusLegacyKind::SagarisGk1100 => self.device_update_mode(),
            AsusLegacyKind::StrixClaw => self.device_update_mode(),
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.kind {
            AsusLegacyKind::CerberusMech => {
                let dir = if mode.direction == ModeDirection::Left { 1 } else { 0 };
                let c = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
                self.dev.send_feature_report(&[0x07, 0x0A, 0x01, mode.value as u8, dir, 0, 0, 0])?;
                self.dev.send_feature_report(&[0x07, 0x0B, 0x01, mode.value as u8, c.r(), c.g(), c.b(), 0])?;
                self.dev.send_feature_report(&[0x07, 0x0C, 0x01, mode.brightness as u8, 0, 0, 0, 0])
            }
            AsusLegacyKind::SagarisGk1100 => {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
                let mut col_pkt = [0u8; 65];
                col_pkt[0] = 0x06; col_pkt[1] = 0x0B; col_pkt[2] = 0x04;
                col_pkt[5] = c.r() / 16; col_pkt[6] = c.g() / 16; col_pkt[7] = c.b() / 16;
                self.dev.write(&col_pkt)?;
                let mut mode_pkt = [0u8; 65];
                mode_pkt[0] = 0x06; mode_pkt[1] = 0x0B; mode_pkt[2] = 0x01;
                mode_pkt[3] = mode.value as u8;
                mode_pkt[4] = mode.brightness as u8;
                mode_pkt[5] = mode.speed as u8;
                self.dev.write(&mode_pkt)?;
                Ok(())
            }
            AsusLegacyKind::StrixClaw => {
                let on = if mode.value != 0 { 1 } else { 0 };
                self.dev.send_feature_report(&[0x07, 0x07, 0x01, on, 0, 0, 0, 0, 0])?;
                let br = if mode.value != 0 { mode.brightness as u8 } else { 0 };
                self.dev.send_feature_report(&[0x07, 0x0A, 0x01, 0x00, br, 0, 0, 0, 0])
            }
        }
    }
}

pub fn match_asus_legacy_usb(info: &HidDeviceInfo) -> Option<AsusLegacyKind> {
    match (info.vendor_id, info.product_id) {
        (ASUS_CERBERUS_VID, ASUS_CERBERUS_PID)
            if (info.interface_number == -1 || info.interface_number == 1)
                && (info.usage_page == 0 || (info.usage_page == 0xFF01 && info.usage == 1)) =>
        {
            Some(AsusLegacyKind::CerberusMech)
        }
        (ASUS_SAGARIS_VID, ASUS_SAGARIS_PID)
            if (info.interface_number == -1 || info.interface_number == 1)
                && (info.usage_page == 0 || (info.usage_page == 0xFF02 && info.usage == 2)) =>
        {
            Some(AsusLegacyKind::SagarisGk1100)
        }
        (ASUS_CERBERUS_VID, ASUS_STRIX_CLAW_PID)
            if (info.interface_number == -1 || info.interface_number == 0)
                && (info.usage_page == 0 || (info.usage_page == 0xFF01 && info.usage == 1)) =>
        {
            Some(AsusLegacyKind::StrixClaw)
        }
        _ => None,
    }
}

pub fn detect_asus_legacy_usb(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some(kind) = match_asus_legacy_usb(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match AsusLegacyUsbController::open(Box::new(dev), kind, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init ASUS Legacy USB: {e}"),
            },
            Err(e) => warn!("Failed to open ASUS Legacy USB: {e}"),
        }
    }
    found
}
