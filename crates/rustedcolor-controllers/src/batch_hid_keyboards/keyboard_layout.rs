use std::collections::HashMap;
use rustedcolor_core::MatrixMap;
use super::common::key_names::*;

#[allow(dead_code)]
pub mod keyboard_zone_bits {
    pub const MAIN: u32 = 1 << 0;
    pub const FN_ROW: u32 = 1 << 1;
    pub const EXTRA: u32 = 1 << 2;
    pub const NUMPAD: u32 = 1 << 3;
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub enum KeyboardSize {
    Empty,
    MainOnly, // Sixty
    SeventyFive,
    Tkl,
    Full,
    Custom(u32),
}

impl KeyboardSize {
    pub fn bits(self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::MainOnly => keyboard_zone_bits::MAIN,
            Self::SeventyFive => keyboard_zone_bits::MAIN | keyboard_zone_bits::FN_ROW,
            Self::Tkl => {
                keyboard_zone_bits::MAIN | keyboard_zone_bits::FN_ROW | keyboard_zone_bits::EXTRA
            }
            Self::Full => {
                keyboard_zone_bits::MAIN
                    | keyboard_zone_bits::FN_ROW
                    | keyboard_zone_bits::EXTRA
                    | keyboard_zone_bits::NUMPAD
            }
            Self::Custom(v) => v,
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
#[allow(dead_code)]
pub enum KeyboardLayout {
    Default = 0,
    AnsiQwerty,
    IsoQwerty,
    IsoQwertz,
    IsoAzerty,
    Jis,
    Abnt2,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub enum KeyboardMapFillType {
    Count,
    Index,
    Value,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub enum KeyboardOpcode {
    InsertShiftRight = 0,
    SwapOnly = 1,
    RemoveShiftLeft = 2,
    InsShftAdjacent = 3,
    InsertRow = 4,
    RemoveRow = 5,
    AddAltName = 6,
}

#[derive(Clone, Debug)]
pub struct KeyboardLed {
    pub zone: u8,
    pub row: u8,
    pub col: u8,
    pub value: u32,
    pub name: &'static str,
    pub alt_name: &'static str,
    pub opcode: KeyboardOpcode,
}

impl KeyboardLed {
    pub const fn new(
        zone: u8,
        row: u8,
        col: u8,
        value: u32,
        name: &'static str,
        alt_name: &'static str,
        opcode: KeyboardOpcode,
    ) -> Self {
        Self {
            zone,
            row,
            col,
            value,
            name,
            alt_name,
            opcode,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LayoutValues {
    pub default_values: Vec<u32>,
    pub regional_overlay: HashMap<KeyboardLayout, Vec<KeyboardLed>>,
}

const KEYBOARD_ZONE_MAIN: &[KeyboardLed] = &[
    KeyboardLed::new(0, 1, 0, 0, KEY_EN_BACK_TICK, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 1, 0, KEY_EN_1, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 2, 0, KEY_EN_2, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 3, 0, KEY_EN_3, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 4, 0, KEY_EN_4, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 5, 0, KEY_EN_5, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 6, 0, KEY_EN_6, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 7, 0, KEY_EN_7, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 8, 0, KEY_EN_8, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 9, 0, KEY_EN_9, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 10, 0, KEY_EN_0, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 11, 0, KEY_EN_MINUS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 12, 0, KEY_EN_EQUALS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 13, 0, KEY_EN_BACKSPACE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 0, 0, KEY_EN_TAB, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 1, 0, KEY_EN_Q, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 2, 0, KEY_EN_W, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 3, 0, KEY_EN_E, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 4, 0, KEY_EN_R, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 5, 0, KEY_EN_T, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 6, 0, KEY_EN_Y, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 7, 0, KEY_EN_U, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 8, 0, KEY_EN_I, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 9, 0, KEY_EN_O, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 10, 0, KEY_EN_P, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 11, 0, KEY_EN_LEFT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 12, 0, KEY_EN_RIGHT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 13, 0, KEY_EN_ANSI_BACK_SLASH, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 0, 0, KEY_EN_CAPS_LOCK, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 1, 0, KEY_EN_A, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 2, 0, KEY_EN_S, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 3, 0, KEY_EN_D, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 4, 0, KEY_EN_F, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 5, 0, KEY_EN_G, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 6, 0, KEY_EN_H, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 7, 0, KEY_EN_J, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 8, 0, KEY_EN_K, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 9, 0, KEY_EN_L, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 10, 0, KEY_EN_SEMICOLON, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 11, 0, KEY_EN_QUOTE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_POUND, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 13, 0, KEY_EN_ANSI_ENTER, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 0, 0, KEY_EN_LEFT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 1, 0, KEY_EN_ISO_BACK_SLASH, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 2, 0, KEY_EN_Z, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 3, 0, KEY_EN_X, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 4, 0, KEY_EN_C, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 5, 0, KEY_EN_V, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 6, 0, KEY_EN_B, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 7, 0, KEY_EN_N, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 8, 0, KEY_EN_M, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 9, 0, KEY_EN_COMMA, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 10, 0, KEY_EN_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 11, 0, KEY_EN_FORWARD_SLASH, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 13, 0, KEY_EN_RIGHT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 0, 0, KEY_EN_LEFT_CONTROL, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 1, 0, KEY_EN_LEFT_WINDOWS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 2, 0, KEY_EN_LEFT_ALT, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 6, 0, KEY_EN_SPACE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 10, 0, KEY_EN_RIGHT_ALT, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 11, 0, KEY_EN_RIGHT_FUNCTION, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 12, 0, KEY_EN_MENU, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 13, 0, KEY_EN_RIGHT_CONTROL, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
];

const KEYBOARD_ZONE_FN_ROW: &[KeyboardLed] = &[
    KeyboardLed::new(0, 0, 0, 0, KEY_EN_ESCAPE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 2, 0, KEY_EN_F1, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 3, 0, KEY_EN_F2, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 4, 0, KEY_EN_F3, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 5, 0, KEY_EN_F4, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 6, 0, KEY_EN_F5, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 7, 0, KEY_EN_F6, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 8, 0, KEY_EN_F7, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 9, 0, KEY_EN_F8, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 10, 0, KEY_EN_F9, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 11, 0, KEY_EN_F10, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 12, 0, KEY_EN_F11, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 13, 0, KEY_EN_F12, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
];

const KEYBOARD_ZONE_EXTRAS: &[KeyboardLed] = &[
    KeyboardLed::new(0, 0, 14, 0, KEY_EN_PRINT_SCREEN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 15, 0, KEY_EN_SCROLL_LOCK, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 0, 16, 0, KEY_EN_PAUSE_BREAK, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 14, 0, KEY_EN_INSERT, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 15, 0, KEY_EN_HOME, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 16, 0, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 14, 0, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 15, 0, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 16, 0, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 15, 0, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 14, 0, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 15, 0, KEY_EN_DOWN_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 16, 0, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
];

const KEYBOARD_ZONE_NUMPAD: &[KeyboardLed] = &[
    KeyboardLed::new(0, 1, 17, 0, KEY_EN_NUMPAD_LOCK, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 18, 0, KEY_EN_NUMPAD_DIVIDE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 19, 0, KEY_EN_NUMPAD_TIMES, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 1, 20, 0, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 17, 0, KEY_EN_NUMPAD_7, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 18, 0, KEY_EN_NUMPAD_8, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 19, 0, KEY_EN_NUMPAD_9, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 20, 0, KEY_EN_NUMPAD_PLUS, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 17, 0, KEY_EN_NUMPAD_4, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 18, 0, KEY_EN_NUMPAD_5, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 3, 19, 0, KEY_EN_NUMPAD_6, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 17, 0, KEY_EN_NUMPAD_1, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 18, 0, KEY_EN_NUMPAD_2, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 19, 0, KEY_EN_NUMPAD_3, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 4, 20, 0, KEY_EN_NUMPAD_ENTER, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 18, 0, KEY_EN_NUMPAD_0, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 5, 19, 0, KEY_EN_NUMPAD_PERIOD, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
];

const ANSI_QWERTY_EDIT: &[KeyboardLed] = &[
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 1, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
];

const ISO_QWERTY_EDIT: &[KeyboardLed] = &[
    KeyboardLed::new(0, 2, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
];

const ISO_QWERTZ_EDIT: &[KeyboardLed] = &[
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_UNUSED, KEY_EN_POUND, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 1, 0, KEY_EN_UNUSED, KEY_NORD_ANGLE_BRACKET, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 0, 0, KEY_EN_UNUSED, KEY_JP_CHEVRON, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 11, 0, KEY_EN_UNUSED, KEY_DE_ESZETT, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 12, 0, KEY_EN_UNUSED, KEY_EN_BACK_TICK, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 6, 0, KEY_EN_UNUSED, KEY_EN_Z, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 11, 0, KEY_EN_UNUSED, KEY_DE_DIAERESIS_U, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 12, 0, KEY_EN_UNUSED, KEY_EN_PLUS, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 10, 0, KEY_EN_UNUSED, KEY_DE_DIAERESIS_O, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 11, 0, KEY_EN_UNUSED, KEY_DE_DIAERESIS_A, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 2, 0, KEY_EN_UNUSED, KEY_EN_Y, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 11, 0, KEY_EN_UNUSED, KEY_EN_MINUS, KeyboardOpcode::AddAltName),
];

const ISO_AZERTY_EDIT: &[KeyboardLed] = &[
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_UNUSED, KEY_FR_ASTERIX, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 1, 0, KEY_EN_UNUSED, KEY_NORD_ANGLE_BRACKET, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 0, 0, KEY_EN_UNUSED, KEY_FR_SUPER_2, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 1, 0, KEY_EN_UNUSED, KEY_FR_AMPERSAND, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 2, 0, KEY_EN_UNUSED, KEY_FR_ACUTE_E, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 3, 0, KEY_EN_UNUSED, KEY_FR_DOUBLEQUOTE, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 4, 0, KEY_EN_UNUSED, KEY_EN_QUOTE, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 5, 0, KEY_EN_UNUSED, KEY_FR_LEFT_PARENTHESIS, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 6, 0, KEY_EN_UNUSED, KEY_EN_MINUS, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 7, 0, KEY_EN_UNUSED, KEY_FR_GRAVE_E, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 8, 0, KEY_EN_UNUSED, KEY_FR_UNDERSCORE, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 9, 0, KEY_EN_UNUSED, KEY_FR_CEDILLA_C, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 10, 0, KEY_EN_UNUSED, KEY_FR_GRAVE_A, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 11, 0, KEY_EN_UNUSED, KEY_FR_RIGHT_PARENTHESIS, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 1, 0, KEY_EN_UNUSED, KEY_EN_A, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 2, 0, KEY_EN_UNUSED, KEY_EN_Z, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 11, 0, KEY_EN_UNUSED, KEY_JP_CHEVRON, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 12, 0, KEY_EN_UNUSED, KEY_FR_DOLLAR, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 1, 0, KEY_EN_UNUSED, KEY_EN_Q, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 10, 0, KEY_EN_UNUSED, KEY_EN_M, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 11, 0, KEY_EN_UNUSED, KEY_FR_GRAVE_U, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 2, 0, KEY_EN_UNUSED, KEY_EN_W, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 8, 0, KEY_EN_UNUSED, KEY_EN_COMMA, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 9, 0, KEY_EN_UNUSED, KEY_EN_SEMICOLON, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 10, 0, KEY_EN_UNUSED, KEY_JP_COLON, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 11, 0, KEY_EN_UNUSED, KEY_FR_EXCLAIMATION, KeyboardOpcode::AddAltName),
];

const JIS_EDIT: &[KeyboardLed] = &[
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_RIGHT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 12, 0, KEY_EN_BACK_SLASH, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 1, 12, 0, KEY_JP_CHEVRON, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 11, 0, KEY_JP_AT, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 12, 0, KEY_EN_LEFT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 11, 0, KEY_JP_COLON, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::AddAltName),
];

const ABNT2_EDIT: &[KeyboardLed] = &[
    KeyboardLed::new(0, 1, 0, 0, KEY_EN_UNUSED, KEY_EN_QUOTE, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 11, 0, KEY_EN_UNUSED, KEY_NORD_ACUTE_GRAVE, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 2, 12, 0, KEY_EN_UNUSED, KEY_EN_LEFT_BRACKET, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 10, 0, KEY_EN_UNUSED, KEY_FR_CEDILLA_C, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 11, 0, KEY_EN_UNUSED, KEY_BR_TILDE, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_UNUSED, KEY_EN_RIGHT_BRACKET, KeyboardOpcode::AddAltName),
    KeyboardLed::new(0, 4, 11, 0, KEY_EN_SEMICOLON, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    KeyboardLed::new(0, 2, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
];

#[allow(dead_code)]
pub struct KeyboardLayoutManager {
    layout: KeyboardLayout,
    physical_size: KeyboardSize,
    rows: u8,
    cols: u8,
    keymap: Vec<KeyboardLed>,
}

#[allow(dead_code)]
impl KeyboardLayoutManager {
    pub fn new(layout: KeyboardLayout, size: KeyboardSize) -> Self {
        Self::with_values(layout, size, LayoutValues::default())
    }

    pub fn with_values(layout: KeyboardLayout, size: KeyboardSize, values: LayoutValues) -> Self {
        let mut mgr = Self {
            layout,
            physical_size: size,
            rows: 0,
            cols: 0,
            keymap: Vec::new(),
        };

        let bits = size.bits();
        if bits == 0 {
            return mgr;
        }

        if (bits & keyboard_zone_bits::MAIN) != 0 {
            mgr.insert_keys(KEYBOARD_ZONE_MAIN);
        }
        if (bits & keyboard_zone_bits::FN_ROW) != 0 {
            mgr.insert_keys(KEYBOARD_ZONE_FN_ROW);
        }
        if (bits & keyboard_zone_bits::EXTRA) != 0 {
            mgr.insert_keys(KEYBOARD_ZONE_EXTRAS);
        }
        if (bits & keyboard_zone_bits::NUMPAD) != 0 {
            mgr.insert_keys(KEYBOARD_ZONE_NUMPAD);
        }

        for (idx, val) in values.default_values.iter().enumerate() {
            if idx < mgr.keymap.len() {
                mgr.keymap[idx].value = *val;
            }
        }

        match layout {
            KeyboardLayout::Default => {}
            KeyboardLayout::AnsiQwerty => mgr.change_keys(ANSI_QWERTY_EDIT),
            KeyboardLayout::IsoQwerty => mgr.change_keys(ISO_QWERTY_EDIT),
            KeyboardLayout::IsoAzerty => mgr.change_keys(ISO_AZERTY_EDIT),
            KeyboardLayout::IsoQwertz => mgr.change_keys(ISO_QWERTZ_EDIT),
            KeyboardLayout::Jis => mgr.change_keys(JIS_EDIT),
            KeyboardLayout::Abnt2 => mgr.change_keys(ABNT2_EDIT),
        }

        if let Some(overlay) = values.regional_overlay.get(&layout) {
            mgr.swap_keys(overlay);
        }

        if size == KeyboardSize::MainOnly {
            mgr.remove_row(0);
            mgr.swap_key(KEYBOARD_ZONE_FN_ROW[0].clone());
        }

        mgr.update_dimensions();
        mgr
    }

    pub fn change_keys(&mut self, change_keys: &[KeyboardLed]) {
        for k in change_keys {
            match k.opcode {
                KeyboardOpcode::InsertShiftRight => self.insert_key(k.clone()),
                KeyboardOpcode::SwapOnly => self.swap_key(k.clone()),
                KeyboardOpcode::RemoveShiftLeft => self.remove_key(k),
                KeyboardOpcode::InsShftAdjacent => {}
                KeyboardOpcode::InsertRow => {
                    if self.insert_row(k.row) {
                        self.swap_key(k.clone());
                    }
                }
                KeyboardOpcode::RemoveRow => self.remove_row(k.row),
                KeyboardOpcode::AddAltName => self.add_alt_name(k),
            }
        }
        self.update_dimensions();
    }

    fn insert_key(&mut self, ins_key: KeyboardLed) {
        let ins_row = ins_key.row;
        let ins_col = ins_key.col;
        let ins_name = ins_key.name;

        let mut key_idx = 0;
        while key_idx < self.keymap.len() {
            let cur = &self.keymap[key_idx];
            if ins_row < cur.row || (ins_row == cur.row && ins_col <= cur.col) {
                break;
            }
            key_idx += 1;
        }

        let update_row;
        if key_idx == self.keymap.len() {
            self.keymap.push(ins_key);
            update_row = false;
        } else if ins_name.is_empty() {
            update_row = true;
        } else {
            self.keymap.insert(key_idx, ins_key);
            key_idx += 1;
            update_row = true;
        }

        if update_row {
            while key_idx < self.keymap.len() {
                if self.keymap[key_idx].row == ins_row && self.keymap[key_idx].col >= ins_col {
                    self.keymap[key_idx].col += 1;
                }
                if self.keymap[key_idx].row > ins_row {
                    break;
                }
                key_idx += 1;
            }
        }
    }

    fn insert_keys(&mut self, keys: &[KeyboardLed]) {
        for k in keys {
            self.insert_key(k.clone());
        }
        self.update_dimensions();
    }

    fn swap_key(&mut self, swp_key: KeyboardLed) {
        if self.keymap.is_empty() {
            self.keymap.push(swp_key);
            return;
        }

        let swp_row = swp_key.row;
        let swp_col = swp_key.col;
        let swp_name = swp_key.name;
        let swp_value = swp_key.value;

        for key_idx in 0..self.keymap.len() {
            if swp_row == self.keymap[key_idx].row && swp_col == self.keymap[key_idx].col {
                if swp_name.is_empty() {
                    self.keymap.remove(key_idx);
                } else {
                    self.keymap[key_idx].name = swp_name;
                    self.keymap[key_idx].value = swp_value;
                }
                return;
            }
            if self.keymap[key_idx].row > swp_row
                || (self.keymap[key_idx].row == swp_row && self.keymap[key_idx].col > swp_col)
            {
                if !swp_name.is_empty() {
                    if key_idx == 0 {
                        self.keymap.insert(0, swp_key);
                    } else {
                        self.keymap.insert(key_idx - 1, swp_key);
                    }
                }
                return;
            }
        }
    }

    fn swap_keys(&mut self, keys: &[KeyboardLed]) {
        for k in keys {
            self.swap_key(k.clone());
        }
    }

    fn remove_key(&mut self, rmv_key: &KeyboardLed) {
        let rmv_row = rmv_key.row;
        let rmv_col = rmv_key.col;

        for key_idx in 0..self.keymap.len() {
            if rmv_row == self.keymap[key_idx].row && rmv_col == self.keymap[key_idx].col {
                self.keymap.remove(key_idx);
                for k in &mut self.keymap[key_idx..] {
                    if k.row == rmv_row {
                        k.col = k.col.saturating_sub(1);
                    } else {
                        break;
                    }
                }
                return;
            }
            if rmv_row == self.keymap[key_idx].row && rmv_col < self.keymap[key_idx].col {
                for k in &mut self.keymap[key_idx..] {
                    if k.row == rmv_row {
                        k.col = k.col.saturating_sub(1);
                    } else {
                        break;
                    }
                }
                return;
            }
        }
    }

    fn insert_row(&mut self, ins_row: u8) -> bool {
        if ins_row >= self.rows {
            return false;
        }
        let mut key_idx = 0;
        while key_idx < self.keymap.len() {
            if ins_row <= self.keymap[key_idx].row {
                break;
            }
            key_idx += 1;
        }
        if key_idx < self.keymap.len() && ins_row <= self.keymap[key_idx].row {
            for k in &mut self.keymap[key_idx..] {
                k.row += 1;
            }
        }
        true
    }

    fn remove_row(&mut self, rmv_row: u8) {
        if rmv_row >= self.rows {
            return;
        }
        let mut key_idx = 0;
        while key_idx < self.keymap.len() && rmv_row >= self.keymap[key_idx].row {
            if rmv_row == self.keymap[key_idx].row {
                self.keymap.remove(key_idx);
            } else {
                key_idx += 1;
            }
        }
        if key_idx < self.keymap.len() && rmv_row < self.keymap[key_idx].row {
            for k in &mut self.keymap[key_idx..] {
                k.row = k.row.saturating_sub(1);
            }
        }
    }

    fn add_alt_name(&mut self, key: &KeyboardLed) {
        for k in &mut self.keymap {
            if k.row == key.row && k.col == key.col {
                k.alt_name = key.alt_name;
                break;
            }
        }
    }

    pub fn update_dimensions(&mut self) {
        let mut max_row = 0u8;
        let mut max_col = 0u8;
        for k in &self.keymap {
            max_row = max_row.max(k.row);
            max_col = max_col.max(k.col);
        }
        self.rows = if self.keymap.is_empty() { 0 } else { max_row + 1 };
        self.cols = if self.keymap.is_empty() { 0 } else { max_col + 1 };
    }

    pub fn get_key_count(&self) -> usize {
        self.keymap.len()
    }

    pub fn get_key_name_at(&self, idx: usize) -> &'static str {
        self.keymap.get(idx).map(|k| k.name).unwrap_or(KEY_EN_UNUSED)
    }

    pub fn get_key_value_at(&self, idx: usize) -> u32 {
        self.keymap.get(idx).map(|k| k.value).unwrap_or(u32::MAX)
    }

    pub fn get_row_count(&self) -> u8 {
        self.rows
    }

    pub fn get_column_count(&self) -> u8 {
        self.cols
    }

    pub fn get_key_map(&self, fill_type: KeyboardMapFillType) -> MatrixMap {
        self.get_key_map_sized(fill_type, 0, 0)
    }

    pub fn get_key_map_sized(
        &self,
        fill_type: KeyboardMapFillType,
        height: u8,
        width: u8,
    ) -> MatrixMap {
        let h = if height == 0 { self.rows } else { height };
        let w = if width == 0 { self.cols } else { width };
        let mut map = vec![u32::MAX; (h as usize) * (w as usize)];

        for (i, k) in self.keymap.iter().enumerate() {
            if k.row >= h || k.col >= w {
                continue;
            }
            let offset = (k.row as usize) * (w as usize) + (k.col as usize);
            map[offset] = match fill_type {
                KeyboardMapFillType::Count => i as u32,
                KeyboardMapFillType::Value => k.value,
                KeyboardMapFillType::Index => offset as u32,
            };
        }

        MatrixMap {
            height: h as u32,
            width: w as u32,
            map,
        }
    }
}
