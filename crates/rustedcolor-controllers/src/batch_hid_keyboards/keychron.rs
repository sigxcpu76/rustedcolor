use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const KEYCHRON_KEYBOARD_VID: u16 = 0x05AC;
const KEYCHRON_K3_V2_OPTICAL_RGB_PID: u16 = 0x024F;

const PACKET_DATA_LENGTH: usize = 64;
const COLOR_BUF_SIZE: usize = 576;
const EFFECT_PAGE_LENGTH: usize = 16;
const LED_SPECIAL_EFFECT_PACKETS: u8 = 0x12;
const PACKET_HEADER: u8 = 0x04;
const CHECK_CODE_L: u8 = 0xAA;
const CHECK_CODE_H: u8 = 0x55;
const NA: u32 = 0xFFFF_FFFF;

static K3_MATRIX_MAP: [[u32; 16]; 6] = [
    [0, 6,  9,  15, 20, 25, 30, 36, 41, 46, 51, 57, 63, 69, 73, 78],
    [1, 7,  10, 16, 21, 26, 31, 37, 42, 47, 52, 58, 64, 70, NA, 79],
    [2, NA, 11, 17, 22, 27, 32, 38, 43, 48, 53, 59, 65, 71, 74, 80],
    [3, NA, 12, 18, 23, 28, 33, 39, 44, 49, 54, 60, 66, NA, 75, 81],
    [4, NA, 13, 19, 24, 29, 34, 40, 45, 50, 55, 61, 67, NA, 76, 82],
    [5, 8,  14, NA, NA, NA, 35, NA, NA, NA, 56, 62, 68, 72, 77, 83],
];

static K3_LED_NAMES: [&str; 84] = [
    KEY_EN_ESCAPE, KEY_EN_BACK_TICK, KEY_EN_TAB, KEY_EN_CAPS_LOCK, KEY_EN_LEFT_SHIFT, KEY_EN_LEFT_CONTROL,
    KEY_EN_F1, KEY_EN_1, KEY_EN_LEFT_WINDOWS, KEY_EN_F2, KEY_EN_2, KEY_EN_Q, KEY_EN_A, KEY_EN_Z, KEY_EN_LEFT_ALT,
    KEY_EN_F3, KEY_EN_3, KEY_EN_W, KEY_EN_S, KEY_EN_X, KEY_EN_F4, KEY_EN_4, KEY_EN_E, KEY_EN_D, KEY_EN_C,
    KEY_EN_F5, KEY_EN_5, KEY_EN_R, KEY_EN_F, KEY_EN_V, KEY_EN_F6, KEY_EN_6, KEY_EN_T, KEY_EN_G, KEY_EN_B, KEY_EN_SPACE,
    KEY_EN_F7, KEY_EN_7, KEY_EN_Y, KEY_EN_H, KEY_EN_N, KEY_EN_F8, KEY_EN_8, KEY_EN_U, KEY_EN_J, KEY_EN_M,
    KEY_EN_F9, KEY_EN_9, KEY_EN_I, KEY_EN_K, KEY_EN_COMMA, KEY_EN_F10, KEY_EN_0, KEY_EN_O, KEY_EN_L, KEY_EN_PERIOD, KEY_EN_RIGHT_ALT,
    KEY_EN_F11, KEY_EN_MINUS, KEY_EN_P, KEY_EN_SEMICOLON, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_FUNCTION,
    KEY_EN_F12, KEY_EN_NUMPAD_PLUS, KEY_EN_LEFT_BRACKET, KEY_EN_QUOTE, KEY_EN_LEFT_SHIFT, KEY_EN_RIGHT_CONTROL,
    KEY_EN_PRINT_SCREEN, KEY_EN_BACKSPACE, KEY_EN_RIGHT_BRACKET, KEY_EN_LEFT_ARROW,
    KEY_EN_DELETE, KEY_EN_ANSI_BACK_SLASH, KEY_EN_ISO_ENTER, KEY_EN_UP_ARROW, KEY_EN_DOWN_ARROW,
    "Key: Light", KEY_EN_PAGE_UP, KEY_EN_PAGE_DOWN, KEY_EN_HOME, KEY_EN_END, KEY_EN_RIGHT_ARROW,
];

static K3_POSITIONS: [usize; 84] = [
    143, 18, 34, 50, 66, 81, 2, 19, 82, 3, 20, 35, 51, 67, 83, 4, 21, 36, 52, 68, 5, 22, 37, 53, 69, 6, 23, 38, 54,
    70, 7, 24, 39, 55, 71, 84, 8, 25, 40, 56, 72, 9, 26, 41, 57, 73, 10, 27, 42, 58, 74, 11, 28, 43, 59, 75, 85,
    12, 29, 44, 60, 76, 86, 13, 30, 45, 61, 77, 87, 14, 31, 46, 88, 15, 47, 63, 78, 89, 16, 32, 48, 64, 79, 90,
];

pub struct KeychronKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl KeychronKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mut modes = vec![Mode {
            name: "Custom".to_string(),
            value: 0x00,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::PerLed,
            brightness_min: 0,
            brightness_max: 0x0F,
            brightness: 0x0F,
            ..Default::default()
        }];

        let effects = [
            ("Static", 0x01, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke light up", 0x02, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke dim", 0x03, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Sparkle", 0x04, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Rain", 0x05, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Random colors", 0x06, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Breathing", 0x07, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Spectrum cycle", 0x08, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Ring gradient", 0x09, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Vertical gradient", 0x0A, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD | ModeFlags::AUTOMATIC_SAVE),
            ("Horizontal gradient / Rainbow wave", 0x0B, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE),
            ("Around edges", 0x0C, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke horizontal lines", 0x0D, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke tilted lines", 0x0E, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke ripples", 0x0F, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Sequence", 0x10, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE),
            ("Wave line", 0x11, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Tilted lines", 0x12, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Back and forth", 0x13, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE),
            ("Off", 0x80, ModeFlags::AUTOMATIC_SAVE),
        ];

        for &(ename, val, flags) in &effects {
            let has_col = flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR);
            modes.push(Mode {
                name: ename.to_string(),
                value: val,
                flags,
                color_mode: if has_col { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
                colors_min: u32::from(has_col),
                colors_max: u32::from(has_col),
                colors: if has_col { vec![RgbColor::BLACK; 1] } else { Vec::new() },
                speed_min: 0,
                speed_max: if flags.contains(ModeFlags::HAS_SPEED) { 0x0F } else { 0 },
                speed: 0,
                brightness_min: 0,
                brightness_max: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0x0F } else { 0 },
                brightness: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0x0F } else { 0 },
                ..Default::default()
            });
        }

        let mut flat_map = vec![NA; 6 * 16];
        let mut leds = Vec::new();
        for w in 0..16 {
            for h in 0..6 {
                let key = K3_MATRIX_MAP[h][w];
                flat_map[h * 16 + w] = key;
                if key != NA {
                    leds.push(Led {
                        name: K3_LED_NAMES[key as usize].to_string(),
                        value: 0,
                    });
                }
            }
        }
        let count = leds.len() as u32;
        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: count,
            leds_max: count,
            leds_count: count,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 16,
                map: flat_map,
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Keychron".to_string(),
            description: dev_name.to_string(),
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

    fn send_feature(&self, data: &[u8; PACKET_DATA_LENGTH]) {
        let mut buf = [0u8; PACKET_DATA_LENGTH + 1];
        buf[1..].copy_from_slice(data);
        let _ = self.dev.send_feature_report(&buf);
    }

    fn read_feature(&self) {
        let mut buf = [0u8; PACKET_DATA_LENGTH + 1];
        let _ = self.dev.get_feature_report(&mut buf);
    }

    fn send_cmd_and_read(&self, cmd: u8, extra_idx: Option<(usize, u8)>) {
        let mut data = [0u8; PACKET_DATA_LENGTH];
        data[0x00] = PACKET_HEADER;
        data[0x01] = cmd;
        if let Some((i, v)) = extra_idx {
            data[i] = v;
        }
        self.send_feature(&data);
        self.read_feature();
    }

    fn apply_all(&mut self) -> Result<()> {
        let active_val = self.state.modes[self.state.active_mode].value;
        let active_bri = self.state.modes[self.state.active_mode].brightness as u8;
        self.send_cmd_and_read(if active_val == 0x00 { 0x18 } else { 0x19 }, None);
        self.send_cmd_and_read(0x13, Some((0x08, LED_SPECIAL_EFFECT_PACKETS)));

        let mut selected_mode = [0u8; EFFECT_PAGE_LENGTH];
        for i in 0..5usize {
            let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
            for j in 0..4usize {
                let m = &self.state.modes[1 + j + i * 4];
                let off = j * EFFECT_PAGE_LENGTH;
                usb_buf[off] = m.value as u8;
                if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) && !m.colors.is_empty() {
                    usb_buf[off + 1] = m.colors[0].r();
                    usb_buf[off + 2] = m.colors[0].g();
                    usb_buf[off + 3] = m.colors[0].b();
                }
                usb_buf[off + 8] = u8::from(m.color_mode == ModeColorMode::Random);
                usb_buf[off + 9] = m.brightness as u8;
                usb_buf[off + 10] = m.speed as u8;
                usb_buf[off + 11] = match m.direction {
                    ModeDirection::Left => 0,
                    ModeDirection::Right => 1,
                    ModeDirection::Up => 2,
                    ModeDirection::Down => 3,
                    _ => 0,
                };
                usb_buf[off + 14] = CHECK_CODE_L;
                usb_buf[off + 15] = CHECK_CODE_H;

                if m.value == active_val || (m.value == 0x80 && active_val == 0x00) {
                    usb_buf[off + 9] = active_bri;
                    selected_mode.copy_from_slice(&usb_buf[off..off + EFFECT_PAGE_LENGTH]);
                }
            }
            self.send_feature(&usb_buf);
        }

        let empty = [0u8; PACKET_DATA_LENGTH];
        for _ in 0..3 {
            self.send_feature(&empty);
        }

        let mut color_buf = [0u8; COLOR_BUF_SIZE];
        for i in (0..COLOR_BUF_SIZE).step_by(4) {
            color_buf[i] = 0x80;
        }
        for (c_idx, &c) in self.state.colors.iter().take(K3_POSITIONS.len()).enumerate() {
            let off = K3_POSITIONS[c_idx] * 4;
            if off + 3 < COLOR_BUF_SIZE {
                color_buf[off + 1] = c.r();
                color_buf[off + 2] = c.g();
                color_buf[off + 3] = c.b();
            }
        }
        for p in 0..9 {
            let mut pkt = [0u8; PACKET_DATA_LENGTH];
            pkt.copy_from_slice(&color_buf[p * PACKET_DATA_LENGTH..(p + 1) * PACKET_DATA_LENGTH]);
            self.send_feature(&pkt);
        }

        let mut last = [0u8; PACKET_DATA_LENGTH];
        last[..EFFECT_PAGE_LENGTH].copy_from_slice(&selected_mode);
        self.send_feature(&last);

        self.send_cmd_and_read(0x02, None);

        let mut apply = [0u8; PACKET_DATA_LENGTH];
        apply[0] = PACKET_HEADER;
        apply[1] = 0xF0;
        self.send_feature(&apply);
        Ok(())
    }
}

impl RgbController for KeychronKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply_all() }
    fn device_update_mode(&mut self) -> Result<()> { self.apply_all() }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const KEYCHRON_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(KEYCHRON_KEYBOARD_VID), Some(KEYCHRON_K3_V2_OPTICAL_RGB_PID)),
];

pub fn keychron_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(KeychronKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Keychron Gaming Keyboard 1",
        keychron_detector(
            HidMatch::ipu(KEYCHRON_KEYBOARD_VID, KEYCHRON_K3_V2_OPTICAL_RGB_PID, 0, 0x0001, 0x06),
            "Keychron Gaming Keyboard 1",
        ),
    );
    rm.register_usb_hid_udev_ids("KeychronKeyboardController", KEYCHRON_UDEV_IDS);
}
