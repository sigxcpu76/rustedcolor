use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const KBD_VID: u16 = 0x1209;
const PID_KBD_REFORM: u16 = 0x6D02;
const PID_KBD_POCKET_REFORM: u16 = 0x6D06;
const KBD_INTERFACE: i32 = 0;
const HID_USAGE_PAGE_DESKTOP: u16 = 0x01;
const HID_USAGE_DESKTOP_KEYBOARD: u16 = 0x06;

const KBD_ROWS: usize = 6;
const KBD_COLOR_SIZE: usize = 3;
const KBD_COLS_REFORM: usize = 14;
const KBD_COLS_POCKET_REFORM: usize = 12;

const CMD_PREFIX: &[u8] = b"xXRGB";
const MNT_NA: u32 = 0xFFFF_FFFF;

static MATRIX_KEYS_REFORM: [u32; KBD_ROWS * KBD_COLS_REFORM] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11,     12,     13,
    14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,     26,     27,
    28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39,     40,     41,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53,     54,     MNT_NA,
    56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67,     68,     69,
    70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, MNT_NA, MNT_NA, MNT_NA,
];

static LED_NAMES_REFORM: [&str; KBD_ROWS * KBD_COLS_REFORM] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6,
    KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_POWER,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6,
    KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U,
    KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH,
    KEY_EN_LEFT_CONTROL, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H,
    KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER, KEY_EN_UNUSED,
    KEY_EN_LEFT_SHIFT, KEY_EN_DELETE, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B,
    KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_UP_ARROW, KEY_EN_RIGHT_SHIFT,
    KEY_EN_LEFT_FUNCTION, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_SPACE,
    KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW,
    KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED,
];

static MATRIX_KEYS_POCKET_REFORM: [u32; KBD_ROWS * KBD_COLS_POCKET_REFORM] = [
    0,      1,      2,      3,  4,  5,      6,      7,  8,  9,      10,     11,
    12,     13,     14,     15, 16, 17,     18,     19, 20, 21,     22,     23,
    24,     25,     26,     27, 28, 29,     30,     31, 32, 33,     34,     35,
    36,     37,     38,     39, 40, 41,     42,     43, 44, 45,     46,     47,
    48,     49,     50,     51, 52, 53,     54,     55, 56, 57,     58,     59,
    MNT_NA, MNT_NA, MNT_NA, 63, 64, MNT_NA, MNT_NA, 69, 70, MNT_NA, MNT_NA, MNT_NA,
];

static LED_NAMES_POCKET_REFORM: [&str; KBD_ROWS * KBD_COLS_POCKET_REFORM] = [
    KEY_EN_ESCAPE, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5,
    KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_BACKSPACE,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T,
    KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_SEMICOLON,
    KEY_EN_LEFT_CONTROL, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G,
    KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B,
    KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_UP_ARROW, KEY_EN_RIGHT_ALT,
    KEY_EN_LEFT_FUNCTION, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_BACK_SLASH, KEY_EN_EQUALS, KEY_EN_SPACE,
    KEY_EN_SPACE, KEY_EN_MINUS, KEY_EN_FORWARD_SLASH, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
    KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, "Key: Left Button", "Key: Scroll Mode", KEY_EN_UNUSED,
    KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, "Key: Middle Button", "Key: Right Button", KEY_EN_UNUSED,
];

pub struct MntKeyboardController {
    dev: Box<dyn HidTransport>,
    kbd_cols: usize,
    state: ControllerState,
}

impl MntKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, is_pocket: bool) -> Self {
        let (name, kbd_cols, matrix_keys, led_names): (&str, usize, &[u32], &[&str]) = if is_pocket {
            (
                "MNT Pocket Reform Keyboard",
                KBD_COLS_POCKET_REFORM,
                &MATRIX_KEYS_POCKET_REFORM,
                &LED_NAMES_POCKET_REFORM,
            )
        } else {
            (
                "MNT Reform Keyboard",
                KBD_COLS_REFORM,
                &MATRIX_KEYS_REFORM,
                &LED_NAMES_REFORM,
            )
        };

        let leds_count = (KBD_ROWS * kbd_cols) as u32;
        let zones = vec![Zone {
            name: String::new(),
            zone_type: ZoneType::Matrix,
            leds_min: 0,
            leds_max: 0,
            leds_count,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: KBD_ROWS as u32,
                width: kbd_cols as u32,
                map: matrix_keys.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let leds = led_names
            .iter()
            .map(|&n| Led {
                name: n.to_string(),
                value: 0,
            })
            .collect();

        let modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "MNT Research".to_string(),
            description: name.to_string(),
            location: info.path_str.clone(),
            device_type: DeviceType::Keyboard,
            modes,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();
        state.set_all_leds(RgbColor::WHITE);

        let mut ctrl = Self {
            dev,
            kbd_cols,
            state,
        };
        let _ = ctrl.device_update_leds();
        ctrl
    }

    fn send_color_matrix(&self, color_map: &[u8]) {
        let row_size = self.kbd_cols * KBD_COLOR_SIZE;
        let cmdbuf_size = CMD_PREFIX.len() + 1 + row_size;
        let mut usb_buf = vec![0u8; cmdbuf_size];
        usb_buf[..CMD_PREFIX.len()].copy_from_slice(CMD_PREFIX);
        for row_idx in 0..KBD_ROWS {
            usb_buf[CMD_PREFIX.len()] = row_idx as u8;
            let src_off = row_idx * row_size;
            usb_buf[CMD_PREFIX.len() + 1..].copy_from_slice(&color_map[src_off..src_off + row_size]);
            let _ = self.dev.write(&usb_buf);
        }
    }
}

impl RgbController for MntKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_map = vec![0u8; self.state.colors.len() * KBD_COLOR_SIZE];
        for (i, c) in self.state.colors.iter().enumerate() {
            let offset = i * KBD_COLOR_SIZE;
            color_map[offset + 2] = c.r();
            color_map[offset + 1] = c.g();
            color_map[offset] = c.b();
        }
        self.send_color_matrix(&color_map);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (2 upstream registrations)
// =========================================================================

pub const MNT_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(KBD_VID), Some(PID_KBD_REFORM)),
    (Some(KBD_VID), Some(PID_KBD_POCKET_REFORM)),
];

pub fn mnt_detector(m: HidMatch, is_pocket: bool) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(MntKeyboardController::new(dev, info, is_pocket)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "MNT Reform Keyboard",
        mnt_detector(
            HidMatch::ipu(KBD_VID, PID_KBD_REFORM, KBD_INTERFACE, HID_USAGE_PAGE_DESKTOP, HID_USAGE_DESKTOP_KEYBOARD),
            false,
        ),
    );
    rm.register_hid_detector(
        "MNT Pocket Reform Keyboard",
        mnt_detector(
            HidMatch::ipu(KBD_VID, PID_KBD_POCKET_REFORM, KBD_INTERFACE, HID_USAGE_PAGE_DESKTOP, HID_USAGE_DESKTOP_KEYBOARD),
            true,
        ),
    );
    rm.register_usb_hid_udev_ids("MNTKeyboardController", MNT_UDEV_IDS);
}
