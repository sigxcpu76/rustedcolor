use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use std::sync::atomic::{AtomicU8, Ordering};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;
const PACKET_SIZE: usize = 65;
const READ_TIMEOUT_MS: i32 = 100;

const CMD_MAGIC_1: u8 = 0b001;
const CMD_MAGIC_2: u8 = 0b010;
const CMD_MAGIC_3: u8 = 0b011;
const CMD_SET_LIGHTING_1: u8 = 0b100;
const CMD_SET_LIGHTING_2: u8 = 0b101;
const CMD_SET_LIGHTING_3: u8 = 0b110;

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const MATRIX_MAP: [u32; 25] = [
    NA, 11, 12, 13, NA,
    10, NA,  1, NA, 14,
     9,  0, NA,  2, 15,
     8, NA,  3, NA,  4,
    NA,  7,  6,  5, NA,
];

#[rustfmt::skip]
const CRC_TABLE: [u8; 256] = [
    0x00, 0x07, 0x0E, 0x09, 0x1C, 0x1B, 0x12, 0x15,
    0x38, 0x3F, 0x36, 0x31, 0x24, 0x23, 0x2A, 0x2D,
    0x70, 0x77, 0x7E, 0x79, 0x6C, 0x6B, 0x62, 0x65,
    0x48, 0x4F, 0x46, 0x41, 0x54, 0x53, 0x5A, 0x5D,
    0xE0, 0xE7, 0xEE, 0xE9, 0xFC, 0xFB, 0xF2, 0xF5,
    0xD8, 0xDF, 0xD6, 0xD1, 0xC4, 0xC3, 0xCA, 0xCD,
    0x90, 0x97, 0x9E, 0x99, 0x8C, 0x8B, 0x82, 0x85,
    0xA8, 0xAF, 0xA6, 0xA1, 0xB4, 0xB3, 0xBA, 0xBD,
    0xC7, 0xC0, 0xC9, 0xCE, 0xDB, 0xDC, 0xD5, 0xD2,
    0xFF, 0xF8, 0xF1, 0xF6, 0xE3, 0xE4, 0xED, 0xEA,
    0xB7, 0xB0, 0xB9, 0xBE, 0xAB, 0xAC, 0xA5, 0xA2,
    0x8F, 0x88, 0x81, 0x86, 0x93, 0x94, 0x9D, 0x9A,
    0x27, 0x20, 0x29, 0x2E, 0x3B, 0x3C, 0x35, 0x32,
    0x1F, 0x18, 0x11, 0x16, 0x03, 0x04, 0x0D, 0x0A,
    0x57, 0x50, 0x59, 0x5E, 0x4B, 0x4C, 0x45, 0x42,
    0x6F, 0x68, 0x61, 0x66, 0x73, 0x74, 0x7D, 0x7A,
    0x89, 0x8E, 0x87, 0x80, 0x95, 0x92, 0x9B, 0x9C,
    0xB1, 0xB6, 0xBF, 0xB8, 0xAD, 0xAA, 0xA3, 0xA4,
    0xF9, 0xFE, 0xF7, 0xF0, 0xE5, 0xE2, 0xEB, 0xEC,
    0xC1, 0xC6, 0xCF, 0xC8, 0xDD, 0xDA, 0xD3, 0xD4,
    0x69, 0x6E, 0x67, 0x60, 0x75, 0x72, 0x7B, 0x7C,
    0x51, 0x56, 0x5F, 0x58, 0x4D, 0x4A, 0x43, 0x44,
    0x19, 0x1E, 0x17, 0x10, 0x05, 0x02, 0x0B, 0x0C,
    0x21, 0x26, 0x2F, 0x28, 0x3D, 0x3A, 0x33, 0x34,
    0x4E, 0x49, 0x40, 0x47, 0x52, 0x55, 0x5C, 0x5B,
    0x76, 0x71, 0x78, 0x7F, 0x6A, 0x6D, 0x64, 0x63,
    0x3E, 0x39, 0x30, 0x37, 0x22, 0x25, 0x2C, 0x2B,
    0x06, 0x01, 0x08, 0x0F, 0x1A, 0x1D, 0x14, 0x13,
    0xAE, 0xA9, 0xA0, 0xA7, 0xB2, 0xB5, 0xBC, 0xBB,
    0x96, 0x91, 0x98, 0x9F, 0x8A, 0x8D, 0x84, 0x83,
    0xDE, 0xD9, 0xD0, 0xD7, 0xC2, 0xC5, 0xCC, 0xCB,
    0xE6, 0xE1, 0xE8, 0xEF, 0xFA, 0xFD, 0xF4, 0xF3,
];

#[rustfmt::skip]
const MAGIC_1: [u8; 61] = [
    0x01, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F,
    0x7F, 0x7F, 0x7F, 0xFF, 0x00, 0xFF, 0xFF, 0xFF,
    0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
    0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

#[rustfmt::skip]
const MAGIC_2: [u8; 61] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
    0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
    0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
    0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

#[rustfmt::skip]
const MAGIC_3: [u8; 61] = [
    0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
    0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
    0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F,
    0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47,
    0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

#[rustfmt::skip]
const HARDWARE_MAGIC_1: [u8; 61] = [
    0x00, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F,
    0x7F, 0x7F, 0x7F, 0x7F, 0x09, 0x20, 0x07, 0x00,
    0x0B, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
    0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

#[rustfmt::skip]
const HARDWARE_MAGIC_2: [u8; 61] = [
    0x0A, 0x01, 0x04, 0x07, 0x05, 0x06, 0x07, 0x08,
    0x09, 0x0A, 0x0B, 0x00, 0x01, 0x02, 0x03, 0x04,
    0x01, 0x0A, 0x07, 0x04, 0x0B, 0x0A, 0x09, 0x08,
    0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00,
    0x01, 0x0A, 0x07, 0x04, 0x01, 0x0A, 0x09, 0x08,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

#[rustfmt::skip]
const HARDWARE_MAGIC_3: [u8; 61] = [
    0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

#[rustfmt::skip]
const HARDWARE_MAGIC_4: [u8; 61] = [
    0x00, 0x00, 0xFF, 0x00, 0x4A, 0xFF, 0x00, 0x94,
    0xFF, 0x00, 0xDF, 0xFF, 0x00, 0xFF, 0xAA, 0x00,
    0xFF, 0x15, 0x7F, 0x7F, 0x00, 0xFA, 0x00, 0x06,
    0xDB, 0x00, 0x32, 0xD7, 0x00, 0x58, 0xF6, 0x00,
    0x76, 0x94, 0x00, 0xB4, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00,
];

#[derive(Clone, Copy)]
pub struct HydroPlatinumSpec {
    pub pid: u16,
    pub name: &'static str,
    pub have_rgb_fan: bool,
}

pub const HYDRO_PLATINUM_SPECS: &[HydroPlatinumSpec] = &[
    HydroPlatinumSpec { pid: 0x0C18, name: "Corsair Hydro H100i Platinum", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C19, name: "Corsair Hydro H100i Platinum SE", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C17, name: "Corsair Hydro H115i Platinum", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C29, name: "Corsair Hydro H60i Pro XT", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C20, name: "Corsair Hydro H100i Pro XT", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C2D, name: "Corsair Hydro H100i Pro XT v2", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C21, name: "Corsair Hydro H115i Pro XT", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C22, name: "Corsair Hydro H150i Pro XT", have_rgb_fan: true },
    HydroPlatinumSpec { pid: 0x0C35, name: "Corsair Hydro H100i Elite", have_rgb_fan: false },
    HydroPlatinumSpec { pid: 0x0C36, name: "Corsair Hydro H115i Elite", have_rgb_fan: false },
    HydroPlatinumSpec { pid: 0x0C37, name: "Corsair Hydro H150i Elite", have_rgb_fan: false },
    HydroPlatinumSpec { pid: 0x0C40, name: "Corsair Hydro H100i Elite White", have_rgb_fan: false },
    HydroPlatinumSpec { pid: 0x0C41, name: "Corsair Hydro H150i Elite White", have_rgb_fan: false },
];

pub fn compute_pec(data: &[u8]) -> u8 {
    let mut val = 0u8;
    for &b in data {
        val = CRC_TABLE[(val ^ b) as usize];
    }
    val
}

pub struct CorsairHydroPlatinumController {
    dev: Box<dyn HidTransport>,
    sequence_number: AtomicU8,
    have_rgb_fan: bool,
    state: ControllerState,
}

impl CorsairHydroPlatinumController {
    pub fn open_with_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let spec = HYDRO_PLATINUM_SPECS
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported Hydro Platinum PID 0x{:04X}", pid))?;

        let mut ctrl = Self {
            dev,
            sequence_number: AtomicU8::new(0),
            have_rgb_fan: spec.have_rgb_fan,
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Corsair".into(),
                description: "Corsair Hydro Platinum Series Device".into(),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: DeviceType::Cooler,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".into(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: Vec::new(),
                leds: Vec::new(),
                colors: Vec::new(),
            },
        };

        ctrl.send_magic(&MAGIC_1, CMD_MAGIC_1)?;
        ctrl.send_magic(&MAGIC_2, CMD_MAGIC_2)?;
        ctrl.send_magic(&MAGIC_3, CMD_MAGIC_3)?;
        ctrl.setup_zones();
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn next_sequence_shifted(&self) -> u8 {
        let prev = self.sequence_number.load(Ordering::Relaxed);
        let next = if prev < 31 { prev + 1 } else { 1 };
        self.sequence_number.store(next, Ordering::Relaxed);
        next << 3
    }

    fn send_magic(&mut self, magic: &[u8; 61], command: u8) -> Result<()> {
        let mut usb_buf = [0u8; PACKET_SIZE];
        usb_buf[0] = 0x00;
        usb_buf[1] = 0x3F;
        usb_buf[2] = self.next_sequence_shifted() | command;
        usb_buf[3..64].copy_from_slice(magic);
        usb_buf[64] = compute_pec(&usb_buf[2..64]);

        self.dev.write(&usb_buf)?;
        let mut resp = [0u8; PACKET_SIZE];
        let bytes_read = self.dev.read_timeout(&mut resp, READ_TIMEOUT_MS).unwrap_or(0);
        if self.state.version.is_empty() && bytes_read > 3 {
            self.state.version = format!(
                "{}.{}.{}",
                resp[2] >> 4,
                resp[2] & 0x0F,
                resp[3]
            );
        }
        Ok(())
    }

    fn send_colors(&self, colors: &[RgbColor], start: usize, end: usize, command: u8) -> Result<()> {
        let mut usb_buf = [0u8; PACKET_SIZE];
        usb_buf[0] = 0x00;
        usb_buf[1] = 0x3F;
        usb_buf[2] = self.next_sequence_shifted() | command;

        for (i, c) in colors[start..end].iter().enumerate() {
            usb_buf[i * 3 + 3] = c.b();
            usb_buf[i * 3 + 4] = c.g();
            usb_buf[i * 3 + 5] = c.r();
        }
        usb_buf[64] = compute_pec(&usb_buf[2..64]);
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn setup_zones(&mut self) {
        let mut zones = vec![Zone {
            name: "CPU Block".into(),
            zone_type: ZoneType::Matrix,
            start_idx: 0,
            leds_count: 16,
            leds_min: 16,
            leds_max: 16,
            matrix_map: Some(MatrixMap {
                height: 5,
                width: 5,
                map: MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];
        if self.have_rgb_fan {
            zones.push(Zone {
                name: "Corsair Fan Header".into(),
                zone_type: ZoneType::Linear,
                start_idx: 16,
                leds_count: 0,
                leds_min: 0,
                leds_max: 32,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }
        self.state.zones = zones;
        self.rebuild_leds();
    }

    fn rebuild_leds(&mut self) {
        let mut leds = Vec::new();
        for zone in &self.state.zones {
            for led_idx in 0..zone.leds_count {
                leds.push(Led {
                    name: format!("{}, LED {}", zone.name, led_idx),
                    value: leds.len() as u32,
                });
            }
        }
        self.state.leds = leds;
        self.state.setup_colors();
    }
}

impl Drop for CorsairHydroPlatinumController {
    fn drop(&mut self) {
        let _ = self.send_magic(&HARDWARE_MAGIC_2, CMD_MAGIC_2);
        let _ = self.send_magic(&HARDWARE_MAGIC_3, CMD_MAGIC_3);
        let _ = self.send_magic(&HARDWARE_MAGIC_4, CMD_SET_LIGHTING_1);
        let _ = self.send_magic(&HARDWARE_MAGIC_1, CMD_MAGIC_1);
    }
}

impl RgbController for CorsairHydroPlatinumController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let colors = &self.state.colors;
        let end_1 = colors.len().min(20);
        self.send_colors(colors, 0, end_1, CMD_SET_LIGHTING_1)?;
        if colors.len() > 20 {
            let end_2 = colors.len().min(40);
            self.send_colors(colors, 20, end_2, CMD_SET_LIGHTING_2)?;
        }
        if colors.len() > 40 {
            let end_3 = colors.len().min(48);
            self.send_colors(colors, 40, end_3, CMD_SET_LIGHTING_3)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let Some(zone) = self.state.zones.get_mut(zone_idx) else {
            anyhow::bail!("zone index {} out of range", zone_idx);
        };
        if new_size < zone.leds_min || new_size > zone.leds_max {
            anyhow::bail!(
                "zone '{}' size {} outside [{}..={}]",
                zone.name,
                new_size,
                zone.leds_min,
                zone.leds_max
            );
        }
        zone.leds_count = new_size;
        self.rebuild_leds();
        Ok(())
    }
}

pub fn detect_corsair_hydro_platinum(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        let Some(spec) = HYDRO_PLATINUM_SPECS.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairHydroPlatinumController::open_with_pid(
                Box::new(dev),
                spec.pid,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
