use std::collections::HashMap;

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};
use crate::batch_hid_keyboards::lenovo_devices::*;

const ITE_VID: u16 = 0x048D;
const LENOVO_VID: u16 = 0x17EF;

const LENOVO_USB_PAGE: u16 = 0xFF89;
const LENOVO_USB_USAGE: u16 = 0x07;
const LENOVO_4ZONE_USAGE: u16 = 0xCC;

const LENOVO_INSTRUCTION_START: u8 = 0x07;
const LENOVO_ZONE_ID_0: u8 = 0xA0;
const LENOVO_HID_PACKET_SIZE: usize = 192;
const LENOVO_MAX_LEDS_PER_PACKET: usize = 0x2F;

// Gen 7/8/9/10 constants
const GEN7_PACKET_SIZE: usize = 960;
const GEN7_REPORT_ID: u8 = 0x07;
const GEN7_DIRECT_MODE: u8 = 0xA1;
const GEN7_GET_ACTIVE_PROFILE: u8 = 0xCA;
const GEN7_SAVE_PROFILE: u8 = 0xCB;
const GEN7_GET_PROFILE: u8 = 0xCC;
const GEN7_GET_BRIGHTNESS: u8 = 0xCD;
const GEN7_SET_BRIGHTNESS: u8 = 0xCE;
const GEN7_SET_DIRECT_MODE: u8 = 0xD0;

const MODE_SCREW_RAINBOW: i32 = 0x01;
const MODE_RAINBOW_WAVE: i32 = 0x02;
const MODE_COLOR_CHANGE: i32 = 0x03;
const MODE_COLOR_PULSE: i32 = 0x04;
const MODE_COLOR_WAVE: i32 = 0x05;
const MODE_SMOOTH: i32 = 0x06;
const MODE_RAIN: i32 = 0x07;
const MODE_RIPPLE: i32 = 0x08;
const MODE_AUDIO_BOUNCE: i32 = 0x09;
const MODE_AUDIO_RIPPLE: i32 = 0x0A;
const MODE_STATIC: i32 = 0x0B;
const MODE_TYPE: i32 = 0x0C;
const MODE_DIRECT: i32 = 0x0D;

// 4-Zone constants
const LENOVO_4ZONE_PACKET_SIZE: usize = 33;
const IDEAPAD_315ACH6: u16 = 0xC963;
const LEGION_5_2023_PID: u16 = 0xC985;
const LEGION_5_2023_IDEAPAD_PID: u16 = 0xC984;
const LEGION_5_2022_PID: u16 = 0xC975;
const LEGION_5_2022_IDEAPAD_PID: u16 = 0xC973;
const LEGION_5_2021_PID: u16 = 0xC965;
const LEGION_5_2021_IDEAPAD_PID: u16 = 0xC963;
const LEGION_5_2020_PID: u16 = 0xC955;

const LENOVO_4ZONE_EFFECT_STATIC: u32 = 1;
const LENOVO_4ZONE_EFFECT_BREATH: u32 = 3;
const LENOVO_4ZONE_EFFECT_WAVE: u32 = 4;
const LENOVO_4ZONE_EFFECT_SMOOTH: u32 = 6;

// K500 constants
const LEGION_K500_PID: u16 = 0x60D5;
const K500_DATA_SIZE: usize = 64;
const K500_BRIGHTNESS_DEFAULT: u32 = 2;
const K500_BRIGHTNESS_MIN: u32 = 0;
const K500_BRIGHTNESS_MAX: u32 = 2;
const K500_SPEED_DEFAULT: u32 = 3;
const K500_SPEED_MIN: u32 = 0;
const K500_SPEED_MAX: u32 = 3;

const K500_MODE_STATIC: i32 = 0x01;
const K500_MODE_SPIRAL: i32 = 0x02;
const K500_MODE_LASER: i32 = 0x03;
const K500_MODE_DRIFTING: i32 = 0x04;
const K500_MODE_FADING_TRACE: i32 = 0x05;
const K500_MODE_CUSTOMIZE: i32 = 0x06;
const K500_MODE_BREATHING: i32 = 0x07;
const K500_MODE_BREATHING_RAINBOW: i32 = 0x08;
const K500_MODE_STARLIGHT: i32 = 0x09;
const K500_MODE_STARLIGHT_DUAL: i32 = 0x0A;
const K500_MODE_SURFING: i32 = 0x0B;

// K510 constants
const LEGION_K510_PID: u16 = 0x619A;
const K510_IFACE: i32 = 0x01;
const K510_PAGE: u16 = 0xFF1C;
const K510_USAGE: u16 = 0x0092;
const K510_DATA_SIZE: usize = 64;
const K510_BRIGHTNESS_DEFAULT: u32 = 2;
const K510_BRIGHTNESS_MIN: u32 = 0;
const K510_BRIGHTNESS_MAX: u32 = 2;
const K510_SPEED_DEFAULT: u32 = 2;
const K510_SPEED_MIN: u32 = 4;
const K510_SPEED_MAX: u32 = 0;

// M300 constants
const LEGION_M300_PID: u16 = 0x60E4;
const M300_PAGE: u16 = 0xFF01;
const M300_USAGE: u16 = 0x01;
const M300_DATA_SIZE: usize = 0x41;
const M300_MAX_BRIGHT: u32 = 0x64;
const M300_MIN_BRIGHT: u32 = 0x01;
const M300_MODE_OFF: i32 = 0x00;
const M300_MODE_RAINBOW: i32 = 0x01;
const M300_MODE_BREATHING: i32 = 0x02;
const M300_MODE_STATIC: i32 = 0x03;

// =========================================================================
// 1. Lenovo USB Controller (Y740 / Y750 / Y750S / Y760 / Y760S)
// =========================================================================

pub struct LenovoUsbController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LenovoUsbController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mut state = ControllerState {
            device_type: DeviceType::Keyboard,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Lenovo".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
        state.active_mode = 0;

        let mut ctrl = Self { dev, state };

        ctrl.send_basic_instruction(0xB2);

        let mut keyboard_type = LenovoKeyboard::Ansi;
        let mut chassis_size = LenovoSize::Unknown;

        match info.product_id {
            LEGION_Y740 => {
                let r1 = ctrl.get_information(0x01);
                chassis_size = if r1.len() > 4 && r1[4] <= 100 {
                    LenovoSize::Fifteen
                } else {
                    LenovoSize::Seventeen
                };
                let r4 = ctrl.get_information(0x04);
                if r4.len() > 4 && (16..=48).contains(&r4[4]) {
                    keyboard_type = LenovoKeyboard::Iso;
                }
                let size_str = match chassis_size {
                    LenovoSize::Fifteen => "15\"",
                    LenovoSize::Seventeen => "17\"",
                    LenovoSize::Unknown => "Unknown",
                };
                ctrl.state.description = format!("Lenovo Y740 {} {}", size_str, kbd_to_str(keyboard_type));
            }
            LEGION_Y750 => {
                let r4 = ctrl.get_information(0x04);
                if r4.len() > 4 {
                    if r4[4] == 41 {
                        keyboard_type = LenovoKeyboard::Japan;
                    } else if (16..=40).contains(&r4[4]) {
                        keyboard_type = LenovoKeyboard::Iso;
                    }
                }
                ctrl.state.description = format!("Lenovo Y750 {}", kbd_to_str(keyboard_type));
            }
            LEGION_Y750S => {
                let r1 = ctrl.get_information(0x01);
                if r1.len() > 4 {
                    if r1[4] == 0x97 {
                        keyboard_type = LenovoKeyboard::Japan;
                    } else if r1[4] == 0x91 {
                        keyboard_type = LenovoKeyboard::Iso;
                    }
                }
                ctrl.state.description = format!("Lenovo Y750S {}", kbd_to_str(keyboard_type));
            }
            LEGION_Y760 => {
                let r7 = ctrl.get_information(0x07);
                if r7.len() > 4 {
                    if r7[4] == 41 {
                        keyboard_type = LenovoKeyboard::Japan;
                    } else if (16..=40).contains(&r7[4]) {
                        keyboard_type = LenovoKeyboard::Iso;
                    }
                }
                ctrl.state.description = format!("Lenovo Y760 {}", kbd_to_str(keyboard_type));
            }
            LEGION_Y760S => {
                let r1 = ctrl.get_information(0x01);
                if r1.len() > 4 {
                    if r1[4] == 0x97 {
                        keyboard_type = LenovoKeyboard::Japan;
                    } else if r1[4] == 0x8F {
                        keyboard_type = LenovoKeyboard::Iso;
                    }
                }
                ctrl.state.description = format!("Lenovo Y760S {}", kbd_to_str(keyboard_type));
            }
            _ => {}
        }

        ctrl.setup_zones(info.product_id, keyboard_type, chassis_size);
        ctrl
    }

    fn send_basic_instruction(&self, instruction: u8) {
        let mut buf = [0u8; LENOVO_HID_PACKET_SIZE];
        buf[0] = LENOVO_INSTRUCTION_START;
        buf[1] = instruction;
        let _ = self.dev.send_feature_report(&buf);
    }

    fn get_information(&self, info_id: u8) -> Vec<u8> {
        let mut buf = [0u8; LENOVO_HID_PACKET_SIZE];
        buf[0] = LENOVO_INSTRUCTION_START;
        buf[1] = info_id;
        let _ = self.dev.send_feature_report(&buf);
        let mut read_buf = [0u8; LENOVO_HID_PACKET_SIZE];
        read_buf[0] = LENOVO_INSTRUCTION_START;
        match self.dev.get_feature_report(&mut read_buf) {
            Ok(n) if n > 0 => read_buf[..n.min(LENOVO_HID_PACKET_SIZE)].to_vec(),
            _ => Vec::new(),
        }
    }

    fn set_zone_leds(&self, zone_num: u8, led_colors: &[(u8, RgbColor)]) {
        let mut curr = 0;
        while curr < led_colors.len() {
            let mut buf = [0u8; LENOVO_HID_PACKET_SIZE];
            buf[0] = LENOVO_INSTRUCTION_START;
            buf[1] = LENOVO_ZONE_ID_0.wrapping_add(zone_num);
            let mut count = 0usize;
            while count < LENOVO_MAX_LEDS_PER_PACKET && curr < led_colors.len() {
                let offset = (count * 4) + 4;
                let (led_num, color) = led_colors[curr];
                buf[offset] = led_num;
                buf[offset + 1] = color.r();
                buf[offset + 2] = color.g();
                buf[offset + 3] = color.b();
                count += 1;
                curr += 1;
            }
            buf[2] = count as u8;
            let _ = self.dev.send_feature_report(&buf);
        }
    }

    fn set_single_led(&self, zone_num: u8, led_num: u8, color: RgbColor) {
        let mut buf = [0u8; LENOVO_HID_PACKET_SIZE];
        buf[0] = LENOVO_INSTRUCTION_START;
        buf[1] = LENOVO_ZONE_ID_0.wrapping_add(zone_num);
        buf[2] = 1;
        buf[3] = 0;
        buf[4] = led_num;
        buf[5] = color.r();
        buf[6] = color.g();
        buf[7] = color.b();
        let _ = self.dev.send_feature_report(&buf);
    }

    fn setup_zones(&mut self, pid: u16, keyboard_type: LenovoKeyboard, chassis_size: LenovoSize) {
        let mut lenovo_zones: Vec<&'static LenovoZone> = Vec::new();
        match pid {
            LEGION_Y740 => {
                match chassis_size {
                    LenovoSize::Fifteen => match keyboard_type {
                        LenovoKeyboard::Iso => lenovo_zones.push(&LENOVO_LEGION_Y740_15_KBD_ISO),
                        _ => lenovo_zones.push(&LENOVO_LEGION_Y740_15_KBD_ANSI),
                    },
                    _ => match keyboard_type {
                        LenovoKeyboard::Iso => lenovo_zones.push(&LENOVO_LEGION_Y740_17_KBD_ISO),
                        _ => lenovo_zones.push(&LENOVO_LEGION_Y740_17_KBD_ANSI),
                    },
                }
                lenovo_zones.push(&LENOVO_LEGION_Y740_LOGO);
                lenovo_zones.push(&LENOVO_LEGION_Y740_PWRBTN);
                lenovo_zones.push(&LENOVO_LEGION_Y740_VENTS);
                lenovo_zones.push(&LENOVO_LEGION_Y740_PORTS);
            }
            LEGION_Y750 => {
                lenovo_zones.push(match keyboard_type {
                    LenovoKeyboard::Japan => &LENOVO_LEGION_Y760_KBD_JP,
                    LenovoKeyboard::Iso => &LENOVO_LEGION_Y760_KBD_ISO,
                    _ => &LENOVO_LEGION_Y760_KBD_ANSI,
                });
                lenovo_zones.push(&LENOVO_LEGION_Y750_LOGO);
                lenovo_zones.push(&LENOVO_LEGION_Y750_VENTS);
                lenovo_zones.push(&LENOVO_LEGION_Y750_NEON);
            }
            LEGION_Y750S | LEGION_Y760S => {
                lenovo_zones.push(match keyboard_type {
                    LenovoKeyboard::Japan => &LENOVO_LEGION_Y760_KBD_JP,
                    LenovoKeyboard::Iso => &LENOVO_LEGION_Y760_KBD_ISO,
                    _ => &LENOVO_LEGION_Y760_KBD_ANSI,
                });
            }
            LEGION_Y760 => {
                lenovo_zones.push(match keyboard_type {
                    LenovoKeyboard::Japan => &LENOVO_LEGION_Y760_KBD_JP,
                    LenovoKeyboard::Iso => &LENOVO_LEGION_Y760_KBD_ISO,
                    _ => &LENOVO_LEGION_Y760_KBD_ANSI,
                });
                lenovo_zones.push(&LENOVO_LEGION_Y760_LOGO);
                lenovo_zones.push(&LENOVO_LEGION_Y760_VENT_LEFT);
                lenovo_zones.push(&LENOVO_LEGION_Y760_VENT_RIGHT);
                lenovo_zones.push(&LENOVO_LEGION_Y760_VENT_BACK_RIGHT);
                lenovo_zones.push(&LENOVO_LEGION_Y760_VENT_BACK_LEFT);
                lenovo_zones.push(&LENOVO_LEGION_Y760_NEON);
            }
            LEGION_S7GEN7 | LEGION_S7GEN8 => {
                lenovo_zones.push(&LEGION7_GEN7AND8_KBD_ANSI);
            }
            LEGION_7GEN7 => {
                lenovo_zones.push(&LEGION7_GEN7AND8_KBD_ANSI);
                lenovo_zones.push(&LENOVO_LEGION_7GEN7_LOGO);
                lenovo_zones.push(&LENOVO_LEGION_7GEN7_VENTS);
                lenovo_zones.push(&LEGION7_GEN7AND8_NEON);
            }
            LEGION_7GEN8 | LEGION_7GEN9 | LEGION_7GEN9_H => {
                lenovo_zones.push(&LEGION7_GEN7AND8_KBD_ANSI);
                lenovo_zones.push(&LEGION7_GEN7AND8_NEON);
            }
            _ => {}
        }

        for lz in lenovo_zones {
            let count = (lz.end - lz.start + 1) as u32;
            let start_idx = self.state.leds.len();
            let matrix_map = if lz.zone_type == ZoneType::Matrix {
                lz.matrix_map.map(|m| MatrixMap {
                    height: lz.height,
                    width: lz.width,
                    map: m.to_vec(),
                })
            } else {
                None
            };

            self.state.zones.push(Zone {
                name: lz.name.to_string(),
                zone_type: lz.zone_type,
                leds_min: count,
                leds_max: count,
                leds_count: count,
                start_idx,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            });

            for idx in lz.start..=lz.end {
                let ll = &lz.leds[idx];
                self.state.leds.push(Led {
                    name: ll.name.to_string(),
                    value: ((lz.id as u32) << 8) | (ll.led_num as u32),
                });
            }
        }

        self.state.setup_colors();
    }
}

impl Drop for LenovoUsbController {
    fn drop(&mut self) {
        self.send_basic_instruction(0xB1);
    }
}

fn kbd_to_str(kb: LenovoKeyboard) -> &'static str {
    match kb {
        LenovoKeyboard::Ansi => "ANSI",
        LenovoKeyboard::Iso => "ISO",
        LenovoKeyboard::Japan => "JAPAN",
    }
}

impl RgbController for LenovoUsbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        let mut prev_zone_id: Option<u8> = None;
        let mut curr_map: Vec<(u8, RgbColor)> = Vec::new();
        for (i, led) in self.state.leds.iter().enumerate() {
            let zone_id = (led.value >> 8) as u8;
            if let Some(prev) = prev_zone_id {
                if zone_id != prev && prev != 0 {
                    self.set_zone_leds(prev, &curr_map);
                    curr_map.clear();
                }
            }
            prev_zone_id = Some(zone_id);
            curr_map.push(((led.value & 0xFF) as u8, self.state.colors[i]));
        }
        if !curr_map.is_empty() {
            if let Some(prev) = prev_zone_id {
                self.set_zone_leds(prev, &curr_map);
            }
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        let Some(z) = self.state.zones.get(zone) else {
            return Ok(());
        };
        if z.leds_count == 0 {
            return Ok(());
        }
        let start = z.start_idx;
        let count = z.leds_count as usize;
        let zone_id = (self.state.leds[start].value >> 8) as u8;
        let map: Vec<(u8, RgbColor)> = (0..count)
            .map(|i| {
                let idx = start + i;
                ((self.state.leds[idx].value & 0xFF) as u8, self.state.colors[idx])
            })
            .collect();
        self.set_zone_leds(zone_id, &map);
        Ok(())
    }
    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        if led < self.state.leds.len() {
            let val = self.state.leds[led].value;
            self.set_single_led((val >> 8) as u8, (val & 0xFF) as u8, self.state.colors[led]);
        }
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// 2. Lenovo Gen 7 / 8 / 9 / 10 Controller
// =========================================================================

static LEGION_5GEN10_24ZONE_LEDS: &[LenovoLed] = &[
    LenovoLed { led_num: 0x01, name: "Zone R1C1" },
    LenovoLed { led_num: 0x02, name: "Zone R1C2" },
    LenovoLed { led_num: 0x03, name: "Zone R1C3" },
    LenovoLed { led_num: 0x04, name: "Zone R1C4" },
    LenovoLed { led_num: 0x05, name: "Zone R1C5" },
    LenovoLed { led_num: 0x06, name: "Zone R1C6" },
    LenovoLed { led_num: 0x07, name: "Zone R2C1" },
    LenovoLed { led_num: 0x08, name: "Zone R2C2" },
    LenovoLed { led_num: 0x09, name: "Zone R2C3" },
    LenovoLed { led_num: 0x0A, name: "Zone R2C4" },
    LenovoLed { led_num: 0x0B, name: "Zone R2C5" },
    LenovoLed { led_num: 0x0C, name: "Zone R2C6" },
    LenovoLed { led_num: 0x0D, name: "Zone R3C1" },
    LenovoLed { led_num: 0x0E, name: "Zone R3C2" },
    LenovoLed { led_num: 0x0F, name: "Zone R3C3" },
    LenovoLed { led_num: 0x10, name: "Zone R3C4" },
    LenovoLed { led_num: 0x11, name: "Zone R3C5" },
    LenovoLed { led_num: 0x12, name: "Zone R3C6" },
    LenovoLed { led_num: 0x13, name: "Zone R4C1" },
    LenovoLed { led_num: 0x14, name: "Zone R4C2" },
    LenovoLed { led_num: 0x15, name: "Zone R4C3" },
    LenovoLed { led_num: 0x16, name: "Zone R4C4" },
    LenovoLed { led_num: 0x17, name: "Zone R4C5" },
    LenovoLed { led_num: 0x18, name: "Zone R4C6" },
];

static LEGION_5GEN10_24ZONE_MATRIX_MAP: &[u32] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
];

static LEGION_5GEN10_KBD_24ZONE: LenovoZone = LenovoZone {
    name: "Keyboard (24-zone)",
    zone_type: ZoneType::Matrix,
    id: 0,
    height: 4,
    width: 6,
    matrix_map: Some(LEGION_5GEN10_24ZONE_MATRIX_MAP),
    leds: LEGION_5GEN10_24ZONE_LEDS,
    start: 0,
    end: 23,
};

static LEGION_5GEN10_ZONE_VIZ_COLORS: [u32; 24] = [
    0xFF0000, 0x00FFFF, 0xFFFF00, 0x0000FF, 0x00FF00, 0xFF00FF,
    0xFF7F00, 0x007FFF, 0x7FFF00, 0x7F00FF, 0xFF007F, 0x00FF7F,
    0xFFD700, 0x0055FF, 0x55FF00, 0xFF0055, 0x00BFFF, 0xBF00FF,
    0xFF3B00, 0x00FF3B, 0x3B00FF, 0xFF1493, 0x14FF93, 0x9314FF,
];

#[derive(Clone, Default)]
struct LedGroup {
    mode: u8,
    speed: u8,
    spin: u8,
    direction: u8,
    color_mode: u8,
    colors: Vec<RgbColor>,
    leds: Vec<u16>,
}

fn uses_gen10_packet_format(pid: u16) -> bool {
    pid == LEGION_7GEN10 || pid == LEGION_5GEN10
}

fn is_24zone_device(pid: u16) -> bool {
    pid == LEGION_5GEN10
}

fn is_keyboard_only_device(pid: u16) -> bool {
    pid == LEGION_5GEN10
}

fn set_gen10_payload_length(pid: u16, buf: &mut [u8], payload_len: u16) {
    if !uses_gen10_packet_format(pid) {
        return;
    }
    buf[2] = (payload_len & 0xFF) as u8;
    buf[3] = ((payload_len >> 8) & 0xFF) as u8;
}

pub struct LenovoGen7And8UsbController {
    dev: Box<dyn HidTransport>,
    pid: u16,
    state: ControllerState,
    led_id_to_index: HashMap<u32, usize>,
    last_mode: usize,
    direct_enabled: bool,
    brightness: u32,
    profile_id: u8,
}

impl LenovoGen7And8UsbController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let pid = info.product_id;
        let yellow = RgbColor::from_rgb(0xFF, 0xF5, 0x00);

        let mut modes = vec![
            Mode {
                name: "Screw Rainbow".to_string(),
                value: MODE_SCREW_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 9,
                direction: ModeDirection::Right,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: MODE_RAINBOW_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 9,
                direction: ModeDirection::Right,
                ..Default::default()
            },
            Mode {
                name: "Color Change".to_string(),
                value: MODE_COLOR_CHANGE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            },
            Mode {
                name: "Color Pulse".to_string(),
                value: MODE_COLOR_PULSE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            },
            Mode {
                name: "Color Wave".to_string(),
                value: MODE_COLOR_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                direction: ModeDirection::Right,
                ..Default::default()
            },
            Mode {
                name: "Smooth".to_string(),
                value: MODE_SMOOTH,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            },
        ];

        if !is_24zone_device(pid) {
            modes.push(Mode {
                name: "Rain".to_string(),
                value: MODE_RAIN,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            });
        }

        if !is_keyboard_only_device(pid) {
            modes.push(Mode {
                name: "Ripple".to_string(),
                value: MODE_RIPPLE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            });
            modes.push(Mode {
                name: "Audio Bounce Lighting".to_string(),
                value: MODE_AUDIO_BOUNCE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            });
            modes.push(Mode {
                name: "Audio Ripple Lighting".to_string(),
                value: MODE_AUDIO_RIPPLE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            });
        }

        modes.push(Mode {
            name: "Static".to_string(),
            value: MODE_STATIC,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::PerLed,
            brightness_min: 0,
            brightness_max: 9,
            ..Default::default()
        });

        if !is_24zone_device(pid) {
            modes.push(Mode {
                name: "Type Lighting".to_string(),
                value: MODE_TYPE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 3,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                colors: vec![yellow, RgbColor::BLACK, RgbColor::BLACK, RgbColor::BLACK],
                color_mode: ModeColorMode::Random,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            });
        }

        if !is_keyboard_only_device(pid) {
            modes.push(Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 9,
                ..Default::default()
            });
        }

        let description = match pid {
            LEGION_S7GEN7 => "Lenovo Legion 7 Slim Generation 7",
            LEGION_7GEN7 => "Lenovo Legion 7 Generation 7",
            LEGION_S7GEN8 => "Lenovo Legion 7 Slim Generation 8",
            LEGION_7GEN8 => "Lenovo Legion 7 Generation 8",
            LEGION_7GEN9 | LEGION_7GEN9_H => "Lenovo Legion 7 Generation 9",
            LEGION_7GEN10 => "Lenovo Legion 7 Generation 10",
            LEGION_5GEN10 => "Lenovo Legion 5 Gen 10",
            _ => "Lenovo Legion Gen7/8",
        }
        .to_string();

        let mut state = ControllerState {
            device_type: DeviceType::Keyboard,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Lenovo".to_string();
        state.description = description;
        state.location = format!("HID: {}", info.path_str);
        state.modes = modes;
        state.active_mode = 0;

        let mut ctrl = Self {
            dev,
            pid,
            state,
            led_id_to_index: HashMap::new(),
            last_mode: 0,
            direct_enabled: false,
            brightness: 0,
            profile_id: 0x01,
        };

        let brightness = ctrl.get_current_brightness() as u32;
        let profile_id = ctrl.get_current_profile_id();
        ctrl.brightness = brightness;
        ctrl.profile_id = profile_id;
        for m in &mut ctrl.state.modes {
            m.brightness = brightness;
        }

        ctrl.setup_zones();

        ctrl.state.active_mode = ctrl
            .state
            .modes
            .iter()
            .position(|m| m.value == MODE_STATIC)
            .unwrap_or(0);
        ctrl.read_device_settings();
        ctrl.last_mode = ctrl.state.active_mode;
        ctrl
    }

    fn send_feature(&self, buf: &[u8]) -> Result<()> {
        self.dev.send_feature_report(buf)
    }

    fn get_feature(&self, buf: &[u8]) -> Vec<u8> {
        let _ = self.send_feature(buf);
        let mut read_buf = [0u8; GEN7_PACKET_SIZE];
        read_buf[0] = GEN7_REPORT_ID;
        match self.dev.get_feature_report(&mut read_buf) {
            Ok(n) if n > 0 => read_buf[..n.min(GEN7_PACKET_SIZE)].to_vec(),
            _ => Vec::new(),
        }
    }

    fn get_current_profile_id(&self) -> u8 {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_GET_ACTIVE_PROFILE;
        buf[2] = 0xC0;
        buf[3] = 0x03;
        set_gen10_payload_length(self.pid, &mut buf, 1);
        let resp = self.get_feature(&buf);
        if resp.len() > 4 {
            resp[4]
        } else {
            0x01
        }
    }

    fn get_current_brightness(&self) -> u8 {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_GET_BRIGHTNESS;
        buf[2] = 0xC0;
        buf[3] = 0x03;
        set_gen10_payload_length(self.pid, &mut buf, 1);
        let resp = self.get_feature(&buf);
        if resp.len() > 4 {
            resp[4]
        } else {
            0x00
        }
    }

    fn set_brightness_hw(&self, brightness: u8) -> Result<()> {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_SET_BRIGHTNESS;
        buf[2] = 0xC0;
        buf[3] = 0x03;
        buf[4] = brightness;
        set_gen10_payload_length(self.pid, &mut buf, 1);
        self.send_feature(&buf)
    }

    fn set_leds_direct_on(&self, profile_id: u8) -> Result<()> {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_SET_DIRECT_MODE;
        buf[2] = 0xC0;
        buf[3] = 0x03;
        buf[4] = 0x01;
        buf[5] = profile_id;
        set_gen10_payload_length(self.pid, &mut buf, 2);
        self.send_feature(&buf)
    }

    fn set_leds_direct_off(&self, profile_id: u8) -> Result<()> {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_SET_DIRECT_MODE;
        buf[2] = 0xC0;
        buf[3] = 0x03;
        buf[4] = 0x02;
        buf[5] = profile_id;
        set_gen10_payload_length(self.pid, &mut buf, 2);
        self.send_feature(&buf)
    }

    fn set_leds_direct(&self) -> Result<()> {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_DIRECT_MODE;
        let mut i = 2usize;
        if !uses_gen10_packet_format(self.pid) {
            buf[2] = 0xC0;
            buf[3] = 0x03;
        }
        i += 2;
        let mut count = 0usize;
        for idx in 0..self.state.leds.len() {
            if i + 5 > GEN7_PACKET_SIZE {
                break;
            }
            let val = self.state.leds[idx].value;
            let c = self.state.colors[idx];
            buf[i] = (val & 0xFF) as u8;
            buf[i + 1] = ((val >> 8) & 0xFF) as u8;
            buf[i + 2] = c.r();
            buf[i + 3] = c.g();
            buf[i + 4] = c.b();
            i += 5;
            count += 1;
        }
        set_gen10_payload_length(self.pid, &mut buf, (count * 5) as u16);
        self.send_feature(&buf)
    }

    fn set_leds_by_group(&self, profile_id: u8, groups: &[LedGroup]) -> Result<()> {
        if groups.is_empty() {
            return Ok(());
        }
        let mut group = 0usize;
        while group < groups.len() {
            let mut buf = [0u8; GEN7_PACKET_SIZE];
            let mut i = 0usize;
            buf[i] = GEN7_REPORT_ID;
            i += 1;
            buf[i] = GEN7_SAVE_PROFILE;
            i += 1;
            buf[i] = 0xC0;
            i += 1;
            buf[i] = 0x03;
            i += 1;
            buf[i] = profile_id;
            i += 1;
            buf[i] = 0x01;
            i += 1;
            buf[i] = 0x01;
            i += 1;

            while group < groups.len() && i < GEN7_PACKET_SIZE - 21 {
                let g = &groups[group];
                buf[i] = (group as u8).wrapping_add(1);
                i += 1;
                buf[i] = 0x06;
                i += 1;
                buf[i] = 0x01;
                i += 1;
                buf[i] = g.mode;
                i += 1;
                buf[i] = 0x02;
                i += 1;
                buf[i] = g.speed;
                i += 1;
                buf[i] = 0x03;
                i += 1;
                buf[i] = g.spin;
                i += 1;
                buf[i] = 0x04;
                i += 1;
                buf[i] = g.direction;
                i += 1;
                buf[i] = 0x05;
                i += 1;
                buf[i] = g.color_mode;
                i += 1;
                buf[i] = 0x06;
                i += 1;
                buf[i] = 0x00;
                i += 1;

                buf[i] = g.colors.len() as u8;
                i += 1;
                for &c in &g.colors {
                    if i + 3 > GEN7_PACKET_SIZE {
                        break;
                    }
                    buf[i] = c.r();
                    buf[i + 1] = c.g();
                    buf[i + 2] = c.b();
                    i += 3;
                }

                let led_count = g.leds.len().min((GEN7_PACKET_SIZE - i) / 2);
                buf[i] = led_count as u8;
                i += 1;
                for &led_id in g.leds.iter().take(led_count) {
                    buf[i] = (led_id & 0xFF) as u8;
                    buf[i + 1] = ((led_id >> 8) & 0xFF) as u8;
                    i += 2;
                }
                group += 1;
            }

            if uses_gen10_packet_format(self.pid) {
                set_gen10_payload_length(self.pid, &mut buf, i.saturating_sub(4) as u16);
            } else {
                buf[2] = i as u8;
            }
            self.send_feature(&buf)?;
        }
        Ok(())
    }

    fn get_profile_settings(&self, profile_id: u8) -> Vec<LedGroup> {
        let mut buf = [0u8; GEN7_PACKET_SIZE];
        buf[0] = GEN7_REPORT_ID;
        buf[1] = GEN7_GET_PROFILE;
        buf[2] = 0xC0;
        buf[3] = 0x03;
        buf[4] = profile_id;
        set_gen10_payload_length(self.pid, &mut buf, (GEN7_PACKET_SIZE - 4) as u16);
        let resp = self.get_feature(&buf);

        let mut groups = Vec::new();
        let mut i = 7usize;
        while i < resp.len() && resp[i] != 0x00 {
            i += 1;
            if i >= resp.len() {
                break;
            }
            let mut g = LedGroup::default();

            let cnt = resp[i] as usize;
            i += 1;
            for _ in 0..cnt {
                if i + 1 >= resp.len() {
                    break;
                }
                match resp[i] {
                    0x01 => g.mode = resp[i + 1],
                    0x02 => g.speed = resp[i + 1],
                    0x03 => g.spin = resp[i + 1],
                    0x04 => g.direction = resp[i + 1],
                    0x05 => g.color_mode = resp[i + 1],
                    _ => {}
                }
                i += 2;
            }

            if i >= resp.len() {
                break;
            }
            let color_cnt = resp[i] as usize;
            i += 1;
            for _ in 0..color_cnt {
                if i + 2 >= resp.len() {
                    break;
                }
                g.colors
                    .push(RgbColor::from_rgb(resp[i], resp[i + 1], resp[i + 2]));
                i += 3;
            }

            if i >= resp.len() {
                break;
            }
            let led_cnt = resp[i] as usize;
            i += 1;
            for _ in 0..led_cnt {
                if i + 1 >= resp.len() {
                    break;
                }
                g.leds.push((resp[i] as u16) | ((resp[i + 1] as u16) << 8));
                i += 2;
            }

            groups.push(g);
        }
        groups
    }

    fn read_device_settings(&mut self) {
        let current = self.get_profile_settings(self.profile_id);
        if current.is_empty() {
            return;
        }
        let g0 = &current[0];
        for i in 0..self.state.modes.len() {
            if self.state.modes[i].value == g0.mode as i32 {
                self.state.modes[i].color_mode = match g0.color_mode {
                    0x02 => {
                        if self.state.modes[i].flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
                            ModeColorMode::PerLed
                        } else {
                            ModeColorMode::ModeSpecific
                        }
                    }
                    0x01 => ModeColorMode::Random,
                    _ => ModeColorMode::None,
                };
                match self.state.modes[i].color_mode {
                    ModeColorMode::PerLed => {
                        self.state.colors.fill(RgbColor::BLACK);
                        for lg in &current {
                            if let Some(&c) = lg.colors.first() {
                                for &led_id in &lg.leds {
                                    if let Some(&idx) = self.led_id_to_index.get(&(led_id as u32)) {
                                        self.state.colors[idx] = c;
                                    }
                                }
                            }
                        }
                    }
                    ModeColorMode::ModeSpecific => {
                        for (j, col) in self.state.modes[i].colors.iter_mut().enumerate() {
                            *col = g0.colors.get(j).copied().unwrap_or(RgbColor::BLACK);
                        }
                    }
                    _ => {}
                }
                match g0.direction {
                    0x01 => self.state.modes[i].direction = ModeDirection::Up,
                    0x02 => self.state.modes[i].direction = ModeDirection::Down,
                    0x03 => self.state.modes[i].direction = ModeDirection::Left,
                    0x04 => self.state.modes[i].direction = ModeDirection::Right,
                    _ => {}
                }
                match g0.spin {
                    0x01 => self.state.modes[i].direction = ModeDirection::Right,
                    0x02 => self.state.modes[i].direction = ModeDirection::Left,
                    _ => {}
                }
                self.state.active_mode = i;
                break;
            }
        }
    }

    fn get_led_groups(&self) -> Vec<LedGroup> {
        let mode = &self.state.modes[self.state.active_mode];
        if is_24zone_device(self.pid)
            && mode.value == MODE_STATIC
            && mode.color_mode == ModeColorMode::Random
        {
            return (0..self.state.leds.len())
                .map(|i| {
                    let c = LEGION_5GEN10_ZONE_VIZ_COLORS[i % 24];
                    LedGroup {
                        mode: mode.value as u8,
                        speed: mode.speed as u8,
                        spin: 0,
                        direction: 0,
                        color_mode: 0x02,
                        colors: vec![RgbColor(c)],
                        leds: vec![self.state.leds[i].value as u16],
                    }
                })
                .collect();
        }

        let mut led_map: HashMap<u32, Vec<u16>> = HashMap::new();
        let mut order: Vec<u32> = Vec::new();
        if mode.color_mode == ModeColorMode::PerLed && mode.value != MODE_DIRECT {
            for (i, led) in self.state.leds.iter().enumerate() {
                let raw = self.state.colors[i].0;
                if !led_map.contains_key(&raw) {
                    order.push(raw);
                }
                led_map.entry(raw).or_default().push(led.value as u16);
            }
        } else {
            let mut start = 0usize;
            let mut end = self.state.leds.len();
            if mode.value == MODE_RIPPLE || mode.value == MODE_TYPE {
                for z in &self.state.zones {
                    if z.name == "Keyboard" {
                        start = z.start_idx;
                        end = start + z.leds_count as usize;
                    }
                }
            }
            order.push(0);
            let entry = led_map.entry(0).or_default();
            for led in &self.state.leds[start..end] {
                entry.push(led.value as u16);
            }
        }

        let mut groups = Vec::new();
        for raw_col in order {
            let led_ids = match led_map.get(&raw_col) {
                Some(v) => v,
                None => continue,
            };
            if raw_col == 0 && led_map.len() != 1 {
                continue;
            }
            let mut g = LedGroup {
                mode: mode.value as u8,
                speed: mode.speed as u8,
                spin: 0,
                direction: 0,
                color_mode: 0,
                colors: Vec::new(),
                leds: led_ids.clone(),
            };
            match mode.direction {
                ModeDirection::Up => g.direction = 0x01,
                ModeDirection::Down => g.direction = 0x02,
                ModeDirection::Left => {
                    if mode.value == MODE_SCREW_RAINBOW {
                        g.spin = 0x02;
                    } else {
                        g.direction = 0x03;
                    }
                }
                ModeDirection::Right => {
                    if mode.value == MODE_SCREW_RAINBOW {
                        g.spin = 0x01;
                    } else {
                        g.direction = 0x04;
                    }
                }
                _ => {}
            }
            match mode.color_mode {
                ModeColorMode::None => g.color_mode = 0x00,
                ModeColorMode::Random => g.color_mode = 0x01,
                ModeColorMode::ModeSpecific => {
                    g.color_mode = 0x02;
                    for &c in &mode.colors {
                        if c.0 != 0 {
                            g.colors.push(c);
                        }
                    }
                    if g.colors.is_empty() {
                        g.colors.push(RgbColor::from_rgb(0xFF, 0xF5, 0x00));
                    }
                }
                ModeColorMode::PerLed => {
                    g.color_mode = 0x02;
                    g.colors.push(RgbColor(raw_col));
                }
            }
            groups.push(g);
        }
        groups
    }

    fn setup_zones(&mut self) {
        let mut lenovo_zones: Vec<&'static LenovoZone> = Vec::new();
        if is_24zone_device(self.pid) {
            lenovo_zones.push(&LEGION_5GEN10_KBD_24ZONE);
        } else {
            lenovo_zones.push(&LEGION7_GEN7AND8_KBD_ANSI);
        }
        if !is_keyboard_only_device(self.pid) {
            lenovo_zones.push(&LEGION7_GEN7AND8_NEON);
        }
        if self.pid == LEGION_7GEN7 {
            lenovo_zones.push(&LENOVO_LEGION_7GEN7_LOGO);
            lenovo_zones.push(&LENOVO_LEGION_7GEN7_VENTS);
        }
        if self.pid == LEGION_7GEN10 {
            lenovo_zones.push(&LENOVO_LEGION_7GEN7_LOGO);
            lenovo_zones.push(&LENOVO_LEGION_7GEN10_VENTS);
        }

        for lz in lenovo_zones {
            let count = (lz.end - lz.start + 1) as u32;
            let start_idx = self.state.leds.len();
            let matrix_map = if lz.zone_type == ZoneType::Matrix {
                lz.matrix_map.map(|m| MatrixMap {
                    height: lz.height,
                    width: lz.width,
                    map: m.to_vec(),
                })
            } else {
                None
            };
            self.state.zones.push(Zone {
                name: lz.name.to_string(),
                zone_type: lz.zone_type,
                leds_min: count,
                leds_max: count,
                leds_count: count,
                start_idx,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            });
            for idx in lz.start..=lz.end {
                let ll = &lz.leds[idx];
                let value = ((lz.id as u32) << 8) | (ll.led_num as u32);
                self.state.leds.push(Led {
                    name: ll.name.to_string(),
                    value,
                });
                self.led_id_to_index.insert(value, self.state.leds.len() - 1);
            }
        }
        self.state.setup_colors();
    }
}

impl RgbController for LenovoGen7And8UsbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == MODE_DIRECT {
            if uses_gen10_packet_format(self.pid) || !self.direct_enabled {
                self.set_leds_direct_on(self.profile_id)?;
                self.direct_enabled = true;
            }
            self.set_leds_direct()
        } else {
            let groups = self.get_led_groups();
            self.set_leds_by_group(self.profile_id, &groups)
        }
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let hw_profile_id = self.get_current_profile_id();
        if hw_profile_id != self.profile_id {
            self.profile_id = hw_profile_id;
            self.read_device_settings();
            self.last_mode = self.state.active_mode;
            self.direct_enabled = false;
        }
        if self.brightness != self.state.modes[self.state.active_mode].brightness {
            self.brightness = self.state.modes[self.state.active_mode].brightness;
            self.set_brightness_hw(self.brightness as u8)?;
            for m in &mut self.state.modes {
                m.brightness = self.brightness;
            }
        }
        if self.last_mode != self.state.active_mode {
            if self.state.modes[self.last_mode].value == MODE_DIRECT {
                self.set_leds_direct_off(self.profile_id)?;
                self.direct_enabled = false;
            }
            if self.state.modes[self.state.active_mode].value == MODE_DIRECT {
                self.set_leds_direct_on(self.profile_id)?;
                self.direct_enabled = true;
                if !uses_gen10_packet_format(self.pid) {
                    let groups = self.get_led_groups();
                    self.set_leds_by_group(self.profile_id, &groups)?;
                }
            }
            self.last_mode = self.state.active_mode;
        } else if self.state.modes[self.state.active_mode].value == MODE_DIRECT
            && !self.direct_enabled
        {
            self.set_leds_direct_on(self.profile_id)?;
            self.direct_enabled = true;
        }

        if self.state.modes[self.state.active_mode].value != MODE_DIRECT {
            self.device_update_leds()?;
        }
        Ok(())
    }
}

// =========================================================================
// 3. Lenovo 4-Zone USB Controller
// =========================================================================

pub struct Lenovo4ZoneUsbController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl Lenovo4ZoneUsbController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 2,
                brightness: 1,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 1,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 2,
                brightness: 1,
                speed_min: 1,
                speed_max: 4,
                speed: 1,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: 2,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::Random,
                brightness_min: 1,
                brightness_max: 2,
                brightness: 1,
                speed_min: 1,
                speed_max: 4,
                speed: 1,
                direction: ModeDirection::Right,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 3,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::Random,
                brightness_min: 1,
                brightness_max: 2,
                brightness: 1,
                speed_min: 1,
                speed_max: 4,
                speed: 1,
                ..Default::default()
            },
        ];

        let leds = vec![
            Led { name: "Left side".to_string(), value: 0x00 },
            Led { name: "Left center".to_string(), value: 0x01 },
            Led { name: "Right center".to_string(), value: 0x02 },
            Led { name: "Right side".to_string(), value: 0x03 },
        ];
        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: 4,
            leds_max: 4,
            leds_count: 4,
            start_idx: 0,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            device_type: DeviceType::Laptop,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Lenovo".to_string();
        state.description = "Lenovo 4-Zone device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.zones = zones;
        state.leds = leds;
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        Self { dev, state }
    }

    fn send_state(
        &self,
        effect: u8,
        speed: u8,
        brightness: u8,
        wave_ltr: u8,
        wave_rtl: u8,
    ) -> Result<()> {
        let mut buf = [0u8; LENOVO_4ZONE_PACKET_SIZE];
        buf[0] = 0xCC;
        buf[1] = 0x16;
        buf[2] = effect;
        buf[3] = speed;
        buf[4] = brightness;
        for z in 0..4 {
            let c = self.state.colors[z];
            buf[5 + z * 3] = c.r();
            buf[5 + z * 3 + 1] = c.g();
            buf[5 + z * 3 + 2] = c.b();
        }
        buf[17] = 0x00;
        buf[18] = wave_ltr;
        buf[19] = wave_rtl;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for Lenovo4ZoneUsbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let active = self.state.active_mode;
        let mode = &self.state.modes[active];
        let (effect, wave_ltr, wave_rtl) = match active {
            0 => (LENOVO_4ZONE_EFFECT_STATIC as u8, 0, 0),
            1 => (LENOVO_4ZONE_EFFECT_BREATH as u8, 0, 0),
            2 => {
                if mode.direction != ModeDirection::Left {
                    (LENOVO_4ZONE_EFFECT_WAVE as u8, 0, 1)
                } else {
                    (LENOVO_4ZONE_EFFECT_WAVE as u8, 1, 0)
                }
            }
            3 => (LENOVO_4ZONE_EFFECT_SMOOTH as u8, 0, 0),
            _ => (LENOVO_4ZONE_EFFECT_STATIC as u8, 0, 0),
        };
        let speed = if active != (LENOVO_4ZONE_EFFECT_STATIC as usize - 1) {
            mode.speed as u8
        } else {
            1
        };
        self.send_state(effect, speed, mode.brightness as u8, wave_ltr, wave_rtl)
    }
}

// =========================================================================
// 4. Lenovo Legion K500 Controller
// =========================================================================

static K500_MATRIX: [(u8, u8); 104] = [
    (0, 0), (0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (0, 6), (0, 7),
    (1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6), (1, 7),
    (2, 0), (2, 1), (2, 2), (2, 3), (2, 4), (2, 5), (2, 6), (2, 7),
    (3, 0), (3, 1), (3, 2), (3, 3), (3, 4), (3, 5), (3, 6), (3, 7),
    (7, 6), (12, 0), (12, 5), (13, 1), (14, 0),
    (4, 0), (4, 1), (4, 2), (4, 3), (4, 4), (4, 5), (4, 6), (4, 7),
    (5, 0), (5, 1), (5, 2), (5, 3), (5, 4), (5, 5), (5, 6), (5, 7),
    (7, 7), (12, 1), (12, 6), (13, 2), (14, 1),
    (6, 0), (6, 1), (6, 2), (6, 3), (6, 4), (6, 5), (6, 6), (6, 7),
    (7, 0), (7, 1), (7, 2), (7, 3), (7, 4), (12, 2), (12, 7), (13, 3),
    (8, 0), (8, 1), (8, 2), (8, 3), (8, 4), (8, 5), (8, 6), (8, 7),
    (9, 0), (9, 1), (9, 2), (9, 3), (9, 6), (12, 3), (13, 0), (13, 4), (14, 3),
    (10, 0), (10, 1), (10, 2), (10, 5), (11, 0), (11, 1), (11, 2), (11, 3),
    (11, 6), (11, 7), (9, 7), (12, 4), (13, 5),
];

static K500_DEFAULT_PALETTE: [u8; 30] = [
    0xff, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x00,
    0x00, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0x00,
    0xff, 0x00, 0xff, 0x00, 0xff, 0x00, 0xff, 0xff,
    0x00, 0x00, 0x00, 0xff, 0xff, 0x00,
];

static K500_MATRIX_MAP: [u32; 6 * 23] = [
    0,  NA, 1,  2,  3,  4,  NA, 5,  6,  7,  8,  NA, 9,  10, 11, 12, NA, 13, 14, 15, NA, NA, NA,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, NA, 30, 31, 32, NA, 33, 34, 35, 36,
    37, NA, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, NA, 54, 55, 56, 57,
    58, NA, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, NA, NA, NA, NA, NA, 71, 72, 73, NA,
    74, NA, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, NA, NA, NA, 86, NA, NA, 87, 88, 89, 90,
    91, 92, 93, NA, NA, NA, 94, NA, NA, NA, NA, 95, 96, 97, 98, 99, 100,101,NA, 102,NA, 103,NA,
];

static K500_LED_NAMES: [&str; 104] = [
    KEY_EN_ESCAPE, KEY_EN_F1, KEY_EN_F2, KEY_EN_F3, KEY_EN_F4, KEY_EN_F5, KEY_EN_F6, KEY_EN_F7,
    KEY_EN_F8, KEY_EN_F9, KEY_EN_F10, KEY_EN_F11, KEY_EN_F12, KEY_EN_PRINT_SCREEN,
    KEY_EN_SCROLL_LOCK, KEY_EN_PAUSE_BREAK, KEY_EN_BACK_TICK, KEY_EN_1, KEY_EN_2, KEY_EN_3,
    KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8, KEY_EN_9, KEY_EN_0, KEY_EN_MINUS,
    KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_INSERT, KEY_EN_HOME, KEY_EN_PAGE_UP, KEY_EN_NUMPAD_LOCK,
    KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_MINUS, KEY_EN_TAB, KEY_EN_Q, KEY_EN_W,
    KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I, KEY_EN_O, KEY_EN_P,
    KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_BACK_SLASH, KEY_EN_DELETE, KEY_EN_END,
    KEY_EN_PAGE_DOWN, KEY_EN_NUMPAD_7, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_PLUS,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J,
    KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER, KEY_EN_NUMPAD_4,
    KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_6, KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V,
    KEY_EN_B, KEY_EN_N, KEY_EN_M, KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH,
    KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_3,
    KEY_EN_NUMPAD_ENTER, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE,
    KEY_EN_RIGHT_ALT, KEY_EN_RIGHT_WINDOWS, KEY_EN_MENU, KEY_EN_RIGHT_CONTROL, KEY_EN_LEFT_ARROW,
    KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_PERIOD,
];

pub struct LenovoK500Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
    last_colors: Vec<RgbColor>,
}

impl LenovoK500Controller {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mk_mode = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, n_cols: usize| Mode {
            name: name.to_string(),
            value,
            flags,
            color_mode: cm,
            colors_min: if cm == ModeColorMode::ModeSpecific { n_cols as u32 } else { 0 },
            colors_max: if cm == ModeColorMode::ModeSpecific { n_cols as u32 } else { 0 },
            brightness_min: K500_BRIGHTNESS_MIN,
            brightness_max: K500_BRIGHTNESS_MAX,
            brightness: K500_BRIGHTNESS_DEFAULT,
            speed_min: K500_SPEED_MIN,
            speed_max: K500_SPEED_MAX,
            speed: K500_SPEED_DEFAULT,
            colors: vec![RgbColor::BLACK; n_cols],
            ..Default::default()
        };

        let common_flags = ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE;
        let modes = vec![
            mk_mode("Static", K500_MODE_STATIC, ModeFlags::HAS_MODE_SPECIFIC_COLOR | common_flags, ModeColorMode::ModeSpecific, 1),
            mk_mode("Spiral", K500_MODE_SPIRAL, common_flags, ModeColorMode::None, 0),
            mk_mode("Laser", K500_MODE_LASER, common_flags, ModeColorMode::None, 0),
            mk_mode("Drifting", K500_MODE_DRIFTING, common_flags, ModeColorMode::None, 0),
            mk_mode("Fading Trace", K500_MODE_FADING_TRACE, ModeFlags::HAS_MODE_SPECIFIC_COLOR | common_flags, ModeColorMode::ModeSpecific, 1),
            mk_mode("Breathing", K500_MODE_BREATHING, ModeFlags::HAS_MODE_SPECIFIC_COLOR | common_flags, ModeColorMode::ModeSpecific, 1),
            mk_mode("Custom", K500_MODE_CUSTOMIZE, ModeFlags::HAS_PER_LED_COLOR | common_flags, ModeColorMode::PerLed, 104),
            mk_mode("Breathing (Rainbow)", K500_MODE_BREATHING_RAINBOW, common_flags, ModeColorMode::None, 0),
            mk_mode("Starlight", K500_MODE_STARLIGHT, ModeFlags::HAS_MODE_SPECIFIC_COLOR | common_flags, ModeColorMode::ModeSpecific, 1),
            mk_mode("Starlight (Dual Colors)", K500_MODE_STARLIGHT_DUAL, ModeFlags::HAS_MODE_SPECIFIC_COLOR | common_flags, ModeColorMode::ModeSpecific, 2),
            mk_mode("Surfing", K500_MODE_SURFING, common_flags, ModeColorMode::None, 0),
        ];

        let leds: Vec<Led> = K500_LED_NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| Led { name: (*n).to_string(), value: i as u32 })
            .collect();

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 104,
            leds_max: 104,
            leds_count: 104,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 23,
                map: K500_MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            device_type: DeviceType::Keyboard,
            ..Default::default()
        };
        state.name = "Lenovo Legion K500".to_string();
        state.vendor = "Lenovo".to_string();
        state.description = "Lenovo Legion K500 Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.zones = zones;
        state.leds = leds;
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        Self {
            dev,
            state,
            last_colors: Vec::new(),
        }
    }

    fn send_mode(&self, mode_val: u8, colors: &[RgbColor], brightness: u8, speed: u8) -> Result<()> {
        let feature_buf = [0x00, 0x14, 0x00, 0x5A, 0, 0, 0, 0, 0];
        let _ = self.dev.send_feature_report(&feature_buf);

        let mut usb_buf = [0u8; K500_DATA_SIZE + 1];
        usb_buf[0x00] = 0x00;
        usb_buf[0x01] = 0x01;
        usb_buf[0x02] = mode_val;
        usb_buf[0x03] = brightness;
        usb_buf[0x04] = speed;
        usb_buf[0x11..0x11 + K500_DEFAULT_PALETTE.len()].copy_from_slice(&K500_DEFAULT_PALETTE);

        if mode_val as i32 == K500_MODE_CUSTOMIZE {
            let mut custom_color = RgbColor::BLACK;
            for c in colors.iter().take(104) {
                if c.0 != 0 {
                    custom_color = *c;
                    break;
                }
            }
            for (i, c) in colors.iter().take(104).enumerate() {
                if c.0 != 0 {
                    let (byte_idx, bit_idx) = K500_MATRIX[i];
                    usb_buf[0x31 + byte_idx as usize] |= 1 << bit_idx;
                }
            }
            usb_buf[0x11] = custom_color.r();
            usb_buf[0x12] = custom_color.g();
            usb_buf[0x13] = custom_color.b();
        } else {
            if let Some(c0) = colors.first() {
                usb_buf[0x11] = c0.r();
                usb_buf[0x12] = c0.g();
                usb_buf[0x13] = c0.b();
            }
            if let Some(c1) = colors.get(1) {
                usb_buf[0x15] = c1.r();
                usb_buf[0x16] = c1.g();
                usb_buf[0x17] = c1.b();
            }
            if let Some(c2) = colors.get(2) {
                usb_buf[0x19] = c2.r();
                usb_buf[0x1A] = c2.g();
                usb_buf[0x1B] = c2.b();
            }
        }
        self.dev.write(&usb_buf)?;
        Ok(())
    }
}

impl RgbController for LenovoK500Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        let active = self.state.active_mode;
        let m_val = self.state.modes[active].value;
        let bright = self.state.modes[active].brightness as u8;
        let speed = self.state.modes[active].speed as u8;
        if m_val == K500_MODE_CUSTOMIZE {
            let mut custom_color = RgbColor::BLACK;
            for (i, &c) in self.state.colors.iter().take(104).enumerate() {
                if c.0 != 0 && self.last_colors.get(i).copied() != Some(c) {
                    custom_color = c;
                    break;
                }
            }
            if custom_color.0 == 0 {
                for &c in self.state.colors.iter().take(104) {
                    if c.0 != 0 {
                        custom_color = c;
                        break;
                    }
                }
            }
            for c in self.state.colors.iter_mut().take(104) {
                if c.0 != 0 {
                    *c = custom_color;
                }
            }
            self.last_colors = self.state.colors.clone();
            self.send_mode(m_val as u8, &self.state.colors, bright, speed)?;
        } else if active == 0 {
            let cols = [self.state.colors[0]];
            self.send_mode(K500_MODE_STATIC as u8, &cols, bright, speed)?;
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value == K500_MODE_CUSTOMIZE {
            self.send_mode(m.value as u8, &self.state.colors, m.brightness as u8, m.speed as u8)
        } else {
            self.send_mode(m.value as u8, &m.colors, m.brightness as u8, m.speed as u8)
        }
    }
}

// =========================================================================
// 5. Lenovo Legion K510 Mini Pro Controller
// =========================================================================

pub struct LenovoK510Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LenovoK510Controller {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mk_col = |name: &str, value: i32, extra_flags: ModeFlags| Mode {
            name: name.to_string(),
            value,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_SPEED
                | ModeFlags::AUTOMATIC_SAVE
                | extra_flags,
            color_mode: ModeColorMode::Random,
            brightness: K510_BRIGHTNESS_DEFAULT,
            brightness_min: K510_BRIGHTNESS_MIN,
            brightness_max: K510_BRIGHTNESS_MAX,
            speed: K510_SPEED_DEFAULT,
            speed_min: K510_SPEED_MIN,
            speed_max: K510_SPEED_MAX,
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };

        let modes = vec![
            mk_col("Corrugated", 0x01, ModeFlags::HAS_DIRECTION_LR),
            mk_col("Cloud", 0x02, ModeFlags::HAS_DIRECTION_LR),
            mk_col("Serpentine", 0x03, ModeFlags::HAS_DIRECTION_LR),
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                speed: K510_SPEED_DEFAULT,
                speed_min: K510_SPEED_MIN,
                speed_max: K510_SPEED_MAX,
                ..Default::default()
            },
            mk_col("Breathing", 0x05, ModeFlags::empty()),
            Mode {
                name: "Static".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::Random,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            mk_col("Reaction", 0x07, ModeFlags::empty()),
            mk_col("Ripples", 0x08, ModeFlags::empty()),
            mk_col("Traverse", 0x09, ModeFlags::empty()),
            mk_col("Stars", 0x0A, ModeFlags::empty()),
            Mode {
                name: "Flowers".to_string(),
                value: 0x0B,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::Random,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                speed: K510_SPEED_DEFAULT,
                speed_min: K510_SPEED_MIN,
                speed_max: K510_SPEED_MAX,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: 0x0C,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_DIRECTION_UD,
                color_mode: ModeColorMode::None,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                speed: K510_SPEED_DEFAULT,
                speed_min: K510_SPEED_MIN,
                speed_max: K510_SPEED_MAX,
                ..Default::default()
            },
            mk_col("Wave", 0x0D, ModeFlags::empty()),
            mk_col("Cartoon", 0x0E, ModeFlags::empty()),
            mk_col("Rain", 0x0F, ModeFlags::empty()),
            Mode {
                name: "Scan".to_string(),
                value: 0x10,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Surmount".to_string(),
                value: 0x11,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Speed".to_string(),
                value: 0x12,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::None,
                brightness: K510_BRIGHTNESS_DEFAULT,
                brightness_min: K510_BRIGHTNESS_MIN,
                brightness_max: K510_BRIGHTNESS_MAX,
                speed: K510_SPEED_DEFAULT,
                speed_min: K510_SPEED_MIN,
                speed_max: K510_SPEED_MAX,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            device_type: DeviceType::Keyboard,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Lenovo".to_string();
        state.description = "Lenovo Legion K510 Mini Pro".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        state.leds = vec![Led { name: "Keyboard".to_string(), value: 0 }];
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        let mut ctrl = Self { dev, state };
        ctrl.read_current_state();
        ctrl
    }

    fn read_current_state(&mut self) {
        let mut usb_buf = [0u8; K510_DATA_SIZE];
        usb_buf[0x00] = 0x04;
        usb_buf[0x03] = 0x05;
        usb_buf[0x04] = 0x38;
        let _ = self.dev.write(&usb_buf);

        let mut res_buf = [0u8; K510_DATA_SIZE];
        if let Ok(n) = self.dev.read_timeout(&mut res_buf, 50) {
            if n >= 0x11 {
                let val = res_buf[0x09] as i32;
                if let Some(i) = self.state.modes.iter().position(|m| m.value == val) {
                    self.state.modes[i].brightness = res_buf[0x0A] as u32;
                    self.state.modes[i].speed = res_buf[0x0B] as u32;
                    if self.state.modes[i].flags.contains(ModeFlags::HAS_DIRECTION_UD) {
                        self.state.modes[i].direction = if res_buf[0x0C] != 0 {
                            ModeDirection::Up
                        } else {
                            ModeDirection::Down
                        };
                    } else if self.state.modes[i].flags.contains(ModeFlags::HAS_DIRECTION_LR) {
                        self.state.modes[i].direction = if res_buf[0x0C] != 0 {
                            ModeDirection::Left
                        } else {
                            ModeDirection::Right
                        };
                    }
                    self.state.modes[i].color_mode = if res_buf[0x0D] != 0 {
                        ModeColorMode::Random
                    } else {
                        ModeColorMode::ModeSpecific
                    };
                    let col = RgbColor::from_rgb(res_buf[0x0E], res_buf[0x0F], res_buf[0x10]);
                    if !self.state.modes[i].colors.is_empty() {
                        self.state.modes[i].colors[0] = col;
                    }
                    self.state.colors[0] = col;
                    self.state.active_mode = i;
                }
            }
        }
    }
}

impl RgbController for LenovoK510Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let mut usb_buf = [0u8; K510_DATA_SIZE];
        usb_buf[0x00] = 0x04;
        usb_buf[0x03] = 0x06;
        usb_buf[0x04] = 0x38;
        usb_buf[0x09] = m.value as u8;
        usb_buf[0x0A] = m.brightness as u8;
        usb_buf[0x0B] = m.speed as u8;
        if m.direction == ModeDirection::Up || m.direction == ModeDirection::Left {
            usb_buf[0x0C] = 0x01;
        }
        if m.color_mode == ModeColorMode::ModeSpecific {
            let c = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
            usb_buf[0x0D] = 0x00;
            usb_buf[0x0E] = c.r();
            usb_buf[0x0F] = c.g();
            usb_buf[0x10] = c.b();
        } else {
            usb_buf[0x0D] = 0x01;
        }
        self.dev.write(&usb_buf)?;
        Ok(())
    }
}

// =========================================================================
// 6. Lenovo Legion M300 Mouse Controller
// =========================================================================

pub struct LenovoM300Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LenovoM300Controller {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let modes = vec![
            Mode {
                name: "Static".to_string(),
                value: M300_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_max: M300_MAX_BRIGHT,
                brightness_min: M300_MIN_BRIGHT,
                brightness: M300_MAX_BRIGHT,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                colors_min: 1,
                colors_max: 1,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: M300_MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: M300_MODE_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_max: M300_MAX_BRIGHT,
                brightness_min: M300_MIN_BRIGHT,
                brightness: M300_MAX_BRIGHT,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                colors_min: 2,
                colors_max: 2,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: M300_MODE_RAINBOW,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            device_type: DeviceType::Mouse,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Lenovo".to_string();
        state.description = "Lenovo M300 Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.zones = vec![Zone {
            name: "Mouse".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        state.leds = vec![Led { name: "LED 1".to_string(), value: 0 }];
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        Self { dev, state }
    }

    fn calc_checksum(buf: &[u8], count: usize) -> u8 {
        buf[..count].iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
    }
}

impl RgbController for LenovoM300Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let mut usb_buf = [0u8; M300_DATA_SIZE];
        usb_buf[0x01] = 0x25;
        usb_buf[0x03] = 0x01;
        usb_buf[0x04] = 0x01;
        usb_buf[0x05] = 0x0C;

        match m.value {
            M300_MODE_RAINBOW => {
                usb_buf[0x06] = 0x01;
                usb_buf[0x07] = 0x64;
                usb_buf[0x09] = 0x0A;
                usb_buf[0x40] = Self::calc_checksum(&usb_buf, 0x0A);
            }
            M300_MODE_BREATHING => {
                let c0 = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let c1 = m.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
                usb_buf[0x06] = 0x02;
                usb_buf[0x07] = 0x64;
                usb_buf[0x09] = 0x02;
                usb_buf[0x0A] = 0x03;
                usb_buf[0x0C] = c0.r();
                usb_buf[0x0D] = c0.g();
                usb_buf[0x0E] = c0.b();
                usb_buf[0x0F] = c1.r();
                usb_buf[0x10] = c1.g();
                usb_buf[0x11] = c1.b();
                usb_buf[0x40] = Self::calc_checksum(&usb_buf, 0x12);
            }
            M300_MODE_STATIC => {
                let c0 = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                usb_buf[0x06] = 0x03;
                usb_buf[0x07] = m.brightness as u8;
                usb_buf[0x09] = c0.r();
                usb_buf[0x0A] = c0.g();
                usb_buf[0x0B] = c0.b();
                usb_buf[0x40] = Self::calc_checksum(&usb_buf, 0x0C);
            }
            _ => {
                usb_buf[0x06] = 0x03;
                usb_buf[0x40] = 0x36;
            }
        }
        self.dev.write(&usb_buf)?;
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// =========================================================================
// Detectors & Registrations (24 upstream HID registrations)
// =========================================================================

pub const LENOVO_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ITE_VID), Some(LEGION_Y740)),
    (Some(ITE_VID), Some(LEGION_Y750)),
    (Some(ITE_VID), Some(LEGION_Y750S)),
    (Some(ITE_VID), Some(LEGION_Y760)),
    (Some(ITE_VID), Some(LEGION_Y760S)),
    (Some(ITE_VID), Some(LEGION_S7GEN7)),
    (Some(ITE_VID), Some(LEGION_7GEN7)),
    (Some(ITE_VID), Some(LEGION_7GEN8)),
    (Some(ITE_VID), Some(LEGION_S7GEN8)),
    (Some(ITE_VID), Some(LEGION_7GEN9)),
    (Some(ITE_VID), Some(LEGION_7GEN9_H)),
    (Some(ITE_VID), Some(LEGION_7GEN10)),
    (Some(ITE_VID), Some(LEGION_5GEN10)),
    (Some(ITE_VID), Some(IDEAPAD_315ACH6)),
    (Some(ITE_VID), Some(LEGION_5_2023_PID)),
    (Some(ITE_VID), Some(LEGION_5_2023_IDEAPAD_PID)),
    (Some(ITE_VID), Some(LEGION_5_2022_PID)),
    (Some(ITE_VID), Some(LEGION_5_2022_IDEAPAD_PID)),
    (Some(ITE_VID), Some(LEGION_5_2021_PID)),
    (Some(ITE_VID), Some(LEGION_5_2020_PID)),
    (Some(LENOVO_VID), Some(LEGION_K500_PID)),
    (Some(LENOVO_VID), Some(LEGION_K510_PID)),
    (Some(LENOVO_VID), Some(LEGION_M300_PID)),
];

pub fn lenovo_usb_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(LenovoUsbController::new(dev, info, dev_name)))
        })
    })
}

pub fn lenovo_gen7_8_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(LenovoGen7And8UsbController::new(dev, info, dev_name)))
        })
    })
}

pub fn lenovo_4zone_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(Lenovo4ZoneUsbController::new(dev, info, dev_name)))
        })
    })
}

pub fn lenovo_k500_detector(m: HidMatch) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(LenovoK500Controller::new(dev, info)))
        })
    })
}

pub fn lenovo_k510_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(LenovoK510Controller::new(dev, info, dev_name)))
        })
    })
}

pub fn lenovo_m300_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(LenovoM300Controller::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    let regs_usb = [
        ("Lenovo Legion Y740", LEGION_Y740),
        ("Lenovo Legion 7 Gen 5", LEGION_Y750),
        ("Lenovo Legion 7S Gen 5", LEGION_Y750S),
        ("Lenovo Legion 7 Gen 6", LEGION_Y760),
        ("Lenovo Legion 7S Gen 6", LEGION_Y760S),
    ];
    for &(name, pid) in &regs_usb {
        rm.register_hid_detector(
            name,
            lenovo_usb_detector(HidMatch::pu(ITE_VID, pid, LENOVO_USB_PAGE, LENOVO_USB_USAGE), name),
        );
    }

    let regs_gen7 = [
        ("Lenovo Legion 7S Gen 7", LEGION_S7GEN7),
        ("Lenovo Legion 7 Gen 7", LEGION_7GEN7),
        ("Lenovo Legion 7 Gen 8", LEGION_7GEN8),
        ("Lenovo Legion 7S Gen 8", LEGION_S7GEN8),
        ("Lenovo Legion 7 Gen 9", LEGION_7GEN9),
        ("Lenovo Legion 7 Gen 9", LEGION_7GEN9_H),
        ("Lenovo Legion 7 Gen 10", LEGION_7GEN10),
        ("Lenovo Legion 5 Gen 10", LEGION_5GEN10),
    ];
    for &(name, pid) in &regs_gen7 {
        rm.register_hid_detector(
            name,
            lenovo_gen7_8_detector(HidMatch::pu(ITE_VID, pid, LENOVO_USB_PAGE, LENOVO_USB_USAGE), name),
        );
    }

    let regs_4zone = [
        ("Lenovo Ideapad 3-15ach6", IDEAPAD_315ACH6),
        ("Lenovo 5 2023", LEGION_5_2023_PID),
        ("Lenovo 5 2023 Ideapad", LEGION_5_2023_IDEAPAD_PID),
        ("Lenovo 5 2022", LEGION_5_2022_PID),
        ("Lenovo 5 2022 Ideapad", LEGION_5_2022_IDEAPAD_PID),
        ("Lenovo 5 2021", LEGION_5_2021_PID),
        ("Lenovo 5 2021 Ideapad", LEGION_5_2021_IDEAPAD_PID),
        ("Lenovo 5 2020", LEGION_5_2020_PID),
    ];
    for &(name, pid) in &regs_4zone {
        rm.register_hid_detector(
            name,
            lenovo_4zone_detector(HidMatch::pu(ITE_VID, pid, LENOVO_USB_PAGE, LENOVO_4ZONE_USAGE), name),
        );
    }

    rm.register_hid_detector(
        "Lenovo Legion K500",
        lenovo_k500_detector(HidMatch::iface(LENOVO_VID, LEGION_K500_PID, 3)),
    );
    rm.register_hid_detector(
        "Lenovo Legion K510 Mini Pro",
        lenovo_k510_detector(
            HidMatch::ipu(LENOVO_VID, LEGION_K510_PID, K510_IFACE, K510_PAGE, K510_USAGE),
            "Lenovo Legion K510 Mini Pro",
        ),
    );
    rm.register_hid_detector(
        "Lenovo Legion M300",
        lenovo_m300_detector(
            HidMatch::pu(LENOVO_VID, LEGION_M300_PID, M300_PAGE, M300_USAGE),
            "Lenovo Legion M300",
        ),
    );

    rm.register_usb_hid_udev_ids("LenovoControllers", LENOVO_UDEV_IDS);
}
