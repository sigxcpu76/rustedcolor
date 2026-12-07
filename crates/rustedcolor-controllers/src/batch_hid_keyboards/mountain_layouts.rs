#![allow(dead_code)]
use crate::batch_hid_keyboards::common::key_names::*;
use crate::batch_hid_keyboards::keyboard_layout::{KeyboardLed, KeyboardOpcode};

pub const MOUNTAIN_NA: u32 = 0xFFFF_FFFF;
const IDX_EDGE_00: u32 = 0;
const IDX_EDGE_01: u32 = 1;
const IDX_EDGE_02: u32 = 2;
const IDX_EDGE_03: u32 = 3;
const IDX_EDGE_04: u32 = 4;
const IDX_EDGE_05: u32 = 5;
const IDX_EDGE_06: u32 = 6;
const IDX_EDGE_07: u32 = 7;
const IDX_EDGE_08: u32 = 8;
const IDX_EDGE_09: u32 = 9;
const IDX_EDGE_10: u32 = 10;
const IDX_EDGE_11: u32 = 11;
const IDX_EDGE_12: u32 = 12;
const IDX_EDGE_13: u32 = 13;
const IDX_EDGE_14: u32 = 14;
const IDX_EDGE_15: u32 = 15;
const IDX_EDGE_16: u32 = 16;
const IDX_EDGE_17: u32 = 17;
const IDX_EDGE_18: u32 = 18;
const IDX_EDGE_19: u32 = 19;
const IDX_EDGE_20: u32 = 20;
const IDX_EDGE_21: u32 = 21;
const IDX_EDGE_22: u32 = 22;
const IDX_EDGE_23: u32 = 23;
const IDX_EDGE_24: u32 = 24;
const IDX_EDGE_25: u32 = 25;
const IDX_EDGE_26: u32 = 26;
const IDX_EDGE_27: u32 = 27;
const IDX_EDGE_28: u32 = 28;
const IDX_EDGE_29: u32 = 29;
const IDX_EDGE_30: u32 = 30;
const IDX_EDGE_31: u32 = 31;
const IDX_EDGE_32: u32 = 32;
const IDX_EDGE_33: u32 = 33;
const IDX_EDGE_34: u32 = 34;
const IDX_EDGE_35: u32 = 35;
const IDX_EDGE_36: u32 = 36;
const IDX_EDGE_37: u32 = 37;
const IDX_EDGE_38: u32 = 38;
const IDX_EDGE_39: u32 = 39;
const IDX_EDGE_40: u32 = 40;
const IDX_EDGE_41: u32 = 41;
const IDX_EDGE_42: u32 = 42;
const IDX_EDGE_43: u32 = 43;
const IDX_EDGE_44: u32 = 44;
const IDX_EDGE_45: u32 = 45;

const IDX_KEY_EN_ESCAPE: u32 = 0;
const IDX_KEY_EN_BACK_TICK: u32 = 1;
const IDX_KEY_EN_TAB: u32 = 2;
const IDX_KEY_EN_CAPS_LOCK: u32 = 3;
const IDX_KEY_EN_LEFT_SHIFT: u32 = 4;
const IDX_KEY_EN_LEFT_CONTROL: u32 = 5;
const IDX_KEY_EN_NUMPAD_LOCK: u32 = 6;
const IDX_KEY_EN_NUMPAD_PLUS: u32 = 7;
const IDX_KEY_EN_UNUSED_8: u32 = 8;
const IDX_KEY_EN_F1: u32 = 9;
const IDX_KEY_EN_1: u32 = 10;
const IDX_KEY_EN_Q: u32 = 11;
const IDX_KEY_EN_A: u32 = 12;
const IDX_KEY_EN_UNUSED_13: u32 = 13;
const IDX_KEY_EN_LEFT_WINDOWS: u32 = 14;
const IDX_KEY_EN_NUMPAD_TIMES: u32 = 15;
const IDX_KEY_EN_NUMPAD_MINUS: u32 = 16;
const IDX_KEY_EN_UNUSED_17: u32 = 17;
const IDX_KEY_EN_F2: u32 = 18;
const IDX_KEY_EN_2: u32 = 19;
const IDX_KEY_EN_W: u32 = 20;
const IDX_KEY_EN_S: u32 = 21;
const IDX_KEY_EN_Z: u32 = 22;
const IDX_KEY_EN_LEFT_ALT: u32 = 23;
const IDX_KEY_EN_NUMPAD_DIVIDE: u32 = 24;
const IDX_KEY_EN_UNUSED_25: u32 = 25;
const IDX_KEY_EN_UNUSED_26: u32 = 26;
const IDX_KEY_EN_F3: u32 = 27;
const IDX_KEY_EN_3: u32 = 28;
const IDX_KEY_EN_E: u32 = 29;
const IDX_KEY_EN_D: u32 = 30;
const IDX_KEY_EN_X: u32 = 31;
const IDX_KEY_EN_UNUSED_32: u32 = 32;
const IDX_KEY_EN_NUMPAD_ENTER: u32 = 33;
const IDX_KEY_EN_NUMPAD_1: u32 = 34;
const IDX_KEY_EN_UNUSED_35: u32 = 35;
const IDX_KEY_EN_F4: u32 = 36;
const IDX_KEY_EN_4: u32 = 37;
const IDX_KEY_EN_R: u32 = 38;
const IDX_KEY_EN_F: u32 = 39;
const IDX_KEY_EN_C: u32 = 40;
const IDX_KEY_EN_SPACE: u32 = 41;
const IDX_KEY_EN_NUMPAD_2: u32 = 42;
const IDX_KEY_EN_NUMPAD_3: u32 = 43;
const IDX_KEY_EN_UNUSED_44: u32 = 44;
const IDX_KEY_EN_F5: u32 = 45;
const IDX_KEY_EN_5: u32 = 46;
const IDX_KEY_EN_T: u32 = 47;
const IDX_KEY_EN_G: u32 = 48;
const IDX_KEY_EN_V: u32 = 49;
const IDX_KEY_EN_UNUSED_50: u32 = 50;
const IDX_KEY_EN_NUMPAD_4: u32 = 51;
const IDX_KEY_EN_NUMPAD_5: u32 = 52;
const IDX_KEY_EN_UNUSED_53: u32 = 53;
const IDX_KEY_EN_F6: u32 = 54;
const IDX_KEY_EN_6: u32 = 55;
const IDX_KEY_EN_Y: u32 = 56;
const IDX_KEY_EN_H: u32 = 57;
const IDX_KEY_EN_B: u32 = 58;
const IDX_KEY_EN_UNUSED_59: u32 = 59;
const IDX_KEY_EN_NUMPAD_6: u32 = 60;
const IDX_KEY_EN_NUMPAD_7: u32 = 61;
const IDX_KEY_EN_UNUSED_62: u32 = 62;
const IDX_KEY_EN_F7: u32 = 63;
const IDX_KEY_EN_7: u32 = 64;
const IDX_KEY_EN_U: u32 = 65;
const IDX_KEY_EN_J: u32 = 66;
const IDX_KEY_EN_N: u32 = 67;
const IDX_KEY_EN_RIGHT_ALT: u32 = 68;
const IDX_KEY_EN_NUMPAD_8: u32 = 69;
const IDX_KEY_EN_NUMPAD_9: u32 = 70;
const IDX_KEY_EN_UNUSED_71: u32 = 71;
const IDX_KEY_EN_F8: u32 = 72;
const IDX_KEY_EN_8: u32 = 73;
const IDX_KEY_EN_I: u32 = 74;
const IDX_KEY_EN_K: u32 = 75;
const IDX_KEY_EN_M: u32 = 76;
const IDX_KEY_EN_RIGHT_WINDOWS: u32 = 77;
const IDX_KEY_EN_NUMPAD_0: u32 = 78;
const IDX_KEY_EN_NUMPAD_PERIOD: u32 = 79;
const IDX_KEY_EN_UNUSED_80: u32 = 80;
const IDX_KEY_EN_F9: u32 = 81;
const IDX_KEY_EN_9: u32 = 82;
const IDX_KEY_EN_O: u32 = 83;
const IDX_KEY_EN_L: u32 = 84;
const IDX_KEY_EN_COMMA: u32 = 85;
const IDX_KEY_EN_RIGHT_FUNCTION: u32 = 86;
const IDX_KEY_EN_BACKSPACE: u32 = 87;
const IDX_KEY_EN_DELETE: u32 = 88;
const IDX_KEY_EN_UNUSED_89: u32 = 89;
const IDX_KEY_EN_F10: u32 = 90;
const IDX_KEY_EN_0: u32 = 91;
const IDX_KEY_EN_P: u32 = 92;
const IDX_KEY_EN_SEMICOLON: u32 = 93;
const IDX_KEY_EN_PERIOD: u32 = 94;
const IDX_KEY_EN_RIGHT_CONTROL: u32 = 95;
const IDX_KEY_EN_INSERT: u32 = 96;
const IDX_KEY_EN_END: u32 = 97;
const IDX_KEY_EN_UNUSED_98: u32 = 98;
const IDX_KEY_EN_F11: u32 = 99;
const IDX_KEY_EN_MINUS: u32 = 100;
const IDX_KEY_EN_LEFT_BRACKET: u32 = 101;
const IDX_KEY_EN_QUOTE: u32 = 102;
const IDX_KEY_EN_FORWARD_SLASH: u32 = 103;
const IDX_KEY_EN_LEFT_ARROW: u32 = 104;
const IDX_KEY_EN_HOME: u32 = 105;
const IDX_KEY_EN_PAGE_DOWN: u32 = 106;
const IDX_KEY_EN_UNUSED_107: u32 = 107;
const IDX_KEY_EN_F12: u32 = 108;
const IDX_KEY_EN_EQUALS: u32 = 109;
const IDX_KEY_EN_RIGHT_BRACKET: u32 = 110;
const IDX_KEY_EN_UNUSED_111: u32 = 111;
const IDX_KEY_EN_UNUSED_112: u32 = 112;
const IDX_KEY_EN_DOWN_ARROW: u32 = 113;
const IDX_KEY_EN_SCROLL_LOCK: u32 = 114;
const IDX_KEY_EN_PAGE_UP: u32 = 115;
const IDX_KEY_EN_UNUSED_116: u32 = 116;
const IDX_KEY_EN_PRINT_SCREEN: u32 = 117;
const IDX_KEY_EN_UNUSED_118: u32 = 118;
const IDX_KEY_EN_ANSI_BACK_SLASH: u32 = 119;
const IDX_KEY_EN_ANSI_ENTER: u32 = 120;
const IDX_KEY_EN_RIGHT_SHIFT: u32 = 121;
const IDX_KEY_EN_RIGHT_ARROW: u32 = 122;
const IDX_KEY_EN_PAUSE_BREAK: u32 = 123;
const IDX_KEY_EN_UP_ARROW: u32 = 124;

const IDX_WHEEL: u32 = 0;

pub static MATRIX_TKL_MAP: &[u32] = &[0, MOUNTAIN_NA, 8, 14, 19, 24, MOUNTAIN_NA, 30, 36, 40, 45, MOUNTAIN_NA, 53, 59, 65, 70, 74, 78, 83, 1, 6, 9, 15, 20, 25, 29, 31, 37, 41, 46, MOUNTAIN_NA, 54, 60, 66, MOUNTAIN_NA, 75, 79, 84, 2, MOUNTAIN_NA, 10, 16, 21, 26, MOUNTAIN_NA, 32, 38, 42, 47, 50, 55, 61, 67, 71, 76, 80, 85, 3, MOUNTAIN_NA, 11, 17, 22, 27, MOUNTAIN_NA, 33, 39, 43, 48, 51, 56, 62, MOUNTAIN_NA, 72, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 4, MOUNTAIN_NA, 12, 18, 23, 28, MOUNTAIN_NA, 34, MOUNTAIN_NA, 44, 49, 52, 57, 63, 68, MOUNTAIN_NA, MOUNTAIN_NA, 81, MOUNTAIN_NA, 5, 7, 13, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 35, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 58, 64, 69, 73, 77, 82, 86];

pub static MATRIX_NUM_MAP: &[u32] = &[MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 0, 5, 9, 14, 1, 6, 10, 15, 2, 7, 11, MOUNTAIN_NA, 3, 8, 12, 16, 4, MOUNTAIN_NA, 13, MOUNTAIN_NA];

pub static MATRIX_TKL_MAP_LUT: &[u32] = &[IDX_KEY_EN_ESCAPE, IDX_KEY_EN_BACK_TICK, IDX_KEY_EN_TAB, IDX_KEY_EN_CAPS_LOCK, IDX_KEY_EN_LEFT_SHIFT, IDX_KEY_EN_LEFT_CONTROL, IDX_KEY_EN_1, IDX_KEY_EN_LEFT_WINDOWS, IDX_KEY_EN_F1, IDX_KEY_EN_2, IDX_KEY_EN_Q, IDX_KEY_EN_A, IDX_KEY_EN_Z, IDX_KEY_EN_LEFT_ALT, IDX_KEY_EN_F2, IDX_KEY_EN_3, IDX_KEY_EN_W, IDX_KEY_EN_S, IDX_KEY_EN_X, IDX_KEY_EN_F3, IDX_KEY_EN_4, IDX_KEY_EN_E, IDX_KEY_EN_D, IDX_KEY_EN_C, IDX_KEY_EN_F4, IDX_KEY_EN_5, IDX_KEY_EN_R, IDX_KEY_EN_F, IDX_KEY_EN_V, IDX_KEY_EN_6, IDX_KEY_EN_F5, IDX_KEY_EN_7, IDX_KEY_EN_T, IDX_KEY_EN_G, IDX_KEY_EN_B, IDX_KEY_EN_SPACE, IDX_KEY_EN_F6, IDX_KEY_EN_8, IDX_KEY_EN_Y, IDX_KEY_EN_H, IDX_KEY_EN_F7, IDX_KEY_EN_9, IDX_KEY_EN_U, IDX_KEY_EN_J, IDX_KEY_EN_N, IDX_KEY_EN_F8, IDX_KEY_EN_0, IDX_KEY_EN_I, IDX_KEY_EN_K, IDX_KEY_EN_M, IDX_KEY_EN_O, IDX_KEY_EN_L, IDX_KEY_EN_COMMA, IDX_KEY_EN_F9, IDX_KEY_EN_MINUS, IDX_KEY_EN_P, IDX_KEY_EN_SEMICOLON, IDX_KEY_EN_PERIOD, IDX_KEY_EN_RIGHT_ALT, IDX_KEY_EN_F10, IDX_KEY_EN_EQUALS, IDX_KEY_EN_LEFT_BRACKET, IDX_KEY_EN_QUOTE, IDX_KEY_EN_FORWARD_SLASH, IDX_KEY_EN_RIGHT_WINDOWS, IDX_KEY_EN_F11, IDX_KEY_EN_BACKSPACE, IDX_KEY_EN_RIGHT_BRACKET, IDX_KEY_EN_RIGHT_SHIFT, IDX_KEY_EN_RIGHT_FUNCTION, IDX_KEY_EN_F12, IDX_KEY_EN_ANSI_BACK_SLASH, IDX_KEY_EN_ANSI_ENTER, IDX_KEY_EN_RIGHT_CONTROL, IDX_KEY_EN_PRINT_SCREEN, IDX_KEY_EN_INSERT, IDX_KEY_EN_DELETE, IDX_KEY_EN_LEFT_ARROW, IDX_KEY_EN_SCROLL_LOCK, IDX_KEY_EN_HOME, IDX_KEY_EN_END, IDX_KEY_EN_UP_ARROW, IDX_KEY_EN_DOWN_ARROW, IDX_KEY_EN_PAUSE_BREAK, IDX_KEY_EN_PAGE_UP, IDX_KEY_EN_PAGE_DOWN, IDX_KEY_EN_RIGHT_ARROW];

pub static MATRIX_NUM_MAP_LUT: &[u32] = &[IDX_KEY_EN_NUMPAD_LOCK, IDX_KEY_EN_NUMPAD_7, IDX_KEY_EN_NUMPAD_4, IDX_KEY_EN_NUMPAD_1, IDX_KEY_EN_NUMPAD_0, IDX_KEY_EN_NUMPAD_DIVIDE, IDX_KEY_EN_NUMPAD_8, IDX_KEY_EN_NUMPAD_5, IDX_KEY_EN_NUMPAD_2, IDX_KEY_EN_NUMPAD_TIMES, IDX_KEY_EN_NUMPAD_9, IDX_KEY_EN_NUMPAD_6, IDX_KEY_EN_NUMPAD_3, IDX_KEY_EN_NUMPAD_PERIOD, IDX_KEY_EN_NUMPAD_MINUS, IDX_KEY_EN_NUMPAD_PLUS, IDX_KEY_EN_NUMPAD_ENTER];

pub static MATRIX_EDGE_TKL_MAP_LUT: &[u32] = &[IDX_EDGE_16, IDX_EDGE_17, IDX_EDGE_18, IDX_EDGE_19, IDX_EDGE_13, IDX_EDGE_20, IDX_EDGE_14, IDX_EDGE_21, IDX_EDGE_15, IDX_EDGE_22, IDX_EDGE_07, IDX_EDGE_23, IDX_EDGE_06, IDX_EDGE_24, IDX_EDGE_05, IDX_EDGE_25, IDX_EDGE_04, IDX_EDGE_26, IDX_EDGE_03, IDX_EDGE_27, IDX_EDGE_02, IDX_EDGE_28, IDX_EDGE_01, IDX_EDGE_29, IDX_EDGE_00, IDX_EDGE_30, IDX_EDGE_45, IDX_EDGE_12, IDX_EDGE_09, IDX_EDGE_08, IDX_EDGE_10, IDX_EDGE_11];

pub static MATRIX_EDGE_NUMPAD_MAP_LUT: &[u32] = &[IDX_EDGE_31, IDX_EDGE_32, IDX_EDGE_33, IDX_EDGE_34, IDX_EDGE_44, IDX_EDGE_35, IDX_EDGE_43, IDX_EDGE_36, IDX_EDGE_42, IDX_EDGE_37, IDX_EDGE_41, IDX_EDGE_40, IDX_EDGE_39, IDX_EDGE_38];

pub static SINGLE_WHEEL_LUT: &[u32] = &[IDX_WHEEL];

pub static MATRIX_EDGE_TKL_MAP: &[u32] = &[MOUNTAIN_NA, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, MOUNTAIN_NA, 0, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 28, 1, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 29, 2, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 30, 3, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 31, MOUNTAIN_NA, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, MOUNTAIN_NA];

pub static MATRIX_EDGE_NUMPAD_MAP: &[u32] = &[MOUNTAIN_NA, 4, 6, 8, MOUNTAIN_NA, 0, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 10, 1, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 11, 2, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 12, 3, MOUNTAIN_NA, MOUNTAIN_NA, MOUNTAIN_NA, 13, MOUNTAIN_NA, 5, 7, 9, MOUNTAIN_NA];

pub static MOUNTAIN_LED_NAMES: &[&str] = &[KEY_EN_ESCAPE, KEY_EN_BACK_TICK, KEY_EN_TAB, KEY_EN_CAPS_LOCK, KEY_EN_LEFT_SHIFT, KEY_EN_LEFT_CONTROL, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_PLUS, KEY_EN_UNUSED, KEY_EN_F1, KEY_EN_1, KEY_EN_Q, KEY_EN_A, KEY_EN_UNUSED, KEY_EN_LEFT_WINDOWS, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, KEY_EN_F2, KEY_EN_2, KEY_EN_W, KEY_EN_S, KEY_EN_Z, KEY_EN_LEFT_ALT, KEY_EN_NUMPAD_DIVIDE, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_F3, KEY_EN_3, KEY_EN_E, KEY_EN_D, KEY_EN_X, KEY_EN_UNUSED, KEY_EN_NUMPAD_ENTER, KEY_EN_NUMPAD_1, KEY_EN_UNUSED, KEY_EN_F4, KEY_EN_4, KEY_EN_R, KEY_EN_F, KEY_EN_C, KEY_EN_SPACE, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_UNUSED, KEY_EN_F5, KEY_EN_5, KEY_EN_T, KEY_EN_G, KEY_EN_V, KEY_EN_UNUSED, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_UNUSED, KEY_EN_F6, KEY_EN_6, KEY_EN_Y, KEY_EN_H, KEY_EN_B, KEY_EN_UNUSED, KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_7, KEY_EN_UNUSED, KEY_EN_F7, KEY_EN_7, KEY_EN_U, KEY_EN_J, KEY_EN_N, KEY_EN_RIGHT_ALT, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_UNUSED, KEY_EN_F8, KEY_EN_8, KEY_EN_I, KEY_EN_K, KEY_EN_M, KEY_EN_RIGHT_WINDOWS, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD, KEY_EN_UNUSED, KEY_EN_F9, KEY_EN_9, KEY_EN_O, KEY_EN_L, KEY_EN_COMMA, KEY_EN_RIGHT_FUNCTION, KEY_EN_BACKSPACE, KEY_EN_DELETE, KEY_EN_UNUSED, KEY_EN_F10, KEY_EN_0, KEY_EN_P, KEY_EN_SEMICOLON, KEY_EN_PERIOD, KEY_EN_RIGHT_CONTROL, KEY_EN_INSERT, KEY_EN_END, KEY_EN_UNUSED, KEY_EN_F11, KEY_EN_MINUS, KEY_EN_LEFT_BRACKET, KEY_EN_QUOTE, KEY_EN_FORWARD_SLASH, KEY_EN_LEFT_ARROW, KEY_EN_HOME, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KEY_EN_F12, KEY_EN_EQUALS, KEY_EN_RIGHT_BRACKET, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_DOWN_ARROW, KEY_EN_SCROLL_LOCK, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KEY_EN_PRINT_SCREEN, KEY_EN_UNUSED, KEY_EN_ANSI_BACK_SLASH, KEY_EN_ANSI_ENTER, KEY_EN_RIGHT_SHIFT, KEY_EN_RIGHT_ARROW, KEY_EN_PAUSE_BREAK, KEY_EN_UP_ARROW];

pub static MOUNTAIN60_KEY_ID_VALUES: &[u32] = &[0, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 76, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 97, 99, 56, 105, 106, 107, 110, 113, 115, 119, 120, 121];

pub fn mountain60_edit_keys() -> Vec<KeyboardLed> {
    vec![
        KeyboardLed::new(0, 4, 13, 120, KEY_EN_DOWN_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 12, 119, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 14, 121, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 14, 121, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 3, 13, 99, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 11, 94, KEY_EN_FORWARD_SLASH, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 12, 97, KEY_EN_RIGHT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 2, 85, KEY_EN_Z, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 3, 86, KEY_EN_X, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 4, 87, KEY_EN_C, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 5, 88, KEY_EN_B, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 6, 89, KEY_EN_V, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 7, 90, KEY_EN_N, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 8, 91, KEY_EN_M, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 9, 92, KEY_EN_COMMA, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 10, 93, KEY_EN_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 14, 56, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 2, 13, 76, KEY_EN_ANSI_ENTER, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 0, 84, KEY_EN_LEFT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 0, 126, "Edge 1", KEY_EN_UNUSED, KeyboardOpcode::InsertRow),
        KeyboardLed::new(0, 0, 1, 127, "Edge 2", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 2, 128, "Edge 3", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 3, 129, "Edge 4", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 4, 130, "Edge 5", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 5, 131, "Edge 6", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 6, 132, "Edge 7", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 7, 133, "Edge 8", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 8, 134, "Edge 9", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 9, 135, "Edge 10", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 10, 136, "Edge 11", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 11, 137, "Edge 12", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 12, 138, "Edge 13", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 13, 139, "Edge 14", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 14, 140, "Edge 15", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 15, 141, "Edge 16", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 0, 169, "Edge 44", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 1, 0, 168, "Edge 43", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 2, 0, 167, "Edge 42", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 3, 0, 166, "Edge 41", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 4, 0, 165, "Edge 40", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 5, 0, 164, "Edge 39", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 0, 1, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::InsertRow),
        KeyboardLed::new(0, 6, 0, 163, "Edge 38", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 1, 162, "Edge 37", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 2, 161, "Edge 36", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 3, 160, "Edge 35", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 4, 159, "Edge 34", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 5, 158, "Edge 33", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 6, 157, "Edge 32", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 7, 156, "Edge 31", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 8, 155, "Edge 30", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 9, 154, "Edge 29", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 10, 153, "Edge 28", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 11, 152, "Edge 27", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 12, 151, "Edge 26", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 13, 150, "Edge 25", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 14, 149, "Edge 24", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 15, 148, "Edge 23", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 1, 16, 142, "Edge 17", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 2, 16, 143, "Edge 18", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 3, 16, 144, "Edge 19", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 4, 16, 145, "Edge 20", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 5, 16, 146, "Edge 21", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 16, 147, "Edge 22", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 16, 147, "Edge 22", KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 17, 191, "Numpad Edge 22", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 1, 17, 190, "Numpad Edge 21", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 2, 17, 189, "Numpad Edge 20", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 3, 17, 188, "Numpad Edge 19", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 4, 17, 187, "Numpad Edge 18", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 5, 17, 186, "Numpad Edge 17", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 18, 170, "Numpad Edge 1", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 19, 171, "Numpad Edge 2", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 20, 172, "Numpad Edge 3", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 21, 173, "Numpad Edge 4", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 22, 174, "Numpad Edge 5", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 17, 185, "Numpad Edge 12", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 18, 184, "Numpad Edge 13", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 19, 183, "Numpad Edge 14", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 20, 182, "Numpad Edge 15", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 21, 181, "Numpad Edge 16", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 1, 22, 175, "Numpad Edge 6", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 2, 22, 176, "Numpad Edge 7", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 3, 22, 177, "Numpad Edge 8", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 4, 22, 178, "Numpad Edge 9", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 5, 22, 179, "Numpad Edge 10", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 22, 180, "Numpad Edge 11", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 6, 22, 180, "Numpad Edge 11", KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 1, 18, 38, KEY_EN_NUMPAD_LOCK, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 1, 19, 39, KEY_EN_NUMPAD_DIVIDE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 1, 20, 40, KEY_EN_NUMPAD_TIMES, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 1, 21, 41, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 2, 18, 59, KEY_EN_NUMPAD_7, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 2, 19, 60, KEY_EN_NUMPAD_8, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 2, 20, 61, KEY_EN_NUMPAD_9, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 2, 21, 62, KEY_EN_NUMPAD_PLUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 18, 80, KEY_EN_NUMPAD_4, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 19, 81, KEY_EN_NUMPAD_5, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 3, 20, 82, KEY_EN_NUMPAD_6, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 18, 101, KEY_EN_NUMPAD_1, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 19, 102, KEY_EN_NUMPAD_2, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 20, 103, KEY_EN_NUMPAD_3, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 5, 18, 122, KEY_EN_NUMPAD_0, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 5, 20, 124, KEY_EN_NUMPAD_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 5, 21, 125, KEY_EN_NUMPAD_ENTER, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    ]
}
