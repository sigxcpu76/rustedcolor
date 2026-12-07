use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const DARKPROJECT_VID: u16 = 0x195D;
const DARKPROJECT_KD3B_V2_PID: u16 = 0x2061;

const DARKPROJECTKEYBOARD_PACKET_SIZE: usize = 256;
const DARKPROJECTKEYBOARD_TKL_KEYCOUNT: usize = 87;
const DARKPROJECTKEYBOARD_MODE_DIRECT: i32 = 0x01;
const DARKPROJECTKEYBOARD_RED_BLUE_BYTE: usize = 5;
const DARKPROJECTKEYBOARD_GREEN_BYTE: usize = 107;

const DP_NA: u32 = 0xFFFF_FFFF;

static PACKET_MAP: [usize; DARKPROJECTKEYBOARD_TKL_KEYCOUNT] = [
    5,  11, 17, 23, 29, 35, 41, 47, 53, 59,
    65, 71, 77, 83, 89, 95, 0,  6,  12, 18,
    24, 30, 36, 42, 48, 54, 60, 66, 72, 78,
    84, 90, 96, 1,  7,  13, 19, 25, 31, 37,
    43, 49, 55, 61, 67, 73, 79, 85, 91, 97,
    2,  8,  14, 20, 26, 32, 38, 44, 50, 56,
    62, 68, 80, 3,  15, 21, 27, 33, 39, 45,
    51, 57, 63, 69, 81, 93, 4,  10, 16, 34,
    52, 58, 64, 76, 88, 94, 100,
];

static MATRIX_MAP: [u32; 6 * 18] = [
    0,  DP_NA, 1,  2,     3,     4,     5,  6,     7,     8,     DP_NA, 9,  10,    11, 12,    13,    14,    15,
    16, 17,    18, 19,    20,    21,    22, 23,    24,    25,    26,    27, 28,    29, DP_NA, 30,    31,    32,
    33, DP_NA, 34, 35,    36,    37,    38, 39,    40,    41,    42,    43, 44,    45, 46,    47,    48,    49,
    50, DP_NA, 51, 52,    53,    54,    55, 56,    57,    58,    59,    60, 61,    DP_NA, 62, DP_NA, DP_NA, DP_NA,
    63, DP_NA, 64, 65,    66,    67,    68, 69,    70,    71,    72,    73, DP_NA, 74, DP_NA, DP_NA, 75,    DP_NA,
    76, 77,    78, DP_NA, DP_NA, DP_NA, 79, DP_NA, DP_NA, DP_NA, 80,    81, DP_NA, 82, 83,    84,    85,    86,
];

static LED_NAMES: [&str; DARKPROJECTKEYBOARD_TKL_KEYCOUNT] = [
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

pub struct DarkProjectKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl DarkProjectKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: DARKPROJECTKEYBOARD_TKL_KEYCOUNT as u32,
            leds_max: DARKPROJECTKEYBOARD_TKL_KEYCOUNT as u32,
            leds_count: DARKPROJECTKEYBOARD_TKL_KEYCOUNT as u32,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 18,
                map: MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let leds = LED_NAMES
            .iter()
            .enumerate()
            .map(|(idx, &n)| Led {
                name: n.to_string(),
                value: idx as u32,
            })
            .collect();

        let modes = vec![Mode {
            name: "Direct".to_string(),
            value: DARKPROJECTKEYBOARD_MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Dark Project".to_string(),
            description: "Dark Project Keyboard Device".to_string(),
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

    fn set_leds_direct(&self, colors: &[rustedcolor_core::RgbColor]) {
        let mut rg_buffer = [0u8; DARKPROJECTKEYBOARD_PACKET_SIZE];
        let mut ba_buffer = [0u8; DARKPROJECTKEYBOARD_PACKET_SIZE];
        rg_buffer[0..5].copy_from_slice(&[0x08, 0x07, 0x00, 0x00, 0x00]);
        ba_buffer[0..5].copy_from_slice(&[0x08, 0x07, 0x00, 0x01, 0x00]);

        for (i, &key) in colors.iter().enumerate() {
            if i < PACKET_MAP.len() {
                let offset = PACKET_MAP[i];
                rg_buffer[DARKPROJECTKEYBOARD_RED_BLUE_BYTE + offset] = key.r();
                rg_buffer[DARKPROJECTKEYBOARD_GREEN_BYTE + offset] = key.g();
                ba_buffer[DARKPROJECTKEYBOARD_RED_BLUE_BYTE + offset] = key.b();
            }
        }

        let _ = self.dev.write(&rg_buffer);
        let _ = self.dev.write(&ba_buffer);
    }
}

impl RgbController for DarkProjectKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        self.set_leds_direct(&self.state.colors);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const DARK_PROJECT_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(DARKPROJECT_VID), Some(DARKPROJECT_KD3B_V2_PID))];

pub fn dark_project_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(DarkProjectKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] =
    &[HidMatch::ipu(DARKPROJECT_VID, DARKPROJECT_KD3B_V2_PID, 2, 0xFFC2, 4)];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Dark Project KD3B V2",
        dark_project_detector(DETECTOR_MATCHES[0], "Dark Project KD3B V2"),
    );
    rm.register_usb_hid_udev_ids("DarkProjectKeyboardController", DARK_PROJECT_UDEV_IDS);
}
