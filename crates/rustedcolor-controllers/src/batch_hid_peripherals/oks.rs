use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const OKS_VID: u16 = 0x1C4F;
pub const OKS_OPTICAL_RGB_PID: u16 = 0xEE88;

pub const OKS_SPECS: &[HidMatchSpec] = &[HidMatchSpec::iface(
    "OKS Optical Axis RGB",
    OKS_VID,
    OKS_OPTICAL_RGB_PID,
    1,
)];

const KB2_PACK_HEAD: u8 = 0x5C;
const KB2_HEAD_SIZE: usize = 4;
const KB2_PORT_SIZE: usize = 64 * 4;
const KB2_CMD_WRGB: u8 = 0x15;
const KB2_CMD_WLED: u8 = 0x17;

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const MATRIX_MAP_OPTICAL: [u32; 6 * 21] = [
    0,   NA,  2,   3,   4,   5,   6,   7,   8,   9,   10,  11,  12,  13,  14,  15,  16,  NA,  NA,  NA,  NA,
    21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,  33,  34,  35,  36,  37,  38,  39,  40,  41,
    42,  43,  44,  45,  46,  47,  48,  49,  50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,  62,
    63,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,  NA,  76,  NA,  NA,  NA,  80,  81,  82,  NA,
    84,  NA,  86,  87,  88,  89,  90,  91,  92,  93,  94,  95,  NA,  97,  NA,  99,  NA,  101, 102, 103, 104,
    105, 106, 107, NA,  NA,  NA,  111, NA,  NA,  NA,  115, 116, 117, 118, 119, 120, 121, 122, NA,  124, NA,
];

#[rustfmt::skip]
const MATRIX_MAP_KB87: [u32; 6 * 17] = [
    0,  NA, 2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, 13, 14, 15, 16,
    17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33,
    34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50,
    51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, NA, 64, NA, NA, NA,
    68, NA, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, NA, 81, NA, 83, NA,
    85, 86, 87, NA, NA, NA, 91, NA, NA, NA, 95, 96, 97, 98, 99, 100, 101,
];

#[rustfmt::skip]
const LED_NAMES_OPTICAL: [&str; 126] = [
    KEY_EN_ESCAPE, KEY_EN_UNUSED, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN, KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_UNUSED, KEY_EN_ANSI_ENTER, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_UNUSED,
    KEY_EN_LEFT_SHIFT, KEY_EN_UNUSED, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_UNUSED, KEY_EN_RIGHT_SHIFT, KEY_EN_UNUSED, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_SPACE, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_UNUSED, KEY_EN_NUMPAD_PERIOD, KEY_EN_UNUSED,
];

#[rustfmt::skip]
const LED_NAMES_KB87: [&str; 102] = [
    KEY_EN_ESCAPE, KEY_EN_UNUSED, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN, KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_DELETE, KEY_EN_END, KEY_EN_PAGE_DOWN,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_UNUSED, KEY_EN_ANSI_ENTER, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED,
    KEY_EN_LEFT_SHIFT, KEY_EN_UNUSED, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_UNUSED, KEY_EN_RIGHT_SHIFT, KEY_EN_UNUSED, KEY_EN_UP_ARROW, KEY_EN_UNUSED,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_SPACE, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_UNUSED, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
];

struct Kb2Pack {
    bin: [u8; KB2_PORT_SIZE],
    length: usize,
}

impl Kb2Pack {
    fn new(cmd: u8) -> Self {
        let mut bin = [0u8; KB2_PORT_SIZE];
        bin[0] = KB2_PACK_HEAD;
        bin[1] = 0;
        bin[2] = cmd;
        bin[3] = 0;
        Self { bin, length: 0 }
    }

    fn push_u8(&mut self, v: u8) {
        self.bin[KB2_HEAD_SIZE + self.length] = v;
        self.length += 1;
        self.bin[1] = self.length as u8;
    }

    fn push_u32_le(&mut self, v: u32) {
        let bytes = v.to_le_bytes();
        for b in bytes {
            self.push_u8(b);
        }
    }

    fn finalize(&mut self) {
        let mut checksum: u8 = 0x35;
        checksum = checksum.wrapping_add(self.bin[0]);
        checksum = checksum.wrapping_add(self.bin[1]);
        checksum = checksum.wrapping_add(self.bin[2]);
        if self.length > 0 && self.length <= KB2_PORT_SIZE - KB2_HEAD_SIZE {
            checksum = checksum.wrapping_add(self.bin[KB2_HEAD_SIZE + self.length - 1]);
        }
        self.bin[3] = checksum;
    }
}

pub struct OksKeyboardController {
    dev: Box<dyn HidTransport>,
    matrix_width: usize,
    state: ControllerState,
}

impl OksKeyboardController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let is_kb87 = serial.starts_with('B');
        let (matrix_width, map_slice, led_names): (usize, &[u32], &[&str]) = if is_kb87 {
            (17, &MATRIX_MAP_KB87, &LED_NAMES_KB87)
        } else {
            (21, &MATRIX_MAP_OPTICAL, &LED_NAMES_OPTICAL)
        };

        let mut init_pack = Self::build_wrgb_pack(0, 0, 2, 1);
        Self::send_pack(&*dev, &mut init_pack)?;

        let direct = Mode {
            name: "Direct".to_string(),
            value: 0x00,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            color_mode: ModeColorMode::PerLed,
            brightness_min: 0,
            brightness_max: 5,
            brightness: 2,
            speed_min: 6,
            speed_max: 0,
            speed: 2,
            direction: ModeDirection::Right,
            ..Default::default()
        };

        let mut modes = vec![direct.clone()];
        for idx in 1..=5 {
            let mut udef = direct.clone();
            udef.name = format!("User mode{idx}");
            udef.value = idx;
            udef.direction = ModeDirection::Left;
            udef.speed = 0;
            modes.push(udef);
        }

        let leds: Vec<Led> = led_names
            .iter()
            .enumerate()
            .map(|(i, &n)| Led {
                name: n.to_string(),
                value: i as u32,
            })
            .collect();
        let colors = vec![RgbColor::BLACK; leds.len()];

        let ctrl = Self {
            dev,
            matrix_width,
            state: ControllerState {
                name: name.to_string(),
                vendor: "OKS".to_string(),
                description: "OKS Keyboard Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Keyboard,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones: vec![Zone {
                    name: ZONE_EN_KEYBOARD.to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: leds.len() as u32,
                    leds_max: leds.len() as u32,
                    leds_count: leds.len() as u32,
                    matrix_map: Some(make_matrix_map(6, matrix_width as u32, map_slice)),
                    ..Default::default()
                }],
                leds,
                colors,
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn build_wrgb_pack(bright: u8, mode: u8, speed: u8, dir: u8) -> Kb2Pack {
        let mut pack = Kb2Pack::new(KB2_CMD_WRGB);
        pack.push_u32_le(bright as u32);
        pack.push_u8(mode);
        pack.push_u8(speed);
        pack.push_u8(dir);
        pack.push_u8(0xFF);
        pack.push_u8(0xFF);
        pack.finalize();
        pack
    }

    fn send_pack(dev: &dyn HidTransport, pack: &mut Kb2Pack) -> Result<()> {
        let total = pack.length + KB2_HEAD_SIZE;
        let mut pos = 0;
        while pos < total {
            let mut buf = [0u8; 65];
            buf[0] = 0x04;
            let chunk = (total - pos).min(64);
            buf[1..1 + chunk].copy_from_slice(&pack.bin[pos..pos + chunk]);
            dev.write(&buf)?;
            pos += chunk;
        }
        Ok(())
    }
}

impl RgbController for OksKeyboardController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut colordata = vec![0u8; 155 * 3];
        for (idx, &c) in self.state.colors.iter().enumerate() {
            let row = idx / self.matrix_width;
            let col = idx % self.matrix_width;
            let kb_idx = row * 21 + col;
            if kb_idx < 155 {
                colordata[kb_idx * 3] = c.r();
                colordata[kb_idx * 3 + 1] = c.g();
                colordata[kb_idx * 3 + 2] = c.b();
            }
        }

        for chunk_start in (0..126).step_by(14) {
            let mut pack = Kb2Pack::new(KB2_CMD_WLED);
            for offset in 0..14 {
                let pos = chunk_start + offset;
                let r = colordata[pos * 3] as u32;
                let g = colordata[pos * 3 + 1] as u32;
                let b = colordata[pos * 3 + 2] as u32;
                let irgb = (b << 24) | (g << 16) | (r << 8) | ((pos as u32) & 0xFF);
                pack.push_u32_le(irgb);
            }
            pack.push_u8(0xFF);
            pack.push_u8(0xFF);
            pack.finalize();
            let mut usb_buf = [0u8; 65];
            usb_buf[0] = 0x04;
            usb_buf[1..65].copy_from_slice(&pack.bin[..64]);
            self.dev.write(&usb_buf)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mut pack = Self::build_wrgb_pack(
            mode.brightness.min(5) as u8,
            mode.value as u8,
            mode.speed.min(6) as u8,
            mode.direction as u8,
        );
        Self::send_pack(&*self.dev, &mut pack)
    }
}

pub fn detect_oks_keyboard(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, OKS_SPECS, |dev, info, spec| {
        match OksKeyboardController::open(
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
