use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const ARESON_VID: u16 = 0x25A7;

pub const ARESON_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::ipu("ZET GAMING Edge Air Pro (Wireless)", ARESON_VID, 0xFA3F, 1, 0xFF02, 2),
    HidMatchSpec::ipu("ZET GAMING Edge Air Pro", ARESON_VID, 0xFA40, 1, 0xFF02, 2),
    HidMatchSpec::ipu("ZET GAMING Edge Air Elit (Wireless)", ARESON_VID, 0xFA48, 1, 0xFF02, 2),
    HidMatchSpec::ipu("ZET GAMING Edge Air Elit", ARESON_VID, 0xFA49, 1, 0xFF02, 2),
    HidMatchSpec::ipu("Redragon M914 NIX (Wireless)", ARESON_VID, 0xFA7C, 1, 0xFF02, 2),
    HidMatchSpec::ipu("Redragon M914 NIX", ARESON_VID, 0xFA7B, 1, 0xFF02, 2),
    HidMatchSpec::ipu("Redragon M901P-KS", ARESON_VID, 0xFA08, 1, 0xFF02, 2),
    HidMatchSpec::ipu("Redragon M901P-KS (Wireless)", ARESON_VID, 0xFA07, 1, 0xFF02, 2),
];

const ARESON_RAINBOW_WAVE: i32 = 0x00;
const ARESON_BREATHING: i32 = 0x01;
const ARESON_STATIC: i32 = 0x02;
const ARESON_SPECTRUM_CYCLE: i32 = 0x03;
const ARESON_OFF: i32 = 0x04;
const ARESON_SINGLE_COLOR_WAVE: i32 = 0x05;
const ARESON_BREATHING_COLORFUL: i32 = 0x07;

pub struct AresonController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AresonController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let modes = vec![
            Mode {
                name: "Static".into(),
                value: ARESON_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 10,
                brightness: 10,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: ARESON_RAINBOW_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness_min: 1,
                brightness_max: 10,
                brightness: 10,
                speed_min: 1,
                speed_max: 10,
                speed: 10,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: ARESON_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 10,
                brightness: 10,
                speed_min: 1,
                speed_max: 10,
                speed: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: ARESON_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness_min: 1,
                brightness_max: 10,
                brightness: 10,
                speed_min: 1,
                speed_max: 10,
                speed: 10,
                ..Default::default()
            },
            Mode {
                name: "Single Color Wave".into(),
                value: ARESON_SINGLE_COLOR_WAVE,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 10,
                brightness: 10,
                speed_min: 1,
                speed_max: 10,
                speed: 10,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Colorful Breathing".into(),
                value: ARESON_BREATHING_COLORFUL,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness_min: 1,
                brightness_max: 10,
                brightness: 10,
                speed_min: 1,
                speed_max: 10,
                speed: 10,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: ARESON_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: name.into(),
            vendor: "Areson".into(),
            description: "Areson mouse".into(),
            location,
            serial,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "LED 1".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn speed_value(speed: u32, mode_value: i32) -> u8 {
        const HIGH: [u8; 10] = [0xFF, 0xE6, 0xD2, 0xBE, 0xAA, 0x96, 0x82, 0x6E, 0x46, 0x28];
        const LOW: [u8; 10] = [0x2D, 0x28, 0x23, 0x1E, 0x19, 0x13, 0x0F, 0x0A, 0x05, 0x03];
        let idx = speed.clamp(1, 10) as usize - 1;
        match mode_value {
            ARESON_BREATHING
            | ARESON_SPECTRUM_CYCLE
            | ARESON_SINGLE_COLOR_WAVE
            | ARESON_BREATHING_COLORFUL => HIGH[idx],
            ARESON_RAINBOW_WAVE => LOW[idx],
            _ => 0,
        }
    }
}

impl RgbController for AresonController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        const BRIGHTNESS_VALUES: [u8; 10] =
            [0x19, 0x32, 0x4B, 0x64, 0x7D, 0x96, 0xAF, 0xC8, 0xE1, 0xFF];
        let m = &self.state.modes[self.state.active_mode];
        let color = if m.flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
            self.state.colors[0]
        } else {
            RgbColor::BLACK
        };

        let mut buf = [0u8; 17];
        buf[0x00] = 0x08;
        buf[0x01] = 0x07;
        buf[0x04] = 0xA0;
        buf[0x05] = 0x07;
        buf[0x06] = m.value as u8;
        buf[0x07] = color.r();
        buf[0x08] = color.g();
        buf[0x09] = color.b();
        buf[0x0A] = Self::speed_value(m.speed, m.value);
        if m.value != ARESON_OFF {
            let b_idx = m.brightness.clamp(1, 10) as usize - 1;
            buf[0x0B] = BRIGHTNESS_VALUES[b_idx];
        }
        buf[0x0C] = 0x55u8
            .wrapping_sub(buf[0x06])
            .wrapping_sub(buf[0x07])
            .wrapping_sub(buf[0x08])
            .wrapping_sub(buf[0x09])
            .wrapping_sub(buf[0x0A])
            .wrapping_sub(buf[0x0B]);
        buf[0x10] = 0x4A;

        self.dev.send_feature_report(&buf)
    }
}

pub fn detect_areson(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, ARESON_SPECS, |dev, info, spec| {
        match AresonController::open(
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
