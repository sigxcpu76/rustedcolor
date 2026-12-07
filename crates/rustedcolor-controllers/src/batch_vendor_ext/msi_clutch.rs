use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const MSI_CLUTCH_VID: u16 = 0x0DB0;
pub const MSI_CLUTCH_GM11_PID: u16 = 0x0D11;

pub const MSI_CLUTCH_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(MSI_CLUTCH_VID), Some(MSI_CLUTCH_GM11_PID))];

pub struct MsiClutchController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl MsiClutchController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let mk_dir = |name: &str, value: i32| Mode {
            name: name.into(),
            value,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_DIRECTION_UD | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 1,
            speed_max: 3,
            speed: 2,
            brightness_max: 255,
            brightness: 255,
            direction: ModeDirection::Up,
            color_mode: ModeColorMode::None,
            ..Default::default()
        };
        let mk_col = |name: &str, value: i32| Mode {
            name: name.into(),
            value,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 1,
            speed_max: 3,
            speed: 2,
            brightness_max: 255,
            brightness: 255,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::WHITE],
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Static".into(),
                value: 0x02,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::AUTOMATIC_SAVE,
                brightness_max: 255,
                brightness: 255,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::WHITE],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            mk_col("Breathing", 0x03),
            mk_dir("Wave", 0x01),
            mk_dir("Radar", 0x04),
            mk_dir("Horizon", 0x05),
            mk_dir("Ripple", 0x06),
            mk_col("Reactive", 0x07),
            Mode {
                name: "Off".into(),
                value: 0x00,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: "MSI Clutch GM11".into(),
            vendor: "MSI".into(),
            description: "MSI Clutch GM11 Mouse".into(),
            location,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".into(),
                zone_type: ZoneType::Single,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led { name: "Logo & Underglow".into(), value: 0 }],
            colors: vec![RgbColor::WHITE],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_csum_feature(&self, payload: [u8; 7]) -> Result<()> {
        let sum: u8 = payload.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        let csum = 0xFFu8.wrapping_sub(sum);
        let pkt = [
            0x00, payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6], csum,
        ];
        self.dev.send_feature_report(&pkt)
    }
}

impl RgbController for MsiClutchController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        self.send_csum_feature([0x03, 0x03, 0x0F, 0xF2, 0x40, 0x00, 0x00])?;
        if mode.value == 0x00 {
            return self.send_csum_feature([0x05, 0x00, 0, 0, 0, 0, 0]);
        }
        let m = mode.value as u8;
        self.send_csum_feature([0x85, m, 0, 0, 0, 0, 0])?;
        self.send_csum_feature([0x05, m, 0x00, mode.brightness as u8, 0, 0, 0])?;
        let param = match mode.value {
            0x02 => 0x07,
            0x03 | 0x07 => ((mode.speed as u8) << 4) | if mode.color_mode == ModeColorMode::Random { 0x00 } else { 0x07 },
            _ => ((mode.speed as u8) << 4) | if mode.direction == ModeDirection::Down { 0x01 } else { 0x00 },
        };
        self.send_csum_feature([0x05, m, 0x08, param, 0, 0, 0])?;
        if mode.value == 0x02 {
            self.send_csum_feature([0x10, 0x00, 0x18, 0, 0, 0, 0])?;
            let c = mode.colors.first().copied()
                .or_else(|| self.state.colors.first().copied())
                .unwrap_or(RgbColor::WHITE);
            let mut pkt = [0u8; 33];
            pkt[22] = c.r();
            pkt[23] = c.g();
            pkt[24] = c.b();
            pkt[32] = 0xD0;
            self.dev.write(&pkt)?;
        }
        Ok(())
    }
}

pub fn matches_msi_clutch(info: &HidDeviceInfo) -> bool {
    info.vendor_id == MSI_CLUTCH_VID
        && info.product_id == MSI_CLUTCH_GM11_PID
        && (info.interface_number == -1 || info.interface_number == 2)
        && (info.usage_page == 0 || (info.usage_page == 0xFF00 && info.usage == 0xFF00))
}

pub fn detect_msi_clutch(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_msi_clutch(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiClutchController::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Clutch GM11: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Clutch GM11: {e}"),
        }
    }
    found
}
