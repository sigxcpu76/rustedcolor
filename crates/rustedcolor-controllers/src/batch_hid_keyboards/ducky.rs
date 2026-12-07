use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const DUCKY_VID: u16 = 0x04D9;
const DUCKY_SHINE_7_ONE_2_RGB_PID: u16 = 0x0348;
const DUCKY_ONE_2_RGB_TKL_PID: u16 = 0x0356;

const DUCKY_NA: u32 = 0xFFFF_FFFF;

static DUCKY_MATRIX_FULL: [u32; 6 * 23] = [
    0, DUCKY_NA, 12, 18,       24,       30,       DUCKY_NA, 42, 48,       54,       60,       DUCKY_NA, 66, 72, 78, 84, 90, 96,  102, 108, 114,      120, 126,
    1, 7,        13, 19,       25,       31,       37,       43, 49,       55,       61,       DUCKY_NA, 67, 73, 85, DUCKY_NA, 91, 97, 103, 109, 115, 121, 127,
    2, DUCKY_NA, 8,  14,       20,       26,       DUCKY_NA, 32, 38,       44,       50,       56,       62, 68, 74, 86, 92, 98,  104, 110, 116,      122, 128,
    3, DUCKY_NA, 9,  15,       21,       27,       DUCKY_NA, 33, 39,       45,       51,       57,       63, 69, 75, 87, DUCKY_NA, DUCKY_NA, DUCKY_NA, 111, 117, 123, DUCKY_NA,
    4, 10,       16, 22,       28,       34,       DUCKY_NA, 40, DUCKY_NA, 46,       52,       58,       64, 70, 82, DUCKY_NA, DUCKY_NA, 100, DUCKY_NA, 112, 118, 124, 131,
    5, 11,       17, DUCKY_NA, DUCKY_NA, DUCKY_NA, DUCKY_NA, 41, DUCKY_NA, DUCKY_NA, DUCKY_NA, DUCKY_NA, 65, 77, 83, 89, 95, 101, 107, 113, DUCKY_NA, 125, DUCKY_NA,
];

static DUCKY_MATRIX_TKL: [u32; 6 * 19] = [
    0, DUCKY_NA, 12, 18,       24,       30,       DUCKY_NA, 42, 48,       54,       60,       DUCKY_NA, 66, 72, 78, 84, 90, 96,  102,
    1, 7,        13, 19,       25,       31,       37,       43, 49,       55,       61,       DUCKY_NA, 67, 73, 85, DUCKY_NA, 91, 97, 103,
    2, DUCKY_NA, 8,  14,       20,       26,       DUCKY_NA, 32, 38,       44,       50,       56,       62, 68, 74, 86, 92, 98,  104,
    3, DUCKY_NA, 9,  15,       21,       27,       DUCKY_NA, 33, 39,       45,       51,       57,       63, 69, 75, 87, DUCKY_NA, DUCKY_NA, DUCKY_NA,
    4, 10,       16, 22,       28,       34,       DUCKY_NA, 40, DUCKY_NA, 46,       52,       58,       64, 70, 82, DUCKY_NA, DUCKY_NA, 100, DUCKY_NA,
    5, 11,       17, DUCKY_NA, DUCKY_NA, DUCKY_NA, DUCKY_NA, 41, DUCKY_NA, DUCKY_NA, DUCKY_NA, DUCKY_NA, 65, 77, 83, 89, 95, 101, 107,
];

static DUCKY_LED_NAMES: [&str; 132] = [
    KEY_EN_ESCAPE, KEY_EN_BACK_TICK, KEY_EN_TAB, KEY_EN_CAPS_LOCK, KEY_EN_LEFT_SHIFT, KEY_EN_LEFT_CONTROL,
    KEY_EN_UNUSED, KEY_EN_1, KEY_EN_Q, KEY_EN_A, KEY_EN_ISO_BACK_SLASH, KEY_EN_LEFT_WINDOWS,
    KEY_EN_F1, KEY_EN_2, KEY_EN_W, KEY_EN_S, KEY_EN_Z, KEY_EN_LEFT_ALT,
    KEY_EN_F2, KEY_EN_3, KEY_EN_E, KEY_EN_D, KEY_EN_X, KEY_EN_UNUSED,
    KEY_EN_F3, KEY_EN_4, KEY_EN_R, KEY_EN_F, KEY_EN_C, KEY_EN_UNUSED,
    KEY_EN_F4, KEY_EN_5, KEY_EN_T, KEY_EN_G, KEY_EN_V, KEY_EN_UNUSED,
    KEY_EN_UNUSED, KEY_EN_6, KEY_EN_Y, KEY_EN_H, KEY_EN_B, KEY_EN_SPACE,
    KEY_EN_F5, KEY_EN_7, KEY_EN_U, KEY_EN_J, KEY_EN_N, KEY_EN_UNUSED,
    KEY_EN_F6, KEY_EN_8, KEY_EN_I, KEY_EN_K, KEY_EN_M, KEY_EN_UNUSED,
    KEY_EN_F7, KEY_EN_9, KEY_EN_O, KEY_EN_L, KEY_EN_COMMA, KEY_EN_UNUSED,
    KEY_EN_F8, KEY_EN_0, KEY_EN_P, KEY_EN_SEMICOLON, KEY_EN_PERIOD, KEY_EN_RIGHT_ALT,
    KEY_EN_F9, KEY_EN_MINUS, KEY_EN_LEFT_BRACKET, KEY_EN_QUOTE, KEY_EN_FORWARD_SLASH, KEY_EN_UNUSED,
    KEY_EN_F10, KEY_EN_EQUALS, KEY_EN_RIGHT_BRACKET, KEY_EN_POUND, KEY_EN_UNUSED, KEY_EN_RIGHT_WINDOWS,
    KEY_EN_F11, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_RIGHT_SHIFT, KEY_EN_RIGHT_FUNCTION,
    KEY_EN_F12, KEY_EN_BACKSPACE, KEY_EN_ANSI_BACK_SLASH, KEY_EN_ANSI_ENTER, KEY_EN_UNUSED, KEY_EN_RIGHT_CONTROL,
    KEY_EN_PRINT_SCREEN, KEY_EN_INSERT, KEY_EN_DELETE, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_LEFT_ARROW,
    KEY_EN_SCROLL_LOCK, KEY_EN_HOME, KEY_EN_END, KEY_EN_UNUSED, KEY_EN_UP_ARROW, KEY_EN_DOWN_ARROW,
    KEY_EN_PAUSE_BREAK, KEY_EN_PAGE_UP, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_RIGHT_ARROW,
    "Key: Calculator", KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_0,
    KEY_EN_MEDIA_MUTE, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_2, KEY_EN_UNUSED,
    KEY_EN_MEDIA_VOLUME_DOWN, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_PERIOD,
    KEY_EN_MEDIA_VOLUME_UP, KEY_EN_NUMPAD_MINUS, KEY_EN_NUMPAD_PLUS, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_NUMPAD_ENTER,
];

pub struct DuckyKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl DuckyKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mut init_buf = [0u8; 65];
        init_buf[0x01] = 0x41;
        init_buf[0x02] = 0x01;
        let _ = dev.write(&init_buf);

        let (zone_size, matrix_width, map): (u32, u32, &[u32]) =
            if info.product_id == DUCKY_ONE_2_RGB_TKL_PID {
                (108, 19, &DUCKY_MATRIX_TKL)
            } else {
                (132, 23, &DUCKY_MATRIX_FULL)
            };

        let leds: Vec<Led> = DUCKY_LED_NAMES
            .iter()
            .take(zone_size as usize)
            .map(|&n| Led {
                name: n.to_string(),
                value: 0,
            })
            .collect();

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: zone_size,
            leds_max: zone_size,
            leds_count: zone_size,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: matrix_width,
                map: map.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Ducky".to_string(),
            description: "Ducky Keyboard Device".to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            modes,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        Self { dev, state }
    }

    fn send_colors(&self, data: &[u8]) {
        let mut init_pkt = [0u8; 65];
        init_pkt[0x01] = 0x56;
        init_pkt[0x02] = 0x81;
        init_pkt[0x05] = 0x01;
        init_pkt[0x09] = 0x08;
        init_pkt[0x0D] = 0xAA;
        init_pkt[0x0E] = 0xAA;
        init_pkt[0x0F] = 0xAA;
        init_pkt[0x10] = 0xAA;
        let _ = self.dev.write(&init_pkt);

        let mut offset = 0usize;
        for packet_id in 0..8u8 {
            let mut usb_buf = [0u8; 65];
            usb_buf[0x01] = 0x56;
            usb_buf[0x02] = 0x83;
            usb_buf[0x03] = packet_id;
            let remaining = data.len().saturating_sub(offset);
            let sent = if packet_id == 0 {
                usb_buf[0x05] = 0x01;
                usb_buf[0x09] = 0x80;
                usb_buf[0x0A] = 0x01;
                usb_buf[0x0C] = 0xC1;
                usb_buf[0x11] = 0xFF;
                usb_buf[0x12] = 0xFF;
                usb_buf[0x13] = 0xFF;
                usb_buf[0x14] = 0xFF;
                let n = remaining.min(65 - 0x19);
                usb_buf[0x19..0x19 + n].copy_from_slice(&data[offset..offset + n]);
                n
            } else {
                let n = remaining.min(65 - 0x05);
                usb_buf[0x05..0x05 + n].copy_from_slice(&data[offset..offset + n]);
                n
            };
            offset += sent;
            let _ = self.dev.write(&usb_buf);
        }

        let mut term = [0u8; 65];
        term[0x01] = 0x51;
        term[0x02] = 0x28;
        term[0x05] = 0xFF;
        let _ = self.dev.write(&term);
    }
}

impl RgbController for DuckyKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = [0u8; 155 * 3];
        for (i, c) in self.state.colors.iter().enumerate() {
            if i * 3 + 2 < color_data.len() {
                color_data[i * 3] = c.r();
                color_data[i * 3 + 1] = c.g();
                color_data[i * 3 + 2] = c.b();
            }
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

pub const DUCKY_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(DUCKY_VID), Some(DUCKY_SHINE_7_ONE_2_RGB_PID)),
    (Some(DUCKY_VID), Some(DUCKY_ONE_2_RGB_TKL_PID)),
];

pub fn ducky_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(DuckyKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Ducky Shine 7/Ducky One 2 RGB",
        ducky_detector(HidMatch::iface(DUCKY_VID, DUCKY_SHINE_7_ONE_2_RGB_PID, 1), "Ducky Shine 7/Ducky One 2 RGB"),
    );
    rm.register_hid_detector(
        "Ducky One 2 RGB TKL",
        ducky_detector(HidMatch::iface(DUCKY_VID, DUCKY_ONE_2_RGB_TKL_PID, 1), "Ducky One 2 RGB TKL"),
    );
    rm.register_usb_hid_udev_ids("DuckyKeyboardController", DUCKY_UDEV_IDS);
}
