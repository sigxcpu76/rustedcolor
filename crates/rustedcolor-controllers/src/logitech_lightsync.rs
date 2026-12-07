use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const LOGITECH_VID: u16 = 0x046D;

struct LogitechDeviceSpec {
    pid: u16,
    name: &'static str,
    zones: &'static [&'static str],
    feature_idx: u8,
}

const LOGITECH_DEVICES: &[LogitechDeviceSpec] = &[
    LogitechDeviceSpec { pid: 0xC084, name: "Logitech G203 Prodigy", zones: &["Primary"], feature_idx: 0x0E },
    LogitechDeviceSpec { pid: 0xC092, name: "Logitech G203 Lightsync", zones: &["Left", "Center", "Right"], feature_idx: 0x0E },
    LogitechDeviceSpec { pid: 0xC08B, name: "Logitech G502 HERO", zones: &["DPI", "Logo"], feature_idx: 0x0E },
    LogitechDeviceSpec { pid: 0xC083, name: "Logitech G403 Prodigy", zones: &["Scroll Wheel", "Logo"], feature_idx: 0x0E },
    LogitechDeviceSpec { pid: 0xC086, name: "Logitech G Pro Gaming Mouse", zones: &["Logo"], feature_idx: 0x0E },
];

const MODE_DIRECT: i32 = 0x01;
const MODE_OFF: i32 = 0x00;
const MODE_CYCLE: i32 = 0x02;
const MODE_BREATHING: i32 = 0x03;

pub struct LogitechLightsyncController {
    dev: Box<dyn HidTransport>,
    feature_idx: u8,
    state: ControllerState,
}

impl LogitechLightsyncController {
    fn open(dev: Box<dyn HidTransport>, spec: &LogitechDeviceSpec, location: String) -> Result<Self> {
        let zones: Vec<Zone> = spec
            .zones
            .iter()
            .enumerate()
            .map(|(i, &zname)| Zone {
                name: zname.into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            })
            .collect();
        let leds: Vec<Led> = spec
            .zones
            .iter()
            .enumerate()
            .map(|(i, &zname)| Led {
                name: zname.into(),
                value: i as u32,
            })
            .collect();
        let led_count = leds.len();

        let state = ControllerState {
            name: spec.name.into(),
            vendor: "Logitech".into(),
            description: "Logitech Lightsync HID++ 2.0 Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Direct".into(),
                    value: MODE_DIRECT,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Off".into(),
                    value: MODE_OFF,
                    flags: ModeFlags::empty(),
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Spectrum Cycle".into(),
                    value: MODE_CYCLE,
                    flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                    speed_min: 20000,
                    speed_max: 1000,
                    speed: 5000,
                    brightness_min: 0,
                    brightness_max: 100,
                    brightness: 100,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    value: MODE_BREATHING,
                    flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    speed_min: 20000,
                    speed_max: 1000,
                    speed: 5000,
                    brightness_min: 0,
                    brightness_max: 100,
                    brightness: 100,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; led_count],
        };
        info!("Initialized {}", state.name);
        Ok(Self {
            dev,
            feature_idx: spec.feature_idx,
            state,
        })
    }

    fn send_hidpp_rgb(&self, zone_idx: u8, mode: u8, color: RgbColor, speed: u16, brightness: u8) -> Result<()> {
        let mut pkt = [0u8; 20];
        pkt[0] = 0x11; // HID++ 2.0 long report
        pkt[1] = 0xFF; // device index
        pkt[2] = self.feature_idx;
        pkt[3] = 0x3A; // set_led_effect
        pkt[4] = zone_idx;
        pkt[5] = mode;
        pkt[6] = color.r();
        pkt[7] = color.g();
        pkt[8] = color.b();
        pkt[9] = (speed >> 8) as u8;
        pkt[10] = (speed & 0xFF) as u8;
        pkt[11] = brightness;
        self.dev.write(&pkt)?;
        Ok(())
    }
}

impl RgbController for LogitechLightsyncController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        for (i, &c) in self.state.colors.iter().enumerate() {
            self.send_hidpp_rgb(
                i as u8,
                mode.value as u8,
                c,
                mode.speed as u16,
                mode.brightness.min(100) as u8,
            )?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_logitech_lightsync(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != LOGITECH_VID {
            continue;
        }
        let Some(spec) = LOGITECH_DEVICES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if info.usage_page != 0 && info.usage_page != 0xFF00 {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match LogitechLightsyncController::open(
                Box::new(dev),
                spec,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
