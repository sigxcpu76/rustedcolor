use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const DAS_KEYBOARD_VID: u16 = 0x24F0;
const DAS_KEYBOARD_4Q_PID: u16 = 0x2037;
const DAS_KEYBOARD_5Q_PID: u16 = 0x2020;
const DAS_KEYBOARD_5QS_PID: u16 = 0x209A;

const DAS_KEYBOARD_MODE_DIRECT: i32 = 0x01;
const DAS_KEYBOARD_MODE_FLASHING: i32 = 0x1F;
const DAS_KEYBOARD_MODE_BREATHING: i32 = 0x08;
const DAS_KEYBOARD_MODE_SPECTRUM_CYCLE: i32 = 0x14;

const DAS_NA: u32 = 0xFFFF_FFFF;

static MATRIX_MAP_US: [u32; 7 * 21] = [
    DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA,
    5,      DAS_NA, 17,     23,     29,     35,     41,     47,     53,     59,     65,     71,     77,     83,     89,     95,     101,    127,    128,    129,    130,
    4,      10,     16,     22,     28,     34,     40,     46,     52,     58,     64,     70,     76,     82,     88,     94,     100,    106,    112,    118,    124,
    3,      9,      15,     21,     27,     33,     39,     45,     51,     57,     63,     69,     75,     7,      87,     93,     99,     105,    111,    117,    123,
    2,      8,      14,     20,     26,     32,     38,     44,     50,     56,     62,     68,     DAS_NA, 80,     DAS_NA, DAS_NA, DAS_NA, 104,    110,    116,    DAS_NA,
    1,      DAS_NA, 13,     19,     25,     31,     37,     43,     49,     55,     61,     67,     79,     DAS_NA, DAS_NA, 91,     DAS_NA, 103,    109,    115,    122,
    0,      6,      12,     DAS_NA, DAS_NA, DAS_NA, 36,     DAS_NA, DAS_NA, DAS_NA, 60,     66,     72,     78,     84,     90,     96,     102,    DAS_NA, 114,    DAS_NA,
];

static MATRIX_MAP_EU: [u32; 7 * 21] = [
    DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, DAS_NA, 126,    DAS_NA, DAS_NA, DAS_NA,
    5,      DAS_NA, 17,     23,     29,     35,     41,     47,     53,     59,     65,     71,     77,     83,     89,     95,     101,    127,    128,    129,    130,
    4,      10,     16,     22,     28,     34,     40,     46,     52,     58,     64,     70,     76,     82,     88,     94,     100,    106,    112,    118,    124,
    3,      9,      15,     21,     27,     33,     39,     45,     51,     57,     63,     69,     75,     DAS_NA, 87,     93,     99,     105,    111,    117,    123,
    2,      8,      14,     20,     26,     32,     38,     44,     50,     56,     62,     68,     81,     80,     DAS_NA, DAS_NA, DAS_NA, 104,    110,    116,    DAS_NA,
    1,      7,      13,     19,     25,     31,     37,     43,     49,     55,     61,     67,     79,     DAS_NA, DAS_NA, 91,     DAS_NA, 103,    109,    115,    122,
    0,      6,      12,     DAS_NA, DAS_NA, DAS_NA, 36,     DAS_NA, DAS_NA, DAS_NA, 60,     66,     72,     78,     84,     90,     96,     102,    DAS_NA, 114,    DAS_NA,
];

static DAS_LED_NAMES: [&str; 131] = [
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_SHIFT, KEY_EN_CAPS_LOCK, KEY_EN_TAB, KEY_EN_BACK_TICK,
    KEY_EN_ESCAPE, KEY_EN_LEFT_WINDOWS, KEY_EN_ANSI_BACK_SLASH, KEY_EN_A, KEY_EN_Q, KEY_EN_1,
    KEY_EN_UNUSED, KEY_EN_LEFT_ALT, KEY_EN_Z, KEY_EN_S, KEY_EN_W, KEY_EN_2, KEY_EN_F1,
    KEY_EN_UNUSED, KEY_EN_X, KEY_EN_D, KEY_EN_E, KEY_EN_3, KEY_EN_F2, KEY_EN_UNUSED, KEY_EN_C,
    KEY_EN_F, KEY_EN_R, KEY_EN_4, KEY_EN_F3, KEY_EN_UNUSED, KEY_EN_V, KEY_EN_G, KEY_EN_T,
    KEY_EN_5, KEY_EN_F4, KEY_EN_SPACE, KEY_EN_B, KEY_EN_H, KEY_EN_Y, KEY_EN_6, KEY_EN_F5,
    KEY_EN_UNUSED, KEY_EN_N, KEY_EN_J, KEY_EN_U, KEY_EN_7, KEY_EN_F6, KEY_EN_UNUSED, KEY_EN_M,
    KEY_EN_K, KEY_EN_I, KEY_EN_8, KEY_EN_F7, KEY_EN_UNUSED, KEY_EN_COMMA, KEY_EN_L, KEY_EN_O,
    KEY_EN_9, KEY_EN_F8, KEY_EN_RIGHT_ALT, KEY_EN_PERIOD, KEY_EN_SEMICOLON, KEY_EN_P, KEY_EN_0,
    KEY_EN_F9, KEY_EN_RIGHT_WINDOWS, KEY_EN_FORWARD_SLASH, KEY_EN_QUOTE, KEY_EN_LEFT_BRACKET,
    KEY_EN_MINUS, KEY_EN_F10, KEY_EN_MENU, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_RIGHT_BRACKET,
    KEY_EN_EQUALS, KEY_EN_F11, KEY_EN_RIGHT_CONTROL, KEY_EN_RIGHT_SHIFT, KEY_EN_ANSI_ENTER,
    KEY_EN_POUND, KEY_EN_BACKSPACE, KEY_EN_F12, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KEY_EN_UNUSED,
    KEY_EN_DELETE, KEY_EN_INSERT, KEY_EN_PRINT_SCREEN, KEY_EN_DOWN_ARROW, KEY_EN_UP_ARROW,
    KEY_EN_UNUSED, KEY_EN_END, KEY_EN_HOME, KEY_EN_SCROLL_LOCK, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED,
    KEY_EN_UNUSED, KEY_EN_PAGE_DOWN, KEY_EN_PAGE_UP, KEY_EN_PAUSE_BREAK, KEY_EN_NUMPAD_0,
    KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_LOCK, KEY_EN_UNUSED,
    KEY_EN_UNUSED, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_DIVIDE,
    KEY_EN_UNUSED, KEY_EN_NUMPAD_PERIOD, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_9,
    KEY_EN_NUMPAD_TIMES, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_NUMPAD_ENTER,
    KEY_EN_NUMPAD_PLUS, KEY_EN_NUMPAD_MINUS, KEY_EN_UNUSED, "Key: Sleep", "Key: Brightness",
    KEY_EN_MEDIA_PLAY_PAUSE, KEY_EN_MEDIA_NEXT, "Key: Q-Button",
];

pub struct DasKeyboardController {
    dev: Box<dyn HidTransport>,
    raw_version: String,
    raw_version_bytes: Vec<u8>,
    use_traditional_send_data: bool,
    double_buffer: Vec<Option<RgbColor>>,
    state: ControllerState,
}

impl DasKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Metadot".to_string(),
            description: "Das Keyboard Device".to_string(),
            location: format!("HID: {}", info.path_str),
            serial: info.serial_number.clone(),
            device_type: DeviceType::Keyboard,
            modes: vec![
                Mode {
                    name: "Direct".to_string(),
                    value: DAS_KEYBOARD_MODE_DIRECT,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Flashing".to_string(),
                    value: DAS_KEYBOARD_MODE_FLASHING,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".to_string(),
                    value: DAS_KEYBOARD_MODE_BREATHING,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Spectrum Cycle".to_string(),
                    value: DAS_KEYBOARD_MODE_SPECTRUM_CYCLE,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut ctrl = Self {
            dev,
            raw_version: String::new(),
            raw_version_bytes: Vec::new(),
            use_traditional_send_data: false,
            double_buffer: vec![None; 131],
            state,
        };

        ctrl.send_initialize();
        ctrl.setup_zones();
        ctrl
    }

    pub fn layout_string(&self) -> &'static str {
        if self.raw_version_bytes.len() < 17 {
            return "NONE";
        }
        let layout_id = &self.raw_version_bytes[3..5];
        if layout_id == b"16" || layout_id == b"63" {
            "US"
        } else {
            "EU"
        }
    }

    fn setup_zones(&mut self) {
        let map = if self.layout_string() == "US" {
            MATRIX_MAP_US.to_vec()
        } else {
            MATRIX_MAP_EU.to_vec()
        };

        self.state.zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 131,
            leds_max: 131,
            leds_count: 131,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 7,
                width: 21,
                map,
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        self.state.leds = DAS_LED_NAMES
            .iter()
            .map(|&name| Led {
                name: name.to_string(),
                value: 0,
            })
            .collect();
        self.state.setup_colors();
    }

    fn send_initialize(&mut self) {
        let mut usb_buf = [0u8; 65];
        let mut cnt_receive = 0i32;

        while cnt_receive == 0 {
            let usb_init = [0xEAu8, 0x02, 0xB0];
            self.send_data(&usb_init);
            cnt_receive = self.receive_data(&mut usb_buf);
            if cnt_receive == 0 {
                if self.use_traditional_send_data {
                    break;
                }
                self.use_traditional_send_data = true;
            }
        }

        if cnt_receive > 0 {
            let end = usb_buf[2..]
                .iter()
                .position(|&b| b == 0)
                .map(|p| 2 + p)
                .unwrap_or(usb_buf.len());
            self.raw_version_bytes = usb_buf[2..end].to_vec();
            self.raw_version = String::from_utf8_lossy(&self.raw_version_bytes).into_owned();
            if self.raw_version_bytes.len() >= 17 {
                self.state.version = format!(
                    "V{}.{}.0",
                    String::from_utf8_lossy(&self.raw_version_bytes[6..8]),
                    String::from_utf8_lossy(&self.raw_version_bytes[15..17])
                );
            } else {
                self.state.version = self.raw_version.clone();
            }
        }
    }

    fn send_colors(&self, key_id: u8, mode: u8, r: u8, g: u8, b: u8) {
        if key_id < 130 {
            let usb_buf = [0xEA, 0x08, 0x78, 0x08, key_id, mode, r, g, b];
            self.send_data(&usb_buf);
        } else {
            let usb_buf = [0xEA, 0x06, 0x78, 0x06, r, g, b];
            self.send_data(&usb_buf);
        }
    }

    fn send_apply(&self) {
        let usb_buf_send = [0xEAu8, 0x03, 0x78, 0x0A];
        let mut usb_buf_receive = [0u8; 9];
        self.send_data(&usb_buf_send);
        let _ = self.receive_data(&mut usb_buf_receive);
    }

    fn send_data(&self, data: &[u8]) {
        if self.use_traditional_send_data {
            self.send_data_traditional(data);
        } else {
            self.send_data_modern(data);
        }
    }

    fn send_data_modern(&self, data: &[u8]) {
        let mut usb_buf = [0u8; 65];
        let mut err_cnt = 3u32;
        loop {
            let mut chk_sum = 0u8;
            usb_buf[0] = 1;
            let len = data.len().min(63);
            for idx in 0..len {
                usb_buf[idx + 1] = data[idx];
                chk_sum ^= data[idx];
            }
            usb_buf[len + 1] = chk_sum;

            match self.dev.send_feature_report(&usb_buf[..len + 2]) {
                Ok(()) => break,
                Err(_) => {
                    if err_cnt == 0 {
                        return;
                    }
                    err_cnt -= 1;
                }
            }
        }
    }

    fn send_data_traditional(&self, data: &[u8]) {
        let mut usb_buf = [0u8; 9];
        let mut err_cnt = 3u32;
        let mut chk_sum = 0u8;
        let len = data.len();
        let mut idx = 0usize;

        while idx < len + 1 {
            usb_buf[0] = 1;
            for fld_idx in 1..8usize {
                let tmp_idx = idx + fld_idx - 1;
                if tmp_idx < len {
                    usb_buf[fld_idx] = data[tmp_idx];
                    chk_sum ^= data[tmp_idx];
                } else if tmp_idx == len {
                    usb_buf[fld_idx] = chk_sum;
                } else {
                    usb_buf[fld_idx] = 0;
                }
            }

            if self.dev.send_feature_report(&usb_buf[..8]).is_err() {
                idx = 0;
                chk_sum = 0;
                if err_cnt == 0 {
                    return;
                }
                err_cnt -= 1;
                continue;
            }
            idx += 7;
        }
    }

    fn receive_data(&self, data: &mut [u8]) -> i32 {
        let mut receive_buf = Vec::new();
        let mut chk_sum = 0u8;

        for _ in 0..32 {
            let mut usb_buf = [0u8; 9];
            usb_buf[0] = 0x01;
            match self.dev.get_feature_report(&mut usb_buf[..8]) {
                Ok(n) if n > 0 && usb_buf[0] != 0 => {
                    for &b in &usb_buf[..8] {
                        receive_buf.push(b);
                        chk_sum ^= b;
                    }
                }
                _ => break,
            }
        }

        data.fill(0);

        if chk_sum != 0 {
            return -1;
        }

        let mut response_size = 0usize;
        if receive_buf.len() > 1 {
            response_size = receive_buf[1] as usize;
            if response_size + 2 > receive_buf.len() {
                return -1;
            }
            if response_size > data.len() {
                response_size = data.len();
            }
            for ii in 0..response_size.saturating_sub(1) {
                data[ii] = receive_buf[ii + 2];
            }
        }

        response_size as i32
    }
}

impl RgbController for DasKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_zone_leds(0)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value as u8;
        for led_idx in 0..self.state.leds.len() {
            let color = self.state.colors[led_idx];
            if self.double_buffer[led_idx] == Some(color) {
                continue;
            }
            self.send_colors(led_idx as u8, mode_val, color.r(), color.g(), color.b());
            self.double_buffer[led_idx] = Some(color);
        }
        self.send_apply();
        Ok(())
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        if led >= self.state.colors.len() {
            return Ok(());
        }
        let color = self.state.colors[led];
        if self.double_buffer[led] == Some(color) {
            return Ok(());
        }
        let mode_val = self.state.modes[self.state.active_mode].value as u8;
        self.send_colors(led as u8, mode_val, color.r(), color.g(), color.b());
        self.double_buffer[led] = Some(color);
        self.send_apply();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (3 upstream registrations)
// =========================================================================

pub const DAS_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(DAS_KEYBOARD_VID), Some(DAS_KEYBOARD_4Q_PID)),
    (Some(DAS_KEYBOARD_VID), Some(DAS_KEYBOARD_5Q_PID)),
    (Some(DAS_KEYBOARD_VID), Some(DAS_KEYBOARD_5QS_PID)),
];

pub fn das_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            let ctrl = DasKeyboardController::new(dev, info, dev_name);
            if ctrl.layout_string() == "NONE" {
                None
            } else {
                Some(Box::new(ctrl))
            }
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Das Keyboard 4Q",
        das_detector(
            HidMatch::ipu(DAS_KEYBOARD_VID, DAS_KEYBOARD_4Q_PID, 1, 0x01, 0x80),
            "Das Keyboard 4Q",
        ),
    );
    rm.register_hid_detector(
        "Das Keyboard 5Q",
        das_detector(
            HidMatch::iface(DAS_KEYBOARD_VID, DAS_KEYBOARD_5Q_PID, 1),
            "Das Keyboard 5Q",
        ),
    );
    rm.register_hid_detector(
        "Das Keyboard 5QS",
        das_detector(
            HidMatch::iface(DAS_KEYBOARD_VID, DAS_KEYBOARD_5QS_PID, 1),
            "Das Keyboard 5QS",
        ),
    );
    rm.register_usb_hid_udev_ids("DasKeyboardController", DAS_UDEV_IDS);
}
