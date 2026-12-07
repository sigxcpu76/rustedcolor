use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const A4_TECH_VID: u16 = 0x09DA;
pub const BLOODY_B820R_PID: u16 = 0xFA10;
pub const BLOODY_W60_PRO_PID: u16 = 0x37EA;
pub const BLOODY_W70_MAX_PID: u16 = 0x79EF;
pub const BLOODY_W90_MAX_PID: u16 = 0x3666;
pub const BLOODY_W90_PRO_PID: u16 = 0x39B6;
pub const BLOODY_MP_50RS_PID: u16 = 0xFA60;

pub const BLOODY_B820R_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Bloody B820R",
    A4_TECH_VID,
    BLOODY_B820R_PID,
    2,
    0xFF52,
    0x0210,
)];

pub const BLOODY_MOUSE_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::ipu("Bloody W60 Pro", A4_TECH_VID, BLOODY_W60_PRO_PID, 2, 0xFF33, 0x0529),
    HidMatchSpec::ipu("Bloody W70 Max", A4_TECH_VID, BLOODY_W70_MAX_PID, 2, 0xFF33, 0x0518),
    HidMatchSpec::ipu("Bloody W90 Max", A4_TECH_VID, BLOODY_W90_MAX_PID, 2, 0xFF33, 0x053D),
    HidMatchSpec::ipu("Bloody W90 Pro", A4_TECH_VID, BLOODY_W90_PRO_PID, 2, 0xFF33, 0x054D),
    HidMatchSpec::ipu("Bloody MP 50RS", A4_TECH_VID, BLOODY_MP_50RS_PID, 2, 0xFFF2, 0x6009),
];

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const B820R_MATRIX_MAP: [u32; 6 * 21] = [
    0,  NA, 1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, NA, NA,  NA,  NA,  13, 14,  15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,  32,  33,  34, 35,  36,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52,  53,  54,  55, 56,  57,
    58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, NA, NA, NA,  NA,  71,  72, 73,  NA,
    74, NA, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, NA, NA, 86,  NA,  87,  88, 89,  90,
    91, 92, 93, 94, NA, NA, NA, NA, NA, NA, 95, 96, 97, 98, 99, 100, 101, 102, NA, 103, NA,
];

const B820R_LED_NAMES: [&str; 104] = [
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
    KEY_EN_ANSI_ENTER, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_LEFT_SHIFT,
    KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA,
    KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1,
    KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER, KEY_EN_LEFT_CONTROL,
    KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION,
    KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
    KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

pub struct BloodyB820RController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl BloodyB820RController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "A4Tech".to_string(),
                description: "A4Tech Bloody Keyboard".to_string(),
                serial,
                location,
                device_type: DeviceType::Keyboard,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 0x01,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![Zone {
                    name: ZONE_EN_KEYBOARD.to_string(),
                    zone_type: ZoneType::Matrix,
                    start_idx: 0,
                    leds_count: 104,
                    leds_min: 104,
                    leds_max: 104,
                    matrix_map: Some(make_matrix_map(6, 21, &B820R_MATRIX_MAP)),
                    ..Default::default()
                }],
                leds: B820R_LED_NAMES
                    .iter()
                    .enumerate()
                    .map(|(i, &n)| Led {
                        name: n.to_string(),
                        value: i as u32,
                    })
                    .collect(),
                colors: vec![RgbColor::BLACK; 104],
                ..Default::default()
            },
        };
        ctrl.send_control_packet(0x01)?;
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_control_packet(&self, data: u8) -> Result<()> {
        let mut buf = [0u8; 64];
        buf[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x01]);
        self.dev.send_feature_report(&buf)?;

        buf[3] = 0x00;
        buf[8] = data;
        self.dev.send_feature_report(&buf)
    }
}

impl Drop for BloodyB820RController {
    fn drop(&mut self) {
        let _ = self.send_control_packet(0x00);
    }
}

impl RgbController for BloodyB820RController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut r1 = [0u8; 64];
        let mut r2 = [0u8; 64];
        let mut g1 = [0u8; 64];
        let mut g2 = [0u8; 64];
        let mut b1 = [0u8; 64];
        let mut b2 = [0u8; 64];

        r1[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x07]);
        r2[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x08]);
        g1[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x09]);
        g2[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x0A]);
        b1[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x0B]);
        b2[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x0C]);

        for (i, &c) in self.state.colors.iter().take(104).enumerate() {
            let idx = 6 + (i % 58);
            if i < 58 {
                r1[idx] = c.r();
                g1[idx] = c.g();
                b1[idx] = c.b();
            } else {
                r2[idx] = c.r();
                g2[idx] = c.g();
                b2[idx] = c.b();
            }
        }

        self.dev.send_feature_report(&r1)?;
        self.dev.send_feature_report(&r2)?;
        self.dev.send_feature_report(&g1)?;
        self.dev.send_feature_report(&g2)?;
        self.dev.send_feature_report(&b1)?;
        self.dev.send_feature_report(&b2)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct BloodyMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl BloodyMouseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        pid: u16,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let layout: &[(&str, &[u8])] = match pid {
            BLOODY_W60_PRO_PID => &[
                ("Scroll Wheel", &[14]),
                ("Mid Line", &[0, 1, 2, 9, 3, 4, 5, 6]),
                ("Logo", &[10]),
                ("Rear", &[8, 7, 13, 12, 11]),
            ],
            BLOODY_MP_50RS_PID => &[("Mouse Pad", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9])],
            _ => &[
                ("Scroll Wheel", &[14]),
                ("Logo", &[7]),
                ("Rear", &[13, 12, 11, 10, 9, 8, 6, 5, 4, 3, 2, 1, 0]),
            ],
        };

        let mut zones = Vec::with_capacity(layout.len());
        let mut leds = Vec::new();
        let mut start_idx = 0usize;
        for &(zname, zleds) in layout {
            let single = zleds.len() == 1;
            zones.push(Zone {
                name: zname.to_string(),
                zone_type: if single {
                    ZoneType::Single
                } else {
                    ZoneType::Linear
                },
                start_idx,
                leds_count: zleds.len() as u32,
                leds_min: zleds.len() as u32,
                leds_max: zleds.len() as u32,
                ..Default::default()
            });
            for (i, &val) in zleds.iter().enumerate() {
                leds.push(Led {
                    name: if single {
                        format!("{zname} LED")
                    } else {
                        format!("{zname} LED {i}")
                    },
                    value: val as u32,
                });
            }
            start_idx += zleds.len();
        }

        let mut init_buf = [0u8; 64];
        init_buf[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x01]);
        dev.send_feature_report(&init_buf)?;
        init_buf[3] = 0x00;
        init_buf[8] = 0x01;
        dev.send_feature_report(&init_buf)?;

        let device_type = if pid == BLOODY_MP_50RS_PID {
            DeviceType::Mousemat
        } else {
            DeviceType::Mouse
        };

        let colors_len = leds.len();
        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Bloody".to_string(),
                description: "Controller compatible with the Bloody W60 Pro and MP 50RS".to_string(),
                serial,
                location,
                device_type,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 0x01,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones,
                leds,
                colors: vec![RgbColor::BLACK; colors_len],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }
}

impl RgbController for BloodyMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 64];
        buf[0..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x02]);
        for (i, &c) in self.state.colors.iter().enumerate() {
            let led_slot = self.state.leds[i].value as usize;
            let offset = 3 * led_slot + 8;
            if offset + 2 < buf.len() {
                buf[offset] = c.r();
                buf[offset + 1] = c.g();
                buf[offset + 2] = c.b();
            }
        }
        self.dev.send_feature_report(&buf)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_bloody_b820r(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, BLOODY_B820R_SPECS, |dev, info, spec| {
        match BloodyB820RController::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}

pub fn detect_bloody_mouse(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, BLOODY_MOUSE_SPECS, |dev, info, spec| {
        match BloodyMouseController::open(
            dev,
            info.product_id,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
