use std::collections::HashSet;

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use super::common::{HidMatch, detect_matching_hid, open_hid_transport};
use super::roccat_layouts::*;

pub const ROCCAT_VID: u16 = 0x1E7D;
pub const TURTLE_BEACH_VID: u16 = 0x10F5;

// Keyboards
pub const ROCCAT_HORDE_AIMO_PID: u16 = 0x303E;
pub const ROCCAT_VULCAN_100_AIMO_PID: u16 = 0x307A;
pub const ROCCAT_VULCAN_120_AIMO_PID: u16 = 0x3098;
pub const ROCCAT_VULCAN_TKL_PID: u16 = 0x2FEE;
pub const ROCCAT_VULCAN_PRO_PID: u16 = 0x30F7;
pub const ROCCAT_VULCAN_TKL_PRO_PID: u16 = 0x311A;
pub const ROCCAT_VULCAN_II_PID: u16 = 0x2F4E;
pub const ROCCAT_VULCAN_II_MINI_PID: u16 = 0x2F09;
pub const ROCCAT_VULCAN_II_MAX_PID: u16 = 0x2EE2;
pub const ROCCAT_PYRO_PID: u16 = 0x314C;
pub const ROCCAT_MAGMA_PID: u16 = 0x3124;
pub const ROCCAT_MAGMA_MINI_PID: u16 = 0x69A0;
pub const TURTLE_BEACH_VULCAN_II_PID: u16 = 0x501B;
pub const TURTLE_BEACH_VULCAN_II_TKL_PID: u16 = 0x5023;
pub const TURTLE_BEACH_VULCAN_II_TKL_PRO_PID: u16 = 0x5001;

// Mice
pub const ROCCAT_BURST_CORE_PID: u16 = 0x2DE6;
pub const ROCCAT_BURST_PRO_PID: u16 = 0x2DE1;
pub const ROCCAT_BURST_PRO_AIR_PID: u16 = 0x2CA6;
pub const ROCCAT_KONE_AIMO_PID: u16 = 0x2E27;
pub const ROCCAT_KONE_AIMO_16K_PID: u16 = 0x2E2C;
pub const ROCCAT_KONE_PRO_PID: u16 = 0x2C88;
pub const ROCCAT_KONE_PRO_AIR_PID: u16 = 0x2C8E;
pub const ROCCAT_KONE_PRO_AIR_WIRED_PID: u16 = 0x2C92;
pub const ROCCAT_KONE_XP_PID: u16 = 0x2C8B;
pub const ROCCAT_KONE_XTD_PID: u16 = 0x2E22;
pub const ROCCAT_KOVA_PID: u16 = 0x2CEE;

// Mousemats
pub const ROCCAT_SENSE_AIMO_MID_PID: u16 = 0x343A;
pub const ROCCAT_SENSE_AIMO_XXL_PID: u16 = 0x343B;

// Headsets
pub const ROCCAT_ELO_PID: u16 = 0x3A34;

pub const ROCCAT_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ROCCAT_VID), Some(ROCCAT_HORDE_AIMO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_MAGMA_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_MAGMA_MINI_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_PYRO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_100_AIMO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_120_AIMO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_TKL_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_PRO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_TKL_PRO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_II_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_II_MAX_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_VULCAN_II_MINI_PID)),
    (Some(TURTLE_BEACH_VID), Some(TURTLE_BEACH_VULCAN_II_PID)),
    (Some(TURTLE_BEACH_VID), Some(TURTLE_BEACH_VULCAN_II_TKL_PID)),
    (Some(TURTLE_BEACH_VID), Some(TURTLE_BEACH_VULCAN_II_TKL_PRO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_BURST_CORE_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_BURST_PRO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_BURST_PRO_AIR_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_AIMO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_AIMO_16K_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_PRO_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_PRO_AIR_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_PRO_AIR_WIRED_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_XP_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KONE_XTD_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_KOVA_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_SENSE_AIMO_MID_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_SENSE_AIMO_XXL_PID)),
    (Some(ROCCAT_VID), Some(ROCCAT_ELO_PID)),
];

const VULCAN_II_MINI_SLOT_MAP: [u8; 69] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
    18, 19, 20, 21, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33,
    34, 35, 36, 37, 38, 39, 40, 42, 43, 45, 46, 48, 49, 50, 51,
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 64, 65, 66, 68,
    70, 71, 72, 73, 74, 75, 76,
];

// -------------------------------------------------------------------------
// 1. Roccat Vulcan / Magma / Pyro Keyboard (dual-interface)
// -------------------------------------------------------------------------

pub struct RoccatVulcanKeyboardController {
    dev_ctrl: Box<dyn HidTransport>,
    dev_led: Box<dyn HidTransport>,
    pid: u16,
    ver_major: u8,
    ver_minor: u8,
    state: ControllerState,
}

impl RoccatVulcanKeyboardController {
    pub fn open(
        dev_ctrl: Box<dyn HidTransport>,
        dev_led: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        name: &str,
    ) -> Result<Self> {
        let pid = info.product_id;
        let is_v2 = matches!(
            pid,
            ROCCAT_PYRO_PID
                | ROCCAT_MAGMA_PID
                | ROCCAT_MAGMA_MINI_PID
                | ROCCAT_VULCAN_PRO_PID
                | ROCCAT_VULCAN_TKL_PRO_PID
                | ROCCAT_VULCAN_II_PID
                | ROCCAT_VULCAN_II_MINI_PID
                | ROCCAT_VULCAN_II_MAX_PID
                | TURTLE_BEACH_VULCAN_II_PID
                | TURTLE_BEACH_VULCAN_II_TKL_PRO_PID
        );
        let (pkt_len, rep_id) = if is_v2 { (9, 0x09) } else { (8, 0x0F) };
        let mut buf = vec![0u8; pkt_len];
        buf[0] = rep_id;
        let res = dev_ctrl.get_feature_report(&mut buf).unwrap_or(0);
        let ver_major = buf[2] / 100;
        let ver_minor = buf[2] % 100;
        let version = format!("{}.{:02}", ver_major, ver_minor);

        let raw_layout = if pid == ROCCAT_MAGMA_PID || pid == ROCCAT_MAGMA_MINI_PID {
            ROCCAT_VULCAN_LAYOUT_US
        } else if res >= 7 {
            buf[6]
        } else {
            ROCCAT_VULCAN_LAYOUT_US
        };
        let layout_key = match raw_layout {
            ROCCAT_VULCAN_LAYOUT_DE | ROCCAT_VULCAN_LAYOUT_UK | ROCCAT_VULCAN_LAYOUT_FR => {
                ROCCAT_VULCAN_LAYOUT_UK
            }
            ROCCAT_VULCAN_LAYOUT_JP => ROCCAT_VULCAN_LAYOUT_JP,
            _ => ROCCAT_VULCAN_LAYOUT_US,
        };

        let layout_info = match pid {
            ROCCAT_VULCAN_100_AIMO_PID | ROCCAT_VULCAN_120_AIMO_PID => {
                get_roccatvulcan120aimolayouts(layout_key)
            }
            ROCCAT_VULCAN_TKL_PID | ROCCAT_VULCAN_TKL_PRO_PID | TURTLE_BEACH_VULCAN_II_TKL_PID => {
                get_roccatvulcantkllayouts(layout_key)
            }
            TURTLE_BEACH_VULCAN_II_TKL_PRO_PID => get_turtlebeachvulcaniitklprolayouts(layout_key),
            ROCCAT_VULCAN_PRO_PID | ROCCAT_PYRO_PID => get_roccatpyrolayouts(layout_key),
            ROCCAT_VULCAN_II_PID | TURTLE_BEACH_VULCAN_II_PID => {
                get_roccatvulcaniilayouts(layout_key)
            }
            ROCCAT_VULCAN_II_MAX_PID => get_roccatvulcaniimaxlayouts(layout_key),
            ROCCAT_VULCAN_II_MINI_PID => get_roccatvulcaniiminilayouts(layout_key),
            ROCCAT_MAGMA_PID | ROCCAT_MAGMA_MINI_PID => get_roccatmagmalayouts(layout_key),
            _ => get_roccatvulcan120aimolayouts(layout_key),
        };

        let kb_size = if pid == ROCCAT_VULCAN_II_MAX_PID {
            layout_info.size.saturating_sub(40)
        } else {
            layout_info.size
        };

        let mut zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            start_idx: 0,
            leds_count: kb_size as u32,
            leds_min: kb_size as u32,
            leds_max: kb_size as u32,
            matrix_map: Some(MatrixMap {
                height: layout_info.rows,
                width: layout_info.cols,
                map: layout_info.matrix_map.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];
        if pid == ROCCAT_VULCAN_II_MAX_PID {
            for (zname, count) in [
                ("F-Key Indicators", 15u32),
                ("Nav Cluster Indicators", 3),
                ("Num Lock Indicator", 1),
                ("Nav Cluster Indicators 2", 3),
                ("Caps Lock Indicator", 1),
                ("Win Key Indicator", 1),
                ("Palm Rest", 16),
            ] {
                zones.push(Zone {
                    name: zname.to_string(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: count,
                    leds_min: count,
                    leds_max: count,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
            }
        }

        let leds = layout_info
            .led_names
            .iter()
            .map(|l| Led {
                name: l.name.to_string(),
                value: u32::from(l.id),
            })
            .collect();

        let mut direct_flags = ModeFlags::HAS_PER_LED_COLOR;
        let mut direct_bright = 0;
        let mut direct_bmin = 0;
        let mut direct_bmax = 0;
        if pid != ROCCAT_VULCAN_120_AIMO_PID && pid != ROCCAT_VULCAN_100_AIMO_PID {
            direct_flags |= ModeFlags::HAS_BRIGHTNESS;
            direct_bright = 0x45;
            direct_bmin = 1;
            direct_bmax = 0x45;
        }

        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x0B,
                flags: direct_flags,
                color_mode: ModeColorMode::PerLed,
                brightness_min: direct_bmin,
                brightness_max: direct_bmax,
                brightness: direct_bright,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 0x45,
                brightness: 0x45,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: 0x0A,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                speed_min: 1,
                speed_max: 0x0B,
                speed: 6,
                brightness_min: 1,
                brightness_max: 0x45,
                brightness: 0x45,
                ..Default::default()
            },
            Mode {
                name: "Default".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                brightness_min: 1,
                brightness_max: 0x45,
                brightness: 0x45,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Roccat".to_string(),
            description: "Roccat Vulcan Keyboard Device".to_string(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        let mut ctrl = Self {
            dev_ctrl,
            dev_led,
            pid,
            ver_major,
            ver_minor,
            state,
        };
        let _ = ctrl.device_update_mode();
        let _ = ctrl.device_update_leds();
        Ok(ctrl)
    }

    fn is_big_endian_direct(&self) -> bool {
        if self.pid == ROCCAT_VULCAN_II_MINI_PID {
            false
        } else {
            self.ver_major >= 1 && self.ver_minor >= 16
        }
    }

    fn enable_direct(&self, on: bool) -> Result<()> {
        let is_v2 = matches!(
            self.pid,
            ROCCAT_PYRO_PID
                | ROCCAT_MAGMA_PID
                | ROCCAT_MAGMA_MINI_PID
                | ROCCAT_VULCAN_PRO_PID
                | ROCCAT_VULCAN_TKL_PRO_PID
                | ROCCAT_VULCAN_II_PID
                | ROCCAT_VULCAN_II_MINI_PID
                | ROCCAT_VULCAN_II_MAX_PID
                | TURTLE_BEACH_VULCAN_II_PID
                | TURTLE_BEACH_VULCAN_II_TKL_PRO_PID
        );
        if is_v2 {
            self.dev_ctrl.send_feature_report(&[0x0E, 0x05, u8::from(on), 0x00, 0x00])
        } else {
            self.dev_ctrl.send_feature_report(&[0x15, 0x00, u8::from(on)])
        }
    }

    fn wait_until_ready(&self) {
        let len = match self.pid {
            ROCCAT_PYRO_PID
            | ROCCAT_MAGMA_PID
            | ROCCAT_MAGMA_MINI_PID
            | ROCCAT_VULCAN_PRO_PID
            | ROCCAT_VULCAN_TKL_PRO_PID => 4,
            _ => 3,
        };
        let mut buf = vec![0u8; len];
        buf[0] = 0x04;
        for i in 0..20 {
            if self.dev_ctrl.get_feature_report(&mut buf).is_err() || buf[1] == 1 {
                break;
            }
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }

    fn send_colors(&self) -> Result<()> {
        let (pkt_len, col_len, proto_ver) = match self.pid {
            ROCCAT_MAGMA_PID | ROCCAT_MAGMA_MINI_PID => (64usize, 5usize, 2u8),
            ROCCAT_PYRO_PID => (378, 1, 2),
            ROCCAT_VULCAN_PRO_PID | ROCCAT_VULCAN_TKL_PRO_PID => (384, 12, 2),
            ROCCAT_VULCAN_II_PID | TURTLE_BEACH_VULCAN_II_PID => (396, 1, 2),
            ROCCAT_VULCAN_II_MAX_PID => (567, 1, 2),
            ROCCAT_VULCAN_II_MINI_PID => (345, 1, 2),
            TURTLE_BEACH_VULCAN_II_TKL_PRO_PID => (320, 1, 2),
            _ => (436, 12, 1),
        };
        let pkt_num = pkt_len.div_ceil(64);
        let mut bufs = vec![vec![0u8; 65]; pkt_num];
        if proto_ver > 1 {
            for (i, b) in bufs.iter_mut().enumerate() {
                b[1] = 0xA1;
                b[2] = (i + 1) as u8;
            }
        } else {
            bufs[0][1] = 0xA1;
            bufs[0][2] = 0x01;
        }
        let hdr_len = if pkt_len > 255 { 4usize } else { 3usize };
        if hdr_len == 3 {
            bufs[0][3] = pkt_len as u8;
        } else if self.is_big_endian_direct() {
            bufs[0][3] = ((pkt_len >> 8) & 0xFF) as u8;
            bufs[0][4] = (pkt_len & 0xFF) as u8;
        } else {
            bufs[0][3] = (pkt_len & 0xFF) as u8;
            bufs[0][4] = ((pkt_len >> 8) & 0xFF) as u8;
        }
        let data_len_pkt = 64 - hdr_len;
        let hw_leds = self.state.leds.iter().map(|l| l.value).max().unwrap_or(0) as usize + 1;

        for (i, led) in self.state.leds.iter().enumerate() {
            let c = self.state.colors[i];
            if self.pid == TURTLE_BEACH_VULCAN_II_TKL_PRO_PID {
                let idx = led.value as usize;
                if idx >= hw_leds {
                    continue;
                }
                for (ch, val) in [c.r(), c.g(), c.b()].into_iter().enumerate() {
                    let pos = idx + ch * hw_leds;
                    let p = pos / data_len_pkt;
                    let b = pos % data_len_pkt;
                    if p < bufs.len() {
                        bufs[p][b + hdr_len + 1] = val;
                    }
                }
            } else {
                let mut idx = led.value as usize;
                if self.pid == ROCCAT_VULCAN_II_MINI_PID {
                    if idx >= VULCAN_II_MINI_SLOT_MAP.len() {
                        continue;
                    }
                    idx = usize::from(VULCAN_II_MINI_SLOT_MAP[idx]);
                }
                let col = idx / col_len;
                let row = idx % col_len;
                if proto_ver == 1 {
                    let mut off = col * 3 * col_len + row + hdr_len;
                    for val in [c.r(), c.g(), c.b()] {
                        if off / 64 < bufs.len() {
                            bufs[off / 64][off % 64 + 1] = val;
                        }
                        off += col_len;
                    }
                } else {
                    let mut off = col * 3 * col_len + row;
                    for val in [c.r(), c.g(), c.b()] {
                        if off / data_len_pkt < bufs.len() {
                            bufs[off / data_len_pkt][off % data_len_pkt + hdr_len + 1] = val;
                        }
                        off += col_len;
                    }
                }
            }
        }
        for b in &bufs {
            self.dev_led.write(b)?;
        }
        let mut tmp = [0u8; 65];
        let _ = self.dev_led.read_timeout(&mut tmp, 10);
        Ok(())
    }
}

impl RgbController for RoccatVulcanKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0x0B {
            self.send_colors()
        } else {
            self.device_update_mode()
        }
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let speed = if mode.speed == 0 { 6 } else { mode.speed as u8 };
        let bright = if mode.brightness == 0 { 0x45 } else { mode.brightness as u8 };
        let (proto_ver, pkt_len, col_len) = match self.pid {
            ROCCAT_PYRO_PID => (2u8, 365usize, 1usize),
            ROCCAT_MAGMA_PID | ROCCAT_MAGMA_MINI_PID => (2, 26, 5),
            ROCCAT_VULCAN_PRO_PID | ROCCAT_VULCAN_TKL_PRO_PID => (2, 371, 12),
            ROCCAT_VULCAN_II_PID | TURTLE_BEACH_VULCAN_II_PID => (2, 377, 1),
            ROCCAT_VULCAN_II_MAX_PID => (2, 542, 1),
            ROCCAT_VULCAN_II_MINI_PID => (2, 332, 1),
            TURTLE_BEACH_VULCAN_II_TKL_PRO_PID => (2, 284, 1),
            _ => (1, 443, 12),
        };
        let mut buf = vec![0u8; pkt_len];
        let hdr_len = if pkt_len > 255 { 2usize } else { 1usize };
        buf[0] = if proto_ver == 1 { 0x0D } else { 0x11 };
        if hdr_len == 1 {
            buf[1] = pkt_len as u8;
        } else {
            buf[1] = (pkt_len % 256) as u8;
            buf[2] = (pkt_len / 256) as u8;
        }
        let off = hdr_len + 1;
        buf[off + 1] = mode.value as u8;
        buf[off + 2] = speed;
        if proto_ver == 1 {
            buf[off + 4] = bright;
        } else {
            buf[off + 3] = bright;
        }
        if self.pid == ROCCAT_VULCAN_II_MINI_PID {
            buf[off] = 0x02;
            buf[off + 4] = 0xFB;
        } else if self.pid == TURTLE_BEACH_VULCAN_II_TKL_PRO_PID {
            buf[off] = 0x03;
            buf[off + 4] = 0x0B;
            buf[off + 5] = 0x01;
        }
        if mode.value == 0x01 {
            let hw_leds = self.state.leds.iter().map(|l| l.value).max().unwrap_or(0) as usize + 1;
            for (i, led) in self.state.leds.iter().enumerate() {
                let c = self.state.colors[i];
                if self.pid == TURTLE_BEACH_VULCAN_II_TKL_PRO_PID {
                    let idx = led.value as usize;
                    if idx < hw_leds {
                        let pb = 9 + idx + 2 * hw_leds;
                        if pb < pkt_len - 2 {
                            buf[9 + idx] = c.r();
                            buf[9 + idx + hw_leds] = c.g();
                            buf[pb] = c.b();
                        }
                    }
                } else {
                    let mut idx = led.value as usize;
                    if self.pid == ROCCAT_VULCAN_II_MINI_PID {
                        if idx >= VULCAN_II_MINI_SLOT_MAP.len() {
                            continue;
                        }
                        idx = usize::from(VULCAN_II_MINI_SLOT_MAP[idx]);
                    }
                    let pos = (idx / col_len) * 3 * col_len + (idx % col_len) + 9;
                    if pos + 2 * col_len < pkt_len - 2 {
                        buf[pos] = c.r();
                        buf[pos + col_len] = c.g();
                        buf[pos + 2 * col_len] = c.b();
                    }
                }
            }
        }
        let sum: u32 = buf[..pkt_len - 2].iter().map(|&b| u32::from(b)).sum();
        buf[pkt_len - 2] = (sum & 0xFF) as u8;
        buf[pkt_len - 1] = ((sum >> 8) & 0xFF) as u8;
        self.dev_ctrl.send_feature_report(&buf)?;
        self.wait_until_ready();
        self.enable_direct(mode.value == 0x0B)?;
        self.wait_until_ready();
        Ok(())
    }
}

// -------------------------------------------------------------------------
// 2. Roccat Horde Aimo
// -------------------------------------------------------------------------

pub struct RoccatHordeAimoController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatHordeAimoController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let _ = transport.send_feature_report(&[0x13, 0x08, 0x01, 0, 0, 0, 0, 0]);
        let leds = (0..6)
            .map(|i| Led {
                name: format!("LED {}", i + 1),
                value: i,
            })
            .collect();
        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Roccat".to_string(),
            description: "Roccat Horde Aimo Keyboard Device".to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::empty(),
            modes: vec![Mode {
                name: "Direct".to_string(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Keyboard".to_string(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 6,
                leds_min: 6,
                leds_max: 6,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for RoccatHordeAimoController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 24];
        buf[0] = 0x18;
        buf[1] = 24;
        buf[2] = 0xFF;
        buf[3] = 0xFF;
        for i in 0..6 {
            let c = self.state.colors[i];
            buf[4 + i * 3] = c.r();
            buf[5 + i * 3] = c.g();
            buf[6 + i * 3] = c.b();
        }
        let crc: u32 = buf[..22].iter().map(|&b| u32::from(b)).sum();
        buf[22] = (crc & 0xFF) as u8;
        buf[23] = ((crc >> 8) & 0xFF) as u8;
        self.transport.send_feature_report(&buf)?;
        let mut r = [0u8; 3];
        let _ = self.transport.get_feature_report(&mut r);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_mode(&mut self) -> Result<()> { Ok(()) }
}

// -------------------------------------------------------------------------
// 3. Roccat Burst Core / Burst Pro / Kone Pro
// -------------------------------------------------------------------------

pub struct RoccatBurstController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    flash_len: usize,
    color_stride: usize,
    color_start: usize,
}

impl RoccatBurstController {
    pub fn open_burst(
        transport: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        name: &str,
        leds_count: u32,
    ) -> Result<Self> {
        Self::open_inner(transport, info, name, leds_count, false)
    }

    pub fn open_kone_pro(
        transport: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        name: &str,
    ) -> Result<Self> {
        Self::open_inner(transport, info, name, 2, true)
    }

    fn open_inner(
        transport: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        name: &str,
        leds_count: u32,
        is_kone_pro: bool,
    ) -> Result<Self> {
        let _ = transport.send_feature_report(&[0x0E, 0x06, 0x01, 0x01, 0x00, 0xFF]);
        let nc = leds_count as usize;
        let speed_def = if is_kone_pro { 5 } else { 1 };
        let mk = |n: &str, v: i32, has_speed: bool, has_col: bool| Mode {
            name: n.to_string(),
            value: v,
            flags: ModeFlags::AUTOMATIC_SAVE
                | ModeFlags::HAS_BRIGHTNESS
                | if has_speed { ModeFlags::HAS_SPEED } else { ModeFlags::empty() }
                | if has_col { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() },
            color_mode: if has_col { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            brightness_max: 0xFF,
            brightness: 0xFF,
            speed_min: 1,
            speed_max: 0x0B,
            speed: speed_def,
            colors_min: if has_col { leds_count } else { 0 },
            colors_max: if has_col { leds_count } else { 0 },
            colors: vec![RgbColor::BLACK; if has_col { nc } else { 0 }],
            ..Default::default()
        };
        let modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk("Static", 0x01, false, true),
            mk("Rainbow", 0x0A, true, false),
            mk("HeartBeat", 0x04, true, true),
            mk("Breathing", 0x03, true, true),
            mk("Blinking", 0x02, true, true),
        ];
        let led_names = if is_kone_pro {
            ["Left Button", "Right Button"]
        } else {
            ["Scroll Wheel", "Logo"]
        };
        let leds = (0..nc)
            .map(|i| Led {
                name: led_names[i].to_string(),
                value: i as u32,
            })
            .collect();
        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Roccat".to_string(),
            description: if is_kone_pro {
                "Roccat Kone Pro Mouse Device"
            } else {
                "Roccat Burst Mouse Device"
            }
            .to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".to_string(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count,
                leds_min: leds_count,
                leds_max: leds_count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self {
            transport,
            state,
            flash_len: if is_kone_pro { 69 } else { 63 },
            color_stride: if is_kone_pro { 5 } else { 10 },
            color_start: if is_kone_pro { 0x24 } else { 36 },
        })
    }
}

impl RgbController for RoccatBurstController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == 0 {
            let mut buf = [0u8; 11];
            buf[0] = 0x0D;
            buf[1] = 0x0B;
            for (i, &c) in self.state.colors.iter().take(2).enumerate() {
                buf[2 + i * 3] = c.r();
                buf[3 + i * 3] = c.g();
                buf[4 + i * 3] = c.b();
            }
            self.transport.send_feature_report(&buf)
        } else {
            let mut buf = vec![0u8; self.flash_len];
            buf[0] = 0x06;
            let _ = self.transport.get_feature_report(&mut buf);
            buf[0] = 0x06;
            buf[1] = self.flash_len as u8;
            buf[3] = 0x06;
            buf[4] = 0x06;
            buf[5] = 0x1F;
            buf[30] = mode.value as u8;
            buf[31] = if mode.flags.contains(ModeFlags::HAS_SPEED) {
                mode.speed as u8
            } else {
                0xFF
            };
            buf[32] = mode.brightness as u8;
            if self.flash_len == 63 {
                buf[34] = 0xFF;
            }
            if mode.color_mode == ModeColorMode::ModeSpecific {
                buf[36] = 0x14;
                buf[37] = 0xFF;
                for (i, &c) in mode.colors.iter().enumerate() {
                    if self.color_stride == 5 {
                        buf[self.color_start + 5 * i] = 0x14;
                        buf[self.color_start + 5 * i + 1] = 0xFF;
                        buf[self.color_start + 5 * i + 2] = c.r();
                        buf[self.color_start + 5 * i + 3] = c.g();
                        buf[self.color_start + 5 * i + 4] = c.b();
                    } else {
                        buf[38 + 10 * i] = c.r();
                        buf[39 + 10 * i] = c.g();
                        buf[40 + 10 * i] = c.b();
                    }
                }
            } else if self.flash_len == 69 {
                for i in 0..self.state.leds.len() {
                    buf[self.color_start + 5 * i] = 0x14;
                    buf[self.color_start + 5 * i + 1..self.color_start + 5 * i + 5].fill(0);
                }
            } else {
                for i in 0..self.state.leds.len() {
                    buf[38 + 10 * i] = 0xF4;
                    buf[39 + 10 * i] = 0x00;
                    buf[40 + 10 * i] = 0x00;
                }
            }
            if self.flash_len == 69 {
                buf[0x2E] = 0x14;
                buf[0x2F] = 0xFF;
            }
            let crc: u32 = buf[..self.flash_len - 2].iter().map(|&b| u32::from(b)).sum();
            buf[self.flash_len - 2] = (crc & 0xFF) as u8;
            buf[self.flash_len - 1] = ((crc >> 8) & 0xFF) as u8;
            self.transport.send_feature_report(&buf)?;
            self.transport.send_feature_report(&[0x0E, 0x06, 0x01, 0x00, 0x00, 0xFF])
        }
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0 {
            self.transport.send_feature_report(&[0x0E, 0x06, 0x01, 0x01, 0x00, 0xFF])
        } else {
            self.device_update_leds()
        }
    }
}

// -------------------------------------------------------------------------
// 4. Roccat Burst Pro Air
// -------------------------------------------------------------------------

pub struct RoccatBurstProAirController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatBurstProAirController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mk = |n: &str, v: i32, has_speed: bool| Mode {
            name: n.to_string(),
            value: v,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_BRIGHTNESS
                | if has_speed { ModeFlags::HAS_SPEED } else { ModeFlags::empty() },
            color_mode: ModeColorMode::PerLed,
            brightness_max: 0xFF,
            brightness: 0xFF,
            speed_max: if has_speed { 0x0B } else { 0 },
            ..Default::default()
        };
        let leds = ["Scroll Wheel", "Logo", "Left button", "Right button"]
            .iter()
            .enumerate()
            .map(|(i, n)| Led { name: (*n).to_string(), value: i as u32 })
            .collect();
        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Roccat".to_string(),
            description: "Roccat Burst Pro Air Mouse Device".to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes: vec![
                mk("Direct", 1, false),
                mk("Blink", 2, true),
                mk("Breathing", 3, true),
                mk("Wave", 4, true),
            ],
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".to_string(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 4,
                leds_min: 4,
                leds_max: 4,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for RoccatBurstProAirController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 30];
        buf[0..5].copy_from_slice(&[0x06, 0x01, 0x4C, 0x06, 0x14]);
        for (i, &c) in self.state.colors.iter().take(4).enumerate() {
            buf[5 + 5 * i] = (i + 1) as u8;
            buf[6 + 5 * i] = 0xFF;
            buf[7 + 5 * i] = c.r();
            buf[8 + 5 * i] = c.g();
            buf[9 + 5 * i] = c.b();
        }
        self.transport.send_feature_report(&buf)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let mut buf = [0u8; 30];
        buf[0..9].copy_from_slice(&[
            0x06, 0x01, 0x4C, 0x06, 0x06, m.value as u8, m.speed as u8, m.brightness as u8, 0x0F,
        ]);
        self.transport.send_feature_report(&buf)
    }
}

// -------------------------------------------------------------------------
// 5. Roccat Kone Aimo / Kone Aimo 16K
// -------------------------------------------------------------------------

pub struct RoccatKoneAimoController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatKoneAimoController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mut tmp = [0u8; 3];
        let _ = transport.get_feature_report(&mut tmp);
        let _ = transport.send_feature_report(&[0x0E, 0x06, 0x01, 0x01, 0x00, 0xFF]);

        let zones = vec![
            Zone { name: "Scroll Wheel".into(), zone_type: ZoneType::Single, start_idx: 0, leds_count: 1, leds_min: 1, leds_max: 1, matrix_map: None, segments: Vec::new(), flags: 0 },
            Zone { name: "Strip left".into(), zone_type: ZoneType::Linear, start_idx: 1, leds_count: 4, leds_min: 4, leds_max: 4, matrix_map: None, segments: Vec::new(), flags: 0 },
            Zone { name: "Strip right".into(), zone_type: ZoneType::Linear, start_idx: 5, leds_count: 4, leds_min: 4, leds_max: 4, matrix_map: None, segments: Vec::new(), flags: 0 },
            Zone { name: "Lower left".into(), zone_type: ZoneType::Single, start_idx: 9, leds_count: 1, leds_min: 1, leds_max: 1, matrix_map: None, segments: Vec::new(), flags: 0 },
            Zone { name: "Lower right".into(), zone_type: ZoneType::Single, start_idx: 10, leds_count: 1, leds_min: 1, leds_max: 1, matrix_map: None, segments: Vec::new(), flags: 0 },
        ];
        let mut leds = vec![Led { name: "Wheel LED".into(), value: 1 }];
        for i in 1..=4 {
            leds.push(Led { name: format!("Strip left LED {}", i), value: 2 });
        }
        for i in 1..=4 {
            leds.push(Led { name: format!("Strip right LED {}", i), value: 3 });
        }
        leds.push(Led { name: "Lower left LED".into(), value: 4 });
        leds.push(Led { name: "Lower right LED".into(), value: 5 });

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Roccat".to_string(),
            description: "Roccat Kone Aimo Mouse Device".to_string(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for RoccatKoneAimoController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 46];
        buf[0] = 0x0D;
        buf[1] = 0x2E;
        for (i, &c) in self.state.colors.iter().take(11).enumerate() {
            let idx = 2 + i * 4;
            buf[idx] = c.r();
            buf[idx + 1] = c.g();
            buf[idx + 2] = c.b();
        }
        self.transport.send_feature_report(&buf)?;
        let mut r = [0u8; 3];
        let _ = self.transport.get_feature_report(&mut r);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_mode(&mut self) -> Result<()> { Ok(()) }
}

// -------------------------------------------------------------------------
// 6. Roccat Kone Pro Air
// -------------------------------------------------------------------------

pub struct RoccatKoneProAirController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatKoneProAirController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mk = |n: &str, v: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags,
            color_mode: cm,
            brightness_max: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0x64 } else { 0 },
            brightness: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0x64 } else { 0 },
            speed_min: if flags.contains(ModeFlags::HAS_SPEED) { 1 } else { 0 },
            speed_max: if flags.contains(ModeFlags::HAS_SPEED) { 0x0B } else { 0 },
            speed: if flags.contains(ModeFlags::HAS_SPEED) { 5 } else { 0 },
            ..Default::default()
        };
        let fl = ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS;
        let modes = vec![
            mk("Direct", 0x09, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            mk("Off", 0x00, ModeFlags::AUTOMATIC_SAVE, ModeColorMode::None),
            mk("Static", 0x01, fl, ModeColorMode::PerLed),
            mk("Rainbow Wave", 0x06, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::None),
            mk("Heartbeat", 0x05, fl | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Breathing", 0x02, fl | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Flashing", 0x08, fl | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Battery", 0x0A, ModeFlags::AUTOMATIC_SAVE, ModeColorMode::None),
        ];
        let mut state = ControllerState {
            name: name.into(),
            vendor: "Roccat".into(),
            description: "Roccat Kone Pro Air Mouse Device".into(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 2,
                leds_min: 2,
                leds_max: 2,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![
                Led { name: "Left Button".into(), value: 0 },
                Led { name: "Right Button".into(), value: 1 },
            ],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }

    fn send_rgb(&self, direct: bool, mode_val: u8, speed: u8, bright: u8) -> Result<()> {
        let mut buf = [0u8; 16];
        buf[1] = 0x10;
        buf[2] = if direct { 0x10 } else { 0x50 };
        buf[3] = 0x0B;
        buf[4] = u8::from(!direct);
        buf[5] = mode_val;
        buf[6] = 0x64;
        buf[7] = 0x64;
        buf[8] = bright;
        buf[9] = speed;
        for (i, &c) in self.state.colors.iter().take(2).enumerate() {
            buf[10 + 3 * i] = c.r();
            buf[11 + 3 * i] = c.g();
            buf[12 + 3 * i] = c.b();
        }
        self.transport.write(&buf)?;
        Ok(())
    }
}

impl RgbController for RoccatKoneProAirController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value == 0x09 {
            self.send_rgb(true, 0x09, 0x0B, 0x64)
        } else {
            let _ = self.transport.write(&[0x00, 0x90, 0x00, 0x04, 0x00, 0x18, 0x25, 0x51, 0x32]);
            let mut active = [0u8; 42];
            for _ in 0..8 {
                let n = self.transport.read_timeout(&mut active, 20).unwrap_or(0);
                if n == 0 || (active[0] == 0x90 && active[2] == 0x26) {
                    break;
                }
            }
            let mut w = [0u8; 25];
            w[1] = 0x10;
            w[2] = 0x50;
            w[3] = 0x14;
            w[5..24].copy_from_slice(&active[10..29]);
            w[24] = active[41];
            self.transport.write(&w)?;
            let sp = if m.flags.contains(ModeFlags::HAS_SPEED) { m.speed as u8 } else { 0x0B };
            let br = if m.flags.contains(ModeFlags::HAS_BRIGHTNESS) { m.brightness as u8 } else { 0x64 };
            self.send_rgb(false, m.value as u8, sp, br)
        }
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_mode(&mut self) -> Result<()> {
        if !self.state.modes[self.state.active_mode].flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
            self.device_update_leds()
        } else {
            Ok(())
        }
    }
}

// -------------------------------------------------------------------------
// 7. Roccat Kone XP
// -------------------------------------------------------------------------

pub struct RoccatKoneXpController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatKoneXpController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mut ver_buf = [0u8; 9];
        ver_buf[0] = 0x09;
        let version = if transport.get_feature_report(&mut ver_buf).is_ok() {
            format!("{}.{:02}", ver_buf[2] / 100, ver_buf[2] % 100)
        } else {
            "Unknown".into()
        };

        let mk = |n: &str, v: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags,
            color_mode: cm,
            brightness_max: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0xFF } else { 0 },
            brightness: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0xFF } else { 0 },
            speed_min: if flags.contains(ModeFlags::HAS_SPEED) { 0x0B } else { 0 },
            speed_max: if flags.contains(ModeFlags::HAS_SPEED) { 0x01 } else { 0 },
            speed: if flags.contains(ModeFlags::HAS_SPEED) { 6 } else { 0 },
            ..Default::default()
        };
        let modes = vec![
            mk("Direct", 0x0B, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            mk("Off", 0x00, ModeFlags::AUTOMATIC_SAVE, ModeColorMode::None),
            mk("Static", 0x01, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, ModeColorMode::PerLed),
            mk("Rainbow", 0x0A, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::None),
            mk("Blinking", 0x02, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Breathing", 0x03, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Heartbeat", 0x04, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Photon FX", 0x05, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, ModeColorMode::None),
            mk("Default", 0x09, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, ModeColorMode::None),
        ];

        let mut leds = Vec::with_capacity(20);
        for i in 1..=9 { leds.push(Led { name: format!("Left LED {}", i), value: (i - 1) as u32 }); }
        for i in 1..=9 { leds.push(Led { name: format!("Right LED {}", i), value: (i + 8) as u32 }); }
        leds.push(Led { name: "Scrollwheel LED".into(), value: 18 });
        leds.push(Led { name: "DPI button LED".into(), value: 19 });

        let mut state = ControllerState {
            name: name.into(),
            vendor: "Roccat".into(),
            description: "Roccat Kone XP Mouse Device".into(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![
                Zone { name: "Left".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 9, leds_min: 9, leds_max: 9, matrix_map: None, segments: Vec::new(), flags: 0 },
                Zone { name: "Right".into(), zone_type: ZoneType::Linear, start_idx: 9, leds_count: 9, leds_min: 9, leds_max: 9, matrix_map: None, segments: Vec::new(), flags: 0 },
                Zone { name: "Scrollwheel".into(), zone_type: ZoneType::Single, start_idx: 18, leds_count: 1, leds_min: 1, leds_max: 1, matrix_map: None, segments: Vec::new(), flags: 0 },
                Zone { name: "DPI button".into(), zone_type: ZoneType::Single, start_idx: 19, leds_count: 1, leds_min: 1, leds_max: 1, matrix_map: None, segments: Vec::new(), flags: 0 },
            ],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }

    fn wait_ready(&self) {
        let mut buf = [0u8; 4];
        buf[0] = 0x04;
        for _ in 0..8 {
            if self.transport.get_feature_report(&mut buf).is_err() || buf[1] == 1 {
                break;
            }
        }
    }
}

impl RgbController for RoccatKoneXpController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0x0B {
            let mut buf = [0u8; 0x7A];
            buf[0] = 0x0D;
            buf[1] = 0x7A;
            for (i, &c) in self.state.colors.iter().take(20).enumerate() {
                buf[2 + i * 6] = c.r();
                buf[3 + i * 6] = c.g();
                buf[4 + i * 6] = c.b();
                buf[5 + i * 6] = 0xFF;
                buf[6 + i * 6] = 0xFF;
                buf[7 + i * 6] = 0xFF;
            }
            self.transport.send_feature_report(&buf)
        } else {
            self.device_update_mode()
        }
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let sel = &self.state.modes[self.state.active_mode];
        let mut buf = [0u8; 0xAE];
        buf[0] = 0x06;
        let _ = self.transport.get_feature_report(&mut buf);
        buf[0] = 0x06;
        buf[1] = 0xAE;
        buf[0x1E] = sel.value as u8;
        buf[0x1F] = sel.speed as u8;
        buf[0x20] = if sel.value == 0x0B { 0xFF } else { sel.brightness as u8 };
        for (i, &c) in self.state.colors.iter().take(20).enumerate() {
            buf[0x25 + i * 6] = 0xFF;
            buf[0x26 + i * 6] = c.r();
            buf[0x27 + i * 6] = c.g();
            buf[0x28 + i * 6] = c.b();
        }
        buf[0xA3] &= !0x80;
        let total: u32 = buf[..0xAE - 2].iter().map(|&b| u32::from(b)).sum();
        buf[0xAE - 2] = (total & 0xFF) as u8;
        buf[0xAE - 1] = ((total >> 8) & 0xFF) as u8;
        self.transport.send_feature_report(&buf)?;
        self.wait_ready();
        self.transport.send_feature_report(&[0x0E, 0x06, 0x01, u8::from(sel.value == 0x0B), 0x00, 0xFF])?;
        self.wait_ready();
        Ok(())
    }
}

// -------------------------------------------------------------------------
// 8. Roccat Kone XTD
// -------------------------------------------------------------------------

pub struct RoccatKoneXtdController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
    direct_active: bool,
}

impl RoccatKoneXtdController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mut info_buf = [0u8; 6];
        info_buf[0] = 0x09;
        let version = if transport.get_feature_report(&mut info_buf).unwrap_or(0) > 2 {
            format!("{:.2}", f64::from(info_buf[2]) / 100.0)
        } else {
            String::new()
        };
        let mk_sp = |n: &str, v: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags,
            color_mode: cm,
            speed_min: 1,
            speed_max: 3,
            speed: 2,
            ..Default::default()
        };
        let modes = vec![
            Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
            Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() },
            mk_sp("Flashing", 2, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, ModeColorMode::PerLed),
            mk_sp("Breathing", 3, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, ModeColorMode::PerLed),
            mk_sp("Heartbeat", 4, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, ModeColorMode::PerLed),
            mk_sp("Spectrum Cycle", 5, ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, ModeColorMode::None),
            Mode { name: "Rainbow Wave".into(), value: 6, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD | ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::None, speed_min: 1, speed_max: 3, speed: 2, direction: ModeDirection::Up, ..Default::default() },
            Mode { name: "Off".into(), value: 7, flags: ModeFlags::AUTOMATIC_SAVE, ..Default::default() },
        ];
        let leds = (0..4).map(|i| Led { name: format!("LED {}", i + 1), value: i }).collect();
        let mut state = ControllerState {
            name: name.into(),
            vendor: "Roccat".into(),
            description: "Roccat Kone XTD Mouse Device".into(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone { name: "Mouse".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 4, leds_min: 4, leds_max: 4, matrix_map: None, segments: Vec::new(), flags: 0 }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state, direct_active: false })
    }

    fn send_direct(&self) -> Result<()> {
        let mut buf = [0u8; 0x10];
        buf[0] = 0x10;
        buf[1] = 0x10;
        buf[2] = 0x02;
        buf[3] = 0x01;
        for (i, &c) in self.state.colors.iter().take(4).enumerate() {
            buf[4 + i * 3] = c.r();
            buf[5 + i * 3] = c.g();
            buf[6 + i * 3] = c.b();
        }
        self.transport.send_feature_report(&buf)
    }

    fn wait_ready(&self) -> bool {
        let mut status = [0u8; 3];
        status[0] = 0x04;
        for _ in 0..8 {
            if self.transport.get_feature_report(&mut status).unwrap_or(0) < 2 {
                return false;
            }
            if status[1] != 3 {
                return status[1] == 1;
            }
        }
        false
    }
}

impl RgbController for RoccatKoneXtdController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0 {
            self.send_direct()
        } else if self.state.modes[self.state.active_mode].color_mode == ModeColorMode::PerLed {
            self.device_update_mode()
        } else {
            Ok(())
        }
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let active = self.state.modes[self.state.active_mode].clone();
        if active.value == 0 {
            self.direct_active = true;
            return self.send_direct();
        }
        if self.direct_active {
            let mut rel = [0u8; 0x10];
            rel[0] = 0x10;
            rel[1] = 0x10;
            rel[3] = 0xFF;
            let _ = self.transport.send_feature_report(&rel);
            self.direct_active = false;
        }
        let mut pbuf = [0u8; 3];
        pbuf[0] = 0x05;
        let profile = if self.transport.get_feature_report(&mut pbuf).unwrap_or(0) >= 3 { pbuf[2] } else { 0 };
        let _ = self.transport.send_feature_report(&[0x04, profile, 0x80]);
        let _ = self.wait_ready();

        let mut buf = [0u8; 0x2B];
        buf[0] = 0x06;
        let _ = self.transport.get_feature_report(&mut buf);
        buf[0] = 0x06;
        buf[1] = 0x2B;
        buf[2] = profile;
        buf[0x14] = if active.value == 7 { 0x00 } else { 0x0F };
        buf[0x15] = if active.color_mode == ModeColorMode::Random { 0x03 } else { 0x01 };
        buf[0x16] = match active.value {
            5 => 1,
            6 => match active.direction {
                ModeDirection::Left => 4,
                ModeDirection::Right => 5,
                ModeDirection::Down => 3,
                _ => 2,
            },
            _ => 0,
        };
        buf[0x17] = match active.value {
            2 => 2,
            3 => 3,
            4 => 4,
            7 => 0,
            _ => 1,
        };
        buf[0x18] = if active.flags.contains(ModeFlags::HAS_SPEED) { active.speed as u8 } else { 2 };
        for (i, &c) in self.state.colors.iter().take(4).enumerate() {
            buf[0x19 + i * 4 + 1] = c.r();
            buf[0x19 + i * 4 + 2] = c.g();
            buf[0x19 + i * 4 + 3] = c.b();
        }
        let sum: u32 = buf[..0x29].iter().map(|&b| u32::from(b)).sum();
        buf[0x29] = (sum & 0xFF) as u8;
        buf[0x2A] = ((sum >> 8) & 0xFF) as u8;
        self.transport.send_feature_report(&buf)?;
        let _ = self.wait_ready();
        Ok(())
    }
}

// -------------------------------------------------------------------------
// 9. Roccat Kova
// -------------------------------------------------------------------------

pub struct RoccatKovaController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatKovaController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let _ = transport.send_feature_report(&[4, 0x00, 0x80]);
        let mut vbuf = [0u8; 8];
        vbuf[0] = 9;
        let version = if transport.get_feature_report(&mut vbuf).is_ok() {
            format!("{:.2}", f64::from(vbuf[2]) / 100.0)
        } else {
            String::new()
        };
        let modes = vec![
            Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() },
            Mode { name: "Color Flow".into(), value: 0xFF, flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::Random, speed_min: 1, speed_max: 3, speed: 1, ..Default::default() },
            Mode { name: "Flashing".into(), value: 2, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::PerLed, speed_min: 1, speed_max: 3, speed: 1, ..Default::default() },
            Mode { name: "Breathing".into(), value: 3, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE, color_mode: ModeColorMode::PerLed, speed_min: 1, speed_max: 3, speed: 1, ..Default::default() },
            Mode { name: "Off".into(), value: 0, flags: ModeFlags::AUTOMATIC_SAVE, ..Default::default() },
        ];
        let mut state = ControllerState {
            name: name.into(),
            vendor: "Roccat".into(),
            description: "Roccat Kova Mouse Device".into(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone { name: "Mouse".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 2, leds_min: 2, leds_max: 2, matrix_map: None, segments: Vec::new(), flags: 0 }],
            leds: vec![
                Led { name: "Wheel LED".into(), value: 22 },
                Led { name: "Stripe LED".into(), value: 18 },
            ],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for RoccatKovaController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> { self.device_update_mode() }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_mode() }

    fn device_update_mode(&mut self) -> Result<()> {
        let active = &self.state.modes[self.state.active_mode];
        let is_off = active.value == 0;
        let is_flow = active.color_mode == ModeColorMode::Random || active.value == 0xFF;
        let mode_val = if active.value == 0xFF { 1 } else { active.value as u8 };

        let mut buf = [0u8; 28];
        buf[0] = 6;
        let _ = self.transport.get_feature_report(&mut buf);
        buf[0] = 6;
        buf[1] = 28;
        buf[14] |= 0b0011_0000;
        if is_off {
            buf[14] &= !0b0000_0011;
        } else {
            buf[14] |= 0b0000_0011;
            buf[16] = mode_val;
        }
        let cw = self.state.colors[0];
        let cs = self.state.colors[1];
        buf[22] = 0;
        buf[23] = cw.r();
        buf[24] = cw.g();
        buf[25] = cw.b();
        buf[18] = 0;
        buf[19] = cs.r();
        buf[20] = cs.g();
        buf[21] = cs.b();
        buf[15] = u8::from(is_flow);
        buf[17] = active.speed as u8;
        let sum: u32 = buf[..26].iter().map(|&b| u32::from(b)).sum();
        buf[26] = (sum & 0xFF) as u8;
        buf[27] = ((sum >> 8) & 0xFF) as u8;
        self.transport.send_feature_report(&buf)
    }
}

// -------------------------------------------------------------------------
// 10. Roccat Sense Aimo
// -------------------------------------------------------------------------

pub struct RoccatSenseAimoController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatSenseAimoController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mut vbuf = [0u8; 5];
        vbuf[0] = 0x01;
        let version = if transport.get_feature_report(&mut vbuf).is_ok() {
            format!("{:2X}.{:02X}", vbuf[1], vbuf[2])
        } else {
            "Unknown".into()
        };
        let mk = |n: &str, v: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags,
            color_mode: cm,
            brightness_max: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0xFF } else { 0 },
            brightness: if flags.contains(ModeFlags::HAS_BRIGHTNESS) { 0xFF } else { 0 },
            speed_min: if flags.contains(ModeFlags::HAS_SPEED) { 0xFF } else { 0 },
            speed_max: 0,
            speed: if flags.contains(ModeFlags::HAS_SPEED) { 7 } else { 0 },
            ..Default::default()
        };
        let modes = vec![
            mk("Direct", 0x0B, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            mk("Static", 0x01, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, ModeColorMode::PerLed),
            mk("Rainbow", 0x0A, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::None),
            mk("Breathing", 0x03, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Heartbeat", 0x04, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED, ModeColorMode::PerLed),
            mk("Default", 0x09, ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_BRIGHTNESS, ModeColorMode::None),
        ];
        let mut state = ControllerState {
            name: name.into(),
            vendor: "Roccat".into(),
            description: "Roccat Sense Aimo Mousepad Device".into(),
            version,
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Mousemat,
            flags: ControllerFlags::empty(),
            modes,
            active_mode: 0,
            zones: vec![Zone { name: "Mousepad".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 2, leds_min: 2, leds_max: 2, matrix_map: None, segments: Vec::new(), flags: 0 }],
            leds: vec![
                Led { name: "Mousepad left led".into(), value: 0 },
                Led { name: "Mousepad right led".into(), value: 1 },
            ],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for RoccatSenseAimoController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == 0x0B {
            let mut buf = [0u8; 9];
            buf[0] = 0x03;
            for (i, &c) in self.state.colors.iter().take(2).enumerate() {
                buf[1 + i * 4] = c.r();
                buf[2 + i * 4] = c.g();
                buf[3 + i * 4] = c.b();
                buf[4 + i * 4] = 0xFF;
            }
            self.transport.send_feature_report(&buf)
        } else {
            self.device_update_mode()
        }
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let sel = &self.state.modes[self.state.active_mode];
        let mut cur = [0u8; 19];
        cur[0] = 0x02;
        let profile = if self.transport.get_feature_report(&mut cur).is_ok() { cur[1] } else { 0 };
        let mut buf = [0u8; 19];
        buf[0] = 0x02;
        buf[1] = profile;
        for (i, &c) in self.state.colors.iter().take(2).enumerate() {
            buf[2 + i * 8] = sel.value as u8;
            buf[3 + i * 8] = sel.speed as u8;
            buf[4 + i * 8] = sel.brightness as u8;
            buf[6 + i * 8] = c.r();
            buf[7 + i * 8] = c.g();
            buf[8 + i * 8] = c.b();
            buf[9 + i * 8] = 0xFF;
        }
        self.transport.send_feature_report(&buf)
    }
}

// -------------------------------------------------------------------------
// 11. Roccat Elo 7.1
// -------------------------------------------------------------------------

pub struct RoccatEloController {
    transport: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RoccatEloController {
    pub fn open(transport: Box<dyn HidTransport>, info: &HidDeviceInfo, name: &str) -> Result<Self> {
        let mut buf = [0u8; 16];
        buf[0] = 0xFF;
        buf[1] = 0x01;
        let _ = transport.write(&buf);
        buf[1] = 0x02;
        let _ = transport.write(&buf);
        buf[1] = 0x03;
        buf[3] = 0x01;
        let _ = transport.write(&buf);
        let mut off = [0u8; 16];
        off[0] = 0xFF;
        off[1] = 0x04;
        let _ = transport.write(&off);
        buf.fill(0);
        buf[0] = 0xFF;
        buf[1] = 0x01;
        let _ = transport.write(&buf);

        let mut state = ControllerState {
            name: name.into(),
            vendor: "Roccat".into(),
            description: "Roccat Elo 7.1 Headset Device".into(),
            version: String::new(),
            serial: info.serial_number.clone(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Headset,
            flags: ControllerFlags::empty(),
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Headset".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led { name: String::new(), value: 0 }],
            colors: Vec::new(),
        };
        state.setup_colors();
        Ok(Self { transport, state })
    }
}

impl RgbController for RoccatEloController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        let mut buf = [0u8; 16];
        buf[0] = 0xFF;
        buf[1] = 0x04;
        buf[4] = c.r();
        buf[5] = c.g();
        buf[6] = c.b();
        self.transport.write(&buf)?;
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_mode(&mut self) -> Result<()> { Ok(()) }
}

// -------------------------------------------------------------------------
// Detectors (all 29 registrations)
// -------------------------------------------------------------------------

fn detect_vulcan(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    vid: u16,
    pid: u16,
    name: &'static str,
) -> Vec<Box<dyn RgbController>> {
    let (ctrl_iface, ctrl_page, led_iface, led_page) = match pid {
        ROCCAT_VULCAN_PRO_PID
        | ROCCAT_VULCAN_TKL_PRO_PID
        | ROCCAT_PYRO_PID
        | ROCCAT_MAGMA_PID
        | ROCCAT_MAGMA_MINI_PID
        | ROCCAT_VULCAN_II_PID
        | ROCCAT_VULCAN_II_MINI_PID
        | ROCCAT_VULCAN_II_MAX_PID
        | TURTLE_BEACH_VULCAN_II_PID => (1, 0xFF01u16, 3, 0xFF00u16),
        TURTLE_BEACH_VULCAN_II_TKL_PRO_PID => (1, 0x0001u16, 4, 0xFF00u16),
        _ => (1, 0x000Bu16, 3, 0x0001u16),
    };

    let mut out = Vec::new();
    let mut used_paths = HashSet::new();

    for info in devices {
        if !HidMatch::ip(vid, pid, ctrl_iface, ctrl_page).matches(info) {
            continue;
        }
        if used_paths.contains(&info.path_str) {
            continue;
        }
        let Some(led_info) = devices.iter().find(|d| {
            d.vendor_id == vid
                && d.product_id == pid
                && d.interface_number == led_iface
                && d.usage_page == led_page
                && !used_paths.contains(&d.path_str)
        }) else {
            continue;
        };

        if let (Some(t_ctrl), Some(t_led)) = (
            open_hid_transport(api, info),
            open_hid_transport(api, led_info),
        ) {
            if let Ok(c) = RoccatVulcanKeyboardController::open(t_ctrl, t_led, info, name) {
                used_paths.insert(info.path_str.clone());
                used_paths.insert(led_info.path_str.clone());
                out.push(Box::new(c) as Box<dyn RgbController>);
            }
        }
    }
    out
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_usb_hid_udev_ids("Roccat", ROCCAT_UDEV_IDS);

    rm.register_hid_detector(
        "Roccat Horde Aimo",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_HORDE_AIMO_PID, 1, 0x0B, 0),
                |t, info| {
                    RoccatHordeAimoController::open(t, info, "Roccat Horde Aimo")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, vid, pid) in &[
        ("Roccat Magma", ROCCAT_VID, ROCCAT_MAGMA_PID),
        ("Roccat Magma Mini", ROCCAT_VID, ROCCAT_MAGMA_MINI_PID),
        ("Roccat Pyro", ROCCAT_VID, ROCCAT_PYRO_PID),
        ("Roccat Vulcan 100 Aimo", ROCCAT_VID, ROCCAT_VULCAN_100_AIMO_PID),
        ("Roccat Vulcan 120-Series Aimo", ROCCAT_VID, ROCCAT_VULCAN_120_AIMO_PID),
        ("Roccat Vulcan TKL", ROCCAT_VID, ROCCAT_VULCAN_TKL_PID),
        ("Roccat Vulcan Pro", ROCCAT_VID, ROCCAT_VULCAN_PRO_PID),
        ("Roccat Vulcan TKL Pro", ROCCAT_VID, ROCCAT_VULCAN_TKL_PRO_PID),
        ("Roccat Vulcan II", ROCCAT_VID, ROCCAT_VULCAN_II_PID),
        ("Roccat Vulcan II Max", ROCCAT_VID, ROCCAT_VULCAN_II_MAX_PID),
        ("Roccat Vulcan II Mini", ROCCAT_VID, ROCCAT_VULCAN_II_MINI_PID),
        ("Turtle Beach Vulcan II", TURTLE_BEACH_VID, TURTLE_BEACH_VULCAN_II_PID),
        ("Turtle Beach Vulcan II TKL", TURTLE_BEACH_VID, TURTLE_BEACH_VULCAN_II_TKL_PID),
        ("Turtle Beach Vulcan II TKL Pro", TURTLE_BEACH_VID, TURTLE_BEACH_VULCAN_II_TKL_PRO_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| detect_vulcan(api, devices, vid, pid, name)),
        );
    }

    rm.register_hid_detector(
        "Roccat Burst Core",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_BURST_CORE_PID, 3, 0xFF01, 1),
                |t, info| {
                    RoccatBurstController::open_burst(t, info, "Roccat Burst Core", 1)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );
    rm.register_hid_detector(
        "Roccat Burst Pro",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_BURST_PRO_PID, 3, 0xFF01, 1),
                |t, info| {
                    RoccatBurstController::open_burst(t, info, "Roccat Burst Pro", 2)
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );
    rm.register_hid_detector(
        "Roccat Burst Pro Air",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_BURST_PRO_AIR_PID, 0, 0x01, 2),
                |t, info| {
                    RoccatBurstProAirController::open(t, info, "Roccat Burst Pro Air")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, pid) in &[
        ("Roccat Kone Aimo", ROCCAT_KONE_AIMO_PID),
        ("Roccat Kone Aimo 16K", ROCCAT_KONE_AIMO_16K_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::ipu(ROCCAT_VID, pid, 0, 0x0B, 0),
                    |t, info| {
                        RoccatKoneAimoController::open(t, info, name)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    rm.register_hid_detector(
        "Roccat Kone Pro",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_KONE_PRO_PID, 3, 0xFF01, 1),
                |t, info| {
                    RoccatBurstController::open_kone_pro(t, info, "Roccat Kone Pro")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, pid, iface, up) in &[
        ("Roccat Kone Pro Air", ROCCAT_KONE_PRO_AIR_PID, 2, 0xFF00),
        ("Roccat Kone Pro Air (Wired)", ROCCAT_KONE_PRO_AIR_WIRED_PID, 1, 0xFF13),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::ipu(ROCCAT_VID, pid, iface, up, 1),
                    |t, info| {
                        RoccatKoneProAirController::open(t, info, name)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    rm.register_hid_detector(
        "Roccat Kone XP",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_KONE_XP_PID, 3, 0xFF01, 1),
                |t, info| {
                    RoccatKoneXpController::open(t, info, "Roccat Kone XP")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    rm.register_hid_detector(
        "Roccat Kone XTD",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_KONE_XTD_PID, 0, 0x0B, 0),
                |t, info| {
                    RoccatKoneXtdController::open(t, info, "Roccat Kone XTD")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    rm.register_hid_detector(
        "Roccat Kova",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_KOVA_PID, 0, 0x0B, 0),
                |t, info| {
                    RoccatKovaController::open(t, info, "Roccat Kova")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );

    for &(name, pid) in &[
        ("Roccat Sense Aimo Mid", ROCCAT_SENSE_AIMO_MID_PID),
        ("Roccat Sense Aimo XXL", ROCCAT_SENSE_AIMO_XXL_PID),
    ] {
        rm.register_hid_detector(
            name,
            Box::new(move |api, devices| {
                detect_matching_hid(
                    api,
                    devices,
                    HidMatch::ipu(ROCCAT_VID, pid, 0, 0xFF01, 1),
                    |t, info| {
                        RoccatSenseAimoController::open(t, info, name)
                            .ok()
                            .map(|c| Box::new(c) as Box<dyn RgbController>)
                    },
                )
            }),
        );
    }

    rm.register_hid_detector(
        "Roccat Elo 7.1",
        Box::new(|api, devices| {
            detect_matching_hid(
                api,
                devices,
                HidMatch::ipu(ROCCAT_VID, ROCCAT_ELO_PID, 3, 0x0C, 1),
                |t, info| {
                    RoccatEloController::open(t, info, "Roccat Elo 7.1")
                        .ok()
                        .map(|c| Box::new(c) as Box<dyn RgbController>)
                },
            )
        }),
    );
}
