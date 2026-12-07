use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const TECKNET_VID: u16 = 0x04D9;
pub const TECKNET_M008_PID: u16 = 0xFC05;

pub const TECKNET_SPECS: &[HidMatchSpec] = &[HidMatchSpec::page_usage(
    "Tecknet M008",
    TECKNET_VID,
    TECKNET_M008_PID,
    0xFFA0,
    0x0001,
)];

const TECKNET_MODE_DIRECT: i32 = 0x00;
const TECKNET_MODE_BREATHING: i32 = 0x01;
const TECKNET_MODE_OFF: i32 = 0xFF;

const BREATHING_SPEEDS: [u8; 4] = [0x00, 0x06, 0x03, 0x01];

pub struct TecknetController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl TecknetController {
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
                vendor: "Tecknet".to_string(),
                description: "Tecknet M008".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: TECKNET_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 1,
                        brightness_max: 255,
                        brightness: 255,
                        ..Default::default()
                    },
                    Mode {
                        name: "Off".to_string(),
                        value: TECKNET_MODE_OFF,
                        flags: ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: TECKNET_MODE_BREATHING,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 1,
                        speed_max: 3,
                        speed: 2,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Logo".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "Logo".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_state(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let c = self.state.colors[0];
        let (brightness, speed_val) = match mode.value {
            TECKNET_MODE_OFF => (0x00u8, 0x00u8),
            TECKNET_MODE_BREATHING => {
                let s = BREATHING_SPEEDS[(mode.speed as usize).clamp(1, 3)];
                (0x00u8, s)
            }
            _ => (mode.brightness.clamp(1, 255) as u8, 0x00u8),
        };
        let mut buf = [0u8; 16];
        buf[0] = 0x02;
        buf[1] = 0x04;
        buf[2] = 255 - c.r();
        buf[3] = 255 - c.g();
        buf[4] = 255 - c.b();
        buf[5] = brightness;
        buf[6] = speed_val;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for TecknetController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_state()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_state()
    }
}

pub fn detect_tecknet(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, TECKNET_SPECS, |dev, info, spec| {
        match TecknetController::open(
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
