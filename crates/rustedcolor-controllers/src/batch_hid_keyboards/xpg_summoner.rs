use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const XPG_VID: u16 = 0x125F;
const XPG_SUMMONER_PID: u16 = 0x9418;
const XPG_SUMMONER_MODE_DIRECT: i32 = 0x01;
const XPG_NA: u32 = 0xFFFF_FFFF;
const LED_REAL_COUNT: usize = 6 * 21;
const LED_COUNT: usize = LED_REAL_COUNT - 22;

static ORDERED_MATRIX: [u32; 6 * 21] = [
    0,  XPG_NA, 1,  2,      3,      4,      5,  6,      7,      8,      9,  10, 11, 12,     13, 14,     15,     XPG_NA, XPG_NA, XPG_NA, XPG_NA,
    16, 17,     18, 19,     20,     21,     22, 23,     24,     25,     26, 27, 28, 29,     30, 31,     32,     33,     34,     35,     36,
    37, 38,     39, 40,     41,     42,     43, 44,     45,     46,     47, 48, 49, 50,     51, 52,     53,     54,     55,     56,     57,
    58, 59,     60, 61,     62,     63,     64, 65,     66,     67,     68, 69, XPG_NA, 70, XPG_NA, XPG_NA, XPG_NA, 71, 72,     73,     XPG_NA,
    74, XPG_NA, 75, 76,     77,     78,     79, 80,     81,     82,     83, 84, 85, XPG_NA, XPG_NA, 86, XPG_NA, 87,     88,     89,     90,
    91, 92,     93, XPG_NA, XPG_NA, XPG_NA, 94, XPG_NA, XPG_NA, XPG_NA, 95, 96, 97, 98,     99, 100,    101,    102,    XPG_NA, 103,    XPG_NA,
];

static MATRIX_MAP: [[u32; 21]; 6] = [
    [11, XPG_NA, 22, 30, 25, 27, 7, 51, 57, 62, 86, 87, 83, 85, 79, 72, 0, XPG_NA, XPG_NA, XPG_NA, XPG_NA],
    [14, 15, 23, 31, 39, 38, 46, 47, 55, 63, 71, 70, 54, 81, 102, 118, 110, 92, 100, 108, 109],
    [9, 8, 16, 24, 32, 33, 41, 40, 48, 56, 64, 65, 49, 82, 94, 119, 111, 88, 96, 104, 112],
    [17, 10, 18, 26, 34, 35, 43, 42, 50, 58, 66, 67, XPG_NA, 84, XPG_NA, XPG_NA, XPG_NA, 89, 97, 105, XPG_NA],
    [121, XPG_NA, 12, 20, 28, 36, 37, 45, 44, 52, 60, 69, 122, XPG_NA, XPG_NA, 115, XPG_NA, 90, 98, 106, 114],
    [6, 124, 75, XPG_NA, XPG_NA, XPG_NA, 91, XPG_NA, XPG_NA, XPG_NA, 77, 125, 61, 4, 117, 93, 101, 99, XPG_NA, 107, XPG_NA],
];

static LED_NAMES: [&str; LED_COUNT] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7,
    KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN,
    KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3,
    KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS,
    KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP,
    KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I,
    KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH,
    KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8,
    KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS, KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D,
    KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE,
    KEY_EN_ISO_ENTER, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_LEFT_SHIFT,
    KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA,
    KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1,
    KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER, KEY_EN_LEFT_CONTROL,
    KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW,
    KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

pub struct XPGSummonerController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl XPGSummonerController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mut init_buf = [0u8; 265];
        init_buf[0] = 0x07;
        init_buf[1] = 0xEA;
        let _ = dev.write(&init_buf);

        let zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: LED_COUNT as u32,
            leds_max: LED_COUNT as u32,
            leds_count: LED_COUNT as u32,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 21,
                map: ORDERED_MATRIX.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut leds = Vec::with_capacity(LED_COUNT);
        let mut linear_idx = 0usize;
        for row in &MATRIX_MAP {
            for &led_id in row {
                if led_id == XPG_NA {
                    continue;
                }
                leds.push(Led {
                    name: LED_NAMES[linear_idx].to_string(),
                    value: led_id,
                });
                linear_idx += 1;
            }
        }

        let modes = vec![Mode {
            name: "Direct".to_string(),
            value: XPG_SUMMONER_MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "XPG".to_string(),
            description: "XPG Summoner Keyboard Device".to_string(),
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

    fn send_color_data_packet(&self, packet_id: u8, color_data: &[u8]) {
        let mut packet = [0u8; 265];
        packet[0] = 0x07;
        packet[1] = 0xA3;
        packet[2] = 0x08;
        packet[3] = 0x00;
        packet[4] = packet_id;
        packet[5] = 0x00;
        let copy_size = color_data.len().min(256);
        packet[6..6 + copy_size].copy_from_slice(&color_data[..copy_size]);
        let _ = self.dev.write(&packet);
    }

    fn send_colors(&self, color_data: &[u8]) {
        const TOTAL_BYTES: usize = 126 * 4;
        const BLOCK_SIZE: usize = 256;
        for zone in 0..2usize {
            let offset = zone * BLOCK_SIZE;
            let len = (TOTAL_BYTES - offset).min(BLOCK_SIZE).min(color_data.len().saturating_sub(offset));
            self.send_color_data_packet(zone as u8, &color_data[offset..offset + len]);
        }
    }
}

impl RgbController for XPGSummonerController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut frame_buf = [0u8; 126 * 4];
        for (i, &c) in self.state.colors.iter().enumerate() {
            let real_idx = self.state.leds[i].value as usize;
            if real_idx < 126 {
                frame_buf[real_idx * 4] = 0x64;
                frame_buf[real_idx * 4 + 1] = c.r();
                frame_buf[real_idx * 4 + 2] = c.g();
                frame_buf[real_idx * 4 + 3] = c.b();
            }
        }
        self.send_colors(&frame_buf);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const XPG_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(XPG_VID), Some(XPG_SUMMONER_PID))];

pub fn xpg_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(XPGSummonerController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] =
    &[HidMatch::ipu(XPG_VID, XPG_SUMMONER_PID, 2, 0xFF01, 0x0001)];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "XPG Summoner Gaming Keyboard",
        xpg_detector(DETECTOR_MATCHES[0], "XPG Summoner Gaming Keyboard"),
    );
    rm.register_usb_hid_udev_ids("XPGSummonerKeyboardController", XPG_UDEV_IDS);
}
