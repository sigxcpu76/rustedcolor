use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const EVGA_USB_VID: u16 = 0x3842;
pub const EVGA_Z15_ANSI_PID: u16 = 0x2608;
pub const EVGA_Z15_ISO_PID: u16 = 0x260E;
pub const EVGA_Z20_ANSI_PID: u16 = 0x260A;
pub const EVGA_Z20_UK_PID: u16 = 0x2610;
pub const EVGA_X20_WIRED_PID: u16 = 0x2420;
pub const EVGA_X20_WIRELESS_PID: u16 = 0x2402;
pub const EVGA_X12_PID: u16 = 0x2422;

pub const EVGA_KB_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::ipu("EVGA Z15 Keyboard", EVGA_USB_VID, EVGA_Z15_ISO_PID, 1, 0x08, 0x4B),
    HidMatchSpec::ipu("EVGA Z15 Keyboard", EVGA_USB_VID, EVGA_Z15_ANSI_PID, 1, 0x08, 0x4B),
    HidMatchSpec::ipu("EVGA Z20 Keyboard", EVGA_USB_VID, EVGA_Z20_ANSI_PID, 1, 0x08, 0x4B),
    HidMatchSpec::ipu("EVGA Z20 Keyboard", EVGA_USB_VID, EVGA_Z20_UK_PID, 1, 0x08, 0x4B),
];

pub const EVGA_X20_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::ipu("EVGA X20 Gaming Mouse", EVGA_USB_VID, EVGA_X20_WIRED_PID, 2, 0xFFFF, 0),
    HidMatchSpec::ipu("EVGA X20 USB Receiver", EVGA_USB_VID, EVGA_X20_WIRELESS_PID, 2, 0xFFFF, 0),
];

pub const EVGA_X12_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "EVGA X12 Gaming Mouse",
    EVGA_USB_VID,
    EVGA_X12_PID,
    1,
    0x0008,
    0x004B,
)];

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const EVGA_KB_PACKET_MAP: [u8; 132] = [
    1,   2,   3,   4,   5,   6,   7,   8,   9,  10,
   11,  12,  13,  14,  15,  16,  22,  23,  24,  25,
   26,  27,  28,  29,  30,  31,  32,  33,  34,  35,
   36,  37,  38,  44,  45,  46,  47,  48,  49,  50,
   51,  52,  53,  54,  55,  56,  57,  58,  59,  60,
   66,  67,  68,  69,  70,  71,  72,  73,  74,  75,
   76,  77,  78,  83,  84,  85,  86,  87,  88,  89,
   90,  91,  92,  93,  94,  96, 103, 104, 105, 106,
  107, 108, 109, 110, 111, 112, 113,  39,  40,  41,
   42,  64, 101,  98,  99, 100,  79,  80,  81,  61,
   62,  63, 114, 115,  18,  19,  20, 118, 176, 177,
  178, 179, 180, 181, 182, 183, 184, 160, 161, 162,
  163, 164, 165, 166, 167, 168,   0,  21,  43,  65,
   82, 102,
];

#[rustfmt::skip]
const EVGA_KB_FULL_MATRIX_MAP: [u32; 6 * 21] = [
    0,  NA,   1,   2,   3,   4,   5,   6,   7,   8,   9,  10,  11,  12,  13,  14,  15, 104, 105, 106, 107,
   16,  17,  18,  19,  20,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,  87,  88,  89,  90,
   33,  34,  35,  36,  37,  38,  39,  40,  41,  42,  43,  44,  45,  46,  47,  48,  49,  99, 100, 101,  91,
   50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,  NA,  NA,  NA,  NA,  96,  97,  98,  NA,
   63,  NA,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  NA,  NA,  75,  NA,  93,  94,  95,  92,
   76,  77,  78,  NA,  NA,  NA,  79,  NA,  NA,  NA,  80,  81,  82,  83,  84,  85,  86, 102,  NA, 103,  NA,
];

const EVGA_KB_LED_NAMES: [&str; 132] = [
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
    KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW,
    KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE,
    KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS, KEY_EN_NUMPAD_PLUS, KEY_EN_NUMPAD_ENTER,
    KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5,
    KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_0,
    KEY_EN_NUMPAD_PERIOD, KEY_EN_MEDIA_PREVIOUS, KEY_EN_MEDIA_PLAY_PAUSE, KEY_EN_MEDIA_NEXT,
    KEY_EN_MEDIA_MUTE, "Key: Right LED 1", "Key: Right LED 2", "Key: Right LED 3",
    "Key: Right LED 4", "Key: Right LED 5", "Key: Right LED 6", "Key: Right LED 7",
    "Key: Right LED 8", "Key: Right LED 9", "Key: Left LED 1", "Key: Left LED 2",
    "Key: Left LED 3", "Key: Left LED 4", "Key: Left LED 5", "Key: Left LED 6",
    "Key: Left LED 7", "Key: Left LED 8", "Key: Left LED 9", "Key: Feature Button",
    "Key: Macro 1", "Key: Macro 2", "Key: Macro 3", "Key: Macro 4", "Key: Macro 5",
];

const EVGA_KB_MODE_STATIC: i32 = 0x01;
const EVGA_KB_MODE_BREATHING: i32 = 0x02;
const EVGA_KB_MODE_PULSE: i32 = 0x03;
const EVGA_KB_MODE_SPIRAL: i32 = 0x04;
const EVGA_KB_MODE_RAINBOW: i32 = 0x05;
const EVGA_KB_MODE_STAR: i32 = 0x06;
const EVGA_KB_MODE_TRIGGER: i32 = 0x07;
const EVGA_KB_MODE_DIRECT: i32 = 0xFF;

const EVGA_KB_DIRECTION_MAP: [[u8; 4]; 8] = [
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [1, 0, 0, 0],
    [3, 2, 0, 1],
    [0, 0, 0, 0],
    [0, 1, 2, 0],
];

const RAINBOW_DEFAULT_COLORS: [RgbColor; 7] = [
    RgbColor::RED,
    RgbColor::from_rgb(255, 140, 0),
    RgbColor::YELLOW,
    RgbColor::GREEN,
    RgbColor::BLUE,
    RgbColor::from_rgb(148, 0, 211),
    RgbColor::MAGENTA,
];

pub struct EVGAKeyboardController {
    dev: Box<dyn HidTransport>,
    current_mode: i32,
    state: ControllerState,
}

impl EVGAKeyboardController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        pid: u16,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.into(),
            zone_type: ZoneType::Matrix,
            start_idx: 0,
            leds_count: 108,
            leds_min: 108,
            leds_max: 108,
            matrix_map: Some(make_matrix_map(6, 21, &EVGA_KB_FULL_MATRIX_MAP)),
            ..Default::default()
        }];
        if pid == EVGA_Z20_ANSI_PID || pid == EVGA_Z20_UK_PID {
            zones.push(Zone {
                name: "Right Side LEDs".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 108,
                leds_count: 9,
                leds_min: 9,
                leds_max: 9,
                matrix_map: Some(make_matrix_map(1, 9, &[0, 1, 2, 3, 4, 5, 6, 7, 8])),
                ..Default::default()
            });
            zones.push(Zone {
                name: "Left Side LEDs".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 117,
                leds_count: 9,
                leds_min: 9,
                leds_max: 9,
                matrix_map: Some(make_matrix_map(1, 9, &[0, 1, 2, 3, 4, 5, 6, 7, 8])),
                ..Default::default()
            });
            zones.push(Zone {
                name: "Macro Keys".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 126,
                leds_count: 6,
                leds_min: 6,
                leds_max: 6,
                matrix_map: Some(make_matrix_map(1, 6, &[0, 1, 2, 3, 4, 5])),
                ..Default::default()
            });
        }

        let total_leds: usize = zones.iter().map(|z| z.leds_count as usize).sum();
        let leds = (0..total_leds)
            .map(|i| Led {
                name: EVGA_KB_LED_NAMES[i].into(),
                value: i as u32,
            })
            .collect();

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: EVGA_KB_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: EVGA_KB_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                colors_min: 1,
                colors_max: 1,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: EVGA_KB_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                colors_min: 1,
                colors_max: 2,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0x64,
                speed_max: 0x05,
                speed: 0x32,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: EVGA_KB_MODE_PULSE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                colors_min: 2,
                colors_max: 7,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0x64,
                speed_max: 0x05,
                speed: 0x32,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 7],
                ..Default::default()
            },
            Mode {
                name: "Spiral".into(),
                value: EVGA_KB_MODE_SPIRAL,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                colors_min: 7,
                colors_max: 7,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0x64,
                speed_max: 0x05,
                speed: 0x32,
                color_mode: ModeColorMode::ModeSpecific,
                colors: RAINBOW_DEFAULT_COLORS.to_vec(),
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: EVGA_KB_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                colors_min: 3,
                colors_max: 7,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0x3E,
                speed_max: 0x05,
                speed: 0x32,
                color_mode: ModeColorMode::ModeSpecific,
                colors: RAINBOW_DEFAULT_COLORS.to_vec(),
                ..Default::default()
            },
            Mode {
                name: "Star Shining".into(),
                value: EVGA_KB_MODE_STAR,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0x64,
                speed_max: 0x05,
                speed: 0x32,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Typing Lighting".into(),
                value: EVGA_KB_MODE_TRIGGER,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                colors_min: 1,
                colors_max: 7,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0x64,
                speed_max: 0x05,
                speed: 0x32,
                color_mode: ModeColorMode::ModeSpecific,
                colors: RAINBOW_DEFAULT_COLORS.to_vec(),
                ..Default::default()
            },
        ];

        let ctrl = Self {
            dev,
            current_mode: 0,
            state: ControllerState {
                name: name.into(),
                vendor: "EVGA".into(),
                description: "EVGA Keyboard Device".into(),
                serial,
                location,
                device_type: DeviceType::Keyboard,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones,
                leds,
                colors: vec![RgbColor::BLACK; total_leds],
                ..Default::default()
            },
        };
        ctrl.set_sleep_time()?;
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn checksum(data: &[u8]) -> u8 {
        data.iter().fold(0u8, |acc, &b| acc.wrapping_sub(b))
    }

    fn set_sleep_time(&self) -> Result<()> {
        let mut buf1 = [0u8; 136];
        buf1[0..9].copy_from_slice(&[0x07, 0xEA, 0x02, 0x1B, 0x00, 0x00, 0x00, 0xFE, 0x02]);
        self.dev.send_feature_report(&buf1)?;

        let mut buf2 = [0u8; 136];
        buf2[0..4].copy_from_slice(&[0x07, 0xEA, 0x02, 0x03]);
        buf2[7] = Self::checksum(&buf2[8..]);
        self.dev.send_feature_report(&buf2)
    }

    fn set_hw_modes(&self) -> Result<()> {
        let mut buf = [0u8; 792];
        buf[0..3].copy_from_slice(&[0x06, 0xEA, 0x02]);
        self.dev.send_feature_report(&buf)
    }

    fn fill_colours(dst: &mut [u8], brightness: u8, colors: &[RgbColor]) {
        for (i, &c) in colors.iter().enumerate() {
            let off = i * 4;
            if off + 3 < dst.len() {
                dst[off] = brightness;
                dst[off + 1] = c.r();
                dst[off + 2] = c.g();
                dst[off + 3] = c.b();
            }
        }
    }
}

impl RgbController for EVGAKeyboardController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 792];
        buf[0..4].copy_from_slice(&[0x06, 0xEA, 0x02, 0x01]);
        for (i, &c) in self.state.colors.iter().take(EVGA_KB_PACKET_MAP.len()).enumerate() {
            let offset = 8 + (EVGA_KB_PACKET_MAP[i] as usize) * 4;
            if offset + 3 < buf.len() {
                buf[offset] = 255;
                buf[offset + 1] = c.r();
                buf[offset + 2] = c.g();
                buf[offset + 3] = c.b();
            }
        }
        buf[7] = Self::checksum(&buf[8..]);
        self.dev.send_feature_report(&buf)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = self.state.modes[self.state.active_mode].clone();
        if self.current_mode == EVGA_KB_MODE_DIRECT {
            self.set_hw_modes()?;
        }
        self.current_mode = m.value;
        if m.value == EVGA_KB_MODE_DIRECT {
            return Ok(());
        }

        self.set_hw_modes()?;
        let dir_idx = (m.direction as usize).min(3);
        let direction = EVGA_KB_DIRECTION_MAP[(m.value as usize).min(7)][dir_idx];

        let mut mode_buf = [0u8; 136];
        mode_buf[0..4].copy_from_slice(&[0x07, 0xEA, 0x02, 0x0C]);
        mode_buf[8] = m.value as u8;
        mode_buf[9] = direction;
        mode_buf[7] = Self::checksum(&mode_buf[8..]);
        self.dev.send_feature_report(&mode_buf)?;

        let mut col_buf = [0u8; 136];
        col_buf[0..4].copy_from_slice(&[0x07, 0xEA, 0x02, 0x0C]);
        let spd = m.speed as u16 * if m.value == EVGA_KB_MODE_TRIGGER { 10 } else { 100 };
        col_buf[3] = col_buf[3].wrapping_add(m.value as u8);
        col_buf[8] = 1 << 7;
        col_buf[24] = (spd & 0xFF) as u8;
        col_buf[25] = (spd >> 8) as u8;
        col_buf[26] = m.colors.len() as u8;

        match m.value {
            EVGA_KB_MODE_STATIC => Self::fill_colours(&mut col_buf[24..], m.brightness as u8, &m.colors),
            EVGA_KB_MODE_BREATHING => {
                for (i, &c) in m.colors.iter().take(2).enumerate() {
                    let off = 26 + i * 5;
                    col_buf[off] = 0x0A;
                    col_buf[off + 1] = m.brightness as u8;
                    col_buf[off + 2] = c.r();
                    col_buf[off + 3] = c.g();
                    col_buf[off + 4] = c.b();
                }
            }
            EVGA_KB_MODE_PULSE => {
                col_buf[27] = 0x0A;
                col_buf[28] = 0x0A;
                col_buf[29] = 0xFF;
                Self::fill_colours(&mut col_buf[33..], m.brightness as u8, &m.colors);
            }
            EVGA_KB_MODE_SPIRAL => {
                col_buf[11] = direction;
                Self::fill_colours(&mut col_buf[27..], m.brightness as u8, &m.colors);
            }
            EVGA_KB_MODE_RAINBOW => {
                col_buf[12] = direction;
                Self::fill_colours(&mut col_buf[27..], m.brightness as u8, &m.colors);
            }
            EVGA_KB_MODE_TRIGGER => {
                col_buf[3] = col_buf[3].wrapping_sub(1);
                col_buf[12] = direction;
                Self::fill_colours(&mut col_buf[27..], m.brightness as u8, &m.colors);
            }
            EVGA_KB_MODE_STAR => {
                col_buf[3] = col_buf[3].wrapping_add(1);
                col_buf[26] = m.brightness as u8;
            }
            _ => {}
        }

        col_buf[7] = Self::checksum(&col_buf[8..]);
        self.dev.send_feature_report(&col_buf)
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let mut buf = [0u8; 17];
        buf[0..4].copy_from_slice(&[0x04, 0xEA, 0x02, 0x12]);
        self.dev.send_feature_report(&buf)
    }
}

pub struct EVGAMouseController {
    dev: Box<dyn HidTransport>,
    connection_type: u8,
    led_modes: [u8; 3],
    state: ControllerState,
}

impl EVGAMouseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        connection_type: u8,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let modes = vec![
            Mode {
                name: "Static".into(),
                value: 1,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 2,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::GREEN, RgbColor::BLUE],
                speed_min: 0,
                speed_max: 100,
                speed: 100,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: 3,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 0,
                speed_max: 100,
                speed: 100,
                colors: RAINBOW_DEFAULT_COLORS.to_vec(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Pulse".into(),
                value: 4,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 2,
                colors_max: 7,
                colors: RAINBOW_DEFAULT_COLORS.to_vec(),
                speed_min: 0,
                speed_max: 100,
                speed: 100,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Trigger".into(),
                value: 6,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                colors_min: 7,
                colors_max: 7,
                colors: RAINBOW_DEFAULT_COLORS.to_vec(),
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: name.into(),
            vendor: "EVGA".into(),
            description: "EVGA Mouse Device".into(),
            serial,
            location,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: ["Front", "Scroll Wheel", "Logo"]
                .iter()
                .enumerate()
                .map(|(i, &z)| Zone {
                    name: z.into(),
                    zone_type: ZoneType::Single,
                    start_idx: i,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    ..Default::default()
                })
                .collect(),
            leds: ["Front LED", "Scroll Wheel LED", "Back LED"]
                .iter()
                .enumerate()
                .map(|(i, &n)| Led {
                    name: n.into(),
                    value: i as u32,
                })
                .collect(),
            colors: vec![RgbColor::BLACK; 3],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self {
            dev,
            connection_type,
            led_modes: [1; 3],
            state,
        })
    }

    fn set_hw_mode(&mut self, mode: u8, index: usize) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[4] = 0x1D;
        buf[5] = 0x02;
        buf[6] = 0x81;
        buf[7] = 0x01;
        buf[8] = index as u8;
        buf[9] = mode;
        self.dev.send_feature_report(&buf)?;
        self.led_modes[index] = mode;
        let _ = self.dev.get_feature_report(&mut buf);
        Ok(())
    }

    fn set_led(
        &self,
        index: u8,
        brightness: u8,
        speed: u8,
        colors: &[RgbColor],
        activate: bool,
    ) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[3] = self.connection_type;
        buf[4] = 0x1D;
        buf[5] = 0x02;
        buf[7] = 0x02;
        if activate {
            buf[1] = 0xA1;
        }
        buf[8] = index;
        buf[9] = self.led_modes[2];
        buf[10] = brightness;
        buf[11] = speed;
        let count = colors.len().min(7);
        buf[14] = count as u8;
        for (i, &c) in colors.iter().take(count).enumerate() {
            buf[15 + i * 3] = c.r();
            buf[16 + i * 3] = c.g();
            buf[17 + i * 3] = c.b();
        }
        self.dev.send_feature_report(&buf)?;
        let _ = self.dev.get_feature_report(&mut buf);
        Ok(())
    }
}

impl RgbController for EVGAMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        for (i, &c) in self.state.colors.iter().enumerate() {
            self.set_led(i as u8, m.brightness as u8, m.speed as u8, &[c], false)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if let Some(&c) = self.state.colors.get(zone_idx) {
            self.set_led(
                zone_idx as u8,
                m.brightness as u8,
                m.speed as u8,
                &[c],
                false,
            )?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.device_update_zone_leds(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = self.state.modes[self.state.active_mode].clone();
        for idx in 0..3 {
            self.set_hw_mode(m.value as u8, idx)?;
        }
        let temp_colors = if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) || m.value == 3 {
            m.colors
        } else {
            self.state.colors.clone()
        };
        for idx in 0..3u8 {
            self.set_led(idx, m.brightness as u8, m.speed as u8, &temp_colors, false)?;
            if m.value == 2 {
                self.set_led(idx, m.brightness as u8, m.speed as u8, &temp_colors, true)?;
            }
        }
        Ok(())
    }
}

const EVGA_X12_LED_TO_SLOT: [usize; 3] = [0, 2, 3]; // Head Left, Wheel, Logo

pub struct EVGAX12Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl EVGAX12Controller {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let zone_names = ["Side", "Scroll Wheel", "Logo"];
        let zones = zone_names
            .iter()
            .enumerate()
            .map(|(i, &z)| Zone {
                name: z.into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            })
            .collect();
        let leds = zone_names
            .iter()
            .enumerate()
            .map(|(i, &z)| Led {
                name: format!("{z} LED"),
                value: i as u32,
            })
            .collect();

        let state = ControllerState {
            name: name.into(),
            vendor: "EVGA".into(),
            description: "EVGA X12 Gaming Mouse".into(),
            serial,
            location,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Direct".into(),
                    value: 1,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Off".into(),
                    value: 0,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
            ],
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; 3],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn set_mode_report(&self, mode: u8) -> Result<()> {
        let mut pkt = [0u8; 40];
        pkt[0] = 0x07;
        pkt[1] = 0xEA;
        pkt[2] = 0x02;
        pkt[3] = 0x01;
        for &slot in &EVGA_X12_LED_TO_SLOT {
            pkt[4 + slot] = mode;
        }
        self.dev.send_feature_report(&pkt)
    }

    fn set_static_report(&self, colors: &[RgbColor], brightness: u8) -> Result<()> {
        let mut pkt = [0u8; 40];
        pkt[0] = 0x07;
        pkt[1] = 0xEA;
        pkt[2] = 0x02;
        pkt[3] = 0x02;
        for slot in 0..4 {
            pkt[20 + slot] = 0x01;
        }
        for (i, &slot) in EVGA_X12_LED_TO_SLOT.iter().enumerate() {
            let off = 4 + slot * 4;
            let c = colors.get(i).copied().unwrap_or(RgbColor::BLACK);
            pkt[off] = brightness;
            pkt[off + 1] = c.r();
            pkt[off + 2] = c.g();
            pkt[off + 3] = c.b();
        }
        for _ in 0..3 {
            self.dev.send_feature_report(&pkt)?;
            let mut get_pkt = [0u8; 40];
            get_pkt[0] = 0x07;
            get_pkt[1] = 0xEA;
            get_pkt[2] = 0x01;
            get_pkt[3] = 0x02;
            let _ = self.dev.send_feature_report(&get_pkt);
            let mut reply = [0u8; 40];
            reply[0] = 0x07;
            if let Ok(40) = self.dev.get_feature_report(&mut reply)
                && reply[1] == 0xEA
                && reply[3] == 0x02
            {
                let matches = (0..4).all(|slot| {
                    let off = 4 + slot * 4;
                    pkt[off..off + 4] == reply[off..off + 4]
                });
                if matches {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

impl RgbController for EVGAX12Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let br = self.state.modes[0].brightness as u8;
        self.set_static_report(&self.state.colors, br)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0 {
            self.set_mode_report(0)
        } else {
            let br = self.state.modes[0].brightness as u8;
            self.set_static_report(&self.state.colors, br)?;
            self.set_mode_report(1)
        }
    }
}

pub fn detect_evga_keyboard(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, EVGA_KB_SPECS, |dev, info, spec| {
        match EVGAKeyboardController::open(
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

pub fn detect_evga_x20(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, EVGA_X20_SPECS, |dev, info, spec| {
        let conn_type = if info.product_id == EVGA_X20_WIRELESS_PID {
            2
        } else {
            0
        };
        match EVGAMouseController::open(
            dev,
            conn_type,
            spec.name,
            info.path_str.clone(),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}

pub fn detect_evga_x12(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, EVGA_X12_SPECS, |dev, info, spec| {
        match EVGAX12Controller::open(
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
