use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const MSI_3ZONE_VID: u16 = 0x1770;
pub const MSI_3ZONE_PID: u16 = 0xFF00;

pub const MSI_3ZONE_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(MSI_3ZONE_VID), Some(MSI_3ZONE_PID))];

pub struct Msi3ZoneController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl Msi3ZoneController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let zones = vec![
            Zone { name: "Keyboard".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 3, leds_min: 3, leds_max: 3, ..Default::default() },
            Zone { name: "Aux".into(), zone_type: ZoneType::Single, start_idx: 3, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
        ];
        let leds = ["Left", "Middle", "Right", "Aux"]
            .into_iter()
            .enumerate()
            .map(|(i, n)| Led { name: n.into(), value: i as u32 })
            .collect();
        let state = ControllerState {
            name: "MSI 3-Zone Laptop".into(),
            vendor: "MSI".into(),
            description: "MSI 3-Zone Laptop Keyboard".into(),
            location,
            device_type: DeviceType::Keyboard,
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
            colors: vec![RgbColor::BLACK; 4],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for Msi3ZoneController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for region in 1u8..=7 {
            let c = if region <= 3 {
                self.state.colors.get((region - 1) as usize).copied().unwrap_or(RgbColor::BLACK)
            } else {
                self.state.colors.get(3).copied().unwrap_or(RgbColor::BLACK)
            };
            self.dev.send_feature_report(&[0x01, 0x02, 0x40, region, c.r(), c.g(), c.b(), 0xEC])?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_msi_3zone(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != MSI_3ZONE_VID || info.product_id != MSI_3ZONE_PID {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match Msi3ZoneController::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI 3-Zone: {e}"),
            },
            Err(e) => warn!("Failed to open MSI 3-Zone: {e}"),
        }
    }
    found
}
