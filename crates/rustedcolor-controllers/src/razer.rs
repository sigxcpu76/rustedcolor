use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use std::collections::HashSet;
use std::thread;
use std::time::Duration;
use tracing::{debug, info, warn};

pub const RAZER_VID: u16 = 0x1532;
pub const RAZER_COBRA_PID: u16 = 0x00A3;

const RAZER_REPORT_LEN: usize = 91; // 1 byte report_id + 90 byte payload
const RAZER_ARGB_REPORT_LEN: usize = 321;
const RAZER_KRAKEN_REPORT_LEN: usize = 37;
const RAZER_KRAKEN_V3_REPORT_LEN: usize = 15;
const RAZER_KRAKEN_V4_REPORT_LEN: usize = 64;
const RAZER_HANBO_REPORT_LEN: usize = 65;

const MODE_DIRECT: i32 = 0xFFFF;
const MODE_OFF: i32 = 0x00;
const MODE_STATIC: i32 = 0x01;
const MODE_BREATHING: i32 = 0x02;
const MODE_SPECTRUM_CYCLE: i32 = 0x03;
const MODE_WAVE: i32 = 0x04;
const MODE_REACTIVE: i32 = 0x05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RazerMatrixType {
    Standard,
    Extended,
    Linear,
    ExtendedArgb,
    Custom,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RazerHandler {
    Standard,
    Argb,
    Kraken,
    KrakenV3,
    KrakenV4,
    Hanbo,
}

#[derive(Debug, Clone, Copy)]
pub struct RazerZoneSpec {
    pub name: &'static str,
    pub zone_type: ZoneType,
    pub rows: u32,
    pub cols: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct RazerDeviceSpec {
    pub pid: u16,
    pub name: &'static str,
    pub device_type: DeviceType,
    pub matrix_type: RazerMatrixType,
    pub transaction_id: u8,
    pub led_id: u8,
    pub rows: u32,
    pub cols: u32,
    pub zones: &'static [RazerZoneSpec],
}

#[derive(Debug, Clone, Copy)]
pub struct RazerRegistration {
    pub name: &'static str,
    pub handler: RazerHandler,
    pub vid: u16,
    pub pid: u16,
    pub interface: Option<i32>,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
}

pub const RAZER_DEVICES: &[RazerDeviceSpec] = &[
    RazerDeviceSpec { pid: 0x0241, name: "Razer BlackWidow 2019", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0203, name: "Razer BlackWidow Chroma", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0211, name: "Razer Blackwidow Chroma Overwatch", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0209, name: "Razer BlackWidow Chroma Tournament Edition", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0221, name: "Razer BlackWidow Chroma V2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0228, name: "Razer BlackWidow Elite", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x024E, name: "Razer Blackwidow V3", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x025A, name: "Razer BlackWidow V3 Pro (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x025C, name: "Razer BlackWidow V3 Pro (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x025B, name: "Razer BlackWidow V3 Pro (Bluetooth)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0A24, name: "Razer BlackWidow V3 TKL", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x0258, name: "Razer BlackWidow V3 Mini (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 5, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 5, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0271, name: "Razer BlackWidow V3 Mini (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x9F, led_id: 0x05, rows: 5, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 5, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0287, name: "Razer Blackwidow V4", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 8, cols: 23, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 23 }, RazerZoneSpec { name: "Underglow Left", zone_type: ZoneType::Linear, rows: 1, cols: 9 }, RazerZoneSpec { name: "Underglow Right", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x028D, name: "Razer Blackwidow V4 Pro", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 8, cols: 23, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 23 }, RazerZoneSpec { name: "Underglow Left", zone_type: ZoneType::Linear, rows: 1, cols: 9 }, RazerZoneSpec { name: "Underglow Right", zone_type: ZoneType::Linear, rows: 1, cols: 9 }, RazerZoneSpec { name: "Void", zone_type: ZoneType::Linear, rows: 1, cols: 5 }, RazerZoneSpec { name: "Underglow Wrist Rest", zone_type: ZoneType::Linear, rows: 1, cols: 20 }] },
    RazerDeviceSpec { pid: 0x02B3, name: "Razer Blackwidow V4 Pro 75% (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x02B4, name: "Razer Blackwidow V4 Pro 75% (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x02A5, name: "Razer Blackwidow V4 75% (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x0293, name: "Razer Blackwidow V4 X", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x02D7, name: "Razer Blackwidow V4 TKL (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x02D5, name: "Razer Blackwidow V4 TKL (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x9F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x02D4, name: "Razer Blackwidow V4 Low Profile TKL (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x02D2, name: "Razer Blackwidow V4 Low Profile TKL (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x9F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x0216, name: "Razer BlackWidow X Chroma", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x021A, name: "Razer BlackWidow X Chroma Tournament Edition", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x022A, name: "Razer Cynosa Chroma", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x025E, name: "Razer Cynosa v2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x023F, name: "Razer Cynosa Lite", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0204, name: "Razer DeathStalker Chroma", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 12, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 12 }] },
    RazerDeviceSpec { pid: 0x0295, name: "Razer Deathstalker V2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0298, name: "Razer DeathStalker V2 Pro TKL (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 6, cols: 17, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 17 }] },
    RazerDeviceSpec { pid: 0x0296, name: "Razer DeathStalker V2 Pro TKL (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x9F, led_id: 0x00, rows: 6, cols: 17, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 17 }] },
    RazerDeviceSpec { pid: 0x0292, name: "Razer DeathStalker V2 Pro (Wired)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x9F, led_id: 0x00, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0290, name: "Razer DeathStalker V2 Pro (Wireless)", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x9F, led_id: 0x00, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0227, name: "Razer Huntsman", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0226, name: "Razer Huntsman Elite", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 9, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }, RazerZoneSpec { name: "Underglow", zone_type: ZoneType::Matrix, rows: 3, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0257, name: "Razer Huntsman Mini", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 5, cols: 15, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 5, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0282, name: "Razer Huntsman Mini Analog", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 5, cols: 15, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 5, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0243, name: "Razer Huntsman Tournament Edition", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 18, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 18 }] },
    RazerDeviceSpec { pid: 0x026C, name: "Razer Huntsman V2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x0266, name: "Razer Huntsman V2 Analog", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 9, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }, RazerZoneSpec { name: "Underglow", zone_type: ZoneType::Matrix, rows: 3, cols: 22 }] },
    RazerDeviceSpec { pid: 0x026B, name: "Razer Huntsman V2 TKL", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 17, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 17 }] },
    RazerDeviceSpec { pid: 0x02A6, name: "Razer Huntsman V3 Pro", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x02A7, name: "Razer Huntsman V3 Pro TKL White", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 19, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 19 }] },
    RazerDeviceSpec { pid: 0x02E4, name: "Razer Huntsman V3 HE Magnetic Mini", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x021E, name: "Razer Ornata Chroma", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x025D, name: "Razer Ornata Chroma V2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 6, cols: 22, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 22 }] },
    RazerDeviceSpec { pid: 0x028F, name: "Razer Ornata V3", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 10, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 10 }] },
    RazerDeviceSpec { pid: 0x02A1, name: "Razer Ornata V3 rev2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 10, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 10 }] },
    RazerDeviceSpec { pid: 0x02A3, name: "Razer Ornata V3 TKL", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 8, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0294, name: "Razer Ornata V3 X", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x02A2, name: "Razer Ornata V3 X Rev2", device_type: DeviceType::Keyboard, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x020F, name: "Razer Blade (2016)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0224, name: "Razer Blade (Late 2016)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0233, name: "Razer Blade 15 (2018 Advanced)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x023B, name: "Razer Blade 15 (2018 Base)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0240, name: "Razer Blade 15 (2018 Mercury)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x023A, name: "Razer Blade 15 (2019 Advanced)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0246, name: "Razer Blade 15 (2019 Base)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0245, name: "Razer Blade 15 (2019 Mercury)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x024D, name: "Razer Blade 15 (2019 Studio)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0253, name: "Razer Blade 15 (2020 Advanced)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0255, name: "Razer Blade 15 (2020 Base)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0268, name: "Razer Blade (Late 2020)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x026D, name: "Razer Blade 15 (2021 Advanced)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x026F, name: "Razer Blade 15 (2021 Base)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 16 }] },
    RazerDeviceSpec { pid: 0x027A, name: "Razer Blade 15 (2021 Base)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0276, name: "Razer Blade 15 (Late 2021 Advanced)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0270, name: "Razer Blade 14 (2021)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x028C, name: "Razer Blade 14 (2022)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x1F, led_id: 0x00, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x029D, name: "Razer Blade 14 (2023)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x1F, led_id: 0x00, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x028A, name: "Razer Blade 15 (2022)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x1F, led_id: 0x00, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x026A, name: "Razer Book 13 (2020)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0210, name: "Razer Blade Pro (2016)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 25, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 25 }] },
    RazerDeviceSpec { pid: 0x0225, name: "Razer Blade Pro (2017)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 25, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 25 }] },
    RazerDeviceSpec { pid: 0x022F, name: "Razer Blade Pro (2017 FullHD)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 25, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 25 }] },
    RazerDeviceSpec { pid: 0x0234, name: "Razer Blade Pro (2019)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x024C, name: "Razer Blade Pro (Late 2019)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0256, name: "Razer Blade Pro 17 (2020)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0279, name: "Razer Blade Pro 17 (2021)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0205, name: "Razer Blade Stealth (2016)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0220, name: "Razer Blade Stealth (Late 2016)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x022D, name: "Razer Blade Stealth (2017)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0232, name: "Razer Blade Stealth (Late 2017)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0239, name: "Razer Blade Stealth (2019)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 16 }] },
    RazerDeviceSpec { pid: 0x024A, name: "Razer Blade Stealth (Late 2019)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0252, name: "Razer Blade Stealth (2020)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0259, name: "Razer Blade Stealth (Late 2020)", device_type: DeviceType::Laptop, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 16 }] },
    RazerDeviceSpec { pid: 0x006A, name: "Razer Abyssus Elite DVa Edition", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x006B, name: "Razer Abyssus Essential", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0064, name: "Razer Basilisk", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0065, name: "Razer Basilisk Essential", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0086, name: "Razer Basilisk Ultimate", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 14, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 8 }, RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 4 }] },
    RazerDeviceSpec { pid: 0x0088, name: "Razer Basilisk Ultimate (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 14, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 8 }, RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 4 }] },
    RazerDeviceSpec { pid: 0x0085, name: "Razer Basilisk V2", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0099, name: "Razer Basilisk V3", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 11, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x00CB, name: "Razer Basilisk V3 35K", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 11, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x00AA, name: "Razer Basilisk V3 Pro (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00AB, name: "Razer Basilisk V3 Pro (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00CC, name: "Razer Basilisk V3 Pro 35K (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00CD, name: "Razer Basilisk V3 Pro 35K (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00D6, name: "Razer Basilisk V3 Pro 35K Phantom Green Edition (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00D7, name: "Razer Basilisk V3 Pro 35K Phantom Green Edition (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00D8, name: "Razer Basilisk V3 Pro 35K Phantom Green Edition (Bluetooth)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00AC, name: "Razer Basilisk V3 Pro (Bluetooth)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 11 }] },
    RazerDeviceSpec { pid: 0x00B9, name: "Razer Basilisk V3 X HyperSpeed", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00E2, name: "Razer Basilisk V4 Pro (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 5 }] },
    RazerDeviceSpec { pid: 0x00E3, name: "Razer Basilisk V4 Pro (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 13, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 5 }] },
    RazerDeviceSpec { pid: 0x00A3, name: "Razer Cobra", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00AF, name: "Razer Cobra Pro (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 11, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Underglow", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x00B0, name: "Razer Cobra Pro (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 11, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Underglow", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x0043, name: "Razer DeathAdder Chroma", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Custom, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x005C, name: "Razer DeathAdder Elite", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x006E, name: "Razer DeathAdder Essential", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0098, name: "Razer DeathAdder Essential V2", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0071, name: "Razer DeathAdder Essential (White Edition)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0084, name: "Razer DeathAdder V2", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x008C, name: "Razer DeathAdder V2 Mini", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x007C, name: "Razer DeathAdder V2 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x007D, name: "Razer DeathAdder V2 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x004C, name: "Razer Diamondback Chroma", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 21, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 19 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0059, name: "Razer Lancehead 2017 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x005A, name: "Razer Lancehead 2017 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0070, name: "Razer Lancehead 2019 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x006F, name: "Razer Lancehead 2019 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0060, name: "Razer Lancehead Tournament Edition", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }] },
    RazerDeviceSpec { pid: 0x0024, name: "Razer Mamba 2012 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Custom, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Linear, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0025, name: "Razer Mamba 2012 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Custom, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Linear, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0044, name: "Razer Mamba 2015 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "Chroma Zone", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0045, name: "Razer Mamba (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "Chroma Zone", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0073, name: "Razer Mamba 2018 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Scroll Wheel Zone", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo Zone", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0072, name: "Razer Mamba 2018 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Scroll Wheel Zone", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo Zone", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0046, name: "Razer Mamba Tournament Edition", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 7 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x006C, name: "Razer Mamba Elite", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 20, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Left LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 9 }, RazerZoneSpec { name: "Right LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x0069, name: "Razer Mamba Hyperflux (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0053, name: "Razer Naga Chroma", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0093, name: "Razer Naga Classic", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x003E, name: "Razer Naga Epic Chroma", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Custom, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0050, name: "Razer Naga Hex V2", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x008D, name: "Razer Naga Left Handed", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0067, name: "Razer Naga Trinity", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x008F, name: "Razer Naga Pro (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0090, name: "Razer Naga Pro (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00A7, name: "Razer Naga Pro V2 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00A8, name: "Razer Naga Pro V2 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 2, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00E7, name: "Razer Naga Pro V3 (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00E8, name: "Razer Naga Pro V3 (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 3, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Numpad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0091, name: "Razer Viper 8kHz", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x008A, name: "Razer Viper Mini", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x04, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x007A, name: "Razer Viper Ultimate (Wired)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x007B, name: "Razer Viper Ultimate (Wireless)", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0078, name: "Razer Viper", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x04, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0207, name: "Razer Orbweaver Chroma", device_type: DeviceType::Keypad, matrix_type: RazerMatrixType::Custom, transaction_id: 0x3F, led_id: 0x05, rows: 4, cols: 5, zones: &[RazerZoneSpec { name: "Keypad", zone_type: ZoneType::Matrix, rows: 4, cols: 5 }] },
    RazerDeviceSpec { pid: 0x0208, name: "Razer Tartarus Chroma", device_type: DeviceType::Keypad, matrix_type: RazerMatrixType::Custom, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Keypad", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0244, name: "Razer Tartarus Pro", device_type: DeviceType::Keypad, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 21, zones: &[RazerZoneSpec { name: "Keypad", zone_type: ZoneType::Matrix, rows: 4, cols: 5 }, RazerZoneSpec { name: "Keypad LED 20", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x022B, name: "Razer Tartarus V2", device_type: DeviceType::Keypad, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 4, cols: 6, zones: &[RazerZoneSpec { name: "Keypad", zone_type: ZoneType::Matrix, rows: 4, cols: 6 }] },
    RazerDeviceSpec { pid: 0x0C00, name: "Razer Firefly", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0068, name: "Razer Firefly Hyperflux", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 14, zones: &[RazerZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Mousemat", zone_type: ZoneType::Linear, rows: 1, cols: 12 }] },
    RazerDeviceSpec { pid: 0x0C04, name: "Razer Firefly V2", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 19, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 19 }] },
    RazerDeviceSpec { pid: 0x0C08, name: "Razer Firefly V2 Pro", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 17, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 17 }] },
    RazerDeviceSpec { pid: 0x0C06, name: "Razer Goliathus Chroma 3XL", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0C01, name: "Razer Goliathus", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0C02, name: "Razer Goliathus Extended", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0C05, name: "Razer Strider Chroma", device_type: DeviceType::Mousemat, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 19, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 19 }] },
    RazerDeviceSpec { pid: 0x0501, name: "Razer Kraken 7.1", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0506, name: "Razer Kraken 7.1", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0504, name: "Razer Kraken 7.1 Chroma", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0510, name: "Razer Kraken 7.1 V2", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0527, name: "Razer Kraken Ultimate", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0F19, name: "Razer Kraken Kitty Edition", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 4, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Linear, rows: 1, cols: 4 }] },
    RazerDeviceSpec { pid: 0x0560, name: "Razer Kraken Kitty Black Edition V2", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 4, zones: &[RazerZoneSpec { name: "Headset Left", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Headset Right", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Cat ears", zone_type: ZoneType::Linear, rows: 1, cols: 2 }] },
    RazerDeviceSpec { pid: 0x0533, name: "Razer Kraken V3 HyperSense", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0537, name: "Razer Kraken V3 X", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0549, name: "Razer Kraken V3", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0554, name: "Razer Kraken Kitty V2 Pro", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::None, transaction_id: 0x00, led_id: 0x00, rows: 1, cols: 4, zones: &[RazerZoneSpec { name: "Left Cat Ear", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Right Cat Ear", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Left Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Right Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x056B, name: "Razer Kraken V4 (Wired)", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x60, led_id: 0x00, rows: 1, cols: 9, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x056C, name: "Razer Kraken V4 (Wireless)", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x60, led_id: 0x00, rows: 1, cols: 9, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x0587, name: "Razer Kraken Kitty V3 Pro (Wired)", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x60, led_id: 0x00, rows: 1, cols: 10, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Linear, rows: 1, cols: 9 }, RazerZoneSpec { name: "Ears", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0588, name: "Razer Kraken Kitty V3 Pro (Wireless)", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x60, led_id: 0x00, rows: 1, cols: 10, zones: &[RazerZoneSpec { name: "Headset", zone_type: ZoneType::Linear, rows: 1, cols: 9 }, RazerZoneSpec { name: "Ears", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0F03, name: "Razer Tiamat 7.1 V2", device_type: DeviceType::Headset, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 17, zones: &[RazerZoneSpec { name: "Controller", zone_type: ZoneType::Linear, rows: 1, cols: 15 }, RazerZoneSpec { name: "Headset Left", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "Headset Right", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x0F08, name: "Razer Base Station Chroma", device_type: DeviceType::HeadsetStand, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0F20, name: "Razer Base Station V2 Chroma", device_type: DeviceType::HeadsetStand, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 8, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0F1D, name: "Razer Mouse Bungee V3 Chroma", device_type: DeviceType::Mouse, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 8, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0F26, name: "Razer Charging Pad Chroma", device_type: DeviceType::Accessory, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 10, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 10 }] },
    RazerDeviceSpec { pid: 0x0F1F, name: "Razer Chroma Addressable RGB Controller", device_type: DeviceType::LedStrip, matrix_type: RazerMatrixType::ExtendedArgb, transaction_id: 0x3F, led_id: 0x05, rows: 6, cols: 80, zones: &[RazerZoneSpec { name: "Channel 1", zone_type: ZoneType::Linear, rows: 1, cols: 80 }, RazerZoneSpec { name: "Channel 2", zone_type: ZoneType::Linear, rows: 1, cols: 80 }, RazerZoneSpec { name: "Channel 3", zone_type: ZoneType::Linear, rows: 1, cols: 80 }, RazerZoneSpec { name: "Channel 4", zone_type: ZoneType::Linear, rows: 1, cols: 80 }, RazerZoneSpec { name: "Channel 5", zone_type: ZoneType::Linear, rows: 1, cols: 80 }, RazerZoneSpec { name: "Channel 6", zone_type: ZoneType::Linear, rows: 1, cols: 80 }] },
    RazerDeviceSpec { pid: 0x0F09, name: "Razer Chroma HDK", device_type: DeviceType::LedStrip, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 4, cols: 16, zones: &[RazerZoneSpec { name: "Channel 1", zone_type: ZoneType::Linear, rows: 1, cols: 16 }, RazerZoneSpec { name: "Channel 2", zone_type: ZoneType::Linear, rows: 1, cols: 16 }, RazerZoneSpec { name: "Channel 3", zone_type: ZoneType::Linear, rows: 1, cols: 16 }, RazerZoneSpec { name: "Channel 4", zone_type: ZoneType::Linear, rows: 1, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0F0E, name: "Razer Chroma PC Case Lighting Kit", device_type: DeviceType::LedStrip, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 2, cols: 16, zones: &[RazerZoneSpec { name: "Channel 1", zone_type: ZoneType::Linear, rows: 1, cols: 16 }, RazerZoneSpec { name: "Channel 2", zone_type: ZoneType::Linear, rows: 1, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0215, name: "Razer Core", device_type: DeviceType::Gpu, matrix_type: RazerMatrixType::Standard, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 9, zones: &[RazerZoneSpec { name: "Side Window Lights", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0F1A, name: "Razer Core X", device_type: DeviceType::Gpu, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 16, zones: &[RazerZoneSpec { name: "Side Window Lights", zone_type: ZoneType::Single, rows: 1, cols: 1 }, RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0F0D, name: "Razer Laptop Stand Chroma", device_type: DeviceType::LedStrip, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0F2B, name: "Razer Laptop Stand Chroma V2", device_type: DeviceType::LedStrip, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x0532, name: "Razer Leviathan V2", device_type: DeviceType::Speaker, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 2, cols: 9, zones: &[RazerZoneSpec { name: "Speaker Underglow", zone_type: ZoneType::Linear, rows: 2, cols: 9 }] },
    RazerDeviceSpec { pid: 0x054A, name: "Razer Leviathan V2 X", device_type: DeviceType::Speaker, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 1, cols: 14, zones: &[RazerZoneSpec { name: "Speaker Underglow", zone_type: ZoneType::Linear, rows: 1, cols: 14 }] },
    RazerDeviceSpec { pid: 0x0F07, name: "Razer Chroma Mug Holder", device_type: DeviceType::Accessory, matrix_type: RazerMatrixType::Linear, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 15, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 15 }] },
    RazerDeviceSpec { pid: 0x007E, name: "Razer Mouse Dock Chroma", device_type: DeviceType::Light, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zones: &[RazerZoneSpec { name: "Base", zone_type: ZoneType::Single, rows: 1, cols: 1 }] },
    RazerDeviceSpec { pid: 0x00A4, name: "Razer Mouse Dock Pro", device_type: DeviceType::Light, matrix_type: RazerMatrixType::Extended, transaction_id: 0xFF, led_id: 0x00, rows: 1, cols: 9, zones: &[RazerZoneSpec { name: "Base", zone_type: ZoneType::Linear, rows: 1, cols: 9 }] },
    RazerDeviceSpec { pid: 0x00F1, name: "Razer Mouse Dock V2 Pro", device_type: DeviceType::Light, matrix_type: RazerMatrixType::Extended, transaction_id: 0xFF, led_id: 0x00, rows: 1, cols: 8, zones: &[RazerZoneSpec { name: "Base", zone_type: ZoneType::Linear, rows: 1, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0517, name: "Razer Nommo Chroma", device_type: DeviceType::Speaker, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 2, cols: 24, zones: &[RazerZoneSpec { name: "Right Speaker", zone_type: ZoneType::Linear, rows: 1, cols: 24 }, RazerZoneSpec { name: "Left Speaker", zone_type: ZoneType::Linear, rows: 1, cols: 24 }] },
    RazerDeviceSpec { pid: 0x0518, name: "Razer Nommo Pro", device_type: DeviceType::Speaker, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 2, cols: 8, zones: &[RazerZoneSpec { name: "Left Speaker", zone_type: ZoneType::Linear, rows: 1, cols: 8 }, RazerZoneSpec { name: "Right Speaker", zone_type: ZoneType::Linear, rows: 1, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0F13, name: "Lian Li O11 Dynamic - Razer Edition", device_type: DeviceType::LedStrip, matrix_type: RazerMatrixType::Extended, transaction_id: 0x1F, led_id: 0x00, rows: 4, cols: 16, zones: &[RazerZoneSpec { name: "Case LEDs", zone_type: ZoneType::Linear, rows: 4, cols: 16 }] },
    RazerDeviceSpec { pid: 0x0F1B, name: "Razer Seiren Emote", device_type: DeviceType::Microphone, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 4, cols: 16, zones: &[RazerZoneSpec { name: "8-Bit LED Matrix", zone_type: ZoneType::Matrix, rows: 8, cols: 8 }] },
    RazerDeviceSpec { pid: 0x0F21, name: "Razer Thunderbolt 4 Dock Chroma", device_type: DeviceType::Accessory, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 12, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 12 }] },
    RazerDeviceSpec { pid: 0x0F52, name: "Razer Thunderbolt 5 Dock Chroma", device_type: DeviceType::Accessory, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 12, zones: &[RazerZoneSpec { name: "LED Strip", zone_type: ZoneType::Linear, rows: 1, cols: 12 }] },
    RazerDeviceSpec { pid: 0x0F35, name: "Razer Hanbo Chroma", device_type: DeviceType::Cooler, matrix_type: RazerMatrixType::Extended, transaction_id: 0x3F, led_id: 0x00, rows: 1, cols: 70, zones: &[RazerZoneSpec { name: "Pump", zone_type: ZoneType::Linear, rows: 1, cols: 16 }, RazerZoneSpec { name: "Fan 1", zone_type: ZoneType::Linear, rows: 1, cols: 18 }, RazerZoneSpec { name: "Fan 2", zone_type: ZoneType::Linear, rows: 1, cols: 18 }, RazerZoneSpec { name: "Fan 3", zone_type: ZoneType::Linear, rows: 1, cols: 18 }] },
];

pub const RAZER_REGISTRATIONS: &[RazerRegistration] = &[
    RazerRegistration { name: "Razer Blackwidow 2019", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0241, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0203, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow Chroma Tournament Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0209, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow Chroma V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0221, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow Elite", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0228, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow Overwatch", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0211, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow V3", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x024E, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V3 Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x025A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow V3 Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x025C, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V3 TKL", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0A24, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow V3 Mini (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0258, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V3 Mini (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0271, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V4", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0287, interface: Some(3), usage_page: Some(0x0001), usage: Some(0x00) },
    RazerRegistration { name: "Razer Blackwidow V4", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0287, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V4 Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x028D, interface: Some(3), usage_page: Some(0x0001), usage: Some(0x00) },
    RazerRegistration { name: "Razer Blackwidow V4 Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x028D, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V4 Pro 75% (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02B3, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V4 Pro 75% (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02B4, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow V4 75% (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02A5, interface: Some(3), usage_page: Some(0x0001), usage: Some(0x00) },
    RazerRegistration { name: "Razer Blackwidow V4 X", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0293, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow V4 TKL (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02D7, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V4 TKL (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02D5, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow V4 Low Profile TKL (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02D4, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Blackwidow V4 Low Profile TKL (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02D2, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow X Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0216, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blackwidow X Chroma Tournament Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x021A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Cynosa Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x022A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Cynosa Chroma V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x025E, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Cynosa Lite", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x023F, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathstalker Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0204, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathstalker V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0295, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Deathstalker V2 Pro TKL (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0298, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Deathstalker V2 Pro TKL (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0296, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathstalker V2 Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0292, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Deathstalker V2 Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0290, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Huntsman", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0227, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Huntsman Elite", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0226, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Huntsman Mini", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0257, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Huntsman Mini Analog", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0282, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Huntsman Tournament Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0243, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Huntsman V2 Analog", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0266, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Huntsman V2 TKL", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x026B, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Huntsman V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x026C, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Huntsman V3 Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02A6, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Huntsman V3 Pro TKL White", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02A7, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Huntsman V3 HE Magnetic Mini", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02E4, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Ornata Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x021E, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Ornata Chroma V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x025D, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Ornata V3", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x028F, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Ornata V3 Rev2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02A1, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Ornata V3 TKL", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02A3, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Ornata V3 X", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0294, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Ornata V3 X Rev2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x02A2, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade (2016)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x020F, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade (Late 2016)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0224, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 14 (2021)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0270, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 14 (2022)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x028C, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 14 (2023)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x029D, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2022)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x028A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2018 Advanced)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0233, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2018 Base)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x023B, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2018 Mercury)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0240, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2019 Advanced)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x023A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2019 Base)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0246, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2019 Mercury)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0245, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2019 Studio)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x024D, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2020 Advanced)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0253, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2020 Base)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0255, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (Late 2020)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0268, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2021 Advanced)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x026D, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (Late 2021 Advanced)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0276, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2021 Base)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x026F, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade 15 (2021 Base)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x027A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro (2016)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0210, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro (2017)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0225, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro (2017 FullHD)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x022F, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro (2019)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0234, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro (Late 2019)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x024C, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro 17 (2020)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0256, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Pro 17 (2021)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0279, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (2016)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0205, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (Late 2016)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0220, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (2017)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x022D, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (Late 2017)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0232, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (2019)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0239, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (Late 2019)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x024A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (2020)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0252, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Blade Stealth (Late 2020)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0259, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Book 13 (2020)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x026A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Abyssus Elite D.Va Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x006A, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Abyssus Essential", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x006B, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0064, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk Essential", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0065, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk Ultimate (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0086, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk Ultimate (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0088, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0085, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0099, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Basilisk V3 35K", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00CB, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Basilisk V3 Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00AA, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3 Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00AB, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3 Pro 35K (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00CC, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3 Pro 35K (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00CD, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3 Pro 35K Phantom Green (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00D6, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3 Pro 35K Phantom Green (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00D7, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V3 X HyperSpeed", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00B9, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Basilisk V4 Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00E2, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Basilisk V4 Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00E3, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Cobra", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00A3, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Cobra Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00AF, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Cobra Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00B0, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0043, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder Elite", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x005C, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder Essential", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x006E, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder Essential V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0098, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder Essential White Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0071, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0084, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder V2 Mini", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x008C, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder V2 Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x007C, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Deathadder V2 Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x007D, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Diamondback", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x004C, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Lancehead 2017 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0059, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Lancehead 2017 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x005A, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Lancehead 2019 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0070, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Lancehead 2019 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x006F, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Lancehead Tournament Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0060, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba 2012 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0024, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba 2012 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0025, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba 2015 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0044, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba 2015 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0045, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba 2018 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0073, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba 2018 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0072, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba Elite", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x006C, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba Hyperflux (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0069, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mamba Tournament Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0046, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0053, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Classic", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0093, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Epic Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x003E, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Left Handed", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x008D, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Hex V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0050, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Trinity", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0067, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Pro (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x008F, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Pro (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0090, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Pro V2 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00A7, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Pro V2 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00A8, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Naga Pro V3 (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00E7, interface: None, usage_page: Some(0x0001), usage: Some(0x03) },
    RazerRegistration { name: "Razer Naga Pro V3 (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00E8, interface: None, usage_page: Some(0x0001), usage: Some(0x03) },
    RazerRegistration { name: "Razer Viper", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0078, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Viper 8kHz", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0091, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Viper Mini", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x008A, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Viper Ultimate (Wired)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x007A, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Viper Ultimate (Wireless)", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x007B, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Orbweaver Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0207, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Tartarus Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0208, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Tartarus Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0244, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Tartarus V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x022B, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Kraken 7.1", handler: RazerHandler::Kraken, vid: 0x1532, pid: 0x0501, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken 7.1", handler: RazerHandler::Kraken, vid: 0x1532, pid: 0x0506, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken 7.1 Chroma", handler: RazerHandler::Kraken, vid: 0x1532, pid: 0x0504, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken 7.1 V2", handler: RazerHandler::Kraken, vid: 0x1532, pid: 0x0510, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken Kitty Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F19, interface: Some(1), usage_page: Some(0x0001), usage: Some(0x03) },
    RazerRegistration { name: "Razer Kraken Kitty Black Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F21, interface: Some(1), usage_page: Some(0x0001), usage: Some(0x03) },
    RazerRegistration { name: "Razer Kraken Kitty Black Edition V2", handler: RazerHandler::KrakenV3, vid: 0x1532, pid: 0x0560, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken Ultimate", handler: RazerHandler::Kraken, vid: 0x1532, pid: 0x0527, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken V3 HyperSense", handler: RazerHandler::KrakenV3, vid: 0x1532, pid: 0x0533, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken V3 X", handler: RazerHandler::KrakenV3, vid: 0x1532, pid: 0x0537, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken V3", handler: RazerHandler::KrakenV3, vid: 0x1532, pid: 0x0549, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken Kitty V2 Pro", handler: RazerHandler::KrakenV3, vid: 0x1532, pid: 0x0554, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken V4 (Wired)", handler: RazerHandler::KrakenV4, vid: 0x1532, pid: 0x056B, interface: Some(5), usage_page: Some(0xFF14), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken V4 (Wireless)", handler: RazerHandler::KrakenV4, vid: 0x1532, pid: 0x056C, interface: Some(5), usage_page: Some(0xFF14), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken Kitty V3 Pro (Wired)", handler: RazerHandler::KrakenV4, vid: 0x1532, pid: 0x0587, interface: Some(5), usage_page: Some(0xFF14), usage: Some(0x01) },
    RazerRegistration { name: "Razer Kraken Kitty V3 Pro (Wireless)", handler: RazerHandler::KrakenV4, vid: 0x1532, pid: 0x0588, interface: Some(5), usage_page: Some(0xFF14), usage: Some(0x01) },
    RazerRegistration { name: "Razer Tiamat 7.1 V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F03, interface: Some(0), usage_page: None, usage: None },
    RazerRegistration { name: "Razer Firefly", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C00, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Firefly V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C04, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Firefly V2 Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C08, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Firefly Hyperflux", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0068, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Goliathus", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C01, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Goliathus Chroma 3XL", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C06, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Goliathus Extended", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C02, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Strider Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0C05, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Base Station Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F08, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Base Station V2 Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F20, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Charging Pad Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F26, interface: Some(0), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Chroma Addressable RGB Controller", handler: RazerHandler::Argb, vid: 0x1532, pid: 0x0F1F, interface: Some(0), usage_page: None, usage: None },
    RazerRegistration { name: "Razer Chroma HDK", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F09, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Chroma Mug Holder", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F07, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Chroma PC Case Lighting Kit", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F0E, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Core", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0215, interface: Some(0), usage_page: Some(0xFF00), usage: Some(0x01) },
    RazerRegistration { name: "Razer Core X", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F1A, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Laptop Stand Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F0D, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Laptop Stand Chroma V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F2B, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Leviathan V2", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0532, interface: Some(2), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Leviathan V2 X", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x054A, interface: Some(0), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Mouse Bungee V3 Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F1D, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mouse Dock Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x007E, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mouse Dock Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00A4, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Mouse Dock V2 Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x00F1, interface: Some(3), usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Lian Li O11 Dynamic - Razer Edition", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F13, interface: Some(2), usage_page: Some(0x0001), usage: Some(0x02) },
    RazerRegistration { name: "Razer Seiren Emote", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F1B, interface: None, usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Thunderbolt 4 Dock Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F21, interface: None, usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Thunderbolt 5 Dock Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0F52, interface: None, usage_page: Some(0x000C), usage: Some(0x01) },
    RazerRegistration { name: "Razer Hanbo Chroma", handler: RazerHandler::Hanbo, vid: 0x1532, pid: 0x0F35, interface: Some(0), usage_page: Some(0xFF00), usage: Some(0x01) },
    RazerRegistration { name: "Razer Nommo Chroma", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0517, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x00) },
    RazerRegistration { name: "Razer Nommo Pro", handler: RazerHandler::Standard, vid: 0x1532, pid: 0x0518, interface: Some(0), usage_page: Some(0x0001), usage: Some(0x00) },
];

pub const RAZER_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(0x1532), Some(0x0024)),
    (Some(0x1532), Some(0x0025)),
    (Some(0x1532), Some(0x003E)),
    (Some(0x1532), Some(0x0043)),
    (Some(0x1532), Some(0x0044)),
    (Some(0x1532), Some(0x0045)),
    (Some(0x1532), Some(0x0046)),
    (Some(0x1532), Some(0x004C)),
    (Some(0x1532), Some(0x0050)),
    (Some(0x1532), Some(0x0053)),
    (Some(0x1532), Some(0x0059)),
    (Some(0x1532), Some(0x005A)),
    (Some(0x1532), Some(0x005C)),
    (Some(0x1532), Some(0x0060)),
    (Some(0x1532), Some(0x0064)),
    (Some(0x1532), Some(0x0065)),
    (Some(0x1532), Some(0x0067)),
    (Some(0x1532), Some(0x0068)),
    (Some(0x1532), Some(0x0069)),
    (Some(0x1532), Some(0x006A)),
    (Some(0x1532), Some(0x006B)),
    (Some(0x1532), Some(0x006C)),
    (Some(0x1532), Some(0x006E)),
    (Some(0x1532), Some(0x006F)),
    (Some(0x1532), Some(0x0070)),
    (Some(0x1532), Some(0x0071)),
    (Some(0x1532), Some(0x0072)),
    (Some(0x1532), Some(0x0073)),
    (Some(0x1532), Some(0x0078)),
    (Some(0x1532), Some(0x007A)),
    (Some(0x1532), Some(0x007B)),
    (Some(0x1532), Some(0x007C)),
    (Some(0x1532), Some(0x007D)),
    (Some(0x1532), Some(0x007E)),
    (Some(0x1532), Some(0x0084)),
    (Some(0x1532), Some(0x0085)),
    (Some(0x1532), Some(0x0086)),
    (Some(0x1532), Some(0x0088)),
    (Some(0x1532), Some(0x008A)),
    (Some(0x1532), Some(0x008C)),
    (Some(0x1532), Some(0x008D)),
    (Some(0x1532), Some(0x008F)),
    (Some(0x1532), Some(0x0090)),
    (Some(0x1532), Some(0x0091)),
    (Some(0x1532), Some(0x0093)),
    (Some(0x1532), Some(0x0098)),
    (Some(0x1532), Some(0x0099)),
    (Some(0x1532), Some(0x00A3)),
    (Some(0x1532), Some(0x00A4)),
    (Some(0x1532), Some(0x00A7)),
    (Some(0x1532), Some(0x00A8)),
    (Some(0x1532), Some(0x00AA)),
    (Some(0x1532), Some(0x00AB)),
    (Some(0x1532), Some(0x00AC)),
    (Some(0x1532), Some(0x00AF)),
    (Some(0x1532), Some(0x00B0)),
    (Some(0x1532), Some(0x00B9)),
    (Some(0x1532), Some(0x00CB)),
    (Some(0x1532), Some(0x00CC)),
    (Some(0x1532), Some(0x00CD)),
    (Some(0x1532), Some(0x00D6)),
    (Some(0x1532), Some(0x00D7)),
    (Some(0x1532), Some(0x00D8)),
    (Some(0x1532), Some(0x00E2)),
    (Some(0x1532), Some(0x00E3)),
    (Some(0x1532), Some(0x00E7)),
    (Some(0x1532), Some(0x00E8)),
    (Some(0x1532), Some(0x00F1)),
    (Some(0x1532), Some(0x0203)),
    (Some(0x1532), Some(0x0204)),
    (Some(0x1532), Some(0x0205)),
    (Some(0x1532), Some(0x0207)),
    (Some(0x1532), Some(0x0208)),
    (Some(0x1532), Some(0x0209)),
    (Some(0x1532), Some(0x020F)),
    (Some(0x1532), Some(0x0210)),
    (Some(0x1532), Some(0x0211)),
    (Some(0x1532), Some(0x0215)),
    (Some(0x1532), Some(0x0216)),
    (Some(0x1532), Some(0x021A)),
    (Some(0x1532), Some(0x021E)),
    (Some(0x1532), Some(0x0220)),
    (Some(0x1532), Some(0x0221)),
    (Some(0x1532), Some(0x0224)),
    (Some(0x1532), Some(0x0225)),
    (Some(0x1532), Some(0x0226)),
    (Some(0x1532), Some(0x0227)),
    (Some(0x1532), Some(0x0228)),
    (Some(0x1532), Some(0x022A)),
    (Some(0x1532), Some(0x022B)),
    (Some(0x1532), Some(0x022D)),
    (Some(0x1532), Some(0x022F)),
    (Some(0x1532), Some(0x0232)),
    (Some(0x1532), Some(0x0233)),
    (Some(0x1532), Some(0x0234)),
    (Some(0x1532), Some(0x0239)),
    (Some(0x1532), Some(0x023A)),
    (Some(0x1532), Some(0x023B)),
    (Some(0x1532), Some(0x023F)),
    (Some(0x1532), Some(0x0240)),
    (Some(0x1532), Some(0x0241)),
    (Some(0x1532), Some(0x0243)),
    (Some(0x1532), Some(0x0244)),
    (Some(0x1532), Some(0x0245)),
    (Some(0x1532), Some(0x0246)),
    (Some(0x1532), Some(0x024A)),
    (Some(0x1532), Some(0x024C)),
    (Some(0x1532), Some(0x024D)),
    (Some(0x1532), Some(0x024E)),
    (Some(0x1532), Some(0x0252)),
    (Some(0x1532), Some(0x0253)),
    (Some(0x1532), Some(0x0255)),
    (Some(0x1532), Some(0x0256)),
    (Some(0x1532), Some(0x0257)),
    (Some(0x1532), Some(0x0258)),
    (Some(0x1532), Some(0x0259)),
    (Some(0x1532), Some(0x025A)),
    (Some(0x1532), Some(0x025B)),
    (Some(0x1532), Some(0x025C)),
    (Some(0x1532), Some(0x025D)),
    (Some(0x1532), Some(0x025E)),
    (Some(0x1532), Some(0x0266)),
    (Some(0x1532), Some(0x0268)),
    (Some(0x1532), Some(0x026A)),
    (Some(0x1532), Some(0x026B)),
    (Some(0x1532), Some(0x026C)),
    (Some(0x1532), Some(0x026D)),
    (Some(0x1532), Some(0x026F)),
    (Some(0x1532), Some(0x0270)),
    (Some(0x1532), Some(0x0271)),
    (Some(0x1532), Some(0x0276)),
    (Some(0x1532), Some(0x0279)),
    (Some(0x1532), Some(0x027A)),
    (Some(0x1532), Some(0x0282)),
    (Some(0x1532), Some(0x0287)),
    (Some(0x1532), Some(0x028A)),
    (Some(0x1532), Some(0x028C)),
    (Some(0x1532), Some(0x028D)),
    (Some(0x1532), Some(0x028F)),
    (Some(0x1532), Some(0x0290)),
    (Some(0x1532), Some(0x0292)),
    (Some(0x1532), Some(0x0293)),
    (Some(0x1532), Some(0x0294)),
    (Some(0x1532), Some(0x0295)),
    (Some(0x1532), Some(0x0296)),
    (Some(0x1532), Some(0x0298)),
    (Some(0x1532), Some(0x029D)),
    (Some(0x1532), Some(0x02A1)),
    (Some(0x1532), Some(0x02A2)),
    (Some(0x1532), Some(0x02A3)),
    (Some(0x1532), Some(0x02A5)),
    (Some(0x1532), Some(0x02A6)),
    (Some(0x1532), Some(0x02A7)),
    (Some(0x1532), Some(0x02B3)),
    (Some(0x1532), Some(0x02B4)),
    (Some(0x1532), Some(0x02D2)),
    (Some(0x1532), Some(0x02D4)),
    (Some(0x1532), Some(0x02D5)),
    (Some(0x1532), Some(0x02D7)),
    (Some(0x1532), Some(0x02E4)),
    (Some(0x1532), Some(0x0501)),
    (Some(0x1532), Some(0x0504)),
    (Some(0x1532), Some(0x0506)),
    (Some(0x1532), Some(0x0510)),
    (Some(0x1532), Some(0x0517)),
    (Some(0x1532), Some(0x0518)),
    (Some(0x1532), Some(0x0527)),
    (Some(0x1532), Some(0x0532)),
    (Some(0x1532), Some(0x0533)),
    (Some(0x1532), Some(0x0537)),
    (Some(0x1532), Some(0x0549)),
    (Some(0x1532), Some(0x054A)),
    (Some(0x1532), Some(0x0554)),
    (Some(0x1532), Some(0x0560)),
    (Some(0x1532), Some(0x056B)),
    (Some(0x1532), Some(0x056C)),
    (Some(0x1532), Some(0x0587)),
    (Some(0x1532), Some(0x0588)),
    (Some(0x1532), Some(0x0A24)),
    (Some(0x1532), Some(0x0C00)),
    (Some(0x1532), Some(0x0C01)),
    (Some(0x1532), Some(0x0C02)),
    (Some(0x1532), Some(0x0C04)),
    (Some(0x1532), Some(0x0C05)),
    (Some(0x1532), Some(0x0C06)),
    (Some(0x1532), Some(0x0C08)),
    (Some(0x1532), Some(0x0F03)),
    (Some(0x1532), Some(0x0F07)),
    (Some(0x1532), Some(0x0F08)),
    (Some(0x1532), Some(0x0F09)),
    (Some(0x1532), Some(0x0F0D)),
    (Some(0x1532), Some(0x0F0E)),
    (Some(0x1532), Some(0x0F13)),
    (Some(0x1532), Some(0x0F19)),
    (Some(0x1532), Some(0x0F1A)),
    (Some(0x1532), Some(0x0F1B)),
    (Some(0x1532), Some(0x0F1D)),
    (Some(0x1532), Some(0x0F1F)),
    (Some(0x1532), Some(0x0F20)),
    (Some(0x1532), Some(0x0F21)),
    (Some(0x1532), Some(0x0F26)),
    (Some(0x1532), Some(0x0F2B)),
    (Some(0x1532), Some(0x0F35)),
    (Some(0x1532), Some(0x0F52)),
];

pub struct RazerController {
    dev: Box<dyn HidTransport>,
    argb_dev: Option<Box<dyn HidTransport>>,
    handler: RazerHandler,
    pid: u16,
    report_index: u8,
    matrix_type: RazerMatrixType,
    transaction_id: u8,
    led_id: u8,
    rows: u32,
    cols: u32,
    wireless_flag: u8,
    kraken_addrs: KrakenAddrs,
    state: ControllerState,
}

#[derive(Debug, Clone, Copy)]
struct KrakenAddrs {
    led_mode: u16,
    custom: u16,
    breathing_1: u16,
}

impl Default for KrakenAddrs {
    fn default() -> Self {
        Self {
            led_mode: 0x1008,
            custom: 0x1189,
            breathing_1: 0x15DE,
        }
    }
}

impl RazerController {
    pub fn open_with_transport(
        dev: Box<dyn HidTransport>,
        argb_dev: Option<Box<dyn HidTransport>>,
        handler: RazerHandler,
        spec: &RazerDeviceSpec,
        location: String,
    ) -> Result<Self> {
        let mut zones = Vec::with_capacity(spec.zones.len());
        let mut leds = Vec::new();
        let mut led_idx = 0u32;

        for z in spec.zones {
            let count = (z.rows * z.cols).max(1);
            let matrix_map = if z.zone_type == ZoneType::Matrix {
                let total = (z.rows * z.cols) as usize;
                Some(MatrixMap {
                    height: z.rows,
                    width: z.cols,
                    map: (0..total as u32).collect(),
                })
            } else {
                None
            };
            let is_argb = spec.matrix_type == RazerMatrixType::ExtendedArgb;
            zones.push(Zone {
                name: z.name.into(),
                zone_type: z.zone_type,
                start_idx: led_idx as usize,
                leds_count: if is_argb { 0 } else { count },
                leds_min: if is_argb { 0 } else { count },
                leds_max: count,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            });
            if !is_argb {
                for i in 0..count {
                    leds.push(Led {
                        name: if count == 1 && spec.zones.len() == 1 {
                            z.name.into()
                        } else if count == 1 {
                            z.name.into()
                        } else {
                            format!("{} LED {}", z.name, i + 1)
                        },
                        value: led_idx,
                    });
                    led_idx += 1;
                }
            }
        }

        let total_colors = leds.len();
        let modes = build_modes_for(handler, spec);
        let max_bright: u8 = if spec.pid == 0x0098 || handler == RazerHandler::Hanbo {
            100
        } else {
            255
        };

        let mut modes = modes;
        for m in &mut modes {
            if m.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                m.brightness_max = max_bright as u32;
                m.brightness = max_bright as u32;
            }
        }

        let wireless_flag = match spec.pid {
            0x056C | 0x0588 => 0x80,
            _ => 0x00,
        };

        let kraken_addrs = match spec.pid {
            0x0510 | 0x0527 => KrakenAddrs {
                led_mode: 0x172D,
                custom: 0x1189,
                breathing_1: 0x1741,
            },
            _ => KrakenAddrs::default(),
        };

        let report_index = match spec.pid {
            0x0532 | 0x054A => 0x07, // Leviathan V2 / V2 X
            _ => 0x00,
        };

        let mut ctrl = Self {
            dev,
            argb_dev,
            handler,
            pid: spec.pid,
            report_index,
            matrix_type: spec.matrix_type,
            transaction_id: spec.transaction_id,
            led_id: spec.led_id,
            rows: spec.rows.max(1),
            cols: spec.cols.max(1),
            wireless_flag,
            kraken_addrs,
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Razer".into(),
                description: format!("Razer {} Device", match handler {
                    RazerHandler::Argb => "Addressable RGB",
                    RazerHandler::Kraken => "Kraken",
                    RazerHandler::KrakenV3 => "Kraken V3",
                    RazerHandler::KrakenV4 => "Kraken V4",
                    RazerHandler::Hanbo => "Hanbo",
                    RazerHandler::Standard => "Chroma",
                }),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: spec.device_type,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones,
                leds,
                colors: vec![RgbColor::BLACK; total_colors],
            },
        };

        match handler {
            RazerHandler::Standard | RazerHandler::Argb => {
                if let Ok(fw) = ctrl.query_firmware() {
                    ctrl.state.version = fw;
                }
                if let Ok(serial) = ctrl.query_serial() {
                    ctrl.state.serial = serial;
                }
                if handler == RazerHandler::Argb {
                    let startup = ctrl.build_report(0x00, 0x44, 0x01, &[0x00]);
                    let _ = ctrl.dev.send_feature_report(&startup);
                }
            }
            RazerHandler::Kraken => {
                if let Ok((fw, serial)) = ctrl.query_kraken_info() {
                    ctrl.state.version = fw;
                    ctrl.state.serial = serial;
                }
            }
            RazerHandler::KrakenV3 => {
                if let Ok((fw, serial)) = ctrl.query_kraken_info() {
                    ctrl.state.version = fw;
                    ctrl.state.serial = serial;
                }
            }
            RazerHandler::KrakenV4 => {
                if let Ok((fw, serial)) = ctrl.query_kraken_v4_info() {
                    ctrl.state.version = fw;
                    ctrl.state.serial = serial;
                }
            }
            RazerHandler::Hanbo => {
                ctrl.init_hanbo();
            }
        }

        info!(
            "Initialized {} (PID: 0x{:04X}, FW: {}, Serial: {})",
            ctrl.state.name, spec.pid, ctrl.state.version, ctrl.state.serial
        );
        Ok(ctrl)
    }

    fn build_report(
        &self,
        command_class: u8,
        command_id: u8,
        data_size: u8,
        args: &[u8],
    ) -> [u8; RAZER_REPORT_LEN] {
        let mut buf = [0u8; RAZER_REPORT_LEN];
        buf[0] = self.report_index; // report_id
        buf[1] = 0x00; // status
        buf[2] = self.transaction_id;
        buf[3] = 0x00; // remaining_packets hi
        buf[4] = 0x00; // remaining_packets lo
        buf[5] = 0x00; // protocol_type
        buf[6] = data_size;
        buf[7] = command_class;
        buf[8] = command_id;
        let copy_len = args.len().min(80);
        buf[9..9 + copy_len].copy_from_slice(&args[..copy_len]);

        // CRC: XOR of bytes 3..=88
        let mut crc: u8 = 0;
        for &b in &buf[3..=88] {
            crc ^= b;
        }
        buf[89] = crc;
        buf[90] = 0x00;
        buf
    }

    fn send_and_recv(
        &self,
        command_class: u8,
        command_id: u8,
        data_size: u8,
        args: &[u8],
    ) -> Result<[u8; RAZER_REPORT_LEN]> {
        let req = self.build_report(command_class, command_id, data_size, args);
        self.dev.send_feature_report(&req)?;
        thread::sleep(Duration::from_micros(800));
        let mut resp = [0u8; RAZER_REPORT_LEN];
        resp[0] = self.report_index;
        let _ = self.dev.get_feature_report(&mut resp);
        Ok(resp)
    }

    fn query_firmware(&self) -> Result<String> {
        let resp = self.send_and_recv(0x00, 0x81, 0x02, &[])?;
        Ok(format!("v{}.{}", resp[9], resp[10]))
    }

    fn query_serial(&self) -> Result<String> {
        let resp = self.send_and_recv(0x00, 0x82, 0x16, &[])?;
        let s: String = resp[9..31]
            .iter()
            .take_while(|&&b| b != 0 && b >= 32 && b <= 126)
            .map(|&b| b as char)
            .collect();
        Ok(s)
    }

    fn query_kraken_info(&self) -> Result<(String, String)> {
        let mut req = [0u8; RAZER_KRAKEN_REPORT_LEN];
        req[0] = 0x04;
        req[1] = 0x20;
        req[2] = 0x02;
        req[3] = 0x00;
        req[4] = 0x30;
        let _ = self.dev.write(&req);
        let mut resp = [0u8; RAZER_KRAKEN_REPORT_LEN];
        let n = self.dev.read_timeout(&mut resp, 50).unwrap_or(0);
        let fw = if n >= 4 && resp[0] == 0x05 {
            format!("v{}.{}", resp[2], resp[3])
        } else {
            String::new()
        };

        let mut sreq = [0u8; RAZER_KRAKEN_REPORT_LEN];
        sreq[0] = 0x04;
        sreq[1] = 0x20;
        sreq[2] = 0x16;
        sreq[3] = 0x7F;
        sreq[4] = 0x00;
        let _ = self.dev.write(&sreq);
        let mut sresp = [0u8; RAZER_KRAKEN_REPORT_LEN];
        let sn = self.dev.read_timeout(&mut sresp, 50).unwrap_or(0);
        let serial = if sn >= 23 && sresp[0] == 0x05 {
            sresp[1..23]
                .iter()
                .take_while(|&&b| b != 0)
                .map(|&b| if (32..=126).contains(&b) { b as char } else { ' ' })
                .collect::<String>()
                .trim()
                .to_string()
        } else {
            String::new()
        };
        Ok((fw, serial))
    }

    fn build_kraken_v4_report(
        &self,
        command_class: u8,
        command_id: u8,
        data_size: u8,
        args: &[u8],
    ) -> [u8; RAZER_KRAKEN_V4_REPORT_LEN] {
        let mut buf = [0u8; RAZER_KRAKEN_V4_REPORT_LEN];
        buf[0] = 0x02;
        buf[1] = 0x00;
        buf[2] = self.transaction_id;
        buf[3] = 0x00;
        buf[4] = 0x00;
        buf[5] = 0x00;
        buf[6] = data_size;
        buf[7] = command_class;
        buf[8] = command_id;
        buf[9] = self.wireless_flag;
        let len = args.len().min(52);
        buf[10..10 + len].copy_from_slice(&args[..len]);
        let mut crc: u8 = 0;
        for &b in &buf[..61] {
            crc ^= b;
        }
        buf[62] = crc;
        buf[63] = 0x00;
        buf
    }

    fn query_kraken_v4_info(&self) -> Result<(String, String)> {
        let req = self.build_kraken_v4_report(0x00, 0x00, 0x04, &[0x02]);
        let _ = self.dev.write(&req);
        let mut resp = [0u8; RAZER_KRAKEN_V4_REPORT_LEN];
        let n = self.dev.read_timeout(&mut resp, 50).unwrap_or(0);
        let fw = if n >= 17 {
            format!("v{}.{}.{}.{}", resp[13], resp[14], resp[15], resp[16])
        } else {
            String::new()
        };
        let sreq = self.build_kraken_v4_report(0x00, 0x00, 0x04, &[0x00]);
        let _ = self.dev.write(&sreq);
        let mut sresp = [0u8; RAZER_KRAKEN_V4_REPORT_LEN];
        let sn = self.dev.read_timeout(&mut sresp, 50).unwrap_or(0);
        let serial = if sn >= 28 {
            sresp[13..28]
                .iter()
                .take_while(|&&b| b != 0)
                .map(|&b| if (32..=126).contains(&b) { b as char } else { ' ' })
                .collect::<String>()
                .trim()
                .to_string()
        } else {
            String::new()
        };
        Ok((fw, serial))
    }

    fn init_hanbo(&mut self) {
        let mut req = [0u8; RAZER_HANBO_REPORT_LEN];
        req[1] = 0x01;
        req[2] = 0x01;
        let _ = self.dev.write(&req);
        let mut resp = [0u8; RAZER_HANBO_REPORT_LEN];
        let _ = self.dev.read_timeout(&mut resp, 10);
        if self.dev.read_timeout(&mut resp, 10).unwrap_or(0) >= 31 && resp[0] == 0x02 {
            self.state.serial = resp[2..17]
                .iter()
                .take_while(|&&b| b != 0)
                .map(|&b| b as char)
                .collect();
            self.state.version = format!(
                "{}.{}.{}",
                resp[29],
                (resp[30] >> 4) & 0x0F,
                resp[30] & 0x0F
            );
        }
        let _ = self.set_hanbo_direct_mode();
    }

    fn set_hanbo_direct_mode(&self) -> Result<()> {
        let mut req = [0u8; RAZER_HANBO_REPORT_LEN];
        let mut resp = [0u8; RAZER_HANBO_REPORT_LEN];
        req[1] = 0x82;
        req[2] = 0x01;
        self.dev.write(&req)?;
        let _ = self.dev.read_timeout(&mut resp, 2);

        req[1] = 0x80;
        req[2] = 0x01;
        req[3] = 0x00;
        req[4] = 0x01;
        self.dev.write(&req)?;
        let _ = self.dev.read_timeout(&mut resp, 2);

        req[3] = 0x01;
        self.dev.write(&req)?;
        let _ = self.dev.read_timeout(&mut resp, 2);

        let mut commit = [0u8; RAZER_HANBO_REPORT_LEN];
        commit[1] = 0x82;
        commit[2] = 0x01;
        self.dev.write(&commit)?;
        let _ = self.dev.read_timeout(&mut resp, 2);
        Ok(())
    }

    fn set_brightness(&self, brightness: u8) -> Result<()> {
        match self.handler {
            RazerHandler::Standard | RazerHandler::Argb => match self.matrix_type {
                RazerMatrixType::Standard | RazerMatrixType::Linear => {
                    let args = [0x00, self.led_id, brightness];
                    let _ = self.send_and_recv(0x03, 0x03, 0x03, &args)?;
                }
                RazerMatrixType::Extended => {
                    let args = [0x00, self.led_id, brightness];
                    let _ = self.send_and_recv(0x0F, 0x04, 0x03, &args)?;
                }
                RazerMatrixType::ExtendedArgb => {
                    for ch in 0x1Au8..=0x1Fu8 {
                        let args = [0x00, ch, brightness];
                        let _ = self.send_and_recv(0x0F, 0x04, 0x03, &args)?;
                    }
                }
                RazerMatrixType::Custom => {
                    if self.pid == 0x0207 {
                        let args = [0x00, self.led_id, brightness];
                        let _ = self.send_and_recv(0x03, 0x03, 0x03, &args)?;
                    }
                }
                RazerMatrixType::None => {}
            },
            RazerHandler::Kraken => {}
            RazerHandler::KrakenV3 => {
                let mut pkt = [0u8; RAZER_KRAKEN_V3_REPORT_LEN];
                pkt[0] = 0x40;
                pkt[1] = 0x02;
                pkt[4] = brightness;
                self.dev.write(&pkt)?;
            }
            RazerHandler::KrakenV4 => {
                let req = self.build_kraken_v4_report(0x00, 0x00, 0x05, &[0xC1, 0x00, 0x01, brightness]);
                self.dev.write(&req)?;
            }
            RazerHandler::Hanbo => {
                for zone_flag in [0x00u8, 0x01u8] {
                    let mut req = [0u8; RAZER_HANBO_REPORT_LEN];
                    req[1] = 0x70;
                    req[2] = 0x01;
                    req[3] = zone_flag;
                    req[4] = brightness;
                    self.dev.write(&req)?;
                    let mut resp = [0u8; RAZER_HANBO_REPORT_LEN];
                    let _ = self.dev.read_timeout(&mut resp, 2);
                }
            }
        }
        Ok(())
    }

    fn send_direct_colors(&self, colors: &[RgbColor]) -> Result<()> {
        match self.handler {
            RazerHandler::Standard => self.send_standard_direct_colors(colors),
            RazerHandler::Argb => self.send_argb_direct_colors(),
            RazerHandler::Kraken => {
                let c = colors.first().copied().unwrap_or(RgbColor::BLACK);
                let mut rgb_req = [0u8; RAZER_KRAKEN_REPORT_LEN];
                rgb_req[0] = 0x04;
                rgb_req[1] = 0x40;
                rgb_req[2] = 0x03;
                rgb_req[3] = (self.kraken_addrs.custom >> 8) as u8;
                rgb_req[4] = (self.kraken_addrs.custom & 0xFF) as u8;
                rgb_req[5] = c.r();
                rgb_req[6] = c.g();
                rgb_req[7] = c.b();
                self.dev.write(&rgb_req)?;

                let mut eff_req = [0u8; RAZER_KRAKEN_REPORT_LEN];
                eff_req[0] = 0x04;
                eff_req[1] = 0x40;
                eff_req[2] = 0x01;
                eff_req[3] = (self.kraken_addrs.led_mode >> 8) as u8;
                eff_req[4] = (self.kraken_addrs.led_mode & 0xFF) as u8;
                eff_req[5] = 0x01; // on_off_static
                self.dev.write(&eff_req)?;
                Ok(())
            }
            RazerHandler::KrakenV3 => {
                let mut mode_pkt = [0u8; RAZER_KRAKEN_V3_REPORT_LEN];
                mode_pkt[0] = 0x40;
                mode_pkt[1] = 0x01;
                mode_pkt[3] = 0x0F;
                mode_pkt[4] = 0x08;
                self.dev.write(&mode_pkt)?;

                let mut pkt = [0u8; RAZER_KRAKEN_V3_REPORT_LEN];
                pkt[0] = 0x40;
                pkt[1] = 0x03;
                let count = colors.len().min(4);
                for (i, c) in colors.iter().take(count).enumerate() {
                    pkt[3 + i * 3] = c.r();
                    pkt[4 + i * 3] = c.g();
                    pkt[5 + i * 3] = c.b();
                }
                self.dev.write(&pkt)?;
                Ok(())
            }
            RazerHandler::KrakenV4 => {
                let count = colors.len().min(self.cols as usize).min(15);
                if count == 0 {
                    return Ok(());
                }
                let mut args = [0u8; 52];
                args[2] = 0x00;
                args[3] = 0x00;
                args[4] = (count - 1) as u8;
                for (i, c) in colors.iter().take(count).enumerate() {
                    args[5 + i * 3] = c.r();
                    args[6 + i * 3] = c.g();
                    args[7 + i * 3] = c.b();
                }
                let data_size = (5 + count * 3) as u8;
                let req = self.build_kraken_v4_report(0x0F, 0x03, data_size, &args[..data_size as usize]);
                self.dev.write(&req)?;
                Ok(())
            }
            RazerHandler::Hanbo => {
                for (zone_idx, z) in self.state.zones.iter().enumerate() {
                    let mut req = [0u8; RAZER_HANBO_REPORT_LEN];
                    req[1] = if zone_idx == 0 { 0x32 } else { 0x40 };
                    req[2..9].copy_from_slice(&[0x01, 0x07, 0x00, 0x00, 0x00, 0x00, zone_idx as u8]);
                    let start = z.start_idx as usize;
                    let end = (start + z.leds_count as usize).min(colors.len());
                    let mut j = 9usize;
                    for c in &colors[start..end] {
                        if j + 3 > RAZER_HANBO_REPORT_LEN {
                            break;
                        }
                        req[j] = c.g();
                        req[j + 1] = c.r();
                        req[j + 2] = c.b();
                        j += 3;
                    }
                    self.dev.write(&req)?;
                }
                Ok(())
            }
        }
    }

    fn send_standard_direct_colors(&self, colors: &[RgbColor]) -> Result<()> {
        match self.matrix_type {
            RazerMatrixType::Extended => {
                let cols = self.cols.min(24) as usize;
                if cols == 0 || colors.is_empty() {
                    return Ok(());
                }
                for row in 0..self.rows {
                    let start_idx = (row as usize) * (self.cols as usize);
                    if start_idx >= colors.len() {
                        break;
                    }
                    let count = (colors.len() - start_idx).min(cols);
                    let mut frame_args = [0u8; 80];
                    frame_args[2] = row as u8;
                    frame_args[3] = 0x00;
                    frame_args[4] = (count - 1) as u8;
                    for (i, c) in colors[start_idx..start_idx + count].iter().enumerate() {
                        frame_args[5 + i * 3] = c.r();
                        frame_args[6 + i * 3] = c.g();
                        frame_args[7 + i * 3] = c.b();
                    }
                    let data_size = (5 + count * 3) as u8;
                    let _ = self.send_and_recv(0x0F, 0x03, data_size, &frame_args[..data_size as usize])?;
                }
                let mut mode_args = [0u8; 12];
                mode_args[0] = 0x00; // storage: NOSTORE
                mode_args[1] = 0x00; // led_id = 0 for custom frame
                mode_args[2] = 0x08; // custom frame
                let _ = self.send_and_recv(0x0F, 0x02, 0x0C, &mode_args)?;
            }
            RazerMatrixType::Standard => {
                let cols = self.cols.min(25) as usize;
                if cols == 0 || colors.is_empty() {
                    return Ok(());
                }
                for row in 0..self.rows {
                    let start_idx = (row as usize) * (self.cols as usize);
                    if start_idx >= colors.len() {
                        break;
                    }
                    let count = (colors.len() - start_idx).min(cols);
                    let mut frame_args = [0u8; 80];
                    frame_args[0] = 0xFF;
                    frame_args[1] = row as u8;
                    frame_args[2] = 0x00;
                    frame_args[3] = (count - 1) as u8;
                    for (i, c) in colors[start_idx..start_idx + count].iter().enumerate() {
                        frame_args[4 + i * 3] = c.r();
                        frame_args[5 + i * 3] = c.g();
                        frame_args[6 + i * 3] = c.b();
                    }
                    let data_size = (4 + count * 3) as u8;
                    let _ = self.send_and_recv(0x03, 0x0B, data_size, &frame_args[..data_size as usize])?;
                }
                let _ = self.send_and_recv(0x03, 0x0A, 0x02, &[0x05, 0x00])?;
            }
            RazerMatrixType::Linear => {
                let count = colors.len().min(self.cols as usize).min(24);
                if count == 0 {
                    return Ok(());
                }
                let mut frame_args = [0u8; 80];
                frame_args[0] = 0x00;
                frame_args[1] = (count - 1) as u8;
                for (i, c) in colors.iter().take(count).enumerate() {
                    frame_args[2 + i * 3] = c.r();
                    frame_args[3 + i * 3] = c.g();
                    frame_args[4 + i * 3] = c.b();
                }
                let _ = self.send_and_recv(0x03, 0x0C, 0x32, &frame_args[..50])?;
                let _ = self.send_and_recv(0x03, 0x0A, 0x02, &[0x05, 0x00])?;
            }
            RazerMatrixType::Custom => {
                let c0 = colors.first().copied().unwrap_or(RgbColor::BLACK);
                let c1 = colors.get(1).copied().unwrap_or(RgbColor::BLACK);
                match self.pid {
                    0x0208 => {
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, 0x05, c0.r(), c0.g(), c0.b()])?;
                        let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, 0x05, 0x00])?;
                    }
                    0x0043 => {
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, 0x01, c0.r(), c0.g(), c0.b()])?;
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, 0x04, c1.r(), c1.g(), c1.b()])?;
                        let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, 0x01, 0x00])?;
                        let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, 0x04, 0x00])?;
                    }
                    0x003E => {
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, 0x01, c0.r(), c0.g(), c0.b()])?;
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, 0x05, c1.r(), c1.g(), c1.b()])?;
                        let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, 0x01, 0x00])?;
                        let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, 0x05, 0x00])?;
                    }
                    0x0024 | 0x0025 => {
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, 0x01, c0.r(), c0.g(), c0.b()])?;
                        let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, 0x01, 0x00])?;
                    }
                    0x0207 => {
                        let cols = self.cols.min(5) as usize;
                        for row in 0..self.rows {
                            let start = (row as usize) * cols;
                            if start >= colors.len() {
                                break;
                            }
                            let mut frame_args = [0u8; 80];
                            frame_args[0] = 0xFF;
                            frame_args[1] = (row + 1) as u8;
                            frame_args[2] = 0x01;
                            if row != 3 {
                                let count = (colors.len() - start).min(cols);
                                frame_args[3] = count as u8;
                                for (i, c) in colors[start..start + count].iter().enumerate() {
                                    frame_args[4 + i * 3] = c.r();
                                    frame_args[5 + i * 3] = c.g();
                                    frame_args[6 + i * 3] = c.b();
                                }
                                let ds = (4 + count * 3) as u8;
                                let _ = self.send_and_recv(0x03, 0x0B, ds, &frame_args[..ds as usize])?;
                            } else {
                                frame_args[3] = 0x06;
                                let c_slice = &colors[start..];
                                if let Some(first) = c_slice.first() {
                                    frame_args[4] = first.r();
                                    frame_args[5] = first.g();
                                    frame_args[6] = first.b();
                                }
                                for (i, c) in c_slice.iter().skip(1).take(4).enumerate() {
                                    frame_args[10 + i * 3] = c.r();
                                    frame_args[11 + i * 3] = c.g();
                                    frame_args[12 + i * 3] = c.b();
                                }
                                let _ = self.send_and_recv(0x03, 0x0B, 22, &frame_args[..22])?;
                            }
                        }
                        let _ = self.send_and_recv(0x03, 0x0A, 0x02, &[0x05, 0x00])?;
                    }
                    _ => {}
                }
            }
            RazerMatrixType::ExtendedArgb | RazerMatrixType::None => {}
        }
        Ok(())
    }

    fn send_argb_direct_colors(&self) -> Result<()> {
        let Some(transport) = self.argb_dev.as_deref() else {
            return Ok(());
        };
        for (row_idx, z) in self.state.zones.iter().enumerate() {
            if z.leds_count == 0 {
                continue;
            }
            let mut pkt = [0u8; RAZER_ARGB_REPORT_LEN];
            pkt[0] = 0x00;
            pkt[1] = if row_idx < 5 { 0x04 } else { 0x84 };
            pkt[2] = row_idx as u8;
            pkt[3] = row_idx as u8;
            pkt[4] = 0x00;
            pkt[5] = (z.leds_count - 1) as u8;
            let start = z.start_idx as usize;
            let end = (start + z.leds_count as usize).min(self.state.colors.len());
            for (i, c) in self.state.colors[start..end].iter().take(80).enumerate() {
                pkt[6 + i * 3] = c.r();
                pkt[7 + i * 3] = c.g();
                pkt[8 + i * 3] = c.b();
            }
            transport.send_feature_report(&pkt)?;
        }
        Ok(())
    }

    fn send_extended_effect(
        &self,
        effect_id: u8,
        flags: u8,
        rate: u8,
        colors: &[RgbColor],
    ) -> Result<()> {
        if self.matrix_type == RazerMatrixType::Custom {
            if self.pid == 0x0207 {
                match effect_id {
                    0x00 => {
                        let _ = self.send_and_recv(0x03, 0x0A, 0x01, &[0x00])?;
                    }
                    0x01 => {
                        let c = colors.first().copied().unwrap_or(RgbColor::WHITE);
                        let _ = self.send_and_recv(0x03, 0x0A, 0x04, &[0x06, c.r(), c.g(), c.b()])?;
                    }
                    0x02 => {
                        let mut args = [0u8; 8];
                        args[0] = 0x03;
                        if colors.is_empty() {
                            args[1] = 0x03;
                        } else if colors.len() == 1 {
                            args[1] = 0x01;
                            args[2] = colors[0].r();
                            args[3] = colors[0].g();
                            args[4] = colors[0].b();
                        } else {
                            args[1] = 0x02;
                            args[2] = colors[0].r();
                            args[3] = colors[0].g();
                            args[4] = colors[0].b();
                            args[5] = colors[1].r();
                            args[6] = colors[1].g();
                            args[7] = colors[1].b();
                        }
                        let _ = self.send_and_recv(0x03, 0x0A, 0x08, &args)?;
                    }
                    0x03 => {
                        let _ = self.send_and_recv(0x03, 0x0A, 0x01, &[0x04])?;
                    }
                    0x04 => {
                        let _ = self.send_and_recv(0x03, 0x0A, 0x02, &[0x01, flags.max(1)])?;
                    }
                    _ => {}
                }
            } else {
                let led_ids: &[u8] = match self.pid {
                    0x0208 => &[0x05],
                    0x0043 => &[0x01, 0x04],
                    0x003E => &[0x01, 0x05],
                    0x0024 | 0x0025 => &[0x01],
                    _ => &[self.led_id],
                };
                let (eff_byte, rgb_opt): (u8, Option<RgbColor>) = match effect_id {
                    0x00 => (0x00, Some(RgbColor::BLACK)),
                    0x01 => (0x00, Some(colors.first().copied().unwrap_or(RgbColor::WHITE))),
                    0x02 => (0x02, Some(colors.first().copied().unwrap_or(RgbColor::GREEN))),
                    0x03 => (0x04, None),
                    _ => (0x00, None),
                };
                for &lid in led_ids {
                    if let Some(c) = rgb_opt {
                        let _ = self.send_and_recv(0x03, 0x01, 0x05, &[0x00, lid, c.r(), c.g(), c.b()])?;
                    }
                    let _ = self.send_and_recv(0x03, 0x02, 0x03, &[0x00, lid, eff_byte])?;
                }
            }
            return Ok(());
        }

        if self.matrix_type == RazerMatrixType::Standard || self.matrix_type == RazerMatrixType::Linear {
            match effect_id {
                0x00 => {
                    let _ = self.send_and_recv(0x03, 0x0A, 0x01, &[0x00])?;
                }
                0x01 => {
                    let c = colors.first().copied().unwrap_or(RgbColor::WHITE);
                    let _ = self.send_and_recv(0x03, 0x0A, 0x04, &[0x06, c.r(), c.g(), c.b()])?;
                }
                0x02 => {
                    let mut args = [0u8; 8];
                    args[0] = 0x03;
                    if colors.is_empty() {
                        args[1] = 0x03;
                    } else if colors.len() == 1 {
                        args[1] = 0x01;
                        args[2] = colors[0].r();
                        args[3] = colors[0].g();
                        args[4] = colors[0].b();
                    } else {
                        args[1] = 0x02;
                        args[2] = colors[0].r();
                        args[3] = colors[0].g();
                        args[4] = colors[0].b();
                        args[5] = colors[1].r();
                        args[6] = colors[1].g();
                        args[7] = colors[1].b();
                    }
                    let _ = self.send_and_recv(0x03, 0x0A, 0x08, &args)?;
                }
                0x03 => {
                    let _ = self.send_and_recv(0x03, 0x0A, 0x01, &[0x04])?;
                }
                0x04 => {
                    let _ = self.send_and_recv(0x03, 0x0A, 0x02, &[0x01, flags.max(1)])?;
                }
                _ => {}
            }
            return Ok(());
        }

        let mut args = [0u8; 16];
        args[0] = 0x00; // storage
        args[1] = self.led_id;
        args[2] = effect_id;
        args[3] = flags;
        args[4] = rate;
        let count = colors.len().min(2);
        args[5] = count as u8;
        for (i, c) in colors.iter().take(count).enumerate() {
            args[6 + i * 3] = c.r();
            args[7 + i * 3] = c.g();
            args[8 + i * 3] = c.b();
        }
        let data_size = (6 + count * 3) as u8;
        let _ = self.send_and_recv(0x0F, 0x02, data_size, &args)?;
        Ok(())
    }
}

impl RgbController for RazerController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let active_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MODE_DIRECT);

        if active_val == MODE_DIRECT {
            let colors = self.state.colors.clone();
            self.send_direct_colors(&colors)?;
        } else if active_val == MODE_STATIC {
            let color = self
                .state
                .modes
                .get(self.state.active_mode)
                .and_then(|m| m.colors.first().copied())
                .or_else(|| self.state.colors.first().copied())
                .unwrap_or(RgbColor::BLACK);
            match self.handler {
                RazerHandler::Standard | RazerHandler::Argb => {
                    self.send_extended_effect(0x01, 0x00, 0x00, &[color])?;
                }
                RazerHandler::Kraken => {
                    let mut rgb_req = [0u8; RAZER_KRAKEN_REPORT_LEN];
                    rgb_req[0] = 0x04;
                    rgb_req[1] = 0x40;
                    rgb_req[2] = 0x03;
                    rgb_req[3] = (self.kraken_addrs.breathing_1 >> 8) as u8;
                    rgb_req[4] = (self.kraken_addrs.breathing_1 & 0xFF) as u8;
                    rgb_req[5] = color.r();
                    rgb_req[6] = color.g();
                    rgb_req[7] = color.b();
                    self.dev.write(&rgb_req)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            let _ = self.set_brightness(mode.brightness.min(255) as u8);
        }

        match self.handler {
            RazerHandler::Standard | RazerHandler::Argb => match mode.value {
                MODE_DIRECT => {
                    let colors = self.state.colors.clone();
                    self.send_direct_colors(&colors)?;
                }
                MODE_OFF => {
                    self.send_extended_effect(0x00, 0x00, 0x00, &[])?;
                }
                MODE_STATIC => {
                    let color = mode
                        .colors
                        .first()
                        .copied()
                        .or_else(|| self.state.colors.first().copied())
                        .unwrap_or(RgbColor::WHITE);
                    self.send_extended_effect(0x01, 0x00, 0x00, &[color])?;
                }
                MODE_BREATHING => match mode.color_mode {
                    ModeColorMode::Random => {
                        self.send_extended_effect(0x02, 0x00, 0x00, &[])?;
                    }
                    _ => {
                        let cols = if mode.colors.is_empty() {
                            vec![RgbColor::GREEN]
                        } else {
                            mode.colors.clone()
                        };
                        self.send_extended_effect(0x02, cols.len().min(2) as u8, 0x00, &cols)?;
                    }
                },
                MODE_SPECTRUM_CYCLE => {
                    self.send_extended_effect(0x03, 0x00, 0x00, &[])?;
                }
                MODE_WAVE => {
                    let dir = if mode.direction == ModeDirection::Left { 2 } else { 1 };
                    self.send_extended_effect(0x04, dir, 0x28, &[])?;
                }
                MODE_REACTIVE => {
                    let speed = mode.speed.clamp(1, 4) as u8;
                    let col = mode.colors.first().copied().unwrap_or(RgbColor::GREEN);
                    self.send_extended_effect(0x05, 0x00, speed, &[col])?;
                }
                _ => {}
            },
            RazerHandler::Kraken => {
                let mut eff_req = [0u8; RAZER_KRAKEN_REPORT_LEN];
                eff_req[0] = 0x04;
                eff_req[1] = 0x40;
                eff_req[2] = 0x01;
                eff_req[3] = (self.kraken_addrs.led_mode >> 8) as u8;
                eff_req[4] = (self.kraken_addrs.led_mode & 0xFF) as u8;
                match mode.value {
                    MODE_DIRECT => {
                        let colors = self.state.colors.clone();
                        self.send_direct_colors(&colors)?;
                    }
                    MODE_OFF => {
                        eff_req[5] = 0x00;
                        self.dev.write(&eff_req)?;
                    }
                    MODE_SPECTRUM_CYCLE => {
                        eff_req[5] = 0x05; // on_off_static (bit0) | spectrum_cycling (bit2)
                        self.dev.write(&eff_req)?;
                    }
                    MODE_STATIC => {
                        eff_req[5] = 0x01;
                        self.dev.write(&eff_req)?;
                    }
                    _ => {}
                }
            }
            RazerHandler::KrakenV3 => match mode.value {
                MODE_DIRECT => {
                    let mut pkt = [0u8; RAZER_KRAKEN_V3_REPORT_LEN];
                    pkt[0] = 0x40;
                    pkt[1] = 0x01;
                    pkt[3] = 0x0F;
                    pkt[4] = 0x08;
                    self.dev.write(&pkt)?;
                }
                MODE_WAVE => {
                    let mut pkt = [0u8; RAZER_KRAKEN_V3_REPORT_LEN];
                    pkt[0] = 0x40;
                    pkt[1] = 0x01;
                    pkt[3] = 0x0F;
                    pkt[4] = 0x03;
                    self.dev.write(&pkt)?;
                }
                MODE_BREATHING => {
                    let mut pkt = [0u8; RAZER_KRAKEN_V3_REPORT_LEN];
                    pkt[0] = 0x40;
                    pkt[1] = 0x01;
                    pkt[2] = 0x01;
                    let cnt = mode.colors.len().min(2);
                    pkt[4] = cnt as u8;
                    pkt[5] = cnt as u8;
                    for (i, c) in mode.colors.iter().take(cnt).enumerate() {
                        pkt[6 + i * 3] = c.r();
                        pkt[7 + i * 3] = c.g();
                        pkt[8 + i * 3] = c.b();
                    }
                    self.dev.write(&pkt)?;
                }
                _ => {}
            },
            RazerHandler::KrakenV4 => match mode.value {
                MODE_DIRECT => {
                    let colors = self.state.colors.clone();
                    self.send_direct_colors(&colors)?;
                }
                MODE_WAVE => {
                    let req = self.build_kraken_v4_report(0x00, 0x00, 0x05, &[0xC0, 0x00, 0x01, 0x04]);
                    self.dev.write(&req)?;
                }
                _ => {}
            },
            RazerHandler::Hanbo => match mode.value {
                MODE_DIRECT | MODE_OFF => {
                    self.set_hanbo_direct_mode()?;
                }
                MODE_SPECTRUM_CYCLE => {
                    let mut req = [0u8; RAZER_HANBO_REPORT_LEN];
                    req[1] = 0x82;
                    req[2] = 0x01;
                    self.dev.write(&req)?;

                    req[1] = 0x80;
                    req[2] = 0x01;
                    req[3] = 0x00;
                    self.dev.write(&req)?;

                    req[3] = 0x01;
                    self.dev.write(&req)?;
                }
                _ => {}
            },
        }
        Ok(())
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if self.handler == RazerHandler::Argb && zone_idx < self.state.zones.len() {
            let max = self.state.zones[zone_idx].leds_max;
            self.state.zones[zone_idx].leds_count = new_size.min(max);
            self.state.setup_colors();
            let mut sz = [0u8; 6];
            for (i, z) in self.state.zones.iter().take(6).enumerate() {
                sz[i] = z.leds_count as u8;
            }
            let args = [
                0x06,
                if sz[0] == 0 { 0x01 } else { 0x19 },
                sz[0],
                if sz[1] == 0 { 0x02 } else { 0x19 },
                sz[1],
                if sz[2] == 0 { 0x03 } else { 0x19 },
                sz[2],
                if sz[3] == 0 { 0x04 } else { 0x19 },
                sz[3],
                if sz[4] == 0 { 0x05 } else { 0x19 },
                sz[4],
                if sz[5] == 0 { 0x06 } else { 0x19 },
                sz[5],
            ];
            let report = self.build_report(0x0F, 0x08, 0x0D, &args);
            let _ = self.dev.send_feature_report(&report);
        }
        Ok(())
    }
}

fn build_modes_for(handler: RazerHandler, spec: &RazerDeviceSpec) -> Vec<Mode> {
    match handler {
        RazerHandler::Kraken => vec![
            Mode {
                name: "Direct".into(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ],
        RazerHandler::KrakenV3 => vec![
            Mode {
                name: "Direct".into(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: MODE_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                colors_min: 1,
                colors_max: 2,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::GREEN],
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: MODE_WAVE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ],
        RazerHandler::KrakenV4 => vec![
            Mode {
                name: "Direct".into(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: MODE_WAVE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ],
        RazerHandler::Hanbo => vec![
            Mode {
                name: "Direct".into(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ],
        RazerHandler::Standard | RazerHandler::Argb => {
            let mut modes = vec![
                Mode {
                    name: "Direct".into(),
                    value: MODE_DIRECT,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Off".into(),
                    value: MODE_OFF,
                    flags: ModeFlags::empty(),
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Static".into(),
                    value: MODE_STATIC,
                    flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    colors_min: 1,
                    colors_max: 1,
                    color_mode: ModeColorMode::ModeSpecific,
                    colors: vec![RgbColor::GREEN],
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    value: MODE_BREATHING,
                    flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                        | ModeFlags::HAS_RANDOM_COLOR
                        | ModeFlags::HAS_BRIGHTNESS,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    colors_min: 1,
                    colors_max: 2,
                    color_mode: ModeColorMode::ModeSpecific,
                    colors: vec![RgbColor::GREEN],
                    ..Default::default()
                },
                Mode {
                    name: "Spectrum Cycle".into(),
                    value: MODE_SPECTRUM_CYCLE,
                    flags: ModeFlags::HAS_BRIGHTNESS,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Reactive".into(),
                    value: MODE_REACTIVE,
                    flags: ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                        | ModeFlags::HAS_BRIGHTNESS,
                    speed_min: 4,
                    speed_max: 1,
                    speed: 2,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    colors_min: 1,
                    colors_max: 1,
                    color_mode: ModeColorMode::ModeSpecific,
                    colors: vec![RgbColor::GREEN],
                    ..Default::default()
                },
            ];
            if spec.rows > 1 || spec.cols > 1 {
                modes.push(Mode {
                    name: "Wave".into(),
                    value: MODE_WAVE,
                    flags: ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS,
                    direction: ModeDirection::Left,
                    brightness_min: 0,
                    brightness_max: 255,
                    brightness: 255,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                });
            }
            modes
        }
    }
}

pub fn match_razer_registration(info: &HidDeviceInfo) -> Option<&'static RazerRegistration> {
    RAZER_REGISTRATIONS.iter().find(|reg| {
        if info.vendor_id != reg.vid || info.product_id != reg.pid {
            return false;
        }
        if let Some(iface) = reg.interface {
            if info.interface_number != -1 && info.interface_number != iface {
                return false;
            }
        }
        if let (Some(up), Some(u)) = (reg.usage_page, reg.usage) {
            if info.usage_page != 0 && (info.usage_page != up || info.usage != u) {
                return false;
            }
        }
        true
    })
}

pub(crate) fn is_known_razer_pid(pid: u16) -> bool {
    RAZER_DEVICES.iter().any(|s| s.pid == pid)
}

struct RusbFeatureTransport {
    handle: rusb::DeviceHandle<rusb::GlobalContext>,
    iface: u8,
}

impl Drop for RusbFeatureTransport {
    fn drop(&mut self) {
        let _ = self.handle.release_interface(self.iface);
    }
}

impl HidTransport for RusbFeatureTransport {
    fn write(&self, _data: &[u8]) -> Result<usize> {
        anyhow::bail!("RusbFeatureTransport does not support interrupt writes")
    }

    fn read_timeout(&self, _buf: &mut [u8], _timeout_ms: i32) -> Result<usize> {
        anyhow::bail!("RusbFeatureTransport does not support interrupt reads")
    }

    fn send_feature_report(&self, data: &[u8]) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let report_id = data[0];
        let payload = if report_id == 0 { &data[1..] } else { data };
        let w_value = 0x0300u16 | u16::from(report_id);
        self.handle.write_control(
            0x21,
            0x09,
            w_value,
            u16::from(self.iface),
            payload,
            Duration::from_millis(1000),
        )?;
        Ok(())
    }

    fn get_feature_report(&self, buf: &mut [u8]) -> Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let report_id = buf[0];
        let w_value = 0x0300u16 | u16::from(report_id);
        if report_id == 0 {
            let n = self.handle.read_control(
                0xA1,
                0x01,
                w_value,
                u16::from(self.iface),
                &mut buf[1..],
                Duration::from_millis(1000),
            )?;
            Ok(n + 1)
        } else {
            let n = self.handle.read_control(
                0xA1,
                0x01,
                w_value,
                u16::from(self.iface),
                buf,
                Duration::from_millis(1000),
            )?;
            Ok(n)
        }
    }
}

/// HID detector for the full Razer Chroma device matrix.
pub fn detect_razer(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut seen_pids = HashSet::new();

    for info in devices {
        let Some(reg) = match_razer_registration(info) else {
            continue;
        };
        let Some(spec) = RAZER_DEVICES.iter().find(|s| s.pid == reg.pid) else {
            continue;
        };
        if !seen_paths.insert(info.path_str.clone()) {
            continue;
        }
        debug!("Opening {} at {}", reg.name, info.path_str);
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => {
                let argb_dev = if reg.handler == RazerHandler::Argb {
                    devices
                        .iter()
                        .find(|d| {
                            d.vendor_id == info.vendor_id
                                && d.product_id == info.product_id
                                && d.interface_number == 1
                        })
                        .and_then(|d| NativeHidDevice::open_path(api, &d.path).ok())
                        .map(|d| Box::new(d) as Box<dyn HidTransport>)
                } else {
                    None
                };
                match RazerController::open_with_transport(
                    Box::new(dev),
                    argb_dev,
                    reg.handler,
                    spec,
                    format!("HID: {}", info.path_str),
                ) {
                    Ok(ctrl) => {
                        seen_pids.insert(reg.pid);
                        found.push(Box::new(ctrl));
                    }
                    Err(e) => warn!("Failed to init {} at {}: {e}", reg.name, info.path_str),
                }
            }
            Err(e) => warn!("Failed to open {} at {}: {e}", reg.name, info.path_str),
        }
    }

    // Fallback for Razer devices whose control interface (e.g. interface 3 on Huntsman V3 Pro)
    // has no input interrupt endpoint and is skipped by Linux usbhid/hidapi.
    if let Ok(usb_devices) = rusb::devices() {
        for usb_dev in usb_devices.iter() {
            let Ok(desc) = usb_dev.device_descriptor() else {
                continue;
            };
            if desc.vendor_id() != RAZER_VID {
                continue;
            }
            let pid = desc.product_id();
            if seen_pids.contains(&pid) {
                continue;
            }
            let Some(reg) = RAZER_REGISTRATIONS
                .iter()
                .find(|r| r.pid == pid && r.handler == RazerHandler::Standard && r.interface.is_some())
            else {
                continue;
            };
            let Some(iface_i32) = reg.interface.filter(|&i| i >= 0) else {
                continue;
            };
            let iface = iface_i32 as u8;
            let Some(spec) = RAZER_DEVICES.iter().find(|s| s.pid == pid) else {
                continue;
            };
            let Ok(handle) = usb_dev.open() else {
                continue;
            };
            if handle.kernel_driver_active(iface).unwrap_or(true) {
                continue;
            }
            if let Err(e) = handle.claim_interface(iface) {
                warn!("Failed to claim USB interface {} for {}: {e}", iface, reg.name);
                continue;
            }
            let loc = format!(
                "USB: bus {} addr {} iface {}",
                usb_dev.bus_number(),
                usb_dev.address(),
                iface
            );
            debug!("Opening {} via libusb fallback at {}", reg.name, loc);
            let transport = RusbFeatureTransport { handle, iface };
            match RazerController::open_with_transport(
                Box::new(transport),
                None,
                reg.handler,
                spec,
                loc.clone(),
            ) {
                Ok(ctrl) => {
                    seen_pids.insert(pid);
                    found.push(Box::new(ctrl));
                }
                Err(e) => warn!("Failed to init {} at {}: {e}", reg.name, loc),
            }
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mock_hid_info(pid: u16, iface: i32, usage_page: u16, usage: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw99").unwrap(),
            path_str: format!("/dev/hidraw99-{pid:04x}-{iface}-{usage_page:04x}"),
            vendor_id: RAZER_VID,
            product_id: pid,
            interface_number: iface,
            usage_page,
            usage,
            serial_number: String::new(),
            manufacturer: String::new(),
            product_string: String::new(),
        }
    }

    #[test]
    fn razer_cobra_1532_00a3_exact_protocol_and_matching() {
        let info = mock_hid_info(RAZER_COBRA_PID, 0, 0x01, 0x02);
        let reg = match_razer_registration(&info).expect("Razer Cobra must match");
        assert_eq!(reg.handler, RazerHandler::Standard);
        assert_eq!(reg.interface, Some(0));
        assert_eq!(reg.usage_page, Some(0x0001));
        assert_eq!(reg.usage, Some(0x02));

        // Wrong interface/usage_page for Cobra must NOT match
        assert!(match_razer_registration(&mock_hid_info(RAZER_COBRA_PID, 1, 0x01, 0x02)).is_none());
        assert!(match_razer_registration(&mock_hid_info(RAZER_COBRA_PID, 0, 0x0C, 0x01)).is_none());

        let spec = RAZER_DEVICES.iter().find(|d| d.pid == RAZER_COBRA_PID).unwrap();
        let mock = MockHidTransport::new();
        let mut fw_resp = vec![0u8; RAZER_REPORT_LEN];
        fw_resp[9] = 1;
        fw_resp[10] = 4;
        mock.push_feature_response(fw_resp);
        let mut ser_resp = vec![0u8; RAZER_REPORT_LEN];
        ser_resp[9..19].copy_from_slice(b"COBRA12345");
        mock.push_feature_response(ser_resp);

        let mut ctrl = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            reg.handler,
            spec,
            "HID: mock".into(),
        )
        .unwrap();

        assert_eq!(ctrl.state().name, "Razer Cobra");
        assert_eq!(ctrl.state().version, "v1.4");
        assert_eq!(ctrl.state().serial, "COBRA12345");
        assert_eq!(ctrl.state().zones.len(), 1);
        assert_eq!(ctrl.state().zones[0].name, "Logo");
        assert_eq!(ctrl.state().leds.len(), 1);

        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_leds().unwrap();

        let reports = mock.feature_reports_sent();
        assert_eq!(reports.len(), 2);
        // Report 1: Custom frame (0x0F:0x03) on tx=0x1F, row=0, col 0..0, RGB = 11 22 33
        assert_eq!(reports[0].len(), RAZER_REPORT_LEN);
        assert_eq!(reports[0][2], 0x1F);
        assert_eq!(reports[0][6], 8);
        assert_eq!(reports[0][7], 0x0F);
        assert_eq!(reports[0][8], 0x03);
        assert_eq!(&reports[0][14..17], &[0x11, 0x22, 0x33]);
        // CRC verification
        let crc: u8 = reports[0][3..=88].iter().fold(0u8, |a, &b| a ^ b);
        assert_eq!(reports[0][89], crc);
        // Report 2: Custom effect activate (0x0F:0x02, effect=0x08)
        assert_eq!(reports[1][7], 0x0F);
        assert_eq!(reports[1][8], 0x02);
        assert_eq!(reports[1][11], 0x08);
    }

    #[test]
    fn razer_standard_keyboard_and_argb_and_hanbo_and_kraken() {
        // 1. Standard Matrix Keyboard (BlackWidow Chroma 0x0203 on iface 2, page 0x01, usage 0x02)
        let kb_reg = match_razer_registration(&mock_hid_info(0x0203, 2, 0x01, 0x02)).unwrap();
        let kb_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0203).unwrap();
        let mock_kb = MockHidTransport::new();
        let mut kb = RazerController::open_with_transport(
            Box::new(mock_kb.clone()),
            None,
            kb_reg.handler,
            kb_spec,
            "HID: kb".into(),
        )
        .unwrap();
        assert_eq!(kb.state().leds.len(), 6 * 22);
        mock_kb.clear();
        kb.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        kb.device_update_leds().unwrap();
        let sent = mock_kb.feature_reports_sent();
        assert_eq!(sent.len(), 7); // 6 rows + custom commit
        assert_eq!(sent[0][7], 0x03);
        assert_eq!(sent[0][8], 0x0B);
        assert_eq!(&sent[0][13..16], &[0xAA, 0xBB, 0xCC]);
        assert_eq!(sent[6][7], 0x03);
        assert_eq!(sent[6][8], 0x0A);
        assert_eq!(sent[6][9], 0x05);

        // 2. ARGB Controller (0x0F1F on iface 0 + iface 1 argb handle)
        let argb_reg = match_razer_registration(&mock_hid_info(0x0F1F, 0, 0x00, 0x00)).unwrap();
        assert_eq!(argb_reg.handler, RazerHandler::Argb);
        let argb_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0F1F).unwrap();
        let mock_argb = MockHidTransport::new();
        let mock_argb_iface1 = MockHidTransport::new();
        let mut argb = RazerController::open_with_transport(
            Box::new(mock_argb.clone()),
            Some(Box::new(mock_argb_iface1.clone())),
            argb_reg.handler,
            argb_spec,
            "HID: argb".into(),
        )
        .unwrap();
        argb.resize_zone(0, 10).unwrap();
        assert_eq!(argb.state().leds.len(), 10);
        mock_argb.clear();
        mock_argb_iface1.clear();
        argb.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
        argb.device_update_leds().unwrap();
        assert!(mock_argb.feature_reports_sent().is_empty());
        let argb_reports = mock_argb_iface1.feature_reports_sent();
        assert_eq!(argb_reports.len(), 1);
        assert_eq!(argb_reports[0].len(), RAZER_ARGB_REPORT_LEN);
        assert_eq!(argb_reports[0][1], 0x04);
        assert_eq!(argb_reports[0][5], 9);
        assert_eq!(&argb_reports[0][6..9], &[1, 2, 3]);

        // 3. Kraken V4 (0x056B on iface 5, page 0xFF14, usage 0x01)
        let k4_reg = match_razer_registration(&mock_hid_info(0x056B, 5, 0xFF14, 0x01)).unwrap();
        assert_eq!(k4_reg.handler, RazerHandler::KrakenV4);
        let k4_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x056B).unwrap();
        let mock_k4 = MockHidTransport::new();
        let mut k4 = RazerController::open_with_transport(
            Box::new(mock_k4.clone()),
            None,
            k4_reg.handler,
            k4_spec,
            "HID: k4".into(),
        )
        .unwrap();
        mock_k4.clear();
        k4.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        k4.device_update_leds().unwrap();
        let writes = mock_k4.writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].len(), RAZER_KRAKEN_V4_REPORT_LEN);
        assert_eq!(writes[0][0], 0x02);
        assert_eq!(writes[0][7], 0x0F);
        assert_eq!(writes[0][8], 0x03);
        assert_eq!(&writes[0][15..18], &[0x10, 0x20, 0x30]);

        // 4. Hanbo Chroma (0x0F35 on iface 0, page 0xFF00, usage 0x01)
        let hanbo_reg = match_razer_registration(&mock_hid_info(0x0F35, 0, 0xFF00, 0x01)).unwrap();
        let hanbo_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0F35).unwrap();
        let mock_hanbo = MockHidTransport::new();
        let mut hanbo = RazerController::open_with_transport(
            Box::new(mock_hanbo.clone()),
            None,
            hanbo_reg.handler,
            hanbo_spec,
            "HID: hanbo".into(),
        )
        .unwrap();
        assert_eq!(hanbo.state().zones.len(), 4);
        mock_hanbo.clear();
        hanbo.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC); // GRB order: BB, AA, CC
        hanbo.device_update_leds().unwrap();
        let hwrites = mock_hanbo.writes();
        assert_eq!(hwrites.len(), 4);
        assert_eq!(hwrites[0].len(), RAZER_HANBO_REPORT_LEN);
        assert_eq!(hwrites[0][1], 0x32);
        assert_eq!(&hwrites[0][9..12], &[0xBB, 0xAA, 0xCC]);
    }

    #[test]
    fn kraken_v3_direct_report_len_and_mode_id() {
        let reg = match_razer_registration(&mock_hid_info(0x0533, 3, 0x000C, 0x01)).unwrap();
        let spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0533).unwrap();
        let mock = MockHidTransport::new();
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            reg.handler,
            spec,
            "HID: kv3".into(),
        )
        .unwrap();
        mock.clear();
        c.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        c.device_update_leds().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].len(), 15);
        assert_eq!(&w[0][..5], &[0x40, 0x01, 0x00, 0x0F, 0x08]);
        assert_eq!(w[1].len(), 15);
        assert_eq!(&w[1][..6], &[0x40, 0x03, 0x00, 0x11, 0x22, 0x33]);
    }

    #[test]
    fn leviathan_v2_uses_report_id_0x07() {
        let reg = match_razer_registration(&mock_hid_info(0x0532, 2, 0x000C, 0x01)).unwrap();
        let spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0532).unwrap();
        let mock = MockHidTransport::new();
        let mut ok_resp = vec![0u8; 91];
        ok_resp[0] = 0x07;
        mock.push_feature_response(ok_resp.clone());
        mock.push_feature_response(ok_resp);
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            reg.handler,
            spec,
            "HID: lv2".into(),
        )
        .unwrap();
        mock.clear();
        c.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        c.device_update_leds().unwrap();
        assert_eq!(mock.feature_reports_sent()[0][0], 0x07);
    }

    #[test]
    fn wave_direction_left_sends_2_right_sends_1() {
        let spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x00AF).unwrap();
        let mock = MockHidTransport::new();
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            RazerHandler::Standard,
            spec,
            "HID: wave".into(),
        )
        .unwrap();
        let wave_idx = c.state().find_mode_index("Wave").unwrap();
        c.state_mut().active_mode = wave_idx;
        c.state_mut().modes[wave_idx].direction = ModeDirection::Left;
        mock.clear();
        c.device_update_mode().unwrap();
        let reports = mock.feature_reports_sent();
        // Brightness packet (0x0F:0x04) then Wave effect packet (0x0F:0x02, args[3] at buf[12])
        assert_eq!(reports.last().unwrap()[12], 2);

        c.state_mut().modes[wave_idx].direction = ModeDirection::Right;
        mock.clear();
        c.device_update_mode().unwrap();
        let reports_r = mock.feature_reports_sent();
        assert_eq!(reports_r.last().unwrap()[12], 1);
    }

    #[test]
    fn custom_matrix_uses_legacy_0x03_commands_not_0x0f_0x02() {
        let spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0207).unwrap();
        let mock = MockHidTransport::new();
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            RazerHandler::Standard,
            spec,
            "HID: orbweaver".into(),
        )
        .unwrap();
        let static_idx = c.state().find_mode_index("Static").unwrap();
        c.state_mut().active_mode = static_idx;
        c.state_mut().modes[static_idx].colors[0] = RgbColor::RED;
        mock.clear();
        c.device_update_mode().unwrap();
        let f = mock.feature_reports_sent();
        assert!(f.iter().all(|p| (p[7], p[8]) != (0x0F, 0x02)));
        assert!(f.iter().any(|p| (p[7], p[8]) == (0x03, 0x0A)));

        // DeathAdder Chroma (0x0043 Custom per-LED)
        let da_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0043).unwrap();
        let mock_da = MockHidTransport::new();
        let mut da = RazerController::open_with_transport(
            Box::new(mock_da.clone()),
            None,
            RazerHandler::Standard,
            da_spec,
            "HID: da".into(),
        )
        .unwrap();
        let da_static = da.state().find_mode_index("Static").unwrap();
        da.state_mut().active_mode = da_static;
        da.state_mut().modes[da_static].colors[0] = RgbColor::BLUE;
        mock_da.clear();
        da.device_update_mode().unwrap();
        let df = mock_da.feature_reports_sent();
        assert!(df.iter().all(|p| (p[7], p[8]) != (0x0F, 0x02)));
        assert!(df.iter().any(|p| (p[7], p[8]) == (0x03, 0x01)));
        assert!(df.iter().any(|p| (p[7], p[8]) == (0x03, 0x02)));
    }

    #[test]
    fn hanbo_sends_two_0x80_packets_for_spectrum_cycle() {
        let hanbo_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0F35).unwrap();
        let mock = MockHidTransport::new();
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            RazerHandler::Hanbo,
            hanbo_spec,
            "HID: hanbo".into(),
        )
        .unwrap();
        let cyc = c.state().find_mode_index("Spectrum Cycle").unwrap();
        c.state_mut().active_mode = cyc;
        mock.clear();
        c.device_update_mode().unwrap();
        let cmds: Vec<[u8; 4]> = mock.writes().into_iter().map(|p| [p[0], p[1], p[2], p[3]]).collect();
        assert!(cmds.contains(&[0x00, 0x82, 0x01, 0x00]));
        assert!(cmds.contains(&[0x00, 0x80, 0x01, 0x00]));
        assert!(cmds.contains(&[0x00, 0x80, 0x01, 0x01]));
    }

    #[test]
    fn static_mode_uses_mode_color_not_state_colors() {
        let spec = RAZER_DEVICES.iter().find(|d| d.pid == RAZER_COBRA_PID).unwrap();
        let mock = MockHidTransport::new();
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            RazerHandler::Standard,
            spec,
            "HID: cobra".into(),
        )
        .unwrap();
        let static_idx = c.state().find_mode_index("Static").unwrap();
        c.state_mut().active_mode = static_idx;
        c.state_mut().modes[static_idx].colors[0] = RgbColor::BLUE;
        c.state_mut().colors[0] = RgbColor::BLACK;
        mock.clear();
        c.device_update_mode().unwrap();
        let f = mock.feature_reports_sent();
        // Last report is Static Extended effect: [0..8]=header, [9]=storage, [10]=led_id, [11]=0x01, [15..18]=RGB
        let eff = f.last().unwrap();
        assert_eq!(&eff[15..18], &[0x00, 0x00, 0xFF]);
    }

    #[test]
    fn argb_without_interface1_handle_does_not_write_321_byte_frame_to_iface0() {
        let argb_spec = RAZER_DEVICES.iter().find(|d| d.pid == 0x0F1F).unwrap();
        let mock = MockHidTransport::new();
        let mut c = RazerController::open_with_transport(
            Box::new(mock.clone()),
            None,
            RazerHandler::Argb,
            argb_spec,
            "HID: argb0".into(),
        )
        .unwrap();
        c.resize_zone(0, 5).unwrap();
        mock.clear();
        let _ = c.device_update_leds();
        assert!(mock.writes().iter().all(|w| w.len() != 321));
        assert!(mock.feature_reports_sent().iter().all(|w| w.len() != 321));
    }
}
