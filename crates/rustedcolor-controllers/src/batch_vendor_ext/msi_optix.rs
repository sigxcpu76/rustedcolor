use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const MSI_VID: u16 = 0x1462;
pub const MSI_OPTIX_PID: u16 = 0x3FA4;

pub const MSI_OPTIX_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(MSI_VID), Some(MSI_OPTIX_PID))];

pub struct MsiOptixController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl MsiOptixController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let mk = |name: &str, value: i32, per_led: bool, has_color: bool| Mode {
            name: name.into(),
            value,
            flags: if per_led {
                ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS
            } else if has_color {
                ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS
            } else {
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS
            },
            speed_max: 0x02,
            speed: 0x01,
            brightness_max: 0x64,
            brightness: 0x64,
            colors_min: if has_color { 1 } else { 0 },
            colors_max: if has_color { 1 } else { 0 },
            colors: if has_color { vec![RgbColor::WHITE] } else { vec![] },
            color_mode: if per_led { ModeColorMode::PerLed } else if has_color { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            ..Default::default()
        };

        let modes = vec![
            mk("Direct", 0x01, true, false),
            mk("Static", 0x01, false, true),
            mk("Off", 0x00, false, false),
            mk("Rainbow", 0x0F, false, false),
            mk("Meteor", 0x07, false, true),
            mk("Stack", 0x08, false, true),
            mk("Breathing", 0x02, false, true),
            mk("Flashing", 0x03, false, true),
            mk("Double Flashing", 0x04, false, true),
            mk("Lightning", 0x05, false, true),
            mk("Rainbow Wave", 0x1A, false, false),
        ];

        let mut state = ControllerState {
            name: "MSI Optix".into(),
            vendor: "MSI".into(),
            description: "MSI Optix Monitor HID".into(),
            location,
            device_type: DeviceType::Monitor,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Backside".into(),
                zone_type: ZoneType::Linear,
                leds_count: 12,
                leds_min: 12,
                leds_max: 12,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for MsiOptixController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        let is_direct = self.state.active_mode == 0;
        let c = if is_direct {
            self.state.colors.first().copied().unwrap_or(RgbColor::WHITE)
        } else {
            mode.colors.first().copied().unwrap_or(RgbColor::WHITE)
        };
        let mut pkt = [0u8; 168];
        pkt[0] = 0x72;
        let flag = if matches!(mode.value, 0x01..=0x05 | 0x07 | 0x08 | 0x0F..=0x12 | 0x18) { 0x80 } else { 0x00 };
        for off in [1usize, 12] {
            pkt[off] = mode.value as u8;
            pkt[off + 1] = c.r();
            pkt[off + 2] = c.g();
            pkt[off + 3] = c.b();
            pkt[off + 4] = mode.speed as u8;
            pkt[off + 5] = mode.brightness as u8;
            pkt[off + 7] = 0xFF;
            pkt[off + 9] = flag;
        }
        if is_direct {
            for (i, col) in self.state.colors.iter().take(12).enumerate() {
                pkt[95 + i * 3] = col.r();
                pkt[96 + i * 3] = col.g();
                pkt[97 + i * 3] = col.b();
            }
        } else {
            for i in 0..48 {
                pkt[23 + i * 3] = c.r();
                pkt[24 + i * 3] = c.g();
                pkt[25 + i * 3] = c.b();
            }
        }
        self.dev.send_feature_report(&pkt)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn matches_msi_optix(info: &HidDeviceInfo) -> bool {
    info.vendor_id == MSI_VID
        && info.product_id == MSI_OPTIX_PID
        && (info.interface_number == -1 || info.interface_number == 0)
        && (info.usage_page == 0 || (info.usage_page == 0xFF00 && info.usage == 1))
}

pub fn detect_msi_optix(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_msi_optix(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiOptixController::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Optix: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Optix: {e}"),
        }
    }
    found
}
