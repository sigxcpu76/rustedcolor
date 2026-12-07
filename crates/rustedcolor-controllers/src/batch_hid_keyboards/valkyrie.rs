use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const VALKYRIE_VID: u16 = 0x05AC;
const VALKYRIE_99_PRO_PID: u16 = 0x024F;
const VALKYRIE_99_NORMAL_PID: u16 = 0x024F;

const VALKYRIE_NA: u32 = 0xFFFF_FFFF;

static PRO_MATRIX_MAP: [u32; 6 * 22] = [
    0,  VALKYRIE_NA, 1,  2,           3,           4,           VALKYRIE_NA, 5,  6,           7,           8,           VALKYRIE_NA, 9,  10, 11, 12, VALKYRIE_NA, 13,          VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA,
    14, 15,          16, 17,          18,          19,          20,          21, 22,          23,          24,          25,          26, 27, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, 28, 29, 30, 31, 32,
    33, VALKYRIE_NA, 34, 35,          36,          37,          38,          39, 40,          41,          42,          43,          44, 45, 46, VALKYRIE_NA, VALKYRIE_NA, 47, 48, 49, 50, 51,
    52, VALKYRIE_NA, VALKYRIE_NA, 53, 54,          55,          56,          57, 58,          59,          60,          61,          62, VALKYRIE_NA, 63, 64, VALKYRIE_NA, 65, 66, 67, 68, VALKYRIE_NA,
    69, VALKYRIE_NA, VALKYRIE_NA, 70, 71,          72,          73,          74, 75,          76,          77,          78,          79, 80, VALKYRIE_NA, VALKYRIE_NA, 81, VALKYRIE_NA, 82, 83, 84, 85,
    86, 87,          88, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, 89, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, 90, 91, 92, 93, 94, 95, VALKYRIE_NA, 96, 97, VALKYRIE_NA,
];

static NORMAL_MATRIX_MAP: [u32; 6 * 22] = [
    0,  VALKYRIE_NA, 1,  2,           3,           4,           VALKYRIE_NA, 5,  6,           7,           8,           VALKYRIE_NA, 9,  10, 11, 12, VALKYRIE_NA, 13, 14, 15, 16, 17,
    18, 19,          20, 21,          22,          23,          24,          25, 26,          27,          28,          29,          30, 31, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, 32, 33, 34, 35, 36,
    37, VALKYRIE_NA, 38, 39,          40,          41,          42,          43, 44,          45,          46,          47,          48, 49, 50, VALKYRIE_NA, VALKYRIE_NA, 51, 52, 53, 54, 55,
    56, VALKYRIE_NA, VALKYRIE_NA, 57, 58,          59,          60,          61, 62,          63,          64,          65,          66, VALKYRIE_NA, 67, 68, VALKYRIE_NA, 69, 70, 71, 72, VALKYRIE_NA,
    73, VALKYRIE_NA, VALKYRIE_NA, 74, 75,          76,          77,          78, 79,          80,          81,          82,          83, 84, VALKYRIE_NA, VALKYRIE_NA, 85, VALKYRIE_NA, 86, 87, 88, 89,
    90, 91,          92, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, 93, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, VALKYRIE_NA, 94, 95, 96, 97, 98, 99, VALKYRIE_NA, 100, 101, VALKYRIE_NA,
];

static PRO_LED_NAMES: [&str; 98] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_DELETE,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_PLUS, KEY_EN_BACKSPACE,
    KEY_EN_INSERT, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_BACK_SLASH, KEY_EN_PAGE_UP,
    KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER, KEY_EN_PAGE_DOWN,
    KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW,
    KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

static NORMAL_LED_NAMES: [&str; 102] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_DELETE,
    KEY_EN_PRINT_SCREEN, KEY_EN_PAUSE_BREAK, KEY_EN_HOME, KEY_EN_END,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_PLUS, KEY_EN_BACKSPACE,
    KEY_EN_INSERT, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_BACK_SLASH, KEY_EN_PAGE_UP,
    KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER, KEY_EN_PAGE_DOWN,
    KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW,
    KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

static KEY_CODE_99: [u8; 98] = [
    0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0A,0x0B,0x0C,0x0D,0x77,
    0x13,0x14,0x15,0x16,0x17,0x18,0x19,0x1A,0x1B,0x1C,0x1D,0x1E,0x1F,0x67,
    0x74,0x20,0x21,0x22,0x7A,0x25,0x26,0x27,0x28,0x29,0x2A,0x2B,0x2C,0x2D,
    0x2E,0x2F,0x30,0x31,0x43,0x76,0x32,0x33,0x34,0x7B,0x37,0x38,0x39,0x3A,
    0x3B,0x3C,0x3D,0x3E,0x3F,0x40,0x41,0x42,0x55,0x79,0x44,0x45,0x46,0x49,
    0x4A,0x4B,0x4C,0x4D,0x4E,0x4F,0x50,0x51,0x52,0x53,0x54,0x65,0x56,0x57,
    0x58,0x6A,0x5B,0x5C,0x5D,0x5E,0x5F,0x60,0x62,0x63,0x64,0x66,0x68,0x69,
];

static KEY_CODE_103: [u8; 102] = [
    0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0A,0x0B,0x0C,0x0D,0x77,0x70,0x73,
    0x75,0x78,0x13,0x14,0x15,0x16,0x17,0x18,0x19,0x1A,0x1B,0x1C,0x1D,0x1E,0x1F,0x67,
    0x74,0x20,0x21,0x22,0x7A,0x25,0x26,0x27,0x28,0x29,0x2A,0x2B,0x2C,0x2D,0x2E,0x2F,
    0x30,0x31,0x43,0x76,0x32,0x33,0x34,0x7B,0x37,0x38,0x39,0x3A,0x3B,0x3C,0x3D,0x3E,
    0x3F,0x40,0x41,0x42,0x55,0x79,0x44,0x45,0x46,0x49,0x4A,0x4B,0x4C,0x4D,0x4E,0x4F,
    0x50,0x51,0x52,0x53,0x54,0x65,0x56,0x57,0x58,0x6A,0x5B,0x5C,0x5D,0x5E,0x5F,0x60,
    0x62,0x63,0x64,0x66,0x68,0x69,
];

pub struct ValkyrieKeyboardController {
    dev: Box<dyn HidTransport>,
    interface_num: i32,
    state: ControllerState,
}

impl ValkyrieKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let is_pro = info.interface_number == 3;
        let (zone_size, matrix_map, led_names): (u32, &[u32], &[&str]) = if is_pro {
            (98, &PRO_MATRIX_MAP, &PRO_LED_NAMES)
        } else {
            (102, &NORMAL_MATRIX_MAP, &NORMAL_LED_NAMES)
        };

        let zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: zone_size,
            leds_max: zone_size,
            leds_count: zone_size,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 22,
                map: matrix_map.to_vec(),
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
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Valkyrie".to_string(),
            description: "Valkyrie Keyboard Device".to_string(),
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
            interface_num: info.interface_number,
            state,
        }
    }

    fn send_initialize_color_packet(&self) {
        let mut usb_write_buf = [0u8; 65];
        let mut usb_read_buf = [0u8; 65];
        usb_write_buf[1] = 0x04;
        usb_write_buf[2] = 0x20;
        usb_write_buf[9] = 0x08;
        let _ = self.dev.send_feature_report(&usb_write_buf);
        let _ = self.dev.get_feature_report(&mut usb_read_buf);
    }

    fn send_terminate_color_packet(&self) {
        let mut usb_write_buf = [0u8; 65];
        let mut usb_read_buf = [0u8; 65];
        let _ = self.dev.send_feature_report(&usb_write_buf);
        usb_write_buf[1] = 0x04;
        usb_write_buf[2] = 0x02;
        let _ = self.dev.send_feature_report(&usb_write_buf);
        let _ = self.dev.get_feature_report(&mut usb_read_buf);
    }

    fn send_colors(&self, color_data: &[u8]) {
        let (key_codes, led_num): (&[u8], usize) = if self.interface_num == 3 {
            (&KEY_CODE_99, 98)
        } else {
            (&KEY_CODE_103, 102)
        };

        let mut packed = vec![0u8; led_num * 4];
        for i in 0..led_num {
            packed[i * 4] = key_codes[i];
            packed[i * 4 + 1] = color_data[i * 3];
            packed[i * 4 + 2] = color_data[i * 3 + 1];
            packed[i * 4 + 3] = color_data[i * 3 + 2];
        }

        self.send_initialize_color_packet();

        for i in 0..=6usize {
            let usb_data_num = if i == 6 { led_num - 16 * 6 } else { 16 };
            let mut send_usb_buf = [0u8; 65];
            for index in 0..usb_data_num {
                let src = i * 64 + index * 4;
                send_usb_buf[index * 4 + 1..index * 4 + 5].copy_from_slice(&packed[src..src + 4]);
            }
            let _ = self.dev.send_feature_report(&send_usb_buf);
        }

        self.send_terminate_color_packet();
    }
}

impl RgbController for ValkyrieKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = vec![0u8; self.state.colors.len() * 3];
        for (i, &c) in self.state.colors.iter().enumerate() {
            color_data[i * 3] = c.r();
            color_data[i * 3 + 1] = c.g();
            color_data[i * 3 + 2] = c.b();
        }
        self.send_colors(&color_data);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (2 upstream registrations)
// =========================================================================

pub const VALKYRIE_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(VALKYRIE_VID), Some(VALKYRIE_99_PRO_PID)),
    (Some(VALKYRIE_VID), Some(VALKYRIE_99_NORMAL_PID)),
];

pub fn valkyrie_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(ValkyrieKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] = &[
    HidMatch::ipu(VALKYRIE_VID, VALKYRIE_99_PRO_PID, 3, 0xFF13, 0x0001),
    HidMatch::ipu(VALKYRIE_VID, VALKYRIE_99_NORMAL_PID, 2, 0xFF13, 0x0001),
];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Valkyrie VK99 Pro",
        valkyrie_detector(DETECTOR_MATCHES[0], "Valkyrie VK99 Pro"),
    );
    rm.register_hid_detector(
        "Valkyrie VK99",
        valkyrie_detector(DETECTOR_MATCHES[1], "Valkyrie VK99"),
    );
    rm.register_usb_hid_udev_ids("ValkyrieKeyboardController", VALKYRIE_UDEV_IDS);
}
