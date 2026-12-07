use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const ZET_BLADE_OPTICAL_VID: u16 = 0x2EA8;
const ZET_BLADE_OPTICAL_PID: u16 = 0x2125;

const ZET_BLADE_OPTICAL_HEADER_LEN: usize = 9;
const ZET_BLADE_OPTICAL_COLOR_LEN: usize = 4;
const ZET_BLADE_OPTICAL_KEY_OFFSET: usize = 0x80;

const ZET_BLADE_OPTICAL_SPEED_MIN: u32 = 0;
const ZET_BLADE_OPTICAL_SPEED_MAX: u32 = 4;
const ZET_BLADE_OPTICAL_SPEED_DEF: u32 = 2;
const ZET_BLADE_OPTICAL_BRIGHTNESS_MIN: u32 = 0;
const ZET_BLADE_OPTICAL_BRIGHTNESS_MAX: u32 = 4;
const ZET_BLADE_OPTICAL_BRIGHTNESS_DEF: u32 = 4;

const ZET_BLADE_OPTICAL_MODE_OFF: i32 = 0x01;
const ZET_BLADE_OPTICAL_MODE_CUSTOM: i32 = 0x1C;
const ZET_BLADE_OPTICAL_MODE_STATIC: i32 = 0x02;
const ZET_BLADE_OPTICAL_MODE_BREATHING: i32 = 0x03;
const ZET_BLADE_OPTICAL_MODE_ON_PRESS: i32 = 0x04;
const ZET_BLADE_OPTICAL_MODE_RAINDROP: i32 = 0x05;
const ZET_BLADE_OPTICAL_MODE_RIPPLE: i32 = 0x06;
const ZET_BLADE_OPTICAL_MODE_LASER: i32 = 0x07;
const ZET_BLADE_OPTICAL_MODE_WAVES: i32 = 0x08;
const ZET_BLADE_OPTICAL_MODE_RAIN: i32 = 0x09;
const ZET_BLADE_OPTICAL_MODE_SPECTRUM: i32 = 0x0A;
const ZET_BLADE_OPTICAL_MODE_SURFING_RIGHT: i32 = 0x0B;
const ZET_BLADE_OPTICAL_MODE_SURFING_CENTER: i32 = 0x0D;
const ZET_BLADE_OPTICAL_MODE_SURFING_CROSS: i32 = 0x0F;
const ZET_BLADE_OPTICAL_MODE_ROTATE_MARQUEE: i32 = 0x0C;
const ZET_BLADE_OPTICAL_MODE_TRAFFIC: i32 = 0x0E;
const ZET_BLADE_OPTICAL_MODE_GRADIENT: i32 = 0x15;

const ZET_NA: u32 = 0xFFFF_FFFF;

static SKIP_INDICES: [usize; 22] = [
    1, 17, 18, 19, 20, 75, 77, 78, 79, 83, 85, 96, 98, 100, 108, 109, 111, 112, 113, 116, 123, 125,
];

static MATRIX_MAP: [u32; 6 * 22] = [
    0,  ZET_NA, 1,  2,      3,      4,      5,      6,  7,      8,      9,      10, 11, 12,     ZET_NA, 13,     14,     15,     ZET_NA, ZET_NA, ZET_NA, ZET_NA,
    16, 17,     18, 19,     20,     21,     22,     23, 24,     25,     26,     27, 28, 29,     ZET_NA, 30,     31,     32,     33,     34,     35,     36,
    37, ZET_NA, 38, 39,     40,     41,     42,     43, 44,     45,     46,     47, 48, 49,     50,     51,     52,     53,     54,     55,     56,     57,
    58, ZET_NA, 59, 60,     61,     62,     63,     64, 65,     66,     67,     68, 69, 70,     ZET_NA, ZET_NA, ZET_NA, ZET_NA, 71,     72,     73,     ZET_NA,
    74, ZET_NA, ZET_NA, 75, 76,     77,     78,     79, 80,     81,     82,     83, 84, 85,     ZET_NA, ZET_NA, 86,     ZET_NA, 87,     88,     89,     90,
    91, 92,     93, ZET_NA, ZET_NA, ZET_NA, ZET_NA, 94, ZET_NA, ZET_NA, ZET_NA, 95, 96, 97,     98,     99,     100,    101,    102,    ZET_NA, 103,    ZET_NA,
];

static LED_NAMES: [&str; 104] = [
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
    KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW,
    KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

pub struct ZETBladeOpticalController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl ZETBladeOpticalController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let rand_color_mode = |name: &str, value: i32| Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::Random,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK],
            brightness_min: ZET_BLADE_OPTICAL_BRIGHTNESS_MIN,
            brightness_max: ZET_BLADE_OPTICAL_BRIGHTNESS_MAX,
            brightness: ZET_BLADE_OPTICAL_BRIGHTNESS_DEF,
            speed_min: ZET_BLADE_OPTICAL_SPEED_MIN,
            speed_max: ZET_BLADE_OPTICAL_SPEED_MAX,
            speed: ZET_BLADE_OPTICAL_SPEED_DEF,
            ..Default::default()
        };

        let none_speed_mode = |name: &str, value: i32| Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::None,
            brightness_min: ZET_BLADE_OPTICAL_BRIGHTNESS_MIN,
            brightness_max: ZET_BLADE_OPTICAL_BRIGHTNESS_MAX,
            brightness: ZET_BLADE_OPTICAL_BRIGHTNESS_DEF,
            speed_min: ZET_BLADE_OPTICAL_SPEED_MIN,
            speed_max: ZET_BLADE_OPTICAL_SPEED_MAX,
            speed: ZET_BLADE_OPTICAL_SPEED_DEF,
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Custom".to_string(),
                value: ZET_BLADE_OPTICAL_MODE_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: ZET_BLADE_OPTICAL_BRIGHTNESS_MIN,
                brightness_max: ZET_BLADE_OPTICAL_BRIGHTNESS_MAX,
                brightness: ZET_BLADE_OPTICAL_BRIGHTNESS_DEF,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: ZET_BLADE_OPTICAL_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                brightness_min: ZET_BLADE_OPTICAL_BRIGHTNESS_MIN,
                brightness_max: ZET_BLADE_OPTICAL_BRIGHTNESS_MAX,
                brightness: ZET_BLADE_OPTICAL_BRIGHTNESS_DEF,
                speed: ZET_BLADE_OPTICAL_SPEED_DEF,
                ..Default::default()
            },
            rand_color_mode("Breathing", ZET_BLADE_OPTICAL_MODE_BREATHING),
            rand_color_mode("Reactive", ZET_BLADE_OPTICAL_MODE_ON_PRESS),
            rand_color_mode("Reactive Raindrop", ZET_BLADE_OPTICAL_MODE_RAINDROP),
            rand_color_mode("Reactive Ripple", ZET_BLADE_OPTICAL_MODE_RIPPLE),
            rand_color_mode("Reactive Laser", ZET_BLADE_OPTICAL_MODE_LASER),
            rand_color_mode("Waves", ZET_BLADE_OPTICAL_MODE_WAVES),
            none_speed_mode("Rain", ZET_BLADE_OPTICAL_MODE_RAIN),
            none_speed_mode("Spectrum Cycle", ZET_BLADE_OPTICAL_MODE_SPECTRUM),
            none_speed_mode("Rainbow Wave", ZET_BLADE_OPTICAL_MODE_SURFING_RIGHT),
            none_speed_mode("Rainbow Wave Center", ZET_BLADE_OPTICAL_MODE_SURFING_CENTER),
            none_speed_mode("Rainbow Wave Cross", ZET_BLADE_OPTICAL_MODE_SURFING_CROSS),
            none_speed_mode("Vortex", ZET_BLADE_OPTICAL_MODE_ROTATE_MARQUEE),
            none_speed_mode("Traffic", ZET_BLADE_OPTICAL_MODE_TRAFFIC),
            none_speed_mode("Gradient", ZET_BLADE_OPTICAL_MODE_GRADIENT),
            Mode {
                name: "Off".to_string(),
                value: ZET_BLADE_OPTICAL_MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                speed: ZET_BLADE_OPTICAL_SPEED_DEF,
                brightness: ZET_BLADE_OPTICAL_BRIGHTNESS_DEF,
                ..Default::default()
            },
        ];

        let zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 104,
            leds_max: 104,
            leds_count: 104,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 22,
                map: MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let leds = LED_NAMES
            .iter()
            .map(|&n| Led {
                name: n.to_string(),
                value: 0,
            })
            .collect();

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "ZET".to_string(),
            description: "ZET Blade Optical Keyboard Device".to_string(),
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

    fn prepare_header(packet: &mut [u8; 65], mode: u8, speed: u8, brightness: u8, color: u8) {
        packet[0x00] = 0x04;
        packet[0x01] = 0xAE;
        packet[0x02] = 0x01;
        packet[0x05] = mode;
        packet[0x06] = speed;
        packet[0x07] = brightness;
        packet[0x08] = color;
    }

    fn rgb_to_palette(red: u8, grn: u8, blu: u8) -> u8 {
        let mask = ((u8::from(blu > 127)) << 2) | ((u8::from(grn > 127)) << 1) | u8::from(red > 127);
        match mask {
            3 => 4,
            4 => 3,
            v => v,
        }
    }

    fn set_led_direct(&self, colors: &[RgbColor], brightness: u8) {
        let mut buf = [0u8; 65];
        Self::prepare_header(&mut buf, 0x1C, 0x02, brightness, 0xFF);

        let mut buf_idx = ZET_BLADE_OPTICAL_HEADER_LEN;
        let mut color_idx = 0usize;
        let mut skipped = 0usize;
        let mut skip_pos = 0usize;
        let mut ending_flag = false;

        while color_idx < colors.len() {
            if SKIP_INDICES[skip_pos] == color_idx + skipped {
                skip_pos = (skip_pos + 1) % SKIP_INDICES.len();
                skipped += 1;
                continue;
            }

            let c = colors[color_idx];
            buf[buf_idx] = (color_idx + skipped + ZET_BLADE_OPTICAL_KEY_OFFSET) as u8;
            buf[buf_idx + 1] = c.r();
            buf[buf_idx + 2] = c.g();
            buf[buf_idx + 3] = c.b();

            buf_idx += ZET_BLADE_OPTICAL_COLOR_LEN;
            color_idx += 1;
            let last_color = color_idx == colors.len();

            if (buf_idx + ZET_BLADE_OPTICAL_HEADER_LEN >= buf.len()) || last_color {
                if last_color && (buf_idx + ZET_BLADE_OPTICAL_COLOR_LEN < buf.len()) {
                    buf[buf_idx] = 0xFF;
                    ending_flag = true;
                }
                let _ = self.dev.write(&buf);
                buf.fill(0);
                buf_idx = ZET_BLADE_OPTICAL_HEADER_LEN;
                Self::prepare_header(&mut buf, 0x1C, 0x02, brightness, 0xFF);
            }
        }

        if !ending_flag {
            buf[buf_idx] = 0xFF;
            let _ = self.dev.write(&buf);
        }
    }
}

impl RgbController for ZETBladeOpticalController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.active_mode == 0 {
            let b = self.state.modes[self.state.active_mode].brightness as u8;
            self.set_led_direct(&self.state.colors, b);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value == ZET_BLADE_OPTICAL_MODE_CUSTOM {
            return Ok(());
        }
        let random = m.color_mode == ModeColorMode::Random || m.color_mode == ModeColorMode::None;
        let (r, g, b) = if m.color_mode == ModeColorMode::ModeSpecific && !m.colors.is_empty() {
            (m.colors[0].r(), m.colors[0].g(), m.colors[0].b())
        } else {
            (0, 0, 0)
        };
        let static_mode = m.value == ZET_BLADE_OPTICAL_MODE_STATIC;
        let mut color = Self::rgb_to_palette(r, g, b);
        let brightness = if static_mode && color == 0 { 0 } else { m.brightness as u8 };
        if static_mode && color > 0 {
            color -= 1;
        }
        if random {
            color = 0;
        }
        let mut buf = [0u8; 65];
        Self::prepare_header(&mut buf, m.value as u8, m.speed as u8, brightness, color);
        let _ = self.dev.write(&buf);
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const ZET_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(ZET_BLADE_OPTICAL_VID), Some(ZET_BLADE_OPTICAL_PID))];

pub fn zet_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(ZETBladeOpticalController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] =
    &[HidMatch::ip(ZET_BLADE_OPTICAL_VID, ZET_BLADE_OPTICAL_PID, 1, 0xFF00)];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "ZET Blade Optical",
        zet_detector(DETECTOR_MATCHES[0], "ZET Blade Optical"),
    );
    rm.register_usb_hid_udev_ids("ZETKeyboardController", ZET_UDEV_IDS);
}
