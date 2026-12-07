use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::klm::key_names::*;
use super::klm::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardLed, KeyboardMapFillType, KeyboardOpcode,
    KeyboardSize, LayoutValues,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const CLEVO_KB_VID: u16 = 0x048D;
const CLEVO_8291_PID: u16 = 0x600B;
const CLEVO_829X_PID: u16 = 0x8910;

const CLEVO_8291_NUM_ROWS: usize = 6;
const CLEVO_8291_NUM_COLS: usize = 21;
const CLEVO_8291_BRIGHTNESS_MAX: u32 = 0x32;

const CLEVO_829X_NUM_ROWS: usize = 6;
const CLEVO_829X_NUM_COLS: usize = 20;
const CLEVO_829X_BRIGHTNESS_MAX: u32 = 0x0A;

const CLEVO_8291_MODE_DIRECT: i32 = 0x33;
const CLEVO_829X_MODE_DIRECT: i32 = 0xFD;
const CLEVO_MODE_OFF: i32 = 0xFF;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ClevoKbType {
    Ite8291,
    Ite829x,
}

fn clevo_829x_led_id(row: usize, col: usize) -> usize {
    ((row & 0x07) << 5) | (col & 0x1F)
}

fn read_dmi_sku() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/sys/class/dmi/id/product_sku") {
            return s.trim().to_string();
        }
    }
    String::new()
}

fn clevo_tkl_values() -> Vec<u32> {
    vec![
        105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 0, 0,
        84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98, 119, 121, 122,
        63, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 0, 120, 124, 123,
        42, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56,
        21, 77, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 35, 14,
        0, 3, 4, 7, 10, 0, 0, 12, 13, 18, 15,
    ]
}

fn clevo_829x_full_values() -> Vec<u32> {
    vec![
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0, 0,
        0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2D, 0x2E, 0x0E, 0x10, 0x12, 0x30, 0x31, 0x32, 0x33,
        0x40, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x0F, 0x11, 0x13, 0x50, 0x51, 0x52, 0x53,
        0x60, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0, 0x6E, 0x70, 0x71, 0x72,
        0x80, 0, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8F, 0x90, 0x91, 0x92, 0x93,
        0xA0, 0xA2, 0xA3, 0xA4, 0xA5, 0xAA, 0xAB, 0xAC, 0xAE, 0xAF, 0xB0, 0xB1, 0xB2,
    ]
}

const CLEVO_TKL_EDITS: &[KeyboardLed] = &[
    KeyboardLed::new(0, 0, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
    KeyboardLed::new(0, 0, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
    KeyboardLed::new(0, 5, 11, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
    KeyboardLed::new(0, 5, 11, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
    KeyboardLed::new(0, 5, 1, 2, KEY_EN_LEFT_FUNCTION, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 15, 99, KEY_EN_NUMPAD_LOCK, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 16, 100, KEY_EN_NUMPAD_DIVIDE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 17, 101, KEY_EN_NUMPAD_TIMES, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 18, 102, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 15, 78, KEY_EN_NUMPAD_7, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 16, 79, KEY_EN_NUMPAD_8, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 17, 80, KEY_EN_NUMPAD_9, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 18, 81, KEY_EN_NUMPAD_PLUS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 15, 57, KEY_EN_NUMPAD_4, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 16, 58, KEY_EN_NUMPAD_5, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 17, 59, KEY_EN_NUMPAD_6, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 15, 36, KEY_EN_NUMPAD_1, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 16, 37, KEY_EN_NUMPAD_2, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 17, 38, KEY_EN_NUMPAD_3, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 18, 39, KEY_EN_NUMPAD_ENTER, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 15, 16, KEY_EN_NUMPAD_0, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 16, 17, KEY_EN_NUMPAD_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
];

const STELLARIS16A07_EDITS: &[KeyboardLed] = &[
    KeyboardLed::new(0, 6, 15, 15, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 6, 14, 18, KEY_EN_DOWN_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 6, 13, 13, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 18, 17, KEY_EN_NUMPAD_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 16, 16, KEY_EN_NUMPAD_0, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 14, 14, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 11, 12, KEY_EN_RIGHT_CONTROL, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 10, 10, KEY_EN_RIGHT_ALT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 6, 7, KEY_EN_SPACE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 3, 4, KEY_EN_LEFT_ALT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 2, 3, KEY_EN_LEFT_WINDOWS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 1, 2, KEY_EN_LEFT_FUNCTION, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 0, 0, KEY_EN_LEFT_CONTROL, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 19, 39, KEY_EN_NUMPAD_ENTER, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 18, 38, KEY_EN_NUMPAD_3, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 17, 37, KEY_EN_NUMPAD_2, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 16, 36, KEY_EN_NUMPAD_1, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 12, 35, KEY_EN_RIGHT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 11, 33, KEY_EN_FORWARD_SLASH, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 10, 32, KEY_EN_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 9, 31, KEY_EN_COMMA, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 8, 30, KEY_EN_M, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 7, 29, KEY_EN_N, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 6, 28, KEY_EN_B, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 5, 27, KEY_EN_V, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 4, 26, KEY_EN_C, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 3, 25, KEY_EN_X, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 2, 24, KEY_EN_Z, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 1, 23, KEY_EN_ISO_BACK_SLASH, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 0, 22, KEY_EN_LEFT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 18, 59, KEY_EN_NUMPAD_6, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 17, 58, KEY_EN_NUMPAD_5, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 16, 57, KEY_EN_NUMPAD_4, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 13, 77, KEY_EN_ISO_ENTER, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 12, 55, KEY_EN_POUND, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 11, 54, KEY_EN_QUOTE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 10, 53, KEY_EN_SEMICOLON, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 9, 52, KEY_EN_L, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 8, 51, KEY_EN_K, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 7, 50, KEY_EN_J, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 6, 49, KEY_EN_H, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 5, 48, KEY_EN_G, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 4, 47, KEY_EN_F, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 3, 46, KEY_EN_D, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 2, 45, KEY_EN_S, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 1, 44, KEY_EN_A, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 0, 42, KEY_EN_CAPS_LOCK, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 19, 81, KEY_EN_NUMPAD_PLUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 18, 80, KEY_EN_NUMPAD_9, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 17, 79, KEY_EN_NUMPAD_8, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 16, 78, KEY_EN_NUMPAD_7, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 12, 76, KEY_EN_RIGHT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 11, 75, KEY_EN_LEFT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 10, 74, KEY_EN_P, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 9, 73, KEY_EN_O, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 8, 72, KEY_EN_I, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 7, 71, KEY_EN_U, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 6, 70, KEY_EN_Y, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 5, 69, KEY_EN_T, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 4, 68, KEY_EN_R, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 3, 67, KEY_EN_E, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 2, 66, KEY_EN_W, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 1, 65, KEY_EN_Q, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 0, 63, KEY_EN_TAB, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 19, 102, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 18, 101, KEY_EN_NUMPAD_TIMES, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 17, 100, KEY_EN_NUMPAD_DIVIDE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 16, 99, KEY_EN_NUMPAD_LOCK, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 13, 98, KEY_EN_BACKSPACE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 12, 96, KEY_EN_EQUALS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 11, 95, KEY_EN_MINUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 10, 94, KEY_EN_0, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 9, 93, KEY_EN_9, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 8, 92, KEY_EN_8, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 7, 91, KEY_EN_7, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 6, 90, KEY_EN_6, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 5, 89, KEY_EN_5, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 4, 88, KEY_EN_4, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 3, 87, KEY_EN_3, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 2, 86, KEY_EN_2, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 1, 85, KEY_EN_1, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 0, 84, KEY_EN_BACK_TICK, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 19, 124, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 18, 123, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 17, 122, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 16, 121, KEY_EN_HOME, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 15, 120, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 14, 119, KEY_EN_INSERT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 13, 118, KEY_EN_PRINT_SCREEN, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 12, 117, KEY_EN_F12, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 11, 116, KEY_EN_F11, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 10, 115, KEY_EN_F10, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 9, 114, KEY_EN_F9, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 8, 113, KEY_EN_F8, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 7, 112, KEY_EN_F7, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 6, 111, KEY_EN_F6, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 5, 110, KEY_EN_F5, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 4, 109, KEY_EN_F4, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 3, 108, KEY_EN_F3, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 2, 107, KEY_EN_F2, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 1, 106, KEY_EN_F1, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 0, 105, KEY_EN_ESCAPE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
];

pub struct ClevoKeyboardController {
    dev: Box<dyn HidTransport>,
    kb_type: ClevoKbType,
    current_mode_829x: Option<u8>,
    state: ControllerState,
}

impl ClevoKeyboardController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, kb_type: ClevoKbType) -> Self {
        let bmax = match kb_type {
            ClevoKbType::Ite8291 => CLEVO_8291_BRIGHTNESS_MAX,
            ClevoKbType::Ite829x => CLEVO_829X_BRIGHTNESS_MAX,
        };
        let direct_val = match kb_type {
            ClevoKbType::Ite8291 => CLEVO_8291_MODE_DIRECT,
            ClevoKbType::Ite829x => CLEVO_829X_MODE_DIRECT,
        };

        let mut state = new_state(
            "CLEVO Keyboard".to_string(),
            "CLEVO Computers".to_string(),
            DeviceType::Keyboard,
        );
        state.description = "CLEVO Laptop Keyboard".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes.push(Mode {
            name: "Direct".to_string(),
            value: direct_val,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: bmax,
            brightness: bmax,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        });

        match kb_type {
            ClevoKbType::Ite8291 => {
                state.modes.push(Mode {
                    name: "Rainbow".to_string(),
                    value: 0x05,
                    flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                    speed_min: 0x0A,
                    speed_max: 0x00,
                    speed: 0x00,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                });
                state.modes.push(Mode {
                    name: "Wave".to_string(),
                    value: 0x03,
                    flags: ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_DIRECTION_LR
                        | ModeFlags::HAS_DIRECTION_UD
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                    speed_min: 0x0A,
                    speed_max: 0x00,
                    speed: 0x00,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    direction: ModeDirection::Left,
                    colors_min: 1,
                    colors_max: 1,
                    colors: vec![RgbColor::default()],
                    color_mode: ModeColorMode::ModeSpecific,
                    ..Default::default()
                });
                for (mname, val) in [
                    ("Breathing", 0x02),
                    ("Reactive", 0x04),
                    ("Ripple", 0x06),
                    ("Marquee", 0x09),
                    ("Raindrop", 0x0A),
                    ("Aurora", 0x0E),
                    ("Spark", 0x11),
                ] {
                    state.modes.push(Mode {
                        name: mname.to_string(),
                        value: val,
                        flags: ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                        speed_min: 0x0A,
                        speed_max: 0x00,
                        speed: 0x00,
                        brightness_min: 0,
                        brightness_max: bmax,
                        brightness: bmax,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::default()],
                        color_mode: ModeColorMode::ModeSpecific,
                        ..Default::default()
                    });
                }
            }
            ClevoKbType::Ite829x => {
                state.modes.push(Mode {
                    name: "Wave".to_string(),
                    value: 0xA0,
                    flags: ModeFlags::MANUAL_SAVE
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                        | ModeFlags::HAS_RANDOM_COLOR
                        | ModeFlags::HAS_DIRECTION_LR
                        | ModeFlags::HAS_DIRECTION_UD
                        | ModeFlags::HAS_DIRECTION_DIAG,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 0,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    direction: ModeDirection::Left,
                    colors_min: 1,
                    colors_max: 1,
                    colors: vec![RgbColor::from_rgb(255, 0, 0)],
                    color_mode: ModeColorMode::ModeSpecific,
                    ..Default::default()
                });
                for (mname, val) in [("Breathing", 0xA1), ("Flashing", 0xA2), ("Random", 0xA3)] {
                    state.modes.push(Mode {
                        name: mname.to_string(),
                        value: val,
                        flags: ModeFlags::MANUAL_SAVE
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_RANDOM_COLOR,
                        speed_min: 0,
                        speed_max: 10,
                        speed: 0,
                        brightness_min: 0,
                        brightness_max: bmax,
                        brightness: bmax,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(255, 0, 0)],
                        color_mode: ModeColorMode::ModeSpecific,
                        ..Default::default()
                    });
                }
                state.modes.push(Mode {
                    name: "Scan".to_string(),
                    value: 0xA4,
                    flags: ModeFlags::MANUAL_SAVE
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 0,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    colors_min: 2,
                    colors_max: 2,
                    colors: vec![RgbColor::from_rgb(255, 0, 0), RgbColor::from_rgb(0, 0, 255)],
                    color_mode: ModeColorMode::ModeSpecific,
                    ..Default::default()
                });
                state.modes.push(Mode {
                    name: "Snake".to_string(),
                    value: 0xA6,
                    flags: ModeFlags::MANUAL_SAVE
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                        | ModeFlags::HAS_RANDOM_COLOR
                        | ModeFlags::HAS_DIRECTION_DIAG,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 0,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    direction: ModeDirection::UpLeft,
                    colors_min: 1,
                    colors_max: 1,
                    colors: vec![RgbColor::from_rgb(255, 0, 0)],
                    color_mode: ModeColorMode::ModeSpecific,
                    ..Default::default()
                });
                state.modes.push(Mode {
                    name: "Spectrum Cycle".to_string(),
                    value: 0xA7,
                    flags: ModeFlags::MANUAL_SAVE | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 0,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                });
                state.modes.push(Mode {
                    name: "Rainbow Wave".to_string(),
                    value: 0xA8,
                    flags: ModeFlags::MANUAL_SAVE
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_DIRECTION_LR
                        | ModeFlags::HAS_DIRECTION_UD
                        | ModeFlags::HAS_DIRECTION_DIAG,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 0,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    direction: ModeDirection::Left,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                });
                state.modes.push(Mode {
                    name: "Fn Highlight".to_string(),
                    value: 0xAF,
                    flags: ModeFlags::MANUAL_SAVE
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                    brightness_min: 0,
                    brightness_max: bmax,
                    brightness: bmax,
                    colors_min: 1,
                    colors_max: 1,
                    colors: vec![RgbColor::from_rgb(255, 0, 0)],
                    color_mode: ModeColorMode::ModeSpecific,
                    ..Default::default()
                });
            }
        }

        state.modes.push(Mode {
            name: "Off".to_string(),
            value: CLEVO_MODE_OFF,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });

        let mut klm = if kb_type == ClevoKbType::Ite829x {
            let mut vals = LayoutValues::default();
            vals.default_values = clevo_829x_full_values();
            KeyboardLayoutManager::with_values(KeyboardLayout::IsoQwerty, KeyboardSize::Full, vals)
        } else if read_dmi_sku() == "STELLARIS16A07" {
            let mut m = KeyboardLayoutManager::new(KeyboardLayout::IsoQwerty, KeyboardSize::Empty);
            m.change_keys(STELLARIS16A07_EDITS);
            m
        } else {
            let mut vals = LayoutValues::default();
            vals.default_values = clevo_tkl_values();
            let mut m =
                KeyboardLayoutManager::with_values(KeyboardLayout::IsoQwerty, KeyboardSize::Tkl, vals);
            m.change_keys(CLEVO_TKL_EDITS);
            m
        };
        klm.update_dimensions();

        let key_count = klm.get_key_count();
        for i in 0..key_count {
            state.leds.push(Led {
                name: klm.get_key_name_at(i).to_string(),
                value: klm.get_key_value_at(i),
            });
        }
        state.zones.push(Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: key_count as u32,
            leds_max: key_count as u32,
            leds_count: key_count as u32,
            matrix_map: Some(klm.get_key_map(KeyboardMapFillType::Count)),
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        Self {
            dev,
            kb_type,
            current_mode_829x: None,
            state,
        }
    }

    fn write_control_8291(&self, data: &[u8; 8]) {
        let _ = self.dev.send_feature_report(data);
    }

    fn send_cmd_829x(&self, cmd: u8, d0: u8, d1: u8, d2: u8, d3: u8) {
        let buf = [0xCC, cmd, d0, d1, d2, d3];
        let _ = self.dev.send_feature_report(&buf);
    }

    fn send_direct_colors(&self) {
        let (rows, cols) = match self.kb_type {
            ClevoKbType::Ite8291 => (CLEVO_8291_NUM_ROWS, CLEVO_8291_NUM_COLS),
            ClevoKbType::Ite829x => (CLEVO_829X_NUM_ROWS, CLEVO_829X_NUM_COLS),
        };
        let mode = &self.state.modes[self.state.active_mode];
        let brightness = mode.brightness as u8;
        let speed = mode.speed as u8;

        let map_size = match self.kb_type {
            ClevoKbType::Ite829x => clevo_829x_led_id(rows - 1, cols - 1) + 1,
            ClevoKbType::Ite8291 => rows * cols,
        };
        let mut color_buf = vec![RgbColor::default(); map_size];
        for (i, led) in self.state.leds.iter().enumerate() {
            if (led.value as usize) < map_size {
                color_buf[led.value as usize] = self.state.colors[i];
            }
        }

        match self.kb_type {
            ClevoKbType::Ite829x => {
                let b = brightness.min(CLEVO_829X_BRIGHTNESS_MAX as u8);
                self.send_cmd_829x(0x09, b, speed, 0, 0);
                for r in 0..rows {
                    for c in 0..cols {
                        let lid = clevo_829x_led_id(r, c);
                        let col = color_buf[lid];
                        self.send_cmd_829x(0x01, lid as u8, col.r(), col.g(), col.b());
                    }
                }
            }
            ClevoKbType::Ite8291 => {
                let b = brightness.min(CLEVO_8291_BRIGHTNESS_MAX as u8);
                self.write_control_8291(&[0x08, 0x02, 0x33, 0, b, 0, 0, 0]);
                for r in 0..rows {
                    self.write_control_8291(&[0x16, 0, r as u8, 0, 0, 0, 0, 0]);
                    let mut row_buf = [0u8; 65];
                    for c in 0..cols {
                        let col = color_buf[r * cols + c];
                        row_buf[2 + c] = col.b();
                        row_buf[2 + cols + c] = col.g();
                        row_buf[2 + cols * 2 + c] = col.r();
                    }
                    let _ = self.dev.write(&row_buf);
                }
            }
        }
    }
}

impl RgbController for ClevoKeyboardController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_direct_colors();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.send_direct_colors();
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.send_direct_colors();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == CLEVO_MODE_OFF {
            match self.kb_type {
                ClevoKbType::Ite8291 => self.write_control_8291(&[0x08, 0x01, 0, 0, 0, 0, 0, 0]),
                ClevoKbType::Ite829x => self.send_cmd_829x(0x09, 0, 0, 0, 0),
            }
            return Ok(());
        }
        let direct_val = match self.kb_type {
            ClevoKbType::Ite8291 => CLEVO_8291_MODE_DIRECT,
            ClevoKbType::Ite829x => CLEVO_829X_MODE_DIRECT,
        };
        if mode.value == direct_val {
            self.send_direct_colors();
            return Ok(());
        }
        match self.kb_type {
            ClevoKbType::Ite8291 => {
                for (i, c) in mode.colors.iter().enumerate() {
                    self.write_control_8291(&[0x14, 0, (i + 1) as u8, c.r(), c.g(), c.b(), 0, 0]);
                }
                let behav = match mode.direction {
                    ModeDirection::Left => 0x01,
                    ModeDirection::Right => 0x02,
                    ModeDirection::Up => 0x03,
                    ModeDirection::Down => 0x04,
                    _ => 0x00,
                };
                self.write_control_8291(&[
                    0x08,
                    0x02,
                    mode.value as u8,
                    mode.speed as u8,
                    mode.brightness as u8,
                    0x08,
                    behav,
                    0,
                ]);
            }
            ClevoKbType::Ite829x => {
                let mode_val = mode.value as u8;
                let mode_changed = self.current_mode_829x != Some(mode_val);
                self.current_mode_829x = Some(mode_val);
                let anim_id = match mode_val {
                    0xA0 | 0xA8 => Some(0x04),
                    0xA3 => Some(0x09),
                    0xA4 => Some(0x0A),
                    0xA6 => Some(0x0B),
                    0xA7 => Some(0x02),
                    _ => None,
                };
                if mode_changed {
                    if let Some(id) = anim_id {
                        self.send_cmd_829x(0x00, id, 0, 0, 0);
                    }
                }

                let c0 = mode.colors.first().copied().unwrap_or_default();
                let custom = mode.color_mode != ModeColorMode::Random && !mode.colors.is_empty();
                let base = if custom { 0xA1 } else { 0x71 };

                if mode_val == 0xA0 || mode_val == 0xA8 {
                    let wave_idx = match mode.direction {
                        ModeDirection::Left => 6,
                        ModeDirection::Right => 7,
                        ModeDirection::Up => 4,
                        ModeDirection::Down => 5,
                        ModeDirection::Horizontal => 6,
                        ModeDirection::Vertical => 4,
                        ModeDirection::UpLeft => 0,
                        ModeDirection::UpRight => 1,
                        ModeDirection::DownLeft => 2,
                        ModeDirection::DownRight => 3,
                    };
                    let slot = base + wave_idx;
                    if custom {
                        self.send_cmd_829x(0x15, slot, c0.r(), c0.g(), c0.b());
                    } else {
                        self.send_cmd_829x(0x15, slot, 0, 0, 0);
                    }
                } else if mode_val == 0xA6 {
                    let snake_idx = match mode.direction {
                        ModeDirection::UpRight => 1,
                        ModeDirection::DownLeft => 2,
                        ModeDirection::DownRight => 3,
                        _ => 0,
                    };
                    let slot = base + snake_idx;
                    if custom {
                        self.send_cmd_829x(0x16, slot, c0.r(), c0.g(), c0.b());
                    } else {
                        self.send_cmd_829x(0x16, slot, 0, 0, 0);
                    }
                } else if mode_val == 0xA1 {
                    if custom {
                        self.send_cmd_829x(0x0A, 0xAA, c0.r(), c0.g(), c0.b());
                    } else {
                        self.send_cmd_829x(0x0A, 0, 0, 0, 0);
                    }
                } else if mode_val == 0xA2 {
                    if custom {
                        self.send_cmd_829x(0x0B, 0xAA, c0.r(), c0.g(), c0.b());
                    } else {
                        self.send_cmd_829x(0x0B, 0, 0, 0, 0);
                    }
                } else if mode_val == 0xA3 {
                    if custom {
                        self.send_cmd_829x(0x18, 0xA1, c0.r(), c0.g(), c0.b());
                    }
                } else if mode_val == 0xA4 {
                    for (i, c) in mode.colors.iter().take(2).enumerate() {
                        self.send_cmd_829x(0x17, 0xA1 + i as u8, c.r(), c.g(), c.b());
                    }
                } else if mode_val == 0xAF {
                    const FN_KEYS: [u8; 19] = [
                        0x01, 0x02, 0x03, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x21,
                        0x23, 0x31, 0x32, 0x33, 0x53, 0x73, 0xA2,
                    ];
                    if !mode.colors.is_empty() {
                        self.send_cmd_829x(0x00, 0x0C, 0, 0, 0);
                        for &key in &FN_KEYS {
                            self.send_cmd_829x(0x01, key, c0.r(), c0.g(), c0.b());
                        }
                    }
                }
                let b = (mode.brightness as u8).min(CLEVO_829X_BRIGHTNESS_MAX as u8);
                self.send_cmd_829x(0x09, b, mode.speed as u8, 0, 0);
            }
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        if self.kb_type == ClevoKbType::Ite829x {
            self.send_cmd_829x(0x20, 0x01, 0, 0, 0);
        }
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "CLEVO Keyboard (ITE 8291)",
        HardwareHidMatch::new(
            Some(CLEVO_KB_VID),
            Some(CLEVO_8291_PID),
            None,
            Some(0xFF03),
            Some(0x0001),
        ),
        |dev, info| {
            Some(Box::new(ClevoKeyboardController::open(
                dev,
                info,
                ClevoKbType::Ite8291,
            )))
        },
    );
    register_hid_entry(
        rm,
        "CLEVO Keyboard (ITE 829x)",
        HardwareHidMatch::new(
            Some(CLEVO_KB_VID),
            Some(CLEVO_829X_PID),
            None,
            Some(0xFF89),
            Some(0x00CC),
        ),
        |dev, info| {
            Some(Box::new(ClevoKeyboardController::open(
                dev,
                info,
                ClevoKbType::Ite829x,
            )))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn clevo_8291_and_829x_direct_framing() {
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: CLEVO_KB_VID,
            product_id: CLEVO_8291_PID,
            serial_number: String::new(),
            manufacturer: "CLEVO".to_string(),
            product_string: "ITE 8291".to_string(),
            interface_number: 1,
            usage_page: 0xFF03,
            usage: 0x01,
        };

        let m1 = MockHidTransport::new();
        let mut kb1 = ClevoKeyboardController::open(Box::new(m1.clone()), &info, ClevoKbType::Ite8291);
        assert_eq!(kb1.state().zones[0].zone_type, ZoneType::Matrix);
        assert_eq!(kb1.state().modes.len(), 11);
        kb1.device_update_leds().unwrap();
        assert_eq!(m1.writes().len(), CLEVO_8291_NUM_ROWS);
        assert_eq!(m1.writes()[0].len(), 65);

        let m2 = MockHidTransport::new();
        let mut kb2 = ClevoKeyboardController::open(Box::new(m2.clone()), &info, ClevoKbType::Ite829x);
        assert_eq!(kb2.state().modes.len(), 11);
        kb2.device_update_leds().unwrap();
        assert_eq!(
            m2.feature_reports_sent().len(),
            1 + CLEVO_829X_NUM_ROWS * CLEVO_829X_NUM_COLS
        );
        assert_eq!(m2.feature_reports_sent()[0][0..2], [0xCC, 0x09]);
        kb2.device_save_mode().unwrap();
        assert_eq!(m2.feature_reports_sent().last().unwrap(), &[0xCC, 0x20, 0x01, 0, 0, 0]);

        // Regression: 829x mode switching sends anim select [0xCC, 0x00, anim_id], direction table, Random 0xA3, and Fn Highlight
        m2.clear();
        kb2.state_mut().active_mode = 1; // Wave (0xA0)
        kb2.state_mut().modes[1].direction = ModeDirection::Right;
        kb2.device_update_mode().unwrap();
        let w_wave = m2.feature_reports_sent();
        assert_eq!(w_wave[0], vec![0xCC, 0x00, 0x04, 0, 0, 0]);
        assert_eq!(w_wave[1][0..3], [0xCC, 0x15, 0xA1 + 7]);

        m2.clear();
        kb2.state_mut().active_mode = 4; // Random (0xA3)
        kb2.device_update_mode().unwrap();
        let w_rand = m2.feature_reports_sent();
        assert_eq!(w_rand[0], vec![0xCC, 0x00, 0x09, 0, 0, 0]);
        assert_eq!(w_rand[1][0..3], [0xCC, 0x18, 0xA1]);

        m2.clear();
        kb2.state_mut().active_mode = 9; // Fn Highlight (0xAF)
        kb2.device_update_mode().unwrap();
        let w_fn = m2.feature_reports_sent();
        assert_eq!(w_fn[0], vec![0xCC, 0x00, 0x0C, 0, 0, 0]);
        assert_eq!(w_fn[1][0..2], [0xCC, 0x01]);
    }
}
