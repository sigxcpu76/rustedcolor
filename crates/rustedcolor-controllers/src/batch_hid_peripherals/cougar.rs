use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const COUGAR_VID: u16 = 0x12CF;
pub const COUGAR_VID_2: u16 = 0x060B;
pub const COUGAR_700K_EVO_PID: u16 = 0x7010;
pub const COUGAR_REVENGER_ST_PID: u16 = 0x0412;

pub const COUGAR_KB_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Cougar 700K EVO Gaming Keyboard",
    COUGAR_VID_2,
    COUGAR_700K_EVO_PID,
    3,
    0xFF00,
    1,
)];

pub const COUGAR_MOUSE_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Cougar Revenger ST",
    COUGAR_VID,
    COUGAR_REVENGER_ST_PID,
    0,
    0x0001,
    2,
)];

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const COUGAR_KB_KEYVALUE_MAP: [u8; 113] = [
    0,   9,  18,  27,  36,  45,  54,  63,  72,  81,
    90,  99, 108, 117, 126,  15, 135, 140, 141, 142,
    1,  10,  19,  28,  37,  46,  55,  64,  73,  82,
    91, 100, 109, 127, 128,  24,  33,  42,  51,  60,
    69,   2,  11,  20,  29,  38,  47,  56,  65,  74,
    83,  92, 101, 110, 119, 129,  78,  87,  96, 105,
    16,  25,   3,  12,  21,  30,  39,  48,  57,  66,
    75,  84,  93, 102, 120,  34,  43,  52,   4,  22,
    31,  40,  49,  58,  67,  76,  85,  94, 103, 121,
   130,  70,  79,  88, 106,   5,  14,  23,  50,  86,
    95, 104, 113, 122, 131, 132, 133,  97, 147, 148,
   149, 150, 151,
];

#[rustfmt::skip]
const COUGAR_KB_MATRIX_MAP: [u32; 6 * 23] = [
    NA,   0,  NA,   1,   2,   3,   4,   5,   6,   7,   8,  NA,   9,  10,  11,  12,  13,  14,  15,  16,  17,  18,  19,
   108,  20,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,  33,  NA,  34,  35,  36,  37,  38,  39,  40,
   109,  41,  NA,  42,  43,  44,  45,  46,  47,  48,  49,  50,  51,  52,  53,  54,  55,  56,  57,  58,  59,  60,  61,
   110,  62,  NA,  63,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  NA,  74,  NA,  NA,  NA,  75,  76,  77,  NA,
   111,  78,  NA,  79,  80,  81,  82,  83,  84,  85,  86,  87,  88,  NA,  89,  NA,  NA,  90,  NA,  91,  92,  93,  94,
   112,  95,  96,  97,  NA,  NA,  NA,  98,  NA,  NA,  NA,  99, 100,  NA, 101, 102, 103, 104, 105, 106,  NA, 107,  NA,
];

const COUGAR_KB_LED_NAMES: [&str; 113] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7,
    KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN,
    KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_MEDIA_PLAY_PAUSE, KEY_EN_MEDIA_VOLUME_DOWN,
    KEY_EN_MEDIA_VOLUME_UP, KEY_EN_MEDIA_MUTE, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3,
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
    KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_WINDOWS,
    KEY_EN_RIGHT_FUNCTION, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW,
    KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD, "Key: G1", "Key: G2", "Key: G3",
    "Key: G4", "Key: G5",
];

const COUGAR_KB_MODE_STATIC: i32 = 0x00;
const COUGAR_KB_MODE_BREATHING: i32 = 0x01;
const COUGAR_KB_MODE_CIRCLE: i32 = 0x02;
const COUGAR_KB_MODE_REACTIVE: i32 = 0x03;
const COUGAR_KB_MODE_WAVE: i32 = 0x04;
const COUGAR_KB_MODE_RIPPLE: i32 = 0x05;
const COUGAR_KB_MODE_STAR: i32 = 0x06;
const COUGAR_KB_MODE_SCAN: i32 = 0x07;
const COUGAR_KB_MODE_RHYTHM: i32 = 0x08;
const COUGAR_KB_MODE_RAIN: i32 = 0x09;
const COUGAR_KB_MODE_SNAKE: i32 = 0x0A;
const COUGAR_KB_MODE_DIRECT: i32 = 0x0B;
const COUGAR_KB_MODE_OFF: i32 = 0x0C;

const DIRECTION_MAP: [u8; 6] = [4, 0, 6, 2, 11, 12];

pub struct CougarKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CougarKeyboardController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut modes = vec![Mode {
            name: "Direct".into(),
            value: COUGAR_KB_MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        modes.push(Mode {
            name: "Static".into(),
            value: COUGAR_KB_MODE_STATIC,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::MANUAL_SAVE,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK],
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        });

        for &(mname, mval, extra_flags) in &[
            ("Breathing", COUGAR_KB_MODE_BREATHING, ModeFlags::empty()),
            ("Reactive", COUGAR_KB_MODE_REACTIVE, ModeFlags::empty()),
            (
                "Wave",
                COUGAR_KB_MODE_WAVE,
                ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD,
            ),
            ("Ripple", COUGAR_KB_MODE_RIPPLE, ModeFlags::empty()),
            ("Star", COUGAR_KB_MODE_STAR, ModeFlags::empty()),
            (
                "Scan",
                COUGAR_KB_MODE_SCAN,
                ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_DIRECTION_HV,
            ),
            ("Rhythm", COUGAR_KB_MODE_RHYTHM, ModeFlags::empty()),
            ("Rain", COUGAR_KB_MODE_RAIN, ModeFlags::empty()),
            ("Snake", COUGAR_KB_MODE_SNAKE, ModeFlags::empty()),
        ] {
            modes.push(Mode {
                name: mname.into(),
                value: mval,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE
                    | extra_flags,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 10,
                speed_max: 1,
                speed: 5,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            });
        }

        modes.insert(
            3,
            Mode {
                name: "Spectrum Cycle".into(),
                value: COUGAR_KB_MODE_CIRCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 10,
                speed_max: 1,
                speed: 5,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        );

        modes.push(Mode {
            name: "Off".into(),
            value: COUGAR_KB_MODE_OFF,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });

        let leds = COUGAR_KB_LED_NAMES
            .iter()
            .enumerate()
            .map(|(i, &n)| Led {
                name: n.into(),
                value: i as u32,
            })
            .collect();

        let state = ControllerState {
            name: name.into(),
            vendor: "Cougar".into(),
            description: "Cougar Keyboard Device".into(),
            serial,
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: ZONE_EN_KEYBOARD.into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: 113,
                leds_min: 113,
                leds_max: 113,
                matrix_map: Some(make_matrix_map(6, 23, &COUGAR_KB_MATRIX_MAP)),
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; 113],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn set_mode_hw(
        &self,
        mode: u8,
        speed: u8,
        brightness: u8,
        direction: u8,
        colours: &[RgbColor],
        random_colours: bool,
    ) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[0] = 0x00;
        buf[1] = 0x14;
        buf[2] = 0x2C;
        buf[3] = mode;
        buf[5] = speed;
        buf[6] = brightness;
        buf[7] = u8::from(random_colours);
        buf[8] = direction;

        match mode as i32 {
            COUGAR_KB_MODE_OFF => {}
            COUGAR_KB_MODE_CIRCLE => {
                buf[7] = 1;
            }
            COUGAR_KB_MODE_WAVE | COUGAR_KB_MODE_RIPPLE | COUGAR_KB_MODE_SCAN => {
                if mode as i32 == COUGAR_KB_MODE_WAVE {
                    buf[7] = if random_colours { 2 } else { 0 };
                    buf[9] = 2;
                }
                let count = colours.len().min(13).max(1);
                let timer = (100 / count) as u8;
                buf[10] = count as u8;
                for (i, &c) in colours.iter().take(count).enumerate() {
                    let offset = 11 + i * 4;
                    buf[offset] = ((i + 1) as u8).saturating_mul(timer);
                    buf[offset + 1] = c.r();
                    buf[offset + 2] = c.g();
                    buf[offset + 3] = c.b();
                }
            }
            _ => {
                if mode as i32 == COUGAR_KB_MODE_RHYTHM {
                    buf[7] = if random_colours { 2 } else { 0 };
                }
                let c0 = colours.first().copied().unwrap_or(RgbColor::BLACK);
                buf[10] = c0.r();
                buf[11] = c0.g();
                buf[12] = c0.b();
            }
        }

        self.dev.write(&buf)?;
        Ok(())
    }
}

impl RgbController for CougarKeyboardController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[0..9].copy_from_slice(&[0x00, 0x14, 0x2C, 0x0B, 0x00, 0xFF, 0x64, 0x00, 0x01]);

        let total = self.state.colors.len().min(113);
        let mut sent = 0usize;
        while sent < total {
            let mut chunk = 14usize;
            if sent + chunk > total {
                chunk = total - sent;
                buf[8] = 3;
            }
            buf[9..].fill(0);
            for i in 0..chunk {
                let offset = 9 + i * 4;
                let led_num = sent + i;
                let c = self.state.colors[led_num];
                buf[offset] = COUGAR_KB_KEYVALUE_MAP[led_num];
                buf[offset + 1] = c.r();
                buf[offset + 2] = c.g();
                buf[offset + 3] = c.b();
            }
            self.dev.write(&buf)?;
            buf[8] = 2;
            sent += 14;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value == COUGAR_KB_MODE_DIRECT {
            return Ok(());
        }
        let mut colours = m.colors.clone();
        if m.value == COUGAR_KB_MODE_WAVE && m.color_mode == ModeColorMode::ModeSpecific {
            let base = colours.first().copied().unwrap_or(RgbColor::BLACK);
            let (h, s, v) = base.to_hsv();
            let half = RgbColor::from_hsv(h, s, v * 0.5);
            let eighth = RgbColor::from_hsv(h, s, v * 0.125);
            colours = vec![base, half, eighth, half, base];
        }
        let dir_idx = (m.direction as usize).min(DIRECTION_MAP.len() - 1);
        let direction = DIRECTION_MAP[dir_idx];
        let random_colours = m.color_mode == ModeColorMode::Random;
        self.set_mode_hw(
            m.value as u8,
            m.speed as u8,
            m.brightness as u8,
            direction,
            &colours,
            random_colours,
        )
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let mut save_start = [0u8; 65];
        save_start[1] = 0x12;
        save_start[2] = 0x02;
        self.dev.write(&save_start)?;

        let mut profile = [0u8; 65];
        profile[1] = 0x14;
        profile[5] = 0x01;
        profile[6] = 0x00;
        self.dev.write(&profile)?;

        self.device_update_mode()?;

        let mut save_end = [0u8; 65];
        save_end[1] = 0x12;
        save_end[2] = 0x03;
        self.dev.write(&save_end)?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct RevengerModeMap {
    zone_mode_mapping: [u8; 3],
    zone_mode_byte: [u8; 3],
    zone_rgb_mapping: [u8; 3],
    zone_rgb_byte: [u8; 3],
    zone_brightness_mapping: [u8; 3],
    zone_brightness_byte: [u8; 3],
    zone_speed_mapping: [u8; 3],
    zone_speed_byte: [u8; 3],
}

const REVENGER_DIRECT: RevengerModeMap = RevengerModeMap {
    zone_mode_mapping: [0x77, 0x55, 0xE6],
    zone_mode_byte: [0x01, 0x00, 0x00],
    zone_rgb_mapping: [0x79, 0x57, 0xE8],
    zone_rgb_byte: [0x01, 0x00, 0x00],
    zone_brightness_mapping: [0x78, 0x56, 0xE7],
    zone_brightness_byte: [0x01, 0x00, 0x00],
    zone_speed_mapping: [0x00, 0x00, 0x00],
    zone_speed_byte: [0x01, 0x00, 0x00],
};

const REVENGER_OFF: RevengerModeMap = RevengerModeMap {
    zone_mode_mapping: [0x77, 0x55, 0xE6],
    zone_mode_byte: [0x01, 0x00, 0x00],
    zone_rgb_mapping: [0, 0, 0],
    zone_rgb_byte: [0, 0, 0],
    zone_brightness_mapping: [0, 0, 0],
    zone_brightness_byte: [0, 0, 0],
    zone_speed_mapping: [0, 0, 0],
    zone_speed_byte: [0, 0, 0],
};

const REVENGER_BREATHING: RevengerModeMap = RevengerModeMap {
    zone_mode_mapping: [0x77, 0x55, 0xE6],
    zone_mode_byte: [0x01, 0x00, 0x00],
    zone_rgb_mapping: [0x85, 0x63, 0xF4],
    zone_rgb_byte: [0x01, 0x00, 0x00],
    zone_brightness_mapping: [0x84, 0x62, 0xF3],
    zone_brightness_byte: [0x01, 0x00, 0x00],
    zone_speed_mapping: [0x7C, 0x5A, 0xEB],
    zone_speed_byte: [0x01, 0x00, 0x00],
};

const REVENGER_SWIFT: RevengerModeMap = RevengerModeMap {
    zone_mode_mapping: [0x77, 0x55, 0xE6],
    zone_mode_byte: [0x01, 0x00, 0x00],
    zone_rgb_mapping: [0xB0, 0x8E, 0x1F],
    zone_rgb_byte: [0x01, 0x00, 0x01],
    zone_brightness_mapping: [0xAF, 0x8D, 0x1E],
    zone_brightness_byte: [0x01, 0x00, 0x01],
    zone_speed_mapping: [0xAD, 0x8B, 0x1C],
    zone_speed_byte: [0x01, 0x00, 0x01],
};

const REVENGER_FLOW: RevengerModeMap = RevengerModeMap {
    zone_mode_mapping: [0x77, 0x00, 0xE6],
    zone_mode_byte: [0x01, 0x00, 0x00],
    zone_rgb_mapping: [0xB0, 0x00, 0x1F],
    zone_rgb_byte: [0x01, 0x00, 0x01],
    zone_brightness_mapping: [0xAF, 0x00, 0x1E],
    zone_brightness_byte: [0x01, 0x00, 0x01],
    zone_speed_mapping: [0xAD, 0x00, 0x1C],
    zone_speed_byte: [0x01, 0x00, 0x01],
};

pub struct CougarRevengerSTController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CougarRevengerSTController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: 0x00,
                flags: ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x02,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness: 255,
                brightness_min: 0,
                brightness_max: 255,
                speed: 0,
                speed_min: 0x0F,
                speed_max: 0x00,
                colors_min: 7,
                colors_max: 7,
                colors: vec![RgbColor::BLACK; 7],
                ..Default::default()
            },
            Mode {
                name: "Swift".into(),
                value: 0x04,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness: 255,
                brightness_min: 0,
                brightness_max: 255,
                speed: 0,
                speed_min: 0x2F,
                speed_max: 0x00,
                colors_min: 7,
                colors_max: 7,
                colors: vec![RgbColor::BLACK; 7],
                ..Default::default()
            },
            Mode {
                name: "Flow".into(),
                value: 0x03,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                brightness: 255,
                brightness_min: 0,
                brightness_max: 255,
                speed: 0,
                speed_min: 0x0F,
                speed_max: 0x00,
                colors_min: 7,
                colors_max: 7,
                direction: ModeDirection::Left,
                colors: vec![RgbColor::BLACK; 7],
                ..Default::default()
            },
        ];

        let zones = ["Bottom", "Mouse wheel", "Logo"]
            .iter()
            .enumerate()
            .map(|(i, &z)| Zone {
                name: z.into(),
                zone_type: ZoneType::Linear,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            })
            .collect();

        let leds = (0..3)
            .map(|i| Led {
                name: format!("LED {}", i + 1),
                value: i as u32,
            })
            .collect();

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.into(),
                vendor: "Cougar".into(),
                description: "Cougar Revenger ST Device".into(),
                location: format!("HID: {location}"),
                serial,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones,
                leds,
                colors: vec![RgbColor::BLACK; 3],
                ..Default::default()
            },
        };
        ctrl.activate_mode(0, 0x01)?;
        ctrl.activate_mode(1, 0x01)?;
        ctrl.activate_mode(2, 0x01)?;
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn mode_map(mode_value: u8) -> &'static RevengerModeMap {
        match mode_value {
            0x00 => &REVENGER_OFF,
            0x02 => &REVENGER_BREATHING,
            0x04 => &REVENGER_SWIFT,
            0x09 | 0x0B | 0x03 => &REVENGER_FLOW,
            _ => &REVENGER_DIRECT,
        }
    }

    fn activate_mode(&self, zone: usize, mode_value: u8) -> Result<()> {
        let m = Self::mode_map(mode_value);
        let mut buf = [0u8; 9];
        buf[1] = 0xC4;
        buf[2] = 0x0F;
        buf[4] = m.zone_mode_mapping[zone];
        buf[5] = m.zone_mode_byte[zone];
        buf[6] = mode_value;
        self.dev.send_feature_report(&buf)
    }

    fn send_colour_packet(&self, address: u8, value: u8, buf: &mut [u8; 9]) -> Result<()> {
        buf[4] = address;
        buf[6] = value;
        self.dev.send_feature_report(buf)
    }

    fn set_direct(&self, zone: usize, color: RgbColor, brightness: u8) -> Result<()> {
        let m = &REVENGER_DIRECT;
        let mut buf = [0u8; 9];
        buf[1] = 0xC4;
        buf[2] = 0x0F;
        buf[5] = m.zone_mode_byte[zone];
        self.send_colour_packet(m.zone_rgb_mapping[zone], color.r(), &mut buf)?;
        self.send_colour_packet(m.zone_rgb_mapping[zone] + 1, color.g(), &mut buf)?;
        self.send_colour_packet(m.zone_rgb_mapping[zone] + 2, color.b(), &mut buf)?;
        buf[4] = m.zone_brightness_mapping[zone];
        buf[6] = brightness;
        self.dev.send_feature_report(&buf)
    }

    fn set_mode_data(
        &self,
        zone: usize,
        mode_value: u8,
        colors: &[RgbColor],
        brightness: u8,
        speed: u8,
    ) -> Result<()> {
        let m = Self::mode_map(mode_value);
        let mut buf = [0u8; 9];
        buf[1] = 0xC4;
        buf[2] = 0x0F;
        buf[5] = m.zone_rgb_byte[zone];
        let mut offset = m.zone_rgb_mapping[zone];
        for i in 0..7 {
            if mode_value == 0x02 && i >= 3 && zone == 2 {
                buf[5] = 0x01;
            }
            let c = colors.get(i).copied().unwrap_or(RgbColor::BLACK);
            self.send_colour_packet(offset, c.r(), &mut buf)?;
            self.send_colour_packet(offset.wrapping_add(1), c.g(), &mut buf)?;
            self.send_colour_packet(offset.wrapping_add(2), c.b(), &mut buf)?;
            offset = offset.wrapping_add(4);
        }

        let mut spd = [0u8; 9];
        spd[1] = 0xC4;
        spd[2] = 0x0F;
        spd[4] = m.zone_speed_mapping[zone];
        spd[5] = m.zone_speed_byte[zone];
        spd[6] = if mode_value == 0x04 && zone == 0 {
            speed.saturating_add(1).saturating_mul(3)
        } else {
            speed
        };
        self.dev.send_feature_report(&spd)?;

        let mut br = [0u8; 9];
        br[1] = 0xC4;
        br[2] = 0x0F;
        br[5] = m.zone_brightness_byte[zone];
        br[6] = brightness;
        let mut boff = m.zone_brightness_mapping[zone];
        for i in 0..7 {
            if mode_value == 0x02 && i >= 4 && zone == 2 {
                br[5] = 0x01;
            }
            br[4] = boff;
            self.dev.send_feature_report(&br)?;
            boff = boff.wrapping_add(4);
        }

        let apply = [0x00, 0xC4, 0x03, 0x03, 0x03, 0x00, 0x00, 0x00, 0x00];
        self.dev.send_feature_report(&apply)
    }
}

impl RgbController for CougarRevengerSTController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let br = self.state.modes[self.state.active_mode].brightness as u8;
        for (i, &c) in self.state.colors.iter().enumerate() {
            self.set_direct(i, c, br)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let br = self.state.modes[self.state.active_mode].brightness as u8;
        if let Some(&c) = self.state.colors.get(zone_idx) {
            self.set_direct(zone_idx, c, br)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.device_update_zone_leds(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        match m.value {
            0x01 | 0x00 => {
                for z in 0..self.state.zones.len() {
                    self.activate_mode(z, m.value as u8)?;
                }
            }
            0x02 | 0x04 => {
                for z in 0..self.state.zones.len() {
                    self.activate_mode(z, m.value as u8)?;
                    self.set_mode_data(z, m.value as u8, &m.colors, m.brightness as u8, m.speed as u8)?;
                }
            }
            0x03 => {
                let mv = if m.direction == ModeDirection::Left {
                    0x09
                } else {
                    0x0B
                };
                self.activate_mode(0, mv)?;
                self.activate_mode(1, 0x00)?;
                self.activate_mode(2, mv)?;
                self.set_mode_data(0, mv, &m.colors, m.brightness as u8, m.speed as u8)?;
                self.set_mode_data(2, mv, &m.colors, m.brightness as u8, m.speed as u8)?;
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn detect_cougar_keyboard(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, COUGAR_KB_SPECS, |dev, info, spec| {
        match CougarKeyboardController::open(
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

pub fn detect_cougar_mouse(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, COUGAR_MOUSE_SPECS, |dev, info, spec| {
        match CougarRevengerSTController::open(
            dev,
            spec.name,
            info.path_str.clone(),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
