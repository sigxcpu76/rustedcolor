use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const MSI_VID: u16 = 0x1462;
pub const MSI_KB_1565_PID: u16 = 0x1601;
pub const MSI_ML64_1562_PID: u16 = 0x1562;
pub const MSI_ML64_1563_PID: u16 = 0x1563;
pub const MSI_ML64_1564_PID: u16 = 0x1564;

pub const MSI_KEYBOARD_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(MSI_VID), Some(MSI_KB_1565_PID)),
    (Some(MSI_VID), Some(MSI_ML64_1562_PID)),
    (Some(MSI_VID), Some(MSI_ML64_1563_PID)),
    (Some(MSI_VID), Some(MSI_ML64_1564_PID)),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MsiKeyboardKind {
    Kb1565,
    MysticLight64,
}

pub struct MsiKeyboardController {
    dev: Box<dyn HidTransport>,
    kind: MsiKeyboardKind,
    state: ControllerState,
}

impl MsiKeyboardController {
    pub fn open(dev: Box<dyn HidTransport>, pid: u16, kind: MsiKeyboardKind, location: String) -> Result<Self> {
        let (name, zones, leds, modes) = match kind {
            MsiKeyboardKind::Kb1565 => {
                let modes = vec![
                    Mode { name: "Off".into(), value: 0, flags: ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 100, brightness: 100, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 100, speed: 50, colors_min: 1, colors_max: 9, colors: vec![RgbColor::WHITE], brightness_max: 100, brightness: 100, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Color Cycle".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 100, speed: 50, colors_min: 1, colors_max: 9, colors: vec![RgbColor::WHITE], brightness_max: 100, brightness: 100, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Wave".into(), value: 4, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 100, speed: 50, colors_min: 1, colors_max: 9, colors: vec![RgbColor::WHITE], brightness_max: 100, brightness: 100, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                ];
                ("MSI Keyboard MS_1565".to_string(), vec![], vec![], modes)
            }
            MsiKeyboardKind::MysticLight64 => {
                let modes = vec![
                    Mode { name: "Off".into(), value: 0, flags: ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_min: 1, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 7, colors: vec![RgbColor::WHITE], brightness_min: 1, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Flashing".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 7, colors: vec![RgbColor::WHITE], brightness_min: 1, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Double Flashing".into(), value: 4, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 7, colors: vec![RgbColor::WHITE], brightness_min: 1, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Spectrum Cycle".into(), value: 5, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 7, colors: vec![RgbColor::WHITE], brightness_min: 1, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Smooth Spectrum Cycle".into(), value: 6, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 7, colors: vec![RgbColor::WHITE], brightness_min: 1, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                ];
                (
                    format!("MSI Mystic Light MS_{pid:04X}"),
                    vec![Zone { name: "MSI Zone".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() }],
                    vec![Led { name: "MSI LED".into(), value: 0 }],
                    modes,
                )
            }
        };

        let mut state = ControllerState {
            name,
            vendor: "MSI".into(),
            description: format!("MSI Keyboard HID ({kind:?})"),
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 1,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, kind, state })
    }
}

impl RgbController for MsiKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.kind {
            MsiKeyboardKind::Kb1565 => {
                let mut zone_pkt = [0u8; 64];
                zone_pkt[0] = 0x02;
                zone_pkt[1] = 0x01;
                zone_pkt[2] = 0x0F; // all zones
                self.dev.send_feature_report(&zone_pkt)?;

                let speed_cs = (1200u16).saturating_sub((mode.speed.min(100) as u16) * 9);
                let mut pkt = [0u8; 64];
                pkt[0] = 0x02;
                pkt[1] = 0x02;
                pkt[2] = mode.value as u8;
                pkt[3] = (speed_cs & 0xFF) as u8;
                pkt[4] = (speed_cs >> 8) as u8;
                pkt[7] = 0x0F;
                pkt[8] = 0x01;
                pkt[9] = if mode.direction == ModeDirection::Left { 1 } else { 0 };
                for (i, c) in mode.colors.iter().take(9).enumerate() {
                    let br = mode.brightness.min(100) as u16;
                    pkt[10 + i * 4] = (i * 10) as u8;
                    pkt[11 + i * 4] = ((c.r() as u16 * br) / 100) as u8;
                    pkt[12 + i * 4] = ((c.g() as u16 * br) / 100) as u8;
                    pkt[13 + i * 4] = ((c.b() as u16 * br) / 100) as u8;
                }
                self.dev.send_feature_report(&pkt)
            }
            MsiKeyboardKind::MysticLight64 => {
                let mut pkt = [0u8; 64];
                pkt[0] = 0x02;
                pkt[1] = 0x00;
                pkt[2] = mode.value as u8;
                pkt[3] = mode.speed as u8;
                pkt[4] = mode.brightness.clamp(1, 10) as u8;
                let count = mode.colors.len().min(7);
                pkt[5] = count as u8;
                for (i, c) in mode.colors.iter().take(count).enumerate() {
                    pkt[6 + i * 3] = c.r();
                    pkt[7 + i * 3] = c.g();
                    pkt[8 + i * 3] = c.b();
                }
                self.dev.send_feature_report(&pkt)
            }
        }
    }
}

pub fn match_msi_keyboard(info: &HidDeviceInfo) -> Option<MsiKeyboardKind> {
    if info.vendor_id != MSI_VID {
        return None;
    }
    if info.usage_page != 0 && (info.usage_page != 0x00FF || info.usage != 0x01) {
        return None;
    }
    match info.product_id {
        MSI_KB_1565_PID => Some(MsiKeyboardKind::Kb1565),
        MSI_ML64_1562_PID | MSI_ML64_1563_PID | MSI_ML64_1564_PID => Some(MsiKeyboardKind::MysticLight64),
        _ => None,
    }
}

pub fn detect_msi_keyboard(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some(kind) = match_msi_keyboard(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiKeyboardController::open(Box::new(dev), info.product_id, kind, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Keyboard: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Keyboard: {e}"),
        }
    }
    found
}
