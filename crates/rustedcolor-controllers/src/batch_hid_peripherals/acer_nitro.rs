use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use std::sync::{Arc, Mutex};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const ACER_ENEC_VID: u16 = 0x0CF2;
pub const ACER_ENEC_PID: u16 = 0x5130;

pub const ACER_NITRO_SPECS: &[HidMatchSpec] = &[HidMatchSpec::page_usage(
    "AcerNitroHidKeyboardController",
    ACER_ENEC_VID,
    ACER_ENEC_PID,
    0xFF5A,
    0x0001,
)];

const ACER_HID_MODE_DIRECT: i32 = 1;
const ACER_HID_MODE_STATIC: i32 = 2;
const ACER_HID_MODE_BREATHING: i32 = 4;
const ACER_HID_MODE_NEON: i32 = 5;
const ACER_HID_MODE_WAVE: i32 = 7;
const ACER_HID_MODE_SHIFTING: i32 = 8;
const ACER_HID_MODE_ZOOM: i32 = 9;
const ACER_HID_MODE_METEOR: i32 = 10;
const ACER_HID_MODE_TWINKLING: i32 = 11;

pub struct AcerNitroSharedDevice {
    dev: Mutex<Box<dyn HidTransport>>,
    location: String,
}

impl AcerNitroSharedDevice {
    pub fn new(dev: Box<dyn HidTransport>, location: String) -> Arc<Self> {
        Arc::new(Self {
            dev: Mutex::new(dev),
            location,
        })
    }

    pub fn set_leds(&self, colors: &[RgbColor], brightness: u8, device_id: u8) -> Result<()> {
        let dev = self.dev.lock().unwrap_or_else(|e| e.into_inner());
        for (idx, &c) in colors.iter().take(4).enumerate() {
            let zone_select = 1u8 << idx;
            let packet = [
                0xA4,
                device_id,
                ACER_HID_MODE_STATIC as u8,
                brightness,
                0,
                1,
                c.r(),
                c.g(),
                c.b(),
                zone_select,
                0,
            ];
            dev.send_feature_report(&packet)?;
        }
        Ok(())
    }

    pub fn set_all_leds(
        &self,
        color: RgbColor,
        brightness: u8,
        speed: u8,
        direction: u8,
        mode: u8,
        device_id: u8,
    ) -> Result<()> {
        let dev = self.dev.lock().unwrap_or_else(|e| e.into_inner());
        let packet = [
            0xA4,
            device_id,
            mode,
            brightness,
            speed,
            direction,
            color.r(),
            color.g(),
            color.b(),
            0x0F,
            0,
        ];
        dev.send_feature_report(&packet)
    }
}

pub struct AcerNitroHidController {
    shared: Arc<AcerNitroSharedDevice>,
    device_id: u8,
    state: ControllerState,
}

impl AcerNitroHidController {
    pub fn open_keyboard(shared: Arc<AcerNitroSharedDevice>) -> Self {
        let location = format!("HID: {}", shared.location);
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: ACER_HID_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: ACER_HID_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: ACER_HID_MODE_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Neon".into(),
                value: ACER_HID_MODE_NEON,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: ACER_HID_MODE_WAVE,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                ..Default::default()
            },
            Mode {
                name: "Shifting".into(),
                value: ACER_HID_MODE_SHIFTING,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                ..Default::default()
            },
            Mode {
                name: "Zoom".into(),
                value: ACER_HID_MODE_ZOOM,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                ..Default::default()
            },
            Mode {
                name: "Meteor".into(),
                value: ACER_HID_MODE_METEOR,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                ..Default::default()
            },
            Mode {
                name: "Twinkling".into(),
                value: ACER_HID_MODE_TWINKLING,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                speed_min: 1,
                speed_max: 9,
                speed: 4,
                ..Default::default()
            },
        ];

        let leds: Vec<Led> = (0..4)
            .map(|i| Led {
                name: format!("Keyboard Backlight Zone {}", i + 1),
                value: i as u32,
            })
            .collect();

        let state = ControllerState {
            name: "Acer Nitro HID Keyboard".into(),
            vendor: "Acer".into(),
            description: "Acer Nitro HID Keyboard Device".into(),
            location,
            device_type: DeviceType::Laptop,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Keyboard Backlight Zone".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 4,
                leds_min: 4,
                leds_max: 4,
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; 4],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Self {
            shared,
            device_id: 0x21,
            state,
        }
    }

    pub fn open_led(shared: Arc<AcerNitroSharedDevice>) -> Self {
        let location = format!("HID: {}", shared.location);
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: ACER_HID_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: ACER_HID_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: ACER_HID_MODE_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                speed_min: 1,
                speed_max: 5,
                speed: 4,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Neon".into(),
                value: ACER_HID_MODE_NEON,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 1,
                speed_max: 5,
                speed: 4,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: "Acer Nitro HID LED Device".into(),
            vendor: "Acer".into(),
            description: "Acer Nitro HID LED Device".into(),
            location,
            device_type: DeviceType::Light,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "LED".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Self {
            shared,
            device_id: 0x65,
            state,
        }
    }
}

impl RgbController for AcerNitroHidController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.value == ACER_HID_MODE_DIRECT {
            self.shared
                .set_leds(&self.state.colors, mode.brightness as u8, self.device_id)
        } else {
            let color = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
            let dir = if mode.flags.contains(ModeFlags::HAS_DIRECTION_LR)
                && mode.direction != ModeDirection::Left
            {
                2
            } else {
                1
            };
            self.shared.set_all_leds(
                color,
                mode.brightness as u8,
                mode.speed as u8,
                dir,
                mode.value as u8,
                self.device_id,
            )
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_acer_nitro(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, ACER_NITRO_SPECS, |dev, info, _spec| {
        let shared = AcerNitroSharedDevice::new(dev, info.path_str.clone());
        vec![
            Box::new(AcerNitroHidController::open_keyboard(Arc::clone(&shared))),
            Box::new(AcerNitroHidController::open_led(shared)),
        ]
    })
}
