use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
    read_dmi_board_name,
};
use tracing::{info, warn};

pub const MSI_VID: u16 = 0x1462;
const MSI_MYSTIC_185_PIDS: &[u16] = &[0x7B10, 0x7B93, 0x7C34, 0x7C35, 0x7C37, 0x7C56, 0x7C84, 0x7C90, 0x7D25, 0x7D70, 0x7E06];

const MSI_REPORT_LEN: usize = 185;
const MODE_OFF: i32 = 0;
const MODE_STATIC: i32 = 1;
const MODE_BREATHING: i32 = 2;
const MODE_FLASHING: i32 = 3;
const MODE_DOUBLE_FLASH: i32 = 4;
const MODE_LIGHTNING: i32 = 5;
const MODE_RAINBOW: i32 = 25;

pub struct MsiMysticLightController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl MsiMysticLightController {
    fn open(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let board = read_dmi_board_name();
        let name = if board.is_empty() {
            format!("MSI Mystic Light (0x{:04X})", pid)
        } else {
            format!("MSI {}", board)
        };

        let zones = vec![
            Zone { name: "JRGB1".into(), zone_type: ZoneType::Single, start_idx: 0, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
            Zone { name: "JRAINBOW1".into(), zone_type: ZoneType::Linear, start_idx: 1, leds_count: 1, leds_min: 1, leds_max: 75, ..Default::default() },
            Zone { name: "JRAINBOW2".into(), zone_type: ZoneType::Linear, start_idx: 2, leds_count: 1, leds_min: 1, leds_max: 75, ..Default::default() },
            Zone { name: "Onboard LED".into(), zone_type: ZoneType::Single, start_idx: 3, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
        ];

        let mut state = ControllerState {
            name,
            vendor: "MSI".into(),
            description: format!("MSI Mystic Light 185-byte HID (0x{:04X})", pid),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode { name: "Static".into(), value: MODE_STATIC, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Off".into(), value: MODE_OFF, flags: ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Breathing".into(), value: MODE_BREATHING, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 0, speed_max: 2, speed: 1, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Flashing".into(), value: MODE_FLASHING, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 0, speed_max: 2, speed: 1, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Double Flash".into(), value: MODE_DOUBLE_FLASH, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 0, speed_max: 2, speed: 1, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Lightning".into(), value: MODE_LIGHTNING, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 0, speed_max: 2, speed: 1, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Rainbow".into(), value: MODE_RAINBOW, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 0, speed_max: 2, speed: 1, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::None, ..Default::default() },
            ],
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_state(&self, save: bool) -> Result<()> {
        let mut pkt = [0u8; MSI_REPORT_LEN];
        pkt[0] = 0x52; // Mystic Light feature report ID
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        let speed_bright = ((mode.brightness.min(10) as u8) << 2) | (mode.speed.min(2) as u8);

        // Write zone blocks (10-byte ZoneData at offsets 1, 11, 21, 31)
        for (z_idx, offset) in [1usize, 11, 21, 31].iter().enumerate() {
            let c = self
                .state
                .zone_colors(z_idx)
                .and_then(|s| s.first().copied())
                .unwrap_or(RgbColor::BLACK);
            pkt[*offset] = mode.value as u8;
            pkt[*offset + 1] = c.r();
            pkt[*offset + 2] = c.g();
            pkt[*offset + 3] = c.b();
            pkt[*offset + 4] = speed_bright;
        }
        pkt[184] = if save { 0x01 } else { 0x00 };
        self.dev.send_feature_report(&pkt)
    }
}

impl RgbController for MsiMysticLightController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.send_state(false) }
    fn device_update_mode(&mut self) -> Result<()> { self.send_state(false) }
    fn device_save_mode(&mut self) -> Result<()> { self.send_state(true) }
}

pub fn detect_msi_mystic_light(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != MSI_VID || !MSI_MYSTIC_185_PIDS.contains(&info.product_id) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiMysticLightController::open(Box::new(dev), info.product_id, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Mystic Light: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Mystic Light: {e}"),
        }
    }
    found
}
