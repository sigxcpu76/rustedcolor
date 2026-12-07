use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const MSI_VIGOR_VID: u16 = 0x0DB0;
pub const MSI_VIGOR_GK30_PID: u16 = 0x0B30;

pub const MSI_VIGOR_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(MSI_VIGOR_VID), Some(MSI_VIGOR_GK30_PID))];

pub struct MsiVigorController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

fn nearest_palette_idx(c: RgbColor) -> u8 {
    const PALETTE: [(u8, u8, u8); 7] = [
        (255, 0, 0),
        (255, 255, 0),
        (0, 255, 0),
        (0, 255, 255),
        (0, 0, 255),
        (255, 0, 255),
        (255, 255, 255),
    ];
    let mut best = 0u8;
    let mut best_dist = i32::MAX;
    for (idx, (pr, pg, pb)) in PALETTE.into_iter().enumerate() {
        let dr = c.r() as i32 - pr as i32;
        let dg = c.g() as i32 - pg as i32;
        let db = c.b() as i32 - pb as i32;
        let d = dr * dr + dg * dg + db * db;
        if d < best_dist {
            best_dist = d;
            best = idx as u8;
        }
    }
    best
}

impl MsiVigorController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let modes = vec![
            Mode { name: "Custom".into(), value: 0x70, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::PerLed, ..Default::default() },
            Mode { name: "Static".into(), value: 0x10, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::RED], brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Off".into(), value: 0x00, flags: ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
            Mode { name: "Breathing".into(), value: 0x20, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_min: 1, speed_max: 3, speed: 2, colors_min: 1, colors_max: 1, colors: vec![RgbColor::RED], brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Rainbow".into(), value: 0x30, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_min: 1, speed_max: 3, speed: 2, brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
            Mode { name: "Meteor".into(), value: 0x40, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_min: 1, speed_max: 3, speed: 2, brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
            Mode { name: "Ripple".into(), value: 0x50, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_min: 1, speed_max: 3, speed: 2, brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
            Mode { name: "Dimming".into(), value: 0x60, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, speed_min: 1, speed_max: 3, speed: 2, brightness_min: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
        ];
        let mut state = ControllerState {
            name: "MSI Vigor GK30".into(),
            vendor: "MSI".into(),
            description: "MSI Vigor GK30 Keyboard".into(),
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Keyboard".into(),
                zone_type: ZoneType::Linear,
                leds_count: 6,
                leds_min: 6,
                leds_max: 6,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for MsiVigorController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        let mut pkt = [0u8; 8];
        pkt[0] = 0x07;
        pkt[1] = 0xFF;
        pkt[2] = mode.value as u8;
        if mode.value == 0x70 {
            let p: Vec<u8> = self.state.colors.iter().take(6).map(|&c| nearest_palette_idx(c)).collect();
            let g = |i: usize| p.get(i).copied().unwrap_or(0);
            pkt[3] = (g(0) << 4) | g(1);
            pkt[4] = (g(2) << 4) | g(3);
            pkt[5] = (g(4) << 4) | g(5);
        } else {
            if mode.value == 0x20 {
                pkt[3] = if mode.color_mode == ModeColorMode::Random {
                    0x00
                } else {
                    nearest_palette_idx(mode.colors.first().copied().unwrap_or(RgbColor::RED)) + 1
                };
            } else if mode.value == 0x10 {
                pkt[3] = nearest_palette_idx(mode.colors.first().copied().unwrap_or(RgbColor::RED));
            }
            if mode.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
                pkt[4] = if mode.direction == ModeDirection::Left { 1 } else { 0 };
            }
            pkt[5] = mode.speed as u8;
        }
        pkt[6] = mode.brightness as u8;
        self.dev.send_feature_report(&pkt)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn matches_msi_vigor(info: &HidDeviceInfo) -> bool {
    info.vendor_id == MSI_VIGOR_VID
        && info.product_id == MSI_VIGOR_GK30_PID
        && (info.interface_number == -1 || info.interface_number == 1)
        && (info.usage_page == 0 || (info.usage_page == 0xFF01 && info.usage == 1))
}

pub fn detect_msi_vigor(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_msi_vigor(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiVigorController::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Vigor GK30: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Vigor GK30: {e}"),
        }
    }
    found
}
