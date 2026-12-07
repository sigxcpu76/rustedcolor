use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const ANNEPRO2_VID: u16 = 0x04D9;
const ANNEPRO2_VID_2: u16 = 0x3311;
const ANNEPRO2_PID1: u16 = 0x8008;
const ANNEPRO2_PID2: u16 = 0x8009;
const ANNEPRO2_PID3: u16 = 0xA292;
const ANNEPRO2_PID4: u16 = 0xA293;
const ANNEPRO2_PID5: u16 = 0xA297;

const LED_REAL_COUNT: usize = 5 * 14;
const LED_COUNT: usize = LED_REAL_COUNT - 9;
const ANNE_NA: u32 = 0xFFFF_FFFF;

static ANNE_MATRIX_MAP: [u32; 5 * 14] = [
    0,  1,       2,  3,  4,       5,       6,  7,       8,       9,  10, 11, 12, 13,
    14, 15,      16, 17, 18,      19,      20, 21,      22,      23, 24, 25, 26, 27,
    28, 29,      30, 31, 32,      33,      34, 35,      36,      37, 38, 39, 40, ANNE_NA,
    41, ANNE_NA, 42, 43, 44,      45,      46, 47,      48,      49, 50, 51, 52, ANNE_NA,
    53, ANNE_NA, 54, 55, ANNE_NA, ANNE_NA, 56, ANNE_NA, ANNE_NA, 57, 58, 59, 60, ANNE_NA,
];

static ANNE_LED_NAMES: [(&str, u32); LED_COUNT] = [
    (KEY_EN_ESCAPE, 0), (KEY_EN_1, 1), (KEY_EN_2, 2), (KEY_EN_3, 3), (KEY_EN_4, 4),
    (KEY_EN_5, 5), (KEY_EN_6, 6), (KEY_EN_7, 7), (KEY_EN_8, 8), (KEY_EN_9, 9),
    (KEY_EN_0, 10), (KEY_EN_MINUS, 11), (KEY_EN_EQUALS, 12), (KEY_EN_BACKSPACE, 13),
    (KEY_EN_TAB, 14), (KEY_EN_Q, 15), (KEY_EN_W, 16), (KEY_EN_E, 17), (KEY_EN_R, 18),
    (KEY_EN_T, 19), (KEY_EN_Y, 20), (KEY_EN_U, 21), (KEY_EN_I, 22), (KEY_EN_O, 23),
    (KEY_EN_P, 24), (KEY_EN_LEFT_BRACKET, 25), (KEY_EN_RIGHT_BRACKET, 26),
    (KEY_EN_ANSI_BACK_SLASH, 27), (KEY_EN_CAPS_LOCK, 28), (KEY_EN_A, 29), (KEY_EN_S, 30),
    (KEY_EN_D, 31), (KEY_EN_F, 32), (KEY_EN_G, 33), (KEY_EN_H, 34), (KEY_EN_J, 35),
    (KEY_EN_K, 36), (KEY_EN_L, 37), (KEY_EN_SEMICOLON, 38), (KEY_EN_QUOTE, 39),
    (KEY_EN_ANSI_ENTER, 40), (KEY_EN_LEFT_SHIFT, 41), (KEY_EN_Z, 42), (KEY_EN_X, 43),
    (KEY_EN_C, 44), (KEY_EN_V, 45), (KEY_EN_B, 46), (KEY_EN_N, 47), (KEY_EN_M, 48),
    (KEY_EN_COMMA, 49), (KEY_EN_PERIOD, 50), (KEY_EN_FORWARD_SLASH, 51),
    (KEY_EN_RIGHT_SHIFT, 52), (KEY_EN_LEFT_CONTROL, 53), (KEY_EN_LEFT_WINDOWS, 54),
    (KEY_EN_LEFT_ALT, 55), (KEY_EN_SPACE, 56), (KEY_EN_RIGHT_ALT, 57),
    (KEY_EN_RIGHT_FUNCTION, 58), (KEY_EN_MENU, 59), (KEY_EN_RIGHT_CONTROL, 60),
];

pub struct AnnePro2Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AnnePro2Controller {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: LED_COUNT as u32,
            leds_max: LED_COUNT as u32,
            leds_count: LED_COUNT as u32,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 5,
                width: 14,
                map: ANNE_MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let leds = ANNE_LED_NAMES
            .iter()
            .map(|&(name, idx)| Led {
                name: name.to_string(),
                value: idx,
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
            name: "Anne Pro 2".to_string(),
            vendor: "Obinslab".to_string(),
            description: "Obinslab Anne Pro 2 Device".to_string(),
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

    fn send_direct(&self, frame_data: &[u8]) {
        const SERVICE_DATA: [u8; 4] = [0, 123, 16, 65];
        const STATIC_MSG: [u8; 3] = [0, 0, 125];
        const CMD_INFO: [u8; 3] = [32, 3, 255];
        const REAL_CMD_INFO_LEN: usize = 4;
        const MAX_HID_LEN: usize = 64;
        const MAX_CMD_LEN: usize = MAX_HID_LEN - 4 - 2 - 3;
        const MAX_MSG_LEN: usize = MAX_CMD_LEN - REAL_CMD_INFO_LEN;

        let frame_count = frame_data.len();
        let messages_to_send = frame_count / MAX_MSG_LEN + 1;
        let val_1 = frame_count % MAX_MSG_LEN;
        let val_2 = if val_1 == 0 { MAX_MSG_LEN } else { val_1 };

        let mut hid_command = [0u8; MAX_HID_LEN];
        let mut led_data = 0usize;

        for p in 0..messages_to_send {
            let e = ((messages_to_send << 4) + p) as u8;
            let a = (if p == messages_to_send - 1 {
                val_2 + REAL_CMD_INFO_LEN
            } else {
                MAX_MSG_LEN + REAL_CMD_INFO_LEN
            }) as u8;

            hid_command[0..4].copy_from_slice(&SERVICE_DATA);
            hid_command[4] = e;
            hid_command[5] = a;
            hid_command[6..9].copy_from_slice(&STATIC_MSG);
            hid_command[9..12].copy_from_slice(&CMD_INFO);
            hid_command[12] = 2;

            for i in 0..MAX_MSG_LEN {
                hid_command[13 + i] = *frame_data.get(led_data).unwrap_or(&0);
                led_data += 1;
            }

            let _ = self.dev.write(&hid_command);
        }
    }
}

impl RgbController for AnnePro2Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut frame_buf = [0u8; LED_REAL_COUNT * 3];
        let mut led_real_idx = 0usize;
        for led_idx in 0..self.state.leds.len() {
            let c = self.state.colors[led_idx];
            if led_real_idx * 3 + 2 < frame_buf.len() {
                frame_buf[led_real_idx * 3] = c.r();
                frame_buf[led_real_idx * 3 + 1] = c.g();
                frame_buf[led_real_idx * 3 + 2] = c.b();
            }
            if led_idx == 40 || led_idx == 41 || led_idx == 52 || led_idx == 53 || led_idx == 60 {
                led_real_idx += 1;
            } else if led_idx == 55 || led_idx == 56 {
                led_real_idx += 2;
            }
            led_real_idx += 1;
        }
        self.send_direct(&frame_buf);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (5 upstream registrations)
// =========================================================================

pub const ANNEPRO2_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ANNEPRO2_VID), Some(ANNEPRO2_PID1)),
    (Some(ANNEPRO2_VID), Some(ANNEPRO2_PID2)),
    (Some(ANNEPRO2_VID), Some(ANNEPRO2_PID3)),
    (Some(ANNEPRO2_VID), Some(ANNEPRO2_PID4)),
    (Some(ANNEPRO2_VID_2), Some(ANNEPRO2_PID5)),
];

pub fn anne_pro2_detector(m: HidMatch) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(AnnePro2Controller::new(dev, info)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Anne Pro 2",
        anne_pro2_detector(HidMatch::iface(ANNEPRO2_VID, ANNEPRO2_PID1, 1)),
    );
    rm.register_hid_detector(
        "Anne Pro 2",
        anne_pro2_detector(HidMatch::iface(ANNEPRO2_VID, ANNEPRO2_PID2, 1)),
    );
    rm.register_hid_detector(
        "Anne Pro 2",
        anne_pro2_detector(HidMatch::iface(ANNEPRO2_VID, ANNEPRO2_PID3, 1)),
    );
    rm.register_hid_detector(
        "Anne Pro 2",
        anne_pro2_detector(HidMatch::iface(ANNEPRO2_VID, ANNEPRO2_PID4, 1)),
    );
    rm.register_hid_detector(
        "Anne Pro 2 C15",
        anne_pro2_detector(HidMatch::iface(ANNEPRO2_VID_2, ANNEPRO2_PID5, 1)),
    );
    rm.register_usb_hid_udev_ids("AnnePro2Controller", ANNEPRO2_UDEV_IDS);
}
