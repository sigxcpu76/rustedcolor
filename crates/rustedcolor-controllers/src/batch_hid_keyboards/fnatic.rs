use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const FNATIC_VID: u16 = 0x2F0E;
const FNATIC_STREAK_PID: u16 = 0x0101;
const FNATIC_MINISTREAK_PID: u16 = 0x0102;
const FNATIC_STREAK_65_PID: u16 = 0x0105;

const FNATIC_STREAK_CMD_PULSE: i32 = 0x06;
const FNATIC_STREAK_CMD_WAVE: i32 = 0x07;
const FNATIC_STREAK_CMD_REACTIVE: i32 = 0x09;
const FNATIC_STREAK_CMD_REACTIVE_RIPPLE: i32 = 0x0A;
const FNATIC_STREAK_CMD_RAIN: i32 = 0x0B;
const FNATIC_STREAK_CMD_GRADIENT: i32 = 0x0C;
const FNATIC_STREAK_CMD_FADE: i32 = 0x0D;

const FNATIC_STREAK_COLOR_MODE_SINGLE: u8 = 0x00;
const FNATIC_STREAK_COLOR_MODE_RAINBOW: u8 = 0x01;
const FNATIC_STREAK_COLOR_MODE_RANDOM: u8 = 0x02;

const FNATIC_STREAK_DIRECTION_RIGHT: u8 = 0x00;
const FNATIC_STREAK_DIRECTION_LEFT: u8 = 0x01;
const FNATIC_STREAK_DIRECTION_DOWN: u8 = 0x02;
const FNATIC_STREAK_DIRECTION_UP: u8 = 0x03;

const FNATIC_NA: u32 = 0xFFFF_FFFF;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FnaticStreakType {
    Full,
    Mini,
    Streak65,
}

static MATRIX_MAP_FULL: [u32; 6 * 22] = [
    1, 0,  7,  13,        19,        25,        31, 37,        43,        49,        120, 55, 67,        73, 79, 90, 93, 98, 91,  97,        92,  118,
    2, 8,  14, 20,        26,        32,        38, 44,        50,        56,        61,  62, 68,        FNATIC_NA, 80, 89, 94, 99, 100, 108,       109, 116,
    3, 9,  15, 21,        27,        33,        39, 45,        51,        57,        63,  69, 75,        FNATIC_NA, 81, 88, 95, 96, 101, 107,       110, 115,
    4, FNATIC_NA, 10, 16, 22,        28,        34, 40,        46,        52,        58,  64, 70,        76, 82, FNATIC_NA, FNATIC_NA, FNATIC_NA, 102, 106, 111, FNATIC_NA,
    5, 11, 17, 23,        29,        35,        41, 47,        53,        59,        65,  66, FNATIC_NA, 77, FNATIC_NA, FNATIC_NA, 87, FNATIC_NA, 103, 105, 112, 114,
    6, 12, 18, FNATIC_NA, FNATIC_NA, FNATIC_NA, 36, FNATIC_NA, FNATIC_NA, FNATIC_NA, 60,  72, FNATIC_NA, 78, 83, 84, 85, 86, 104, FNATIC_NA, 113, FNATIC_NA,
];

static MATRIX_MAP_MINI: [u32; 6 * 18] = [
    1, 0,  7,  13,        19,        25,        31, 37,        43,        49,        103, 55, 67,        73, 79, 90, 93, 98,
    2, 8,  14, 20,        26,        32,        38, 44,        50,        56,        61,  62, 68,        FNATIC_NA, 80, 89, 94, 99,
    3, 9,  15, 21,        27,        33,        39, 45,        51,        57,        63,  69, 75,        FNATIC_NA, 81, 88, 95, 96,
    4, FNATIC_NA, 10, 16, 22,        28,        34, 40,        46,        52,        58,  64, 70,        76, 82, FNATIC_NA, FNATIC_NA, FNATIC_NA,
    5, 11, 17, 23,        29,        35,        41, 47,        53,        59,        65,  66, FNATIC_NA, 77, FNATIC_NA, FNATIC_NA, 87, FNATIC_NA,
    6, 12, 18, FNATIC_NA, FNATIC_NA, FNATIC_NA, 36, FNATIC_NA, FNATIC_NA, FNATIC_NA, 60,  72, FNATIC_NA, 78, 83, 84, 85, 86,
];

static LED_NAMES_FULL: [&str; 124] = [
    "Key: Fn Lock", KEY_EN_ESCAPE, KEY_EN_BACK_TICK, KEY_EN_TAB, KEY_EN_CAPS_LOCK, KEY_EN_LEFT_SHIFT,
    KEY_EN_LEFT_CONTROL, KEY_EN_F1, KEY_EN_1, KEY_EN_Q, KEY_EN_A, KEY_EN_ISO_BACK_SLASH,
    KEY_EN_LEFT_WINDOWS, KEY_EN_F2, KEY_EN_2, KEY_EN_W, KEY_EN_S, KEY_EN_Z,
    KEY_EN_LEFT_ALT, KEY_EN_F3, KEY_EN_3, KEY_EN_E, KEY_EN_D, KEY_EN_X,
    KEY_EN_UNUSED, KEY_EN_F4, KEY_EN_4, KEY_EN_R, KEY_EN_F, KEY_EN_C,
    KEY_EN_UNUSED, KEY_EN_F5, KEY_EN_5, KEY_EN_T, KEY_EN_G, KEY_EN_V,
    KEY_EN_SPACE, KEY_EN_F6, KEY_EN_6, KEY_EN_Y, KEY_EN_H, KEY_EN_B,
    KEY_EN_UNUSED, KEY_EN_F7, KEY_EN_7, KEY_EN_U, KEY_EN_J, KEY_EN_N,
    KEY_EN_UNUSED, KEY_EN_F8, KEY_EN_8, KEY_EN_I, KEY_EN_K, KEY_EN_M,
    KEY_EN_UNUSED, KEY_EN_F9, KEY_EN_9, KEY_EN_O, KEY_EN_L, KEY_EN_COMMA,
    KEY_EN_RIGHT_ALT, KEY_EN_0, KEY_EN_MINUS, KEY_EN_P, KEY_EN_SEMICOLON, KEY_EN_PERIOD,
    KEY_EN_FORWARD_SLASH, KEY_EN_F10, KEY_EN_EQUALS, KEY_EN_LEFT_BRACKET, KEY_EN_QUOTE, KEY_EN_UNUSED,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_F11, KEY_EN_UNUSED, KEY_EN_RIGHT_BRACKET, KEY_EN_POUND, KEY_EN_RIGHT_SHIFT,
    KEY_EN_MENU, KEY_EN_F12, KEY_EN_BACKSPACE, KEY_EN_ANSI_BACK_SLASH, KEY_EN_ANSI_ENTER, KEY_EN_RIGHT_CONTROL,
    KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_UP_ARROW, KEY_EN_DELETE, KEY_EN_INSERT,
    KEY_EN_PRINT_SCREEN, "Key: Mute Mic", "Key: Mute Speaker", KEY_EN_SCROLL_LOCK, KEY_EN_HOME, KEY_EN_END,
    KEY_EN_PAGE_DOWN, "Key: Gaming Mode", KEY_EN_PAUSE_BREAK, KEY_EN_PAGE_UP, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_7,
    KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_8,
    KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_PERIOD,
    KEY_EN_NUMPAD_ENTER, KEY_EN_NUMPAD_PLUS, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, "Key: Volume Knob", KEY_EN_UNUSED,
    "Key: Signature Plate", KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED,
];

static LED_NAMES_MINI: [&str; 106] = [
    "Key: Fn Lock", KEY_EN_ESCAPE, KEY_EN_BACK_TICK, KEY_EN_TAB, KEY_EN_CAPS_LOCK, KEY_EN_LEFT_SHIFT,
    KEY_EN_LEFT_CONTROL, KEY_EN_F1, KEY_EN_1, KEY_EN_Q, KEY_EN_A, KEY_EN_ISO_BACK_SLASH,
    KEY_EN_LEFT_WINDOWS, KEY_EN_F2, KEY_EN_2, KEY_EN_W, KEY_EN_S, KEY_EN_Z,
    KEY_EN_LEFT_ALT, KEY_EN_F3, KEY_EN_3, KEY_EN_E, KEY_EN_D, KEY_EN_X,
    KEY_EN_UNUSED, KEY_EN_F4, KEY_EN_4, KEY_EN_R, KEY_EN_F, KEY_EN_C,
    KEY_EN_UNUSED, KEY_EN_F5, KEY_EN_5, KEY_EN_T, KEY_EN_G, KEY_EN_V,
    KEY_EN_SPACE, KEY_EN_F6, KEY_EN_6, KEY_EN_Y, KEY_EN_H, KEY_EN_B,
    KEY_EN_UNUSED, KEY_EN_F7, KEY_EN_7, KEY_EN_U, KEY_EN_J, KEY_EN_N,
    KEY_EN_UNUSED, KEY_EN_F8, KEY_EN_8, KEY_EN_I, KEY_EN_K, KEY_EN_M,
    KEY_EN_UNUSED, KEY_EN_F9, KEY_EN_9, KEY_EN_O, KEY_EN_L, KEY_EN_COMMA,
    KEY_EN_RIGHT_ALT, KEY_EN_0, KEY_EN_MINUS, KEY_EN_P, KEY_EN_SEMICOLON, KEY_EN_PERIOD,
    KEY_EN_FORWARD_SLASH, KEY_EN_F10, KEY_EN_EQUALS, KEY_EN_LEFT_BRACKET, KEY_EN_QUOTE, KEY_EN_UNUSED,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_F11, KEY_EN_UNUSED, KEY_EN_RIGHT_BRACKET, KEY_EN_POUND, KEY_EN_RIGHT_SHIFT,
    KEY_EN_MENU, KEY_EN_F12, KEY_EN_BACKSPACE, KEY_EN_ANSI_BACK_SLASH, KEY_EN_ANSI_ENTER, KEY_EN_RIGHT_CONTROL,
    KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_UP_ARROW, KEY_EN_DELETE, KEY_EN_INSERT,
    KEY_EN_PRINT_SCREEN, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_SCROLL_LOCK, KEY_EN_HOME, KEY_EN_END,
    KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KEY_EN_PAUSE_BREAK, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KEY_EN_UNUSED,
    KEY_EN_UNUSED, "Key: Signature Plate", KEY_EN_UNUSED, KEY_EN_UNUSED,
];

pub struct FnaticStreakController {
    dev: Box<dyn HidTransport>,
    keyboard_type: FnaticStreakType,
    profile: u8,
    color_buf: [u8; 372],
    state: ControllerState,
}

impl FnaticStreakController {
    pub fn new(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        dev_name: &str,
        kb_type: FnaticStreakType,
    ) -> Self {
        let is_mini = kb_type == FnaticStreakType::Mini;
        let total_led_count: u32 = if is_mini { 106 } else { 124 };
        let matrix_cols: u32 = if is_mini { 18 } else { 22 };
        let map = if is_mini {
            MATRIX_MAP_MINI.to_vec()
        } else {
            MATRIX_MAP_FULL.to_vec()
        };
        let led_names: &[&str] = if is_mini {
            &LED_NAMES_MINI
        } else {
            &LED_NAMES_FULL
        };

        let leds = led_names
            .iter()
            .enumerate()
            .map(|(idx, &n)| Led {
                name: n.to_string(),
                value: idx as u32,
            })
            .collect();

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: total_led_count,
            leds_max: total_led_count,
            leds_count: total_led_count,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: matrix_cols,
                map,
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Pulse".to_string(),
                value: FNATIC_STREAK_CMD_PULSE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: FNATIC_STREAK_CMD_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Reactive".to_string(),
                value: FNATIC_STREAK_CMD_REACTIVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Reactive Ripple".to_string(),
                value: FNATIC_STREAK_CMD_REACTIVE_RIPPLE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Rain".to_string(),
                value: FNATIC_STREAK_CMD_RAIN,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                direction: ModeDirection::Down,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: FNATIC_STREAK_CMD_FADE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::Random,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Gradient".to_string(),
                value: FNATIC_STREAK_CMD_GRADIENT,
                flags: ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Fnatic".to_string(),
            description: "Fnatic Streak Keyboard".to_string(),
            location: format!("HID: {}", info.path_str),
            serial: info.serial_number.clone(),
            device_type: DeviceType::Keyboard,
            modes,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        Self {
            dev,
            keyboard_type: kb_type,
            profile: 1,
            color_buf: [0u8; 372],
            state,
        }
    }

    fn total_leds(&self) -> usize {
        if self.keyboard_type == FnaticStreakType::Mini {
            106
        } else {
            124
        }
    }

    fn send_request(&self, prefix: &[u8], raw_data: &[u8]) {
        let total_len = prefix.len() + raw_data.len();
        let mut offset = 0usize;
        let cmd = if !prefix.is_empty() {
            prefix[0]
        } else if !raw_data.is_empty() {
            raw_data[0]
        } else {
            0
        };

        while offset < total_len {
            let mut packet = [0u8; 65];
            packet[0] = 0x00;
            packet[1] = cmd;
            packet[2] = (total_len & 0xFF) as u8;
            packet[3] = ((total_len >> 8) & 0xFF) as u8;
            packet[4] = ((total_len >> 16) & 0xFF) as u8;
            packet[5] = (offset & 0xFF) as u8;
            packet[6] = ((offset >> 8) & 0xFF) as u8;
            packet[7] = ((offset >> 16) & 0xFF) as u8;

            let end = (offset + 57).min(total_len);
            for i in offset..end {
                let b = if i < prefix.len() {
                    prefix[i]
                } else {
                    raw_data[i - prefix.len()]
                };
                packet[i - offset + 8] = b;
            }
            let _ = self.dev.write(&packet);
            offset += 57;
        }

        if cmd == 0x05 {
            self.send_request(&[0x13], &[]);
            self.send_request(&[0x04], &[self.profile]);
        }
    }

    fn send_rgb_to_device(&self) {
        if self.keyboard_type == FnaticStreakType::Streak65 {
            let mut data = [0u8; 64];
            data[0] = 0x0F;
            data[1] = 0x15;
            data[7] = 0x0F;
            data[8] = 0x03;
            for b in &mut data[9..25] {
                *b = 0xFF;
            }
            data[25] = self.color_buf[0];
            data[26] = self.color_buf[1];
            data[27] = self.color_buf[2];
            let _ = self.dev.write(&data);
        } else {
            let data_size = self.total_leds() * 3;
            self.send_request(&[0x0F, 0x03], &self.color_buf[..data_size]);
        }
    }
}

impl RgbController for FnaticStreakController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let brightness = self.state.modes[self.state.active_mode].brightness;
        let total = self.total_leds();
        self.color_buf.fill(0);
        let n = self.state.colors.len().min(self.state.leds.len());
        for i in 0..n {
            let led_idx = self.state.leds[i].value as usize;
            if led_idx < total {
                let c = self.state.colors[i];
                if brightness >= 100 {
                    self.color_buf[led_idx * 3] = c.r();
                    self.color_buf[led_idx * 3 + 1] = c.g();
                    self.color_buf[led_idx * 3 + 2] = c.b();
                } else {
                    self.color_buf[led_idx * 3] = ((c.r() as u32 * brightness) / 100) as u8;
                    self.color_buf[led_idx * 3 + 1] = ((c.g() as u32 * brightness) / 100) as u8;
                    self.color_buf[led_idx * 3 + 2] = ((c.b() as u32 * brightness) / 100) as u8;
                }
            }
        }
        self.send_rgb_to_device();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let brightness = mode.brightness;
        let speed = mode.speed as u8;
        let mut r = 0u8;
        let mut g = 0u8;
        let mut b = 0u8;
        let mut color_mode = FNATIC_STREAK_COLOR_MODE_RAINBOW;

        if !mode.colors.is_empty() {
            let c = mode.colors[0];
            r = ((c.r() as u32 * brightness) / 100) as u8;
            g = ((c.g() as u32 * brightness) / 100) as u8;
            b = ((c.b() as u32 * brightness) / 100) as u8;
            color_mode = FNATIC_STREAK_COLOR_MODE_SINGLE;
        }
        if mode.color_mode == ModeColorMode::Random {
            color_mode = FNATIC_STREAK_COLOR_MODE_RAINBOW;
        }

        let direction = match mode.direction {
            ModeDirection::Left => FNATIC_STREAK_DIRECTION_LEFT,
            ModeDirection::Down => FNATIC_STREAK_DIRECTION_DOWN,
            ModeDirection::Up => FNATIC_STREAK_DIRECTION_UP,
            _ => FNATIC_STREAK_DIRECTION_RIGHT,
        };

        let prefix = [0x05u8, self.profile, 0x02];
        match mode.value {
            0xFFFF => {}
            FNATIC_STREAK_CMD_PULSE => {
                self.send_request(&prefix, &[FNATIC_STREAK_CMD_PULSE as u8, color_mode, r, g, b, speed]);
            }
            FNATIC_STREAK_CMD_WAVE => {
                self.send_request(&prefix, &[FNATIC_STREAK_CMD_WAVE as u8, color_mode, r, g, b, speed, direction]);
            }
            FNATIC_STREAK_CMD_REACTIVE => {
                self.send_request(&prefix, &[FNATIC_STREAK_CMD_REACTIVE as u8, color_mode, r, g, b, speed, 1]);
            }
            FNATIC_STREAK_CMD_REACTIVE_RIPPLE => {
                self.send_request(&prefix, &[FNATIC_STREAK_CMD_REACTIVE_RIPPLE as u8, color_mode, r, g, b, speed, 1]);
            }
            FNATIC_STREAK_CMD_RAIN => {
                let m = if color_mode == FNATIC_STREAK_COLOR_MODE_RAINBOW {
                    FNATIC_STREAK_COLOR_MODE_RANDOM
                } else {
                    color_mode
                };
                self.send_request(&prefix, &[FNATIC_STREAK_CMD_RAIN as u8, m, r, g, b, speed, direction]);
            }
            FNATIC_STREAK_CMD_GRADIENT => {
                let mut data = [0u8; 42];
                data[0] = FNATIC_STREAK_CMD_GRADIENT as u8;
                data[1] = 6;
                let max_c = ((0xFF * brightness) / 100) as u8;
                let colors = [
                    [max_c, 0, 0],
                    [max_c, max_c, 0],
                    [0, max_c, 0],
                    [0, max_c, max_c],
                    [0, 0, max_c],
                    [max_c, 0, max_c],
                ];
                let pos = [0u8, 20, 40, 60, 80, 100];
                for i in 0..6 {
                    data[2 + i * 4..2 + i * 4 + 3].copy_from_slice(&colors[i]);
                    data[2 + i * 4 + 3] = pos[i];
                }
                self.send_request(&prefix, &data);
            }
            FNATIC_STREAK_CMD_FADE => {
                let mut data = [0u8; 44];
                data[0] = FNATIC_STREAK_CMD_FADE as u8;
                data[1] = FNATIC_STREAK_COLOR_MODE_RAINBOW;
                data[2] = 6;
                let max_c = ((0xFF * brightness) / 100) as u8;
                let colors = [
                    [max_c, 0, 0],
                    [max_c, max_c, 0],
                    [0, max_c, 0],
                    [0, max_c, max_c],
                    [0, 0, max_c],
                    [max_c, 0, max_c],
                ];
                let pos = [0u8, 20, 40, 60, 80, 100];
                for i in 0..6 {
                    data[3 + i * 4..3 + i * 4 + 3].copy_from_slice(&colors[i]);
                    data[3 + i * 4 + 3] = pos[i];
                }
                data[43] = speed;
                self.send_request(&prefix, &data);
            }
            _ => {}
        }
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (3 upstream registrations)
// =========================================================================

pub const FNATIC_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(FNATIC_VID), Some(FNATIC_STREAK_PID)),
    (Some(FNATIC_VID), Some(FNATIC_MINISTREAK_PID)),
    (Some(FNATIC_VID), Some(FNATIC_STREAK_65_PID)),
];

pub fn fnatic_detector(
    m: HidMatch,
    dev_name: &'static str,
    kb_type: FnaticStreakType,
) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(FnaticStreakController::new(dev, info, dev_name, kb_type)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] = &[
    HidMatch::iface(FNATIC_VID, FNATIC_STREAK_PID, 1),
    HidMatch::iface(FNATIC_VID, FNATIC_MINISTREAK_PID, 1),
    HidMatch::iface(FNATIC_VID, FNATIC_STREAK_65_PID, 1),
];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Fnatic Streak",
        fnatic_detector(DETECTOR_MATCHES[0], "Fnatic Streak", FnaticStreakType::Full),
    );
    rm.register_hid_detector(
        "Fnatic miniStreak",
        fnatic_detector(DETECTOR_MATCHES[1], "Fnatic miniStreak", FnaticStreakType::Mini),
    );
    rm.register_hid_detector(
        "Fnatic Streak65",
        fnatic_detector(DETECTOR_MATCHES[2], "Fnatic Streak65", FnaticStreakType::Streak65),
    );
    rm.register_usb_hid_udev_ids("FnaticStreakController", FNATIC_UDEV_IDS);
}
