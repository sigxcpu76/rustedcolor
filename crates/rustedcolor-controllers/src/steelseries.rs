use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const STEELSERIES_VID: u16 = 0x1038;

struct SteelSeriesSpec {
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    zones: &'static [&'static str],
}

const STEELSERIES_DEVICES: &[SteelSeriesSpec] = &[
    SteelSeriesSpec { pid: 0x1824, name: "SteelSeries Rival 3", device_type: DeviceType::Mouse, zones: &["Front", "Middle", "Rear"] },
    SteelSeriesSpec { pid: 0x1836, name: "SteelSeries Aerox 3", device_type: DeviceType::Mouse, zones: &["Front", "Middle", "Rear"] },
    SteelSeriesSpec { pid: 0x1729, name: "SteelSeries Rival 110", device_type: DeviceType::Mouse, zones: &["Logo"] },
    SteelSeriesSpec { pid: 0x1724, name: "SteelSeries Rival 600", device_type: DeviceType::Mouse, zones: &["Wheel", "Logo", "Left Strip", "Right Strip"] },
    SteelSeriesSpec { pid: 0x150D, name: "SteelSeries QcK Prism Cloth", device_type: DeviceType::Mousemat, zones: &["Zone 1", "Zone 2"] },
];

pub struct SteelSeriesController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SteelSeriesController {
    fn open(dev: Box<dyn HidTransport>, spec: &SteelSeriesSpec, location: String) -> Result<Self> {
        let zones: Vec<Zone> = spec
            .zones
            .iter()
            .enumerate()
            .map(|(i, &z)| Zone {
                name: z.into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            })
            .collect();
        let leds: Vec<Led> = spec
            .zones
            .iter()
            .enumerate()
            .map(|(i, &z)| Led { name: z.into(), value: i as u32 })
            .collect();
        let count = leds.len();

        let state = ControllerState {
            name: spec.name.into(),
            vendor: "SteelSeries".into(),
            description: "SteelSeries Rival/Aerox HID Device".into(),
            location,
            device_type: spec.device_type,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; count],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for SteelSeriesController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for (i, &c) in self.state.colors.iter().enumerate() {
            let mut pkt = [0u8; 65];
            pkt[0] = 0x00;
            pkt[1] = 0x0A; // Set LED color
            pkt[2] = 0x00;
            pkt[3] = 1u8 << (i.min(7));
            pkt[4] = c.r();
            pkt[5] = c.g();
            pkt[6] = c.b();
            self.dev.send_feature_report(&pkt)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let mut pkt = [0u8; 65];
        pkt[1] = 0x09; // Save to flash
        self.dev.send_feature_report(&pkt)
    }
}

pub fn detect_steelseries(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != STEELSERIES_VID {
            continue;
        }
        let Some(spec) = STEELSERIES_DEVICES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if info.interface_number != 0 && info.interface_number != 3 {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match SteelSeriesController::open(Box::new(dev), spec, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
