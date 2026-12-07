use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const AOC_VID: u16 = 0x3938;
pub const AOC_GK500_PID: u16 = 0x1178;
pub const AOC_GK500_PID_2: u16 = 0x1229;
pub const AOC_GM500_PID: u16 = 0x1179;
pub const AOC_AMM700_PID: u16 = 0x1162;

pub const AOC_KEYBOARD_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::page_usage("AOC GK500", AOC_VID, AOC_GK500_PID, 0xFF19, 0xFF19),
    HidMatchSpec::page_usage("AOC GK500", AOC_VID, AOC_GK500_PID_2, 0xFF19, 0xFF19),
];

pub const AOC_MOUSE_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "AOC GM500",
    AOC_VID,
    AOC_GM500_PID,
    1,
    0xFF19,
    0xFF19,
)];

pub const AOC_MOUSEMAT_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "AOC AGON AMM700",
    AOC_VID,
    AOC_AMM700_PID,
    1,
    0xFF19,
    0xFF19,
)];

// AOC GK500 ANSI QWERTY Full 104-key layout (KeyboardLayoutManager KEYBOARD_LAYOUT_ANSI_QWERTY FULL + aoc_keyboard_offset_values)
const NA: u32 = u32::MAX;

#[rustfmt::skip]
const AOC_KB_MATRIX_MAP: [u32; 6 * 21] = [
    0,  NA, 1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, 14, 15, NA, NA, NA, NA,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57,
    58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, NA, 70, NA, NA, NA, 71, 72, 73, NA,
    74, NA, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, NA, 85, NA, 86, NA, 87, 88, 89, 90,
    91, 92, 93, NA, NA, NA, 94, NA, NA, NA, 95, 96, 97, 98, 99, 100, 101, NA, 102, 103, NA,
];

#[rustfmt::skip]
const AOC_KB_LED_VALUES: [u32; 104] = [
    90, 92, 77, 63, 79, 94, 81, 96, 82, 83, 98, 40, 55, 85, 100, 104,
    75, 76, 91, 62, 48, 64, 50, 65, 66, 67, 97, 68, 84, 70, 59, 74, 89, 58, 73, 88, 103,
    60, 61, 47, 78, 33, 49, 35, 80, 51, 52, 53, 69, 99, 25, 44, 29, 14, 43, 28, 13, 102,
    45, 46, 32, 93, 18, 34, 20, 95, 36, 37, 38, 54, 10, 57, 72, 87,
    30, 31, 17, 2,  3,  19, 5,  6,  21, 22, 23, 39, 11, 42, 27, 12, 101,
    15, 0,  1,  4,  7,  8,  24, 9,  26, 41, 56, 71, 86,
];

const AOC_KB_LED_NAMES: [&str; 104] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7,
    KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN,
    KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3,
    KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS,
    KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP,
    KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I,
    KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH,
    KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8,
    KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS, KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D,
    KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE,
    KEY_EN_ANSI_ENTER, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_LEFT_SHIFT,
    KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA,
    KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1,
    KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER, KEY_EN_LEFT_CONTROL,
    KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION,
    KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
    KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

pub struct AOCKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AOCKeyboardController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let modes = vec![
            Mode {
                name: "Static".into(),
                value: 0x00,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: 0x00,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x01,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "React".into(),
                value: 0x02,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Ripple".into(),
                value: 0x04,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Radar".into(),
                value: 0x05,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Fireworks".into(),
                value: 0x06,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: 0x07,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: 0x08,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: 0x08,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Concentric Circles".into(),
                value: 0x0A,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "W Wave".into(),
                value: 0x0B,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: 0x09,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                ..Default::default()
            },
        ];

        let leds = AOC_KB_LED_NAMES
            .iter()
            .zip(AOC_KB_LED_VALUES.iter())
            .map(|(&n, &v)| Led {
                name: n.into(),
                value: v,
            })
            .collect();

        let state = ControllerState {
            name: name.into(),
            vendor: "AOC".into(),
            description: "AOC Keyboard Device".into(),
            location,
            serial,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: ZONE_EN_KEYBOARD.into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: 104,
                leds_min: 104,
                leds_max: 104,
                matrix_map: Some(make_matrix_map(6, 21, &AOC_KB_MATRIX_MAP)),
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; 104],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_start(&self) -> Result<()> {
        let mut buf = [0u8; 64];
        buf[0] = 0x09;
        buf[1] = 0x21;
        self.dev.write(&buf)?;
        Ok(())
    }

    fn send_end(&self) -> Result<()> {
        let mut buf = [0u8; 64];
        buf[0] = 0x09;
        buf[1] = 0x22;
        self.dev.write(&buf)?;
        Ok(())
    }

    fn send_custom_packet(&self, color_data: &[RgbColor; 120]) -> Result<()> {
        let mut buf = [0u8; 361];
        buf[0] = 0x20;
        for (i, &c) in color_data.iter().enumerate() {
            buf[i + 1] = c.r();
            buf[i + 121] = c.g();
            buf[i + 241] = c.b();
        }
        self.dev.send_feature_report(&buf)
    }

    fn send_lighting_config_packet(
        &self,
        mode: u8,
        random: u8,
        brightness: u8,
        speed: u8,
        direction: u8,
        color: RgbColor,
    ) -> Result<()> {
        let mut buf = [0u8; 117];
        buf[0] = 0x14;
        buf[1] = 0x01;
        buf[6] = mode;
        let base = 0x07 + 9 * (mode as usize);
        if base + 6 < 115 {
            buf[base] = color.r();
            buf[base + 1] = color.g();
            buf[base + 2] = color.b();
            buf[base + 3] = random;
            buf[base + 4] = direction;
            buf[base + 5] = speed;
            buf[base + 6] = brightness;
        }
        let mut checksum: u16 = 0x4A9E;
        for &b in &buf[..115] {
            checksum = checksum.wrapping_add(b as u16);
        }
        buf[115] = (checksum & 0xFF) as u8;
        buf[116] = (checksum >> 8) as u8;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for AOCKeyboardController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0x09 {
            let mut color_buf = [RgbColor::BLACK; 120];
            for (i, led) in self.state.leds.iter().enumerate() {
                let slot = (led.value as usize).min(119);
                color_buf[slot] = self.state.colors[i];
            }
            self.send_start()?;
            self.send_custom_packet(&color_buf)?;
            self.send_end()
        } else {
            self.device_update_mode()
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let aoc_direction = if m.direction == ModeDirection::Left {
            1
        } else {
            0
        };
        let aoc_random = if m.color_mode == ModeColorMode::Random {
            1
        } else {
            0
        };
        let color = if m.color_mode == ModeColorMode::ModeSpecific {
            m.colors.first().copied().unwrap_or(RgbColor::BLACK)
        } else {
            self.state.colors.first().copied().unwrap_or(RgbColor::BLACK)
        };
        self.send_start()?;
        self.send_lighting_config_packet(
            m.value as u8,
            aoc_random,
            m.brightness as u8,
            m.speed as u8,
            aoc_direction,
            color,
        )?;
        self.send_end()
    }
}

pub struct AOCMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AOCMouseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: 0x80,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: 0x02,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: 0x03,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: 0x83,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "DPI".into(),
                value: 0x04,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: name.into(),
            vendor: "AOC".into(),
            description: "AOC Mouse Device".into(),
            location,
            serial,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![
                Zone {
                    name: "Logo".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 0,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    ..Default::default()
                },
                Zone {
                    name: "Scroll Wheel".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 1,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    ..Default::default()
                },
            ],
            leds: vec![
                Led {
                    name: "Logo".into(),
                    value: 0,
                },
                Led {
                    name: "Scroll Wheel".into(),
                    value: 1,
                },
            ],
            colors: vec![RgbColor::BLACK; 2],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_packet(
        &self,
        mode: u8,
        brightness: u8,
        speed: u8,
        direction: u8,
        c0: RgbColor,
        c1: RgbColor,
    ) -> Result<()> {
        let mut buf = [0u8; 60];
        buf[0x00] = 0x20;
        buf[0x01] = 0x03;
        buf[0x02] = 0x01;
        buf[0x03] = mode;
        buf[0x04] = speed;
        buf[0x05] = brightness;
        buf[0x06] = direction;
        buf[0x07] = 0x01;
        buf[0x08] = 0x02;
        buf[0x09] = 0xFF;
        buf[0x0D] = 0x01;
        buf[0x0E] = 0x03;
        buf[0x0F] = 0xFF;
        buf[0x10] = 0x7F;
        buf[0x13] = 0x01;
        buf[0x14] = 0x04;
        buf[0x17] = 0xFF;
        buf[0x19] = 0x01;
        buf[0x1A] = 0x05;
        buf[0x1C] = 0xFF;
        buf[0x1F] = 0x01;
        buf[0x20] = 0x06;
        buf[0x21] = 0xFF;
        buf[0x23] = 0xFF;
        buf[0x25] = 0x01;
        buf[0x26] = 0x07;
        buf[0x27] = 0xFF;
        buf[0x28] = 0xFF;
        buf[0x2C] = 0x0A;
        buf[0x2D] = 0x0A;
        buf[0x30] = 0x14;
        buf[0x31] = 0x08;
        buf[0x3A] = 0x32;
        buf[0x3B] = 0x32;
        buf[0x33] = c0.r();
        buf[0x34] = c0.g();
        buf[0x35] = c0.b();
        buf[0x36] = c1.r();
        buf[0x37] = c1.g();
        buf[0x38] = c1.b();
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for AOCMouseController {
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
        let m = &self.state.modes[self.state.active_mode];
        let c0 = self.state.colors[0];
        let c1 = self.state.colors[1];
        if m.value == 0x00 {
            self.send_packet(0x00, 3, 2, 0, c0, c1)
        } else {
            let dir = if m.direction == ModeDirection::Left { 1 } else { 0 };
            let mut mode_val = m.value as u8;
            if m.color_mode == ModeColorMode::Random && (mode_val == 0x01 || mode_val == 0x02) {
                mode_val |= 0x80;
            }
            self.send_packet(mode_val, m.brightness as u8, m.speed as u8, dir, c0, c1)
        }
    }
}

pub struct AOCMousematController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AOCMousematController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: 0x80,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: 0x02,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: 0x03,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: 0x83,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 3,
                brightness: 3,
                speed_min: 3,
                speed_max: 1,
                speed: 2,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: name.into(),
            vendor: "AOC".into(),
            description: "AOC Mousemat Device".into(),
            location,
            serial,
            device_type: DeviceType::Mousemat,
            flags: ControllerFlags::LOCAL,
            modes,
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

    fn send_packet(
        &self,
        mode: u8,
        brightness: u8,
        speed: u8,
        direction: u8,
        c: RgbColor,
    ) -> Result<()> {
        let mut buf = [0u8; 32];
        buf[0x00] = 0x20;
        buf[0x01] = brightness;
        buf[0x02] = speed;
        buf[0x03] = direction;
        buf[0x04] = 0x01;
        buf[0x05] = mode;
        buf[0x06] = c.r();
        buf[0x07] = c.g();
        buf[0x08] = c.b();
        buf[0x09] = 0xFF;
        buf[0x0C] = 0xFF;
        buf[0x0D] = 0x3F;
        buf[0x0F] = 0xFF;
        buf[0x10] = 0xFF;
        buf[0x13] = 0xFF;
        buf[0x17] = 0xFF;
        buf[0x19] = 0xFF;
        buf[0x1A] = 0xFF;
        buf[0x1B] = 0xFF;
        buf[0x1D] = 0xFF;
        buf[0x1E] = 0x32;
        buf[0x1F] = 0x32;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for AOCMousematController {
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
        let m = &self.state.modes[self.state.active_mode];
        let c = self.state.colors[0];
        if m.value == 0x00 {
            self.send_packet(0x00, 3, 2, 0, c)
        } else {
            let dir = if m.direction == ModeDirection::Left { 1 } else { 0 };
            let mut mode_val = m.value as u8;
            if m.color_mode == ModeColorMode::Random && (mode_val == 0x01 || mode_val == 0x02) {
                mode_val |= 0x80;
            }
            self.send_packet(mode_val, m.brightness as u8, m.speed as u8, dir, c)
        }
    }
}

pub fn detect_aoc_keyboard(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, AOC_KEYBOARD_SPECS, |dev, info, spec| {
        match AOCKeyboardController::open(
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

pub fn detect_aoc_mouse(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, AOC_MOUSE_SPECS, |dev, info, spec| {
        match AOCMouseController::open(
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

pub fn detect_aoc_mousemat(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, AOC_MOUSEMAT_SPECS, |dev, info, spec| {
        match AOCMousematController::open(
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
