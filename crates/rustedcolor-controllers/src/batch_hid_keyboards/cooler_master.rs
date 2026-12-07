use std::collections::HashMap;

use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use super::common::{HidMatch, detect_matching_hid, key_names};
use super::keyboard_layout::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardLed, KeyboardOpcode, KeyboardSize, LayoutValues,
};

pub const COOLERMASTER_VID: u16 = 0x2516;

// Keyboards
pub const COOLERMASTER_KEYBOARD_CK530_PID: u16 = 0x009F;
pub const COOLERMASTER_KEYBOARD_CK530_V2_PID: u16 = 0x0147;
pub const COOLERMASTER_KEYBOARD_CK550_V2_PID: u16 = 0x0145;
pub const COOLERMASTER_KEYBOARD_CK552_V2_PID: u16 = 0x007F;
pub const COOLERMASTER_KEYBOARD_CK721_PID: u16 = 0x016D;
pub const COOLERMASTER_KEYBOARD_CK721_DONGLE_PID: u16 = 0x0183;
pub const COOLERMASTER_KEYBOARD_CK721LINE_PID: u16 = 0x01EE;
pub const COOLERMASTER_KEYBOARD_CK721LINE_DONGLE_PID: u16 = 0x01F2;
pub const COOLERMASTER_KEYBOARD_PRO_L_PID: u16 = 0x003B;
pub const COOLERMASTER_KEYBOARD_PRO_L_WHITE_PID: u16 = 0x0047;
pub const COOLERMASTER_KEYBOARD_PRO_S_PID: u16 = 0x003C;
pub const COOLERMASTER_KEYBOARD_MK721_PID: u16 = 0x016F;
pub const COOLERMASTER_KEYBOARD_MK721_DONGLE_PID: u16 = 0x01C3;
pub const COOLERMASTER_KEYBOARD_MK730_PID: u16 = 0x008F;
pub const COOLERMASTER_KEYBOARD_MK750_PID: u16 = 0x0067;
pub const COOLERMASTER_KEYBOARD_MK850_PID: u16 = 0x0069;
pub const COOLERMASTER_KEYBOARD_SK620B_PID: u16 = 0x0157;
pub const COOLERMASTER_KEYBOARD_SK620W_PID: u16 = 0x0159;
pub const COOLERMASTER_KEYBOARD_SK622B_PID: u16 = 0x0149;
pub const COOLERMASTER_KEYBOARD_SK622W_PID: u16 = 0x014B;
pub const COOLERMASTER_KEYBOARD_SK630_PID: u16 = 0x0089;
pub const COOLERMASTER_KEYBOARD_SK650_PID: u16 = 0x008D;
pub const COOLERMASTER_KEYBOARD_SK652_PID: u16 = 0x015D;
pub const COOLERMASTER_KEYBOARD_SK653_PID: u16 = 0x01AB;

// LED strip controllers
pub const COOLERMASTER_ARGB_PID: u16 = 0x1011;
pub const COOLERMASTER_ARGB_GEN2_A1_PID: u16 = 0x0173;
pub const COOLERMASTER_ARGB_GEN2_A1_V2_PID: u16 = 0x01C9;
pub const COOLERMASTER_ARGB_GEN2_A1_MINI_PID: u16 = 0x01CB;
pub const COOLERMASTER_SMALL_ARGB_PID: u16 = 0x1000;
pub const COOLERMASTER_RGB_PID: u16 = 0x004F;

// Mice
pub const COOLERMASTER_MM530_PID: u16 = 0x0065;
pub const COOLERMASTER_MM711_PID: u16 = 0x0101;
pub const COOLERMASTER_MM712_PID: u16 = 0x0169;
pub const COOLERMASTER_MM720_PID: u16 = 0x0141;
pub const COOLERMASTER_MM730_PID: u16 = 0x0165;

// Mousemats
pub const COOLERMASTER_MP750_XL_PID: u16 = 0x0109;
pub const COOLERMASTER_MP750_L_PID: u16 = 0x0107;
pub const COOLERMASTER_MP750_MEDIUM_PID: u16 = 0x0105;

// GPUs
pub const COOLERMASTER_RADEON_6000_PID: u16 = 0x014D;
pub const COOLERMASTER_RADEON_6900_PID: u16 = 0x015B;

// Monitors & Desk
pub const COOLERMASTER_GM27_FQS_PID: u16 = 0x01BB;
pub const COOLERMASTER_GM34_CWQ_ARGB_PID: u16 = 0x01BF;
pub const COOLERMASTER_GD160_PID: u16 = 0x01A9;

pub const COOLERMASTER_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_PRO_S_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_PRO_L_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_PRO_L_WHITE_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_MK850_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK620W_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK620B_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK622W_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK622B_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK630_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK650_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK652_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_SK653_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_MK721_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_MK721_DONGLE_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_MK730_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_MK750_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK530_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK530_V2_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK550_V2_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK552_V2_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK721_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK721_DONGLE_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK721LINE_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_KEYBOARD_CK721LINE_DONGLE_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_ARGB_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_ARGB_GEN2_A1_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_ARGB_GEN2_A1_V2_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_ARGB_GEN2_A1_MINI_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_RGB_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_SMALL_ARGB_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MM530_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MM711_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MM712_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MM720_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MM730_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MP750_XL_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MP750_L_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_MP750_MEDIUM_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_RADEON_6000_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_RADEON_6900_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_GM27_FQS_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_GM34_CWQ_ARGB_PID)),
    (Some(COOLERMASTER_VID), Some(COOLERMASTER_GD160_PID)),
];

// =========================================================================
// CMKeyboard Keymaps & Layouts (V1 / V2 / V3)
// =========================================================================

const MK_PRO_S_KEYMAP: &[u32] = &[
    96, 97, 98, 99, 104, 105, 106, 112, 113, 114, 67, 68, 69, 102, 103, 107,
    0, 1, 8, 9, 16, 17, 24, 25, 32, 33, 40, 41, 48, 49, 56, 57, 64,
    2, 3, 10, 11, 18, 19, 26, 27, 34, 35, 42, 43, 50, 51, 58, 59, 66,
    4, 5, 12, 13, 20, 21, 28, 29, 36, 37, 44, 45, 89, 52,
    6, 100, 7, 14, 15, 22, 23, 30, 31, 38, 39, 46, 47, 61,
    91, 90, 92, 93, 94, 60, 95, 54, 63, 62, 70,
];

const MK_PRO_L_KEYMAP: &[u32] = &[
    11, 22, 30, 25, 27, 7, 51, 57, 62, 86, 87, 83, 85, 79, 72, 0,
    14, 15, 23, 31, 39, 38, 46, 47, 55, 63, 71, 70, 54, 81, 3, 1, 2, 100, 108, 116, 118,
    9, 8, 16, 24, 32, 33, 41, 40, 48, 56, 64, 65, 49, 82, 94, 92, 88, 96, 104, 112, 110,
    17, 10, 18, 26, 34, 35, 43, 42, 50, 58, 66, 67, 68, 84, 97, 105, 113,
    73, 19, 12, 20, 28, 36, 37, 45, 44, 52, 60, 69, 74, 80, 98, 106, 114, 111,
    6, 90, 75, 91, 77, 78, 61, 4, 95, 93, 5, 107, 115,
];

const MK850_KEYMAP: &[u32] = &[
    6, 27, 34, 41, 48, 62, 69, 76, 83, 90, 97, 104, 111, 118, 125, 132,
    7, 21, 28, 35, 42, 49, 56, 63, 70, 77, 84, 91, 98, 112, 119, 126, 133, 254, 147, 154, 161,
    8, 22, 29, 36, 43, 50, 57, 64, 71, 78, 85, 92, 99, 113, 120, 127, 134, 141, 148, 155, 162,
    9, 23, 30, 37, 44, 51, 58, 65, 72, 79, 86, 93, 0, 114, 142, 149, 156,
    10, 0, 24, 31, 38, 45, 52, 59, 66, 73, 80, 87, 115, 129, 143, 150, 157, 164,
    11, 18, 25, 53, 81, 88, 95, 116, 123, 130, 137, 144, 158,
];

const SK620_KEYMAP: &[u32] = &[
    8, 15, 22, 29, 36, 43, 50, 57, 64, 71, 78, 85, 92, 106,
    9, 23, 30, 37, 44, 51, 58, 65, 72, 79, 86, 93, 100,
    10, 24, 31, 38, 45, 52, 59, 66, 73, 80, 87, 94, 101, 108,
    11, 18, 25, 32, 39, 46, 53, 60, 67, 74, 81, 88, 95, 102, 109,
    12, 19, 26, 54, 82, 89, 96, 103, 110,
];

const SK630_KEYMAP: &[u32] = &[
    9, 33, 41, 49, 57, 73, 81, 89, 97, 105, 113, 121, 129, 137, 145, 153,
    10, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 130, 138, 146, 154,
    11, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 131, 139, 147, 155,
    12, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 132,
    13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 133, 149,
    14, 22, 30, 62, 94, 102, 110, 134, 142, 150, 158,
];

const SK650_KEYMAP: &[u32] = &[
    0, 24, 32, 40, 48, 64, 72, 80, 88, 96, 104, 112, 120, 128, 136, 144,
    1, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89, 97, 105, 121, 129, 137, 145, 153, 161, 169, 177,
    2, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 122, 130, 138, 146, 154, 162, 170, 178,
    3, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 123, 155, 163, 171,
    4, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 124, 140, 156, 164, 172, 180,
    5, 13, 21, 53, 85, 93, 101, 125, 133, 141, 149, 165, 173,
];

const SK652_KEYMAP: &[u32] = &[
    9, 33, 41, 49, 57, 73, 81, 89, 97, 105, 113, 121, 129, 137, 145, 153,
    10, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 130, 138, 146, 154, 162, 170, 178, 186,
    11, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 131, 139, 147, 155, 163, 171, 179, 187,
    12, 28, 36, 44, 52, 60, 68, 76, 84, 92, 100, 108, 116, 132, 164, 172, 180,
    13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 133, 149, 165, 173, 181, 189,
    14, 22, 30, 62, 94, 102, 110, 134, 142, 150, 158, 174, 182,
];

const MK730_KEYMAP: &[u32] = &[
    7, 28, 35, 42, 49, 63, 70, 77, 84, 91, 98, 105, 112, 119, 126, 133,
    8, 22, 29, 36, 43, 50, 57, 64, 71, 78, 85, 92, 99, 113, 120, 127, 134,
    9, 23, 30, 37, 44, 51, 58, 65, 72, 79, 86, 93, 100, 114, 121, 128, 135,
    10, 24, 31, 38, 45, 52, 59, 66, 73, 80, 87, 94, 108, 115,
    11, 18, 25, 32, 39, 46, 53, 60, 67, 74, 81, 88, 116, 130,
    12, 19, 26, 54, 82, 89, 96, 117, 124, 131, 138,
];

const MK750_KEYMAP: &[u32] = &[
    7, 28, 35, 42, 49, 63, 70, 77, 84, 91, 98, 105, 112, 119, 136, 133,
    8, 22, 29, 36, 43, 50, 57, 64, 71, 78, 85, 92, 99, 113, 120, 127, 134, 0, 148, 155, 162,
    9, 23, 30, 37, 44, 51, 58, 65, 72, 79, 86, 93, 100, 114, 121, 128, 135, 142, 149, 156, 163,
    10, 24, 31, 38, 45, 52, 59, 66, 73, 80, 87, 94, 108, 115, 143, 150, 157,
    11, 18, 25, 32, 39, 46, 53, 60, 67, 74, 81, 88, 116, 130, 144, 151, 158, 165,
    12, 19, 26, 54, 82, 89, 96, 117, 124, 131, 138, 152, 159,
];

const CK530_KEYMAP: &[u32] = &[
    6, 21, 27, 34, 41, 55, 62, 69, 76, 83, 90, 97, 104, 111, 118, 125,
    7, 15, 22, 28, 35, 42, 49, 56, 63, 70, 77, 84, 91, 105, 112, 119, 126,
    8, 16, 23, 29, 36, 43, 50, 57, 64, 71, 78, 85, 92, 106, 113, 120, 127,
    9, 17, 24, 30, 37, 44, 51, 58, 65, 72, 79, 86, 93, 107,
    10, 18, 25, 31, 38, 45, 52, 59, 66, 73, 80, 87, 108, 122,
    11, 12, 19, 46, 74, 81, 88, 109, 116, 123, 130,
];

const CK530_V2_KEYMAP: &[u32] = &[
    7, 28, 35, 42, 49, 63, 70, 77, 84, 91, 98, 105, 112, 119, 126, 133,
    8, 22, 29, 36, 43, 50, 57, 64, 71, 78, 85, 92, 99, 113, 120, 127, 134,
    9, 23, 30, 37, 44, 51, 58, 65, 72, 79, 86, 93, 100, 114, 121, 128, 135,
    10, 24, 31, 38, 45, 52, 59, 66, 73, 80, 87, 94, 108, 115,
    11, 18, 25, 32, 39, 46, 53, 60, 67, 74, 88, 81, 116, 130,
    12, 19, 26, 54, 82, 89, 96, 117, 124, 131, 138,
];

const CK550_V2_KEYMAP: &[u32] = &[
    0, 18, 24, 30, 36, 48, 54, 60, 66, 72, 78, 84, 90, 96, 102, 108,
    1, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 91, 97, 103, 109, 115, 121, 127, 133,
    2, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80, 92, 98, 104, 110, 116, 122, 128, 134,
    3, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, 87, 93, 117, 123, 129,
    4, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70, 94, 106, 118, 124, 130, 136,
    5, 11, 17, 41, 65, 71, 77, 95, 101, 107, 113, 125, 131,
];

const CK552_KEYMAP: &[u32] = &[
    0, 18, 24, 30, 36, 48, 54, 60, 66, 72, 78, 84, 90, 96, 102, 108,
    1, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 91, 97, 103, 109, 115, 121, 127, 133,
    2, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80, 92, 98, 104, 110, 116, 122, 128, 134,
    3, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, 81, 93, 117, 123, 129,
    4, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70, 94, 106, 118, 124, 130, 136,
    5, 11, 17, 41, 65, 71, 77, 95, 101, 107, 113, 125, 131,
];

const CK721_KEYMAP: &[u32] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13,
    15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 28, 42,
    44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 57,
    59, 60, 61, 63, 66, 68, 0, 69,
];

fn cm_kb_layout(pid: u16, region: KeyboardLayout) -> Option<KeyboardLayoutManager> {
    let kl_ins = |z, r, c, v, n, op| KeyboardLed {
        zone: z,
        row: r,
        col: c,
        value: v,
        name: n,
        alt_name: key_names::KEY_EN_UNUSED,
        opcode: op,
    };

    let (size, keymap, edits): (KeyboardSize, &'static [u32], Vec<KeyboardLed>) = match pid {
        COOLERMASTER_KEYBOARD_PRO_S_PID | COOLERMASTER_KEYBOARD_PRO_L_WHITE_PID => {
            (KeyboardSize::Tkl, MK_PRO_S_KEYMAP, vec![])
        }
        COOLERMASTER_KEYBOARD_PRO_L_PID => (
            KeyboardSize::Full,
            MK_PRO_L_KEYMAP,
            vec![
                kl_ins(0, 0, 17, 101, "Key: P1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 18, 109, "Key: P2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 19, 117, "Key: P3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 20, 119, "Key: P4", KeyboardOpcode::InsertShiftRight),
            ],
        ),
        COOLERMASTER_KEYBOARD_MK850_PID => (
            KeyboardSize::Full,
            MK850_KEYMAP,
            vec![
                kl_ins(0, 0, 17, 146, "Key: Aim <|>", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 18, 153, "Key: Aim -", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 19, 160, "Key: Aim +", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 1, 0, 0, "Key: M5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 0, 1, "Key: M4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 0, 2, "Key: M3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 0, 3, "Key: M2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 5, 0, 4, "Key: M1", KeyboardOpcode::InsertShiftRight),
            ],
        ),
        COOLERMASTER_KEYBOARD_SK620B_PID
        | COOLERMASTER_KEYBOARD_SK620W_PID
        | COOLERMASTER_KEYBOARD_SK622B_PID
        | COOLERMASTER_KEYBOARD_SK622W_PID => (
            KeyboardSize::MainOnly,
            SK620_KEYMAP,
            vec![
                kl_ins(0, 0, 0, 7, "Light: Top 1", KeyboardOpcode::InsertRow),
                kl_ins(0, 0, 1, 14, "Light: Top 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 2, 21, "Light: Top 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 3, 28, "Light: Top 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 4, 35, "Light: Top 5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 5, 42, "Light: Top 6", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 6, 49, "Light: Top 7", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 7, 56, "Light: Top 8", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 8, 63, "Light: Top 9", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 9, 70, "Light: Top 10", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 10, 77, "Light: Top 11", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 11, 84, "Light: Top 12", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 12, 91, "Light: Top 13", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 13, 98, "Light: Top 14", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 14, 105, "Light: Top 14", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 1, 0, 0, "Light: Left 1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 0, 1, "Light: Left 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 0, 2, "Light: Left 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 0, 3, "Light: Left 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 5, 0, 4, "Light: Left 5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 1, 16, 112, "Light: Right 1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 16, 113, "Light: Right 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 16, 114, "Light: Right 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 16, 115, "Light: Right 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 5, 16, 116, "Light: Right 5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 0, 6, "Light: Bottom 1", KeyboardOpcode::InsertRow),
                kl_ins(0, 6, 1, 20, "Light: Bottom 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 2, 27, "Light: Bottom 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 3, 34, "Light: Bottom 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 4, 41, "Light: Bottom 5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 5, 48, "Light: Bottom 6", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 6, 55, "Light: Bottom 7", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 7, 62, "Light: Bottom 8", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 8, 69, "Light: Bottom 9", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 9, 76, "Light: Bottom 10", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 10, 83, "Light: Bottom 11", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 11, 90, "Light: Bottom 12", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 12, 97, "Light: Bottom 13", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 13, 104, "Light: Bottom 14", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 14, 111, "Light: Bottom 15", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 14, 118, "Light: Bottom 16", KeyboardOpcode::InsertShiftRight),
            ],
        ),
        COOLERMASTER_KEYBOARD_SK630_PID => (KeyboardSize::Tkl, SK630_KEYMAP, vec![]),
        COOLERMASTER_KEYBOARD_SK650_PID => (KeyboardSize::Full, SK650_KEYMAP, vec![]),
        COOLERMASTER_KEYBOARD_SK652_PID | COOLERMASTER_KEYBOARD_SK653_PID => {
            (KeyboardSize::Full, SK652_KEYMAP, vec![])
        }
        COOLERMASTER_KEYBOARD_MK730_PID => (
            KeyboardSize::Tkl,
            MK730_KEYMAP,
            vec![
                kl_ins(0, 1, 0, 1, "Light: Left 1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 0, 2, "Light: Left 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 0, 3, "Light: Left 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 0, 4, "Light: Left 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 1, 18, 141, "Light: Right 1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 18, 142, "Light: Right 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 18, 143, "Light: Right 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 18, 144, "Light: Right 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 1, 13, "Light: Bottom 1", KeyboardOpcode::InsertRow),
                kl_ins(0, 6, 2, 20, "Light: Bottom 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 3, 27, "Light: Bottom 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 4, 34, "Light: Bottom 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 5, 41, "Light: Bottom 5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 6, 55, "Light: Bottom 6", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 7, 62, "Light: Bottom 7", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 8, 69, "Light: Logo", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 10, 76, "Light: Bottom 8", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 11, 90, "Light: Bottom 9", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 12, 104, "Light: Bottom 10", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 13, 111, "Light: Bottom 11", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 14, 118, "Light: Bottom 12", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 15, 125, "Light: Bottom 13", KeyboardOpcode::InsertShiftRight),
            ],
        ),
        COOLERMASTER_KEYBOARD_MK750_PID => (
            KeyboardSize::Full,
            MK750_KEYMAP,
            vec![
                kl_ins(0, 0, 17, 140, key_names::KEY_EN_MEDIA_MUTE, KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 18, 147, key_names::KEY_EN_MEDIA_PLAY_PAUSE, KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 19, 154, key_names::KEY_EN_MEDIA_PREVIOUS, KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 20, 161, key_names::KEY_EN_MEDIA_NEXT, KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 1, 0, 1, "Light: Left 1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 0, 2, "Light: Left 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 0, 3, "Light: Left 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 0, 4, "Light: Left 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 1, 22, 170, "Light: Right 1", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 2, 22, 171, "Light: Right 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 3, 22, 172, "Light: Right 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 4, 22, 173, "Light: Right 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 1, 20, "Light: Bottom 1", KeyboardOpcode::InsertRow),
                kl_ins(0, 6, 2, 27, "Light: Bottom 2", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 3, 34, "Light: Bottom 3", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 4, 41, "Light: Bottom 4", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 5, 55, "Light: Bottom 5", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 6, 62, "Light: Bottom 6", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 7, 69, "Light: Bottom 7", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 8, 76, "Light: Bottom 8", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 9, 83, "Light: Bottom 9", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 10, 90, "Light: Bottom 10", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 11, 104, "Light: Bottom 11", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 12, 111, "Light: Bottom 12", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 13, 118, "Light: Bottom 13", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 14, 125, "Light: Bottom 14", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 15, 132, "Light: Bottom 15", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 16, 146, "Light: Bottom 16", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 17, 153, "Light: Bottom 17", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 6, 18, 160, "Light: Bottom 18", KeyboardOpcode::InsertShiftRight),
            ],
        ),
        COOLERMASTER_KEYBOARD_CK530_PID => (KeyboardSize::Tkl, CK530_KEYMAP, vec![]),
        COOLERMASTER_KEYBOARD_CK530_V2_PID => (KeyboardSize::Tkl, CK530_V2_KEYMAP, vec![]),
        COOLERMASTER_KEYBOARD_CK550_V2_PID => (
            KeyboardSize::Full,
            CK550_V2_KEYMAP,
            vec![
                kl_ins(0, 0, 17, 120, "Indicator: N", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 18, 126, "Indicator: C", KeyboardOpcode::InsertShiftRight),
                kl_ins(0, 0, 19, 132, "Indicator: S", KeyboardOpcode::InsertShiftRight),
            ],
        ),
        COOLERMASTER_KEYBOARD_CK552_V2_PID => (KeyboardSize::Full, CK552_KEYMAP, vec![]),
        COOLERMASTER_KEYBOARD_CK721_PID
        | COOLERMASTER_KEYBOARD_CK721_DONGLE_PID
        | COOLERMASTER_KEYBOARD_CK721LINE_PID
        | COOLERMASTER_KEYBOARD_CK721LINE_DONGLE_PID
        | COOLERMASTER_KEYBOARD_MK721_PID
        | COOLERMASTER_KEYBOARD_MK721_DONGLE_PID => (
            KeyboardSize::MainOnly,
            CK721_KEYMAP,
            vec![
                kl_ins(0, 1, 0, 0, key_names::KEY_EN_ESCAPE, KeyboardOpcode::SwapOnly),
                kl_ins(0, 1, 15, 14, "Light: Wheel", KeyboardOpcode::SwapOnly),
                kl_ins(0, 2, 15, 29, key_names::KEY_EN_DELETE, KeyboardOpcode::SwapOnly),
                kl_ins(0, 3, 15, 43, key_names::KEY_EN_PAGE_UP, KeyboardOpcode::SwapOnly),
                kl_ins(0, 4, 14, 56, key_names::KEY_EN_UP_ARROW, KeyboardOpcode::SwapOnly),
                kl_ins(0, 4, 15, 58, key_names::KEY_EN_PAGE_DOWN, KeyboardOpcode::SwapOnly),
                kl_ins(0, 5, 12, 69, key_names::KEY_EN_RIGHT_CONTROL, KeyboardOpcode::SwapOnly),
                kl_ins(0, 5, 13, 70, key_names::KEY_EN_LEFT_ARROW, KeyboardOpcode::SwapOnly),
                kl_ins(0, 5, 14, 64, key_names::KEY_EN_DOWN_ARROW, KeyboardOpcode::SwapOnly),
                kl_ins(0, 5, 15, 67, key_names::KEY_EN_RIGHT_ARROW, KeyboardOpcode::SwapOnly),
            ],
        ),
        _ => return None,
    };

    let mut mgr = KeyboardLayoutManager::with_values(
        region,
        size,
        LayoutValues {
            default_values: keymap.to_vec(),
            regional_overlay: HashMap::new(),
        },
    );
    mgr.change_keys(&edits);
    Some(mgr)
}

fn build_cm_kb_zone(mgr: &KeyboardLayoutManager) -> (Zone, Vec<Led>) {
    let key_count = mgr.get_key_count();
    let mut leds = Vec::with_capacity(key_count);
    for idx in 0..key_count {
        leds.push(Led {
            name: mgr.get_key_name_at(idx).to_string(),
            value: mgr.get_key_value_at(idx),
        });
    }
    let map = mgr.get_key_map(super::keyboard_layout::KeyboardMapFillType::Count);
    let zone = Zone {
        name: "Keyboard".to_string(),
        zone_type: ZoneType::Matrix,
        start_idx: 0,
        leds_count: key_count as u32,
        leds_min: key_count as u32,
        leds_max: key_count as u32,
        matrix_map: Some(map),
        segments: Vec::new(),
        flags: 0,
    };
    (zone, leds)
}

fn cm_kb_send_command(transport: &dyn HidTransport, write_size: usize, cmd: &[u8]) -> Result<Vec<u8>> {
    let mut packet = vec![0u8; write_size];
    let copy_len = cmd.len().min(write_size.saturating_sub(1));
    packet[1..1 + copy_len].copy_from_slice(&cmd[..copy_len]);
    let _ = transport.write(&packet);
    let mut resp = vec![0u8; write_size];
    let _ = transport.read_timeout(&mut resp, 50);
    Ok(resp)
}

// -------------------------------------------------------------------------
// CMKeyboardV1
// -------------------------------------------------------------------------

pub struct CmKeyboardV1Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CmKeyboardV1Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        // Set firmware control mode & read firmware version
        let _ = cm_kb_send_command(&*transport, 65, &[0x41, 0x00]);
        let ver_resp = cm_kb_send_command(&*transport, 65, &[0x01, 0x02])?;
        let version = ver_resp
            .get(4..)
            .and_then(|s| s.split(|&b| b == 0).next())
            .map(|s| String::from_utf8_lossy(s).trim().to_string())
            .unwrap_or_default();

        let layout_region = match version.chars().next() {
            Some('2') => KeyboardLayout::IsoQwerty,
            Some('3') => KeyboardLayout::Jis,
            _ => KeyboardLayout::AnsiQwerty,
        };

        let mgr = cm_kb_layout(info.product_id, layout_region)
            .ok_or_else(|| anyhow::anyhow!("unsupported CM V1 PID 0x{:04X}", info.product_id))?;
        let (zone, leds) = build_cm_kb_zone(&mgr);

        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x00,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x46,
                speed_max: 0x27,
                speed: 0x36,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                speed_min: 0x96,
                speed_max: 0x68,
                speed: 0x7F,
                ..Default::default()
            },
            Mode {
                name: "Reactive".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x3C,
                speed_max: 0x2F,
                speed: 0x35,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x48,
                speed_max: 0x2A,
                speed: 0x29,
                direction: ModeDirection::Left,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Ripple Effect".to_string(),
                value: 0x05,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x96,
                speed_max: 0x62,
                speed: 0x7C,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Cross".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x2A,
                speed_max: 0x48,
                speed: 0x39,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Raindrops".to_string(),
                value: 0x07,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x40,
                speed_max: 0x08,
                speed: 0x24,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Starfield".to_string(),
                value: 0x08,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::ModeSpecific,
                speed_min: 0x46,
                speed_max: 0x32,
                speed: 0x3C,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Snake".to_string(),
                value: 0x09,
                flags: ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                speed_min: 0x48,
                speed_max: 0x2A,
                speed: 0x39,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Cooler Master".to_string(),
            description: "Cooler Master Keyboard Device".to_string(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![zone],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self { transport, state })
    }
}

impl RgbController for CmKeyboardV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        cm_kb_send_command(&*self.transport, 65, &[0x41, 0x02])?;
        let mut color_map = [RgbColor::BLACK; 256];
        for (i, led) in self.state.leds.iter().enumerate() {
            if let Some(slot) = color_map.get_mut(led.value as usize) {
                *slot = self.state.colors[i];
            }
        }
        for i in 0..8 {
            let mut data = Vec::with_capacity(52);
            data.extend_from_slice(&[0xC0, 0x02, (i * 2) as u8, 0x00]);
            for j in 0..16 {
                let c = color_map[i * 16 + j];
                data.push(c.r());
                data.push(c.g());
                data.push(c.b());
            }
            cm_kb_send_command(&*self.transport, 65, &data)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let (Some(led), Some(&c)) = (self.state.leds.get(led_idx), self.state.colors.get(led_idx)) {
            let data = [
                0xC0,
                0x01,
                0x01,
                0x00,
                led.value as u8,
                c.r(),
                c.g(),
                c.b(),
            ];
            cm_kb_send_command(&*self.transport, 65, &data)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = match self.state.modes.get(self.state.active_mode) {
            Some(m) => m.clone(),
            None => return Ok(()),
        };
        let effect_id = mode.value as u8;
        let c1 = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        let speed = mode.speed as u8;
        let dir = match mode.direction {
            ModeDirection::Left | ModeDirection::Horizontal => 0x00,
            ModeDirection::Right => 0x04,
            ModeDirection::Up | ModeDirection::Vertical => 0x06,
            ModeDirection::Down => 0x02,
            _ => 0x00,
        };
        let random = mode.color_mode == ModeColorMode::Random;
        let (p1, p2, p3) = match mode.name.as_str() {
            "Direct" | "Static" => (0, 0, 0),
            "Rainbow Wave" => (speed, dir, 0xFF),
            "Ripple Effect" => (speed, if random { 0x80 } else { 0x00 }, 0xFF),
            "Raindrops" => (0x6A, 0x00, speed),
            "Starfield" => (speed, 0x00, 0x10),
            _ => (speed, 0, 0xFF),
        };
        let mut data = Vec::with_capacity(64);
        data.extend_from_slice(&[
            0x51,
            0x2C,
            0x00,
            0x00,
            effect_id,
            p1,
            p2,
            p3,
            0xFF,
            0xFF,
            c1.r(),
            c1.g(),
            c1.b(),
            c2.r(),
            c2.g(),
            c2.b(),
        ]);
        data.resize(64, 0xFF);
        cm_kb_send_command(&*self.transport, 65, &[0x41, 0x01])?;
        cm_kb_send_command(&*self.transport, 65, &[0x51, 0x28, 0x00, 0x00, effect_id])?;
        cm_kb_send_command(&*self.transport, 65, &data)?;
        Ok(())
    }
}

// -------------------------------------------------------------------------
// CMKeyboardV2
// -------------------------------------------------------------------------

mod v2_effects {
    pub const DIRECT: i32 = 1;
    pub const STATIC: i32 = 4;
    pub const BREATHE: i32 = 5;
    pub const CYCLE: i32 = 6;
    pub const WAVE: i32 = 7;
    pub const RIPPLE: i32 = 8;
    pub const CROSS: i32 = 9;
    pub const RAINDROPS: i32 = 10;
    pub const STARS: i32 = 11;
    pub const REACTIVE_FADE: i32 = 16;
    pub const REACTIVE_PUNCH: i32 = 17;
    pub const REACTIVE_TORNADO: i32 = 18;
    pub const HEARTBEAT: i32 = 19;
    pub const FIREBALL: i32 = 20;
    pub const SNOW: i32 = 21;
    pub const CIRCLE_SPECTRUM: i32 = 22;
    pub const WATER_RIPPLE: i32 = 23;
    pub const OFF: i32 = 24;
}

pub struct CmKeyboardV2Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    more_ffs: bool,
}

impl CmKeyboardV2Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        // Magic startup
        let _ = cm_kb_send_command(&*transport, 65, &[0x41, 0x80]);
        let _ = cm_kb_send_command(&*transport, 65, &[0x41, 0x00]);
        let ver_resp = cm_kb_send_command(&*transport, 65, &[0x01, 0x02])?;
        let version = ver_resp
            .get(4..)
            .and_then(|s| s.split(|&b| b == 0).next())
            .map(|s| String::from_utf8_lossy(s).trim().to_string())
            .unwrap_or_default();

        let layout_region = match version.chars().next() {
            Some('2') => KeyboardLayout::IsoQwerty,
            Some('3') => KeyboardLayout::Jis,
            _ => KeyboardLayout::AnsiQwerty,
        };

        let more_ffs = matches!(
            info.product_id,
            COOLERMASTER_KEYBOARD_MK730_PID
                | COOLERMASTER_KEYBOARD_MK750_PID
                | COOLERMASTER_KEYBOARD_SK652_PID
                | COOLERMASTER_KEYBOARD_SK653_PID
        );

        let mgr = cm_kb_layout(info.product_id, layout_region)
            .ok_or_else(|| anyhow::anyhow!("unsupported CM V2 PID 0x{:04X}", info.product_id))?;
        let (zone, leds) = build_cm_kb_zone(&mgr);

        let mk = |name: &str, value: i32, dir: ModeDirection, ncols: usize, cm: ModeColorMode, flags: ModeFlags| Mode {
            name: name.to_string(),
            value,
            flags,
            color_mode: cm,
            speed_min: if flags.contains(ModeFlags::HAS_SPEED) { 1 } else { 0 },
            speed_max: if flags.contains(ModeFlags::HAS_SPEED) { 5 } else { 0 },
            speed: if flags.contains(ModeFlags::HAS_SPEED) { 3 } else { 0 },
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            direction: dir,
            colors_min: ncols as u32,
            colors_max: ncols as u32,
            colors: vec![RgbColor::BLACK; ncols],
        };

        let mut direct = mk(
            "Direct",
            v2_effects::DIRECT,
            ModeDirection::Left,
            0,
            ModeColorMode::PerLed,
            ModeFlags::HAS_PER_LED_COLOR,
        );
        direct.speed_min = 1;
        direct.speed_max = 5;
        direct.speed = 3;

        let modes = vec![
            direct,
            mk("Static", v2_effects::STATIC, ModeDirection::Left, 1, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS),
            mk("Wave", v2_effects::WAVE, ModeDirection::Left, 1, ModeColorMode::None, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD),
            mk("Crosshair", v2_effects::CROSS, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Reactive Fade", v2_effects::REACTIVE_FADE, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Stars", v2_effects::STARS, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Raindrops", v2_effects::RAINDROPS, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Color Cycle", v2_effects::CYCLE, ModeDirection::Left, 0, ModeColorMode::None, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Breathing", v2_effects::BREATHE, ModeDirection::Left, 1, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Ripple", v2_effects::RIPPLE, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Fireball", v2_effects::FIREBALL, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Water Ripple", v2_effects::WATER_RIPPLE, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Reactive Punch", v2_effects::REACTIVE_PUNCH, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Snowing", v2_effects::SNOW, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Heartbeat", v2_effects::HEARTBEAT, ModeDirection::Left, 2, ModeColorMode::ModeSpecific, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED),
            mk("Circle Spectrum", v2_effects::CIRCLE_SPECTRUM, ModeDirection::Left, 0, ModeColorMode::None, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            mk("Reactive Tornado", v2_effects::REACTIVE_TORNADO, ModeDirection::Left, 0, ModeColorMode::None, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            mk("Off", v2_effects::OFF, ModeDirection::Left, 0, ModeColorMode::None, ModeFlags::empty()),
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Cooler Master".to_string(),
            description: "Cooler Master Keyboard Device".to_string(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![zone],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self {
            transport,
            state,
            more_ffs,
        })
    }

    fn set_effect_mode_packet(&self, effect_id: i32) -> Result<()> {
        let mut p = vec![0x51, 0x2C, 0x00, 0x00, 0x00, 0x00];
        let val = match effect_id {
            v2_effects::STATIC => 0x00,
            v2_effects::WAVE => 0x01,
            v2_effects::CROSS => 0x02,
            v2_effects::REACTIVE_FADE => 0x03,
            v2_effects::STARS => 0x05,
            v2_effects::SNOW => 0x06,
            v2_effects::CYCLE => 0x07,
            v2_effects::BREATHE => 0x08,
            v2_effects::RIPPLE => 0x09,
            v2_effects::REACTIVE_PUNCH => 0x0A,
            v2_effects::HEARTBEAT => 0x0B,
            v2_effects::FIREBALL => 0x0C,
            v2_effects::CIRCLE_SPECTRUM => 0x0D,
            v2_effects::REACTIVE_TORNADO => 0x0E,
            v2_effects::WATER_RIPPLE => 0x0F,
            v2_effects::RAINDROPS => 0x10,
            v2_effects::OFF => 0x13,
            _ => 0xFF,
        };
        p[5] = val;
        cm_kb_send_command(&*self.transport, 65, &p)?;
        Ok(())
    }

    fn speed_bytes(mode: &Mode) -> (u8, u8) {
        let s = mode.speed.clamp(1, 5) as usize;
        match mode.value {
            v2_effects::CYCLE => ([0xFF, 0x0C, 0x09, 0x06, 0x04, 0x02][s], 0xFF),
            v2_effects::WAVE | v2_effects::CIRCLE_SPECTRUM => ([0xFF, 0x08, 0x06, 0x04, 0x02, 0x01][s], 0xFF),
            v2_effects::CROSS => ([0xFF, 0x05, 0x04, 0x03, 0x02, 0x01][s], 0xFF),
            v2_effects::RAINDROPS | v2_effects::REACTIVE_PUNCH | v2_effects::HEARTBEAT | v2_effects::FIREBALL => ([0xFF, 0x20, 0x16, 0x0F, 0x09, 0x04][s], 0xFF),
            v2_effects::SNOW => ([0xFF, 0x40, 0x30, 0x20, 0x10, 0x08][s], 0xFF),
            v2_effects::BREATHE | v2_effects::STARS => ([0xFF, 0x24, 0x18, 0x12, 0x0A, 0x06][s], 0xFF),
            v2_effects::RIPPLE | v2_effects::REACTIVE_FADE => ([0xFF, 0x0A, 0x07, 0x05, 0x03, 0x01][s], 0xFF),
            v2_effects::WATER_RIPPLE => ([0xFF, 0x3C, 0x28, 0x1E, 0x14, 0x0A][s], 0xFF),
            v2_effects::REACTIVE_TORNADO => match mode.direction {
                ModeDirection::Left => ([0xFF, 0x03, 0x02, 0x02, 0x01, 0x01][s], [0xFF, 0x04, 0x0A, 0x03, 0x08, 0x02][s]),
                _ => ([0xFF, 0xFF, 0xFF, 0xFE, 0xFF, 0xFF][s], [0xFF, 0xFC, 0xF6, 0xFD, 0xF8, 0xFE][s]),
            },
            _ => (0xFF, 0xFF),
        }
    }
}

impl RgbController for CmKeyboardV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        cm_kb_send_command(&*self.transport, 65, &[0x41, 0x03])?;
        let mut color_map = [RgbColor::BLACK; 256];
        for (i, led) in self.state.leds.iter().enumerate() {
            if let Some(slot) = color_map.get_mut(led.value as usize) {
                *slot = self.state.colors[i];
            }
        }
        let max_packets = 14usize;
        let max_leds = 16usize;
        let mut p_idx = 0usize;
        for i in 0..max_packets {
            let mut data = Vec::with_capacity(56);
            data.extend_from_slice(&[0xC0, 0x01, i as u8, 0x00]);
            for _ in 0..max_leds {
                let c = color_map[p_idx];
                p_idx += 1;
                data.push(c.r());
                data.push(c.g());
                data.push(c.b());
            }
            cm_kb_send_command(&*self.transport, 65, &data)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let (Some(led), Some(&c)) = (self.state.leds.get(led_idx), self.state.colors.get(led_idx)) {
            let data = [
                0xC0,
                0x00,
                led.value as u8,
                c.r(),
                c.g(),
                c.b(),
            ];
            cm_kb_send_command(&*self.transport, 65, &data)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = match self.state.modes.get(self.state.active_mode) {
            Some(m) => m.clone(),
            None => return Ok(()),
        };
        if mode.value == v2_effects::DIRECT {
            return Ok(());
        }

        cm_kb_send_command(&*self.transport, 65, &[0x41, 0x01])?;
        self.set_effect_mode_packet(mode.value)?;

        let c1 = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        let (r1, g1, b1) = (c1.r(), c1.g(), c1.b());
        let (r2, g2, b2) = (c2.r(), c2.g(), c2.b());
        let bright = mode.brightness as u8;
        let (sp1, sp2) = Self::speed_bytes(&mode);

        let dir_wave = match mode.direction {
            ModeDirection::Right => 0x04,
            ModeDirection::Down => 0x02,
            ModeDirection::Up => 0x06,
            _ => 0x00,
        };
        let dir_circle = match mode.direction {
            ModeDirection::Right => 0xFE,
            _ => 0x02,
        };

        let tail_40_or_48 = |is_more: bool| -> Vec<u8> {
            let len = if is_more { 48 } else { 40 };
            let mut v = vec![0x56, 0x83, 0x01, 0x00];
            v.resize(len, 0xFF);
            v
        };

        match mode.value {
            v2_effects::STATIC => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x81, 0x00, 0x81, 0x00,
                    0x00, 0x00, 0x00, 0x00, 0x00, r1, g1, b1, bright,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
            }
            v2_effects::BREATHE => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x84, 0x00, 0x84, 0x00,
                    0x00, 0x00, 0x00, 0x00, 0x00, r1, g1, b1, bright, 0x00, 0x00, sp1, 0x00,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
            }
            v2_effects::CROSS => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x80, sp1, 0x08, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(self.more_ffs))?;
            }
            v2_effects::STARS => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x20, 0xA0, 0x00, 0x80, sp1, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(self.more_ffs))?;
            }
            v2_effects::RAINDROPS | v2_effects::SNOW => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x10, 0xA2, 0x00, 0x80, 0x0C, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, sp1, 0x00, 0x01, 0x08, 0x00, 0x05, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(self.more_ffs))?;
            }
            v2_effects::CYCLE => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x81, 0x00, 0x84, 0x00,
                    0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, bright, 0x00, 0x00, sp1, 0x00, 0x02,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
            }
            v2_effects::WAVE => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x83, 0x00, 0xC1,
                    dir_wave, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, bright, 0x00, 0x00, sp1, 0x00,
                    0x02, 0x00, 0x00, 0x00, 0x12, 0x00, 0x00, 0x00,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
            }
            v2_effects::CIRCLE_SPECTRUM => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x83, 0x00, 0xC1, 0x04,
                    0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, bright, 0x00, 0x00, sp1, 0x00, 0x00,
                    dir_circle, 0x00, 0x00, 0x30, 0x00, 0x10, 0x00,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
            }
            v2_effects::RIPPLE => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x01, 0x82, 0x00, 0x80, sp1, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x14, 0x20, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(self.more_ffs))?;
            }
            v2_effects::REACTIVE_PUNCH => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x80, 0x14, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, sp1, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(self.more_ffs))?;
            }
            v2_effects::REACTIVE_FADE => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x80, sp1, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(self.more_ffs))?;
            }
            v2_effects::REACTIVE_TORNADO => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x83, 0x00, 0xC1, 0x04,
                    0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, bright, 0x00, 0x00, sp1, 0x00, 0x00, sp2,
                    0x00, 0x00, 0x30, 0x00, 0x10, 0x00,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
            }
            v2_effects::HEARTBEAT => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x20, 0xA0, 0x00, 0x80, 0x20, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, sp1, 0x00, 0x02, 0xFF, 0x00, 0x03, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(false))?;
            }
            v2_effects::FIREBALL => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x20, 0xA0, 0x00, 0x80, 0x10, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, sp1, 0x00, 0x01, 0x08, 0x09, 0x04, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(true))?;
            }
            v2_effects::WATER_RIPPLE => {
                let d = [
                    0x56, 0x83, 0x00, 0x00, 0x0C, 0x00, 0x0C, 0x00, 0x03, 0x00, 0x00, 0x00, 0x07,
                    0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0xC1, 0x00, 0x00, 0x00, 0x00, r2, g2, b2,
                    bright, 0x00, 0x00, 0x00, 0x00, 0x01, 0x82, 0x00, 0x80, sp1, 0x10, 0x00, 0x00,
                    r1, g1, b1, bright, 0x00, 0x00, 0x06, 0x00, 0x00, 0x90, 0x14, 0x20, 0xFF, 0xFF,
                    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                ];
                cm_kb_send_command(&*self.transport, 65, &d)?;
                cm_kb_send_command(&*self.transport, 65, &tail_40_or_48(true))?;
            }
            _ => {}
        }

        if mode.value == v2_effects::OFF {
            cm_kb_send_command(&*self.transport, 65, &[0x51, 0x28, 0x00, 0x00, 0x10])?;
            cm_kb_send_command(&*self.transport, 65, &[0x41, 0x80])?;
        } else {
            cm_kb_send_command(&*self.transport, 65, &[0x41, 0x80])?;
            cm_kb_send_command(&*self.transport, 65, &[0x51, 0x28, 0x00, 0x00, 0xFF])?;
        }
        Ok(())
    }
}

// -------------------------------------------------------------------------
// CMKeyboardV3
// -------------------------------------------------------------------------

const CM_KB_V3_CMD_WRITE_REG: u8 = 0x01;
const CM_KB_V3_CMD_READ_REG: u8 = 0x02;
const CM_KB_V3_CMD_WRITE_CUSTOM_RGB: u8 = 0x0A;
const CM_KB_V3_LED_COUNT: usize = 71;
const CM_KB_V3_PROFILE_SIZE: u16 = 0xC9;
const CM_KB_V3_PROFILE_REG: u16 = 0x324;
const CM_KB_V3_EFFECT_SIZE: u16 = 10;
const CM_KB_V3_EFFECT_MODE_REG: u16 = 0xC8;

pub struct CmKeyboardV3Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    profile_id: u8,
    write_size: usize,
    payload_size: usize,
}

impl CmKeyboardV3Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let dongle = matches!(
            info.product_id,
            COOLERMASTER_KEYBOARD_CK721_DONGLE_PID
                | COOLERMASTER_KEYBOARD_CK721LINE_DONGLE_PID
                | COOLERMASTER_KEYBOARD_MK721_DONGLE_PID
        );
        let (write_size, payload_size) = if dongle { (33, 20) } else { (65, 62) };

        let mgr = cm_kb_layout(info.product_id, KeyboardLayout::AnsiQwerty)
            .ok_or_else(|| anyhow::anyhow!("unsupported CM V3 PID 0x{:04X}", info.product_id))?;
        let (zone, leds) = build_cm_kb_zone(&mgr);

        let modes = vec![
            Mode { name: "Custom".into(), value: 0x04, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::PerLed, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Static".into(), value: 0x00, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], ..Default::default() },
            Mode { name: "Rainbow Wave".into(), value: 0x01, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD, color_mode: ModeColorMode::None, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, direction: ModeDirection::Right, ..Default::default() },
            Mode { name: "Crosshair".into(), value: 0x02, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Reactive Fade".into(), value: 0x03, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Stars".into(), value: 0x05, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 0x07, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::None, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Breathing".into(), value: 0x08, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], ..Default::default() },
            Mode { name: "Ripple".into(), value: 0x09, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Fireball".into(), value: 0x0C, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Water Ripple".into(), value: 0x0F, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Reactive Punch".into(), value: 0x0A, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Snowing".into(), value: 0x06, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Heartbeat".into(), value: 0x0B, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, color_mode: ModeColorMode::ModeSpecific, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Circle Spectrum".into(), value: 0x0D, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, color_mode: ModeColorMode::None, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, direction: ModeDirection::Right, ..Default::default() },
            Mode { name: "Reactive Tornado".into(), value: 0x0E, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, color_mode: ModeColorMode::None, speed_min: 1, speed_max: 5, speed: 3, brightness_max: 0xFF, brightness: 0xFF, direction: ModeDirection::Right, ..Default::default() },
            Mode { name: "Off".into(), value: 0x13, ..Default::default() },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Cooler Master".to_string(),
            description: "Cooler Master Keyboard Device".to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![zone],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        let mut ctrl = Self {
            transport,
            state,
            profile_id: 0,
            write_size,
            payload_size,
        };
        ctrl.read_active_profile();
        Ok(ctrl)
    }

    fn send_command(&self, command: u8, data: &[u8]) -> Result<()> {
        let n_packets = data.len().div_ceil(self.payload_size);
        for i in 0..n_packets {
            let mut packet = vec![0u8; self.write_size];
            packet[1] = command;
            packet[2] = if i == 0 {
                0x80 | (n_packets as u8)
            } else {
                i as u8
            };
            let start = i * self.payload_size;
            let end = (start + self.payload_size).min(data.len());
            let len = end - start;
            packet[3..3 + len].copy_from_slice(&data[start..end]);
            self.transport.write(&packet)?;
        }
        Ok(())
    }

    fn read_active_profile(&mut self) {
        let _ = self.send_command(
            CM_KB_V3_CMD_READ_REG,
            &[
                (CM_KB_V3_PROFILE_REG & 0xFF) as u8,
                (CM_KB_V3_PROFILE_REG >> 8) as u8,
                0x01,
                0x00,
            ],
        );
        let mut packet = vec![0u8; self.write_size - 1];
        if let Ok(n) = self.transport.read_timeout(&mut packet, 50) {
            if n > 6 && packet[0] == CM_KB_V3_CMD_READ_REG && packet[6] < 4 {
                self.profile_id = packet[6];
            }
        }
    }

    fn write_register(&self, addr: u16, data: &[u8]) -> Result<()> {
        let mut buf = vec![
            (addr & 0xFF) as u8,
            (addr >> 8) as u8,
            (data.len() & 0xFF) as u8,
            (data.len() >> 8) as u8,
        ];
        buf.extend_from_slice(data);
        self.send_command(CM_KB_V3_CMD_WRITE_REG, &buf)
    }
}

impl RgbController for CmKeyboardV3Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_map = [RgbColor::BLACK; 256];
        for (i, led) in self.state.leds.iter().enumerate() {
            if let Some(slot) = color_map.get_mut(led.value as usize) {
                *slot = self.state.colors[i];
            }
        }
        let n_len = (CM_KB_V3_LED_COUNT * 4) as u16;
        let mut data = vec![0x00, 0x00, (n_len & 0xFF) as u8, (n_len >> 8) as u8];
        for &c in &color_map[..CM_KB_V3_LED_COUNT] {
            data.push(c.r());
            data.push(c.g());
            data.push(c.b());
            data.push(0xFF);
        }
        self.send_command(CM_KB_V3_CMD_WRITE_CUSTOM_RGB, &data)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = match self.state.modes.get(self.state.active_mode) {
            Some(m) => m.clone(),
            None => return Ok(()),
        };
        let effect_id = mode.value as u8;
        self.read_active_profile();
        self.write_register(
            u16::from(self.profile_id) * CM_KB_V3_PROFILE_SIZE + CM_KB_V3_EFFECT_MODE_REG,
            &[effect_id],
        )?;
        if effect_id != 0x13 {
            let speed = if (1..=5).contains(&mode.speed) {
                (mode.speed - 1) as u8
            } else {
                0
            };
            let mut dir = match mode.direction {
                ModeDirection::Left => 0x01u8,
                ModeDirection::Right => 0x00,
                ModeDirection::Up => 0x02,
                ModeDirection::Down => 0x03,
                _ => 0x00,
            };
            if effect_id == 0x0D || effect_id == 0x0E {
                dir = if dir == 0 { 1 } else { 0 };
            }
            let c_index = match effect_id {
                0x06 => 0x07,
                0x0F => 0x04,
                0x0C => 0x01,
                0x0B => 0x00,
                _ => 0x06,
            };
            let c1 = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
            let c2 = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
            let bg = u8::from(mode.colors.len() >= 2);
            let bright = mode.brightness as u8;
            let data = [
                bright,
                bright,
                speed | (dir << 4) | (bg << 6),
                c1.r(),
                c1.g(),
                c1.b(),
                c2.r(),
                c2.g(),
                c2.b(),
                c_index,
            ];
            self.write_register(
                u16::from(self.profile_id) * CM_KB_V3_PROFILE_SIZE
                    + u16::from(effect_id) * CM_KB_V3_EFFECT_SIZE,
                &data,
            )?;
        }
        Ok(())
    }
}

// -------------------------------------------------------------------------
// CM ARGB (0x1011)
// -------------------------------------------------------------------------

const CM_ARGB_PORT_IDS: [u8; 5] = [0x01, 0x02, 0x04, 0x08, 0xFE];

pub struct CmArgbController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CmArgbController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let serial = info.serial_number.as_str();
        let version = if serial >= "A202105291658" {
            "0028".to_string()
        } else if serial >= "A202011171238" {
            "0023".to_string()
        } else if !serial.is_empty() && serial.starts_with("A20") {
            anyhow::bail!("CM ARGB unsupported firmware serial {}", serial);
        } else {
            "0028".to_string()
        };

        let zones = (0..4)
            .map(|ch| Zone {
                name: format!("Addressable RGB Header {}", ch + 1),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 48,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            })
            .chain(std::iter::once(Zone {
                name: "RGB Header".to_string(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }))
            .collect();

        let mk_argb = |name: &str, value: i32, has_speed: bool, has_color: bool| Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_BRIGHTNESS
                | if has_speed { ModeFlags::HAS_SPEED } else { ModeFlags::empty() }
                | if has_color {
                    ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR
                } else {
                    ModeFlags::empty()
                },
            color_mode: if has_color {
                ModeColorMode::ModeSpecific
            } else {
                ModeColorMode::None
            },
            speed_min: 0,
            speed_max: 4,
            speed: 2,
            brightness_min: 0,
            brightness_max: 255,
            brightness: 255,
            colors_min: u32::from(has_color),
            colors_max: u32::from(has_color),
            colors: vec![RgbColor::BLACK; usize::from(has_color)],
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: if version.as_str() >= "0028" { "Direct" } else { "Custom" }.to_string(),
                value: 0xFE,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::REQUIRES_ENTIRE_DEVICE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Passthrough".to_string(),
                value: 0xFF,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x0B,
                ..Default::default()
            },
            mk_argb("Reload", 0x02, true, true),
            mk_argb("Recoil", 0x03, true, true),
            mk_argb("Breathing", 0x04, true, true),
            mk_argb("Refill", 0x05, true, true),
            mk_argb("Demo", 0x06, true, false),
            mk_argb("Rainbow Wave", 0x01, true, false),
            mk_argb("Fill Flow", 0x08, true, false),
            mk_argb("Rainbow", 0x09, true, false),
            Mode {
                name: "Static".to_string(),
                value: 0x0A,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_max: 255,
                brightness: 255,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        ];

        let leds = vec![Led {
            name: "RGB Header".to_string(),
            value: 4,
        }];

        let mut state = ControllerState {
            name: info.product_string.clone(),
            vendor: "Cooler Master".to_string(),
            description: "Cooler Master ARGB Controller Device".to_string(),
            version,
            serial: serial.to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self { transport, state })
    }

    fn set_port_mode(
        &self,
        port_idx: usize,
        port_mode: u8,
        speed: u8,
        brightness: u8,
        random: bool,
        c: RgbColor,
    ) -> Result<()> {
        let port_id = CM_ARGB_PORT_IDS[port_idx];
        let is_argb = port_id != 0xFE;
        let is_passthru = port_mode == 0xFF;
        let is_direct = port_mode == 0xFE;
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = 0x01;
        if is_direct {
            buf[3] = 0x01;
            buf[4] = 0x02;
            self.transport.write(&buf)?;
            return Ok(());
        }
        buf[3] = if is_passthru {
            if is_argb { 0x02 } else { 0x04 }
        } else if is_argb {
            0x01
        } else {
            0x03
        };
        self.transport.write(&buf)?;

        if is_argb {
            buf[2] = 0x0B;
            buf[3] = 0x02;
            buf[4] = port_id;
            buf[5] = port_mode;
            buf[6] = if random { 0x00 } else { 0x10 };
            buf[7] = speed;
            buf[8] = brightness;
            buf[9] = c.r();
            buf[10] = c.g();
            buf[11] = c.b();
        } else {
            buf[2] = if is_passthru { 0x01 } else { 0x04 };
            buf[3] = port_mode;
            buf[4] = if random { 0x00 } else { 0x10 };
            buf[5] = speed;
            buf[6] = brightness;
            buf[7] = c.r();
            buf[8] = c.g();
            buf[9] = c.b();
        }
        self.transport.write(&buf)?;
        Ok(())
    }
}

impl RgbController for CmArgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if zone_idx >= self.state.zones.len() {
            anyhow::bail!("zone index out of range");
        }
        let z = &self.state.zones[zone_idx];
        let clamped = new_size.clamp(z.leds_min, z.leds_max);
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = 0x0D;
        buf[3] = 0x02;
        buf[4] = CM_ARGB_PORT_IDS[zone_idx];
        buf[5] = clamped as u8;
        buf[6] = 1;
        self.transport.write(&buf)?;

        self.state.zones[zone_idx].leds_count = clamped;
        let mut leds = Vec::new();
        for (zi, zone) in self.state.zones.iter().enumerate() {
            if zi < 4 {
                for li in 0..zone.leds_count {
                    leds.push(Led {
                        name: format!("{}, LED {}", zone.name, li + 1),
                        value: zi as u32,
                    });
                }
            } else {
                leds.push(Led {
                    name: "RGB Header".to_string(),
                    value: 4,
                });
            }
        }
        self.state.leds = leds;
        self.state.setup_colors();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if self.state.modes[self.state.active_mode].value != 0xFE {
            return Ok(());
        }
        let z = &self.state.zones[zone_idx];
        if zone_idx < 4 {
            let slice = &self.state.colors[z.start_idx..z.start_idx + z.leds_count as usize];
            let mut bytes = Vec::with_capacity(slice.len() * 3);
            for &c in slice {
                bytes.push(c.r());
                bytes.push(c.g());
                bytes.push(c.b());
            }
            let mut offset = 0usize;
            let mut packet_count = 0u8;
            let mut first = true;
            while offset < bytes.len() {
                let mut buf = [0u8; 65];
                let start = if first {
                    buf[2] = 0x07;
                    buf[3] = 0x02;
                    buf[4] = zone_idx as u8;
                    buf[5] = z.leds_count as u8;
                    first = false;
                    6
                } else {
                    2
                };
                let avail = 65 - start;
                let take = avail.min(bytes.len() - offset);
                buf[start..start + take].copy_from_slice(&bytes[offset..offset + take]);
                offset += take;
                buf[1] = packet_count + if offset == bytes.len() { 0x80 } else { 0 };
                self.transport.write(&buf)?;
                packet_count = packet_count.wrapping_add(1);
            }
        } else {
            let c = self.state.colors[z.start_idx];
            self.set_port_mode(zone_idx, 0x05, 0, 255, false, c)?;
        }
        Ok(())
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for zi in 0..self.state.zones.len() {
            self.device_update_zone_leds(zi)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let random = mode.color_mode == ModeColorMode::Random;
        let color = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        for zi in 0..self.state.zones.len() {
            let port_mode = if zi == 4 {
                match mode.value {
                    0x01 | 0x08 | 0x09 => 0x01,
                    0x02 | 0x03 | 0x06 => 0x02,
                    0x04 => 0x03,
                    0x05 | 0x0A => 0x05,
                    0xFF => 0xFF,
                    0xFE => 0xFE,
                    _ => 0x06,
                }
            } else {
                mode.value as u8
            };
            self.set_port_mode(
                zi,
                port_mode,
                mode.speed as u8,
                mode.brightness as u8,
                random || (zi == 4 && matches!(mode.value, 0x01 | 0x08 | 0x09 | 0x06)),
                color,
            )?;
        }
        Ok(())
    }
}

// -------------------------------------------------------------------------
// CM ARGB Gen 2 A1 (0x0173, 0x01C9, 0x01CB)
// -------------------------------------------------------------------------

pub struct CmArgbGen2A1Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    realtime_mode: bool,
}

impl CmArgbGen2A1Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mk_m = |name: &str, value: i32, has_speed: bool, has_color: bool, has_rand: bool, per_led: bool| Mode {
            name: name.to_string(),
            value,
            flags: if per_led {
                ModeFlags::HAS_PER_LED_COLOR | ModeFlags::REQUIRES_ENTIRE_DEVICE
            } else {
                ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE
                    | ModeFlags::REQUIRES_ENTIRE_DEVICE
                    | if has_speed { ModeFlags::HAS_SPEED } else { ModeFlags::empty() }
                    | if has_color { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() }
                    | if has_rand { ModeFlags::HAS_RANDOM_COLOR } else { ModeFlags::empty() }
            },
            color_mode: if per_led {
                ModeColorMode::PerLed
            } else if has_color {
                ModeColorMode::ModeSpecific
            } else {
                ModeColorMode::None
            },
            brightness_max: 0xFF,
            brightness: 0xFF,
            speed_max: if has_speed { 4 } else { 0 },
            speed: if has_speed { 2 } else { 0 },
            colors_min: u32::from(has_color),
            colors_max: u32::from(has_color),
            colors: vec![RgbColor::BLACK; usize::from(has_color)],
            ..Default::default()
        };

        let modes = vec![
            mk_m("Direct", 0xFF, false, false, false, true),
            mk_m("Spectrum", 0x00, true, false, false, false),
            mk_m("Static", 0x01, false, true, false, false),
            mk_m("Reload", 0x02, true, true, true, false),
            mk_m("Recoil", 0x03, true, true, true, false),
            mk_m("Breathing", 0x04, true, true, true, false),
            mk_m("Refill", 0x05, true, true, true, false),
            mk_m("Demo", 0x06, true, false, false, false),
            mk_m("Fill Flow", 0x07, true, false, false, false),
            mk_m("Rainbow", 0x08, true, false, false, false),
            mk_m("Off", 0x09, false, false, false, false),
            mk_m("Custom", 0xC0, false, false, false, true),
        ];

        let port_count = if info.product_id == COOLERMASTER_ARGB_GEN2_A1_MINI_PID {
            1
        } else {
            3
        };
        let mut zones = Vec::with_capacity(port_count);
        let mut leds = Vec::new();
        for p in 0..port_count {
            let count = 6u32;
            zones.push(Zone {
                name: format!("ARGB Port {}", p + 1),
                zone_type: ZoneType::Linear,
                start_idx: p * count as usize,
                leds_count: count,
                leds_min: 6,
                leds_max: 60,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            for l in 0..count {
                leds.push(Led {
                    name: format!("ARGB Port {}, LED {}", p + 1, l + 1),
                    value: (p * count as usize + l as usize) as u32,
                });
            }
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "CoolerMaster".to_string(),
            description: "CoolerMaster LED Controller A1 Device".to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self {
            transport,
            state,
            realtime_mode: false,
        })
    }

    fn send_cmd(&self, cmd: u8, rw: u8, payload: &[u8]) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = cmd;
        buf[3] = rw;
        let len = payload.len().min(61);
        buf[4..4 + len].copy_from_slice(&payload[..len]);
        self.transport.write(&buf)?;
        let mut resp = [0u8; 65];
        let _ = self.transport.read_timeout(&mut resp, 20);
        Ok(())
    }

    fn send_realtime_frame(&self, outer_mask: u8, subtarget: u8, slice: &[RgbColor]) -> Result<()> {
        let mut rgb = [0u8; 180];
        for (i, &c) in slice.iter().take(60).enumerate() {
            rgb[i * 3] = c.r();
            rgb[i * 3 + 1] = c.g();
            rgb[i * 3 + 2] = c.b();
        }
        let mut r0 = [0u8; 65];
        r0[1] = 0x00;
        r0[2] = 0x09;
        r0[3] = outer_mask;
        r0[4] = subtarget;
        r0[5] = 60;
        r0[6..65].copy_from_slice(&rgb[..59]);
        self.transport.write(&r0)?;

        let mut r1 = [0u8; 65];
        r1[1] = 0x01;
        r1[2] = 0x09;
        r1[3..65].copy_from_slice(&rgb[59..121]);
        self.transport.write(&r1)?;

        let mut r2 = [0u8; 65];
        r2[1] = 0x82;
        r2[2] = 0x09;
        r2[3..62].copy_from_slice(&rgb[121..180]);
        self.transport.write(&r2)?;
        Ok(())
    }
}

impl RgbController for CmArgbGen2A1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let val = self.state.modes[self.state.active_mode].value;
        if val == 0xFF {
            if !self.realtime_mode {
                let _ = self.send_cmd(0x01, 0x02, &[0x02]);
                self.realtime_mode = true;
            }
            for (zi, zone) in self.state.zones.iter().enumerate() {
                let slice = &self.state.colors[zone.start_idx..zone.start_idx + zone.leds_count as usize];
                self.send_realtime_frame(1u8 << zi, 0x00, slice)?;
            }
        } else if val == 0xC0 {
            if self.realtime_mode {
                let _ = self.send_cmd(0x01, 0x02, &[0x00]);
                self.realtime_mode = false;
            }
            for (zi, zone) in self.state.zones.iter().enumerate() {
                let slice = &self.state.colors[zone.start_idx..zone.start_idx + zone.leds_count as usize];
                let mut rgb = Vec::with_capacity(slice.len() * 3);
                for &c in slice {
                    rgb.push(c.r());
                    rgb.push(c.g());
                    rgb.push(c.b());
                }
                let pkt_cnt = rgb.len().div_ceil(59);
                for pkt in 0..pkt_cnt {
                    let mut rep = [0u8; 65];
                    rep[1] = (pkt as u8) | if pkt + 1 == pkt_cnt { 0x80 } else { 0 };
                    rep[2] = 0x08;
                    rep[3] = 0x02;
                    rep[4] = 1u8 << zi;
                    rep[5] = 0x00;
                    let off = pkt * 59;
                    let take = 59.min(rgb.len() - off);
                    rep[6..6 + take].copy_from_slice(&rgb[off..off + take]);
                    self.transport.write(&rep)?;
                    let mut ack = [0u8; 65];
                    let _ = self.transport.read_timeout(&mut ack, 20);
                }
            }
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == 0xFF {
            return self.device_update_leds();
        }
        if self.realtime_mode {
            let _ = self.send_cmd(0x01, 0x02, &[0x00]);
            self.realtime_mode = false;
        }
        let color = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
        let random = u8::from(mode.color_mode == ModeColorMode::Random);
        self.send_cmd(
            0x03,
            0x02,
            &[
                0xFF,
                0xFF,
                mode.value as u8,
                mode.speed as u8,
                mode.brightness as u8,
                color.r(),
                color.g(),
                color.b(),
                random,
                0x00,
            ],
        )
    }

    fn device_save_mode(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value != 0xFF {
            self.send_cmd(0xB0, 0x02, &[])?;
        }
        Ok(())
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let Some(zone) = self.state.zones.get(zone_idx) else {
            anyhow::bail!("zone index {} out of range", zone_idx);
        };
        if new_size < zone.leds_min || new_size > zone.leds_max {
            anyhow::bail!(
                "zone {} size {} out of range ({}..={})",
                zone_idx,
                new_size,
                zone.leds_min,
                zone.leds_max
            );
        }
        if self.realtime_mode {
            self.send_cmd(0x01, 0x02, &[0x00])?;
            self.realtime_mode = false;
        }
        self.send_cmd(0x06, 0x02, &[1u8 << zone_idx, 1, new_size as u8])?;
        self.state.zones[zone_idx].leds_count = new_size;
        self.state.setup_colors();
        Ok(())
    }
}

// -------------------------------------------------------------------------
// CM Small ARGB (0x1000)
// -------------------------------------------------------------------------

pub struct CmSmallArgbController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CmSmallArgbController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let serial = info.serial_number.as_str();
        let version = if serial >= "A202104052336" {
            "0012".to_string()
        } else if !serial.is_empty() && serial.starts_with("A20") {
            anyhow::bail!("CM Small ARGB unsupported firmware serial {}", serial);
        } else {
            "0012".to_string()
        };

        let mk = |name: &str, value: i32, has_speed: bool, has_color: bool, has_rand: bool| Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_BRIGHTNESS
                | if has_speed { ModeFlags::HAS_SPEED } else { ModeFlags::empty() }
                | if has_color { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() }
                | if has_rand { ModeFlags::HAS_RANDOM_COLOR } else { ModeFlags::empty() },
            color_mode: if has_rand {
                ModeColorMode::Random
            } else if has_color {
                ModeColorMode::ModeSpecific
            } else {
                ModeColorMode::None
            },
            brightness_max: 255,
            brightness: 255,
            speed_max: if has_speed { 4 } else { 0 },
            speed: if has_speed { 2 } else { 0 },
            colors_min: u32::from(has_color),
            colors_max: u32::from(has_color),
            colors: vec![RgbColor::BLACK; usize::from(has_color)],
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0xFE,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::REQUIRES_ENTIRE_DEVICE,
                color_mode: ModeColorMode::PerLed,
                brightness_max: 255,
                brightness: 255,
                ..Default::default()
            },
            Mode {
                name: "Turn Off".to_string(),
                value: 0x09,
                ..Default::default()
            },
            mk("Reload", 0x02, true, true, true),
            mk("Recoil", 0x03, true, true, true),
            mk("Breathing", 0x04, true, true, true),
            mk("Refill", 0x05, true, true, true),
            mk("Demo", 0x06, true, false, false),
            mk("Spectrum", 0x01, true, false, false),
            Mode {
                name: "Pass Thru".to_string(),
                value: 0xFF,
                flags: ModeFlags::REQUIRES_ENTIRE_DEVICE,
                ..Default::default()
            },
        ];

        let zone = Zone {
            name: "RGB Header".to_string(),
            zone_type: ZoneType::Linear,
            start_idx: 0,
            leds_count: 1,
            leds_min: 0,
            leds_max: 12,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        };

        let mut state = ControllerState {
            name: info.product_string.clone(),
            vendor: "Cooler Master".to_string(),
            description: "Cooler Master Small ARGB Controller Device".to_string(),
            version,
            serial: serial.to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![zone],
            leds: vec![Led {
                name: "RGB Header, LED 1".to_string(),
                value: 0,
            }],
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self { transport, state })
    }
}

impl RgbController for CmSmallArgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if zone_idx >= self.state.zones.len() {
            anyhow::bail!("zone index out of range");
        }
        let clamped = new_size.clamp(self.state.zones[zone_idx].leds_min, self.state.zones[zone_idx].leds_max);
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = 0x0D;
        buf[3] = 0x02;
        buf[4] = zone_idx as u8;
        buf[5] = if 15i32 - clamped as i32 > 0 {
            (15 - clamped) as u8
        } else {
            1
        };
        buf[6] = clamped as u8;
        self.transport.write(&buf)?;

        self.state.zones[zone_idx].leds_count = clamped;
        self.state.leds = (0..clamped)
            .map(|i| Led {
                name: format!("RGB Header, LED {}", i + 1),
                value: i,
            })
            .collect();
        self.state.setup_colors();
        Ok(())
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut bytes = Vec::with_capacity(self.state.colors.len() * 3);
        for &c in &self.state.colors {
            bytes.push(c.r());
            bytes.push(c.g());
            bytes.push(c.b());
        }
        let mut offset = 0usize;
        let mut pkt = 0u8;
        let mut first = true;
        while offset < bytes.len() {
            let mut buf = [0u8; 65];
            let start = if first {
                buf[2] = 0x10;
                buf[3] = 0x02;
                buf[4] = 0xFF;
                buf[5] = self.state.colors.len() as u8;
                first = false;
                6
            } else {
                2
            };
            let take = (65 - start).min(bytes.len() - offset);
            buf[start..start + take].copy_from_slice(&bytes[offset..offset + take]);
            offset += take;
            buf[1] = pkt + if offset == bytes.len() { 0x80 } else { 0 };
            self.transport.write(&buf)?;
            pkt = pkt.wrapping_add(1);
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let is_passthru = mode.value == 0xFF;
        let is_direct = mode.value == 0xFE;
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = if is_direct { 0x10 } else { 0x01 };
        buf[3] = if is_direct {
            0x01
        } else if is_passthru {
            0x02
        } else {
            0x01
        };
        buf[5] = if is_passthru { 0x00 } else { 0x02 };
        self.transport.write(&buf)?;

        let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        buf[2] = 0x0B;
        buf[3] = 0x02;
        buf[4] = 0x01;
        buf[5] = mode.value as u8;
        buf[6] = mode.speed as u8;
        buf[7] = if mode.color_mode == ModeColorMode::Random { 0x00 } else { 0x10 };
        buf[8] = mode.brightness as u8;
        buf[9] = c.r();
        buf[10] = c.g();
        buf[11] = c.b();
        self.transport.write(&buf)?;
        let _ = self.transport.read_timeout(&mut buf, 50);
        Ok(())
    }
}

// -------------------------------------------------------------------------
// CM RGB Controller (0x004F)
// -------------------------------------------------------------------------

pub struct CmRgbController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CmRgbController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let mut flow = [0u8; 65];
        flow[1] = 0x41;
        flow[2] = 0x01;
        let _ = transport.write(&flow);
        let mut r = [0u8; 65];
        let _ = transport.read_timeout(&mut r, 50);

        let modes = vec![
            Mode { name: "Static".into(), value: 0x00, flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Breathing".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR, color_mode: ModeColorMode::ModeSpecific, speed_min: 0x3C, speed_max: 0x26, speed: 0x3C, brightness_max: 0xFF, brightness: 0xFF, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 0x02, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_RANDOM_COLOR, color_mode: ModeColorMode::Random, speed_min: 0x96, speed_max: 0x68, speed: 0x96, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Star".into(), value: 0x03, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR, color_mode: ModeColorMode::ModeSpecific, speed_min: 0x46, speed_max: 0x32, speed: 0x46, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::BLACK, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Custom".into(), value: 0x04, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::PerLed, brightness_max: 0xFF, brightness: 0xFF, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Off".into(), value: 0xFE, ..Default::default() },
        ];

        let zones = (0..4)
            .map(|i| Zone {
                name: format!("Port {}", i + 1),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            })
            .collect();
        let leds = (0..4)
            .map(|i| Led {
                name: format!("Port {}", i + 1),
                value: i as u32,
            })
            .collect();

        let mut state = ControllerState {
            name: "Cooler Master RGB Controller".to_string(),
            vendor: "Cooler Master".to_string(),
            description: info.product_string.clone(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }

    fn write_read(&self, buf: &[u8; 65]) -> Result<()> {
        self.transport.write(buf)?;
        let mut resp = [0u8; 65];
        let _ = self.transport.read_timeout(&mut resp, 50);
        Ok(())
    }

    fn send_flow(&self, flag: u8) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1] = 0x41;
        buf[2] = flag;
        self.write_read(&buf)
    }

    fn send_set_config(&self, mode: u8, speed: u8, mut bright: u8, mut c1: RgbColor, mut c2: RgbColor) -> Result<()> {
        if mode == 0x02 {
            bright = 0xDF;
            c1 = RgbColor::WHITE;
            c2 = RgbColor::BLACK;
        } else if mode == 0xFE {
            bright = 0x03;
        }
        let mut buf = [0xFFu8; 65];
        buf[0] = 0x00;
        buf[1] = 0x51;
        buf[2] = 0x2C;
        buf[3] = 0x00;
        buf[4] = 0x00;
        buf[5] = mode;
        buf[6] = speed;
        buf[7] = if mode == 0x01 { 0x20 } else { 0x00 };
        buf[8] = if mode == 0x03 { 0x19 } else { 0xFF };
        buf[9] = 0xFF;
        buf[10] = bright;
        buf[11] = c1.r();
        buf[12] = c1.g();
        buf[13] = c1.b();
        buf[14] = c2.r();
        buf[15] = c2.g();
        buf[16] = c2.b();
        self.write_read(&buf)
    }

    fn send_set_mode(&self, mode: u8) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1] = 0x51;
        buf[2] = 0x28;
        buf[5] = mode;
        self.write_read(&buf)
    }

    fn send_apply(&self) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1] = 0x50;
        buf[2] = 0x55;
        self.write_read(&buf)
    }
}

impl RgbController for CmRgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_flow(0x80)?;
        let mut start = [0u8; 65];
        start[1] = 0x51;
        start[2] = 0x30;
        self.write_read(&start)?;

        let mut custom = [0u8; 65];
        custom[1] = 0x51;
        custom[2] = 0xA8;
        for i in 0..4 {
            let c = self.state.colors[i];
            custom[5 + i * 3] = c.r();
            custom[6 + i * 3] = c.g();
            custom[7 + i * 3] = c.b();
        }
        self.write_read(&custom)?;
        self.send_set_mode(0x04)?;
        self.write_read(&start)?;
        self.send_set_config(0x04, 0x00, 0xFF, self.state.colors[0], RgbColor::BLACK)?;
        self.send_apply()?;
        self.send_flow(0x00)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let c1 = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        self.send_flow(0x01)?;
        self.send_set_config(mode.value as u8, mode.speed as u8, mode.brightness as u8, c1, c2)?;
        self.send_set_mode(mode.value as u8)?;
        self.send_apply()?;
        self.send_flow(0x00)
    }
}

// -------------------------------------------------------------------------
// CM Mice: CMMMController (MM530/MM720/MM730), MM711, MM712
// -------------------------------------------------------------------------

pub struct CmMmController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    pid: u16,
    command_code: u8,
}

impl CmMmController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let pid = info.product_id;
        let command_code = if pid == COOLERMASTER_MM530_PID { 0x2C } else { 0x2B };
        let has_buttons = pid == COOLERMASTER_MM530_PID;
        let led_count = if has_buttons { 3 } else { 2 };

        let modes = vec![
            Mode { name: "Direct".into(), value: 176, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0x3C, speed_max: 0x26, speed: 0x31, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0x3C, speed_max: 0x26, speed: 0x31, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, brightness_max: 0xDF, brightness: 0xDF, speed_min: 0x3C, speed_max: 0x26, speed: 0x31, ..Default::default() },
            Mode { name: "Stars".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0x3C, speed_max: 0x26, speed: 0x31, colors_min: 2, colors_max: 2, colors: vec![RgbColor::BLACK, RgbColor::BLACK], ..Default::default() },
            Mode { name: "Indicator".into(), value: 4, flags: ModeFlags::MANUAL_SAVE, ..Default::default() },
            Mode { name: "Turn Off".into(), value: 254, flags: ModeFlags::MANUAL_SAVE, ..Default::default() },
        ];

        let mut leds = vec![Led { name: "Scroll Wheel".into(), value: 0 }];
        if has_buttons {
            leds.push(Led { name: "Buttons".into(), value: 1 });
        }
        leds.push(Led { name: "Logo".into(), value: leds.len() as u32 });

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Cooler Master".to_string(),
            description: "Cooler Master MasterMouse Device".to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: name.to_string(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: led_count,
                leds_min: led_count,
                leds_max: led_count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self {
            transport,
            state,
            pid,
            command_code,
        })
    }

    fn write_read(&self, buf: &[u8; 65]) -> Result<()> {
        self.transport.write(buf)?;
        let mut resp = [0u8; 65];
        let _ = self.transport.read_timeout(&mut resp, 50);
        Ok(())
    }
}

impl RgbController for CmMmController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let br = self.state.modes[self.state.active_mode].brightness;
        let apply = |c: RgbColor| {
            RgbColor::from_rgb(
                ((u32::from(c.r()) * br) / 0xFF) as u8,
                ((u32::from(c.g()) * br) / 0xFF) as u8,
                ((u32::from(c.b()) * br) / 0xFF) as u8,
            )
        };
        let wheel = apply(self.state.colors[0]);
        let (buttons, logo) = if self.pid == COOLERMASTER_MM530_PID {
            (apply(self.state.colors[1]), apply(self.state.colors[2]))
        } else {
            (RgbColor::BLACK, apply(self.state.colors[1]))
        };
        let mut buf = [0u8; 65];
        buf[1] = 0x51;
        buf[2] = 0xA8;
        if self.pid == COOLERMASTER_MM530_PID {
            buf[5] = buttons.r();
            buf[6] = buttons.g();
            buf[7] = buttons.b();
            buf[8] = logo.r();
            buf[9] = logo.g();
            buf[10] = logo.b();
            buf[11] = wheel.r();
            buf[12] = wheel.g();
            buf[13] = wheel.b();
        } else {
            buf[5] = wheel.r();
            buf[6] = wheel.g();
            buf[7] = wheel.b();
            buf[8] = logo.r();
            buf[9] = logo.g();
            buf[10] = logo.b();
        }
        self.write_read(&buf)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let mval = mode.value as u8;
        let c1 = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        if mval == 176 || mval == 224 {
            let mut z = [0u8; 65];
            z[1] = 0x51;
            z[2] = 0x30;
            if mval == 224 {
                z[5] = 0x01;
            }
            self.write_read(&z)?;
        } else {
            let mut init = [0u8; 65];
            init[1] = 0x41;
            init[2] = 0x80;
            self.write_read(&init)?;
            let mut apply = [0u8; 65];
            apply[1] = 0x51;
            apply[2] = 0x28;
            apply[5] = mval;
            self.write_read(&apply)?;
        }
        if mval != 254 {
            let mut buf = [0xFFu8; 65];
            buf[0] = 0;
            buf[1] = 0x51;
            buf[2] = self.command_code;
            buf[3] = 0;
            buf[4] = 0;
            buf[5] = mval;
            buf[6] = mode.speed as u8;
            buf[7] = if mval == 0 || mval == 2 { 0x00 } else { 0x20 };
            buf[8] = if mval == 3 { 0x21 } else { 0xFF };
            buf[9] = 0xFF;
            buf[10] = mode.brightness as u8;
            buf[11] = c1.r();
            buf[12] = c1.g();
            buf[13] = c1.b();
            buf[14] = c2.r();
            buf[15] = c2.g();
            buf[16] = c2.b();
            self.write_read(&buf)?;
        }
        if mval == 176 || mval == 224 {
            let mut apply = [0u8; 65];
            apply[1] = 0x51;
            apply[2] = 0x28;
            apply[5] = mval;
            self.write_read(&apply)?;
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.device_update_mode()?;
        let mut save = [0u8; 65];
        save[1] = 0x50;
        save[2] = 0x55;
        self.write_read(&save)
    }
}

pub struct CmMm711Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CmMm711Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let name = format!("{} {}", info.manufacturer, info.product_string).trim().to_string();
        let modes = vec![
            Mode { name: "Direct".into(), value: 176, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0x5F, speed_max: 0x20, speed: 0x38, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0x5F, speed_max: 0x20, speed: 0x38, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, brightness_max: 0xDF, brightness: 0xDF, speed_min: 0x5F, speed_max: 0x20, speed: 0x38, ..Default::default() },
            Mode { name: "Indicator".into(), value: 4, flags: ModeFlags::MANUAL_SAVE, ..Default::default() },
            Mode { name: "Turn Off".into(), value: 254, flags: ModeFlags::MANUAL_SAVE, ..Default::default() },
        ];
        let mut state = ControllerState {
            name: if name.is_empty() { "Cooler Master MM711".into() } else { name.clone() },
            vendor: "Cooler Master".into(),
            description: name,
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Cooler Master MM711".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 2,
                leds_min: 2,
                leds_max: 2,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![
                Led { name: "Scroll Wheel LED".into(), value: 0 },
                Led { name: "Logo LED".into(), value: 1 },
            ],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for CmMm711Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let br = self.state.modes[self.state.active_mode].brightness;
        let apply = |c: RgbColor| {
            RgbColor::from_rgb(
                ((u32::from(c.r()) * br) / 0xFF) as u8,
                ((u32::from(c.g()) * br) / 0xFF) as u8,
                ((u32::from(c.b()) * br) / 0xFF) as u8,
            )
        };
        let wheel = apply(self.state.colors[0]);
        let logo = apply(self.state.colors[1]);
        let mut buf = [0u8; 65];
        buf[1] = 0x51;
        buf[2] = 0xA8;
        buf[5] = wheel.r();
        buf[6] = wheel.g();
        buf[7] = wheel.b();
        buf[8] = logo.r();
        buf[9] = logo.g();
        buf[10] = logo.b();
        self.transport.write(&buf)?;
        let mut resp = [0u8; 65];
        let _ = self.transport.read_timeout(&mut resp, 50);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value != 176 {
            let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
            let mut buf = [0u8; 65];
            buf[1] = 0x51;
            buf[2] = 0x2B;
            buf[5] = mode.value as u8;
            buf[6] = mode.speed as u8;
            buf[7] = 0x20;
            buf[8] = 0xFF;
            buf[9] = 0xFF;
            buf[10] = mode.brightness as u8;
            buf[11] = c.r();
            buf[12] = c.g();
            buf[13] = c.b();
            self.transport.write(&buf)?;
            let mut resp = [0u8; 65];
            let _ = self.transport.read_timeout(&mut resp, 50);

            let mut apply = [0u8; 65];
            apply[1] = 0x51;
            apply[2] = 0x28;
            apply[5] = mode.value as u8;
            self.transport.write(&apply)?;
            let _ = self.transport.read_timeout(&mut resp, 50);
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.device_update_mode()?;
        let mut save = [0u8; 65];
        save[1] = 0x50;
        save[2] = 0x55;
        self.transport.write(&save)?;
        let mut resp = [0u8; 65];
        let _ = self.transport.read_timeout(&mut resp, 50);
        Ok(())
    }
}

pub struct CmMm712Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    current_mode: u8,
}

impl CmMm712Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let name = format!("{} {}", info.manufacturer, info.product_string).trim().to_string();
        let mut init = [0u8; 65];
        init[1] = 0x44;
        init[2] = 0x81;
        init[3] = 0x02;
        let _ = transport.write(&init);
        let mut r = [0u8; 65];
        let _ = transport.read_timeout(&mut r, 50);

        let modes = vec![
            Mode { name: "Direct".into(), value: 176, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0xFF, speed_max: 0x00, speed: 0x80, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::ModeSpecific, brightness_max: 0xFF, brightness: 0xFF, speed_min: 0xFF, speed_max: 0x00, speed: 0x80, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, brightness_max: 0xDF, brightness: 0xDF, speed_min: 0xFF, speed_max: 0x00, speed: 0x80, ..Default::default() },
            Mode { name: "Off".into(), value: 254, flags: ModeFlags::MANUAL_SAVE, ..Default::default() },
        ];

        let mut state = ControllerState {
            name: if name.is_empty() { "Cooler Master MM712".into() } else { name.clone() },
            vendor: "Cooler Master".into(),
            description: name,
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Cooler Master MM712".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led { name: "Logo LED".into(), value: 0 }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state, current_mode: 0 })
    }

    fn send_buffer(&self, buf: &[u8; 65]) -> Result<()> {
        self.transport.write(buf)?;
        let mut resp = [0u8; 65];
        let _ = self.transport.read_timeout(&mut resp, 50);
        Ok(())
    }
}

impl RgbController for CmMm712Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.current_mode != 176 {
            let mut dm = [0u8; 65];
            dm[1] = 0x5A;
            dm[2] = 0x81;
            dm[3] = 0x02;
            self.transport.write(&dm)?;
            self.current_mode = 176;
        }
        let c = self.state.colors[0];
        let mut buf = [0u8; 65];
        buf[1] = 0x5A;
        buf[2] = 0x81;
        buf[3] = 0x03;
        buf[4] = c.r();
        buf[5] = c.g();
        buf[6] = c.b();
        self.transport.write(&buf)?;
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == 176 {
            return Ok(());
        }
        if self.current_mode == 176 {
            let mut dm = [0u8; 65];
            dm[1] = 0x5A;
            dm[2] = 0x81;
            dm[3] = 0x01;
            self.transport.write(&dm)?;
            let mut init = [0u8; 65];
            init[1] = 0x44;
            init[2] = 0x81;
            init[3] = 0x02;
            self.send_buffer(&init)?;
        }
        let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mut buf = [0u8; 65];
        buf[1] = 0x4C;
        buf[2] = 0x81;
        buf[3] = 0x04;
        buf[4] = mode.value as u8;
        buf[5] = 0xFF;
        buf[6] = mode.brightness as u8;
        buf[7] = mode.speed as u8;
        buf[8] = c.r();
        buf[9] = c.g();
        buf[10] = c.b();
        buf[11] = 0xFF;
        self.send_buffer(&buf)?;

        let mut sm = [0u8; 65];
        sm[1] = 0x4C;
        sm[2] = 0x81;
        sm[3] = 0x08;
        sm[4] = mode.value as u8;
        self.send_buffer(&sm)?;
        self.current_mode = mode.value as u8;
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[0] = 0x54;
        buf[1] = 0x81;
        buf[2] = 0x01;
        self.send_buffer(&buf)
    }
}

// -------------------------------------------------------------------------
// CM MP750 Mousemat
// -------------------------------------------------------------------------

const MP750_COLOUR_MODE_DATA: [[u8; 6]; 6] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x01, 0x04, 0xFF, 0x00, 0xFF, 0x00],
    [0x02, 0x04, 0xFF, 0x00, 0xFF, 0x80],
    [0x03, 0x04, 0xFF, 0x00, 0xFF, 0x80],
    [0x04, 0x04, 0x80, 0x00, 0x00, 0x00],
    [0x05, 0x04, 0x80, 0x00, 0x00, 0x00],
];
const MP750_SPEED_DATA: [u8; 9] = [0xFF, 0xE0, 0xC0, 0xA0, 0x80, 0x60, 0x40, 0x20, 0x00];

pub struct CmMp750Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CmMp750Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let name = format!("{} {}", info.manufacturer, info.product_string).trim().to_string();
        let modes = vec![
            Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
            Mode { name: "Blink".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, speed_min: 0, speed_max: 8, speed: 4, ..Default::default() },
            Mode { name: "Breathing".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, speed_min: 0, speed_max: 8, speed: 4, ..Default::default() },
            Mode { name: "Color Cycle".into(), value: 4, flags: ModeFlags::HAS_SPEED, color_mode: ModeColorMode::None, speed_min: 0, speed_max: 8, speed: 4, ..Default::default() },
            Mode { name: "Breath Cycle".into(), value: 5, flags: ModeFlags::HAS_SPEED, color_mode: ModeColorMode::None, speed_min: 0, speed_max: 8, speed: 4, ..Default::default() },
            Mode { name: "Turn Off".into(), value: 0, ..Default::default() },
        ];
        let mut state = ControllerState {
            name: if name.is_empty() { "Cooler Master MP750".into() } else { name.clone() },
            vendor: "Cooler Master".into(),
            description: name,
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mousemat,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Mousepad".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led { name: "Mousepad LED".into(), value: 0 }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }

    fn send_update(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let m_idx = (mode.value as usize).min(5);
        let s_idx = (mode.speed as usize).min(8);
        let mut buf = [0u8; 65];
        buf[1..7].copy_from_slice(&MP750_COLOUR_MODE_DATA[m_idx]);
        if m_idx > 3 {
            buf[3] = MP750_SPEED_DATA[s_idx];
        } else {
            let c = self.state.colors[0];
            buf[3] = c.r();
            buf[4] = c.g();
            buf[5] = c.b();
            buf[6] = MP750_SPEED_DATA[s_idx];
        }
        self.transport.write(&buf)?;
        Ok(())
    }
}

impl RgbController for CmMp750Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.send_update() }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.send_update() }
    fn device_update_mode(&mut self) -> Result<()> { self.send_update() }
}

// -------------------------------------------------------------------------
// CM R6000 GPU (0x014D, 0x015B)
// -------------------------------------------------------------------------

pub struct CmR6000Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    pid: u16,
}

impl CmR6000Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Result<Self> {
        let pid = info.product_id;
        let mut modes = vec![
            Mode { name: "Off".into(), value: 0xFF, ..Default::default() },
            Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::PerLed, speed: 0xFF, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 0x02, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::None, speed_min: 0x96, speed_max: 0x68, speed: 0x80, brightness_max: 0xFF, brightness: 0x7F, ..Default::default() },
            Mode { name: "Breathing".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR, color_mode: ModeColorMode::ModeSpecific, speed_min: 0x3C, speed_max: 0x26, speed: 0x31, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() },
        ];
        if pid == COOLERMASTER_RADEON_6900_PID {
            modes.push(Mode { name: "Rainbow Wave".into(), value: 0x07, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::None, speed_min: 0x78, speed_max: 0x60, speed: 0x6B, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() });
            modes.push(Mode { name: "Bounce".into(), value: 0x08, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::None, speed_min: 0x96, speed_max: 0x68, speed: 0x80, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() });
            modes.push(Mode { name: "Chase".into(), value: 0x09, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, color_mode: ModeColorMode::ModeSpecific, speed_min: 0x96, speed_max: 0x68, speed: 0x80, brightness_max: 0xFF, brightness: 0xFF, colors_min: 2, colors_max: 2, colors: vec![RgbColor::BLACK, RgbColor::BLACK], ..Default::default() });
            modes.push(Mode { name: "Swirl".into(), value: 0x0A, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, color_mode: ModeColorMode::ModeSpecific, speed_min: 0x96, speed_max: 0x68, speed: 0x80, brightness_max: 0xFF, brightness: 0xFF, colors_min: 1, colors_max: 1, colors: vec![RgbColor::BLACK], ..Default::default() });
        }
        let mut state = ControllerState {
            name: "AMD RX 6xxx GPU".into(),
            vendor: "Cooler Master".into(),
            description: format!("{} {}", info.manufacturer, info.product_string).trim().to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 1,
            zones: vec![Zone {
                name: "GPU".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led { name: "Logo".into(), value: 0 }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state, pid })
    }

    fn write_read(&self, buf: &[u8; 65]) -> Result<()> {
        self.transport.write(buf)?;
        let mut r = [0u8; 65];
        let _ = self.transport.read_timeout(&mut r, 50);
        Ok(())
    }

    fn send_mode_packet(&self, mode: u8, speed: u8, c1: RgbColor, c2: RgbColor, random: u8, bright: u8) -> Result<()> {
        if mode == 0xFF {
            let mut buf = [0u8; 65];
            buf[1] = 0x41;
            buf[2] = 0x43;
            self.transport.write(&buf)?;
            return Ok(());
        }
        let mut enable = [0u8; 65];
        enable[1] = 0x41;
        enable[2] = 0x80;
        self.write_read(&enable)?;

        if self.pid == COOLERMASTER_RADEON_6900_PID {
            let mut s2 = [0u8; 65];
            s2[1] = 0x51;
            s2[2] = 0x2C;
            s2[3] = 0x02;
            s2[11] = c2.r();
            s2[12] = c2.g();
            s2[13] = c2.b();
            self.write_read(&s2)?;
        }

        let mut buf = [0xFFu8; 65];
        buf[0] = 0x00;
        buf[1] = 0x51;
        buf[2] = 0x2C;
        buf[3] = 0x01;
        buf[4] = 0x00;
        buf[5] = mode;
        buf[6] = speed;
        buf[7] = random;
        buf[8] = match mode {
            0x01 => 0x03,
            0x07 => 0x05,
            0x09 => 0xC3,
            0x0A => 0x4A,
            _ => 0xFF,
        };
        buf[10] = bright;
        buf[11] = if mode == 0x02 { 0xFF } else { c1.r() };
        buf[12] = if mode == 0x02 { 0xFF } else { c1.g() };
        buf[13] = if mode == 0x02 { 0xFF } else { c1.b() };
        buf[14] = 0x00;
        buf[15] = 0x00;
        buf[16] = 0x00;
        self.transport.write(&buf)?;

        let mut cfg = [0u8; 65];
        cfg[1..11].copy_from_slice(&[0x51, 0xA0, 0x01, 0x00, 0x00, 0x03, 0x00, 0x00, 0x05, 0x06]);
        for b in &mut cfg[0x0B..0x1A] {
            *b = mode;
        }
        self.write_read(&cfg)?;

        let mut apply = [0u8; 65];
        apply[1..6].copy_from_slice(&[0x51, 0x28, 0x00, 0x00, 0xE0]);
        self.write_read(&apply)
    }
}

impl RgbController for CmR6000Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        self.send_mode_packet(m.value as u8, m.speed as u8, self.state.colors[0], RgbColor::BLACK, 0, m.brightness as u8)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = self.state.modes[self.state.active_mode].clone();
        let rand = if m.color_mode == ModeColorMode::Random { 0xA0 } else { 0x20 };
        let c1 = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = m.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        self.send_mode_packet(m.value as u8, m.speed as u8, c1, c2, rand, m.brightness as u8)
    }
}

// -------------------------------------------------------------------------
// CM Monitor (0x01BB, 0x01BF) & CM GD160 Desk (0x01A9)
// -------------------------------------------------------------------------

pub struct CmMonitorController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    software_mode: bool,
}

impl CmMonitorController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mk = |n: &str, v: i32, has_color: bool| Mode {
            name: n.into(),
            value: v,
            flags: ModeFlags::AUTOMATIC_SAVE
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | if has_color { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() },
            color_mode: if has_color { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            speed_max: 4,
            speed: 2,
            brightness_max: 0xFF,
            brightness: 0xFF,
            colors_min: u32::from(has_color),
            colors_max: u32::from(has_color),
            colors: vec![RgbColor::BLACK; usize::from(has_color)],
            ..Default::default()
        };
        let modes = vec![
            Mode { name: "Direct".into(), value: 0xFF, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
            mk("Spectrum cycle", 0x00, false),
            mk("Reload", 0x01, true),
            mk("Recoil", 0x02, true),
            mk("Breathing", 0x03, true),
            mk("Refill", 0x04, true),
            Mode { name: "Custom".into(), value: 0xFE, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::PerLed, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Off".into(), value: 0x06, flags: ModeFlags::AUTOMATIC_SAVE, ..Default::default() },
        ];
        let leds = (0..47)
            .map(|i| Led { name: format!("{}", i + 1), value: i })
            .collect();
        let mut state = ControllerState {
            name: name.into(),
            vendor: "CoolerMaster".into(),
            description: "CoolerMaster Monitor Device".into(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Monitor,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Monitor".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 47,
                leds_min: 47,
                leds_max: 47,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state, software_mode: false })
    }

    fn set_sw_mode(&mut self, val: bool) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = 0x07;
        buf[3] = 0x02;
        buf[4] = 0x02;
        buf[6] = u8::from(val);
        self.transport.write(&buf)?;
        self.software_mode = val;
        Ok(())
    }
}

impl RgbController for CmMonitorController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let val = self.state.modes[self.state.active_mode].value;
        let bright = self.state.modes[self.state.active_mode].brightness as u8;
        if val == 0xFF {
            if !self.software_mode {
                self.set_sw_mode(true)?;
            }
        } else if val == 0xFE {
            if self.software_mode {
                self.set_sw_mode(false)?;
            }
        } else {
            return Ok(());
        }
        let mut color_data = [0u8; 436];
        for (i, &c) in self.state.colors.iter().take(145).enumerate() {
            color_data[i * 3] = c.r();
            color_data[i * 3 + 1] = c.g();
            color_data[i * 3 + 2] = c.b();
        }
        let mut off = 0usize;
        for i in 0..7usize {
            let mut buf = [0u8; 65];
            buf[1] = if i < 6 { i as u8 } else { 0x86 };
            if i == 0 {
                if val == 0xFF {
                    buf[2] = 0x07;
                    buf[3] = 0x02;
                    buf[4] = 0x02;
                    buf[5] = 0x01;
                    buf[6] = 0x80;
                } else {
                    buf[2] = 0x10;
                    buf[3] = 0x02;
                    buf[4] = 0x02;
                    buf[5] = 0x80;
                    buf[6] = bright;
                }
                buf[7..65].copy_from_slice(&color_data[off..off + 58]);
                off += 58;
            } else {
                buf[2..65].copy_from_slice(&color_data[off..off + 63]);
                off += 63;
            }
            self.transport.write(&buf)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == 0xFF || mode.value == 0xFE {
            return self.device_update_leds();
        }
        if self.software_mode {
            self.set_sw_mode(false)?;
        }
        let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mv = mode.value as u8;
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = if mv == 0x06 { 0x0F } else { 0x0B };
        buf[3] = 0x02;
        buf[4] = 0x02;
        buf[5] = mv;
        buf[6] = if mv == 0x06 { 0x00 } else { 0x08 };
        buf[7] = mode.speed as u8;
        buf[8] = mode.brightness as u8;
        buf[9] = c.r();
        buf[10] = c.g();
        buf[11] = c.b();
        self.transport.write(&buf)?;
        Ok(())
    }
}

pub struct CmGd160Controller {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    sw_mode: bool,
}

impl CmGd160Controller {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        // Reset sequence
        let mut r1 = [0u8; 65];
        r1[1] = 0x80;
        r1[2] = 0x11;
        let _ = transport.write(&r1);
        let mut r2 = [0u8; 65];
        r2[1..5].copy_from_slice(&[0x80, 0x0B, 0x01, 0x02]);
        let _ = transport.write(&r2);
        let mut r3 = [0u8; 65];
        r3[1..5].copy_from_slice(&[0x80, 0x18, 0x01, 0x02]);
        let _ = transport.write(&r3);

        let mk = |n: &str, v: i32, has_color: bool| Mode {
            name: n.into(),
            value: v,
            flags: ModeFlags::AUTOMATIC_SAVE
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | if has_color { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() },
            color_mode: if has_color { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            speed_max: 4,
            speed: 2,
            brightness_max: 0xFF,
            brightness: 0xFF,
            colors_min: u32::from(has_color),
            colors_max: u32::from(has_color),
            colors: vec![RgbColor::BLACK; usize::from(has_color)],
            ..Default::default()
        };
        let modes = vec![
            Mode { name: "Direct".into(), value: 0xFF, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
            mk("Spectrum Cycle", 0x00, false),
            mk("Reload", 0x01, true),
            mk("Recoil", 0x02, true),
            mk("Breathing", 0x03, true),
            mk("Refill", 0x04, true),
            Mode { name: "Custom".into(), value: 0xFE, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, color_mode: ModeColorMode::PerLed, brightness_max: 0xFF, brightness: 0xFF, ..Default::default() },
            Mode { name: "Off".into(), value: 0x06, flags: ModeFlags::AUTOMATIC_SAVE, ..Default::default() },
        ];
        let mut leds = Vec::with_capacity(192);
        for i in 0..96 {
            leds.push(Led { name: format!("Front LED {}", i + 1), value: i });
        }
        for i in 0..96 {
            leds.push(Led { name: format!("Back LED {}", i + 1), value: i });
        }
        let mut state = ControllerState {
            name: name.into(),
            vendor: "Cooler Master".into(),
            description: "Cooler Master GD160 Gaming Desk Device".into(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Accessory,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![
                Zone { name: "Front Desk".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 96, leds_min: 96, leds_max: 96, matrix_map: None, segments: Vec::new(), flags: 0 },
                Zone { name: "Back Desk".into(), zone_type: ZoneType::Linear, start_idx: 96, leds_count: 96, leds_min: 96, leds_max: 96, matrix_map: None, segments: Vec::new(), flags: 0 },
            ],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state, sw_mode: false })
    }

    fn set_control_mode(&mut self, sw: bool) -> Result<()> {
        for side in 1..=2 {
            let mut buf = [0u8; 65];
            buf[1] = 0x80;
            buf[2] = 0x07;
            buf[3] = 0x02;
            buf[4] = side;
            buf[6] = u8::from(sw);
            self.transport.write(&buf)?;
        }
        self.sw_mode = sw;
        Ok(())
    }
}

impl RgbController for CmGd160Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let val = self.state.modes[self.state.active_mode].value;
        let bright = self.state.modes[self.state.active_mode].brightness as u8;
        let (cmd, mode_byte, br, desired_sw) = match val {
            0xFF => (0x07, 0x01, 0xFF, true),
            0xFE => (0x10, 0x80, bright, false),
            _ => return Ok(()),
        };
        if self.sw_mode != desired_sw {
            self.set_control_mode(desired_sw)?;
        }
        let mut color_data = [0u8; 872];
        for (i, &c) in self.state.colors.iter().take(192).enumerate() {
            let side = i / 96;
            let li = i % 96;
            let off = side * 436 + li * 3;
            color_data[off] = c.r();
            color_data[off + 1] = c.g();
            color_data[off + 2] = c.b();
        }
        for side in 1..=2usize {
            let mut off = (side - 1) * 436;
            for pkt in 0..7usize {
                let mut buf = [0u8; 65];
                buf[1] = if pkt < 6 { pkt as u8 } else { 0x86 };
                if pkt == 0 {
                    buf[2] = cmd;
                    buf[3] = 0x02;
                    buf[4] = side as u8;
                    buf[5] = mode_byte;
                    buf[6] = br;
                    buf[7..65].copy_from_slice(&color_data[off..off + 58]);
                    off += 58;
                } else {
                    buf[2..65].copy_from_slice(&color_data[off..off + 63]);
                    off += 63;
                }
                self.transport.write(&buf)?;
            }
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == 0xFF || mode.value == 0xFE {
            return self.device_update_leds();
        }
        if self.sw_mode {
            self.set_control_mode(false)?;
        }
        let mv = mode.value as u8;
        let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        for side in 1..=2 {
            let mut buf = [0u8; 65];
            buf[1] = 0x80;
            buf[2] = if mv == 0x06 { 0x0F } else { 0x0B };
            buf[3] = 0x02;
            buf[4] = side;
            buf[5] = mv;
            buf[6] = if mv == 0x06 { 0x00 } else { 0x08 };
            buf[7] = mode.speed as u8;
            buf[8] = mode.brightness as u8;
            buf[9] = c.r();
            buf[10] = c.g();
            buf[11] = c.b();
            self.transport.write(&buf)?;
        }
        Ok(())
    }
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_usb_hid_udev_ids("CoolerMaster", COOLERMASTER_UDEV_IDS);

    macro_rules! reg_kb_v1 {
        ($name:expr, $pid:expr) => {
            rm.register_hid_detector(
                $name,
                Box::new(|api, devices| {
                    detect_matching_hid(
                        api,
                        devices,
                        HidMatch::ipu(COOLERMASTER_VID, $pid, 1, 0xFF00, 1),
                        |t, info| {
                            CmKeyboardV1Controller::open(t, info, $name)
                                .ok()
                                .map(|c| Box::new(c) as Box<dyn RgbController>)
                        },
                    )
                }),
            );
        };
    }

    macro_rules! reg_kb_v2 {
        ($name:expr, $pid:expr) => {
            rm.register_hid_detector(
                $name,
                Box::new(|api, devices| {
                    detect_matching_hid(
                        api,
                        devices,
                        HidMatch::ipu(COOLERMASTER_VID, $pid, 1, 0xFF00, 1),
                        |t, info| {
                            CmKeyboardV2Controller::open(t, info, $name)
                                .ok()
                                .map(|c| Box::new(c) as Box<dyn RgbController>)
                        },
                    )
                }),
            );
        };
    }

    macro_rules! reg_kb_v3 {
        ($name:expr, $pid:expr, $up:expr, $u:expr) => {
            rm.register_hid_detector(
                $name,
                Box::new(|api, devices| {
                    detect_matching_hid(
                        api,
                        devices,
                        HidMatch::ipu(COOLERMASTER_VID, $pid, 3, $up, $u),
                        |t, info| {
                            CmKeyboardV3Controller::open(t, info, $name)
                                .ok()
                                .map(|c| Box::new(c) as Box<dyn RgbController>)
                        },
                    )
                }),
            );
        };
    }

    reg_kb_v1!("Cooler Master MasterKeys Pro S", COOLERMASTER_KEYBOARD_PRO_S_PID);
    reg_kb_v1!("Cooler Master MasterKeys Pro L", COOLERMASTER_KEYBOARD_PRO_L_PID);
    reg_kb_v1!("Cooler Master MasterKeys Pro L White", COOLERMASTER_KEYBOARD_PRO_L_WHITE_PID);
    reg_kb_v2!("Cooler Master MK850", COOLERMASTER_KEYBOARD_MK850_PID);
    reg_kb_v2!("Cooler Master SK620 White", COOLERMASTER_KEYBOARD_SK620W_PID);
    reg_kb_v2!("Cooler Master SK620 Black", COOLERMASTER_KEYBOARD_SK620B_PID);
    reg_kb_v2!("Cooler Master SK622 White", COOLERMASTER_KEYBOARD_SK622W_PID);
    reg_kb_v2!("Cooler Master SK622 Black", COOLERMASTER_KEYBOARD_SK622B_PID);
    reg_kb_v2!("Cooler Master SK630", COOLERMASTER_KEYBOARD_SK630_PID);
    reg_kb_v2!("Cooler Master SK650", COOLERMASTER_KEYBOARD_SK650_PID);
    reg_kb_v2!("Cooler Master SK652", COOLERMASTER_KEYBOARD_SK652_PID);
    reg_kb_v2!("Cooler Master SK653", COOLERMASTER_KEYBOARD_SK653_PID);
    reg_kb_v3!("Cooler Master MK721", COOLERMASTER_KEYBOARD_MK721_PID, 0xFF00, 2);
    reg_kb_v3!("Cooler Master MK721", COOLERMASTER_KEYBOARD_MK721_DONGLE_PID, 0xFF0A, 1);
    reg_kb_v2!("Cooler Master MK730", COOLERMASTER_KEYBOARD_MK730_PID);
    reg_kb_v2!("Cooler Master MK750", COOLERMASTER_KEYBOARD_MK750_PID);
    reg_kb_v2!("Cooler Master CK530", COOLERMASTER_KEYBOARD_CK530_PID);
    reg_kb_v2!("Cooler Master CK530 V2", COOLERMASTER_KEYBOARD_CK530_V2_PID);
    reg_kb_v2!("Cooler Master CK550 V2", COOLERMASTER_KEYBOARD_CK550_V2_PID);
    reg_kb_v2!("Cooler Master CK550 V1 / CK552", COOLERMASTER_KEYBOARD_CK552_V2_PID);
    reg_kb_v3!("Cooler Master CK721", COOLERMASTER_KEYBOARD_CK721_PID, 0xFF00, 2);
    reg_kb_v3!("Cooler Master CK721", COOLERMASTER_KEYBOARD_CK721_DONGLE_PID, 0xFF0A, 1);
    reg_kb_v3!("Cooler Master CK721 LINE", COOLERMASTER_KEYBOARD_CK721LINE_PID, 0xFF00, 2);
    reg_kb_v3!("Cooler Master CK721 LINE", COOLERMASTER_KEYBOARD_CK721LINE_DONGLE_PID, 0xFF0A, 1);

    rm.register_hid_detector(
        "Cooler Master ARGB",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(COOLERMASTER_VID, COOLERMASTER_ARGB_PID, 0, 0xFF00, 1),
                |t, info| {
                    CmArgbController::open(t, info)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, pid) in &[
        ("Cooler Master ARGB Gen 2 A1", COOLERMASTER_ARGB_GEN2_A1_PID),
        ("Cooler Master ARGB Gen 2 A1 V2", COOLERMASTER_ARGB_GEN2_A1_V2_PID),
        ("Cooler Master ARGB Gen 2 A1 Mini", COOLERMASTER_ARGB_GEN2_A1_MINI_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::ipu(COOLERMASTER_VID, pid, 1, 0xFF01, 1),
                    |t, info| {
                        CmArgbGen2A1Controller::open(t, info, name)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    rm.register_hid_detector(
        "Cooler Master RGB",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(COOLERMASTER_VID, COOLERMASTER_RGB_PID, 1, 0xFF00, 1),
                |t, info| {
                    CmRgbController::open(t, info)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    rm.register_hid_detector(
        "Cooler Master Small ARGB",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(COOLERMASTER_VID, COOLERMASTER_SMALL_ARGB_PID, 0, 0xFF00, 1),
                |t, info| {
                    CmSmallArgbController::open(t, info)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, pid) in &[
        ("Cooler Master MM530", COOLERMASTER_MM530_PID),
        ("Cooler Master MM720", COOLERMASTER_MM720_PID),
        ("Cooler Master MM730", COOLERMASTER_MM730_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::ipu(COOLERMASTER_VID, pid, 1, 0xFF00, 1),
                    |t, info| {
                        CmMmController::open(t, info, name)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    rm.register_hid_detector(
        "Cooler Master MM711",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(COOLERMASTER_VID, COOLERMASTER_MM711_PID, 1, 0xFF00, 1),
                |t, info| {
                    CmMm711Controller::open(t, info)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    rm.register_hid_detector(
        "Cooler Master MM712",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(COOLERMASTER_VID, COOLERMASTER_MM712_PID, 3, 0xFF0A, 2),
                |t, info| {
                    CmMm712Controller::open(t, info)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, pid) in &[
        ("Cooler Master MP750 XL", COOLERMASTER_MP750_XL_PID),
        ("Cooler Master MP750 Large", COOLERMASTER_MP750_L_PID),
        ("Cooler Master MP750 Medium", COOLERMASTER_MP750_MEDIUM_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::pu(COOLERMASTER_VID, pid, 0xFF00, 1),
                    |t, info| {
                        CmMp750Controller::open(t, info)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    for &(name, pid) in &[
        ("Cooler Master Radeon RX 6000 GPU", COOLERMASTER_RADEON_6000_PID),
        ("Cooler Master Radeon RX 6900 GPU", COOLERMASTER_RADEON_6900_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::iface(COOLERMASTER_VID, pid, 1),
                    |t, info| {
                        CmR6000Controller::open(t, info)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    for &(name, pid) in &[
        ("Cooler Master GM27-FQS ARGB Monitor", COOLERMASTER_GM27_FQS_PID),
        ("Cooler Master GM34-CWQ ARGB Monitor", COOLERMASTER_GM34_CWQ_ARGB_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::ipu(COOLERMASTER_VID, pid, 0, 0xFF00, 1),
                    |t, info| {
                        CmMonitorController::open(t, info, name)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    rm.register_hid_detector(
        "Cooler Master GD160 ARGB Gaming Desk",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(COOLERMASTER_VID, COOLERMASTER_GD160_PID, 0, 0xFF00, 1),
                |t, info| {
                    CmGd160Controller::open(t, info, "Cooler Master GD160 ARGB Gaming Desk")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );
}
