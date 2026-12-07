use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const WUSHI_VID: u16 = 0x306F;
pub const WUSHI_L50_PID: u16 = 0x1234;

pub const WUSHI_SPECS: &[HidMatchSpec] = &[HidMatchSpec::vid_pid(
    "JSAUX RGB Docking Station",
    WUSHI_VID,
    WUSHI_L50_PID,
)];

const WUSHI_MODE_DIRECT: i32 = 1;
const WUSHI_MODE_BREATHING: i32 = 3;
const WUSHI_MODE_RAINBOW_WAVE: i32 = 4;
const WUSHI_MODE_SPECTRUM_CYCLE: i32 = 6;
const WUSHI_MODE_RACE_CYCLE: i32 = 8;
const WUSHI_MODE_STACKING: i32 = 10;

pub struct WushiL50UsbController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl WushiL50UsbController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let leds: Vec<Led> = (1..=4)
            .map(|i| Led {
                name: format!("Dock Zone {i}"),
                value: i - 1,
            })
            .collect();

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Wushi".to_string(),
                description: "Wushi L50 USB RGB Docking Station".to_string(),
                serial,
                location,
                device_type: DeviceType::Accessory,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: WUSHI_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 1,
                        brightness_max: 2,
                        brightness: 2,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: WUSHI_MODE_BREATHING,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 0,
                        speed_max: 4,
                        speed: 2,
                        brightness_min: 1,
                        brightness_max: 2,
                        brightness: 2,
                        ..Default::default()
                    },
                    Mode {
                        name: "Rainbow Wave".to_string(),
                        value: WUSHI_MODE_RAINBOW_WAVE,
                        flags: ModeFlags::HAS_DIRECTION_LR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        direction: ModeDirection::Left,
                        speed_min: 0,
                        speed_max: 4,
                        speed: 2,
                        brightness_min: 1,
                        brightness_max: 2,
                        brightness: 2,
                        ..Default::default()
                    },
                    Mode {
                        name: "Spectrum Cycle".to_string(),
                        value: WUSHI_MODE_SPECTRUM_CYCLE,
                        flags: ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        speed_min: 0,
                        speed_max: 4,
                        speed: 2,
                        brightness_min: 1,
                        brightness_max: 2,
                        brightness: 2,
                        ..Default::default()
                    },
                    Mode {
                        name: "Race Cycle".to_string(),
                        value: WUSHI_MODE_RACE_CYCLE,
                        flags: ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        speed_min: 0,
                        speed_max: 4,
                        speed: 2,
                        brightness_min: 1,
                        brightness_max: 2,
                        brightness: 2,
                        ..Default::default()
                    },
                    Mode {
                        name: "Stacking".to_string(),
                        value: WUSHI_MODE_STACKING,
                        flags: ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        speed_min: 0,
                        speed_max: 4,
                        speed: 2,
                        brightness_min: 1,
                        brightness_max: 2,
                        brightness: 2,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Dock".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 4,
                    leds_max: 4,
                    leds_count: 4,
                    ..Default::default()
                }],
                leds,
                colors: vec![RgbColor::BLACK; 4],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_packet(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mut buf = [0u8; 65];
        #[cfg(target_os = "windows")]
        let offset = {
            buf[0] = 0xCC;
            1usize
        };
        #[cfg(not(target_os = "windows"))]
        let offset = 0usize;

        buf[offset] = 0x16;
        buf[offset + 1] = mode.value as u8;
        buf[offset + 2] = if mode.flags.contains(ModeFlags::HAS_SPEED) {
            mode.speed.min(4) as u8
        } else {
            0
        };
        buf[offset + 3] = if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            mode.brightness.clamp(1, 2) as u8
        } else {
            0
        };

        if mode.color_mode == ModeColorMode::PerLed {
            for (i, c) in self.state.colors.iter().take(4).enumerate() {
                buf[offset + 4 + i * 3] = c.r();
                buf[offset + 5 + i * 3] = c.g();
                buf[offset + 6 + i * 3] = c.b();
            }
        } else if mode.color_mode == ModeColorMode::ModeSpecific
            && let Some(c) = mode.colors.first()
        {
            buf[offset + 4] = c.r();
            buf[offset + 5] = c.g();
            buf[offset + 6] = c.b();
        }

        if mode.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
            if mode.direction == ModeDirection::Left {
                buf[offset + 0x11] = 1;
                buf[offset + 0x12] = 0;
            } else {
                buf[offset + 0x11] = 0;
                buf[offset + 0x12] = 1;
            }
        }

        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for WushiL50UsbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_packet()
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.send_packet()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.send_packet()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_packet()
    }
}

pub fn detect_wushi_l50(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, WUSHI_SPECS, |dev, info, spec| {
        match WushiL50UsbController::open(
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
