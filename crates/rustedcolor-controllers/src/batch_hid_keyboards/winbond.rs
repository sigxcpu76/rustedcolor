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
    KeyboardSize, LayoutValues, keyboard_zone_bits,
};

const WINBOND_VID: u16 = 0x0416;
const WINBOND_GAMING_KEYBOARD_PID: u16 = 0xB23C;
const WINBOND_HID_DATA_LEN: usize = 64;

const WINBOND_GK_MODE_STATIC: i32 = 0;
const WINBOND_GK_MODE_BREATHE: i32 = 1;
const WINBOND_GK_MODE_WAVE: i32 = 2;
const WINBOND_GK_MODE_NEON: i32 = 3;
const WINBOND_GK_MODE_LOGO_NEON: i32 = 4;
const WINBOND_GK_MODE_SNAKE: i32 = 5;
const WINBOND_GK_MODE_REACTIVE: i32 = 6;
const WINBOND_GK_MODE_AURORA: i32 = 7;
const WINBOND_GK_MODE_RIPPLE: i32 = 8;
const WINBOND_GK_MODE_CUSTOM: i32 = 10;

const fn kv(msg_num: u32, idx: u32) -> u32 {
    (msg_num << 8) | idx | (1 << 16)
}

fn additional_mm_leds() -> Vec<KeyboardLed> {
    vec![
        KeyboardLed::new(0, 0, 17, kv(1, 0), KEY_EN_MEDIA_VOLUME_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 18, kv(1, 1), KEY_EN_MEDIA_VOLUME_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 19, kv(1, 2), KEY_EN_MEDIA_MUTE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 20, kv(1, 3), "Key: Cylinder?!", KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    ]
}

fn build_layout_values(kb_size: KeyboardSize, vendor: &str) -> LayoutValues {
    let bits = kb_size.bits();
    let mut kvs = Vec::new();

    if (bits & keyboard_zone_bits::FN_ROW) != 0 {
        kvs.push(kv(0, 0));
        for i in 2..=5 {
            kvs.push(kv(0, i));
        }
        for i in 7..=14 {
            kvs.push(kv(0, i));
        }
    }
    if (bits & keyboard_zone_bits::EXTRA) != 0 {
        for i in 15..=17 {
            kvs.push(kv(0, i));
        }
    }
    if (bits & keyboard_zone_bits::MAIN) != 0 {
        for i in 4..=16 {
            kvs.push(kv(1, i));
        }
        kvs.push(kv(2, 0));
    }
    if (bits & keyboard_zone_bits::EXTRA) != 0 {
        for i in 1..=3 {
            kvs.push(kv(2, i));
        }
    }
    if (bits & keyboard_zone_bits::NUMPAD) != 0 {
        for i in 4..=7 {
            kvs.push(kv(2, i));
        }
    }
    if (bits & keyboard_zone_bits::MAIN) != 0 {
        for i in 8..=17 {
            kvs.push(kv(2, i));
        }
        for i in 0..=2 {
            kvs.push(kv(3, i));
        }
        if vendor != "Hator" {
            kvs.push(kv(3, 3));
        } else {
            kvs.push(kv(3, 4));
        }
    }
    if (bits & keyboard_zone_bits::EXTRA) != 0 {
        for i in 5..=7 {
            kvs.push(kv(3, i));
        }
    }
    if (bits & keyboard_zone_bits::NUMPAD) != 0 {
        for i in 8..=11 {
            kvs.push(kv(3, i));
        }
    }
    if (bits & keyboard_zone_bits::MAIN) != 0 {
        kvs.push(kv(3, 12));
        for i in 14..=17 {
            kvs.push(kv(3, i));
        }
        for i in 0..=8 {
            kvs.push(kv(4, i));
        }
    }
    if (bits & keyboard_zone_bits::NUMPAD) != 0 {
        for i in 12..=14 {
            kvs.push(kv(4, i));
        }
    }
    if (bits & keyboard_zone_bits::MAIN) != 0 {
        kvs.push(kv(4, 16));
        kvs.push(kv(4, 17));
        for i in 0..=9 {
            kvs.push(kv(5, i));
        }
        kvs.push(kv(5, 12));
    }
    if (bits & keyboard_zone_bits::EXTRA) != 0 {
        kvs.push(kv(5, 14));
    }
    if (bits & keyboard_zone_bits::NUMPAD) != 0 {
        kvs.push(kv(5, 16));
        kvs.push(kv(5, 17));
        for i in 0..=1 {
            kvs.push(kv(6, i));
        }
    }
    if (bits & keyboard_zone_bits::MAIN) != 0 {
        for i in 2..=4 {
            kvs.push(kv(6, i));
        }
        kvs.push(kv(6, 8));
        for i in 12..=15 {
            kvs.push(kv(6, i));
        }
    }
    if (bits & keyboard_zone_bits::EXTRA) != 0 {
        kvs.push(kv(6, 17));
        kvs.push(kv(7, 0));
        kvs.push(kv(7, 1));
    }
    if (bits & keyboard_zone_bits::NUMPAD) != 0 {
        kvs.push(kv(7, 3));
        kvs.push(kv(7, 5));
    }

    let mut regional_overlay = HashMap::new();
    let mut iso = vec![
        KeyboardLed::new(0, 3, 12, kv(4, 7), KEY_EN_POUND, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 1, kv(4, 17), KEY_EN_ISO_BACK_SLASH, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    ];
    let mut jis = vec![
        KeyboardLed::new(0, 1, 13, kv(1, 17), KEY_JP_YEN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
    ];
    if kb_size == KeyboardSize::Full {
        let mm = additional_mm_leds();
        iso.extend(mm.clone());
        jis.extend(mm.clone());
        regional_overlay.insert(KeyboardLayout::AnsiQwerty, mm);
    }
    regional_overlay.insert(KeyboardLayout::IsoQwerty, iso);
    regional_overlay.insert(KeyboardLayout::Jis, jis);

    LayoutValues {
        default_values: kvs,
        regional_overlay,
    }
}

pub struct WinbondGamingKeyboardController {
    dev: Box<dyn HidTransport>,
    layout: KeyboardLayout,
    kb_size: KeyboardSize,
    has_logo_light: bool,
    state: ControllerState,
}

impl WinbondGamingKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let using_product_string = !info.product_string.is_empty();
        let name = if using_product_string {
            info.product_string.clone()
        } else {
            dev_name.to_string()
        };

        let mut layout = KeyboardLayout::IsoQwerty;
        let mut kb_size = KeyboardSize::Full;
        let mut has_logo_light = false;
        let vendor = if name.contains("PCMK") {
            if name.contains("TKL") {
                kb_size = KeyboardSize::Tkl;
                has_logo_light = true;
            } else if name.contains("60") {
                kb_size = KeyboardSize::MainOnly;
            }
            "Pulsar".to_string()
        } else if name.contains("Rockfall") || name.contains("Skyfall") {
            layout = KeyboardLayout::AnsiQwerty;
            if name.contains("TKL") {
                kb_size = KeyboardSize::Tkl;
            }
            "Hator".to_string()
        } else {
            "Winbond".to_string()
        };

        let description = if using_product_string {
            format!("{vendor} {name}")
        } else {
            name.clone()
        };

        let state = ControllerState {
            location: format!("HID: {}", info.path_str),
            serial: info.serial_number.clone(),
            name,
            description,
            vendor,
            version: "???".to_string(),
            device_type: DeviceType::Keyboard,
            modes: Self::build_modes(),
            ..Default::default()
        };

        let mut ctrl = Self {
            dev,
            layout,
            kb_size,
            has_logo_light,
            state,
        };
        ctrl.set_version_layout();
        ctrl.setup_zones();
        ctrl
    }

    fn build_modes() -> Vec<Mode> {
        let std_mode = |name: &str, value: i32, flags: ModeFlags, colors: Vec<RgbColor>, cmin: u32, cmax: u32, cmode: ModeColorMode, dir: ModeDirection| Mode {
            name: name.to_string(),
            value,
            flags,
            colors,
            colors_min: cmin,
            colors_max: cmax,
            color_mode: cmode,
            direction: dir,
            brightness_min: 0,
            brightness_max: 4,
            brightness: 1,
            speed_min: 0,
            speed_max: 4,
            speed: 2,
            ..Default::default()
        };

        vec![
            std_mode("Custom", WINBOND_GK_MODE_CUSTOM, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, vec![], 0, 0, ModeColorMode::PerLed, ModeDirection::Left),
            std_mode("Static", WINBOND_GK_MODE_STATIC, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, vec![RgbColor::WHITE], 1, 1, ModeColorMode::ModeSpecific, ModeDirection::Left),
            std_mode("Neon", WINBOND_GK_MODE_NEON, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Left),
            std_mode("Breathing", WINBOND_GK_MODE_BREATHE, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Left),
            std_mode("Wave", WINBOND_GK_MODE_WAVE, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD | ModeFlags::HAS_DIRECTION_HV, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Right),
            std_mode("Snake", WINBOND_GK_MODE_SNAKE, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_DIRECTION_UD, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Down),
            std_mode("Aurora (on keypress)", WINBOND_GK_MODE_AURORA, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_DIRECTION_HV, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Horizontal),
            std_mode("Ripple (on keypress)", WINBOND_GK_MODE_RIPPLE, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Left),
            std_mode("Reactive (on keypress)", WINBOND_GK_MODE_REACTIVE, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE, vec![RgbColor::from_rgb(255, 0, 0), RgbColor::BLACK], 0, 2, ModeColorMode::Random, ModeDirection::Left),
        ]
    }

    fn parse_version_string(&mut self, s: &str) {
        self.state.version = s
            .rfind('V')
            .map(|idx| s[idx..].to_string())
            .unwrap_or_else(|| "???".to_string());

        if let Some(pos) = s.find("CVRGB")
            && pos >= 2
        {
            let lang = &s.as_bytes()[pos - 2..pos];
            self.layout = if lang == b"UK" {
                KeyboardLayout::IsoQwerty
            } else if lang == b"JP" {
                KeyboardLayout::Jis
            } else {
                KeyboardLayout::AnsiQwerty
            };
        }
    }

    fn set_version_layout(&mut self) {
        let mut msg = [0u8; WINBOND_HID_DATA_LEN];
        msg[0] = 0x01;
        msg[1] = 0x0D;
        let _ = self.dev.write(&msg);

        for _ in 0..10 {
            let mut reply = [0u8; WINBOND_HID_DATA_LEN];
            match self.dev.read_timeout(&mut reply, 150) {
                Ok(n) if n > 0 => {
                    if reply[0] != 1 || reply[1] != 0x0D || reply[4] != 0 {
                        continue;
                    }
                    let slice = &reply[2..];
                    let start = slice.iter().position(|&b| b > b' ');
                    if let Some(st) = start {
                        let end = slice[st..].iter().position(|&b| b == 0).map(|p| st + p).unwrap_or(slice.len());
                        if let Ok(s) = std::str::from_utf8(&slice[st..end])
                            && !s.is_empty()
                        {
                            let owned = s.to_string();
                            self.parse_version_string(&owned);
                            return;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn setup_zones(&mut self) {
        let size = match self.kb_size {
            KeyboardSize::Tkl => KeyboardSize::Tkl,
            KeyboardSize::MainOnly => KeyboardSize::MainOnly,
            _ => KeyboardSize::Full,
        };
        let layouts = build_layout_values(size, &self.state.vendor);
        let kb = KeyboardLayoutManager::with_values(self.layout, size, layouts);

        let key_count = kb.get_key_count();
        let mut leds: Vec<Led> = (0..key_count)
            .map(|i| Led {
                name: kb.get_key_name_at(i).to_string(),
                value: kb.get_key_value_at(i),
            })
            .collect();

        let mut zones = vec![Zone {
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

        if self.has_logo_light {
            zones.push(Zone {
                name: "Logo Light".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: key_count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            leds.push(Led {
                name: "Logo LEDs".to_string(),
                value: kv(255, 0),
            });
        }

        self.state.leds = leds;
        self.state.zones = zones;
        self.state.setup_colors();
    }

    fn set_mode_impl(
        &self,
        is_logo: bool,
        effect_mode: u8,
        colors: [[u8; 3]; 2],
        full_color: bool,
        direction: u8,
        speed: u8,
        brightness: u8,
    ) {
        let mut buf = [0u8; WINBOND_HID_DATA_LEN];
        buf[0] = 1;
        buf[1] = if is_logo { 8 } else { 7 };
        buf[5] = if is_logo { 0x0D } else { 0x0E };
        buf[6] = effect_mode;
        buf[7] = brightness;
        buf[8] = speed;
        buf[9..12].copy_from_slice(&colors[0]);
        buf[12..15].copy_from_slice(&colors[1]);
        buf[15] = direction;
        buf[16] = u8::from(full_color);
        let _ = self.dev.write(&buf);
    }

    fn get_direction(dir: ModeDirection, effect: i32) -> u8 {
        match effect {
            WINBOND_GK_MODE_WAVE => match dir {
                ModeDirection::Left => 1,
                ModeDirection::Right => 0,
                ModeDirection::Up => 2,
                ModeDirection::Down => 3,
                ModeDirection::Horizontal => 4,
                ModeDirection::Vertical => 5,
                _ => 0,
            },
            WINBOND_GK_MODE_SNAKE => if dir == ModeDirection::Down { 6 } else { 7 },
            WINBOND_GK_MODE_AURORA => if dir == ModeDirection::Horizontal { 4 } else { 5 },
            _ => 0,
        }
    }
}

impl RgbController for WinbondGamingKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let brightness = self.state.modes[self.state.active_mode].brightness as u8;
        let mut msgs = [[0u8; WINBOND_HID_DATA_LEN]; 8];
        for (i, msg) in msgs.iter_mut().enumerate() {
            msg[0] = 1;
            msg[1] = 9;
            msg[4] = i as u8;
            msg[5] = if i == 7 { 0x12 } else { 0x36 };
        }

        let mut logo_color = RgbColor::from_rgb(128, 128, 128);
        for (i, &c) in self.state.colors.iter().enumerate() {
            let val = self.state.leds[i].value;
            if val == 0 {
                continue;
            }
            let msg_num = ((val >> 8) & 255) as usize;
            if msg_num == 255 {
                logo_color = c;
                continue;
            }
            let msg_idx = msg_num & 7;
            let r_offset = ((val & 255) as usize) * 3 + 6;
            if r_offset + 2 < WINBOND_HID_DATA_LEN {
                msgs[msg_idx][r_offset] = ((c.r() as u32 * 0xC1) / 0xFF) as u8;
                msgs[msg_idx][r_offset + 1] = ((c.g() as u32 * 0xC1) / 0xFF) as u8;
                msgs[msg_idx][r_offset + 2] = ((c.b() as u32 * 0xC1) / 0xFF) as u8;
            }
        }

        for msg in &msgs {
            let _ = self.dev.write(msg);
        }

        if self.has_logo_light {
            let cols = [[logo_color.r(), logo_color.g(), logo_color.b()], [0, 0, 0]];
            self.set_mode_impl(true, WINBOND_GK_MODE_STATIC as u8, cols, false, 0, 3, brightness);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let mut colors = [[0, 0, 255], [0, 0, 0]];
        for i in 0..m.colors.len().min(2) {
            colors[i] = [m.colors[i].r(), m.colors[i].g(), m.colors[i].b()];
        }
        let mut direction = Self::get_direction(m.direction, m.value);
        let full_color = m.color_mode == ModeColorMode::Random || m.value == WINBOND_GK_MODE_CUSTOM;
        self.set_mode_impl(false, m.value as u8, colors, full_color, direction, m.speed as u8, m.brightness as u8);

        if self.has_logo_light {
            let mut logo_mode = m.value;
            let mut logo_speed = m.speed as u8;
            if logo_mode == WINBOND_GK_MODE_NEON {
                logo_mode = WINBOND_GK_MODE_LOGO_NEON;
            } else if logo_mode == WINBOND_GK_MODE_SNAKE {
                logo_mode = WINBOND_GK_MODE_WAVE;
                direction = u8::from(direction == 6);
            } else if logo_mode > WINBOND_GK_MODE_SNAKE {
                logo_mode = WINBOND_GK_MODE_STATIC;
                direction = 0;
                logo_speed = 0;
            }
            self.set_mode_impl(true, logo_mode as u8, colors, full_color, direction, logo_speed, m.brightness as u8);
        }
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const WINBOND_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(WINBOND_VID), Some(WINBOND_GAMING_KEYBOARD_PID))];

pub fn winbond_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(WinbondGamingKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub(super) const DETECTOR_MATCHES: &[HidMatch] =
    &[HidMatch::pu(WINBOND_VID, WINBOND_GAMING_KEYBOARD_PID, 0xFF1B, 0x91)];

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Winbond Gaming Keyboard",
        winbond_detector(DETECTOR_MATCHES[0], "Winbond Gaming Keyboard"),
    );
    rm.register_usb_hid_udev_ids("WinbondGamingKeyboardController", WINBOND_UDEV_IDS);
}
