use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const HOLTEK_VID: u16 = 0x04D9;
pub const HOLTEK_A070_PID: u16 = 0xA070;
pub const HOLTEK_A1FA_PID: u16 = 0xA1FA;

pub const HOLTEK_A070_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Holtek USB Gaming Mouse",
    HOLTEK_VID,
    HOLTEK_A070_PID,
    1,
    0xFF00,
    2,
)];

#[cfg(target_os = "windows")]
pub const HOLTEK_A1FA_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Holtek Mousemat",
    HOLTEK_VID,
    HOLTEK_A1FA_PID,
    2,
    0xFF00,
    0xFF00,
)];

#[cfg(not(target_os = "windows"))]
pub const HOLTEK_A1FA_SPECS: &[HidMatchSpec] = &[HidMatchSpec::iface(
    "Holtek Mousemat",
    HOLTEK_VID,
    HOLTEK_A1FA_PID,
    2,
)];

pub struct HoltekA070Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HoltekA070Controller {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let state = ControllerState {
            name: name.into(),
            vendor: "Holtek".into(),
            description: "Holtek USB Gaming Mouse Device".into(),
            location,
            serial,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Static".into(),
                    speed: 0x01,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    flags: ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::PerLed,
                    speed_min: 0x02,
                    speed_max: 0x04,
                    speed: 0x03,
                    ..Default::default()
                },
            ],
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Mouse".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for HoltekA070Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        let buf = [0x07, 0x0A, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00];
        self.dev.send_feature_report(&buf)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let spd = self.state.modes[self.state.active_mode].speed as u8;
        let buf = [0x07, 0x0B, 0x01, spd, 0x00, 0x00, 0x00, 0x00];
        self.dev.send_feature_report(&buf)
    }
}

pub struct HoltekA1FAController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HoltekA1FAController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let state = ControllerState {
            name: name.into(),
            vendor: "Holtek".into(),
            description: "Holtek Mousemat Device".into(),
            location,
            serial,
            device_type: DeviceType::Mousemat,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Static".into(),
                    value: 0x00,
                    speed: 0x00,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::PerLed,
                    colors_min: 1,
                    colors_max: 7,
                    colors: vec![RgbColor::BLACK; 7],
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    value: 0x01,
                    flags: ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_RANDOM_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    speed_min: 0,
                    speed_max: 5,
                    speed: 3,
                    colors_min: 1,
                    colors_max: 7,
                    colors: vec![RgbColor::BLACK; 7],
                    ..Default::default()
                },
                Mode {
                    name: "Neon".into(),
                    value: 0x02,
                    flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::None,
                    speed_min: 0,
                    speed_max: 5,
                    speed: 3,
                    ..Default::default()
                },
                Mode {
                    name: "Rainbow".into(),
                    value: 0x03,
                    flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::None,
                    speed_min: 0,
                    speed_max: 5,
                    speed: 3,
                    ..Default::default()
                },
            ],
            active_mode: 0,
            zones: vec![Zone {
                name: "Mousemat".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Mousemat".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for HoltekA1FAController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let preset = if m.color_mode == ModeColorMode::Random {
            0x70
        } else {
            0x00
        };
        let c = self.state.colors[0];
        let buf = [
            0x00,
            0x08,
            m.value as u8,
            0x20,
            m.speed as u8,
            preset,
            c.r(),
            c.g(),
            c.b(),
        ];
        self.dev.send_feature_report(&buf)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_holtek_a070(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, HOLTEK_A070_SPECS, |dev, info, spec| {
        match HoltekA070Controller::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}

pub fn detect_holtek_a1fa(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, HOLTEK_A1FA_SPECS, |dev, info, spec| {
        match HoltekA1FAController::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
