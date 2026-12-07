use anyhow::{Result, bail};
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const LIGHTSALT_VID: u16 = 0x0483;
pub const LIGHTSALT_PID: u16 = 0x5750;

pub const LIGHTSALT_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "LightSalt Peripherals",
    LIGHTSALT_VID,
    LIGHTSALT_PID,
    1,
    1,
    0,
)];

const LIGHTSALT_WRITE_LEN: usize = 33;
const LIGHTSALT_READ_LEN: usize = 32;

const LIGHTSALT_SPEED_MIN: u32 = 1;
const LIGHTSALT_SPEED_MAX: u32 = 0x32;
const LIGHTSALT_SPEED_DEFAULT: u32 = 0x19;
const LIGHTSALT_BRIGHTNESS_MIN: u32 = 0;
const LIGHTSALT_BRIGHTNESS_MAX: u32 = 0xFF;
const LIGHTSALT_BRIGHTNESS_DEFAULT: u32 = 0x80;

const LIGHTSALT_MODE_MAP: [[u16; 6]; 18] = [
    [0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0100, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0400, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0700, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0A00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0D00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0E00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0F00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x1100, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x0000, 0x0000, 0x3301, 0x3302],
    [0x3402, 0x3401, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x3502, 0x3501, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x3602, 0x3601, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x3802, 0x3801, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x3901, 0x3902, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x3A01, 0x3A02, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x0000, 0x0000, 0x3702, 0x3701],
    [0x3B02, 0x3B01, 0x0000, 0x0000, 0x0000, 0x0000],
];

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const KEYBOARD_LED_NAMES: [&str; 83] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7,
    KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7,
    KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_DELETE,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I,
    KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH,
    KEY_EN_PRINT_SCREEN,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J,
    KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M,
    KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_SPACE,
    KEY_EN_SPACE, KEY_EN_SPACE, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_FUNCTION,
    KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
];

#[rustfmt::skip]
const KEYBOARD_LED_INDICES: [usize; 83] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44,
    45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57,
    60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 73,
    75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 87, 88, 89,
];

#[rustfmt::skip]
const KEYBOARD_LED_DEFLECTIONS: [u8; 83] = [
    0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0,
    0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0xA, 0x0, 0x0,
    0x0, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0xA, 0xA, 0xA, 0x0,
    0x0, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0xA, 0xA, 0x0,
    0x0, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0x6, 0xA, 0xA, 0xA, 0x0, 0x0,
    0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0,
];

#[rustfmt::skip]
const KEYBOARD_MATRIX_MAP: [u32; 6 * 15] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, NA, NA,
    13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
    28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42,
    43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, NA, NA,
    56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, NA, 68, NA,
    69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, NA, 80, 81, 82,
];

const KEYPAD_LED_NAMES: [&str; 18] = [
    KEY_EN_TAB, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_BACKSPACE,
    KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_MINUS,
    KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_PLUS,
    KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3,
    KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD, KEY_EN_NUMPAD_ENTER,
];

const KEYPAD_LED_INDICES: [usize; 18] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18,
];

const KEYPAD_LED_DEFLECTIONS: [u8; 18] = [0; 18];

#[rustfmt::skip]
const KEYPAD_MATRIX_MAP: [u32; 5 * 4] = [
    0,  1,  2,  3,
    4,  5,  6,  7,
    8,  9,  10, 11,
    12, 13, 14, NA,
    15, NA, 16, 17,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LightSaltKind {
    Keyboard,
    Keypad,
}

impl LightSaltKind {
    fn layout(self) -> LightSaltLayout {
        match self {
            Self::Keyboard => LightSaltLayout {
                name: "Keyboard",
                device_type: DeviceType::Keyboard,
                sets: 4,
                rows: 9,
                columns: 10,
                map_height: 6,
                map_width: 15,
                led_names: &KEYBOARD_LED_NAMES,
                led_indices: &KEYBOARD_LED_INDICES,
                led_deflections: &KEYBOARD_LED_DEFLECTIONS,
                matrix_map: &KEYBOARD_MATRIX_MAP,
            },
            Self::Keypad => LightSaltLayout {
                name: "Keypad",
                device_type: DeviceType::Keypad,
                sets: 1,
                rows: 5,
                columns: 10,
                map_height: 5,
                map_width: 4,
                led_names: &KEYPAD_LED_NAMES,
                led_indices: &KEYPAD_LED_INDICES,
                led_deflections: &KEYPAD_LED_DEFLECTIONS,
                matrix_map: &KEYPAD_MATRIX_MAP,
            },
        }
    }
}

#[derive(Clone, Copy)]
struct LightSaltLayout {
    name: &'static str,
    device_type: DeviceType,
    sets: usize,
    rows: usize,
    columns: usize,
    map_height: u32,
    map_width: u32,
    led_names: &'static [&'static str],
    led_indices: &'static [usize],
    led_deflections: &'static [u8],
    matrix_map: &'static [u32],
}

fn deflect_color(deflection: bool, color: RgbColor) -> RgbColor {
    if !deflection {
        return color;
    }
    let r = color.r() as u16;
    let g = color.g() as u16;
    let b = color.b() as u16;
    RgbColor::from_rgb(
        (r + ((255 - r) * 50 / 100)) as u8,
        (g + ((255 - g) * 50 / 100)) as u8,
        (b + ((255 - b) * 50 / 100)) as u8,
    )
}

fn extract_cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub struct LightSaltController {
    dev: Box<dyn HidTransport>,
    layout: LightSaltLayout,
    state: ControllerState,
}

impl LightSaltController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        manufacturer: &str,
        product: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        if !manufacturer.contains("Light&Salt") || !product.contains("Light&Salt") {
            bail!("Not a Light&Salt device");
        }

        let mut query = [0u8; LIGHTSALT_WRITE_LEN];
        query[1] = 0xFE;
        query[2] = 0xF5;
        query[3] = 0x06;
        dev.write(&query)?;
        let mut read_buf = [0u8; LIGHTSALT_READ_LEN];
        let n = dev.read_timeout(&mut read_buf, 100)?;
        let model = if n >= LIGHTSALT_READ_LEN {
            extract_cstr(&read_buf[3..])
        } else {
            String::new()
        };

        query.fill(0);
        query[1] = 0xFE;
        query[2] = 0xFF;
        dev.write(&query)?;
        read_buf.fill(0);
        let n = dev.read_timeout(&mut read_buf, 100)?;
        let (device_class, fw_version) = if n >= LIGHTSALT_READ_LEN {
            let cls = extract_cstr(&read_buf);
            let fw_start = (cls.len() + 1).min(read_buf.len());
            let fw = extract_cstr(&read_buf[fw_start..]);
            (cls, fw)
        } else {
            (String::new(), String::new())
        };

        let kind = match device_class.as_str() {
            "Light&Salt_keyboard1" => LightSaltKind::Keyboard,
            "Light&Salt_KEY_PAD" => LightSaltKind::Keypad,
            other => bail!("Unsupported LightSalt class: {other}"),
        };

        Ok(Self::from_kind(dev, kind, model, fw_version, location, serial))
    }

    pub fn from_kind(
        dev: Box<dyn HidTransport>,
        kind: LightSaltKind,
        model: String,
        version: String,
        location: String,
        serial: String,
    ) -> Self {
        let layout = kind.layout();
        let modes = vec![
            Mode {
                name: "Custom".to_string(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: LIGHTSALT_BRIGHTNESS_MIN,
                brightness_max: LIGHTSALT_BRIGHTNESS_MAX,
                brightness: LIGHTSALT_BRIGHTNESS_DEFAULT,
                ..Default::default()
            },
            Self::effect_mode("Reactive Point", 1, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Area", 2, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Collapse", 3, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Expand", 4, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Explode", 5, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Dart", 6, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Flame", 7, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Reactive Laser", 8, ModeFlags::empty(), ModeDirection::Left),
            Self::effect_mode("Breathing", 9, ModeFlags::HAS_DIRECTION_HV, ModeDirection::Horizontal),
            Self::effect_mode("Tricolor Radar", 10, ModeFlags::HAS_DIRECTION_LR, ModeDirection::Left),
            Self::effect_mode("Wheel 1", 11, ModeFlags::HAS_DIRECTION_LR, ModeDirection::Left),
            Self::effect_mode("Wheel 2", 12, ModeFlags::HAS_DIRECTION_LR, ModeDirection::Left),
            Self::effect_mode("Wave 1", 13, ModeFlags::HAS_DIRECTION_LR, ModeDirection::Left),
            Self::effect_mode("Wave 2", 14, ModeFlags::HAS_DIRECTION_UD, ModeDirection::Up),
            Self::effect_mode("Wave 3", 15, ModeFlags::HAS_DIRECTION_UD, ModeDirection::Up),
            Self::effect_mode("Rainbow 1", 16, ModeFlags::HAS_DIRECTION_HV, ModeDirection::Horizontal),
            Self::effect_mode("Rainbow 2", 17, ModeFlags::HAS_DIRECTION_LR, ModeDirection::Left),
        ];

        let mut leds: Vec<Led> = layout
            .led_names
            .iter()
            .enumerate()
            .map(|(idx, &n)| Led {
                name: n.to_string(),
                value: idx as u32,
            })
            .collect();
        leds.push(Led {
            name: "Color Filter".to_string(),
            value: leds.len() as u32,
        });

        let mut colors = vec![RgbColor::BLACK; leds.len()];
        if let Some(last) = colors.last_mut() {
            *last = RgbColor::from_rgb(0xFF, 0xFF, 0xFF);
        }

        let zones = vec![
            Zone {
                name: layout.name.to_string(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_min: layout.led_names.len() as u32,
                leds_max: layout.led_names.len() as u32,
                leds_count: layout.led_names.len() as u32,
                matrix_map: Some(make_matrix_map(
                    layout.map_height,
                    layout.map_width,
                    layout.matrix_map,
                )),
                ..Default::default()
            },
            Zone {
                name: "Color Filter".to_string(),
                zone_type: ZoneType::Single,
                start_idx: layout.led_names.len(),
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                ..Default::default()
            },
        ];

        let ctrl = Self {
            dev,
            layout,
            state: ControllerState {
                name: format!("LightSalt {}", layout.name),
                vendor: "LightSalt".to_string(),
                description: format!("LightSalt {} ({model})", layout.name),
                version,
                serial,
                location,
                device_type: layout.device_type,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones,
                leds,
                colors,
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        ctrl
    }

    fn effect_mode(name: &str, value: i32, dir_flag: ModeFlags, direction: ModeDirection) -> Mode {
        Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE
                | dir_flag,
            color_mode: ModeColorMode::None,
            speed_min: LIGHTSALT_SPEED_MIN,
            speed_max: LIGHTSALT_SPEED_MAX,
            speed: LIGHTSALT_SPEED_DEFAULT,
            direction,
            brightness_min: LIGHTSALT_BRIGHTNESS_MIN,
            brightness_max: LIGHTSALT_BRIGHTNESS_MAX,
            brightness: LIGHTSALT_BRIGHTNESS_DEFAULT,
            ..Default::default()
        }
    }

    fn send_filter(&self, color: RgbColor) -> Result<()> {
        let mut buf = [0u8; LIGHTSALT_WRITE_LEN];
        buf[1] = 0xFE;
        buf[2] = 0x04;
        buf[3] = color.r();
        buf[4] = color.g();
        buf[5] = color.b();
        self.dev.write(&buf)?;
        Ok(())
    }

    fn send_colors(&self, colors_data: &[RgbColor]) -> Result<()> {
        let mut buf = [0u8; LIGHTSALT_WRITE_LEN];
        let mut idx = 0;
        for set_idx in 0..self.layout.sets {
            buf[1] = 0x03 + set_idx as u8;
            for row_idx in 0..self.layout.rows {
                let mut write_idx = 2;
                buf[write_idx] = 0x01 + (row_idx * self.layout.columns) as u8;
                write_idx += 1;
                for _col_idx in 0..self.layout.columns {
                    let c = colors_data[idx];
                    idx += 1;
                    buf[write_idx] = c.r();
                    buf[write_idx + 1] = c.g();
                    buf[write_idx + 2] = c.b();
                    write_idx += 3;
                }
                self.dev.write(&buf)?;
            }
        }
        Ok(())
    }

    fn apply_colors(&self) -> Result<()> {
        let mut buf = [0u8; LIGHTSALT_WRITE_LEN];
        buf[1] = 0xFE;
        buf[2] = 0x01;
        for set_idx in 0..self.layout.sets {
            buf[3 + set_idx] = 0x03 + set_idx as u8;
        }
        self.dev.write(&buf)?;
        Ok(())
    }

    fn save_colors(&self) -> Result<()> {
        let mut buf = [0u8; LIGHTSALT_WRITE_LEN];
        buf[1] = 0xFE;
        buf[2] = 0xF0;
        for set_idx in 0..self.layout.sets {
            buf[3 + set_idx] = 0x03 + set_idx as u8;
        }
        self.dev.write(&buf)?;
        Ok(())
    }

    fn update_colors(&self, save: bool) -> Result<()> {
        let sets = self.layout.sets;
        let rows = self.layout.rows;
        let cols = self.layout.columns;
        let mut colors_data = vec![RgbColor::BLACK; sets * rows * cols];

        for led_idx in 0..self.layout.led_names.len() {
            let index = self.layout.led_indices[led_idx];
            let deflection = self.layout.led_deflections[led_idx];
            let row = index / cols;
            let col = index % cols;
            let color = self.state.colors[led_idx];
            for set_idx in 0..sets {
                let slot = set_idx * rows * cols + row * cols + col;
                colors_data[slot] = deflect_color((deflection & (1 << set_idx)) != 0, color);
            }
        }

        let filter_color = self.state.colors.last().copied().unwrap_or(RgbColor::BLACK);
        self.send_filter(filter_color)?;
        self.send_colors(&colors_data)?;
        self.apply_colors()?;
        if save {
            self.save_colors()?;
        }
        Ok(())
    }
}

impl RgbController for LightSaltController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.update_colors(false)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mut br_buf = [0u8; LIGHTSALT_WRITE_LEN];
        br_buf[1] = 0xFE;
        br_buf[2] = 0x05;
        br_buf[3] = mode.brightness.min(255) as u8;
        self.dev.write(&br_buf)?;

        let dir_idx = (mode.direction as usize).min(5);
        let actual_mode = LIGHTSALT_MODE_MAP[(mode.value as usize).min(17)][dir_idx];
        let mut mode_buf = [0u8; LIGHTSALT_WRITE_LEN];
        mode_buf[1] = 0xFE;
        mode_buf[2] = 0x03;
        mode_buf[3] = (actual_mode >> 8) as u8;
        mode_buf[4] = (actual_mode & 0xFF) as u8;
        mode_buf[5] = mode.speed.min(255) as u8;
        self.dev.write(&mode_buf)?;
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.update_colors(true)
    }
}

pub fn detect_light_salt(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, LIGHTSALT_SPECS, |dev, info, _spec| {
        match LightSaltController::open(
            dev,
            &info.manufacturer,
            &info.product_string,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
