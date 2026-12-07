use std::collections::HashMap;

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, HidMatch};
use crate::batch_hid_keyboards::keyboard_layout::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardMapFillType, KeyboardSize, LayoutValues,
};
use crate::batch_hid_keyboards::mountain_layouts::*;

const MOUNTAIN_VID: u16 = 0x3282;
const MOUNTAIN_EVEREST_PID: u16 = 0x0001;
const MOUNTAIN60_EVEREST_60_PID_ANSI: u16 = 0x0005;
const MOUNTAIN60_EVEREST_60_PID_ISO: u16 = 0x0006;

const MOUNTAIN_USB_BUFFER_SIZE: usize = 65;
const MOUNTAIN_USB_HEADER_SIZE: usize = 8;
const MOUNTAIN_USB_MAX_PAYLOAD: usize = MOUNTAIN_USB_BUFFER_SIZE - MOUNTAIN_USB_HEADER_SIZE;
const MOUNTAIN_TRANSFER_BUFFER_SIZE: usize = 3 * 126;
const MOUNTAIN_TRANSFER_EDGE_BUFFER_SIZE: usize = 3 * 46;

const MOUNTAIN60_USB_BUFFER_SIZE: usize = 65;
const MOUNTAIN60_USB_HEADER_SIZE: usize = 9;
const MOUNTAIN60_USB_MAX_PAYLOAD: usize = MOUNTAIN60_USB_BUFFER_SIZE - MOUNTAIN60_USB_HEADER_SIZE;

const COLORWAVE_SPEED_VALUES: [u8; 5] = [10, 9, 8, 7, 6];
const TORNADO_SPEED_VALUES: [u8; 5] = [10, 9, 8, 7, 6];
const BREATHING_SPEED_VALUES: [u8; 5] = [5, 4, 3, 1, 0];
const MATRIX_SPEED_VALUES: [u8; 5] = [20, 15, 10, 5, 0];
const REACTIVE_SPEED_VALUES: [u8; 5] = [5, 4, 3, 1, 0];

const MODE_IDX_STATIC: i32 = 0x00;
const MODE_IDX_COLOR_WAVE: i32 = 0x01;
const MODE_IDX_TORNADO: i32 = 0x02;
const MODE_IDX_BREATHING: i32 = 0x03;
const MODE_IDX_REACTIVE: i32 = 0x04;
const MODE_IDX_MATRIX: i32 = 0x05;
const MODE_IDX_CUSTOM: i32 = 0x06;
const MODE_IDX_OFF: i32 = 0x08;
const MODE_IDX_DIRECT_SENTINEL: i32 = 0x106; // differentiates Direct from Custom in modes vec

// =========================================================================
// 1. Mountain Everest Controller (0x3282:0x0001)
// =========================================================================

pub struct MountainKeyboardController {
    dev: Box<dyn HidTransport>,
    prv_mode: Option<i32>,
    wheel_color: [u8; 3],
    first_direct_call: bool,
    prv_key_buf: [u8; MOUNTAIN_TRANSFER_BUFFER_SIZE],
    first_edge_call: bool,
    prv_edge_buf: [u8; MOUNTAIN_TRANSFER_EDGE_BUFFER_SIZE],
    state: ControllerState,
}

impl MountainKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_IDX_DIRECT_SENTINEL,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Custom".to_string(),
                value: MODE_IDX_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: MODE_IDX_OFF,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: MODE_IDX_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: MODE_IDX_COLOR_WAVE,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                speed_min: 0,
                speed: 3,
                speed_max: 4,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "ColorWave".to_string(),
                value: MODE_IDX_COLOR_WAVE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                speed_min: 0,
                speed: 3,
                speed_max: 4,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Tornado".to_string(),
                value: MODE_IDX_TORNADO,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                speed_min: 0,
                speed: 3,
                speed_max: 4,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_IDX_BREATHING,
                flags: ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                speed_min: 0,
                speed: 3,
                speed_max: 4,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Reactive".to_string(),
                value: MODE_IDX_REACTIVE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                speed_min: 0,
                speed: 3,
                speed_max: 4,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Matrix".to_string(),
                value: MODE_IDX_MATRIX,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 100,
                brightness_max: 100,
                speed_min: 0,
                speed: 3,
                speed_max: 4,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
        ];

        struct ZoneDef {
            name: &'static str,
            ztype: ZoneType,
            map: Option<&'static [u32]>,
            lut: &'static [u32],
            size: u32,
            h: u32,
            w: u32,
        }
        let defs = [
            ZoneDef { name: "Keyboard", ztype: ZoneType::Matrix, map: Some(MATRIX_TKL_MAP), lut: MATRIX_TKL_MAP_LUT, size: 87, h: 6, w: 19 },
            ZoneDef { name: "Numpad", ztype: ZoneType::Matrix, map: Some(MATRIX_NUM_MAP), lut: MATRIX_NUM_MAP_LUT, size: 17, h: 6, w: 4 },
            ZoneDef { name: "Keyboard Edge", ztype: ZoneType::Matrix, map: Some(MATRIX_EDGE_TKL_MAP), lut: MATRIX_EDGE_TKL_MAP_LUT, size: 32, h: 6, w: 14 },
            ZoneDef { name: "Numpad Edge", ztype: ZoneType::Matrix, map: Some(MATRIX_EDGE_NUMPAD_MAP), lut: MATRIX_EDGE_NUMPAD_MAP_LUT, size: 14, h: 6, w: 5 },
            ZoneDef { name: "Wheel Selector", ztype: ZoneType::Single, map: None, lut: SINGLE_WHEEL_LUT, size: 1, h: 1, w: 1 },
        ];

        let mut zones = Vec::with_capacity(defs.len());
        let mut leds = Vec::new();
        for (zi, def) in defs.iter().enumerate() {
            let start_idx = leds.len();
            let matrix_map = def.map.map(|m| MatrixMap {
                height: def.h,
                width: def.w,
                map: m.to_vec(),
            });
            zones.push(Zone {
                name: def.name.to_string(),
                zone_type: def.ztype,
                leds_min: def.size,
                leds_max: def.size,
                leds_count: def.size,
                start_idx,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            });
            for li in 0..def.size as usize {
                let lname = match zi {
                    0 | 1 => {
                        let kidx = def.lut[li] as usize;
                        MOUNTAIN_LED_NAMES.get(kidx).copied().unwrap_or("Unused").to_string()
                    }
                    2 | 3 => format!("{} LED:{}", def.name, li + 1),
                    _ => format!("{} LED", def.name),
                };
                leds.push(Led { name: lname, value: 0 });
            }
        }

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Mountain".to_string(),
            description: "Mountain Everest Keyboard".to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            zones,
            leds,
            modes,
            active_mode: 0,
            ..Default::default()
        };
        state.setup_colors();

        let mut ctrl = Self {
            dev,
            prv_mode: None,
            wheel_color: [0; 3],
            first_direct_call: true,
            prv_key_buf: [0; MOUNTAIN_TRANSFER_BUFFER_SIZE],
            first_edge_call: true,
            prv_edge_buf: [0; MOUNTAIN_TRANSFER_EDGE_BUFFER_SIZE],
            state,
        };

        if let Some(wheel_pkt) = ctrl.get_wheel_config() {
            ctrl.wheel_color = [wheel_pkt[8], wheel_pkt[9], wheel_pkt[10]];
        }
        ctrl
    }

    fn hw_mode_idx(v: i32) -> u8 {
        if v == MODE_IDX_DIRECT_SENTINEL {
            MODE_IDX_CUSTOM as u8
        } else {
            v as u8
        }
    }

    fn get_wheel_config(&self) -> Option<[u8; MOUNTAIN_USB_BUFFER_SIZE]> {
        for _ in 0..8 {
            let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
            buf[0] = 0x00;
            buf[1] = 0x11;
            buf[2] = 0x14;
            if self.dev.write(&buf).is_err() {
                return None;
            }
            let mut recv = [0u8; MOUNTAIN_USB_BUFFER_SIZE - 1];
            match self.dev.read_timeout(&mut recv, 1) {
                Ok(n) if n >= 10 && recv[0] == 0x11 && recv[1] == 0x14 => {
                    let mut out = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                    out[0] = 0x00;
                    let copy_len = n.min(out.len() - 1);
                    out[1..1 + copy_len].copy_from_slice(&recv[..copy_len]);
                    return Some(out);
                }
                Ok(0) | Err(_) => return None,
                _ => {}
            }
        }
        None
    }

    fn send_wheel_color_change(&self, rgb: [u8; 3]) {
        if let Some(mut buf) = self.get_wheel_config() {
            buf[0] = 0x00;
            buf[3] = 0x00;
            buf[4] = 0x01;
            buf[5] = 0x02;
            buf[8] = rgb[0];
            buf[9] = rgb[1];
            buf[10] = rgb[2];
            let _ = self.dev.write(&buf);
        }
    }

    fn select_mode(&self, mode_idx: u8) {
        let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
        buf[0x01] = 0x14;
        buf[0x02] = 0x00;
        buf[0x05] = 0x01;
        buf[0x06] = mode_idx;
        let _ = self.dev.write(&buf);
    }

    fn save_data(&self, mode_idx: u8) {
        let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
        buf[0x01] = 0x13;
        buf[0x02] = 0x55;
        buf[0x05] = mode_idx;
        let _ = self.dev.write(&buf);
    }

    fn send_start_packet(&self, brightness: u8) {
        let mut buf = [0xFFu8; MOUNTAIN_USB_BUFFER_SIZE];
        buf[0x00] = 0x00;
        buf[0x01] = 0x14;
        buf[0x02] = 0x2C;
        buf[0x03] = 0x0A;
        buf[0x04] = 0x00;
        buf[0x06] = brightness;
        let _ = self.dev.write(&buf);
    }

    fn send_finish_packet(&self) {
        let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
        buf[0x01] = 0x14;
        buf[0x02] = 0xA0;
        for i in 0..3u8 {
            buf[0x03] = i;
            let _ = self.dev.write(&buf);
        }
    }

    fn send_direct_key_colors(&mut self, quick_mode: bool, brightness: u8, data: &[u8; MOUNTAIN_TRANSFER_BUFFER_SIZE]) {
        if !quick_mode {
            self.send_start_packet(brightness);
        }
        let mut offset = 0usize;
        let mut pkt_no = 0u8;
        while offset < data.len() {
            let chunk_len = (data.len() - offset).min(MOUNTAIN_USB_MAX_PAYLOAD);
            let slice = &data[offset..offset + chunk_len];
            let prv = &mut self.prv_key_buf[offset..offset + chunk_len];
            if self.first_direct_call || !quick_mode || slice != prv {
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x04] = 0x01;
                buf[0x05] = pkt_no;
                buf[0x06] = brightness;
                buf[MOUNTAIN_USB_HEADER_SIZE..MOUNTAIN_USB_HEADER_SIZE + chunk_len].copy_from_slice(slice);
                let _ = self.dev.write(&buf);
                prv.copy_from_slice(slice);
            }
            pkt_no += 1;
            offset += chunk_len;
        }
        if !quick_mode {
            self.send_finish_packet();
        }
        self.first_direct_call = false;
    }

    fn send_direct_edge_colors(&mut self, quick_mode: bool, brightness: u8, data: &[u8; MOUNTAIN_TRANSFER_EDGE_BUFFER_SIZE]) {
        if !quick_mode {
            self.send_start_packet(brightness);
        }
        let mut offset = 0usize;
        let mut pkt_no = 0u8;
        while offset < data.len() {
            let chunk_len = (data.len() - offset).min(MOUNTAIN_USB_MAX_PAYLOAD);
            let slice = &data[offset..offset + chunk_len];
            let prv = &mut self.prv_edge_buf[offset..offset + chunk_len];
            if self.first_edge_call || !quick_mode || slice != prv {
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2D;
                buf[0x03] = 0x0A;
                buf[0x05] = pkt_no;
                buf[0x06] = 0xFF;
                buf[MOUNTAIN_USB_HEADER_SIZE..MOUNTAIN_USB_HEADER_SIZE + chunk_len].copy_from_slice(slice);
                let _ = self.dev.write(&buf);
                prv.copy_from_slice(slice);
            }
            pkt_no += 1;
            offset += chunk_len;
        }
        if !quick_mode {
            self.send_finish_packet();
        }
        self.first_edge_call = false;
    }

    fn convert_direction(dir: ModeDirection, rotation: bool) -> u8 {
        match dir {
            ModeDirection::Left => if rotation { 0x0A } else { 0x04 },
            ModeDirection::Right => if rotation { 0x09 } else { 0x00 },
            ModeDirection::Up => 0x06,
            ModeDirection::Down => 0x02,
            _ => 0x04,
        }
    }

    fn device_update(&mut self) {
        let m = self.state.modes[self.state.active_mode].clone();
        match m.value {
            MODE_IDX_DIRECT_SENTINEL | MODE_IDX_CUSTOM => {
                let mut color_data = [0u8; MOUNTAIN_TRANSFER_BUFFER_SIZE];
                let mut edge_data = [0u8; MOUNTAIN_TRANSFER_EDGE_BUFFER_SIZE];
                let z0 = self.state.zones[0].leds_count as usize;
                let z1 = self.state.zones[1].leds_count as usize;
                let z2 = self.state.zones[2].leds_count as usize;
                let z3 = self.state.zones[3].leds_count as usize;
                for (led_idx, &c) in self.state.colors.iter().enumerate() {
                    if led_idx < z0 {
                        let idx = MATRIX_TKL_MAP_LUT[led_idx] as usize;
                        color_data[3 * idx] = c.r();
                        color_data[3 * idx + 1] = c.g();
                        color_data[3 * idx + 2] = c.b();
                    } else if led_idx < z0 + z1 {
                        let idx = MATRIX_NUM_MAP_LUT[led_idx - z0] as usize;
                        color_data[3 * idx] = c.r();
                        color_data[3 * idx + 1] = c.g();
                        color_data[3 * idx + 2] = c.b();
                    } else if led_idx < z0 + z1 + z2 {
                        let idx = MATRIX_EDGE_TKL_MAP_LUT[led_idx - z0 - z1] as usize;
                        edge_data[3 * idx] = c.r();
                        edge_data[3 * idx + 1] = c.g();
                        edge_data[3 * idx + 2] = c.b();
                    } else if led_idx < z0 + z1 + z2 + z3 {
                        let idx = MATRIX_EDGE_NUMPAD_MAP_LUT[led_idx - z0 - z1 - z2] as usize;
                        edge_data[3 * idx] = c.r();
                        edge_data[3 * idx + 1] = c.g();
                        edge_data[3 * idx + 2] = c.b();
                    } else {
                        self.wheel_color = [c.r(), c.g(), c.b()];
                    }
                }
                let quick = !m.flags.contains(ModeFlags::MANUAL_SAVE);
                self.send_direct_key_colors(quick, m.brightness as u8, &color_data);
                self.send_direct_edge_colors(quick, m.brightness as u8, &edge_data);
            }
            MODE_IDX_OFF => {
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x03] = 0x0C;
                buf[0x05] = 0xFF;
                buf[0x06] = 0x64;
                buf[0x07] = 0xFF;
                buf[0x08] = 0xFF;
                buf[0x09] = 0xFF;
                let _ = self.dev.write(&buf);
            }
            MODE_IDX_STATIC => {
                let c = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x03] = 0x00;
                buf[0x05] = 0xFF;
                buf[0x06] = m.brightness as u8;
                buf[0x08] = 0xFF;
                buf[0x09] = 0xFF;
                buf[0x0A] = c.r();
                buf[0x0B] = c.g();
                buf[0x0C] = c.b();
                let _ = self.dev.write(&buf);
                self.wheel_color = [c.r(), c.g(), c.b()];
            }
            MODE_IDX_COLOR_WAVE => {
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x03] = 0x04;
                buf[0x05] = COLORWAVE_SPEED_VALUES[(m.speed as usize).min(4)];
                buf[0x06] = m.brightness as u8;
                buf[0x08] = Self::convert_direction(m.direction, false);
                if m.color_mode == ModeColorMode::ModeSpecific {
                    if m.colors.len() >= 2 {
                        let c0 = m.colors[0];
                        let c1 = m.colors[1];
                        buf[0x09] = 0x02;
                        buf[0x0A] = 0x04;
                        buf[0x0B] = 0x19;
                        buf[0x0C] = c0.r(); buf[0x0D] = c0.g(); buf[0x0E] = c0.b();
                        buf[0x0F] = 0x32;
                        buf[0x10] = c1.r(); buf[0x11] = c1.g(); buf[0x12] = c1.b();
                        buf[0x13] = 0x4B;
                        buf[0x14] = c0.r(); buf[0x15] = c0.g(); buf[0x16] = c0.b();
                        buf[0x17] = 0x64;
                        buf[0x18] = c1.r(); buf[0x19] = c1.g(); buf[0x1A] = c1.b();
                    } else if let Some(&c0) = m.colors.first() {
                        buf[0x0A] = 0x01;
                        buf[0x0B] = 0x64;
                        buf[0x0C] = c0.r(); buf[0x0D] = c0.g(); buf[0x0E] = c0.b();
                        buf[0x0F] = 0xFF;
                    }
                } else {
                    buf[0x07] = 0x02;
                    buf[0x09] = 0x02;
                    buf[0x0B] = 0xFF;
                    buf[0x0F] = 0xFF;
                }
                let _ = self.dev.write(&buf);
            }
            MODE_IDX_TORNADO => {
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x03] = 0x07;
                buf[0x05] = TORNADO_SPEED_VALUES[(m.speed as usize).min(4)];
                buf[0x06] = m.brightness as u8;
                buf[0x08] = Self::convert_direction(m.direction, true);
                if m.color_mode == ModeColorMode::ModeSpecific {
                    let c0 = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                    buf[0x0A] = 0x01;
                    buf[0x0B] = 0x64;
                    buf[0x0C] = c0.r(); buf[0x0D] = c0.g(); buf[0x0E] = c0.b();
                    buf[0x0F] = 0xFF;
                } else {
                    buf[0x07] = 0x02;
                    buf[0x09] = 0x02;
                    buf[0x0B] = 0xFF;
                    buf[0x0F] = 0xFF;
                }
                let _ = self.dev.write(&buf);
            }
            MODE_IDX_BREATHING => {
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x03] = 0x01;
                buf[0x05] = BREATHING_SPEED_VALUES[(m.speed as usize).min(4)];
                buf[0x06] = m.brightness as u8;
                buf[0x08] = 0xFF;
                buf[0x09] = 0xFF;
                if m.color_mode == ModeColorMode::ModeSpecific {
                    if m.colors.len() >= 2 {
                        buf[0x07] = 0x10;
                        buf[0x0A] = m.colors[0].r(); buf[0x0B] = m.colors[0].g(); buf[0x0C] = m.colors[0].b();
                        buf[0x0D] = m.colors[1].r(); buf[0x0E] = m.colors[1].g(); buf[0x0F] = m.colors[1].b();
                    } else if let Some(&c0) = m.colors.first() {
                        buf[0x0A] = c0.r(); buf[0x0B] = c0.g(); buf[0x0C] = c0.b();
                    }
                } else {
                    buf[0x07] = 0x02;
                }
                let _ = self.dev.write(&buf);
            }
            MODE_IDX_MATRIX | MODE_IDX_REACTIVE => {
                let is_matrix = m.value == MODE_IDX_MATRIX;
                let mut buf = [0u8; MOUNTAIN_USB_BUFFER_SIZE];
                buf[0x01] = 0x14;
                buf[0x02] = 0x2C;
                buf[0x03] = if is_matrix { 0x09 } else { 0x03 };
                buf[0x05] = if is_matrix {
                    MATRIX_SPEED_VALUES[(m.speed as usize).min(4)]
                } else {
                    REACTIVE_SPEED_VALUES[(m.speed as usize).min(4)]
                };
                buf[0x06] = m.brightness as u8;
                buf[0x08] = 0xFF;
                buf[0x09] = 0xFF;
                let c0 = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let c1 = m.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
                buf[0x0A] = c0.r(); buf[0x0B] = c0.g(); buf[0x0C] = c0.b();
                buf[0x13] = c1.r(); buf[0x14] = c1.g(); buf[0x15] = c1.b();
                let _ = self.dev.write(&buf);
            }
            _ => {}
        }
    }
}

impl RgbController for MountainKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let val = self.state.modes[self.state.active_mode].value;
        let hw = Self::hw_mode_idx(val);
        if self.prv_mode != Some(hw as i32) {
            self.select_mode(hw);
            self.prv_mode = Some(hw as i32);
        }
        self.device_update();
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let hw = Self::hw_mode_idx(self.state.modes[self.state.active_mode].value);
        self.save_data(hw);
        self.send_wheel_color_change(self.wheel_color);
        Ok(())
    }
}

// =========================================================================
// 2. Mountain Everest 60 Controller (0x3282:0x0005 / 0x0006)
// =========================================================================

pub struct Mountain60KeyboardController {
    dev: Box<dyn HidTransport>,
    current_mode_value: Option<i32>,
    state: ControllerState,
}

impl Mountain60KeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let reset_pkt = [0x00, 0x03, 0x46, 0x23, 0xEA];
        let mut buf = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        buf[..reset_pkt.len()].copy_from_slice(&reset_pkt);
        let _ = dev.send_feature_report(&buf);
        let mut read = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        let _ = dev.get_feature_report(&mut read);

        let mk_spd = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, ncols: usize| Mode {
            name: name.to_string(),
            value,
            flags: flags | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            brightness_min: 0,
            brightness: 4,
            brightness_max: 4,
            speed_min: 0,
            speed: 2,
            speed_max: 4,
            color_mode: cm,
            colors_min: if cm == ModeColorMode::ModeSpecific { 1 } else { 0 },
            colors_max: if cm == ModeColorMode::ModeSpecific { ncols as u32 } else { 0 },
            colors: vec![RgbColor::BLACK; ncols],
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x07,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 4,
                brightness_max: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x09,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: 0,
                brightness: 4,
                brightness_max: 4,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            mk_spd("Rainbow Wave", 0x02, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD, ModeColorMode::Random, 0),
            mk_spd("ColorWave", 0x02, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD, ModeColorMode::ModeSpecific, 2),
            mk_spd("Tornado", 0x03, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::ModeSpecific, 1),
            mk_spd("Breathing", 0x04, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific, 2),
            mk_spd("Reactive", 0x05, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific, 2),
            mk_spd("Matrix", 0x06, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific, 2),
            mk_spd("Yeti", 0x08, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific, 2),
        ];

        let mut kb = KeyboardLayoutManager::with_values(
            KeyboardLayout::AnsiQwerty,
            KeyboardSize::MainOnly,
            LayoutValues {
                default_values: MOUNTAIN60_KEY_ID_VALUES.to_vec(),
                regional_overlay: HashMap::new(),
            },
        );
        kb.change_keys(&mountain60_edit_keys());

        let count = kb.get_key_count() as u32;
        let mmap = kb.get_key_map(KeyboardMapFillType::Count);
        let leds: Vec<Led> = (0..count as usize)
            .map(|i| Led {
                name: kb.get_key_name_at(i).to_string(),
                value: kb.get_key_value_at(i),
            })
            .collect();
        let zones = vec![Zone {
            name: "Mountain Everest 60".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: count,
            leds_max: count,
            leds_count: count,
            start_idx: 0,
            matrix_map: Some(mmap),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Mountain".to_string(),
            description: "Mountain Everest Keyboard 60% Device".to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            zones,
            leds,
            modes,
            active_mode: 0,
            ..Default::default()
        };
        state.setup_colors();

        Self {
            dev,
            current_mode_value: None,
            state,
        }
    }

    fn send_and_read(&self, buf: &[u8; MOUNTAIN60_USB_BUFFER_SIZE]) {
        let _ = self.dev.send_feature_report(buf);
        let mut read = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        let _ = self.dev.get_feature_report(&mut read);
    }

    fn select_mode(&self, mode_idx: u8) {
        let mut buf = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        buf[0x01] = 0x16;
        buf[0x02] = 0x46;
        buf[0x03] = 0x23;
        buf[0x04] = 0xEA;
        buf[0x05] = 0x01;
        buf[0x09] = mode_idx;
        self.send_and_read(&buf);
    }

    fn save_data(&self, mode_idx: u8) {
        let mut buf = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        buf[0x01] = 0x1A;
        buf[0x02] = 0x46;
        buf[0x03] = 0x23;
        buf[0x04] = 0xEA;
        buf[0x05] = mode_idx;
        self.send_and_read(&buf);
    }

    fn send_direct(&self, brightness: u32, data: &[u8]) {
        let mut start = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        start[0x01] = 0x34;
        start[0x02] = 0x46;
        start[0x03] = 0x23;
        start[0x04] = 0xEA;
        start[0x05] = (brightness * 25) as u8;
        start[0x06] = 0xC0;
        self.send_and_read(&start);

        let mut offset = 0usize;
        while offset < data.len() {
            let rem = data.len() - offset;
            let (flag, chunk_len) = if rem >= MOUNTAIN60_USB_MAX_PAYLOAD {
                (0x0E, MOUNTAIN60_USB_MAX_PAYLOAD)
            } else {
                (0x0A, rem)
            };
            let mut pkt = [0xFFu8; MOUNTAIN60_USB_BUFFER_SIZE];
            pkt[0x00] = 0x00;
            pkt[0x01] = 0x35;
            pkt[0x02] = 0x46;
            pkt[0x03] = 0x23;
            pkt[0x04] = 0xEA;
            pkt[0x05] = flag;
            pkt[0x06] = 0;
            pkt[0x07] = 0;
            pkt[0x08] = 0;
            pkt[MOUNTAIN60_USB_HEADER_SIZE..MOUNTAIN60_USB_HEADER_SIZE + chunk_len]
                .copy_from_slice(&data[offset..offset + chunk_len]);
            self.send_and_read(&pkt);
            offset += chunk_len;
        }

        let mut finish = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
        finish[0x01] = 0x36;
        finish[0x02] = 0x46;
        finish[0x03] = 0x23;
        finish[0x04] = 0xEA;
        self.send_and_read(&finish);
    }
}

impl RgbController for Mountain60KeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = vec![0u8; self.state.leds.len() * 4];
        for (i, led) in self.state.leds.iter().enumerate() {
            let c = self.state.colors[i];
            color_data[i * 4] = led.value as u8;
            color_data[i * 4 + 1] = c.r();
            color_data[i * 4 + 2] = c.g();
            color_data[i * 4 + 3] = c.b();
        }
        self.send_direct(self.state.modes[self.state.active_mode].brightness, &color_data);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if self.current_mode_value != Some(m.value) {
            self.current_mode_value = Some(m.value);
            self.select_mode(m.value as u8);
        }
        if m.color_mode != ModeColorMode::PerLed {
            let mut buf = [0u8; MOUNTAIN60_USB_BUFFER_SIZE];
            buf[0x01] = 0x17;
            buf[0x02] = 0x46;
            buf[0x03] = 0x23;
            buf[0x04] = 0xEA;
            buf[0x05] = m.value as u8;
            buf[0x07] = if m.value == 0x01 { 0x32 } else { (m.speed * 25) as u8 };
            buf[0x08] = (m.brightness * 25) as u8;
            buf[0x09] = if m.color_mode == ModeColorMode::Random {
                0x02
            } else if m.colors.len() >= 2 {
                0x10
            } else {
                0x00
            };
            buf[0x0A] = MountainKeyboardController::convert_direction(m.direction, m.value == 0x03);
            for (i, &c) in m.colors.iter().take(2).enumerate() {
                let off = 12 + i * 3;
                buf[off] = c.r();
                buf[off + 1] = c.g();
                buf[off + 2] = c.b();
            }
            let _ = self.dev.send_feature_report(&buf);
            self.save_data(m.value as u8);
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.save_data(self.state.modes[self.state.active_mode].value as u8);
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (3 upstream registrations)
// =========================================================================

pub const MOUNTAIN_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(MOUNTAIN_VID), Some(MOUNTAIN_EVEREST_PID)),
    (Some(MOUNTAIN_VID), Some(MOUNTAIN60_EVEREST_60_PID_ANSI)),
    (Some(MOUNTAIN_VID), Some(MOUNTAIN60_EVEREST_60_PID_ISO)),
];

pub fn mountain_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(MountainKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn mountain60_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(Mountain60KeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Mountain Everest",
        mountain_detector(HidMatch::ipu(MOUNTAIN_VID, MOUNTAIN_EVEREST_PID, 3, 0xFF00, 0x01), "Mountain Everest"),
    );
    rm.register_hid_detector(
        "Mountain Everest 60",
        mountain60_detector(
            HidMatch::ipu(MOUNTAIN_VID, MOUNTAIN60_EVEREST_60_PID_ANSI, 2, 0xFFFF, 0x01),
            "Mountain Everest 60",
        ),
    );
    rm.register_hid_detector(
        "Mountain Everest 60",
        mountain60_detector(
            HidMatch::ipu(MOUNTAIN_VID, MOUNTAIN60_EVEREST_60_PID_ISO, 2, 0xFFFF, 0x01),
            "Mountain Everest 60",
        ),
    );
    rm.register_usb_hid_udev_ids("MountainKeyboardController", MOUNTAIN_UDEV_IDS);
}
