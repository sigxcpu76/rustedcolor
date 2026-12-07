use anyhow::{Result, bail};
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use std::collections::HashSet;
use tracing::{debug, info, warn};

pub const LOGITECH_VID: u16 = 0x046D;
pub const LOGITECH_X56_VID: u16 = 0x0738;

const MODE_OFF: i32 = 0x00;
const MODE_DIRECT: i32 = 0x01;
const MODE_CYCLE: i32 = 0x02;
const MODE_BREATHING: i32 = 0x03;
const MODE_STATIC: i32 = 0x04;
const MODE_WAVE: i32 = 0x05;

const HIDPP20_SW_ID: u8 = 0x0A;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogitechProtocol {
    Lightsync,
    G203Lightsync,
    G213,
    G815,
    G915,
    G600,
    G933,
    X56,
    Hidpp20,
}

#[derive(Debug, Clone, Copy)]
pub struct LogitechDeviceSpec {
    pub vid: u16,
    pub pid: u16,
    pub name: &'static str,
    pub device_type: DeviceType,
    pub protocol: LogitechProtocol,
    pub interface: Option<i32>,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
    pub zones: &'static [&'static str],
    pub feature_idx: u8,
    pub dev_idx: u8,
    pub matrix_rows: u32,
    pub matrix_cols: u32,
}

pub const LOGITECH_DEVICES: &[LogitechDeviceSpec] = &[
    // --- Keyboards (dedicated protocols) ---
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC336, name: "Logitech G213 Prodigy",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G213,
        interface: Some(1), usage_page: Some(0xFF43), usage: Some(0x0602),
        zones: &["Zone 1", "Zone 2", "Zone 3", "Zone 4", "Zone 5"],
        feature_idx: 0x0C, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC232, name: "Logitech G813 RGB Mechanical Gaming Keyboard",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G815,
        interface: Some(1), usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x10, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC33F, name: "Logitech G815 RGB Mechanical Gaming Keyboard",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G815,
        interface: Some(1), usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x10, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC33E, name: "Logitech G915 Wireless RGB (Wired)",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G915,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x0A, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC343, name: "Logitech G915 TKL Wireless RGB (Wired)",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G915,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x0A, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 18,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC541, name: "Logitech G915 Wireless RGB",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G915,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x0B, dev_idx: 0x01, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC545, name: "Logitech G915 TKL Wireless RGB",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G915,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x0B, dev_idx: 0x01, matrix_rows: 6, matrix_cols: 18,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC547, name: "Logitech G915 Wireless RGB (Receiver 2)",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::G915,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard", "Media", "Logo"],
        feature_idx: 0x0B, dev_idx: 0x01, matrix_rows: 6, matrix_cols: 22,
    },

    // --- HID++ 2.0 Keyboards ---
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC330, name: "Logitech G410 Atlas Spectrum",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 18,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC33C, name: "Logitech G512 RGB",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC355, name: "Logitech G515 Lightspeed TKL",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 18,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC333, name: "Logitech G610 Orion",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC338, name: "Logitech G610 Orion",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC331, name: "Logitech G810 Orion Spectrum",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC337, name: "Logitech G810 Orion Spectrum",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 22,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC32B, name: "Logitech G910 Orion Spark",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 23,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC335, name: "Logitech G910 Orion Spectrum",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 23,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC339, name: "Logitech G Pro Gaming Keyboard",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 6, matrix_cols: 18,
    },

    // --- Mice (Lightsync / G203L / G600 / Lightspeed) ---
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC084, name: "Logitech G203 Prodigy",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: None,
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC092, name: "Logitech G203 Lightsync",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::G203Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Left", "Center", "Right"],
        feature_idx: 0x12, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC09D, name: "Logitech G203 Lightsync",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::G203Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Left", "Center", "Right"],
        feature_idx: 0x12, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC080, name: "Logitech G303 Daedalus Apex",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: None,
        zones: &["Logo", "Sides"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC083, name: "Logitech G403 Prodigy Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC08F, name: "Logitech G403 HERO Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: None,
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC082, name: "Logitech G403 Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC332, name: "Logitech G502 Proteus Spectrum Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC08B, name: "Logitech G502 HERO Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC08D, name: "Logitech G502 Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: None, usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC095, name: "Logitech G502 X Plus Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Strip"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC24A, name: "Logitech G600 Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::G600,
        interface: Some(1), usage_page: Some(0xFF80), usage: None,
        zones: &["Thumb Grid"],
        feature_idx: 0x00, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC087, name: "Logitech G703 Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC090, name: "Logitech G703 HERO Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: None, usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC081, name: "Logitech G900 Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC086, name: "Logitech G903 Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC091, name: "Logitech G903 HERO Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC085, name: "Logitech G Pro Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: None,
        zones: &["Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC08C, name: "Logitech G Pro HERO Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(1), usage_page: Some(0xFF00), usage: None,
        zones: &["Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC088, name: "Logitech G Pro Wireless Gaming Mouse (Wired)",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },

    // --- Speakers & Headsets ---
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0A78, name: "Logitech G560 Lightsync Speaker",
        device_type: DeviceType::Speaker, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF43), usage: None,
        zones: &["Left Front", "Right Front", "Left Rear", "Right Rear"],
        feature_idx: 0x0E, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0A5B, name: "Logitech G933 Lightsync Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::G933,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Logo", "Strip"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0A5C, name: "Logitech G633 Gaming Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Lightsync,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Logo", "Strip"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0A89, name: "Logitech G635 Gaming Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Lightsync,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Logo", "Strip"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0AB5, name: "Logitech G733 Gaming Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Lightsync,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Top", "Bottom"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0AFE, name: "Logitech G733 Gaming Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Lightsync,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Top", "Bottom"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0B1F, name: "Logitech G733 Gaming Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Lightsync,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Top", "Bottom"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0A87, name: "Logitech G935 Gaming Headset",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Lightsync,
        interface: Some(3), usage_page: Some(0xFF43), usage: Some(514),
        zones: &["Logo", "Strip"],
        feature_idx: 0x04, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0B18, name: "Logitech G522 LIGHTSPEED (Dongle)",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Left Earcup", "Right Earcup"],
        feature_idx: 0x06, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x0B19, name: "Logitech G522 LIGHTSPEED (USB)",
        device_type: DeviceType::Headset, protocol: LogitechProtocol::Hidpp20,
        interface: None, usage_page: Some(0xFF43), usage: None,
        zones: &["Left Earcup", "Right Earcup"],
        feature_idx: 0x06, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },

    // --- Powerplay, Lightspeed, Unifying Receivers & Virtual PIDs ---
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC53A, name: "Logitech G Powerplay Mat Receiver",
        device_type: DeviceType::Mousemat, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Powerplay Mat"],
        feature_idx: 0x0E, dev_idx: 0x07, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC539, name: "Logitech Lightspeed Receiver",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC52B, name: "Logitech Unifying Receiver",
        device_type: DeviceType::Accessory, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC52F, name: "Logitech Nano Receiver",
        device_type: DeviceType::Accessory, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC531, name: "Logitech G700 Receiver",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC532, name: "Logitech Unifying Receiver 2",
        device_type: DeviceType::Accessory, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0xC537, name: "Logitech G602 Receiver",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Primary"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x405D, name: "Logitech G403 Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x407F, name: "Logitech G502 Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4070, name: "Logitech G703 Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4086, name: "Logitech G703 HERO Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Scroll Wheel", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4053, name: "Logitech G900 Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4067, name: "Logitech G903 Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4087, name: "Logitech G903 HERO Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4079, name: "Logitech G Pro Wireless Gaming Mouse",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["DPI", "Logo"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x405F, name: "Logitech Powerplay Mat",
        device_type: DeviceType::Mousemat, protocol: LogitechProtocol::Lightsync,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Powerplay Mat"],
        feature_idx: 0x0E, dev_idx: 0x07, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x4099, name: "Logitech G502 X Plus Lightspeed",
        device_type: DeviceType::Mouse, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Strip"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_VID, pid: 0x40B4, name: "Logitech G515 Lightspeed TKL",
        device_type: DeviceType::Keyboard, protocol: LogitechProtocol::Hidpp20,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(2),
        zones: &["Keyboard"],
        feature_idx: 0x0E, dev_idx: 0x01, matrix_rows: 6, matrix_cols: 18,
    },

    // --- X56 HOTAS (Saitek / Logitech VID 0x0738) ---
    LogitechDeviceSpec {
        vid: LOGITECH_X56_VID, pid: 0x2221, name: "Logitech X56 Rhino Hotas Joystick",
        device_type: DeviceType::Gamepad, protocol: LogitechProtocol::X56,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Joystick LED"],
        feature_idx: 0x00, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_X56_VID, pid: 0x2221, name: "Logitech X56 Rhino Hotas Joystick",
        device_type: DeviceType::Gamepad, protocol: LogitechProtocol::X56,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(3),
        zones: &["Joystick LED"],
        feature_idx: 0x00, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_X56_VID, pid: 0xA221, name: "Logitech X56 Rhino Hotas Throttle",
        device_type: DeviceType::Gamepad, protocol: LogitechProtocol::X56,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(1),
        zones: &["Throttle LED"],
        feature_idx: 0x00, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
    LogitechDeviceSpec {
        vid: LOGITECH_X56_VID, pid: 0xA221, name: "Logitech X56 Rhino Hotas Throttle",
        device_type: DeviceType::Gamepad, protocol: LogitechProtocol::X56,
        interface: Some(2), usage_page: Some(0xFF00), usage: Some(3),
        zones: &["Throttle LED"],
        feature_idx: 0x00, dev_idx: 0xFF, matrix_rows: 0, matrix_cols: 0,
    },
];

pub const LOGITECH_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(0x046D), Some(0x0A5B)),
    (Some(0x046D), Some(0x0A5C)),
    (Some(0x046D), Some(0x0A78)),
    (Some(0x046D), Some(0x0A87)),
    (Some(0x046D), Some(0x0A89)),
    (Some(0x046D), Some(0x0AB5)),
    (Some(0x046D), Some(0x0AFE)),
    (Some(0x046D), Some(0x0B18)),
    (Some(0x046D), Some(0x0B19)),
    (Some(0x046D), Some(0x0B1F)),
    (Some(0x046D), Some(0x4053)),
    (Some(0x046D), Some(0x405D)),
    (Some(0x046D), Some(0x405F)),
    (Some(0x046D), Some(0x4067)),
    (Some(0x046D), Some(0x4070)),
    (Some(0x046D), Some(0x4079)),
    (Some(0x046D), Some(0x407F)),
    (Some(0x046D), Some(0x4086)),
    (Some(0x046D), Some(0x4087)),
    (Some(0x046D), Some(0x4099)),
    (Some(0x046D), Some(0x40B4)),
    (Some(0x046D), Some(0xC080)),
    (Some(0x046D), Some(0xC081)),
    (Some(0x046D), Some(0xC082)),
    (Some(0x046D), Some(0xC083)),
    (Some(0x046D), Some(0xC084)),
    (Some(0x046D), Some(0xC085)),
    (Some(0x046D), Some(0xC086)),
    (Some(0x046D), Some(0xC087)),
    (Some(0x046D), Some(0xC088)),
    (Some(0x046D), Some(0xC08B)),
    (Some(0x046D), Some(0xC08C)),
    (Some(0x046D), Some(0xC08D)),
    (Some(0x046D), Some(0xC08F)),
    (Some(0x046D), Some(0xC090)),
    (Some(0x046D), Some(0xC091)),
    (Some(0x046D), Some(0xC092)),
    (Some(0x046D), Some(0xC095)),
    (Some(0x046D), Some(0xC09D)),
    (Some(0x046D), Some(0xC232)),
    (Some(0x046D), Some(0xC24A)),
    (Some(0x046D), Some(0xC32B)),
    (Some(0x046D), Some(0xC330)),
    (Some(0x046D), Some(0xC331)),
    (Some(0x046D), Some(0xC332)),
    (Some(0x046D), Some(0xC333)),
    (Some(0x046D), Some(0xC335)),
    (Some(0x046D), Some(0xC336)),
    (Some(0x046D), Some(0xC337)),
    (Some(0x046D), Some(0xC338)),
    (Some(0x046D), Some(0xC339)),
    (Some(0x046D), Some(0xC33C)),
    (Some(0x046D), Some(0xC33E)),
    (Some(0x046D), Some(0xC33F)),
    (Some(0x046D), Some(0xC343)),
    (Some(0x046D), Some(0xC355)),
    (Some(0x046D), Some(0xC52B)),
    (Some(0x046D), Some(0xC52F)),
    (Some(0x046D), Some(0xC531)),
    (Some(0x046D), Some(0xC532)),
    (Some(0x046D), Some(0xC537)),
    (Some(0x046D), Some(0xC539)),
    (Some(0x046D), Some(0xC53A)),
    (Some(0x046D), Some(0xC541)),
    (Some(0x046D), Some(0xC545)),
    (Some(0x046D), Some(0xC547)),
    (Some(0x0738), Some(0x2221)),
    (Some(0x0738), Some(0xA221)),
];

pub const LOGITECH_CUSTOM_UDEV_RULES: &[(&str, &str)] = &[
    (
        "Logitech HID++ 2.0",
        "SUBSYSTEM==\"hidraw\", ATTRS{idVendor}==\"046d\", TAG+=\"uaccess\", TAG+=\"Logitech_HID_20\"\nSUBSYSTEM==\"usb\", ATTR{idVendor}==\"046d\", TAG+=\"uaccess\", TAG+=\"Logitech_HID_20\"",
    ),
    (
        "Logitech G560 Lightsync Speaker",
        "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"046d\", ATTRS{idProduct}==\"0a78\", TAG+=\"uaccess\", TAG+=\"Logitech_G560_Lightsync_Speaker\"",
    ),
    (
        "Logitech G Lightspeed Receiver",
        "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"046d\", ATTRS{idProduct}==\"c539\", TAG+=\"uaccess\", TAG+=\"Logitech_G_Lightspeed_Receiver\"",
    ),
    (
        "Logitech Powerplay Mat Receiver",
        "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"046d\", ATTRS{idProduct}==\"c53a\", TAG+=\"uaccess\", TAG+=\"Logitech_Powerplay_Mat_Receiver\"",
    ),
];

pub struct LogitechLightsyncController {
    dev: Box<dyn HidTransport>,
    protocol: LogitechProtocol,
    feature_idx: u8,
    perkey_idx: u8,
    headset_host_idx: u8,
    dev_idx: u8,
    mode_feat_idx: u8,
    feat_4522_idx: u8,
    lightsync_cmd: u8,
    is_8070_rgb: bool,
    direct_initialized: bool,
    sw_control_claimed: bool,
    state: ControllerState,
}

impl LogitechLightsyncController {
    pub fn open_with_transport(
        dev: Box<dyn HidTransport>,
        spec: &LogitechDeviceSpec,
        location: String,
    ) -> Result<Self> {
        let mut zones = Vec::new();
        let mut leds = Vec::new();
        let mut start_idx = 0u32;

        if spec.matrix_rows > 0 && spec.matrix_cols > 0 {
            let count = spec.matrix_rows * spec.matrix_cols;
            zones.push(Zone {
                name: spec.zones.first().copied().unwrap_or("Keyboard").into(),
                zone_type: ZoneType::Matrix,
                start_idx: start_idx as usize,
                leds_count: count,
                leds_min: count,
                leds_max: count,
                matrix_map: Some(MatrixMap {
                    height: spec.matrix_rows,
                    width: spec.matrix_cols,
                    map: (0..count).collect(),
                }),
                segments: Vec::new(),
                flags: 0,
            });
            for i in 0..count {
                leds.push(Led {
                    name: format!("Key {}", i + 1),
                    value: i,
                });
            }
            start_idx += count;
            for &zname in spec.zones.iter().skip(1) {
                zones.push(Zone {
                    name: zname.into(),
                    zone_type: ZoneType::Single,
                    start_idx: start_idx as usize,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
                leds.push(Led {
                    name: zname.into(),
                    value: start_idx,
                });
                start_idx += 1;
            }
        } else {
            for (i, &zname) in spec.zones.iter().enumerate() {
                zones.push(Zone {
                    name: zname.into(),
                    zone_type: ZoneType::Single,
                    start_idx: i,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
                leds.push(Led {
                    name: zname.into(),
                    value: i as u32,
                });
            }
        }
        let led_count = leds.len();

        let (mode_feat_idx, perkey_idx, feat_4522_idx) = match spec.protocol {
            LogitechProtocol::G815 => (0x0D, 0x10, 0x08),
            LogitechProtocol::G915 => {
                if spec.dev_idx == 0xFF {
                    (0x09, 0x0A, 0x0E)
                } else {
                    (0x0A, 0x0B, 0x0F)
                }
            }
            LogitechProtocol::Hidpp20 => (0, 0, 0),
            _ => (spec.feature_idx, 0, 0),
        };
        let lightsync_cmd = match spec.pid {
            0xC085 | 0xC08C => 0x3C, // G Pro / G Pro HERO
            _ => 0x3A,
        };

        let mut ctrl = Self {
            dev,
            protocol: spec.protocol,
            feature_idx: if spec.protocol == LogitechProtocol::Hidpp20 {
                0
            } else {
                spec.feature_idx
            },
            perkey_idx,
            headset_host_idx: if spec.pid == 0x0B18 || spec.pid == 0x0B19 {
                0x06
            } else {
                0
            },
            dev_idx: spec.dev_idx,
            mode_feat_idx,
            feat_4522_idx,
            lightsync_cmd,
            is_8070_rgb: false,
            direct_initialized: false,
            sw_control_claimed: false,
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Logitech".into(),
                description: format!("Logitech {:?} Device", spec.protocol),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: spec.device_type,
                flags: ControllerFlags::LOCAL,
                modes: build_modes_for(spec.protocol),
                active_mode: 0,
                zones,
                leds,
                colors: vec![RgbColor::BLACK; led_count],
            },
        };

        if spec.protocol == LogitechProtocol::G203Lightsync {
            let mut init_pkt = [0u8; 20];
            init_pkt[0] = 0x11;
            init_pkt[1] = 0xFF;
            init_pkt[2] = 0x0E;
            init_pkt[3] = 0x50;
            init_pkt[4] = 0x01;
            init_pkt[5] = 0x03;
            init_pkt[6] = 0x07;
            let _ = ctrl.dev.write(&init_pkt);
        } else if spec.protocol == LogitechProtocol::Lightsync {
            let _ = ctrl.send_lightsync_direct_mode(true);
            ctrl.direct_initialized = true;
        } else if spec.protocol == LogitechProtocol::Hidpp20 {
            if !ctrl.probe_hidpp20_features() {
                bail!("No HID++ 2.0 RGB features reported by {}", spec.name);
            }
        }

        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn probe_hidpp20_features(&mut self) -> bool {
        if let Some(idx) = self.query_feature_index(0x8071) {
            self.feature_idx = idx;
            self.is_8070_rgb = false;
        } else if let Some(idx) = self.query_feature_index(0x0600) {
            self.feature_idx = idx;
            self.is_8070_rgb = false;
        } else if let Some(idx) = self.query_feature_index(0x8070) {
            self.feature_idx = idx;
            self.is_8070_rgb = true;
        }
        if let Some(idx) = self.query_feature_index(0x8081) {
            self.perkey_idx = idx;
        } else if let Some(idx) = self.query_feature_index(0x8080) {
            self.perkey_idx = idx;
        }
        if let Some(idx) = self.query_feature_index(0x0620) {
            self.headset_host_idx = idx;
        }
        self.feature_idx != 0 || self.perkey_idx != 0 || self.headset_host_idx != 0
    }

    fn query_feature_index(&self, feature_id: u16) -> Option<u8> {
        let mut req = [0u8; 7];
        req[0] = 0x10;
        req[1] = self.dev_idx;
        req[2] = 0x00; // IRoot
        req[3] = HIDPP20_SW_ID;
        req[4] = (feature_id >> 8) as u8;
        req[5] = (feature_id & 0xFF) as u8;
        req[6] = 0x00;
        if self.dev.write(&req).is_err() {
            return None;
        }
        let mut resp = [0u8; 20];
        let n = self.dev.read_timeout(&mut resp, 30).ok()?;
        if n >= 5 && resp[2] == 0x00 && resp[4] != 0 {
            Some(resp[4])
        } else {
            None
        }
    }

    fn send_lightsync_direct_mode(&self, direct: bool) -> Result<()> {
        let mut cmd = [0u8; 7];
        cmd[0] = 0x10;
        cmd[1] = self.dev_idx;
        cmd[2] = self.feature_idx;
        cmd[3] = 0x8A;
        if direct {
            cmd[4] = 0x01;
            cmd[5] = 0x01;
        }
        self.dev.write(&cmd)?;
        Ok(())
    }

    fn send_hidpp_rgb(
        &self,
        zone_idx: u8,
        mode: u8,
        color: RgbColor,
        speed: u16,
        brightness: u8,
    ) -> Result<()> {
        let mut pkt = [0u8; 20];
        pkt[0] = 0x11;
        pkt[1] = self.dev_idx;
        pkt[2] = self.feature_idx;
        pkt[3] = self.lightsync_cmd;
        pkt[4] = zone_idx;
        pkt[5] = mode;
        pkt[6] = color.r();
        pkt[7] = color.g();
        pkt[8] = color.b();
        let scaled_speed = if speed <= 255 {
            speed.saturating_mul(100)
        } else {
            speed
        };
        match mode {
            0x01 => {
                // Static / Direct
                pkt[9] = 0x02;
            }
            0x02 => {
                // Spectrum Cycle
                pkt[11] = (scaled_speed >> 8) as u8;
                pkt[12] = (scaled_speed & 0xFF) as u8;
                pkt[13] = brightness;
            }
            0x03 => {
                // Breathing
                pkt[9] = (scaled_speed >> 8) as u8;
                pkt[10] = (scaled_speed & 0xFF) as u8;
                pkt[12] = brightness;
            }
            _ => {}
        }
        self.dev.write(&pkt)?;
        Ok(())
    }

    fn send_g203l_direct(&self) -> Result<()> {
        let mut pkt = [0u8; 20];
        pkt[0] = 0x11;
        pkt[1] = 0xFF;
        pkt[2] = 0x12;
        pkt[3] = 0x10;
        let c0 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c1 = self.state.colors.get(1).copied().unwrap_or(c0);
        let c2 = self.state.colors.get(2).copied().unwrap_or(c1);
        pkt[4..8].copy_from_slice(&[0x01, c0.r(), c0.g(), c0.b()]);
        pkt[8..12].copy_from_slice(&[0x02, c1.r(), c1.g(), c1.b()]);
        pkt[12..16].copy_from_slice(&[0x03, c2.r(), c2.g(), c2.b()]);
        pkt[16] = 0xFF;
        self.dev.write(&pkt)?;

        let mut apply = [0u8; 20];
        apply[0] = 0x11;
        apply[1] = 0xFF;
        apply[2] = 0x12;
        apply[3] = 0x70;
        self.dev.write(&apply)?;
        Ok(())
    }

    fn send_g815_g915_init_direct(&mut self) -> Result<()> {
        let mode_feat = if self.protocol == LogitechProtocol::G815 {
            0x0F
        } else {
            self.mode_feat_idx
        };

        let mut p1 = [0u8; 20];
        p1[0] = 0x11;
        p1[1] = self.dev_idx;
        p1[2] = self.feat_4522_idx;
        p1[3] = 0x3E;
        self.dev.write(&p1)?;

        let mut p2 = [0u8; 20];
        p2[0] = 0x11;
        p2[1] = self.dev_idx;
        p2[2] = self.feat_4522_idx;
        p2[3] = 0x1E;
        self.dev.write(&p2)?;

        let mut p3 = [0u8; 20];
        p3[0] = 0x11;
        p3[1] = self.dev_idx;
        p3[2] = mode_feat;
        p3[3] = 0x1E;
        p3[16] = 0x01;
        self.dev.write(&p3)?;

        let mut p4 = [0u8; 20];
        p4[0] = 0x11;
        p4[1] = self.dev_idx;
        p4[2] = mode_feat;
        p4[3] = 0x1E;
        p4[4] = 0x01;
        p4[16] = 0x01;
        self.dev.write(&p4)?;

        self.direct_initialized = true;
        Ok(())
    }

    fn g815_g915_keycode(&self, idx: usize) -> u8 {
        let kb_count = self
            .state
            .zones
            .first()
            .map(|z| z.leds_count as usize)
            .unwrap_or(0);
        if idx < kb_count {
            // Map matrix keys to HID usage codes minus 0x03 (range 0x01..=0x7F, avoiding 0xFF)
            ((idx % 0x70) + 1) as u8
        } else if idx == kb_count {
            0x9B // Media
        } else {
            0xD2 // Logo
        }
    }

    fn send_g815_g915_direct(&mut self) -> Result<()> {
        if !self.direct_initialized {
            self.send_g815_g915_init_direct()?;
        }
        // Send 0x1F little direct packets (up to 4 keys * 4 bytes) + 0xFF end-of-data byte + 0x7F commit
        let perkey = self.perkey_idx;
        let frame_type = 0x1F; // LOGITECH_G815_ZONE_FRAME_TYPE_LITTLE (0x1F)
        let chunks: Vec<Vec<(u8, RgbColor)>> = self
            .state
            .colors
            .iter()
            .enumerate()
            .map(|(idx, &c)| (self.g815_g915_keycode(idx), c))
            .collect::<Vec<_>>()
            .chunks(4)
            .map(|c| c.to_vec())
            .collect();

        let last_full = chunks.last().is_some_and(|c| c.len() == 4);
        for cols in &chunks {
            let mut pkt = [0u8; 20];
            pkt[0] = 0x11;
            pkt[1] = self.dev_idx;
            pkt[2] = perkey;
            pkt[3] = frame_type;
            for (i, (keycode, c)) in cols.iter().enumerate() {
                let off = 4 + i * 4;
                pkt[off] = *keycode;
                pkt[off + 1] = c.r();
                pkt[off + 2] = c.g();
                pkt[off + 3] = c.b();
            }
            if cols.len() < 4 {
                pkt[4 + cols.len() * 4] = 0xFF;
            }
            self.dev.write(&pkt)?;
        }
        if last_full || chunks.is_empty() {
            let mut term = [0u8; 20];
            term[0] = 0x11;
            term[1] = self.dev_idx;
            term[2] = perkey;
            term[3] = frame_type;
            term[4] = 0xFF;
            self.dev.write(&term)?;
        }
        let mut commit = [0u8; 20];
        commit[0] = 0x11;
        commit[1] = self.dev_idx;
        commit[2] = perkey;
        commit[3] = 0x7F;
        self.dev.write(&commit)?;
        Ok(())
    }

    fn send_g815_g915_mode(&mut self, mode: &Mode) -> Result<()> {
        let is_g915 = self.protocol == LogitechProtocol::G915;
        let hw_mode = match mode.name.as_str() {
            "Off" => 0x00,
            "Static" => 0x01,
            "Breathing" => 0x02,
            "Spectrum Cycle" => 0x03,
            "Wave" => 0x04,
            _ => mode.value as u8,
        };
        let speed = if mode.speed <= 255 {
            (mode.speed as u16).saturating_mul(100)
        } else {
            mode.speed as u16
        };
        let brightness = if is_g915 {
            mode.brightness.min(100) as u8
        } else {
            0x64
        };
        let c = mode
            .colors
            .first()
            .copied()
            .or_else(|| self.state.colors.first().copied())
            .unwrap_or(RgbColor::WHITE);

        if is_g915 {
            let mut p1 = [0u8; 20];
            p1[0] = 0x11;
            p1[1] = self.dev_idx;
            p1[2] = self.feat_4522_idx;
            p1[3] = 0x3E;
            self.dev.write(&p1)?;

            let mut p2 = [0u8; 20];
            p2[0] = 0x11;
            p2[1] = self.dev_idx;
            p2[2] = self.feat_4522_idx;
            p2[3] = 0x1E;
            self.dev.write(&p2)?;
        }

        // G915 zone IDs: LOGO=0x00, KEYBOARD=0x01; G815 zone IDs: KEYBOARD=0x00, LOGO=0x01
        let zones: &[u8] = if is_g915 { &[0x01, 0x00] } else { &[0x00, 0x01] };
        let cmd_byte = if is_g915 { 0x1E } else { 0x3D };

        for &zone in zones {
            let mut pkt = [0u8; 20];
            pkt[0] = 0x11;
            pkt[1] = self.dev_idx;
            pkt[2] = self.mode_feat_idx;
            pkt[3] = cmd_byte;
            pkt[4] = zone;
            let zone_mode = if is_g915 && zone == 0x00 {
                // Logo on G915 only supports Off(0), Static(1), Cycle(2), Breathing(3)
                match hw_mode {
                    0x00 => 0x00,
                    0x02 => 0x03,
                    0x03 => 0x02,
                    _ => 0x01,
                }
            } else {
                hw_mode
            };
            pkt[5] = zone_mode;
            pkt[6] = c.r();
            pkt[7] = c.g();
            pkt[8] = c.b();
            match hw_mode {
                0x01 => {
                    pkt[9] = 0x02;
                }
                0x02 => {
                    pkt[9] = (speed >> 8) as u8;
                    pkt[10] = (speed & 0xFF) as u8;
                    pkt[12] = brightness;
                }
                0x03 => {
                    pkt[11] = (speed >> 8) as u8;
                    pkt[12] = (speed & 0xFF) as u8;
                    pkt[13] = brightness;
                }
                0x04 => {
                    pkt[12] = (speed & 0xFF) as u8;
                    pkt[13] = 0x01;
                    pkt[14] = brightness;
                    pkt[15] = (speed >> 8) as u8;
                }
                _ => {}
            }
            pkt[16] = 0x01;
            self.dev.write(&pkt)?;
        }
        self.direct_initialized = false;
        Ok(())
    }

    fn claim_hidpp20_sw_control(&mut self) -> Result<()> {
        if self.sw_control_claimed || self.feature_idx == 0 {
            return Ok(());
        }
        let mut pkt = [0u8; 20];
        pkt[0] = 0x11;
        pkt[1] = self.dev_idx;
        pkt[2] = self.feature_idx;
        if self.is_8070_rgb {
            pkt[3] = 0x80 | HIDPP20_SW_ID;
            pkt[4] = 0x01;
            pkt[5] = 0x01;
        } else {
            pkt[3] = 0x50 | HIDPP20_SW_ID;
            pkt[4] = 0x01;
            pkt[5] = 0x03;
            pkt[6] = 0x06;
        }
        self.dev.write(&pkt)?;
        self.sw_control_claimed = true;
        Ok(())
    }

    fn send_hidpp20_zone_effect(
        &self,
        cluster_idx: u8,
        effect_idx: u8,
        effect_id: u16,
        c: RgbColor,
        period: u16,
        brightness: u8,
    ) -> Result<()> {
        let mut pkt = [0u8; 20];
        pkt[0] = 0x11;
        pkt[1] = self.dev_idx;
        pkt[2] = self.feature_idx;
        // fn1 (0x10) for 0x8071/0x0600, fn3 (0x30) for 0x8070
        pkt[3] = (if self.is_8070_rgb { 0x30 } else { 0x10 }) | HIDPP20_SW_ID;
        pkt[4] = cluster_idx;
        pkt[5] = effect_idx;
        match effect_id {
            0x0001 => {
                pkt[6] = c.r();
                pkt[7] = c.g();
                pkt[8] = c.b();
                if c.r() != 0 || c.g() != 0 || c.b() != 0 {
                    pkt[9] = 0x02;
                }
            }
            0x000A => {
                pkt[6] = c.r();
                pkt[7] = c.g();
                pkt[8] = c.b();
                pkt[9] = (period >> 8) as u8;
                pkt[10] = (period & 0xFF) as u8;
                pkt[12] = brightness;
            }
            0x0003 => {
                pkt[11] = (period >> 8) as u8;
                pkt[12] = (period & 0xFF) as u8;
                pkt[13] = brightness;
            }
            0x0002 => {
                // Wave
                pkt[12] = (period & 0xFF) as u8;
                pkt[13] = 0x01;
                pkt[14] = brightness;
                pkt[15] = (period >> 8) as u8;
            }
            _ => {}
        }
        pkt[16] = 0x01; // transient/apply
        self.dev.write(&pkt)?;
        Ok(())
    }
}

impl RgbController for LogitechLightsyncController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();

        match self.protocol {
            LogitechProtocol::Lightsync => {
                if mode.value == MODE_DIRECT && !self.direct_initialized {
                    self.send_lightsync_direct_mode(true)?;
                    self.direct_initialized = true;
                }
                for (i, &c) in self.state.colors.iter().enumerate() {
                    self.send_hidpp_rgb(
                        i as u8,
                        mode.value as u8,
                        c,
                        mode.speed as u16,
                        mode.brightness.min(100) as u8,
                    )?;
                }
            }
            LogitechProtocol::G203Lightsync => {
                if mode.value == MODE_DIRECT {
                    self.send_g203l_direct()?;
                } else {
                    let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                    let mut pkt = [0u8; 20];
                    pkt[0] = 0x11;
                    pkt[1] = 0xFF;
                    pkt[2] = 0x0E;
                    pkt[3] = 0x10;
                    pkt[4] = 0x00;
                    pkt[5] = mode.value as u8;
                    pkt[6] = c.r();
                    pkt[7] = c.g();
                    pkt[8] = c.b();
                    self.dev.write(&pkt)?;
                }
            }
            LogitechProtocol::G213 => {
                if mode.value == MODE_DIRECT {
                    for (i, &c) in self.state.colors.iter().enumerate() {
                        let mut pkt = [0u8; 20];
                        pkt[0] = 0x11;
                        pkt[1] = 0xFF;
                        pkt[2] = 0x0C;
                        pkt[3] = 0x3A;
                        pkt[4] = (i + 1) as u8;
                        pkt[5] = 0x01;
                        pkt[6] = c.r();
                        pkt[7] = c.g();
                        pkt[8] = c.b();
                        pkt[9] = 0x02;
                        self.dev.write(&pkt)?;
                    }
                } else {
                    let g213_mode = match mode.name.as_str() {
                        "Off" => 0x00,
                        "Breathing" => 0x02,
                        "Spectrum Cycle" => 0x03,
                        "Wave" => 0x04,
                        _ => mode.value as u8,
                    };
                    let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                    let speed = if mode.speed <= 255 {
                        (mode.speed as u16).saturating_mul(100)
                    } else {
                        mode.speed as u16
                    };
                    let mut pkt = [0u8; 20];
                    pkt[0] = 0x11;
                    pkt[1] = 0xFF;
                    pkt[2] = 0x0C;
                    pkt[3] = 0x3C;
                    pkt[4] = 0x00;
                    pkt[5] = g213_mode;
                    pkt[6] = c.r();
                    pkt[7] = c.g();
                    pkt[8] = c.b();
                    match g213_mode {
                        0x02 => {
                            pkt[9] = (speed >> 8) as u8;
                            pkt[10] = (speed & 0xFF) as u8;
                            pkt[12] = 0x64;
                        }
                        0x03 => {
                            pkt[11] = (speed >> 8) as u8;
                            pkt[12] = (speed & 0xFF) as u8;
                            pkt[13] = 0x64;
                        }
                        0x04 => {
                            pkt[11] = (speed >> 8) as u8;
                            pkt[12] = (speed & 0xFF) as u8;
                            pkt[13] = 0x01;
                            pkt[15] = (speed >> 8) as u8;
                        }
                        _ => {}
                    }
                    self.dev.write(&pkt)?;
                }
            }
            LogitechProtocol::G815 | LogitechProtocol::G915 => {
                if mode.name == "Direct" {
                    self.send_g815_g915_direct()?;
                } else {
                    self.send_g815_g915_mode(&mode)?;
                }
            }
            LogitechProtocol::G600 => {
                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let g600_mode = match mode.value {
                    MODE_OFF | MODE_DIRECT => 0x00,
                    MODE_BREATHING => 0x01,
                    MODE_CYCLE => 0x02,
                    _ => 0x00,
                };
                let pkt = [
                    0xF1,
                    c.r(),
                    c.g(),
                    c.b(),
                    g600_mode,
                    mode.speed.min(255) as u8,
                    0x00,
                    0x00,
                ];
                self.dev.send_feature_report(&pkt)?;
            }
            LogitechProtocol::G933 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let mut pkt = [0u8; 20];
                    pkt[0] = 0x11;
                    pkt[1] = 0xFF;
                    pkt[2] = 0x04;
                    if mode.value == MODE_OFF {
                        pkt[3] = 0x3F;
                        pkt[4] = i as u8;
                    } else {
                        pkt[3] = 0x3A;
                        pkt[4] = i as u8;
                        pkt[5] = 0x01;
                        pkt[6] = c.r();
                        pkt[7] = c.g();
                        pkt[8] = c.b();
                        pkt[9] = 0x02;
                    }
                    self.dev.write(&pkt)?;
                }
            }
            LogitechProtocol::X56 => {
                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let mut bright = [0u8; 64];
                bright[0] = 0x09;
                bright[2] = 0x02;
                bright[3] = if mode.value == MODE_OFF {
                    0
                } else {
                    mode.brightness.min(255) as u8
                };
                self.dev.send_feature_report(&bright)?;

                let mut rgb = [0u8; 64];
                rgb[0] = 0x09;
                rgb[2] = 0x03;
                rgb[3] = c.r();
                rgb[4] = c.g();
                rgb[5] = c.b();
                self.dev.send_feature_report(&rgb)?;

                let mut save = [0u8; 64];
                save[0] = 0x01;
                save[1] = 0x01;
                self.dev.send_feature_report(&save)?;
            }
            LogitechProtocol::Hidpp20 => {
                if self.headset_host_idx != 0 && mode.value == MODE_DIRECT {
                    let cols = self.state.colors.clone();
                    for (i, &c) in cols.iter().enumerate() {
                        let mut pkt = [0u8; 20];
                        pkt[0] = 0x11;
                        pkt[1] = self.dev_idx;
                        pkt[2] = self.headset_host_idx;
                        pkt[3] = 0x50 | HIDPP20_SW_ID;
                        pkt[4] = c.r();
                        pkt[5] = c.g();
                        pkt[6] = c.b();
                        pkt[7] = 1;
                        pkt[8] = i as u8;
                        self.dev.write(&pkt)?;
                    }
                    let mut end_pkt = [0u8; 20];
                    end_pkt[0] = 0x11;
                    end_pkt[1] = self.dev_idx;
                    end_pkt[2] = self.headset_host_idx;
                    end_pkt[3] = 0x60 | HIDPP20_SW_ID;
                    end_pkt[4] = 0x01;
                    self.dev.write(&end_pkt)?;
                } else if self.perkey_idx != 0 && mode.value == MODE_DIRECT && self.state.colors.len() > 8 {
                    for chunk in self.state.colors.chunks(4).enumerate() {
                        let (ci, cols) = chunk;
                        let mut pkt = [0u8; 20];
                        pkt[0] = 0x11;
                        pkt[1] = self.dev_idx;
                        pkt[2] = self.perkey_idx;
                        pkt[3] = 0x60 | HIDPP20_SW_ID;
                        for (i, c) in cols.iter().enumerate() {
                            let off = 4 + i * 4;
                            pkt[off] = (ci * 4 + i) as u8;
                            pkt[off + 1] = c.r();
                            pkt[off + 2] = c.g();
                            pkt[off + 3] = c.b();
                        }
                        self.dev.write(&pkt)?;
                    }
                    let mut end_pkt = [0u8; 20];
                    end_pkt[0] = 0x11;
                    end_pkt[1] = self.dev_idx;
                    end_pkt[2] = self.perkey_idx;
                    end_pkt[3] = 0x70 | HIDPP20_SW_ID;
                    self.dev.write(&end_pkt)?;
                } else {
                    self.claim_hidpp20_sw_control()?;
                    let (effect_idx, effect_id) = match mode.value {
                        MODE_OFF => (0x00, 0x0001),
                        MODE_DIRECT | MODE_STATIC => (0x01, 0x0001),
                        MODE_BREATHING => (0x02, 0x000A),
                        MODE_CYCLE => (0x03, 0x0003),
                        MODE_WAVE => (0x04, 0x0002),
                        _ => (0x01, 0x0001),
                    };
                    let iter_len = if self.state.zones.len() > 8 {
                        1
                    } else {
                        self.state.zones.len().max(1)
                    };
                    for i in 0..iter_len {
                        let c = if mode.value == MODE_OFF {
                            RgbColor::BLACK
                        } else {
                            self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK)
                        };
                        self.send_hidpp20_zone_effect(
                            i as u8,
                            effect_idx,
                            effect_id,
                            c,
                            mode.speed as u16,
                            mode.brightness.min(100) as u8,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if self.protocol == LogitechProtocol::Lightsync {
            let is_direct = self
                .state
                .modes
                .get(self.state.active_mode)
                .is_some_and(|m| m.value == MODE_DIRECT);
            self.send_lightsync_direct_mode(is_direct)?;
            self.direct_initialized = is_direct;
        }
        self.device_update_leds()
    }
}

fn build_modes_for(protocol: LogitechProtocol) -> Vec<Mode> {
    let mut modes = vec![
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
            value: MODE_CYCLE,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
            speed_min: 20000,
            speed_max: 1000,
            speed: 5000,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Breathing".into(),
            value: MODE_BREATHING,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            speed_min: 20000,
            speed_max: 1000,
            speed: 5000,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
    ];
    if matches!(
        protocol,
        LogitechProtocol::G815 | LogitechProtocol::G915 | LogitechProtocol::Hidpp20
    ) {
        modes.push(Mode {
            name: "Static".into(),
            value: MODE_STATIC,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        });
    }
    if matches!(
        protocol,
        LogitechProtocol::G213
            | LogitechProtocol::G815
            | LogitechProtocol::G915
            | LogitechProtocol::Hidpp20
    ) {
        modes.push(Mode {
            name: "Wave".into(),
            value: MODE_WAVE,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
            speed_min: 20000,
            speed_max: 1000,
            speed: 5000,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 100,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });
    }
    if matches!(protocol, LogitechProtocol::G815 | LogitechProtocol::G915) {
        for m in &mut modes {
            m.value = match m.name.as_str() {
                "Off" => 0x00,
                "Static" => 0x01,
                "Breathing" => 0x02,
                "Spectrum Cycle" => 0x03,
                "Wave" => 0x04,
                "Direct" => if protocol == LogitechProtocol::G815 { 0x05 } else { 0xFF },
                _ => m.value,
            };
        }
    }
    modes
}

const GENERIC_HIDPP20_SPEC: LogitechDeviceSpec = LogitechDeviceSpec {
    vid: LOGITECH_VID,
    pid: 0,
    name: "Logitech HID++ 2.0 Device",
    device_type: DeviceType::Unknown,
    protocol: LogitechProtocol::Hidpp20,
    interface: None,
    usage_page: None,
    usage: None,
    zones: &["Primary"],
    feature_idx: 0x0E,
    dev_idx: 0xFF,
    matrix_rows: 0,
    matrix_cols: 0,
};

pub fn match_logitech_spec(info: &HidDeviceInfo) -> Option<&'static LogitechDeviceSpec> {
    if let Some(spec) = LOGITECH_DEVICES.iter().find(|s| {
        if info.vendor_id != s.vid || info.product_id != s.pid {
            return false;
        }
        if let Some(iface) = s.interface {
            if info.interface_number != -1 && info.interface_number != iface {
                return false;
            }
        }
        if let Some(up) = s.usage_page {
            if info.usage_page != 0 && info.usage_page != up {
                return false;
            }
        }
        if let Some(u) = s.usage {
            if info.usage_page != 0 && info.usage != u {
                return false;
            }
        }
        true
    }) {
        return Some(spec);
    }

    // Wildcard HID++ 2.0 matching for 0x046D USB/Bluetooth vendor pages (0xFF00/2, 0xFF43, iface 1 0xFF00, 0xFFA0/1)
    if info.vendor_id == LOGITECH_VID
        && ((info.usage_page == 0xFF00 && info.usage == 2)
            || info.usage_page == 0xFF43
            || (info.interface_number == 1 && info.usage_page == 0xFF00)
            || (info.usage_page == 0xFFA0 && info.usage == 1))
    {
        return Some(&GENERIC_HIDPP20_SPEC);
    }
    None
}

pub fn detect_logitech_lightsync(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = HashSet::new();
    for info in devices {
        let Some(spec) = match_logitech_spec(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        debug!("Opening {} at {}", spec.name, info.path_str);
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match LogitechLightsyncController::open_with_transport(
                Box::new(dev),
                spec,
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

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mock_info(vid: u16, pid: u16, iface: i32, page: u16, usage: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw50").unwrap(),
            path_str: format!("/dev/hidraw50-{vid:04x}-{pid:04x}"),
            vendor_id: vid,
            product_id: pid,
            interface_number: iface,
            usage_page: page,
            usage,
            serial_number: String::new(),
            manufacturer: String::new(),
            product_string: String::new(),
        }
    }

    #[test]
    fn logitech_lightsync_and_g203l_and_g213_framing() {
        // 1. Lightsync (G502 HERO 0xC08B)
        let info = mock_info(LOGITECH_VID, 0xC08B, 1, 0xFF00, 2);
        let spec = match_logitech_spec(&info).unwrap();
        let mock = MockHidTransport::new();
        let mut ctrl = LogitechLightsyncController::open_with_transport(
            Box::new(mock.clone()),
            spec,
            "HID: g502".into(),
        )
        .unwrap();
        // Verify init sent SetDirectMode(0x8A)
        assert_eq!(&mock.writes()[0][0..6], &[0x10, 0xFF, 0x0E, 0x8A, 0x01, 0x01]);
        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x40, 0x50, 0x60);
        ctrl.device_update_leds().unwrap();
        let writes = mock.writes();
        assert_eq!(writes.len(), 2);
        assert_eq!(&writes[0][0..10], &[0x11, 0xFF, 0x0E, 0x3A, 0x00, 0x01, 0x10, 0x20, 0x30, 0x02]);
        assert_eq!(&writes[1][0..10], &[0x11, 0xFF, 0x0E, 0x3A, 0x01, 0x01, 0x40, 0x50, 0x60, 0x02]);

        // 2. G203 Lightsync (0xC092)
        let g203l_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC092, 1, 0xFF00, 2)).unwrap();
        let mock2 = MockHidTransport::new();
        let mut g203l = LogitechLightsyncController::open_with_transport(
            Box::new(mock2.clone()),
            g203l_spec,
            "HID: g203l".into(),
        )
        .unwrap();
        assert_eq!(g203l.state().zones.len(), 3);
        mock2.clear();
        g203l.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
        g203l.state_mut().colors[1] = RgbColor::from_rgb(4, 5, 6);
        g203l.state_mut().colors[2] = RgbColor::from_rgb(7, 8, 9);
        g203l.device_update_leds().unwrap();
        let w2 = mock2.writes();
        assert_eq!(w2.len(), 2);
        assert_eq!(&w2[0][0..17], &[0x11, 0xFF, 0x12, 0x10, 1, 1, 2, 3, 2, 4, 5, 6, 3, 7, 8, 9, 0xFF]);
        assert_eq!(&w2[1][0..4], &[0x11, 0xFF, 0x12, 0x70]);

        // 3. G213 (0xC336)
        let g213_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC336, 1, 0xFF43, 0x0602)).unwrap();
        let mock3 = MockHidTransport::new();
        let mut g213 = LogitechLightsyncController::open_with_transport(
            Box::new(mock3.clone()),
            g213_spec,
            "HID: g213".into(),
        )
        .unwrap();
        assert_eq!(g213.state().zones.len(), 5);
        g213.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x80);
        g213.device_update_leds().unwrap();
        let w3 = mock3.writes();
        assert_eq!(w3.len(), 5);
        assert_eq!(&w3[0][0..10], &[0x11, 0xFF, 0x0C, 0x3A, 0x01, 0x01, 0xFF, 0x00, 0x80, 0x02]);
    }

    #[test]
    fn logitech_g600_x56_and_hidpp20_probe() {
        // G600 feature report
        let g600_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC24A, 1, 0xFF80, 0)).unwrap();
        let mock = MockHidTransport::new();
        let mut g600 = LogitechLightsyncController::open_with_transport(
            Box::new(mock.clone()),
            g600_spec,
            "HID: g600".into(),
        )
        .unwrap();
        g600.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        g600.device_update_leds().unwrap();
        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 1);
        assert_eq!(reps[0], vec![0xF1, 0x11, 0x22, 0x33, 0x00, 0x00, 0x00, 0x00]);

        // X56 HOTAS
        let x56_spec = match_logitech_spec(&mock_info(LOGITECH_X56_VID, 0x2221, 2, 0xFF00, 1)).unwrap();
        let mock_x56 = MockHidTransport::new();
        let mut x56 = LogitechLightsyncController::open_with_transport(
            Box::new(mock_x56.clone()),
            x56_spec,
            "HID: x56".into(),
        )
        .unwrap();
        x56.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        x56.device_update_leds().unwrap();
        let xreps = mock_x56.feature_reports_sent();
        assert_eq!(xreps.len(), 3);
        assert_eq!(&xreps[1][0..6], &[0x09, 0x00, 0x03, 0xAA, 0xBB, 0xCC]);
        assert_eq!(&xreps[2][0..2], &[0x01, 0x01]);

        // HID++ 2.0 feature probe (0x8071 -> feature 0x0D)
        let h_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC095, 1, 0xFF00, 2)).unwrap();
        let mock_h = MockHidTransport::new();
        mock_h.push_read_response(vec![0x11, 0xFF, 0x00, HIDPP20_SW_ID, 0x0D]);
        let mut h = LogitechLightsyncController::open_with_transport(
            Box::new(mock_h.clone()),
            h_spec,
            "HID: g502x".into(),
        )
        .unwrap();
        assert_eq!(h.feature_idx, 0x0D);
        mock_h.clear();
        h.state_mut().colors[0] = RgbColor::from_rgb(0x55, 0x66, 0x77);
        h.device_update_leds().unwrap();
        let hw = mock_h.writes();
        assert_eq!(hw.len(), 2);
        assert_eq!(&hw[0][0..7], &[0x11, 0xFF, 0x0D, 0x50 | HIDPP20_SW_ID, 0x01, 0x03, 0x06]);
        assert_eq!(&hw[1][0..10], &[0x11, 0xFF, 0x0D, 0x10 | HIDPP20_SW_ID, 0x00, 0x01, 0x55, 0x66, 0x77, 0x02]);
    }

    #[test]
    fn g815_direct_uses_0x1f_keycodes_and_0xff_terminator() {
        let spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC33F, 1, 0xFF43, 0)).unwrap();
        let mock = MockHidTransport::new();
        let mut c = LogitechLightsyncController::open_with_transport(
            Box::new(mock.clone()),
            spec,
            "HID: g815".into(),
        )
        .unwrap();
        c.state_mut().colors[0] = RgbColor::RED;
        mock.clear();
        c.device_update_leds().unwrap();
        let w = mock.writes();
        // First 4 packets are InitializeDirect (0x08:0x3E, 0x08:0x1E, 0x0F:0x1E, 0x0F:0x1E)
        assert_eq!(&w[0][0..4], &[0x11, 0xFF, 0x08, 0x3E]);
        assert_eq!(&w[1][0..4], &[0x11, 0xFF, 0x08, 0x1E]);
        assert!(w.iter().all(|p| p[3] != 0x6E));
        assert!(w.iter().any(|p| p[3] == 0x1F));
        // Second-to-last is last data packet with 0xFF terminator; last is 0x7F commit
        let last_data = &w[w.len() - 2];
        assert_eq!(last_data[3], 0x1F);
        assert!(last_data[4..].contains(&0xFF));
        assert_eq!(w.last().unwrap()[3], 0x7F);
    }

    #[test]
    fn g915_static_mode_uses_cmd_0x1e_mode_0x01_and_swapped_zones() {
        let spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC33E, 2, 0xFF00, 2)).unwrap();
        let mock = MockHidTransport::new();
        let mut c = LogitechLightsyncController::open_with_transport(
            Box::new(mock.clone()),
            spec,
            "HID: g915".into(),
        )
        .unwrap();
        let s_idx = c.state().find_mode_index("Static").unwrap();
        c.state_mut().active_mode = s_idx;
        mock.clear();
        c.device_update_mode().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 4);
        // BeginModeSet(): (feat_4522_idx=0x0E, 0x3E) then (feat_4522_idx=0x0E, 0x1E), both [16]==0x00
        assert_eq!(&w[0][0..4], &[0x11, 0xFF, 0x0E, 0x3E]);
        assert_eq!(w[0][16], 0x00);
        assert_eq!(&w[1][0..4], &[0x11, 0xFF, 0x0E, 0x1E]);
        assert_eq!(w[1][16], 0x00);
        // Keyboard (zone 0x01) + Logo (zone 0x00)
        assert!(w.iter().any(|p| p[2] == 0x09 && p[3] == 0x1E && p[4] == 0x01 && p[5] == 0x01 && p[16] == 0x01));
        assert!(w.iter().any(|p| p[2] == 0x09 && p[3] == 0x1E && p[4] == 0x00 && p[5] == 0x01 && p[16] == 0x01));
    }

    #[test]
    fn g213_breathing_uses_send_mode_0x3c() {
        let spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC336, 1, 0xFF43, 0x0602)).unwrap();
        let mock = MockHidTransport::new();
        let mut c = LogitechLightsyncController::open_with_transport(
            Box::new(mock.clone()),
            spec,
            "HID: g213".into(),
        )
        .unwrap();
        let b_idx = c.state().find_mode_index("Breathing").unwrap();
        c.state_mut().active_mode = b_idx;
        mock.clear();
        c.device_update_mode().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0][3], 0x3C);
        assert_eq!(w[0][5], 0x02);
    }

    #[test]
    fn lightsync_cycle_offsets_and_gpro_0x3c_and_g933_off_0x3f() {
        // Lightsync Cycle offsets + G Pro 0x3C
        let spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC085, 1, 0xFF00, 0)).unwrap();
        let mock = MockHidTransport::new();
        let mut c = LogitechLightsyncController::open_with_transport(
            Box::new(mock.clone()),
            spec,
            "HID: gpro".into(),
        )
        .unwrap();
        let cyc_idx = c.state().find_mode_index("Spectrum Cycle").unwrap();
        c.state_mut().active_mode = cyc_idx;
        c.state_mut().modes[cyc_idx].brightness = 77;
        mock.clear();
        c.device_update_mode().unwrap();
        let w = mock.writes();
        // First write is SetDirectMode(false) (0x10 ... 0x8A 0x00 0x00), second is 0x3C Cycle packet
        assert_eq!(&w[0][0..6], &[0x10, 0xFF, 0x0E, 0x8A, 0x00, 0x00]);
        assert_eq!(w[1][3], 0x3C);
        assert_eq!(w[1][13], 77);

        // G933 Off uses 0x3F
        let g933_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0x0A5B, 3, 0xFF43, 514)).unwrap();
        let mock_g933 = MockHidTransport::new();
        let mut g933 = LogitechLightsyncController::open_with_transport(
            Box::new(mock_g933.clone()),
            g933_spec,
            "HID: g933".into(),
        )
        .unwrap();
        let off_idx = g933.state().find_mode_index("Off").unwrap();
        g933.state_mut().active_mode = off_idx;
        mock_g933.clear();
        g933.device_update_mode().unwrap();
        assert_eq!(mock_g933.writes()[0][3], 0x3F);

        // X56 usage 3 matching
        assert!(match_logitech_spec(&mock_info(LOGITECH_X56_VID, 0x2221, 2, 0xFF00, 3)).is_some());
        assert!(match_logitech_spec(&mock_info(LOGITECH_X56_VID, 0xA221, 2, 0xFF00, 3)).is_some());
    }

    #[test]
    fn hidpp20_non_rgb_rejected_and_static_non_zero_effect_idx() {
        // Non-RGB wildcard device without IRoot feature response must fail cleanly
        let generic_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xFFFF, 1, 0xFF00, 2)).unwrap();
        let empty_mock = MockHidTransport::new();
        assert!(LogitechLightsyncController::open_with_transport(
            Box::new(empty_mock),
            generic_spec,
            "HID: nonrgb".into(),
        ).is_err());

        // Static mode on HID++ 2.0 does not hardcode effect_idx = 0
        let h_spec = match_logitech_spec(&mock_info(LOGITECH_VID, 0xC095, 1, 0xFF00, 2)).unwrap();
        let mock_h = MockHidTransport::new();
        mock_h.push_read_response(vec![0x11, 0xFF, 0x00, HIDPP20_SW_ID, 0x0D]);
        let mut h = LogitechLightsyncController::open_with_transport(
            Box::new(mock_h.clone()),
            h_spec,
            "HID: g502x".into(),
        )
        .unwrap();
        let s_idx = h.state().find_mode_index("Static").unwrap();
        h.state_mut().active_mode = s_idx;
        mock_h.clear();
        h.device_update_mode().unwrap();
        let hw = mock_h.writes();
        assert!(hw.iter().any(|p| (p[3] & 0xF0) == 0x10 && p[5] != 0x00));
    }
}
