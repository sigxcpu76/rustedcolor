use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use super::klm::key_names::*;

use super::common::{new_state, register_hid_entry, zone_for_led, HardwareHidMatch};

// ---------------------------------------------------------------------------
// 1. Gigabyte Aorus CPU Cooler (ATC800) - 0x1044:0x7A42 if=0 up=FF01 u=1
// ---------------------------------------------------------------------------

const ATC800_VID: u16 = 0x1044;
const ATC800_PID: u16 = 0x7A42;

const ATC800_MODE_CUSTOM: i32 = 0x01;
const ATC800_MODE_BREATHING: i32 = 0x02;
const ATC800_MODE_FLASHING: i32 = 0x03;
const ATC800_MODE_SPECTRUM_CYCLE: i32 = 0x04;
const ATC800_MODE_DOUBLE_FLASHING: i32 = 0x06;
const ATC800_MODE_GRADIENT: i32 = 0x08;
const ATC800_MODE_COLOR_SHIFT: i32 = 0x09;
const ATC800_MODE_RAINBOW_WAVE: i32 = 0x0A;
const ATC800_MODE_RADIATE: i32 = 0x0B;
const ATC800_MODE_RAINBOW_LOOP: i32 = 0x0C;
const ATC800_MODE_TRICOLOR: i32 = 0x0D;
const ATC800_MODE_OFF: i32 = 0xFE;

pub struct GigabyteAorusCpuCoolerController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl GigabyteAorusCpuCoolerController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "Gigabyte AORUS ATC800".to_string(),
            "Gigabyte".to_string(),
            DeviceType::Cooler,
        );
        state.description = "Gigabyte AORUS ATC800 CPU Cooler".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: ATC800_MODE_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: ATC800_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Flashing".to_string(),
                value: ATC800_MODE_FLASHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: ATC800_MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Double Flashing".to_string(),
                value: ATC800_MODE_DOUBLE_FLASHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Gradient".to_string(),
                value: ATC800_MODE_GRADIENT,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Color Shift".to_string(),
                value: ATC800_MODE_COLOR_SHIFT,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 2,
                colors_max: 8,
                colors: vec![RgbColor::default(); 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: ATC800_MODE_RAINBOW_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Radiate".to_string(),
                value: ATC800_MODE_RADIATE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Loop".to_string(),
                value: ATC800_MODE_RAINBOW_LOOP,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Tricolor".to_string(),
                value: ATC800_MODE_TRICOLOR,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 3,
                colors_max: 3,
                colors: vec![RgbColor::default(); 3],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: ATC800_MODE_OFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        // Zone 0: Fan (Top is zone 0 in C++? No, let's match C++: FANS_ZONE=0, TOP_ZONE=1)
        state.zones = vec![
            Zone {
                name: "Fan".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 0,
                ..Default::default()
            },
            Zone {
                name: "Top".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 1,
                ..Default::default()
            },
        ];
        state.leds = vec![
            Led { name: "Fan".to_string(), value: 0 },
            Led { name: "Top".to_string(), value: 1 },
        ];
        state.setup_colors();

        Self { dev, state }
    }

    fn send_feature(&self, bytes: [u8; 9]) {
        let _ = self.dev.send_feature_report(&bytes);
    }

    fn disable_temp_rpm(&self) {
        self.send_feature([0x00, 0xBE, 0, 0, 0, 0, 0, 0, 0xCC]);
    }

    fn send_mode(&self, mode: u8, brightness: u8, speed: u8, detail: u8, zone: u8) {
        self.send_feature([0x00, 0xC9, mode, brightness, speed, detail, zone, 0, 0]);
    }

    fn send_one_color(&self, reg: u8, c: RgbColor) {
        self.send_feature([0x00, reg, c.r(), c.g(), c.b(), 0, 0, 0, 0]);
    }

    fn send_multi_color(&self, reg: u8, mode: u8, c1: RgbColor, c2: RgbColor) {
        self.send_feature([
            0x00, reg, mode, c1.r(), c1.g(), c1.b(), c2.r(), c2.g(), c2.b(),
        ]);
    }

    fn send_ok(&self) {
        self.send_feature([0x00, 0xB6, 0, 0, 0, 0, 0, 0, 0]);
    }

    fn update_zone(&self, zone: usize) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        let mval = mode.value as u8;
        let bright = ((mode.brightness as u8) + 1) * 0x0A;
        let speed = mode.speed as u8;
        let zone_color = self.state.colors.get(zone).copied().unwrap_or_default();
        let mode_color = if mode.color_mode == ModeColorMode::PerLed {
            zone_color
        } else {
            mode.colors.first().copied().unwrap_or_default()
        };

        match mode.value {
            ATC800_MODE_OFF => {
                if zone == 1 {
                    self.disable_temp_rpm();
                }
                self.send_mode(ATC800_MODE_CUSTOM as u8, 0, 0x02, 0, zone as u8);
                let black = RgbColor::default();
                if zone == 1 {
                    self.send_one_color(0xBC, black);
                } else {
                    for r in 0xB0..=0xB3 {
                        self.send_multi_color(r, ATC800_MODE_CUSTOM as u8, black, black);
                    }
                }
                self.send_ok();
            }
            ATC800_MODE_CUSTOM | ATC800_MODE_FLASHING | ATC800_MODE_DOUBLE_FLASHING | ATC800_MODE_BREATHING => {
                let b = if mode.value == ATC800_MODE_BREATHING { 0x3C } else { bright };
                let s = if mode.value == ATC800_MODE_CUSTOM { 0x02 } else { speed };
                if zone == 1 {
                    self.disable_temp_rpm();
                    self.send_mode(mval, b, s, 0, 0);
                    self.send_one_color(0xBC, mode_color);
                } else {
                    self.send_mode(mval, b, s, 0, 1);
                    for r in 0xB0..=0xB3 {
                        self.send_multi_color(r, mval, mode_color, mode_color);
                    }
                }
                self.send_ok();
            }
            ATC800_MODE_SPECTRUM_CYCLE | ATC800_MODE_RAINBOW_WAVE | ATC800_MODE_RAINBOW_LOOP => {
                let detail = if mode.value == ATC800_MODE_RAINBOW_WAVE {
                    0x02
                } else if mode.value == ATC800_MODE_RAINBOW_LOOP && zone == 0 {
                    0x08
                } else {
                    0x00
                };
                if zone == 1 {
                    self.disable_temp_rpm();
                }
                self.send_mode(mval, bright, speed, detail, zone as u8);
                self.send_ok();
            }
            ATC800_MODE_GRADIENT => {
                if zone == 1 {
                    self.disable_temp_rpm();
                }
                self.send_mode(mval, bright, speed, if zone == 1 { 0 } else { 0x08 }, zone as u8);
                self.send_one_color(0xCD, mode_color);
                self.send_mode(mval, bright, speed, 0x0A, zone as u8);
                self.send_ok();
            }
            ATC800_MODE_COLOR_SHIFT | ATC800_MODE_RADIATE | ATC800_MODE_TRICOLOR => {
                self.disable_temp_rpm();
                let detail = if mode.value == ATC800_MODE_COLOR_SHIFT {
                    mode.colors.len() as u8
                } else {
                    0x02
                };
                self.send_mode(mval, bright, speed, detail, if mode.value == ATC800_MODE_TRICOLOR { zone as u8 } else { 0x02 });
                for i in 0..4 {
                    let c1 = mode.colors.get(i * 2).copied().unwrap_or_default();
                    let c2 = mode.colors.get(i * 2 + 1).copied().unwrap_or_default();
                    self.send_multi_color(0xB0 + i as u8, mval, c1, c2);
                }
                self.send_ok();
            }
            _ => {}
        }
    }
}

impl RgbController for GigabyteAorusCpuCoolerController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..self.state.zones.len() {
            self.update_zone(z);
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> { self.update_zone(zone_idx); Ok(()) }
    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(z) = zone_for_led(&self.state, led_idx) {
            self.update_zone(z);
        }
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> { self.device_update_leds() }
}

// ---------------------------------------------------------------------------
// 2. Gigabyte Aorus Laptop - 0x0414 (6 PIDs) if=3 up=FF01 u=1
// ---------------------------------------------------------------------------

const AORUS_LAPTOP_VID: u16 = 0x0414;
const AORUS_LAPTOP_PIDS: &[(u16, bool)] = &[
    (0x7A3F, false), // Keyboard
    (0x7A42, true),  // Backlight
    (0x7A43, false), // Keyboard
    (0x7A44, true),  // Backlight
    (0x8005, false), // Keyboard
    (0x8012, true),  // Backlight
];

const AORUS_LAPTOP_NA: u32 = u32::MAX;

#[rustfmt::skip]
const AORUS_LAPTOP_MATRIX: [u32; 6 * 19] = [
    0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15, 16,  17, 18,
    19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, AORUS_LAPTOP_NA, 32, 33, 34, 35, 36,
    37, AORUS_LAPTOP_NA, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54,
    55, AORUS_LAPTOP_NA, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, AORUS_LAPTOP_NA, 67, 68, 69, 70, AORUS_LAPTOP_NA,
    71, AORUS_LAPTOP_NA, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, AORUS_LAPTOP_NA, 82, 83, 84, 85, 86, 87,
    88, 89, 90, 91, AORUS_LAPTOP_NA, AORUS_LAPTOP_NA, AORUS_LAPTOP_NA, 92, AORUS_LAPTOP_NA, AORUS_LAPTOP_NA, 93, 94, 95, 96, 97, 98, 99, 100, AORUS_LAPTOP_NA,
];

const AORUS_LAPTOP_KEYS: [&str; 101] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7, KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PAUSE_BREAK, KEY_EN_DELETE, KEY_EN_HOME, KEY_EN_PAGE_UP, KEY_EN_PAGE_DOWN, KEY_EN_END,
    KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_NUMPAD_LOCK, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J, KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ISO_ENTER, KEY_EN_NUMPAD_4, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_ENTER,
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_FUNCTION, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

const AORUS_LAPTOP_POSITIONS: [usize; 101] = [
    11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 71, 77, 83, 89, 95, 101, 107, 113, 119,
    10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70, 76, 82, 94, 100, 106, 112, 118,
    9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, 81, 87, 99, 105, 111, 116,
    8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 92, 98, 104, 110,
    7, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 85, 91, 97, 103, 109, 114,
    6, 12, 18, 24, 42, 60, 66, 72, 84, 90, 96, 102, 108,
];

const LAPTOP_MODE_DIRECT: i32 = 0x33;

pub struct GigabyteAorusLaptopController {
    dev: Box<dyn HidTransport>,
    is_backlight: bool,
    state: ControllerState,
}

impl GigabyteAorusLaptopController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, is_backlight: bool) -> Self {
        let mut state = new_state(
            if is_backlight {
                "Gigabyte AORUS Laptop Backlight".to_string()
            } else {
                "Gigabyte AORUS Laptop Keyboard".to_string()
            },
            "Gigabyte".to_string(),
            DeviceType::Laptop,
        );
        state.description = "Aorus Laptop".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        if !is_backlight {
            state.modes.push(Mode {
                name: "Direct".to_string(),
                value: LAPTOP_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 0x32,
                brightness: 0x19,
                ..Default::default()
            });
        }

        state.modes.push(Mode {
            name: "Static".to_string(),
            value: 0x01,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::default()],
            color_mode: ModeColorMode::ModeSpecific,
            brightness_min: 0,
            brightness_max: 0x32,
            brightness: 0x19,
            ..Default::default()
        });
        for (mname, val) in [
            ("Breathing", 0x02),
            ("Wave", 0x03),
            ("Reactive", 0x04),
            ("Rainbow", 0x05),
            ("Ripple", 0x06),
            ("Raindrop", 0x0A),
        ] {
            state.modes.push(Mode {
                name: mname.to_string(),
                value: val,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE
                    | if val == 0x05 { ModeFlags::empty() } else { ModeFlags::HAS_MODE_SPECIFIC_COLOR }
                    | if val == 0x03 { ModeFlags::HAS_DIRECTION_LR } else { ModeFlags::empty() },
                speed_min: 1,
                speed_max: 9,
                speed: 5,
                brightness_min: 0,
                brightness_max: 0x32,
                brightness: 0x19,
                direction: ModeDirection::Right,
                colors_min: u32::from(val != 0x05),
                colors_max: u32::from(val != 0x05),
                colors: if val == 0x05 { Vec::new() } else { vec![RgbColor::default()] },
                color_mode: if val == 0x05 { ModeColorMode::None } else { ModeColorMode::ModeSpecific },
                ..Default::default()
            });
        }

        if is_backlight {
            state.zones.push(Zone {
                name: "Backlight".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 0,
                ..Default::default()
            });
            state.leds.push(Led {
                name: "Backlight".to_string(),
                value: 0,
            });
        } else {
            for (i, &kname) in AORUS_LAPTOP_KEYS.iter().enumerate() {
                state.leds.push(Led {
                    name: kname.to_string(),
                    value: AORUS_LAPTOP_POSITIONS[i] as u32,
                });
            }
            state.zones.push(Zone {
                name: "Keyboard".to_string(),
                zone_type: ZoneType::Matrix,
                leds_min: 101,
                leds_max: 101,
                leds_count: 101,
                matrix_map: Some(MatrixMap {
                    width: 19,
                    height: 6,
                    map: AORUS_LAPTOP_MATRIX.to_vec(),
                }),
                start_idx: 0,
                ..Default::default()
            });
        }
        state.setup_colors();

        Self {
            dev,
            is_backlight,
            state,
        }
    }

    fn colour_index(c: RgbColor) -> u8 {
        let div = c.r().max(c.g()).max(c.b()).max(1) as f32;
        let rb = ((c.r() as f32) / div).round() as usize;
        let gb = ((c.g() as f32) / div).round() as usize;
        let bb = ((c.b() as f32) / div).round() as usize;
        const TABLE: [[[u8; 2]; 2]; 2] = [
            [[0x01, 0x04], [0x02, 0x04]],
            [[0x01, 0x06], [0x05, 0x07]],
        ];
        TABLE[rb.min(1)][gb.min(1)][bb.min(1)]
    }

    fn send_feature_checksummed(&self, mut buf: [u8; 9]) {
        let mut checksum = 0xFFu8;
        for &b in &buf[1..8] {
            checksum = checksum.wrapping_sub(b);
        }
        buf[8] = checksum;
        let _ = self.dev.send_feature_report(&buf);
    }

    fn send_custom(&self, brightness: u8) {
        self.send_feature_checksummed([0x00, 0x08, 0x00, 0x33, 0x01, brightness, 0x05, 0x01, 0]);
        let start_pkt = [0x00, 0x92, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x6D];
        let _ = self.dev.send_feature_report(&start_pkt);
        let mut report = [0x00, 0x08, 0, 0, 0, 0, 0, 0, 0];
        let _ = self.dev.get_feature_report(&mut report);
        let second_pkt = [0x00, 0x12, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0xE5];
        let _ = self.dev.send_feature_report(&second_pkt);

        let mut color_data = vec![0u8; 64 * 8];
        for (i, &pos) in AORUS_LAPTOP_POSITIONS.iter().enumerate() {
            if let Some(&c) = self.state.colors.get(i) {
                let off = pos * 4;
                if off + 3 < color_data.len() {
                    color_data[off + 1] = c.r();
                    color_data[off + 2] = c.g();
                    color_data[off + 3] = c.b();
                }
            }
        }
        for i in 0..8 {
            let mut pkt = [0u8; 65];
            pkt[1..65].copy_from_slice(&color_data[i * 64..(i + 1) * 64]);
            let _ = self.dev.write(&pkt);
        }
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        if !self.is_backlight && mode.value == LAPTOP_MODE_DIRECT {
            self.send_custom(mode.brightness as u8);
        } else {
            let c = mode.colors.first().copied().unwrap_or_default();
            let dir = match mode.direction {
                ModeDirection::Left => 0x02,
                ModeDirection::Up => 0x03,
                ModeDirection::Down => 0x04,
                _ => 0x01,
            };
            self.send_feature_checksummed([
                0x00,
                0x08,
                0x00,
                mode.value as u8,
                mode.speed as u8,
                mode.brightness as u8,
                Self::colour_index(c),
                dir,
                0,
            ]);
        }
    }
}

impl RgbController for GigabyteAorusLaptopController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// 3. Gigabyte Aorus Mice & AMP900 Mousepad (0xCC/0xCD HID Feature Reports)
//    M2/M3 (8-byte), XM300/M4/M5/M6/M6 RF/AMP900 (9-byte with leading 0x00)
// ---------------------------------------------------------------------------

#[cfg(test)]
const AORUS_MOUSE_VID: u16 = 0x1044;
#[cfg(test)]
const AORUS_MOUSE_PID: u16 = 0x7A40;

#[derive(Clone, Copy)]
struct AorusCcDevice {
    vid: u16,
    pid: u16,
    name: &'static str,
    dev_type: DeviceType,
    zone_name: &'static str,
    iface: Option<i32>,
    usage_page: u16,
    usage: Option<u16>,
    report_id_zero: bool,
    invert_speed: bool,
    scale_blue_70: bool,
}

const AORUS_CC_DEVICES: &[AorusCcDevice] = &[
    AorusCcDevice { vid: 0x1044, pid: 0x7A40, name: "Gigabyte Aorus M2", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: Some(3), usage_page: 0xFF01, usage: Some(1), report_id_zero: false, invert_speed: false, scale_blue_70: false },
    AorusCcDevice { vid: 0x1044, pid: 0x7A28, name: "Gigabyte Aorus M3", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: Some(3), usage_page: 0xFF01, usage: Some(1), report_id_zero: false, invert_speed: false, scale_blue_70: false },
    AorusCcDevice { vid: 0x1044, pid: 0x7A13, name: "Gigabyte XM300", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: None, usage_page: 0xFF01, usage: None, report_id_zero: true, invert_speed: false, scale_blue_70: false },
    AorusCcDevice { vid: 0x1044, pid: 0x7A36, name: "Gigabyte AORUS M5", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: None, usage_page: 0xFF01, usage: None, report_id_zero: true, invert_speed: false, scale_blue_70: false },
    AorusCcDevice { vid: 0x1044, pid: 0x7A3F, name: "Gigabyte AORUS M4", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: None, usage_page: 0xFF01, usage: None, report_id_zero: true, invert_speed: false, scale_blue_70: false },
    AorusCcDevice { vid: 0x0414, pid: 0x7A55, name: "Gigabyte AORUS M6", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: None, usage_page: 0xFF02, usage: None, report_id_zero: true, invert_speed: true, scale_blue_70: true },
    AorusCcDevice { vid: 0x0414, pid: 0x7A56, name: "Gigabyte AORUS M6 Wireless", dev_type: DeviceType::Mouse, zone_name: "Logo", iface: None, usage_page: 0xFF02, usage: None, report_id_zero: true, invert_speed: false, scale_blue_70: false },
    AorusCcDevice { vid: 0x1044, pid: 0x7A48, name: "Gigabyte AORUS AMP900", dev_type: DeviceType::Mousemat, zone_name: "Mousemat", iface: None, usage_page: 0xFF01, usage: None, report_id_zero: true, invert_speed: false, scale_blue_70: false },
];

pub struct GigabyteAorusMouseController {
    dev: Box<dyn HidTransport>,
    report_id_zero: bool,
    invert_speed: bool,
    scale_blue_70: bool,
    state: ControllerState,
}

impl GigabyteAorusMouseController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let cfg = AORUS_CC_DEVICES
            .iter()
            .find(|d| d.vid == info.vendor_id && d.pid == info.product_id)
            .copied()
            .unwrap_or(AORUS_CC_DEVICES[0]);
        let mut state = new_state(
            cfg.name.to_string(),
            "Gigabyte".to_string(),
            cfg.dev_type,
        );
        state.description = format!("{} Device", cfg.name);
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0xFE,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Pulse".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0,
                speed_max: 10,
                speed: 5,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Color Cycle".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0,
                speed_max: 10,
                speed: 5,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        state.zones.push(Zone {
            name: cfg.zone_name.to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led {
            name: cfg.zone_name.to_string(),
            value: 0,
        });
        state.setup_colors();

        Self {
            dev,
            report_id_zero: cfg.report_id_zero,
            invert_speed: cfg.invert_speed,
            scale_blue_70: cfg.scale_blue_70,
            state,
        }
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        if mode.value == 0xFE {
            let c = self.state.colors[0];
            if self.report_id_zero {
                let _ = self.dev.send_feature_report(&[0x00, 0xCD, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00, 0x00]);
            } else {
                let _ = self.dev.send_feature_report(&[0xCD, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00, 0x00]);
            }
        } else {
            let c = mode.colors.first().copied().unwrap_or_default();
            let blue = if self.scale_blue_70 {
                ((c.b() as f64) * 0.7) as u8
            } else {
                c.b()
            };
            let sp = if self.invert_speed {
                11u8.saturating_sub(mode.speed as u8).min(10)
            } else {
                mode.speed as u8
            };
            if self.report_id_zero {
                let _ = self.dev.send_feature_report(&[
                    0x00, 0xCC, mode.value as u8, mode.brightness as u8, c.r(), c.g(), blue, sp, 0x00,
                ]);
            } else {
                let _ = self.dev.send_feature_report(&[
                    0xCC, mode.value as u8, mode.brightness as u8, c.r(), c.g(), blue, sp, 0x00,
                ]);
            }
        }
    }
}

impl RgbController for GigabyteAorusMouseController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// 4. Gigabyte Aorus CxLedCtrl Devices (C300 GLASS, AC300W LITE, ATC700, P7, H5, Gaming Boxes)
//    0x1044:{0x7A27, 0x7A29, 0x7A30, 0x7A32, 0x7A34, 0x7A3C, 0x7A3D, 0x7A3E} if=0 up=FF01 u=1
// ---------------------------------------------------------------------------

const AORUS_CASE_VID: u16 = 0x1044;
#[cfg(test)]
const AORUS_CASE_PID: u16 = 0x7A30;

const AORUS_CX_DEVICES: &[(u16, &str, DeviceType, &str)] = &[
    (0x7A30, "Gigabyte AORUS C300 GLASS", DeviceType::Case, "Case"),
    (0x7A3D, "Gigabyte AORUS AC300W LITE", DeviceType::Case, "Case"),
    (0x7A27, "Gigabyte AORUS GTX 1070 Gaming Box", DeviceType::Gpu, "Gaming Box"),
    (0x7A3C, "Gigabyte AORUS GTX 1080 Gaming Box", DeviceType::Gpu, "Gaming Box"),
    (0x7A3E, "Gigabyte AORUS Gaming Box", DeviceType::Gpu, "Gaming Box"),
    (0x7A29, "Gigabyte AORUS ATC700", DeviceType::Cooler, "Cooler"),
    (0x7A32, "Gigabyte AORUS P7", DeviceType::Mousemat, "Mousemat"),
    (0x7A34, "Gigabyte AORUS H5", DeviceType::Headset, "Headset"),
];

pub struct GigabyteAorusPcCaseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl GigabyteAorusPcCaseController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let &(_, name, dev_type, zone_name) = AORUS_CX_DEVICES
            .iter()
            .find(|&&(pid, _, _, _)| pid == info.product_id)
            .unwrap_or(&AORUS_CX_DEVICES[0]);
        let mut state = new_state(
            name.to_string(),
            "Gigabyte".to_string(),
            dev_type,
        );
        state.description = format!("{name} Device");
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                speed_min: 0,
                speed_max: 0x0A,
                speed: 0x04,
                ..Default::default()
            },
            Mode {
                name: "Flashing".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                speed_min: 0,
                speed_max: 0x0A,
                speed: 0x04,
                brightness_min: 0,
                brightness_max: 0x0A,
                brightness: 0x0A,
                ..Default::default()
            },
            Mode {
                name: "Double Flashing".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                speed_min: 0,
                speed_max: 0x0A,
                speed: 0x04,
                brightness_min: 0,
                brightness_max: 0x0A,
                brightness: 0x0A,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 0x0A,
                speed: 0x04,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        state.zones.push(Zone {
            name: zone_name.to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led {
            name: zone_name.to_string(),
            value: 0,
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        let c = self.state.colors[0];
        let (r, g, b, send_m, bright, speed) = match mode.value {
            0x00 => (0, 0, 0, 0x01, 0x65, 0x00),
            0x01 => (c.r(), c.g(), c.b(), 0x01, mode.brightness as u8, 0x04),
            0x02 => (c.r(), c.g(), c.b(), 0x02, 0x64, mode.speed as u8),
            0x04 => (0xFF, 0, 0, 0x04, 0x64, mode.speed as u8),
            0x03 | 0x06 => (c.r(), c.g(), c.b(), mode.value as u8, (mode.brightness as u8) * 0x0A, mode.speed as u8),
            _ => return,
        };
        let _ = self.dev.send_feature_report(&[0x00, 0x01, 0xC8, r, g, b, 0x08, 0x01, 0x00]);
        let _ = self.dev.send_feature_report(&[0x00, 0x01, 0xC9, send_m, bright, speed, 0x01, 0x08, 0x00]);
        let _ = self.dev.send_feature_report(&[0x00, 0x01, 0xB6, 0, 0, 0, 0, 0, 0]);
    }
}

impl RgbController for GigabyteAorusPcCaseController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// 5. Gigabyte Castor3 (Aorus Waterforce X II 360) - 0x0414:0x7A5E if=0 up=0000 u=0002
// ---------------------------------------------------------------------------

const CASTOR3_VID: u16 = 0x0414;
const CASTOR3_PID: u16 = 0x7A5E;
const CASTOR3_REPORT_ID: u8 = 0x99;
const CASTOR3_OUT_TOTAL: usize = 6144;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Castor3ColorKind {
    None,
    Single,
    Palette,
}

pub struct GigabyteCastor3Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl GigabyteCastor3Controller {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        Self::send_packet(&*dev, &[0xDE, 0x00]);
        let mut resp = [0u8; 255];
        let n = dev.read_timeout(&mut resp, 500).unwrap_or(0);
        let version = if n > 1 {
            let off = usize::from(resp[0] == CASTOR3_REPORT_ID);
            if n > off + 1 && resp[off] == 0xDE {
                resp[off + 1].to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let mut state = new_state(
            "Gigabyte Aorus Waterforce X II 360".to_string(),
            "Gigabyte".to_string(),
            DeviceType::Cooler,
        );
        state.description = "Gigabyte Aorus Waterforce X II 360 AIO Cooler".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();
        state.version = version;

        let mk = |name: &str, value: i32, flags: ModeFlags, min_c: u32, max_c: u32, cm: ModeColorMode| Mode {
            name: name.to_string(),
            value,
            flags,
            speed_min: 1,
            speed_max: 5,
            speed: 3,
            brightness_min: 1,
            brightness_max: 10,
            brightness: 10,
            colors_min: min_c,
            colors_max: max_c,
            colors: vec![RgbColor::default(); min_c as usize],
            color_mode: cm,
            ..Default::default()
        };

        state.modes = vec![
            mk("Off", 0xFF, ModeFlags::empty(), 0, 0, ModeColorMode::None),
            mk("Static", 0x01, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 1, 1, ModeColorMode::ModeSpecific),
            mk("Pulse", 0x02, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 1, 1, ModeColorMode::ModeSpecific),
            mk("Flash", 0x03, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 1, 1, ModeColorMode::ModeSpecific),
            mk("Double Flash", 0x06, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 1, 1, ModeColorMode::ModeSpecific),
            mk("Color Cycle", 0x04, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0, 0, ModeColorMode::None),
            mk("Color Shift", 0x05, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 1, 8, ModeColorMode::ModeSpecific),
            mk("Gradient", 0x08, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 1, 1, ModeColorMode::ModeSpecific),
            mk("Wave", 0x0A, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0, 0, ModeColorMode::None),
            mk("Cycle Wave", 0x0C, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0, 0, ModeColorMode::None),
            mk("Tricolor", 0x0D, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 3, 3, ModeColorMode::ModeSpecific),
            mk("Spin", 0x0E, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 3, 3, ModeColorMode::ModeSpecific),
            mk("Switch", 0x0F, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS, 2, 2, ModeColorMode::ModeSpecific),
        ];

        state.zones.push(Zone {
            name: "Waterforce Ring".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led {
            name: "Waterforce Ring".to_string(),
            value: 0,
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn send_packet(dev: &dyn HidTransport, payload: &[u8]) {
        let mut buf = vec![0u8; CASTOR3_OUT_TOTAL];
        buf[0] = CASTOR3_REPORT_ID;
        let n = payload.len().min(CASTOR3_OUT_TOTAL - 1);
        buf[1..1 + n].copy_from_slice(&payload[..n]);
        let _ = dev.write(&buf);
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        if mode.value == 0xFF {
            Self::send_packet(&*self.dev, &[0xC9, 0x01, 0x00, 10, 0x02, 0x01]);
            Self::send_packet(&*self.dev, &[0xCD, 0, 0, 0]);
            Self::send_packet(&*self.dev, &[0xB6]);
            return;
        }
        let style = mode.value as u8;
        let (kind, b4, b5) = match style {
            0x01 | 0x02 | 0x03 | 0x06 | 0x08 => (Castor3ColorKind::Single, 0x02, 0x01),
            0x05 | 0x0D | 0x0E | 0x0F => (Castor3ColorKind::Palette, 0x02, 0x02),
            _ => (Castor3ColorKind::None, 0x02, 0x01),
        };
        Self::send_packet(
            &*self.dev,
            &[
                0xC9,
                style,
                (mode.speed as u8).saturating_mul(20),
                mode.brightness as u8,
                b4,
                b5,
            ],
        );
        match kind {
            Castor3ColorKind::Single => {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::from_rgb(0xFF, 0x66, 0));
                Self::send_packet(&*self.dev, &[0xCD, c.r(), c.g(), c.b()]);
            }
            Castor3ColorKind::Palette => {
                let fallback = mode.colors.last().copied().unwrap_or(RgbColor::from_rgb(0xFF, 0, 0));
                for (i, &reg) in [0xB0u8, 0xB1, 0xB2, 0xB3].iter().enumerate() {
                    let c1 = mode.colors.get(i * 2).copied().unwrap_or(fallback);
                    let c2 = mode.colors.get(i * 2 + 1).copied().unwrap_or(fallback);
                    Self::send_packet(
                        &*self.dev,
                        &[reg, style, c1.r(), c1.g(), c1.b(), c2.r(), c2.g(), c2.b(), 0],
                    );
                }
            }
            Castor3ColorKind::None => {}
        }
        Self::send_packet(&*self.dev, &[0xB6]);
    }
}

impl RgbController for GigabyteCastor3Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// 6. Gigabyte Aorus Keyboards (CkLedCtrl 0xCD & CK9LedCtrl 0x20 checksummed)
// ---------------------------------------------------------------------------

const AORUS_KB_VID: u16 = 0x1044;
const AORUS_KB_DEVICES: &[(u16, &str, bool)] = &[
    (0x7A19, "Gigabyte XK700", false),
    (0x7A1A, "Gigabyte XK700", false),
    (0x7A2C, "Gigabyte AORUS K7", false),
    (0x7A2D, "Gigabyte AORUS K7", false),
    (0x7A2E, "Gigabyte AORUS K7", false),
    (0x7A2F, "Gigabyte AORUS K7", false),
    (0x7A4A, "Gigabyte AORUS K1", false),
    (0x7A4B, "Gigabyte AORUS K1", false),
    (0x7A35, "Gigabyte AORUS K9 Optical", true),
];

pub struct GigabyteAorusKeyboardController {
    dev: Box<dyn HidTransport>,
    is_k9: bool,
    state: ControllerState,
}

impl GigabyteAorusKeyboardController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let &(_, name, is_k9) = AORUS_KB_DEVICES
            .iter()
            .find(|&&(pid, _, _)| pid == info.product_id)
            .unwrap_or(&AORUS_KB_DEVICES[0]);
        let mut state = new_state(name.to_string(), "Gigabyte".to_string(), DeviceType::Keyboard);
        state.description = format!("{name} Keyboard");
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();
        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0x01,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
        state.zones.push(Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led { name: "Keyboard".to_string(), value: 0 });
        state.setup_colors();
        Self { dev, is_k9, state }
    }

    fn apply(&self) {
        let c = self.state.colors[0];
        if self.is_k9 {
            let mut buf = [0x00, 0x20, 0x00, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00];
            let sum = buf[1..8].iter().fold(0u8, |a, &b| a.wrapping_add(b));
            buf[8] = 0xFFu8.wrapping_sub(sum);
            let _ = self.dev.send_feature_report(&buf);
        } else {
            let _ = self.dev.send_feature_report(&[0x00, 0xCD, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00, 0x00]);
        }
    }
}

impl RgbController for GigabyteAorusKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// 7. Gigabyte Aorus C9/CD/B6 Devices (AIO, Waterforce X/EX, C700G, 2080Ti/4090 Gaming Boxes)
// ---------------------------------------------------------------------------

const AORUS_C9_DEVICES: &[(u16, u16, &str, DeviceType, &str, u16)] = &[
    (0x1044, 0x7A46, "Gigabyte AORUS Liquid Cooler", DeviceType::Cooler, "Cooler", 0xFF00),
    (0x1044, 0x7A4E, "Gigabyte AORUS Liquid Cooler", DeviceType::Cooler, "Cooler", 0xFF00),
    (0x1044, 0x7A4F, "Gigabyte AORUS Liquid Cooler", DeviceType::Cooler, "Cooler", 0xFF00),
    (0x1044, 0x7A4D, "Gigabyte AORUS Waterforce X", DeviceType::Cooler, "Cooler", 0x0000),
    (0x1044, 0x7A52, "Gigabyte AORUS Waterforce X", DeviceType::Cooler, "Cooler", 0x0000),
    (0x1044, 0x7A53, "Gigabyte AORUS Waterforce EX", DeviceType::Cooler, "Cooler", 0x0000),
    (0x1044, 0x7A49, "Gigabyte AORUS RTX 2080 Ti Gaming Box", DeviceType::Gpu, "Gaming Box", 0xFF01),
    (0x1044, 0x7A4C, "Gigabyte AORUS C700 GLASS", DeviceType::Case, "Case", 0xFF01),
    (0x0414, 0x7A59, "Gigabyte AORUS RTX 4090 Gaming Box", DeviceType::Gpu, "Gaming Box", 0xFF01),
];

pub struct GigabyteAorusC9Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl GigabyteAorusC9Controller {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let &(_, _, name, dev_type, zone_name, _) = AORUS_C9_DEVICES
            .iter()
            .find(|&&(vid, pid, _, _, _, _)| vid == info.vendor_id && pid == info.product_id)
            .unwrap_or(&AORUS_C9_DEVICES[0]);
        let mut state = new_state(name.to_string(), "Gigabyte".to_string(), dev_type);
        state.description = format!("{name} Device");
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Flashing".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Double Flashing".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 6,
                speed: 3,
                brightness_min: 0,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0xFE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        state.zones.push(Zone {
            name: zone_name.to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led { name: zone_name.to_string(), value: 0 });
        state.setup_colors();
        Self { dev, state }
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        let bright = ((mode.brightness as u8) + 1) * 0x0A;
        let speed = mode.speed as u8;
        let (mval, b, s, c) = if mode.value == 0xFE {
            (0x01u8, 0u8, 0x02u8, RgbColor::default())
        } else {
            let color = if mode.color_mode == ModeColorMode::PerLed {
                self.state.colors[0]
            } else {
                mode.colors.first().copied().unwrap_or_default()
            };
            (mode.value as u8, bright, if mode.value == 0x01 { 0x02 } else { speed }, color)
        };
        let _ = self.dev.send_feature_report(&[0x00, 0xC9, mval, b, s, 0x00, 0x00, 0x00, 0x00]);
        if mode.color_mode != ModeColorMode::None || mode.value == 0xFE {
            let _ = self.dev.send_feature_report(&[0x00, 0xCD, c.r(), c.g(), c.b(), 0x00, 0x00, 0x00, 0x00]);
        }
        let _ = self.dev.send_feature_report(&[0x00, 0xB6, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    }
}

impl RgbController for GigabyteAorusC9Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// 8. Gigabyte Aorus 0x99/0xCF Devices (P1200W PSU 6144-byte write, Waterforce H 9-byte feature)
// ---------------------------------------------------------------------------

const AORUS_CF_DEVICES: &[(u16, u16, &str, DeviceType, &str, bool)] = &[
    (0x1044, 0x7A50, "Gigabyte AORUS P1200W", DeviceType::Accessory, "PSU", true),
    (0x1044, 0x7A51, "Gigabyte AORUS Waterforce H", DeviceType::Cooler, "Cooler", false),
];

pub struct GigabyteAorusCfController {
    dev: Box<dyn HidTransport>,
    use_6144_write: bool,
    state: ControllerState,
}

impl GigabyteAorusCfController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let &(_, _, name, dev_type, zone_name, use_6144_write) = AORUS_CF_DEVICES
            .iter()
            .find(|&&(vid, pid, _, _, _, _)| vid == info.vendor_id && pid == info.product_id)
            .unwrap_or(&AORUS_CF_DEVICES[0]);
        let mut state = new_state(name.to_string(), "Gigabyte".to_string(), dev_type);
        state.description = format!("{name} Device");
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();
        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0x01,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
        state.zones.push(Zone {
            name: zone_name.to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led { name: zone_name.to_string(), value: 0 });
        state.setup_colors();
        Self { dev, use_6144_write, state }
    }

    fn apply(&self) {
        let c = self.state.colors[0];
        if self.use_6144_write {
            let mut buf = vec![0u8; CASTOR3_OUT_TOTAL];
            buf[0] = CASTOR3_REPORT_ID;
            buf[1] = 0xCF;
            buf[2] = c.r();
            buf[3] = c.g();
            buf[4] = c.b();
            let _ = self.dev.write(&buf);
        } else {
            let _ = self.dev.send_feature_report(&[
                CASTOR3_REPORT_ID, 0xCF, 0x01, c.r(), c.g(), c.b(), 0x00, 0x00, 0x00,
            ]);
        }
    }
}

impl RgbController for GigabyteAorusCfController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

// ---------------------------------------------------------------------------
// Detector registrations for all Gigabyte AORUS HID families
// ---------------------------------------------------------------------------

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Gigabyte AORUS ATC800",
        HardwareHidMatch::new(
            Some(ATC800_VID),
            Some(ATC800_PID),
            Some(0),
            Some(0xFF01),
            Some(1),
        ),
        |dev, info| Some(Box::new(GigabyteAorusCpuCoolerController::open(dev, info))),
    );

    for &(pid, is_bl) in AORUS_LAPTOP_PIDS {
        let name = if is_bl {
            "Gigabyte AORUS Laptop Backlight"
        } else {
            "Gigabyte AORUS Laptop Keyboard"
        };
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(
                Some(AORUS_LAPTOP_VID),
                Some(pid),
                Some(3),
                Some(0xFF01),
                Some(1),
            ),
            move |dev, info| Some(Box::new(GigabyteAorusLaptopController::open(dev, info, is_bl))),
        );
    }

    for cfg in AORUS_CC_DEVICES {
        register_hid_entry(
            rm,
            cfg.name,
            HardwareHidMatch::new(
                Some(cfg.vid),
                Some(cfg.pid),
                cfg.iface,
                Some(cfg.usage_page),
                cfg.usage,
            ),
            |dev, info| Some(Box::new(GigabyteAorusMouseController::open(dev, info))),
        );
    }

    for &(pid, name, _, _) in AORUS_CX_DEVICES {
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(
                Some(AORUS_CASE_VID),
                Some(pid),
                Some(0),
                Some(0xFF01),
                Some(1),
            ),
            |dev, info| Some(Box::new(GigabyteAorusPcCaseController::open(dev, info))),
        );
    }

    register_hid_entry(
        rm,
        "Gigabyte Aorus Waterforce X II 360",
        HardwareHidMatch::new(
            Some(CASTOR3_VID),
            Some(CASTOR3_PID),
            Some(0),
            Some(0x0000),
            Some(0x0002),
        ),
        |dev, info| Some(Box::new(GigabyteCastor3Controller::open(dev, info))),
    );

    for &(pid, name, is_k9) in AORUS_KB_DEVICES {
        let usage_page = if is_k9 { 0xFF02 } else { 0xFF01 };
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(
                Some(AORUS_KB_VID),
                Some(pid),
                None,
                Some(usage_page),
                None,
            ),
            |dev, info| Some(Box::new(GigabyteAorusKeyboardController::open(dev, info))),
        );
    }

    for &(vid, pid, name, _, _, usage_page) in AORUS_C9_DEVICES {
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(
                Some(vid),
                Some(pid),
                None,
                Some(usage_page),
                None,
            ),
            |dev, info| Some(Box::new(GigabyteAorusC9Controller::open(dev, info))),
        );
    }

    for &(vid, pid, name, _, _, use_6144_write) in AORUS_CF_DEVICES {
        let usage_page = if use_6144_write { 0x0000 } else { 0xFF02 };
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(Some(vid), Some(pid), None, Some(usage_page), None),
            |dev, info| Some(Box::new(GigabyteAorusCfController::open(dev, info))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mk_info(vid: u16, pid: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "Gigabyte".to_string(),
            product_string: "Aorus".to_string(),
            interface_number: 0,
            usage_page: 0xFF01,
            usage: 1,
        }
    }

    #[test]
    fn atc800_mouse_case_laptop_castor3() {
        // 1. ATC800
        let m_atc = MockHidTransport::new();
        let mut atc = GigabyteAorusCpuCoolerController::open(Box::new(m_atc.clone()), &mk_info(ATC800_VID, ATC800_PID));
        assert_eq!(atc.state().zones.len(), 2);
        atc.state_mut().colors[1] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        atc.device_update_zone_leds(1).unwrap();
        let atc_reps = m_atc.feature_reports_sent();
        assert!(atc_reps.iter().any(|r| r == &[0x00, 0xBE, 0, 0, 0, 0, 0, 0, 0xCC]));
        assert!(atc_reps.iter().any(|r| r == &[0x00, 0xBC, 0x11, 0x22, 0x33, 0, 0, 0, 0]));
        assert!(atc_reps.iter().any(|r| r == &[0x00, 0xB6, 0, 0, 0, 0, 0, 0, 0]));
        m_atc.clear();
        atc.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        atc.device_update_zone_leds(0).unwrap();
        assert!(m_atc
            .feature_reports_sent()
            .iter()
            .any(|r| r == &[0x00, 0xB0, 0x01, 0x11, 0x22, 0x33, 0x11, 0x22, 0x33]));

        // Laptop colour_index & backlight PID mapping checks
        assert_eq!(
            GigabyteAorusLaptopController::colour_index(RgbColor::from_rgb(0, 255, 0)),
            0x02
        );
        assert_eq!(
            GigabyteAorusLaptopController::colour_index(RgbColor::from_rgb(0, 0, 255)),
            0x04
        );
        assert_eq!(
            GigabyteAorusLaptopController::colour_index(RgbColor::from_rgb(255, 255, 0)),
            0x05
        );
        assert_eq!(
            AORUS_LAPTOP_PIDS,
            &[
                (0x7A3F, false),
                (0x7A42, true),
                (0x7A43, false),
                (0x7A44, true),
                (0x8005, false),
                (0x8012, true),
            ]
        );

        // 2. Laptop Keyboard custom mode
        let m_lap = MockHidTransport::new();
        let mut lap = GigabyteAorusLaptopController::open(Box::new(m_lap.clone()), &mk_info(AORUS_LAPTOP_VID, 0x7A3F), false);
        assert_eq!(lap.state().leds.len(), 101);
        lap.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        lap.device_update_leds().unwrap();
        assert_eq!(m_lap.writes().len(), 8);
        assert_eq!(m_lap.feature_reports_sent().len(), 3);

        // 3. Mouse
        let m_mouse = MockHidTransport::new();
        let mut mouse = GigabyteAorusMouseController::open(Box::new(m_mouse.clone()), &mk_info(AORUS_MOUSE_VID, AORUS_MOUSE_PID));
        mouse.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
        mouse.device_update_leds().unwrap();
        assert_eq!(m_mouse.feature_reports_sent()[0], vec![0xCD, 0, 1, 2, 3, 0, 0, 0]);

        // 4. Case
        let m_case = MockHidTransport::new();
        let mut case = GigabyteAorusPcCaseController::open(Box::new(m_case.clone()), &mk_info(AORUS_CASE_VID, AORUS_CASE_PID));
        case.state_mut().colors[0] = RgbColor::from_rgb(9, 8, 7);
        case.device_update_leds().unwrap();
        assert_eq!(m_case.feature_reports_sent().len(), 3);
        assert_eq!(m_case.feature_reports_sent()[0][2..6], [0xC8, 9, 8, 7]);

        // 5. Castor3
        let m_c3 = MockHidTransport::new();
        m_c3.push_read_response(vec![CASTOR3_REPORT_ID, 0xDE, 0x02]);
        let mut c3 = GigabyteCastor3Controller::open(Box::new(m_c3.clone()), &mk_info(CASTOR3_VID, CASTOR3_PID));
        assert_eq!(c3.state().version, "2");
        m_c3.clear();
        c3.state_mut().active_mode = 1; // Static
        c3.state_mut().modes[1].colors[0] = RgbColor::from_rgb(0xFF, 0x80, 0x00);
        c3.device_update_mode().unwrap();
        let w = m_c3.writes();
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].len(), CASTOR3_OUT_TOTAL);
        assert_eq!(w[1][1..5], [0xCD, 0xFF, 0x80, 0x00]);
        assert_eq!(w[2][1], 0xB6);

        // 6. Section 1 & 2 additions: M6 (9-byte 0xCC inverted speed), K7 (0xCD), K9 (0x20 checksummed), C9 (Waterforce X), P1200W (6144 write), Waterforce H (9-byte feature)
        let m_m6 = MockHidTransport::new();
        let mut m6 = GigabyteAorusMouseController::open(Box::new(m_m6.clone()), &mk_info(0x0414, 0x7A55));
        assert_eq!(m6.state().name, "Gigabyte AORUS M6");
        m6.state_mut().active_mode = 2; // Pulse, default speed=5 -> inverted 11-5=6
        m6.state_mut().modes[2].colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        m6.device_update_mode().unwrap();
        // Blue scaled by 0.7: (0x30 = 48) * 0.7 = 33 (0x21)
        assert_eq!(m_m6.feature_reports_sent()[0], vec![0x00, 0xCC, 0x02, 100, 0x10, 0x20, 0x21, 6, 0x00]);

        let m_k7 = MockHidTransport::new();
        let mut k7 = GigabyteAorusKeyboardController::open(Box::new(m_k7.clone()), &mk_info(0x1044, 0x7A2C));
        k7.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        k7.device_update_leds().unwrap();
        assert_eq!(m_k7.feature_reports_sent()[0], vec![0x00, 0xCD, 0x00, 0x11, 0x22, 0x33, 0x00, 0x00, 0x00]);

        let m_k9 = MockHidTransport::new();
        let mut k9 = GigabyteAorusKeyboardController::open(Box::new(m_k9.clone()), &mk_info(0x1044, 0x7A35));
        k9.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        k9.device_update_leds().unwrap();
        let k9_rep = &m_k9.feature_reports_sent()[0];
        assert_eq!(&k9_rep[0..8], &[0x00, 0x20, 0x00, 0x00, 0x10, 0x20, 0x30, 0x00]);
        assert_eq!(k9_rep[8], 0xFFu8.wrapping_sub(0x20 + 0x10 + 0x20 + 0x30));

        let m_c9 = MockHidTransport::new();
        let mut wfx = GigabyteAorusC9Controller::open(Box::new(m_c9.clone()), &mk_info(0x1044, 0x7A52));
        wfx.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        wfx.device_update_leds().unwrap();
        let c9_reps = m_c9.feature_reports_sent();
        assert_eq!(c9_reps.len(), 3);
        assert_eq!(c9_reps[0][1..4], [0xC9, 0x01, 0x64]);
        assert_eq!(c9_reps[1][1..5], [0xCD, 0xAA, 0xBB, 0xCC]);
        assert_eq!(c9_reps[2][1], 0xB6);

        let m_psu = MockHidTransport::new();
        let mut psu = GigabyteAorusCfController::open(Box::new(m_psu.clone()), &mk_info(0x1044, 0x7A50));
        psu.state_mut().colors[0] = RgbColor::from_rgb(0xDE, 0xAD, 0xBE);
        psu.device_update_leds().unwrap();
        assert_eq!(m_psu.writes()[0].len(), CASTOR3_OUT_TOTAL);
        assert_eq!(&m_psu.writes()[0][0..5], &[0x99, 0xCF, 0xDE, 0xAD, 0xBE]);

        let m_wfh = MockHidTransport::new();
        let mut wfh = GigabyteAorusCfController::open(Box::new(m_wfh.clone()), &mk_info(0x1044, 0x7A51));
        wfh.state_mut().colors[0] = RgbColor::from_rgb(0x01, 0x02, 0x03);
        wfh.device_update_leds().unwrap();
        assert_eq!(m_wfh.feature_reports_sent()[0], vec![0x99, 0xCF, 0x01, 0x01, 0x02, 0x03, 0x00, 0x00, 0x00]);
    }
}
