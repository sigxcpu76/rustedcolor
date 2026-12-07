use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const N5312A_VID: u16 = 0x4E53;
pub const N5312A_PID: u16 = 0x5406;

pub const N5312A_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "N5312A USB Optical Mouse",
    N5312A_VID,
    N5312A_PID,
    1,
    0xFF01,
    0x01,
)];

const N5312A_MODE_BREATHING: i32 = 0x00;
const N5312A_MODE_SINGLE_BREATH: i32 = 0x01;
const N5312A_MODE_DIRECT: i32 = 0x02;
const N5312A_MODE_OFF: i32 = 0x03;

pub struct N5312AController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl N5312AController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut init = [0u8; 8];
        init[0] = 0x07;
        init[1] = 0xA0;
        dev.send_feature_report(&init)?;

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Unknown".to_string(),
                description: "N5312A USB Optical Mouse".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: N5312A_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0x0A,
                        brightness_max: 0x64,
                        brightness: 0x64,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: N5312A_MODE_BREATHING,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 1,
                        speed_max: 10,
                        speed: 5,
                        brightness_min: 0x0A,
                        brightness_max: 0x64,
                        brightness: 0x64,
                        ..Default::default()
                    },
                    Mode {
                        name: "Single Breath".to_string(),
                        value: N5312A_MODE_SINGLE_BREATH,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 1,
                        speed_max: 10,
                        speed: 5,
                        brightness_min: 0x0A,
                        brightness_max: 0x64,
                        brightness: 0x64,
                        ..Default::default()
                    },
                    Mode {
                        name: "Off".to_string(),
                        value: N5312A_MODE_OFF,
                        flags: ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Mouse".to_string(),
                    zone_type: ZoneType::Linear,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "LED 1".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_color(&self, color: RgbColor) -> Result<()> {
        let buf = [0x07, 0x0B, 0x01, color.r(), color.g(), color.b(), 0x00, 0x00];
        self.dev.send_feature_report(&buf)
    }

    fn send_mode_and_color(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let color = if mode.color_mode == ModeColorMode::PerLed {
            self.state.colors[0]
        } else if mode.color_mode == ModeColorMode::ModeSpecific {
            mode.colors.first().copied().unwrap_or(RgbColor::BLACK)
        } else {
            RgbColor::BLACK
        };
        self.send_color(color)?;
        let buf = [
            0x07,
            0x0A,
            mode.value as u8,
            0x01,
            0x01,
            0x01,
            mode.speed.clamp(1, 10) as u8,
            mode.brightness.clamp(0x0A, 0x64) as u8,
        ];
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for N5312AController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_color(self.state.colors[0])
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_mode_and_color()
    }
}

pub fn detect_n5312a(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, N5312A_SPECS, |dev, info, spec| {
        match N5312AController::open(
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
