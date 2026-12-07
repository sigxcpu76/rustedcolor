use std::collections::HashMap;

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};
use crate::batch_hid_keyboards::keyboard_layout::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardLed, KeyboardMapFillType, KeyboardOpcode,
    KeyboardSize, LayoutValues,
};

const MINTAKA_KEYBOARD_VID: u16 = 0x05AC;
const VSG_MINTAKA_PID: u16 = 0x0256;

const REPORT_ID: u8 = 0x00;
const PACKET_DATA_LENGTH: usize = 64;
const COLOR_BUF_SIZE: usize = 576;
const EFFECT_PAGE_LENGTH: usize = 16;
const LED_SPECIAL_EFFECT_PACKETS: u8 = 0x12;
const PACKET_HEADER: u8 = 0x04;
const EFFECT_PAGE_CHECK_CODE_L: u8 = 0xAA;
const EFFECT_PAGE_CHECK_CODE_H: u8 = 0x55;

const COMMUNICATION_END_COMMAND: u8 = 0x02;
const WRITE_LED_SPECIAL_EFFECT_AREA_COMMAND: u8 = 0x13;
const TURN_ON_CUSTOMIZATION_COMMAND: u8 = 0x18;
const TURN_OFF_CUSTOMIZATION_COMMAND: u8 = 0x19;
const LED_EFFECT_START_COMMAND: u8 = 0xF0;

const CUSTOM_MODE_VALUE: i32 = 0x00;
const STATIC_MODE_VALUE: i32 = 0x01;
const KEYSTROKE_LIGHT_UP_MODE_VALUE: i32 = 0x02;
const KEYSTROKE_DIM_MODE_VALUE: i32 = 0x03;
const SPARKLE_MODE_VALUE: i32 = 0x04;
const RAIN_MODE_VALUE: i32 = 0x05;
const RANDOM_COLORS_MODE_VALUE: i32 = 0x06;
const BREATHING_MODE_VALUE: i32 = 0x07;
const SPECTRUM_CYCLE_MODE_VALUE: i32 = 0x08;
const RING_GRADIENT_MODE_VALUE: i32 = 0x09;
const VERTICAL_GRADIENT_MODE_VALUE: i32 = 0x0A;
const HORIZONTAL_GRADIENT_WAVE_MODE_VALUE: i32 = 0x0B;
const AROUND_EDGES_MODE_VALUE: i32 = 0x0C;
const KEYSTROKE_HORIZONTAL_LINES_VALUE: i32 = 0x0D;
const KEYSTROKE_TITLED_LINES_MODE_VALUE: i32 = 0x0E;
const KEYSTROKE_RIPPLES_MODE_VALUE: i32 = 0x0F;
const SEQUENCE_MODE_VALUE: i32 = 0x10;
const WAVE_LINE_MODE_VALUE: i32 = 0x11;
const TILTED_LINES_MODE_VALUE: i32 = 0x12;
const BACK_AND_FORTH_MODE_VALUE: i32 = 0x13;
const LIGHTS_OFF_MODE_VALUE: i32 = 0x80;

const MINTAKA_MIN_SPEED: u32 = 0x00;
const MINTAKA_MAX_SPEED: u32 = 0x0F;
const MINTAKA_MIN_BRIGHTNESS: u32 = 0x00;
const MINTAKA_MAX_BRIGHTNESS: u32 = 0x0F;

const MINTAKA_OFFSET_DEFAULT: &[u32] = &[
    19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 103,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49,
    55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 108, 85,
    73, 109, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84,
    91, 92, 93, 94, 95, 96, 97, 98,
];

const MINTAKA_ISO_OVERLAY: &[KeyboardLed] = &[
    KeyboardLed::new(0, 1, 11, 0, KEY_EN_QUOTE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 1, 12, 0, KEY_ES_OPEN_QUESTION_MARK, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 11, 0, KEY_ES_TILDE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 2, 12, 0, KEY_EN_PLUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 10, 0, KEY_ES_ENIE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 11, 0, KEY_EN_LEFT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 3, 12, 0, KEY_EN_RIGHT_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 1, 0, KEY_NORD_ANGLE_BRACKET, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 4, 11, 0, KEY_NORD_HYPHEN, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 11, 0, KEY_EN_MENU, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 12, 0, KEY_EN_RIGHT_CONTROL, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 13, 0, KEY_EN_RIGHT_FUNCTION, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
];

pub struct MintakaKeyboardController {
    dev: Box<dyn HidTransport>,
    led_sequence_positions: Vec<u32>,
    state: ControllerState,
}

impl MintakaKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mut modes = vec![Mode {
            name: "Custom".to_string(),
            value: CUSTOM_MODE_VALUE,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::PerLed,
            brightness_min: MINTAKA_MIN_BRIGHTNESS,
            brightness_max: MINTAKA_MAX_BRIGHTNESS,
            brightness: MINTAKA_MAX_BRIGHTNESS,
            ..Default::default()
        }];

        let effects: &[(&str, i32, ModeFlags)] = &[
            ("Static", STATIC_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke light up", KEYSTROKE_LIGHT_UP_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke dim", KEYSTROKE_DIM_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Sparkle", SPARKLE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Rain", RAIN_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Random colors", RANDOM_COLORS_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Breathing", BREATHING_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Spectrum cycle", SPECTRUM_CYCLE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Ring gradient", RING_GRADIENT_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Vertical gradient", VERTICAL_GRADIENT_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD | ModeFlags::AUTOMATIC_SAVE),
            ("Horizontal gradient / Rainbow wave", HORIZONTAL_GRADIENT_WAVE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE),
            ("Around edges", AROUND_EDGES_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke horizontal lines", KEYSTROKE_HORIZONTAL_LINES_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke tilted lines", KEYSTROKE_TITLED_LINES_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Keystroke ripples", KEYSTROKE_RIPPLES_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Sequence", SEQUENCE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE),
            ("Wave line", WAVE_LINE_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Tilted lines", TILTED_LINES_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE),
            ("Back and forth", BACK_AND_FORTH_MODE_VALUE, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE),
            ("Off", LIGHTS_OFF_MODE_VALUE, ModeFlags::AUTOMATIC_SAVE),
        ];

        for &(ename, value, flags) in effects {
            let mut m = Mode {
                name: ename.to_string(),
                value,
                flags,
                ..Default::default()
            };
            if flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                m.color_mode = ModeColorMode::ModeSpecific;
                m.colors_min = 1;
                m.colors_max = 1;
                m.colors = vec![RgbColor::BLACK];
            } else {
                m.color_mode = ModeColorMode::None;
            }
            if flags.contains(ModeFlags::HAS_SPEED) {
                m.speed_min = MINTAKA_MIN_SPEED;
                m.speed_max = MINTAKA_MAX_SPEED;
                m.speed = MINTAKA_MIN_SPEED;
            }
            if flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                m.brightness_min = MINTAKA_MIN_BRIGHTNESS;
                m.brightness_max = MINTAKA_MAX_BRIGHTNESS;
                m.brightness = MINTAKA_MAX_BRIGHTNESS;
            }
            modes.push(m);
        }

        let mut overlay = HashMap::new();
        overlay.insert(KeyboardLayout::IsoQwerty, MINTAKA_ISO_OVERLAY.to_vec());
        let layout_vals = LayoutValues {
            default_values: MINTAKA_OFFSET_DEFAULT.to_vec(),
            regional_overlay: overlay,
        };
        let kb = KeyboardLayoutManager::with_values(
            KeyboardLayout::IsoQwerty,
            KeyboardSize::MainOnly,
            layout_vals,
        );

        let key_count = kb.get_key_count();
        let leds: Vec<Led> = (0..key_count)
            .map(|i| Led {
                name: kb.get_key_name_at(i).to_string(),
                value: kb.get_key_value_at(i),
            })
            .collect();

        let zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: key_count as u32,
            leds_max: key_count as u32,
            leds_count: key_count as u32,
            start_idx: 0,
            matrix_map: Some(kb.get_key_map(KeyboardMapFillType::Count)),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "VSG".to_string(),
            description: dev_name.to_string(),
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
            led_sequence_positions: MINTAKA_OFFSET_DEFAULT.to_vec(),
            state,
        }
    }

    fn send(&self, data: &[u8; PACKET_DATA_LENGTH]) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH + 1];
        usb_buf[0] = REPORT_ID;
        usb_buf[1..].copy_from_slice(data);
        let _ = self.dev.send_feature_report(&usb_buf);
    }

    fn read(&self) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH + 1];
        usb_buf[0] = REPORT_ID;
        let _ = self.dev.get_feature_report(&mut usb_buf);
    }

    fn set_customization(&self, state: bool) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
        usb_buf[0] = PACKET_HEADER;
        usb_buf[1] = if state {
            TURN_ON_CUSTOMIZATION_COMMAND
        } else {
            TURN_OFF_CUSTOMIZATION_COMMAND
        };
        self.send(&usb_buf);
        self.read();
    }

    fn start_effect_page(&self) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
        usb_buf[0] = PACKET_HEADER;
        usb_buf[1] = WRITE_LED_SPECIAL_EFFECT_AREA_COMMAND;
        usb_buf[8] = LED_SPECIAL_EFFECT_PACKETS;
        self.send(&usb_buf);
        self.read();
    }

    fn end_communication(&self) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
        usb_buf[0] = PACKET_HEADER;
        usb_buf[1] = COMMUNICATION_END_COMMAND;
        self.send(&usb_buf);
        self.read();
    }

    fn start_effect_command(&self) {
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];
        usb_buf[0] = PACKET_HEADER;
        usb_buf[1] = LED_EFFECT_START_COMMAND;
        self.send(&usb_buf);
    }

    fn direction_byte(dir: ModeDirection) -> u8 {
        match dir {
            ModeDirection::Left => 0,
            ModeDirection::Right => 1,
            ModeDirection::Up => 2,
            ModeDirection::Down => 3,
            ModeDirection::Horizontal => 4,
            ModeDirection::Vertical => 5,
            _ => 0,
        }
    }

    fn apply_mode_and_colors(&self) -> Result<()> {
        let active = &self.state.modes[self.state.active_mode];
        self.set_customization(active.value == CUSTOM_MODE_VALUE);
        self.start_effect_page();

        let mut selected_mode = [0u8; EFFECT_PAGE_LENGTH];
        let mut usb_buf = [0u8; PACKET_DATA_LENGTH];

        for i in 0..5usize {
            usb_buf.fill(0);
            for j in 0..4usize {
                let m = &self.state.modes[1 + j + i * 4];
                let offset = j * EFFECT_PAGE_LENGTH;
                usb_buf[offset] = m.value as u8;

                if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) && !m.colors.is_empty() {
                    usb_buf[offset + 1] = m.colors[0].r();
                    usb_buf[offset + 2] = m.colors[0].g();
                    usb_buf[offset + 3] = m.colors[0].b();
                }
                usb_buf[offset + 8] = u8::from(m.color_mode == ModeColorMode::Random);
                usb_buf[offset + 9] = m.brightness as u8;
                usb_buf[offset + 10] = m.speed as u8;
                usb_buf[offset + 11] = Self::direction_byte(m.direction);
                usb_buf[offset + 14] = EFFECT_PAGE_CHECK_CODE_L;
                usb_buf[offset + 15] = EFFECT_PAGE_CHECK_CODE_H;

                if m.value == active.value
                    || (m.value == LIGHTS_OFF_MODE_VALUE && active.value == CUSTOM_MODE_VALUE)
                {
                    usb_buf[offset + 9] = active.brightness as u8;
                    selected_mode.copy_from_slice(&usb_buf[offset..offset + EFFECT_PAGE_LENGTH]);
                }
            }
            self.send(&usb_buf);
        }

        usb_buf.fill(0);
        for _ in 0..3 {
            self.send(&usb_buf);
        }

        let mut color_buf = [0u8; COLOR_BUF_SIZE];
        for i in (0..COLOR_BUF_SIZE).step_by(4) {
            color_buf[i] = 0x80;
        }
        for (c_idx, &c) in self.state.colors.iter().enumerate() {
            if let Some(&pos) = self.led_sequence_positions.get(c_idx) {
                let offset = (pos as usize) * 4;
                if offset + 3 < COLOR_BUF_SIZE {
                    color_buf[offset + 1] = c.r();
                    color_buf[offset + 2] = c.g();
                    color_buf[offset + 3] = c.b();
                }
            }
        }

        for p in 0..9usize {
            usb_buf.copy_from_slice(&color_buf[p * PACKET_DATA_LENGTH..(p + 1) * PACKET_DATA_LENGTH]);
            self.send(&usb_buf);
        }

        usb_buf.fill(0);
        usb_buf[..EFFECT_PAGE_LENGTH].copy_from_slice(&selected_mode);
        self.send(&usb_buf);

        self.end_communication();
        self.start_effect_command();
        Ok(())
    }
}

impl RgbController for MintakaKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply_mode_and_colors() }
    fn device_update_mode(&mut self) -> Result<()> { self.apply_mode_and_colors() }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const MINTAKA_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(MINTAKA_KEYBOARD_VID), Some(VSG_MINTAKA_PID))];

pub fn mintaka_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(MintakaKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] =
    &[HidMatch::ipu(MINTAKA_KEYBOARD_VID, VSG_MINTAKA_PID, 0, 0x0001, 0x06)];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "VSG Mintaka",
        mintaka_detector(DETECTOR_MATCHES[0], "VSG Mintaka"),
    );
    rm.register_usb_hid_udev_ids("MintakaKeyboardController", MINTAKA_UDEV_IDS);
}
