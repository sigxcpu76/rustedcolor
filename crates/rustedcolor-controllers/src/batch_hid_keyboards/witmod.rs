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
    KeyboardLayout, KeyboardLayoutManager, KeyboardMapFillType, KeyboardSize, LayoutValues,
};

const WITMOD_VID: u16 = 0x0416;
const WITMOD_KEYBOARD_PID: u16 = 0xC345;
const WITMOD_PACKET_DATA_LENGTH: usize = 64;

const WITMOD_INFO_COMMAND: u8 = 0x0D;
const WITMOD_INFO_RETRIES: usize = 10;
const WITMOD_INFO_TIMEOUT: i32 = 150;
const WITMOD_MODEL_GK8110: &str = "GK8110";
const WITMOD_MODEL_GK8120: &str = "GK8120";

const WITMOD_CONST_MODE_VALUE: i32 = 0x00;
const WITMOD_WAVE_MODE_VALUE: i32 = 0x02;
const WITMOD_FADE_MODE_VALUE: i32 = 0x03;
const WITMOD_RADAR_MODE_VALUE: i32 = 0x04;
const WITMOD_STAR_MODE_VALUE: i32 = 0x06;
const WITMOD_LINE_MODE_VALUE: i32 = 0x07;
const WITMOD_RIPPLE_MODE_VALUE: i32 = 0x08;
const WITMOD_STARS_MODE_VALUE: i32 = 0x09;
const WITMOD_CUSTOM_MODE_VALUE: i32 = 0x0A;
const WITMOD_CROSS_MODE_VALUE: i32 = 0x0B;
const WITMOD_WTF_MODE_VALUE: i32 = 0x0C;
const WITMOD_RIPPLE_RANDOM_MODE_VALUE: i32 = 0x0E;
const WITMOD_RUNNING_LINE_MODE_VALUE: i32 = 0x0F;
const WITMOD_FIREWORK_MODE_VALUE: i32 = 0x10;

const WITMOD_BRIGHTNESS_MIN: u32 = 0;
const WITMOD_BRIGHTNESS_MAX: u32 = 4;
const WITMOD_SPEED_MIN: u32 = 0;
const WITMOD_SPEED_MAX: u32 = 4;

const GK8110_WIDTH: u8 = 17;
const GK8120_WIDTH: u8 = 21;
const WITMOD_MATRIX_HEIGHT: u8 = 6;

const GK8110_OFFSETS: &[u32] = &[
    7,   13,  16,  19,  22,  28,  31,  34,  37,  40,  43,  46,  49,  52,  55,  58,
    83,  86,  89,  92,  95,  98,  101, 104, 107, 110, 113, 116, 119, 135, 138, 141, 144,
    159, 162, 165, 168, 171, 174, 177, 180, 183, 186, 199, 202, 205, 211, 214, 217, 220,
    235, 241, 244, 247, 250, 263, 266, 269, 272, 275, 278, 281, 284, 287,
    311, 314, 327, 330, 333, 336, 339, 342, 345, 348, 351, 354, 363, 369,
    397, 400, 403, 415, 427, 430, 433, 436, 442, 455, 458,
];

const GK8120_OFFSETS: &[u32] = &[
    7,   13,  16,  19,  22,  28,  31,  34,  37,  40,  43,  46,  49,  52,  55,  58,
    83,  86,  89,  92,  95,  98,  101, 104, 107, 110, 113, 116, 119, 135, 138, 141, 144, 147, 150, 153, 156,
    159, 162, 165, 168, 171, 174, 177, 180, 183, 186, 199, 202, 205, 211, 214, 217, 220, 223, 226, 229, 232,
    235, 241, 244, 247, 250, 263, 266, 269, 272, 275, 278, 281, 284, 287, 299, 302, 305,
    311, 314, 327, 330, 333, 336, 339, 342, 345, 348, 351, 354, 363, 369, 375, 378, 391, 394,
    397, 400, 403, 415, 427, 430, 433, 436, 442, 455, 458, 461, 467,
];

pub struct WitmodKeyboardController {
    dev: Box<dyn HidTransport>,
    keyboard_size: KeyboardSize,
    state: ControllerState,
}

impl WitmodKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let base_flags = ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR;
        let effects: &[(&str, i32, ModeFlags)] = &[
            ("Static", WITMOD_CONST_MODE_VALUE, ModeFlags::HAS_MODE_SPECIFIC_COLOR),
            ("Direct", WITMOD_CUSTOM_MODE_VALUE, ModeFlags::HAS_PER_LED_COLOR),
            ("Wave", WITMOD_WAVE_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD | ModeFlags::HAS_DIRECTION_HV),
            ("Breathing", WITMOD_FADE_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
            ("Radar", WITMOD_RADAR_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            ("Star (Interactive)", WITMOD_STAR_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
            ("Line (Interactive)", WITMOD_LINE_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_HV),
            ("Ripple (Interactive)", WITMOD_RIPPLE_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
            ("Stars", WITMOD_STARS_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
            ("Cross (Interactive)", WITMOD_CROSS_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
            ("Horizontal bars (Interactive)", WITMOD_WTF_MODE_VALUE, base_flags | ModeFlags::HAS_DIRECTION_UD),
            ("Ripple random", WITMOD_RIPPLE_RANDOM_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
            ("Running line", WITMOD_RUNNING_LINE_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR),
            ("Fireworks (Interactive)", WITMOD_FIREWORK_MODE_VALUE, base_flags | ModeFlags::HAS_SPEED),
        ];

        let mut modes = Vec::with_capacity(effects.len());
        for &(ename, value, raw_flags) in effects {
            let flags = raw_flags | ModeFlags::HAS_BRIGHTNESS;
            let mut m = Mode {
                name: ename.to_string(),
                value,
                flags,
                ..Default::default()
            };
            if flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) && value != WITMOD_CONST_MODE_VALUE {
                m.color_mode = ModeColorMode::ModeSpecific;
                m.colors_min = 2;
                m.colors_max = 2;
                m.colors = vec![RgbColor::WHITE, RgbColor::BLACK];
            } else if flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
                m.color_mode = ModeColorMode::PerLed;
            } else {
                m.color_mode = ModeColorMode::ModeSpecific;
                m.colors_min = 1;
                m.colors_max = 1;
                m.colors = vec![RgbColor::WHITE];
            }
            if flags.contains(ModeFlags::HAS_SPEED) {
                m.speed_min = WITMOD_SPEED_MIN;
                m.speed_max = WITMOD_SPEED_MAX;
                m.speed = (WITMOD_SPEED_MAX - WITMOD_SPEED_MIN) / 2;
            }
            if flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                m.brightness_min = WITMOD_BRIGHTNESS_MIN;
                m.brightness_max = WITMOD_BRIGHTNESS_MAX;
                m.brightness = WITMOD_BRIGHTNESS_MAX;
            }
            modes.push(m);
        }

        let state = ControllerState {
            location: format!("HID: {}", info.path_str),
            name: dev_name.to_string(),
            vendor: "Witmod".to_string(),
            description: "Witmod Keyboard Device".to_string(),
            serial: info.serial_number.clone(),
            device_type: DeviceType::Keyboard,
            modes,
            ..Default::default()
        };

        let mut ctrl = Self {
            dev,
            keyboard_size: KeyboardSize::Tkl,
            state,
        };
        ctrl.read_device_info();
        ctrl.setup_zones();
        ctrl
    }

    fn read_device_info(&mut self) {
        let mut usb_buf = [0u8; WITMOD_PACKET_DATA_LENGTH];
        usb_buf[0] = 0x01;
        usb_buf[1] = WITMOD_INFO_COMMAND;
        let _ = self.dev.write(&usb_buf);

        for _ in 0..WITMOD_INFO_RETRIES {
            let mut reply = [0u8; WITMOD_PACKET_DATA_LENGTH];
            match self.dev.read_timeout(&mut reply, WITMOD_INFO_TIMEOUT) {
                Ok(n) if n > 0 => {
                    if reply[0] != 0x01 || reply[1] != WITMOD_INFO_COMMAND {
                        continue;
                    }
                    let slice = &reply[2..];
                    let Some(st) = slice.iter().position(|&b| b > b' ') else {
                        continue;
                    };
                    let end = slice[st..].iter().position(|&b| b == 0).map(|p| st + p).unwrap_or(slice.len());
                    let Ok(info_str) = std::str::from_utf8(&slice[st..end]) else {
                        continue;
                    };
                    if let Some(vpos) = info_str.rfind('V') {
                        self.state.version = info_str[vpos..].to_string();
                    }
                    if info_str.contains(WITMOD_MODEL_GK8120) {
                        self.keyboard_size = KeyboardSize::Full;
                        self.state.name = "Witmod GK8120".to_string();
                    } else if info_str.contains(WITMOD_MODEL_GK8110) {
                        self.keyboard_size = KeyboardSize::Tkl;
                        self.state.name = "Witmod GK8110".to_string();
                    }
                    return;
                }
                _ => break,
            }
        }
    }

    fn setup_zones(&mut self) {
        let (offsets, matrix_width) = if self.keyboard_size == KeyboardSize::Full {
            (GK8120_OFFSETS, GK8120_WIDTH)
        } else {
            (GK8110_OFFSETS, GK8110_WIDTH)
        };
        let kb = KeyboardLayoutManager::with_values(
            KeyboardLayout::AnsiQwerty,
            self.keyboard_size,
            LayoutValues {
                default_values: offsets.to_vec(),
                regional_overlay: HashMap::new(),
            },
        );
        let key_count = kb.get_key_count();
        self.state.leds = (0..key_count)
            .map(|i| Led {
                name: kb.get_key_name_at(i).to_string(),
                value: kb.get_key_value_at(i),
            })
            .collect();
        self.state.zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: key_count as u32,
            leds_max: key_count as u32,
            leds_count: key_count as u32,
            start_idx: 0,
            matrix_map: Some(kb.get_key_map_sized(
                KeyboardMapFillType::Count,
                WITMOD_MATRIX_HEIGHT,
                matrix_width,
            )),
            segments: Vec::new(),
            flags: 0,
        }];
        self.state.setup_colors();
    }

    fn get_direction(dir: ModeDirection) -> u8 {
        match dir {
            ModeDirection::Left => 0x00,
            ModeDirection::Right => 0x01,
            ModeDirection::Up => 0x02,
            ModeDirection::Down => 0x03,
            ModeDirection::Horizontal => 0x04,
            ModeDirection::Vertical => 0x05,
            _ => 0x00,
        }
    }

    fn get_direction_round(dir: ModeDirection) -> u8 {
        match dir {
            ModeDirection::Left => 0x07,
            ModeDirection::Right => 0x06,
            _ => 0x00,
        }
    }
}

impl RgbController for WitmodKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut usb_buf = [0u8; WITMOD_PACKET_DATA_LENGTH * 8];
        for (i, &c) in self.state.colors.iter().enumerate() {
            let offset = self.state.leds[i].value as usize;
            if offset >= 1 && offset + 1 < usb_buf.len() {
                usb_buf[offset - 1] = c.r();
                usb_buf[offset] = c.g();
                usb_buf[offset + 1] = c.b();
            }
        }
        for i in 0..8usize {
            let mut packet = [0u8; WITMOD_PACKET_DATA_LENGTH];
            packet[0] = 0x01;
            packet[1] = 0x0F;
            packet[4] = i as u8;
            packet[5] = if i == 7 { 0x12 } else { 0x36 };
            packet[6..].copy_from_slice(&usb_buf[i * WITMOD_PACKET_DATA_LENGTH + 6..(i + 1) * WITMOD_PACKET_DATA_LENGTH]);
            let _ = self.dev.write(&packet);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let mut usb_buf = [0u8; WITMOD_PACKET_DATA_LENGTH];
        usb_buf[0] = 0x01;
        usb_buf[1] = 0x07;
        usb_buf[6] = m.value as u8;
        usb_buf[7] = m.brightness as u8;
        usb_buf[8] = m.speed as u8;

        if (m.colors_max == 1 || m.colors_max == 2) && !m.colors.is_empty() {
            usb_buf[9] = m.colors[0].r();
            usb_buf[10] = m.colors[0].g();
            usb_buf[11] = m.colors[0].b();
        }
        if m.colors_max == 2 && m.color_mode != ModeColorMode::Random && m.colors.len() >= 2 {
            usb_buf[12] = m.colors[1].r();
            usb_buf[13] = m.colors[1].g();
            usb_buf[14] = m.colors[1].b();
        }
        usb_buf[15] = if m.value == WITMOD_RADAR_MODE_VALUE || m.value == WITMOD_RUNNING_LINE_MODE_VALUE {
            Self::get_direction_round(m.direction)
        } else {
            Self::get_direction(m.direction)
        };
        usb_buf[16] = u8::from(m.color_mode == ModeColorMode::Random);
        let _ = self.dev.write(&usb_buf);
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const WITMOD_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(WITMOD_VID), Some(WITMOD_KEYBOARD_PID))];

pub fn witmod_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(WitmodKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] =
    &[HidMatch::iface(WITMOD_VID, WITMOD_KEYBOARD_PID, 2)];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Witmod Keyboard",
        witmod_detector(DETECTOR_MATCHES[0], "Witmod Keyboard"),
    );
    rm.register_usb_hid_udev_ids("WitmodKeyboardController", WITMOD_UDEV_IDS);
}
