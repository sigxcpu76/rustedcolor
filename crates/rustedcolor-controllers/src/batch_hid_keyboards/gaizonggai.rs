use std::f32::consts::PI;

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};

const GAIZHONGGAI_VID: u16 = 0x3061;
const GAIZHONGGAI_68_PRO_PID: u16 = 0x4700;
const GAIZHONGGAI_42_PRO_PID: u16 = 0x4701;
const GAIZHONGGAI_17_TOUCH_PRO_PID: u16 = 0x4770;
const GAIZHONGGAI_17_PRO_PID: u16 = 0x4771;
const GAIZHONGGAI_20_PRO_PID: u16 = 0x4772;
const GAIZHONGGAI_LIGHT_BOARD_PID: u16 = 0x4710;
const GAIZHONGGAI_RGB_HUB_GREEN_PID: u16 = 0x4711;
const GAIZHONGGAI_RGB_HUB_BLUE_PID: u16 = 0x4712;
const GAIZHONGGAI_DIAL_PID: u16 = 0x4720;

const GZG_NA: u32 = 0xFFFF_FFFF;

static MATRIX_MAP_68_EXACT: [u32; 5 * 17] = [
    52, 53,     54, 55,     56,     57,     58, 59,     60,     61, 62, 63, 64, 65,     GZG_NA, 66,     67,
    36, GZG_NA, 37, 38,     39,     40,     41, 42,     43,     44, 45, 46, 47, 48,     49,     50,     51,
    23, GZG_NA, 24, 25,     26,     27,     28, 29,     30,     31, 32, 33, 34, GZG_NA, 35,     GZG_NA, GZG_NA,
    10, GZG_NA, 11, 12,     13,     14,     15, 16,     17,     18, 19, 20, GZG_NA, 21,     GZG_NA, 22,     GZG_NA,
    0,  1,      2,  GZG_NA, GZG_NA, GZG_NA, 3,  GZG_NA, GZG_NA, GZG_NA, 4,  5,  6,  GZG_NA, 7,      8,      9,
];

static MATRIX_MAP_42: [u32; 4 * 12] = [
    41, 40,     39, 38,     37, 36,     35,     34, 33,     32, 31, 30,
    29, 28,     27, 26,     25, 24,     23,     22, 21,     20, GZG_NA, 19,
    18, GZG_NA, 17, 16,     15, 14,     13,     12, 11,     10, 9,  8,
    7,  6,      5,  GZG_NA, 4,  GZG_NA, GZG_NA, 3,  GZG_NA, 2,  1,  0,
];

static MATRIX_MAP_DIAL: [u32; 2 * 2] = [88, 85, 87, 86];

static MATRIX_MAP_17PAD: [u32; 5 * 4] = [
    84, 83,     82, 81,
    80, 79,     78, 77,
    76, 75,     74, GZG_NA,
    73, 72,     71, 68,
    70, GZG_NA, 69, GZG_NA,
];

static MATRIX_MAP_20PAD: [u32; 6 * 4] = [
    86, 87,     85, GZG_NA,
    84, 83,     82, 81,
    80, 79,     78, 77,
    76, 75,     74, GZG_NA,
    73, 72,     71, 68,
    70, GZG_NA, 69, GZG_NA,
];

static MATRIX_MAP_PAD_TOUCH: [u32; 5 * 5] = [
    84, 83,     82, 81,     GZG_NA,
    80, 79,     78, 77,     85,
    76, 75,     74, GZG_NA, 86,
    73, 72,     71, 68,     87,
    70, GZG_NA, 69, GZG_NA, GZG_NA,
];

static ZONE_NAMES: [&str; 9] = [
    "Keyboard",
    "RGB HUB CH1",
    "RGB HUB CH2",
    "RGB HUB CH3",
    "RGB HUB CH4",
    "RGB HUB CH5",
    "RGB HUB CH6",
    "RGB HUB CH7",
    "RGB HUB CH8",
];

static LED_NAMES_GENERAL: [&str; 91] = [
    KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_ALT, KEY_EN_SPACE, KEY_EN_RIGHT_ALT,
    KEY_EN_MENU, KEY_EN_RIGHT_FUNCTION, KEY_EN_LEFT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_RIGHT_ARROW,
    KEY_EN_LEFT_SHIFT, KEY_EN_Z, KEY_EN_X, KEY_EN_C, KEY_EN_V, KEY_EN_B, KEY_EN_N, KEY_EN_M,
    KEY_EN_COMMA, KEY_EN_PERIOD, KEY_EN_FORWARD_SLASH, KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW,
    KEY_EN_CAPS_LOCK, KEY_EN_A, KEY_EN_S, KEY_EN_D, KEY_EN_F, KEY_EN_G, KEY_EN_H, KEY_EN_J,
    KEY_EN_K, KEY_EN_L, KEY_EN_SEMICOLON, KEY_EN_QUOTE, KEY_EN_ANSI_ENTER,
    KEY_EN_TAB, KEY_EN_Q, KEY_EN_W, KEY_EN_E, KEY_EN_R, KEY_EN_T, KEY_EN_Y, KEY_EN_U, KEY_EN_I,
    KEY_EN_O, KEY_EN_P, KEY_EN_LEFT_BRACKET, KEY_EN_RIGHT_BRACKET, KEY_EN_ANSI_BACK_SLASH,
    KEY_EN_DELETE, KEY_EN_PAGE_DOWN,
    KEY_EN_ESCAPE, KEY_EN_1, KEY_EN_2, KEY_EN_3, KEY_EN_4, KEY_EN_5, KEY_EN_6, KEY_EN_7, KEY_EN_8,
    KEY_EN_9, KEY_EN_0, KEY_EN_MINUS, KEY_EN_EQUALS, KEY_EN_BACKSPACE, KEY_EN_PRINT_SCREEN,
    KEY_EN_PAGE_UP,
    KEY_EN_NUMPAD_ENTER, KEY_EN_NUMPAD_PERIOD, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_3,
    KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_1, KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_5, KEY_EN_NUMPAD_4,
    KEY_EN_NUMPAD_PLUS, KEY_EN_NUMPAD_9, KEY_EN_NUMPAD_8, KEY_EN_NUMPAD_7,
    KEY_EN_NUMPAD_MINUS, KEY_EN_NUMPAD_TIMES, KEY_EN_NUMPAD_DIVIDE, KEY_EN_NUMPAD_LOCK,
    "RGB Strip 1", "RGB Strip 2", "RGB Strip 3", "RGB Strip 4", "RGB Strip 5", "RGB Strip 6",
];

static LED_NAMES_42KEY: [&str; 42] = [
    KEY_EN_RIGHT_ARROW, KEY_EN_DOWN_ARROW, KEY_EN_LEFT_ARROW, KEY_EN_RIGHT_FUNCTION,
    KEY_EN_SPACE, KEY_EN_LEFT_ALT, KEY_EN_LEFT_WINDOWS, KEY_EN_LEFT_CONTROL,
    KEY_EN_RIGHT_SHIFT, KEY_EN_UP_ARROW, KEY_EN_FORWARD_SLASH, KEY_EN_M, KEY_EN_N,
    KEY_EN_B, KEY_EN_V, KEY_EN_C, KEY_EN_X, KEY_EN_Z, KEY_EN_LEFT_SHIFT,
    KEY_EN_ANSI_ENTER, KEY_EN_L, KEY_EN_K, KEY_EN_J, KEY_EN_H, KEY_EN_G, KEY_EN_F,
    KEY_EN_D, KEY_EN_S, KEY_EN_A, KEY_EN_CAPS_LOCK,
    KEY_EN_BACKSPACE, KEY_EN_P, KEY_EN_O, KEY_EN_I, KEY_EN_U, KEY_EN_Y, KEY_EN_T,
    KEY_EN_R, KEY_EN_E, KEY_EN_W, KEY_EN_Q, KEY_EN_ESCAPE,
];

fn board_led_xy_self_call(
    p_in: &[u8; 128],
    offset: &mut usize,
    map: &mut [u32; 1024],
    led_len: &mut u16,
    x: f32,
    y: f32,
    distance: f32,
    angle: f32,
    depth: usize,
) {
    if *offset >= 120 || depth >= 120 {
        return;
    }

    let temp = p_in[*offset];
    let (led_distance, board_distance, range_num, angle_step) = match temp >> 5 {
        0x07 => return,
        0x01 => (3.0f32, 4.33f32, 12u8, PI / 6.0f32),
        0x00 => match temp >> 3 {
            0x01 => (3.54f32, 5.0f32, 8u8, PI / 4.0f32),
            0x00 if (temp >> 2) == 1 => (2.8f32, 2.9f32, 6u8, PI / 3.0f32),
            _ => (0.0, 0.0, 0, 0.0),
        },
        _ => (0.0, 0.0, 0, 0.0),
    };

    let new_x = x + angle.cos() * (distance + board_distance);
    let new_y = y + angle.sin() * (distance + board_distance);
    let mut new_angle = if angle > PI { angle - PI } else { angle + PI };

    for i in 1..range_num {
        new_angle -= angle_step;
        if (i & 1) != 0 {
            let x_val = (((new_x + new_angle.cos() * led_distance) * p_in[120] as f32 * 0.01 + 0.5) as i16)
                - (p_in[122] as i8 as i16);
            let y_val = ((-(new_y + new_angle.sin() * led_distance) * p_in[120] as f32 * 0.01 - 0.5) as i16)
                - (p_in[123] as i8 as i16);
            let idx = (y_val.max(0) as usize) * (p_in[124] as usize) + (x_val.max(0) as usize);
            if idx < map.len() {
                map[idx] = *led_len as u32;
            }
            *led_len += 1;
        } else if (temp & (1 << (i / 2 - 1))) != 0 {
            *offset += 1;
            board_led_xy_self_call(
                p_in,
                offset,
                map,
                led_len,
                new_x,
                new_y,
                board_distance,
                new_angle,
                depth + 1,
            );
        }
    }
}

fn light_board_init(p_in: &[u8; 128]) -> (u16, Vec<u32>) {
    let mut map = [GZG_NA; 1024];
    let mut led_len = 0u16;
    let mut offset = 0usize;
    let angle = ((21i32 - p_in[121] as i32).rem_euclid(12)) as f32 * PI / 6.0;
    board_led_xy_self_call(p_in, &mut offset, &mut map, &mut led_len, 0.0, 0.0, 0.0, angle, 0);
    let rows = p_in[124] as usize;
    let cols = p_in[125] as usize;
    let map_len = (rows * cols).min(1024);
    (led_len, map[..map_len].to_vec())
}

pub struct GaiZhongGaiKeyboardController {
    dev: Box<dyn HidTransport>,
    usb_pid: u16,
    data_flash: [u8; 128],
    state: ControllerState,
}

impl GaiZhongGaiKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let usb_pid = info.product_id;
        let mut data_flash = [0u8; 128];

        if usb_pid == GAIZHONGGAI_LIGHT_BOARD_PID {
            let mut read_buf = [0u8; 65];
            let mut write_buf = [0u8; 65];
            write_buf[1] = 0x85;
            write_buf[2] = 0x00;
            write_buf[3] = 60;
            let _ = dev.write(&write_buf);
            read_buf.fill(0);
            let _ = dev.read_timeout(&mut read_buf, 50);
            data_flash[0..60].copy_from_slice(&read_buf[3..63]);

            write_buf[2] = 60;
            let _ = dev.write(&write_buf);
            read_buf.fill(0);
            let _ = dev.read_timeout(&mut read_buf, 50);
            data_flash[60..120].copy_from_slice(&read_buf[3..63]);

            write_buf[2] = 120;
            write_buf[3] = 8;
            let _ = dev.write(&write_buf);
            read_buf.fill(0);
            let _ = dev.read_timeout(&mut read_buf, 50);
            data_flash[120..128].copy_from_slice(&read_buf[3..11]);
        } else if usb_pid == GAIZHONGGAI_RGB_HUB_GREEN_PID || usb_pid == GAIZHONGGAI_RGB_HUB_BLUE_PID {
            let mut write_buf = [0u8; 65];
            let mut read_buf = [0u8; 65];
            write_buf[1] = 0x87;
            let _ = dev.write(&write_buf);
            let _ = dev.read_timeout(&mut read_buf, 50);
            data_flash[0..16].copy_from_slice(&read_buf[2..18]);
        }

        let (device_type, description) = match usb_pid {
            GAIZHONGGAI_68_PRO_PID => (DeviceType::Keyboard, "https://oshwhub.com/yangzen/zui-gai68-/"),
            GAIZHONGGAI_42_PRO_PID => (DeviceType::Keyboard, "https://oshwhub.com/myng/42-jian-pan/"),
            GAIZHONGGAI_17_TOUCH_PRO_PID => (DeviceType::Keypad, "https://oshwhub.com/yangzen/xing-huo-ji-hua-zui-gai-17-4-chu-mo-ji-xie-jian-pan-pro/"),
            GAIZHONGGAI_17_PRO_PID => (DeviceType::Keypad, "https://oshwhub.com/hivisme/17jian-shuo-zi-xiao-jian-pan/"),
            GAIZHONGGAI_20_PRO_PID => (DeviceType::Keypad, "https://oshwhub.com/runkuny/19keys_pad_normal/"),
            GAIZHONGGAI_LIGHT_BOARD_PID => (DeviceType::Accessory, "https://oshwhub.com/yangzen/xing-huo-2-qi-guang-ban-qu-dong-/"),
            GAIZHONGGAI_RGB_HUB_GREEN_PID | GAIZHONGGAI_RGB_HUB_BLUE_PID => {
                (DeviceType::LedStrip, "https://oshwhub.com/yangzen/album/gai-zhong-gai-jian-pan-ge-ji/")
            }
            GAIZHONGGAI_DIAL_PID => (DeviceType::Unknown, "https://oshwhub.com/morempty/CH552gyin-liang-xuan-niu/"),
            _ => (DeviceType::Keyboard, "GaiZhongGai Device"),
        };

        let state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Yang".to_string(),
            description: description.to_string(),
            location: format!("HID: {}", info.path_str),
            serial: info.serial_number.clone(),
            device_type,
            modes: vec![Mode {
                name: "Direct".to_string(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut ctrl = Self {
            dev,
            usb_pid,
            data_flash,
            state,
        };
        ctrl.setup_zones();
        ctrl
    }

    fn channel_len(&self, ch: usize) -> u16 {
        let off = ch * 2;
        ((self.data_flash[off] as u16) << 8) | (self.data_flash[off + 1] as u16)
    }

    fn setup_zones(&mut self) {
        let zone_count = match self.usb_pid {
            GAIZHONGGAI_RGB_HUB_GREEN_PID => 4,
            GAIZHONGGAI_RGB_HUB_BLUE_PID => 8,
            _ => 1,
        };

        let mut zones = Vec::with_capacity(zone_count);
        let mut leds = Vec::new();
        let mut start_idx = 0usize;

        for zone_idx in 0..zone_count {
            let z = match self.usb_pid {
                GAIZHONGGAI_68_PRO_PID => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: 68,
                    leds_max: 68,
                    leds_count: 68,
                    start_idx,
                    matrix_map: Some(MatrixMap {
                        height: 17,
                        width: 5,
                        map: MATRIX_MAP_68_EXACT.to_vec(),
                    }),
                    segments: Vec::new(),
                    flags: 0,
                },
                GAIZHONGGAI_42_PRO_PID => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: 42,
                    leds_max: 42,
                    leds_count: 42,
                    start_idx,
                    matrix_map: Some(MatrixMap {
                        height: 12,
                        width: 4,
                        map: MATRIX_MAP_42.to_vec(),
                    }),
                    segments: Vec::new(),
                    flags: 0,
                },
                GAIZHONGGAI_17_TOUCH_PRO_PID => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: 88,
                    leds_max: 88,
                    leds_count: 88,
                    start_idx,
                    matrix_map: Some(MatrixMap {
                        height: 5,
                        width: 5,
                        map: MATRIX_MAP_PAD_TOUCH.to_vec(),
                    }),
                    segments: Vec::new(),
                    flags: 0,
                },
                GAIZHONGGAI_17_PRO_PID => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: 85,
                    leds_max: 85,
                    leds_count: 85,
                    start_idx,
                    matrix_map: Some(MatrixMap {
                        height: 4,
                        width: 5,
                        map: MATRIX_MAP_17PAD.to_vec(),
                    }),
                    segments: Vec::new(),
                    flags: 0,
                },
                GAIZHONGGAI_20_PRO_PID => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: 88,
                    leds_max: 88,
                    leds_count: 88,
                    start_idx,
                    matrix_map: Some(MatrixMap {
                        height: 4,
                        width: 6,
                        map: MATRIX_MAP_20PAD.to_vec(),
                    }),
                    segments: Vec::new(),
                    flags: 0,
                },
                GAIZHONGGAI_DIAL_PID => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: 89,
                    leds_max: 89,
                    leds_count: 89,
                    start_idx,
                    matrix_map: Some(MatrixMap {
                        height: 2,
                        width: 2,
                        map: MATRIX_MAP_DIAL.to_vec(),
                    }),
                    segments: Vec::new(),
                    flags: 0,
                },
                GAIZHONGGAI_LIGHT_BOARD_PID => {
                    let (led_len, map) = light_board_init(&self.data_flash);
                    let cnt = led_len as u32;
                    Zone {
                        name: ZONE_NAMES[zone_idx + 1].to_string(),
                        zone_type: ZoneType::Matrix,
                        leds_min: cnt,
                        leds_max: cnt,
                        leds_count: cnt,
                        start_idx,
                        matrix_map: Some(MatrixMap {
                            height: self.data_flash[124] as u32,
                            width: self.data_flash[125] as u32,
                            map,
                        }),
                        segments: Vec::new(),
                        flags: 0,
                    }
                }
                GAIZHONGGAI_RGB_HUB_GREEN_PID | GAIZHONGGAI_RGB_HUB_BLUE_PID => {
                    let max = if self.usb_pid == GAIZHONGGAI_RGB_HUB_GREEN_PID { 637 } else { 633 };
                    let cnt = (self.channel_len(zone_idx) as u32).min(max);
                    Zone {
                        name: ZONE_NAMES[zone_idx + 1].to_string(),
                        zone_type: ZoneType::Linear,
                        leds_min: 0,
                        leds_max: max,
                        leds_count: cnt,
                        start_idx,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    }
                }
                _ => Zone {
                    name: ZONE_NAMES[zone_idx].to_string(),
                    zone_type: ZoneType::Linear,
                    leds_min: 0,
                    leds_max: 0,
                    leds_count: 0,
                    start_idx,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                },
            };

            let cnt = z.leds_count;
            for led_idx in 0..cnt as usize {
                let led_name = match self.usb_pid {
                    GAIZHONGGAI_LIGHT_BOARD_PID
                    | GAIZHONGGAI_RGB_HUB_GREEN_PID
                    | GAIZHONGGAI_RGB_HUB_BLUE_PID => format!("{}, LED {}", z.name, led_idx + 1),
                    GAIZHONGGAI_42_PRO_PID => LED_NAMES_42KEY[led_idx].to_string(),
                    _ => LED_NAMES_GENERAL[led_idx].to_string(),
                };
                leds.push(Led {
                    name: led_name,
                    value: 0,
                });
            }

            start_idx += cnt as usize;
            zones.push(z);
        }

        self.state.leds = leds;
        self.state.zones = zones;
        self.state.setup_colors();
    }

    fn set_channel_len(&mut self, ch: usize, len: usize) -> Result<()> {
        let offset = ch * 2;
        if offset + 1 >= self.data_flash.len() {
            anyhow::bail!("GaiZhongGai channel {} out of range", ch);
        }

        if self.usb_pid == GAIZHONGGAI_RGB_HUB_GREEN_PID && ch == 3 && len == 637 {
            let mut write_buf = [0u8; 65];
            let mut read_buf = [0u8; 65];
            write_buf[1] = 0x88;
            self.dev.write(&write_buf)?;
            if let Ok(n) = self.dev.read_timeout(&mut read_buf, 50)
                && n >= 18
            {
                self.data_flash[0..16].copy_from_slice(&read_buf[2..18]);
            }
        } else if self.usb_pid == GAIZHONGGAI_RGB_HUB_GREEN_PID
            || self.usb_pid == GAIZHONGGAI_RGB_HUB_BLUE_PID
        {
            self.data_flash[offset] = ((len >> 8) & 0xFF) as u8;
            self.data_flash[offset + 1] = (len & 0xFF) as u8;

            let mut write_buf = [0u8; 65];
            write_buf[1] = 0x86;
            write_buf[3..19].copy_from_slice(&self.data_flash[0..16]);
            self.dev.write(&write_buf)?;

            std::thread::sleep(std::time::Duration::from_millis(50));

            let mut read_cmd = [0u8; 65];
            read_cmd[1] = 0x87;
            self.dev.write(&read_cmd)?;
            let mut read_buf = [0u8; 65];
            if let Ok(n) = self.dev.read_timeout(&mut read_buf, 50)
                && n >= 18
            {
                self.data_flash[0..16].copy_from_slice(&read_buf[2..18]);
            }
        }
        Ok(())
    }

    fn send_colors(&self, color_data: &[u8]) {
        let mut usb_buf = [0u8; 65];

        match self.usb_pid {
            GAIZHONGGAI_68_PRO_PID => {
                for pkt_idx in 0..4u8 {
                    usb_buf.fill(0);
                    usb_buf[1] = 0x10 + pkt_idx;
                    let src_start = (pkt_idx as usize) * 21 * 3;
                    let copy_len = if pkt_idx < 3 { 63 } else { 15 };
                    let avail = color_data.len().saturating_sub(src_start).min(copy_len);
                    usb_buf[2..2 + avail].copy_from_slice(&color_data[src_start..src_start + avail]);
                    let _ = self.dev.write(&usb_buf);
                }
            }
            GAIZHONGGAI_42_PRO_PID => {
                for pkt_idx in 0..2u8 {
                    usb_buf.fill(0);
                    usb_buf[1] = 0x10 + pkt_idx;
                    let src_start = (pkt_idx as usize) * 21 * 3;
                    let avail = color_data.len().saturating_sub(src_start).min(63);
                    usb_buf[2..2 + avail].copy_from_slice(&color_data[src_start..src_start + avail]);
                    let _ = self.dev.write(&usb_buf);
                }
            }
            GAIZHONGGAI_17_TOUCH_PRO_PID | GAIZHONGGAI_20_PRO_PID => {
                usb_buf[1] = 0x10;
                let src_start = 68 * 3;
                let avail = color_data.len().saturating_sub(src_start).min(60);
                usb_buf[2..2 + avail].copy_from_slice(&color_data[src_start..src_start + avail]);
                let _ = self.dev.write(&usb_buf);
            }
            GAIZHONGGAI_17_PRO_PID => {
                usb_buf[1] = 0x10;
                let src_start = 68 * 3;
                let avail = color_data.len().saturating_sub(src_start).min(51);
                usb_buf[2..2 + avail].copy_from_slice(&color_data[src_start..src_start + avail]);
                let _ = self.dev.write(&usb_buf);
            }
            GAIZHONGGAI_DIAL_PID => {
                usb_buf[1] = 0x10;
                let src_start = 85 * 3;
                let avail = color_data.len().saturating_sub(src_start).min(63);
                usb_buf[2..2 + avail].copy_from_slice(&color_data[src_start..src_start + avail]);
                let _ = self.dev.write(&usb_buf);
            }
            GAIZHONGGAI_LIGHT_BOARD_PID
            | GAIZHONGGAI_RGB_HUB_GREEN_PID
            | GAIZHONGGAI_RGB_HUB_BLUE_PID => {
                let data_size = color_data.len();
                for i in 0..32u8 {
                    if (i as usize) > data_size / 60 {
                        break;
                    }
                    usb_buf.fill(0);
                    usb_buf[1] = i;
                    for j in 0..60usize {
                        let idx = (i as usize) * 60 + j;
                        usb_buf[j + 2] = if idx < data_size { color_data[idx] } else { 0 };
                    }
                    let _ = self.dev.write(&usb_buf);
                }
            }
            _ => {}
        }
    }
}

impl RgbController for GaiZhongGaiKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = vec![0u8; self.state.colors.len() * 3];
        for (i, c) in self.state.colors.iter().enumerate() {
            let offset = i * 3;
            color_data[offset] = c.g();
            color_data[offset + 1] = c.r();
            color_data[offset + 2] = c.b();
        }
        self.send_colors(&color_data);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let Some(zone) = self.state.zones.get(zone_idx) else {
            anyhow::bail!("zone index {} out of range", zone_idx);
        };
        if new_size < zone.leds_min || new_size > zone.leds_max {
            anyhow::bail!(
                "zone {} size {} out of range ({}..={})",
                zone_idx,
                new_size,
                zone.leds_min,
                zone.leds_max
            );
        }
        if self.usb_pid == GAIZHONGGAI_RGB_HUB_GREEN_PID
            || self.usb_pid == GAIZHONGGAI_RGB_HUB_BLUE_PID
        {
            self.set_channel_len(zone_idx, new_size as usize)?;
            self.state.zones.clear();
            self.state.leds.clear();
            self.setup_zones();
        } else {
            self.state.zones[zone_idx].leds_count = new_size;
            self.state.setup_colors();
        }
        Ok(())
    }
}

impl Drop for GaiZhongGaiKeyboardController {
    fn drop(&mut self) {
        let mut usb_buf = [0u8; 65];
        usb_buf[1] = 0xFF;
        let _ = self.dev.write(&usb_buf);
    }
}

// =========================================================================
// Detectors & Registrations (9 upstream registrations)
// =========================================================================

pub const GAIZHONGGAI_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_68_PRO_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_42_PRO_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_DIAL_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_LIGHT_BOARD_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_RGB_HUB_GREEN_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_RGB_HUB_BLUE_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_17_TOUCH_PRO_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_17_PRO_PID)),
    (Some(GAIZHONGGAI_VID), Some(GAIZHONGGAI_20_PRO_PID)),
];

pub fn gaizonggai_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(GaiZhongGaiKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    let entries: &[(&str, u16)] = &[
        ("GaiZhongGai 68+4 PRO", GAIZHONGGAI_68_PRO_PID),
        ("GaiZhongGai 42 PRO", GAIZHONGGAI_42_PRO_PID),
        ("GaiZhongGai Dial", GAIZHONGGAI_DIAL_PID),
        ("GaiZhongGai LightBoard", GAIZHONGGAI_LIGHT_BOARD_PID),
        ("GaiZhongGai RGB HUB Green", GAIZHONGGAI_RGB_HUB_GREEN_PID),
        ("GaiZhongGai RGB HUB Blue", GAIZHONGGAI_RGB_HUB_BLUE_PID),
        ("GaiZhongGai 17+4+Touch PRO", GAIZHONGGAI_17_TOUCH_PRO_PID),
        ("GaiZhongGai 17 PRO", GAIZHONGGAI_17_PRO_PID),
        ("GaiZhongGai 20 PRO", GAIZHONGGAI_20_PRO_PID),
    ];
    for &(name, pid) in entries {
        rm.register_hid_detector(
            name,
            gaizonggai_detector(HidMatch::iface(GAIZHONGGAI_VID, pid, 3), name),
        );
    }
    rm.register_usb_hid_udev_ids("GaiZhongGaiKeyboardController", GAIZHONGGAI_UDEV_IDS);
}
