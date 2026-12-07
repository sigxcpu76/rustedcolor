use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const LAVIEW_VID: u16 = 0x22D4;
pub const GLORIOUS_MODEL_I_PID: u16 = 0x1503;

pub const LAVIEW_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Glorious Model I",
    LAVIEW_VID,
    GLORIOUS_MODEL_I_PID,
    1,
    0xFF01,
    0x02,
)];

const LAVIEW_MODE_OFF: i32 = 0x00;
const LAVIEW_MODE_CUSTOM: i32 = 0x01;
const LAVIEW_MODE_FLASHING: i32 = 0x02;
const LAVIEW_MODE_BREATHING: i32 = 0x04;
const LAVIEW_MODE_SPECTRUM_CYCLE: i32 = 0x06;
const LAVIEW_MODE_RAINBOW_WAVE: i32 = 0x10;
const LAVIEW_MODE_CHASE: i32 = 0x11;
const LAVIEW_MODE_WAVE: i32 = 0x14;
const LAVIEW_MODE_SPECTRUM_BREATHING: i32 = 0x15;

const DEFAULT_PALETTE: [u8; 21] = [
    0xFF, 0x00, 0x00, 0xFF, 0xA5, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x7F, 0xFF, 0x00,
    0x00, 0xFF, 0x8B, 0x00, 0xFF,
];

pub struct LaviewController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LaviewController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Glorious".to_string(),
                description: "Laview Technology Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Custom".to_string(),
                        value: LAVIEW_MODE_CUSTOM,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Flashing".to_string(),
                        value: LAVIEW_MODE_FLASHING,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::None,
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Chase".to_string(),
                        value: LAVIEW_MODE_CHASE,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::None,
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Wave".to_string(),
                        value: LAVIEW_MODE_WAVE,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::None,
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Spectrum Cycle".to_string(),
                        value: LAVIEW_MODE_SPECTRUM_CYCLE,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::None,
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: LAVIEW_MODE_BREATHING,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Spectrum Breathing".to_string(),
                        value: LAVIEW_MODE_SPECTRUM_BREATHING,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::None,
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Rainbow Wave".to_string(),
                        value: LAVIEW_MODE_RAINBOW_WAVE,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::None,
                        speed_min: 1,
                        speed_max: 100,
                        speed: 50,
                        brightness_min: 0,
                        brightness_max: 100,
                        brightness: 50,
                        ..Default::default()
                    },
                    Mode {
                        name: "Off".to_string(),
                        value: LAVIEW_MODE_OFF,
                        flags: ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Mouse".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "LED".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_packet(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mut buf = [0u8; 64];
        buf[0] = 0xA1;
        buf[1] = 0x0C;
        buf[5] = 0x01;
        buf[16] = mode.value as u8;
        if mode.value == LAVIEW_MODE_CUSTOM {
            let c = self.state.colors[0];
            buf[17] = c.r();
            buf[18] = c.g();
            buf[19] = c.b();
        } else if mode.value == LAVIEW_MODE_BREATHING {
            let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
            buf[17] = c.r();
            buf[18] = c.g();
            buf[19] = c.b();
        } else {
            buf[17..38].copy_from_slice(&DEFAULT_PALETTE);
        }
        buf[56] = mode.brightness.min(64) as u8;
        buf[58] = mode.speed.min(64) as u8;
        buf[60] = 0x00;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for LaviewController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_packet()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_packet()
    }
}

pub fn detect_laview(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, LAVIEW_SPECS, |dev, info, spec| {
        match LaviewController::open(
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
