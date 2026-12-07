use std::sync::{Arc, Mutex};

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidSettingsDetectorFn, HidTransport,
    Led, MatrixMap, Mode, ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor,
    RgbController, SettingsManager, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{
    detect_matching_hid, key_names::*, open_hid_transport, rgb2hsv, HidMatch,
};

const SONIX_VID: u16 = 0x0C45;
const EVISION_VID: u16 = 0x320F;
const SPCGEAR_VID: u16 = 0x3299;

const EVISION_KEYBOARD_USAGE_PAGE: u16 = 0xFF1C;

const EVISION_SONIX_5004_PID: u16 = 0x5004;
const EVISION_SONIX_5104_PID: u16 = 0x5104;
const EVISION_SONIX_5204_PID: u16 = 0x5204;
const EVISION_SONIX_652F_PID: u16 = 0x652F;
const EVISION_SONIX_7672_PID: u16 = 0x7672;
const EVISION_SONIX_7698_PID: u16 = 0x7698;
const EVISION_SONIX_8520_PID: u16 = 0x8520;
const EVISION_5000_PID: u16 = 0x5000;
const EVISION_502A_PID: u16 = 0x502A;
const EVISION_505B_PID: u16 = 0x505B;
const EVISION_5064_PID: u16 = 0x5064;
const EVISION_5078_PID: u16 = 0x5078;
const EVISION_5084_PID: u16 = 0x5084;

const ENDORFY_OMNIS_PID: u16 = 0x0012;
const BYGG_CSB_ICL01_PID: u16 = 0x5041;
const RONIN_HIVE_RAINY_PID: u16 = 0x5055;
const KEEBMONKEY_WK870_PID: u16 = 0x50F6;

const EVISION_NA: u32 = 0xFFFF_FFFF;

// =========================================================================
// 1. EVision V1 Keyboard Controller
// =========================================================================

const EVISION_KB_MAX_PACKET_SIZE: usize = 0x36;

static EVISION_V1_MATRIX_MAP: [u32; 6 * 23] = [
    0,   EVISION_NA, 1,   2,   3,   4,   EVISION_NA, 5,   6,   7,   8,   EVISION_NA, 9,   10,  11,  12,  14,  15,  16,  EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA,
    21,  22,         23,  24,  25,  26,  27,         28,  29,  30,  31,  EVISION_NA, 32,  33,  34,  EVISION_NA, 35, 36, 37, 38, 39, 40, 41,
    42,  EVISION_NA, 43,  44,  45,  46,  EVISION_NA, 47,  48,  49,  50,  51,         52,  53,  54,  55,  56,  57,  58,  59, 60, 61, 62,
    63,  EVISION_NA, 64,  65,  66,  67,  EVISION_NA, 68,  69,  70,  71,  72,         73,  74,  76,  EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA, 80, 81, 82, EVISION_NA,
    84,  EVISION_NA, 86,  87,  88,  89,  EVISION_NA, 90,  EVISION_NA, 91, 92,         93,  94,  95,  97,  EVISION_NA, EVISION_NA, 99, EVISION_NA, 101, 102, 103, 104,
    105, 106,        107, EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA, 108, EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA, 109, 110, 111, 113, 119, 120, 121, 123, EVISION_NA, 124, EVISION_NA,
];

pub struct EVisionKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl EVisionKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mk_col = |name: &str, value: i32, extra_flags: ModeFlags| Mode {
            name: name.to_string(),
            value,
            flags: extra_flags
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x05,
            speed_max: 0x00,
            speed: 0x03,
            brightness_min: 0x00,
            brightness_max: 0x04,
            brightness: 0x04,
            direction: ModeDirection::Left,
            colors_min: 1,
            colors_max: 1,
            color_mode: ModeColorMode::ModeSpecific,
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Custom".to_string(),
                value: 0x14,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0x00,
                brightness_max: 0x04,
                brightness: 0x04,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk_col("Color Wave", 0x02, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            mk_col("Color Wave (Short)", 0x01, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            mk_col("Color Wheel", 0x03, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x05,
                speed_max: 0x00,
                speed: 0x03,
                brightness_min: 0x00,
                brightness_max: 0x04,
                brightness: 0x04,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            mk_col("Breathing", 0x05, ModeFlags::HAS_SPEED),
            mk_col("Hurricane", 0x0D, ModeFlags::HAS_SPEED),
            mk_col("Accumulate", 0x0E, ModeFlags::HAS_SPEED),
            mk_col("Starlight", 0x0A, ModeFlags::HAS_SPEED),
            mk_col("Visor", 0x10, ModeFlags::empty()),
            mk_col("Static", 0x06, ModeFlags::empty()),
            Mode {
                name: "Rainbow Circle".to_string(),
                value: 0x12,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0x00,
                brightness_max: 0x04,
                brightness: 0x04,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                direction: ModeDirection::Up,
                ..mk_col("Vertical Rainbow", 0x0C, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD)
            },
            Mode {
                color_mode: ModeColorMode::Random,
                colors_min: 0,
                colors_max: 0,
                colors: Vec::new(),
                ..mk_col("Blooming", 0x0B, ModeFlags::HAS_SPEED)
            },
            mk_col("Reactive", 0x07, ModeFlags::HAS_SPEED),
            mk_col("Reactive Ripple", 0x08, ModeFlags::HAS_SPEED),
            mk_col("Reactive Line", 0x09, ModeFlags::HAS_SPEED),
        ];

        let leds: Vec<Led> = (0..126)
            .map(|i| Led {
                name: format!("Keyboard LED {}", i),
                value: 0,
            })
            .collect();

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 126,
            leds_max: 126,
            leds_count: 126,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 23,
                map: EVISION_V1_MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "EVision".to_string(),
            description: "EVision Keyboard Device".to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            zones,
            leds,
            modes,
            active_mode: 0,
            ..Default::default()
        };
        state.setup_colors();

        Self { dev, state }
    }

    fn compute_checksum(buf: &mut [u8; 64]) {
        let sum: u16 = buf[0x03..64].iter().map(|&b| b as u16).sum();
        buf[0x01] = (sum & 0xFF) as u8;
        buf[0x02] = ((sum >> 8) & 0xFF) as u8;
    }

    fn write_and_ack(&self, buf: &[u8; 64]) {
        let _ = self.dev.write(buf);
        let mut resp = [0u8; 64];
        let _ = self.dev.read_timeout(&mut resp, 50);
    }

    fn send_keyboard_data(&self, data: &[u8], offset: u16) {
        let mut usb_buf = [0u8; 64];
        usb_buf[0x00] = 0x04;
        usb_buf[0x03] = 0x11;
        usb_buf[0x04] = data.len() as u8;
        usb_buf[0x05] = (offset & 0xFF) as u8;
        usb_buf[0x06] = ((offset >> 8) & 0xFF) as u8;
        usb_buf[0x08..0x08 + data.len()].copy_from_slice(data);
        Self::compute_checksum(&mut usb_buf);
        self.write_and_ack(&usb_buf);
    }

    fn send_keyboard_parameter(&self, parameter: u8, data: &[u8]) {
        let mut usb_buf = [0u8; 64];
        usb_buf[0x00] = 0x04;
        usb_buf[0x03] = 0x06;
        usb_buf[0x04] = data.len() as u8;
        usb_buf[0x05] = parameter;
        usb_buf[0x08..0x08 + data.len()].copy_from_slice(data);
        Self::compute_checksum(&mut usb_buf);
        self.write_and_ack(&usb_buf);
    }
}

impl RgbController for EVisionKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = [0u8; 7 * EVISION_KB_MAX_PACKET_SIZE];
        for (idx, c) in self.state.colors.iter().take(126).enumerate() {
            color_data[idx * 3] = c.r();
            color_data[idx * 3 + 1] = c.g();
            color_data[idx * 3 + 2] = c.b();
        }
        for (chunk_idx, chunk) in color_data.chunks(EVISION_KB_MAX_PACKET_SIZE).enumerate() {
            self.send_keyboard_data(chunk, (chunk_idx * EVISION_KB_MAX_PACKET_SIZE) as u16);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let random = u8::from(m.color_mode == ModeColorMode::Random);
        let c = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let dir = match m.direction {
            ModeDirection::Left => 0,
            ModeDirection::Right => 1,
            ModeDirection::Up => 2,
            ModeDirection::Down => 3,
            ModeDirection::Horizontal => 4,
            ModeDirection::Vertical => 5,
            _ => 0,
        };
        let params = [
            m.value as u8,
            m.brightness as u8,
            m.speed as u8,
            dir,
            random,
            c.r(),
            c.g(),
            c.b(),
        ];
        self.send_keyboard_parameter(0, &params);
        Ok(())
    }
}

// =========================================================================
// 2. EVision V2 & Endorfy Keyboard Controller
// =========================================================================

const EVISION_V2_PACKET_SIZE: usize = 64;
const EVISION_V2_REPORT_ID: u8 = 4;

const EVISION_V2_CMD_BEGIN_CONFIGURE: u8 = 0x01;
const EVISION_V2_CMD_END_CONFIGURE: u8 = 0x02;
const EVISION_V2_CMD_READ_CAPABILITIES: u8 = 0x03;
const EVISION_V2_CMD_READ_CONFIG: u8 = 0x05;
const EVISION_V2_CMD_WRITE_CONFIG: u8 = 0x06;
const EVISION_V2_CMD_READ_CUSTOM_COLORS: u8 = 0x0A;
const EVISION_V2_CMD_WRITE_CUSTOM_COLORS: u8 = 0x0B;
const EVISION_V2_CMD_SEND_DYNAMIC_COLORS: u8 = 0x12;
const EVISION_V2_CMD_END_DYNAMIC_COLORS: u8 = 0x13;

const EVISION_V2_MODE_COLOR_WAVE_SHORT: i32 = 0x01;
const EVISION_V2_MODE_COLOR_WAVE_LONG: i32 = 0x02;
const EVISION_V2_MODE_COLOR_WHEEL: i32 = 0x03;
const EVISION_V2_MODE_SPECTRUM_CYCLE: i32 = 0x04;
const EVISION_V2_MODE_BREATHING: i32 = 0x05;
const EVISION_V2_MODE_STATIC: i32 = 0x06;
const EVISION_V2_MODE_REACTIVE: i32 = 0x07;
const EVISION_V2_MODE_REACTIVE_RIPPLE: i32 = 0x08;
const EVISION_V2_MODE_REACTIVE_LINE: i32 = 0x09;
const EVISION_V2_MODE_STARLIGHT_FAST: i32 = 0x0A;
const EVISION_V2_MODE_BLOOMING: i32 = 0x0B;
const EVISION_V2_MODE_RAINBOW_WAVE_VERTICAL: i32 = 0x0C;
const EVISION_V2_MODE_HURRICANE: i32 = 0x0D;
const EVISION_V2_MODE_ACCUMULATE: i32 = 0x0E;
const EVISION_V2_MODE_STARLIGHT_SLOW: i32 = 0x0F;
const EVISION_V2_MODE_VISOR: i32 = 0x10;
const EVISION_V2_MODE_SURMOUNT: i32 = 0x11;
const EVISION_V2_MODE_RAINBOW_WAVE_CIRCLE: i32 = 0x12;
const EVISION_V2_MODE_CUSTOM: i32 = 0x14;
const EVISION_V2_MODE_DIRECT: i32 = 0xFF;

static EVISIONV2_HW_MAP: [u8; 6 * 21] = [
    0,   12,  18,  24,  30,  36,  42,  48,  54,  60,  66,  72,  78,  84,  90,  96,
    1,   7,   13,  19,  25,  31,  37,  43,  49,  55,  61,  67,  73,  79,  85,  91,  97,  103, 109, 115, 121,
    2,   8,   14,  20,  26,  32,  38,  44,  50,  56,  62,  68,  74,  80,  86,  92,  98,  104, 110, 116, 122,
    3,   9,   15,  21,  27,  33,  39,  45,  51,  57,  63,  69,  75,  81,  105, 111, 117,
    4,   10,  16,  22,  28,  34,  40,  46,  52,  58,  64,  70,  82,  94,  106, 112, 118, 124,
    5,   11,  17,  41,  65,  71,  77,  83,  89,  95,  101, 113, 119,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

static ENDORFY_HW_MAP: [u8; 6 * 21] = [
    0,   2,   3,   4,   5,   6,   7,   8,   9,   10,  11,  12,  13,  14,  15,  16,
    21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,  33,  34,  35,  36,  37,  38,  39,  40,  41,
    42,  43,  44,  45,  46,  47,  48,  49,  50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,
    63,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  76,  80,  81,  82,
    84,  86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  97,  99,  101, 102, 103, 104,
    105, 106, 107, 111, 115, 116, 117, 118, 119, 120, 121, 123, 124,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

static EVISIONV2_75_HW_MAP: [u8; 6 * 14] = [
    0,   8,   16,  24,  32,  40,  48,  56,  64,  72,  80,  88,  96,  104,
    1,   9,   17,  25,  33,  41,  49,  57,  65,  73,  81,  89,  97,  105,
    2,   10,  18,  26,  34,  42,  50,  58,  66,  74,  82,  90,  98,  106,
    3,   11,  19,  27,  35,  43,  51,  59,  67,  75,  83,  91,  107, 114,
    4,   20,  28,  36,  44,  52,  60,  68,  76,  84,  92,  108, 116, 115,
    5,   13,  21,  45,  77,  101, 109, 117, 125,
    0, 0, 0, 0, 0,
];

static EVISIONV2_WK870_HW_MAP: [u8; 82] = [
    0,   8,   16,  24,  32,  40,  48,  56,  64,  72,  80,  88,  96,
    1,   9,   17,  25,  33,  41,  49,  57,  65,  73,  81,  89,  97,  105, 113, 121, 115,
    2,   10,  18,  26,  34,  42,  50,  58,  66,  74,  82,  90,  98,  106, 114, 122, 123,
    3,   11,  19,  27,  35,  43,  51,  59,  67,  75,  83,  91,  107,
    4,   20,  28,  36,  44,  52,  60,  68,  76,  84,  92,  108, 116,
    5,   13,  21,  45,  77,  101, 109, 117, 125,
];

static EVISIONV2_MATRIX: [u32; 6 * 21] = [
    0,  EVISION_NA, 1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, 14, 15, EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57,
    58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, EVISION_NA, EVISION_NA, EVISION_NA, 72, 73, 74, EVISION_NA,
    75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, EVISION_NA, 87, EVISION_NA, 88, EVISION_NA, 89, 90, 91, 92,
    93, 94, 95, EVISION_NA, EVISION_NA, EVISION_NA, 96, EVISION_NA, EVISION_NA, EVISION_NA, 97, 98, 99, 100, 101, 102, 103, EVISION_NA, 104, 105, EVISION_NA,
];

static ENDORFY_MATRIX: [u32; 6 * 21] = [
    0,  EVISION_NA, 1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, 14, 15, EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57,
    58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, EVISION_NA, 70, EVISION_NA, EVISION_NA, EVISION_NA, 71, 72, 73, EVISION_NA,
    74, EVISION_NA, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, EVISION_NA, EVISION_NA, 86, EVISION_NA, 87, 88, 89, 90,
    91, 92, 93, EVISION_NA, EVISION_NA, EVISION_NA, 94, EVISION_NA, EVISION_NA, EVISION_NA, 95, 96, 97, 98, 99, 100, 101, 102, EVISION_NA, 103, EVISION_NA,
];

static EVISIONV2_75_MATRIX: [u32; 6 * 14] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13,
    14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
    28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
    56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69,
    70, 71, 72, EVISION_NA, EVISION_NA, 73, EVISION_NA, EVISION_NA, 74, 75, EVISION_NA, 76, 77, 78,
];

static EVISIONV2_WK870_MATRIX: [u32; 6 * 17] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA,
    13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46,
    47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, EVISION_NA, EVISION_NA, EVISION_NA, EVISION_NA,
    60, EVISION_NA, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, EVISION_NA, EVISION_NA, 72, EVISION_NA,
    73, 74, 75, EVISION_NA, EVISION_NA, EVISION_NA, 76, EVISION_NA, EVISION_NA, EVISION_NA, 77, 78, EVISION_NA, EVISION_NA, 79, 80, 81,
];

static LED_EVISIONV2: [&str; 106] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5,
    KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11,
    KEY_EN_F12, KEY_EN_PRINT_SCREEN, KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_BACK_TICK, KEY_EN_1,
    KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7,
    KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE,
    KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES,
    KEY_EN_NUMPAD_MINUS, KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R,
    KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P,
    KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN,
    KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS, KEY_EN_CAPS_LOCK, KEY_EN_A,
    KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J,
    KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_POUND, KEY_EN_ISO_ENTER,
    KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_LEFT_SHIFT, KEY_EN_ISO_BACK_SLASH, KEY_EN_Z,
    KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M,
    KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1,
    KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT,
    KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_WINDOWS, KEY_EN_RIGHT_FUNCTION, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW,
    KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

static LED_ENDORFY: [&str; 104] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5,
    KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11,
    KEY_EN_F12, KEY_EN_PRINT_SCREEN, KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_BACK_TICK, KEY_EN_1,
    KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7,
    KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE,
    KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES,
    KEY_EN_NUMPAD_MINUS, KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R,
    KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P,
    KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN,
    KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS, KEY_EN_CAPS_LOCK, KEY_EN_A,
    KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J,
    KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER, KEY_EN_NUMPAD_4,
    KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C,
    KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD,
    KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3,
    KEY_EN_NUMPAD_ENTER, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
    KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

static LED_EVISIONV2_75: [&str; 79] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5,
    KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11,
    KEY_EN_F12, KEY_EN_DELETE, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3,
    KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9,
    KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_TAB, KEY_EN_Q,
    KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U,
    KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G,
    KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE,
    KEY_EN_ANSI_ENTER, KEY_EN_PAGE_UP, KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C,
    KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD,
    KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_PAGE_DOWN, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS,
    KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW,
    KEY_EN_RIGHT_ARROW,
];

static LED_EVISIONV2_WK870: [&str; 82] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5,
    KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11,
    KEY_EN_F12, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4,
    KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0,
    KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T,
    KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET,
    KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G,
    KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE,
    KEY_EN_ANSI_ENTER, KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V,
    KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH,
    KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT,
    KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW,
    KEY_EN_RIGHT_ARROW,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EVisionV2KeyboardLayout {
    Full,
    Endorfy,
    Layout75,
    Wk870,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EVisionV2KeyboardPart {
    Keyboard,
    Logo,
    Edge,
    EndorfyEdge,
}

#[derive(Default, Clone, Copy)]
struct EVisionV2ModeConfig {
    mode: u8,
    brightness: u8,
    speed: u8,
    direction: u8,
    random_colours: bool,
    colour: RgbColor,
    ledmode: u8,
}

pub struct EVisionV2Shared {
    dev: Mutex<Box<dyn HidTransport>>,
    name: String,
    location: String,
    layout: EVisionV2KeyboardLayout,
    map_size: usize,
    keyvalue_map: &'static [u8],
    led_count: usize,
}

impl EVisionV2Shared {
    pub fn new(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        layout: EVisionV2KeyboardLayout,
        dev_name: &str,
    ) -> Result<Arc<Self>> {
        let (keyvalue_map, led_count): (&'static [u8], usize) = match layout {
            EVisionV2KeyboardLayout::Full => (&EVISIONV2_HW_MAP, 106),
            EVisionV2KeyboardLayout::Endorfy => (&ENDORFY_HW_MAP, 104),
            EVisionV2KeyboardLayout::Layout75 => (&EVISIONV2_75_HW_MAP, 79),
            EVisionV2KeyboardLayout::Wk870 => (&EVISIONV2_WK870_HW_MAP, 82),
        };

        let mut shared = Self {
            dev: Mutex::new(dev),
            name: dev_name.to_string(),
            location: format!("HID: {}", info.path_str),
            layout,
            map_size: 126,
            keyvalue_map,
            led_count,
        };

        let mut cap = [0u8; 7];
        shared
            .read(EVISION_V2_CMD_READ_CAPABILITIES, 0, &mut cap)
            .map_err(|e| anyhow::anyhow!("EVision V2 capabilities read failed (err={})", e))?;
        if (cap[0] == 0xAA || cap[1] == 0x55) && cap[5] > 0 {
            shared.map_size = cap[5] as usize;
        }

        Ok(Arc::new(shared))
    }

    fn query(&self, cmd: u8, offset: u16, idata: Option<&[u8]>, size: u8, mut odata: Option<&mut [u8]>) -> Result<usize, i32> {
        let mut buffer = [0u8; EVISION_V2_PACKET_SIZE];
        buffer[0] = EVISION_V2_REPORT_ID;
        buffer[3] = cmd;
        buffer[4] = size;
        buffer[5] = (offset & 0xFF) as u8;
        buffer[6] = ((offset >> 8) & 0xFF) as u8;
        if let Some(d) = idata {
            let n = d.len().min(EVISION_V2_PACKET_SIZE - 8);
            buffer[8..8 + n].copy_from_slice(&d[..n]);
        }

        let chksum: u16 = buffer[3..EVISION_V2_PACKET_SIZE].iter().map(|&b| b as u16).sum();
        buffer[1] = (chksum & 0xFF) as u8;
        buffer[2] = ((chksum >> 8) & 0xFF) as u8;

        let guard = self.dev.lock().map_err(|_| -256)?;
        if guard.write(&buffer).is_err() {
            return Err(-256);
        }

        let mut resp = [0u8; EVISION_V2_PACKET_SIZE];
        let mut bytes_read = 0usize;
        for _ in 0..8 {
            match guard.read_timeout(&mut resp, 50) {
                Ok(n) if n > 0 => {
                    bytes_read = n;
                    if resp[0] == EVISION_V2_REPORT_ID {
                        break;
                    }
                }
                _ => return Err(-256),
            }
        }
        if bytes_read != EVISION_V2_PACKET_SIZE
            || resp[0] != EVISION_V2_REPORT_ID
            || resp[1] != (chksum & 0xFF) as u8
            || resp[2] != ((chksum >> 8) & 0xFF) as u8
            || resp[3] != cmd
            || resp[5] != (offset & 0xFF) as u8
            || resp[6] != ((offset >> 8) & 0xFF) as u8
        {
            return Err(-256);
        }
        if resp[7] != 0 {
            return Err(-(resp[7] as i32));
        }
        let rsz = resp[4] as usize;
        if rsz > EVISION_V2_PACKET_SIZE - 8 {
            return Err(-256);
        }
        if let Some(ref mut out) = odata {
            let n = rsz.min(out.len());
            out[..n].copy_from_slice(&resp[8..8 + n]);
        }
        Ok(rsz)
    }

    fn read(&self, cmd: u8, mut offset: u16, mut odata: &mut [u8]) -> Result<(), i32> {
        while !odata.is_empty() {
            let pktsz = odata.len().min(EVISION_V2_PACKET_SIZE - 8) as u8;
            let got = self.query(cmd, offset, None, pktsz, Some(&mut odata[..pktsz as usize]))?;
            if got == 0 || got > odata.len() {
                return Err(-256);
            }
            offset = offset.wrapping_add(got as u16);
            odata = &mut odata[got..];
        }
        Ok(())
    }

    fn write_block(&self, cmd: u8, mut offset: u16, mut idata: &[u8]) -> Result<(), i32> {
        while !idata.is_empty() {
            let pktsz = idata.len().min(EVISION_V2_PACKET_SIZE - 8) as u8;
            self.query(cmd, offset, Some(&idata[..pktsz as usize]), pktsz, None)?;
            offset = offset.wrapping_add(pktsz as u16);
            idata = &idata[pktsz as usize..];
        }
        Ok(())
    }

    fn get_mode(&self, part: EVisionV2KeyboardPart) -> Option<EVisionV2ModeConfig> {
        let mut cur_prof = [0u8; 1];
        self.read(EVISION_V2_CMD_READ_CONFIG, 0x00, &mut cur_prof).ok()?;
        let prof = if cur_prof[0] > 2 { 0 } else { cur_prof[0] as u16 };
        let mut offset = prof * 0x40 + 0x01;
        let size = match part {
            EVisionV2KeyboardPart::Keyboard => 18usize,
            EVisionV2KeyboardPart::Logo | EVisionV2KeyboardPart::EndorfyEdge => {
                offset += 0x1A;
                0x23 - 0x1A + 1
            }
            EVisionV2KeyboardPart::Edge => {
                offset += 0x24;
                0x2B - 0x24
            }
        };
        let mut buffer = [0u8; 18];
        self.read(EVISION_V2_CMD_READ_CONFIG, offset, &mut buffer[..size]).ok()?;
        let mut cfg = EVisionV2ModeConfig {
            mode: buffer[0],
            brightness: buffer[1],
            speed: buffer[2],
            direction: buffer[3],
            random_colours: buffer[4] != 0,
            colour: RgbColor::from_rgb(buffer[5], buffer[6], buffer[7]),
            ledmode: 0,
        };
        if part == EVisionV2KeyboardPart::Keyboard {
            cfg.ledmode = buffer[0x11];
            if cfg.mode as i32 == EVISION_V2_MODE_CUSTOM {
                let mut lm = [0u8; 1];
                if self.read(EVISION_V2_CMD_READ_CONFIG, prof * 0x40 + 0x01 + 0x19, &mut lm).is_ok() {
                    cfg.ledmode = lm[0];
                }
            }
        } else if part == EVisionV2KeyboardPart::Logo || part == EVisionV2KeyboardPart::EndorfyEdge {
            cfg.ledmode = buffer[0x23 - 0x1A];
        }
        Some(cfg)
    }

    fn set_mode(&self, part: EVisionV2KeyboardPart, cfg: &EVisionV2ModeConfig) -> Result<()> {
        let mut buffer = [0u8; 18];
        buffer[0] = cfg.mode;
        buffer[1] = cfg.brightness;
        buffer[2] = cfg.speed;
        buffer[3] = cfg.direction;
        buffer[4] = if cfg.random_colours { 255 } else { 0 };
        buffer[5] = cfg.colour.r();
        buffer[6] = cfg.colour.g();
        buffer[7] = cfg.colour.b();
        if part == EVisionV2KeyboardPart::Keyboard {
            buffer[0x08] = 0;
            if cfg.mode as i32 != EVISION_V2_MODE_CUSTOM {
                buffer[0x11] = cfg.ledmode;
            }
        } else if part == EVisionV2KeyboardPart::Logo || part == EVisionV2KeyboardPart::EndorfyEdge {
            buffer[0x23 - 0x1A] = cfg.ledmode;
        }

        self.query(EVISION_V2_CMD_BEGIN_CONFIGURE, 0, None, 0, None)
            .map_err(|e| anyhow::anyhow!("EVision V2 BEGIN_CONFIGURE failed (err={})", e))?;
        let mut cur_prof = [0u8; 1];
        self.read(EVISION_V2_CMD_READ_CONFIG, 0x00, &mut cur_prof)
            .map_err(|e| anyhow::anyhow!("EVision V2 READ_CONFIG profile failed (err={})", e))?;
        let prof = if cur_prof[0] > 2 {
            let z = [0u8];
            self.write_block(EVISION_V2_CMD_WRITE_CONFIG, 0x00, &z)
                .map_err(|e| anyhow::anyhow!("EVision V2 reset profile failed (err={})", e))?;
            0u16
        } else {
            cur_prof[0] as u16
        };
        let mut offset = prof * 0x40 + 0x01;
        let size = match part {
            EVisionV2KeyboardPart::Keyboard => 18usize,
            EVisionV2KeyboardPart::Logo | EVisionV2KeyboardPart::EndorfyEdge => {
                offset += 0x1A;
                0x23 - 0x1A + 1
            }
            EVisionV2KeyboardPart::Edge => {
                offset += 0x24;
                0x2B - 0x24
            }
        };
        self.write_block(EVISION_V2_CMD_WRITE_CONFIG, offset, &buffer[..size])
            .map_err(|e| anyhow::anyhow!("EVision V2 WRITE_CONFIG failed (err={})", e))?;
        if part == EVisionV2KeyboardPart::Keyboard && cfg.mode as i32 == EVISION_V2_MODE_CUSTOM {
            self.write_block(EVISION_V2_CMD_WRITE_CONFIG, prof * 0x40 + 0x01 + 0x19, &[cfg.ledmode])
                .map_err(|e| anyhow::anyhow!("EVision V2 WRITE_CONFIG custom failed (err={})", e))?;
        }
        self.query(EVISION_V2_CMD_END_CONFIGURE, 0, None, 0, None)
            .map_err(|e| anyhow::anyhow!("EVision V2 END_CONFIGURE failed (err={})", e))?;
        Ok(())
    }

    fn end_leds_direct(&self) -> Result<()> {
        self.query(EVISION_V2_CMD_END_DYNAMIC_COLORS, 0, None, 0, None)
            .map_err(|e| anyhow::anyhow!("EVision V2 END_DYNAMIC_COLORS failed (err={})", e))?;
        Ok(())
    }

    fn set_leds_direct(&self, colours: &[RgbColor]) -> Result<()> {
        let count = colours.len().min(self.led_count);
        let mut buf = vec![0u8; 3 * self.map_size];
        for i in 0..count {
            let j = (self.keyvalue_map[i] as usize) * 3;
            if j + 2 < buf.len() {
                buf[j] = colours[i].r();
                buf[j + 1] = colours[i].g();
                buf[j + 2] = colours[i].b();
            }
        }
        self.write_block(EVISION_V2_CMD_SEND_DYNAMIC_COLORS, 0, &buf)
            .map_err(|e| anyhow::anyhow!("EVision V2 SEND_DYNAMIC_COLORS failed (err={})", e))
    }

    fn set_led_direct(&self, led: usize, colour: RgbColor) -> Result<()> {
        if led < self.keyvalue_map.len() {
            let buf = [colour.r(), colour.g(), colour.b()];
            self.write_block(
                EVISION_V2_CMD_SEND_DYNAMIC_COLORS,
                (self.keyvalue_map[led] as u16) * 3,
                &buf,
            )
            .map_err(|e| anyhow::anyhow!("EVision V2 SEND_DYNAMIC_COLORS single failed (err={})", e))?;
        }
        Ok(())
    }

    fn get_leds_custom(&self, colorset: u8, colours: &mut [RgbColor]) {
        if colorset > 9 {
            return;
        }
        let mut buf = vec![0u8; 3 * self.map_size];
        if self.read(EVISION_V2_CMD_READ_CUSTOM_COLORS, 512 * colorset as u16, &mut buf).is_ok() {
            let count = colours.len().min(self.led_count);
            for i in 0..count {
                let j = (self.keyvalue_map[i] as usize) * 3;
                if j + 2 < buf.len() {
                    colours[i] = RgbColor::from_rgb(buf[j], buf[j + 1], buf[j + 2]);
                }
            }
        }
    }

    fn set_leds_custom(&self, colorset: u8, colours: &[RgbColor]) -> Result<()> {
        if colorset > 9 {
            return Ok(());
        }
        let mut buf = vec![0u8; 3 * self.map_size];
        let count = colours.len().min(self.led_count);
        for i in 0..count {
            let j = (self.keyvalue_map[i] as usize) * 3;
            if j + 2 < buf.len() {
                buf[j] = colours[i].r();
                buf[j + 1] = colours[i].g();
                buf[j + 2] = colours[i].b();
            }
        }
        self.query(EVISION_V2_CMD_BEGIN_CONFIGURE, 0, None, 0, None)
            .map_err(|e| anyhow::anyhow!("EVision V2 BEGIN_CONFIGURE failed (err={})", e))?;
        self.write_block(EVISION_V2_CMD_WRITE_CUSTOM_COLORS, 512 * colorset as u16, &buf)
            .map_err(|e| anyhow::anyhow!("EVision V2 WRITE_CUSTOM_COLORS failed (err={})", e))?;
        self.query(EVISION_V2_CMD_END_CONFIGURE, 0, None, 0, None)
            .map_err(|e| anyhow::anyhow!("EVision V2 END_CONFIGURE failed (err={})", e))?;
        Ok(())
    }
}

pub struct EVisionV2KeyboardController {
    shared: Arc<EVisionV2Shared>,
    part: EVisionV2KeyboardPart,
    was_direct: bool,
    state: ControllerState,
}

impl EVisionV2KeyboardController {
    pub fn new(shared: Arc<EVisionV2Shared>, part: EVisionV2KeyboardPart) -> Self {
        let mut name = shared.name.clone();
        let modes = match part {
            EVisionV2KeyboardPart::Keyboard => Self::setup_keyboard_modes(),
            EVisionV2KeyboardPart::Logo => {
                name.push_str(" Logo");
                Self::setup_logo_edge_modes()
            }
            EVisionV2KeyboardPart::Edge => {
                name.push_str(" Edge");
                Self::setup_logo_edge_modes()
            }
            EVisionV2KeyboardPart::EndorfyEdge => Self::setup_edge_modes(),
        };

        let (led_names, mmap, count, h, w): (&[&str], &[u32], usize, u32, u32) = match shared.layout {
            EVisionV2KeyboardLayout::Full => (&LED_EVISIONV2, &EVISIONV2_MATRIX, 106, 6, 21),
            EVisionV2KeyboardLayout::Endorfy => (&LED_ENDORFY, &ENDORFY_MATRIX, 104, 6, 21),
            EVisionV2KeyboardLayout::Layout75 => (&LED_EVISIONV2_75, &EVISIONV2_75_MATRIX, 79, 6, 14),
            EVisionV2KeyboardLayout::Wk870 => (&LED_EVISIONV2_WK870, &EVISIONV2_WK870_MATRIX, 82, 6, 17),
        };

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: count as u32,
            leds_max: count as u32,
            leds_count: count as u32,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: h,
                width: w,
                map: mmap.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let leds: Vec<Led> = led_names
            .iter()
            .take(count)
            .enumerate()
            .map(|(i, n)| Led {
                name: (*n).to_string(),
                value: i as u32,
            })
            .collect();

        let mut state = ControllerState {
            name,
            vendor: "Evision".to_string(),
            description: "EVision Keyboard Device".to_string(),
            location: shared.location.clone(),
            device_type: DeviceType::Keyboard,
            zones,
            leds,
            modes,
            active_mode: 0,
            ..Default::default()
        };
        state.setup_colors();

        let mut ctrl = Self {
            shared,
            part,
            was_direct: false,
            state,
        };
        ctrl.load_config();
        ctrl.was_direct = ctrl
            .state
            .modes
            .get(ctrl.state.active_mode)
            .is_some_and(|m| m.value == EVISION_V2_MODE_DIRECT);
        ctrl
    }

    fn setup_keyboard_modes() -> Vec<Mode> {
        let mk_col = |name: &str, value: i32, extra_flags: ModeFlags| Mode {
            name: name.to_string(),
            value,
            flags: extra_flags
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 5,
            speed_max: 0,
            speed: 3,
            colors_min: 1,
            colors_max: 1,
            color_mode: ModeColorMode::Random,
            colors: vec![RgbColor::BLACK; 1],
            brightness_min: 0,
            brightness_max: 4,
            brightness: 4,
            direction: ModeDirection::Left,
            ..Default::default()
        };

        let mut modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: EVISION_V2_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk_col("Color Wave short", EVISION_V2_MODE_COLOR_WAVE_SHORT, ModeFlags::HAS_DIRECTION_LR),
            mk_col("Color Wave long", EVISION_V2_MODE_COLOR_WAVE_LONG, ModeFlags::HAS_DIRECTION_LR),
            mk_col("Color Wheel", EVISION_V2_MODE_COLOR_WHEEL, ModeFlags::HAS_DIRECTION_LR),
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: EVISION_V2_MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 5,
                speed_max: 0,
                speed: 3,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            mk_col("Breathing", EVISION_V2_MODE_BREATHING, ModeFlags::empty()),
            Mode {
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed: 0,
                speed_min: 0,
                speed_max: 0,
                ..mk_col("Static", EVISION_V2_MODE_STATIC, ModeFlags::empty())
            },
            mk_col("Reactive", EVISION_V2_MODE_REACTIVE, ModeFlags::empty()),
            mk_col("Reactive Ripple", EVISION_V2_MODE_REACTIVE_RIPPLE, ModeFlags::empty()),
            mk_col("Reactive Line", EVISION_V2_MODE_REACTIVE_LINE, ModeFlags::empty()),
            mk_col("Starlight", EVISION_V2_MODE_STARLIGHT_FAST, ModeFlags::empty()),
            Mode {
                name: "Blooming".to_string(),
                value: EVISION_V2_MODE_BLOOMING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 5,
                speed_max: 0,
                speed: 3,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave vertical".to_string(),
                value: EVISION_V2_MODE_RAINBOW_WAVE_VERTICAL,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 5,
                speed_max: 0,
                speed: 3,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Up,
                ..Default::default()
            },
            mk_col("Hurricane", EVISION_V2_MODE_HURRICANE, ModeFlags::empty()),
            mk_col("Accumulate", EVISION_V2_MODE_ACCUMULATE, ModeFlags::empty()),
            mk_col("Starlight slow", EVISION_V2_MODE_STARLIGHT_SLOW, ModeFlags::empty()),
            mk_col("Visor", EVISION_V2_MODE_VISOR, ModeFlags::empty()),
            Mode {
                name: "Surmount".to_string(),
                value: EVISION_V2_MODE_SURMOUNT,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Circle".to_string(),
                value: EVISION_V2_MODE_RAINBOW_WAVE_CIRCLE,
                flags: ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        for i in 0..10i32 {
            modes.push(Mode {
                name: format!("Custom {}", i + 1),
                value: EVISION_V2_MODE_CUSTOM | (i << 8),
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            });
        }
        modes
    }

    fn setup_logo_edge_modes() -> Vec<Mode> {
        let mk = |name: &str, value: i32, extra: ModeFlags| Mode {
            name: name.to_string(),
            value,
            flags: extra
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 5,
            speed_max: 0,
            speed: 3,
            colors_min: 1,
            colors_max: 1,
            color_mode: ModeColorMode::Random,
            colors: vec![RgbColor::BLACK; 1],
            brightness_min: 0,
            brightness_max: 4,
            brightness: 4,
            ..Default::default()
        };
        vec![
            mk("Color Wave", 0, ModeFlags::HAS_DIRECTION_LR),
            mk("Breathing", 1, ModeFlags::empty()),
            mk("Yoyo", 2, ModeFlags::empty()),
            mk("Blink", 3, ModeFlags::empty()),
            Mode {
                name: "Static".to_string(),
                value: 4,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::Random,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 5,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ]
    }

    fn setup_edge_modes() -> Vec<Mode> {
        ["Freeze", "Color Wave", "Spectrum Cycle", "Breathing", "Static", "Off"]
            .iter()
            .enumerate()
            .map(|(i, n)| Mode {
                name: (*n).to_string(),
                value: i as i32,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            })
            .collect()
    }

    fn load_config(&mut self) {
        let Some(cfg) = self.shared.get_mode(self.part) else {
            return;
        };
        let mut mode = cfg.mode as i32;
        if self.part == EVisionV2KeyboardPart::Keyboard && mode == EVISION_V2_MODE_CUSTOM {
            mode |= (cfg.ledmode as i32) << 8;
        }
        let dir_bit = u32::from(cfg.direction != 0);

        for (idx, m) in self.state.modes.iter_mut().enumerate() {
            if cfg.random_colours {
                if m.flags.contains(ModeFlags::HAS_RANDOM_COLOR) {
                    m.color_mode = ModeColorMode::Random;
                }
                if let Some(c) = m.colors.first_mut() {
                    *c = RgbColor::WHITE;
                }
            } else {
                if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                    m.color_mode = ModeColorMode::ModeSpecific;
                }
                if let Some(c) = m.colors.first_mut() {
                    *c = cfg.colour;
                }
            }
            if m.value == mode {
                m.brightness = cfg.brightness as u32;
                m.speed = cfg.speed as u32;
                if m.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
                    m.direction = if dir_bit == 0 { ModeDirection::Right } else { ModeDirection::Left };
                } else if m.flags.contains(ModeFlags::HAS_DIRECTION_UD) {
                    m.direction = if dir_bit == 0 { ModeDirection::Down } else { ModeDirection::Up };
                } else if m.flags.contains(ModeFlags::HAS_DIRECTION_HV) {
                    m.direction = if dir_bit == 0 {
                        ModeDirection::Vertical
                    } else {
                        ModeDirection::Horizontal
                    };
                }
                if self.part == EVisionV2KeyboardPart::Keyboard {
                    if mode == EVISION_V2_MODE_SURMOUNT {
                        let c = match cfg.ledmode {
                            0 => RgbColor::from_rgb(0xFF, 0, 0),
                            1 => RgbColor::from_rgb(0xFF, 0xFF, 0),
                            2 => RgbColor::from_rgb(0, 0xFF, 0),
                            3 => RgbColor::from_rgb(0, 0xFF, 0xFF),
                            _ => RgbColor::BLACK,
                        };
                        if let Some(slot) = m.colors.first_mut() {
                            *slot = c;
                        }
                    } else if cfg.mode as i32 == EVISION_V2_MODE_CUSTOM {
                        self.shared.get_leds_custom(cfg.ledmode, &mut self.state.colors);
                    }
                }
                self.state.active_mode = idx;
            }
        }
    }
}

impl RgbController for EVisionV2KeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.part == EVisionV2KeyboardPart::Keyboard {
            self.shared.set_leds_direct(&self.state.colors)?;
            self.was_direct = true;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        if self.part == EVisionV2KeyboardPart::Keyboard && led < self.state.colors.len() {
            self.shared.set_led_direct(led, self.state.colors[led])?;
            self.was_direct = true;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if self.part == EVisionV2KeyboardPart::Keyboard && m.value == EVISION_V2_MODE_DIRECT {
            self.was_direct = true;
            return Ok(());
        }
        if self.part == EVisionV2KeyboardPart::Keyboard && self.was_direct {
            self.shared.end_leds_direct()?;
            self.was_direct = false;
        }
        let dir_raw = match m.direction {
            ModeDirection::Left | ModeDirection::Up | ModeDirection::Horizontal => 0u8,
            _ => 1u8,
        };
        let mut cfg = EVisionV2ModeConfig {
            mode: (m.value & 0xFF) as u8,
            brightness: m.brightness as u8,
            speed: m.speed as u8,
            direction: 1 - (dir_raw & 1),
            random_colours: m.color_mode == ModeColorMode::Random,
            colour: m.colors.first().copied().unwrap_or(RgbColor::BLACK),
            ledmode: 0,
        };
        if self.part == EVisionV2KeyboardPart::Keyboard {
            if cfg.mode as i32 == EVISION_V2_MODE_SURMOUNT {
                let hsv = rgb2hsv(cfg.colour);
                cfg.ledmode = if hsv.hue <= 30 || hsv.hue > 300 {
                    0
                } else if hsv.hue <= 90 {
                    1
                } else if hsv.hue <= 150 {
                    2
                } else {
                    3
                };
            } else if cfg.mode as i32 == EVISION_V2_MODE_CUSTOM {
                cfg.ledmode = ((m.value >> 8) & 0xFF) as u8;
            }
        }
        self.shared.set_mode(self.part, &cfg)?;
        if self.part == EVisionV2KeyboardPart::Keyboard && cfg.mode as i32 == EVISION_V2_MODE_CUSTOM {
            self.shared.get_leds_custom(cfg.ledmode, &mut self.state.colors);
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        if self.part == EVisionV2KeyboardPart::Keyboard {
            let v = self.state.modes[self.state.active_mode].value;
            if (v & 0xFF) == EVISION_V2_MODE_CUSTOM {
                self.shared.set_leds_custom(((v >> 8) & 0xFF) as u8, &self.state.colors)?;
            }
        }
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (17 upstream registrations)
// =========================================================================

pub const EVISION_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(SONIX_VID), Some(EVISION_SONIX_5004_PID)),
    (Some(SONIX_VID), Some(EVISION_SONIX_5104_PID)),
    (Some(SONIX_VID), Some(EVISION_SONIX_5204_PID)),
    (Some(SONIX_VID), Some(EVISION_SONIX_652F_PID)),
    (Some(SONIX_VID), Some(EVISION_SONIX_7672_PID)),
    (Some(SONIX_VID), Some(EVISION_SONIX_7698_PID)),
    (Some(SONIX_VID), Some(EVISION_SONIX_8520_PID)),
    (Some(EVISION_VID), Some(EVISION_5000_PID)),
    (Some(EVISION_VID), Some(EVISION_502A_PID)),
    (Some(EVISION_VID), Some(EVISION_505B_PID)),
    (Some(EVISION_VID), Some(EVISION_5078_PID)),
    (Some(EVISION_VID), Some(EVISION_5064_PID)),
    (Some(EVISION_VID), Some(EVISION_5084_PID)),
    (Some(EVISION_VID), Some(BYGG_CSB_ICL01_PID)),
    (Some(SPCGEAR_VID), Some(ENDORFY_OMNIS_PID)),
    (Some(EVISION_VID), Some(RONIN_HIVE_RAINY_PID)),
    (Some(EVISION_VID), Some(KEEBMONKEY_WK870_PID)),
];

pub fn evision_v1_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(EVisionKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn evision_v2_detector(m: HidMatch, dev_name: &'static str) -> HidSettingsDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo], settings: &SettingsManager| {
        let mut out = Vec::new();
        let additional = settings
            .get_section("EVision2Settings")
            .and_then(|s| s.get("AdditionalZones"))
            .and_then(|v| v.as_bool());

        for info in devices {
            if !m.matches(info) {
                continue;
            }
            if let Some(dev) = open_hid_transport(api, info) {
                let is_75 = info.product_id == RONIN_HIVE_RAINY_PID;
                let is_wk870 = info.product_id == KEEBMONKEY_WK870_PID;
                let layout = if is_75 {
                    EVisionV2KeyboardLayout::Layout75
                } else if is_wk870 {
                    EVisionV2KeyboardLayout::Wk870
                } else {
                    EVisionV2KeyboardLayout::Full
                };
                if let Ok(shared) = EVisionV2Shared::new(dev, info, layout, dev_name) {
                    out.push(Box::new(EVisionV2KeyboardController::new(
                        shared.clone(),
                        EVisionV2KeyboardPart::Keyboard,
                    )) as Box<dyn RgbController>);

                    let add_zones = match additional {
                        Some(v) => v,
                        None => !(is_75 || is_wk870),
                    };
                    if add_zones {
                        out.push(Box::new(EVisionV2KeyboardController::new(
                            shared.clone(),
                            EVisionV2KeyboardPart::Logo,
                        )) as Box<dyn RgbController>);
                        out.push(Box::new(EVisionV2KeyboardController::new(
                            shared.clone(),
                            EVisionV2KeyboardPart::Edge,
                        )) as Box<dyn RgbController>);
                    }
                }
            }
        }
        out
    })
}

pub fn endorfy_detector(m: HidMatch, dev_name: &'static str) -> HidSettingsDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo], settings: &SettingsManager| {
        let mut out = Vec::new();
        let add_zones = settings
            .get_section("EndorfySettings")
            .and_then(|s| s.get("AdditionalZones"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        for info in devices {
            if !m.matches(info) {
                continue;
            }
            if let Some(dev) = open_hid_transport(api, info) {
                if let Ok(shared) = EVisionV2Shared::new(dev, info, EVisionV2KeyboardLayout::Endorfy, dev_name) {
                    out.push(Box::new(EVisionV2KeyboardController::new(
                        shared.clone(),
                        EVisionV2KeyboardPart::Keyboard,
                    )) as Box<dyn RgbController>);
                    if add_zones {
                        out.push(Box::new(EVisionV2KeyboardController::new(
                            shared.clone(),
                            EVisionV2KeyboardPart::EndorfyEdge,
                        )) as Box<dyn RgbController>);
                    }
                }
            }
        }
        out
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    let v1_regs = [
        ("EVision Keyboard 0C45:5004", SONIX_VID, EVISION_SONIX_5004_PID),
        ("EVision Keyboard 0C45:5104", SONIX_VID, EVISION_SONIX_5104_PID),
        ("EVision Keyboard 0C45:5204", SONIX_VID, EVISION_SONIX_5204_PID),
        ("EVision Keyboard 0C45:652F", SONIX_VID, EVISION_SONIX_652F_PID),
        ("EVision Keyboard 0C45:7672", SONIX_VID, EVISION_SONIX_7672_PID),
        ("EVision Keyboard 0C45:7698", SONIX_VID, EVISION_SONIX_7698_PID),
        ("EVision Keyboard 0C45:8520", SONIX_VID, EVISION_SONIX_8520_PID),
        ("EVision Keyboard 320F:5000", EVISION_VID, EVISION_5000_PID),
        ("EVision Keyboard 320F:502A", EVISION_VID, EVISION_502A_PID),
        ("EVision Keyboard 320F:505B", EVISION_VID, EVISION_505B_PID),
        ("EVision Keyboard 320F:5078", EVISION_VID, EVISION_5078_PID),
        ("EVision Keyboard 320F:5064", EVISION_VID, EVISION_5064_PID),
        ("EVision Keyboard 320F:5084", EVISION_VID, EVISION_5084_PID),
    ];
    for &(name, vid, pid) in &v1_regs {
        rm.register_hid_detector(
            name,
            evision_v1_detector(HidMatch::ip(vid, pid, 1, EVISION_KEYBOARD_USAGE_PAGE), name),
        );
    }

    rm.register_hid_detector_with_settings(
        "EVision Keyboard 320F:5041",
        evision_v2_detector(
            HidMatch::ip(EVISION_VID, BYGG_CSB_ICL01_PID, 1, EVISION_KEYBOARD_USAGE_PAGE),
            "EVision Keyboard 320F:5041",
        ),
    );
    rm.register_hid_detector_with_settings(
        "Endorfy Omnis",
        endorfy_detector(
            HidMatch::ip(SPCGEAR_VID, ENDORFY_OMNIS_PID, 1, EVISION_KEYBOARD_USAGE_PAGE),
            "Endorfy Omnis",
        ),
    );
    rm.register_hid_detector_with_settings(
        "EVision Keyboard 320F:5055",
        evision_v2_detector(
            HidMatch::ip(EVISION_VID, RONIN_HIVE_RAINY_PID, 1, EVISION_KEYBOARD_USAGE_PAGE),
            "EVision Keyboard 320F:5055",
        ),
    );
    rm.register_hid_detector_with_settings(
        "KeebMonkey WK870",
        evision_v2_detector(
            HidMatch::ip(EVISION_VID, KEEBMONKEY_WK870_PID, 1, EVISION_KEYBOARD_USAGE_PAGE),
            "KeebMonkey WK870",
        ),
    );

    rm.register_usb_hid_udev_ids("EVisionKeyboardController", EVISION_UDEV_IDS);
}
