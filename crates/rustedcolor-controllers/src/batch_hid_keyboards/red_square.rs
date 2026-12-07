use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const RED_SQUARE_VID: u16 = 0x1A2C;
const RED_SQUARE_KEYROX_TKL_PID: u16 = 0x1511;
const RED_SQUARE_KEYROX_TKL_V2_PID: u16 = 0x2511;

const PACKET_DATA_LENGTH: usize = 520;

const WAVE_MODE_VALUE: i32 = 0x00;
const CONST_MODE_VALUE: i32 = 0x01;
const BREATHE_MODE_VALUE: i32 = 0x02;
const HEARTRATE_MODE_VALUE: i32 = 0x03;
const POINT_MODE_VALUE: i32 = 0x04;
const WINNOWER_MODE_VALUE: i32 = 0x05;
const STARS_MODE_VALUE: i32 = 0x06;
const SPECTRUM_MODE_VALUE: i32 = 0x07;
const PLUMFLOWER_MODE_VALUE: i32 = 0x08;
const SHOOT_MODE_VALUE: i32 = 0x09;
const AMBILIGHT_ROTATE_MODE_VALUE: i32 = 0x0A;
const RIPPLE_MODE_VALUE: i32 = 0x0B;
const CUSTOM_MODE_VALUE: i32 = 0x0C;

const KEYROX_BRIGHTNESS_MIN: u32 = 0x00;
const KEYROX_BRIGHTNESS_MAX: u32 = 0x7F;
const KEYROX_SPEED_MIN: u32 = 0x00;
const KEYROX_SPEED_MAX: u32 = 0x04;

const KEYROX_NA: u32 = 0xFFFF_FFFF;

static KEYROX_TKL_MATRIX: [u32; 6 * 18] = [
    0,  KEYROX_NA, 1,  2,         3,         4,         5,  6,         7,         8,         KEYROX_NA, 9,  10,        11, 12,        13,        14,        15,
    16, 17,        18, 19,        20,        21,        22, 23,        24,        25,        26,        27, 28,        29, KEYROX_NA, 30,        31,        32,
    33, KEYROX_NA, 34, 35,        36,        37,        38, 39,        40,        41,        42,        43, 44,        45, 46,        47,        48,        49,
    50, KEYROX_NA, 51, 52,        53,        54,        55, 56,        57,        58,        59,        60, 61,        KEYROX_NA, 62, KEYROX_NA, KEYROX_NA, KEYROX_NA,
    63, KEYROX_NA, 64, 65,        66,        67,        68, 69,        70,        71,        72,        73, KEYROX_NA, 74, KEYROX_NA, KEYROX_NA, 75,        KEYROX_NA,
    76, 77,        78, KEYROX_NA, KEYROX_NA, KEYROX_NA, 79, KEYROX_NA, KEYROX_NA, KEYROX_NA, 80,        81, KEYROX_NA, 82, 83,        84,        85,        86,
];

static KEYROX_TKL_LED_NAMES: [&str; 87] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7,
    KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN,
    KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3,
    KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS,
    KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP, KEY_EN_TAB,
    KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O,
    KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_DELETE,
    KEY_EN_END, KEY_EN_PAGE_DOWN, KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F,
    KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE,
    KEY_EN_ANSI_ENTER, KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B,
    KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT,
    KEY_EN_UP_ARROW, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE,
    KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL,
    KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
];

static KEYROX_TKL_SEQ: [usize; 87] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12,     13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 70, 51, 52, 53,
    58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 50,
    75, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 88, 89,
    94, 95, 96, 98, 100, 101, 102, 103, 104, 105, 106,
];

pub struct RedSquareKeyroxController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RedSquareKeyroxController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let effects: &[(&str, i32, ModeFlags)] = &[
            ("Custom", CUSTOM_MODE_VALUE, ModeFlags::HAS_PER_LED_COLOR),
            ("Wave", WAVE_MODE_VALUE, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD),
            ("Const", CONST_MODE_VALUE, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS),
            ("Breathe", BREATHE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
            ("Heartrate", HEARTRATE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
            ("Point", POINT_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
            ("Winnower", WINNOWER_MODE_VALUE, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD),
            ("Stars", STARS_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
            ("Spectrum", SPECTRUM_MODE_VALUE, ModeFlags::HAS_SPEED),
            ("Plumflower", PLUMFLOWER_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
            ("Shoot", SHOOT_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
            ("Ambilight Rotate", AMBILIGHT_ROTATE_MODE_VALUE, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD),
            ("Ripple", RIPPLE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED),
        ];

        let mut modes = Vec::with_capacity(effects.len());
        for &(ename, value, raw_flags) in effects {
            let flags = raw_flags | ModeFlags::HAS_BRIGHTNESS;
            let mut m = Mode {
                name: ename.to_string(),
                value,
                flags,
                ..Default::default()
            };
            if flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                m.color_mode = ModeColorMode::ModeSpecific;
                m.colors_min = 1;
                m.colors_max = 1;
                m.colors = vec![RgbColor::WHITE];
            } else if flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
                m.color_mode = ModeColorMode::PerLed;
            } else {
                m.color_mode = ModeColorMode::None;
            }
            if flags.contains(ModeFlags::HAS_SPEED) {
                m.speed_min = KEYROX_SPEED_MIN;
                m.speed_max = KEYROX_SPEED_MAX;
                m.speed = KEYROX_SPEED_MAX;
            }
            if flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                m.brightness_min = KEYROX_BRIGHTNESS_MIN;
                m.brightness_max = if flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
                    0xFF
                } else {
                    KEYROX_BRIGHTNESS_MAX
                };
                m.brightness = m.brightness_max;
            }
            modes.push(m);
        }

        let zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 87,
            leds_max: 87,
            leds_count: 87,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 18,
                map: KEYROX_TKL_MATRIX.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let leds = KEYROX_TKL_LED_NAMES
            .iter()
            .map(|&n| Led {
                name: n.to_string(),
                value: 0,
            })
            .collect();

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Red Square".to_string(),
            description: "Red Square Keyrox Device".to_string(),
            location: format!("HID: {}", info.path_str),
            serial: info.serial_number.clone(),
            device_type: DeviceType::Keyboard,
            modes,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        Self { dev, state }
    }

    fn send(&self, data: &[u8; PACKET_DATA_LENGTH]) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH + 1];
        usb_buf[0] = 0x00;
        usb_buf[1..].copy_from_slice(data);
        let _ = self.dev.send_feature_report(&usb_buf);
    }

    fn direction_lrud(dir: ModeDirection) -> u8 {
        match dir {
            ModeDirection::Left => 0x10,
            ModeDirection::Right => 0x00,
            ModeDirection::Up => 0x20,
            ModeDirection::Down => 0x30,
            _ => 0x00,
        }
    }

    fn direction_ud(dir: ModeDirection) -> u8 {
        match dir {
            ModeDirection::Down => 0xB0,
            _ => 0xA0,
        }
    }
}

impl RgbController for RedSquareKeyroxController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value != CUSTOM_MODE_VALUE {
            return Ok(());
        }
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
        usb_buf[4] = 0xB0;
        usb_buf[5] = 0x01;
        usb_buf[6] = 0x07;
        for (i, &c) in self.state.colors.iter().enumerate() {
            if let Some(&pos) = KEYROX_TKL_SEQ.get(i) {
                let offset = 7 + pos * 4;
                if offset + 4 < PACKET_DATA_LENGTH {
                    usb_buf[offset + 1] = c.r();
                    usb_buf[offset + 2] = c.g();
                    usb_buf[offset + 3] = c.b();
                    usb_buf[offset + 4] = m.brightness as u8;
                }
            }
        }
        self.send(&usb_buf);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];

        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
        usb_buf[4] = 0x01;
        usb_buf[6] = 0x04;
        usb_buf[8] = m.value as u8;
        self.send(&usb_buf);

        if m.value == CUSTOM_MODE_VALUE {
            return Ok(());
        }

        let mut data_buf = [0u8; PACKET_DATA_LENGTH];
        data_buf[4] = 0x09;
        data_buf[6] = 0x05;
        data_buf[7] = m.value as u8;
        data_buf[8] = m.brightness as u8;
        data_buf[9] = 0xFF;

        if m.flags.contains(ModeFlags::HAS_SPEED) {
            data_buf[10] = m.speed as u8;
            data_buf[11] = 0xFF;
            if m.value == SPECTRUM_MODE_VALUE {
                data_buf[10] = data_buf[10].wrapping_add(0x80);
            }
        }

        if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
            if m.flags.contains(ModeFlags::HAS_RANDOM_COLOR)
                && m.color_mode == ModeColorMode::Random
            {
                data_buf[10] = data_buf[10].wrapping_add(0x80);
            } else if !m.colors.is_empty() {
                data_buf[11] = m.colors[0].r();
                data_buf[12] = m.colors[0].g();
                data_buf[13] = m.colors[0].b();
            }
        }

        if m.flags.contains(ModeFlags::HAS_DIRECTION_LR)
            && m.flags.contains(ModeFlags::HAS_DIRECTION_UD)
        {
            data_buf[10] = data_buf[10].wrapping_add(Self::direction_lrud(m.direction));
        } else if m.flags.contains(ModeFlags::HAS_DIRECTION_UD)
            && !m.flags.contains(ModeFlags::HAS_DIRECTION_LR)
        {
            data_buf[10] = data_buf[10].wrapping_add(Self::direction_ud(m.direction));
        }

        self.send(&data_buf);
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (2 upstream registrations)
// =========================================================================

pub const RED_SQUARE_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(RED_SQUARE_VID), Some(RED_SQUARE_KEYROX_TKL_PID)),
    (Some(RED_SQUARE_VID), Some(RED_SQUARE_KEYROX_TKL_V2_PID)),
];

pub fn red_square_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(RedSquareKeyroxController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Red Square Keyrox TKL",
        red_square_detector(
            HidMatch::ipu(RED_SQUARE_VID, RED_SQUARE_KEYROX_TKL_PID, 3, 0xFF00, 2),
            "Red Square Keyrox TKL",
        ),
    );
    rm.register_hid_detector(
        "Red Square Keyrox TKL V2",
        red_square_detector(
            HidMatch::ipu(RED_SQUARE_VID, RED_SQUARE_KEYROX_TKL_V2_PID, 3, 0xFF00, 2),
            "Red Square Keyrox TKL V2",
        ),
    );
    rm.register_usb_hid_udev_ids("RedSquareKeyroxController", RED_SQUARE_UDEV_IDS);
}
