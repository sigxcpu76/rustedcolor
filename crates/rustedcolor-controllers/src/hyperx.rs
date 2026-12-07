use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const HYPERX_VID: u16 = 0x0951;
pub const HP_HYPERX_VID: u16 = 0x03F0;

struct HyperXSpec {
    vid: u16,
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    leds: u32,
}

const HYPERX_DEVICES: &[HyperXSpec] = &[
    HyperXSpec { vid: HYPERX_VID, pid: 0x16D3, name: "HyperX Pulsefire Surge", device_type: DeviceType::Mouse, leds: 32 },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16DF, name: "HyperX Pulsefire FPS Pro", device_type: DeviceType::Mouse, leds: 1 },
    HyperXSpec { vid: HYPERX_VID, pid: 0x1727, name: "HyperX Pulsefire Haste", device_type: DeviceType::Mouse, leds: 1 },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0F8F, name: "HyperX Pulsefire Haste 2", device_type: DeviceType::Mouse, leds: 1 },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E5, name: "HyperX Alloy Origins", device_type: DeviceType::Keyboard, leds: 104 },
];

pub struct HyperXController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HyperXController {
    fn open(dev: Box<dyn HidTransport>, spec: &HyperXSpec, location: String) -> Result<Self> {
        let mut state = ControllerState {
            name: spec.name.into(),
            vendor: "HyperX".into(),
            description: "HyperX USB HID Device".into(),
            location,
            device_type: spec.device_type,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "All LEDs".into(),
                zone_type: if spec.leds > 1 { ZoneType::Linear } else { ZoneType::Single },
                start_idx: 0,
                leds_count: spec.leds,
                leds_min: spec.leds,
                leds_max: spec.leds,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for HyperXController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut pkt = [0u8; 65];
        pkt[0] = 0x00;
        pkt[1] = 0x14; // Direct color update
        pkt[2] = 0x00;
        let count = self.state.colors.len().min(19);
        pkt[3] = count as u8;
        for (i, c) in self.state.colors.iter().take(count).enumerate() {
            pkt[4 + i * 3] = c.r();
            pkt[5 + i * 3] = c.g();
            pkt[6 + i * 3] = c.b();
        }
        self.dev.send_feature_report(&pkt)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_hyperx(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some(spec) = HYPERX_DEVICES
            .iter()
            .find(|s| s.vid == info.vendor_id && s.pid == info.product_id)
        else {
            continue;
        };
        if info.interface_number != 1 && info.interface_number != 2 {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match HyperXController::open(Box::new(dev), spec, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
