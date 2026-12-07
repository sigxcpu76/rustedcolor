use anyhow::{Result, bail};
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, ResourceManager, RgbColor,
    RgbController, SettingsManager, Zone, ZoneType,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::thread;
use std::time::Duration;
use tracing::{debug, warn};

use super::common::{Hsv, hsv2rgb, key_names::*, rgb2hsv};
use super::qmk_keychron_patches::find_keychron_patch;

pub const QMK_USAGE_PAGE: u16 = 0xFF60;
pub const QMK_USAGE: u16 = 0x61;

pub const RASPBERRY_PI_VID: u16 = 0x2E8A;
pub const RASPBERRY_PI_500_PLUS_PID: u16 = 0x0011;
pub const YMDK_84_VID: u16 = 0x20A0;
pub const YMDK_84_PID: u16 = 0x422D;
pub const KEYCHRON_QMK_VID: u16 = 0x3434;

pub fn qmk_keycode_name(kc: u16) -> &'static str {
    match kc {
        0x0000 => KEY_EN_UNUSED,
        0x0001 => KEY_EN_RIGHT_FUNCTION,
        0x0004 => KEY_EN_A,
        0x0005 => KEY_EN_B,
        0x0006 => KEY_EN_C,
        0x0007 => KEY_EN_D,
        0x0008 => KEY_EN_E,
        0x0009 => KEY_EN_F,
        0x000A => KEY_EN_G,
        0x000B => KEY_EN_H,
        0x000C => KEY_EN_I,
        0x000D => KEY_EN_J,
        0x000E => KEY_EN_K,
        0x000F => KEY_EN_L,
        0x0010 => KEY_EN_M,
        0x0011 => KEY_EN_N,
        0x0012 => KEY_EN_O,
        0x0013 => KEY_EN_P,
        0x0014 => KEY_EN_Q,
        0x0015 => KEY_EN_R,
        0x0016 => KEY_EN_S,
        0x0017 => KEY_EN_T,
        0x0018 => KEY_EN_U,
        0x0019 => KEY_EN_V,
        0x001A => KEY_EN_W,
        0x001B => KEY_EN_X,
        0x001C => KEY_EN_Y,
        0x001D => KEY_EN_Z,
        0x001E => KEY_EN_1,
        0x001F => KEY_EN_2,
        0x0020 => KEY_EN_3,
        0x0021 => KEY_EN_4,
        0x0022 => KEY_EN_5,
        0x0023 => KEY_EN_6,
        0x0024 => KEY_EN_7,
        0x0025 => KEY_EN_8,
        0x0026 => KEY_EN_9,
        0x0027 => KEY_EN_0,
        0x0028 => KEY_EN_ANSI_ENTER,
        0x0029 => KEY_EN_ESCAPE,
        0x002A => KEY_EN_BACKSPACE,
        0x002B => KEY_EN_TAB,
        0x002C => KEY_EN_SPACE,
        0x002D => KEY_EN_MINUS,
        0x002E => KEY_EN_EQUALS,
        0x002F => KEY_EN_LEFT_BRACKET,
        0x0030 => KEY_EN_RIGHT_BRACKET,
        0x0031 => KEY_EN_ANSI_BACK_SLASH,
        0x0032 => KEY_EN_POUND,
        0x0033 => KEY_EN_SEMICOLON,
        0x0034 => KEY_EN_QUOTE,
        0x0035 => KEY_EN_BACK_TICK,
        0x0036 => KEY_EN_COMMA,
        0x0037 => KEY_EN_PERIOD,
        0x0038 => KEY_EN_FORWARD_SLASH,
        0x0039 => KEY_EN_CAPS_LOCK,
        0x003A => KEY_EN_F1,
        0x003B => KEY_EN_F2,
        0x003C => KEY_EN_F3,
        0x003D => KEY_EN_F4,
        0x003E => KEY_EN_F5,
        0x003F => KEY_EN_F6,
        0x0040 => KEY_EN_F7,
        0x0041 => KEY_EN_F8,
        0x0042 => KEY_EN_F9,
        0x0043 => KEY_EN_F10,
        0x0044 => KEY_EN_F11,
        0x0045 => KEY_EN_F12,
        0x0046 => KEY_EN_PRINT_SCREEN,
        0x0047 => KEY_EN_SCROLL_LOCK,
        0x0048 => KEY_EN_PAUSE_BREAK,
        0x0049 => KEY_EN_INSERT,
        0x004A => KEY_EN_HOME,
        0x004B => KEY_EN_PAGE_UP,
        0x004C => KEY_EN_DELETE,
        0x004D => KEY_EN_END,
        0x004E => KEY_EN_PAGE_DOWN,
        0x004F => KEY_EN_RIGHT_ARROW,
        0x0050 => KEY_EN_LEFT_ARROW,
        0x0051 => KEY_EN_DOWN_ARROW,
        0x0052 => KEY_EN_UP_ARROW,
        0x0053 => KEY_EN_NUMPAD_LOCK,
        0x0054 => KEY_EN_NUMPAD_DIVIDE,
        0x0055 => KEY_EN_NUMPAD_TIMES,
        0x0056 => KEY_EN_NUMPAD_MINUS,
        0x0057 => KEY_EN_NUMPAD_PLUS,
        0x0058 => KEY_EN_NUMPAD_ENTER,
        0x0059 => KEY_EN_NUMPAD_1,
        0x005A => KEY_EN_NUMPAD_2,
        0x005B => KEY_EN_NUMPAD_3,
        0x005C => KEY_EN_NUMPAD_4,
        0x005D => KEY_EN_NUMPAD_5,
        0x005E => KEY_EN_NUMPAD_6,
        0x005F => KEY_EN_NUMPAD_7,
        0x0060 => KEY_EN_NUMPAD_8,
        0x0061 => KEY_EN_NUMPAD_9,
        0x0062 => KEY_EN_NUMPAD_0,
        0x0063 => KEY_EN_NUMPAD_PERIOD,
        0x0064 => KEY_EN_ISO_BACK_SLASH,
        0x0065 => KEY_EN_MENU,
        0x0068 => KEY_EN_F13,
        0x0069 => KEY_EN_F14,
        0x006A => KEY_EN_F15,
        0x006B => KEY_EN_F16,
        0x006C => KEY_EN_F17,
        0x006D => KEY_EN_F18,
        0x006E => KEY_EN_F19,
        0x006F => KEY_EN_F20,
        0x0070 => KEY_EN_F21,
        0x0071 => KEY_EN_F22,
        0x0072 => KEY_EN_F23,
        0x0073 => KEY_EN_F24,
        0x00A8 => KEY_EN_MEDIA_MUTE,
        0x00A9 => KEY_EN_MEDIA_VOLUME_UP,
        0x00AA => KEY_EN_MEDIA_VOLUME_DOWN,
        0x00AB => KEY_EN_MEDIA_NEXT,
        0x00AC => KEY_EN_MEDIA_PREVIOUS,
        0x00AD => KEY_EN_MEDIA_STOP,
        0x00AE => KEY_EN_MEDIA_PLAY_PAUSE,
        0x00AF => "Key: Media Select",
        0x00B0 => "Key: Media Eject",
        0x00BD => "Key: Brightness Up",
        0x00BE => "Key: Brightness Down",
        196 => "Key: Task Manager",
        202 => "Key: RGB Brightness Up",
        203 => "Key: RGB Brightness Down",
        216 => KEY_EN_LEFT_SHIFT,
        217 => KEY_EN_RIGHT_SHIFT,
        0x00E0 => KEY_EN_LEFT_CONTROL,
        0x00E1 => KEY_EN_LEFT_SHIFT,
        0x00E2 => KEY_EN_LEFT_ALT,
        0x00E3 => KEY_EN_LEFT_WINDOWS,
        0x00E4 => KEY_EN_RIGHT_CONTROL,
        0x00E5 => KEY_EN_RIGHT_SHIFT,
        0x00E6 => KEY_EN_RIGHT_ALT,
        0x00E7 => KEY_EN_RIGHT_WINDOWS,
        _ => KEY_EN_UNUSED,
    }
}

fn parse_hex_u16(s: &str) -> Option<u16> {
    let trimmed = s.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    u16::from_str_radix(hex, 16).ok()
}

pub fn parse_qmk_settings_devices(settings: &SettingsManager, section: &str) -> Vec<(String, u16, u16)> {
    let mut out = Vec::new();
    let Some(val) = settings.get_section(section) else {
        return out;
    };
    let Some(arr) = val.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for item in arr {
        let Some(vid_s) = item.get("usb_vid").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(pid_s) = item.get("usb_pid").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        if let (Some(vid), Some(pid)) = (parse_hex_u16(vid_s), parse_hex_u16(pid_s)) {
            out.push((name.to_string(), vid, pid));
        }
    }
    out
}

/* ========================================================================= *\
| 1. QMK OpenRGB Protocol (Rev 9, B, C, D, E)                               |
\* ========================================================================= */

const QMK_OPENRGB_PACKET_SIZE: usize = 65;
const QMK_OPENRGB_HID_READ_TIMEOUT: i32 = 50;
const QMK_OPENRGB_MAX_RETRIES: usize = 5;

const QMK_OPENRGB_PROTOCOL_VERSION_9: u8 = 0x09;
const QMK_OPENRGB_PROTOCOL_VERSION_B: u8 = 0x0B;
const QMK_OPENRGB_PROTOCOL_VERSION_C: u8 = 0x0C;
const QMK_OPENRGB_PROTOCOL_VERSION_D: u8 = 0x0D;
const QMK_OPENRGB_PROTOCOL_VERSION_E: u8 = 0x0E;

const QMK_OPENRGB_GET_PROTOCOL_VERSION: u8 = 1;
const QMK_OPENRGB_GET_QMK_VERSION: u8 = 2;
const QMK_OPENRGB_GET_DEVICE_INFO: u8 = 3;
const QMK_OPENRGB_GET_MODE_INFO: u8 = 4;
const QMK_OPENRGB_GET_LED_INFO: u8 = 5;
const QMK_OPENRGB_GET_ENABLED_MODES: u8 = 6;
const QMK_OPENRGB_SET_MODE: u8 = 7;
const QMK_OPENRGB_DIRECT_MODE_SET_SINGLE_LED: u8 = 8;
const QMK_OPENRGB_DIRECT_MODE_SET_LEDS: u8 = 9;

const QMK_OPENRGB_FAILURE: u8 = 25;
const QMK_OPENRGB_SUCCESS: u8 = 50;

const QMK_OPENRGB_MODE_OPENRGB_DIRECT: u8 = 1;
const QMK_OPENRGB_MODE_SOLID_COLOR: u8 = 2;
const QMK_OPENRGB_MODE_ALPHA_MOD: u8 = 3;
const QMK_OPENRGB_MODE_GRADIENT_UP_DOWN: u8 = 4;
const QMK_OPENRGB_MODE_GRADIENT_LEFT_RIGHT: u8 = 5;
const QMK_OPENRGB_MODE_BREATHING: u8 = 6;
const QMK_OPENRGB_MODE_BAND_SAT: u8 = 7;
const QMK_OPENRGB_MODE_BAND_VAL: u8 = 8;
const QMK_OPENRGB_MODE_BAND_PINWHEEL_SAT: u8 = 9;
const QMK_OPENRGB_MODE_BAND_PINWHEEL_VAL: u8 = 10;
const QMK_OPENRGB_MODE_BAND_SPIRAL_SAT: u8 = 11;
const QMK_OPENRGB_MODE_BAND_SPIRAL_VAL: u8 = 12;
const QMK_OPENRGB_MODE_CYCLE_ALL: u8 = 13;
const QMK_OPENRGB_MODE_CYCLE_LEFT_RIGHT: u8 = 14;
const QMK_OPENRGB_MODE_CYCLE_UP_DOWN: u8 = 15;
const QMK_OPENRGB_MODE_CYCLE_OUT_IN: u8 = 16;
const QMK_OPENRGB_MODE_CYCLE_OUT_IN_DUAL: u8 = 17;
const QMK_OPENRGB_MODE_RAINBOW_MOVING_CHEVRON: u8 = 18;
const QMK_OPENRGB_MODE_CYCLE_PINWHEEL: u8 = 19;
const QMK_OPENRGB_MODE_CYCLE_SPIRAL: u8 = 20;
const QMK_OPENRGB_MODE_DUAL_BEACON: u8 = 21;
const QMK_OPENRGB_MODE_RAINBOW_BEACON: u8 = 22;
const QMK_OPENRGB_MODE_RAINBOW_PINWHEELS: u8 = 23;
const QMK_OPENRGB_MODE_RAINDROPS: u8 = 24;
const QMK_OPENRGB_MODE_JELLYBEAN_RAINDROPS: u8 = 25;
const QMK_OPENRGB_MODE_HUE_BREATHING: u8 = 26;
const QMK_OPENRGB_MODE_HUE_PENDULUM: u8 = 27;
const QMK_OPENRGB_MODE_HUE_WAVE: u8 = 28;
const QMK_OPENRGB_MODE_TYPING_HEATMAP: u8 = 29;
const QMK_OPENRGB_MODE_DIGITAL_RAIN: u8 = 30;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_SIMPLE: u8 = 31;
const QMK_OPENRGB_MODE_SOLID_REACTIVE: u8 = 32;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_WIDE: u8 = 33;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_MULTIWIDE: u8 = 34;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_CROSS: u8 = 35;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_MULTICROSS: u8 = 36;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_NEXUS: u8 = 37;
const QMK_OPENRGB_MODE_SOLID_REACTIVE_MULTINEXUS: u8 = 38;
const QMK_OPENRGB_MODE_SPLASH: u8 = 39;
const QMK_OPENRGB_MODE_MULTISPLASH: u8 = 40;
const QMK_OPENRGB_MODE_SOLID_SPLASH: u8 = 41;
const QMK_OPENRGB_MODE_SOLID_MULTISPLASH: u8 = 42;
const QMK_OPENRGB_MODE_PIXEL_RAIN: u8 = 43;
const QMK_OPENRGB_MODE_PIXEL_FLOW: u8 = 44;
const QMK_OPENRGB_MODE_PIXEL_FRACTAL: u8 = 45;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum QmkOpenRgbRev {
    Rev9,
    RevB,
    RevC,
    RevD,
    RevE,
}

impl QmkOpenRgbRev {
    pub fn from_protocol_version(v: u8) -> Option<Self> {
        match v {
            QMK_OPENRGB_PROTOCOL_VERSION_9 => Some(Self::Rev9),
            QMK_OPENRGB_PROTOCOL_VERSION_B => Some(Self::RevB),
            QMK_OPENRGB_PROTOCOL_VERSION_C => Some(Self::RevC),
            QMK_OPENRGB_PROTOCOL_VERSION_D => Some(Self::RevD),
            QMK_OPENRGB_PROTOCOL_VERSION_E => Some(Self::RevE),
            _ => None,
        }
    }

    pub fn max_leds_per_update(self) -> usize {
        match self {
            Self::Rev9 | Self::RevB | Self::RevC => 20,
            Self::RevD | Self::RevE => 15,
        }
    }

    pub fn supports_save(self) -> bool {
        matches!(self, Self::RevC | Self::RevD | Self::RevE)
    }

    pub fn uses_indexed_direct(self) -> bool {
        matches!(self, Self::RevD | Self::RevE)
    }
}

pub struct QmkOpenRgbController {
    dev: Box<dyn HidTransport>,
    rev: QmkOpenRgbRev,
    leds_per_update: usize,
    delay_ms: u64,
    total_number_of_leds: usize,
    led_values: Vec<u8>,
    state: ControllerState,
}

fn qmk_openrgb_xfer(dev: &dyn HidTransport, req: &[u8; QMK_OPENRGB_PACKET_SIZE]) -> Result<[u8; QMK_OPENRGB_PACKET_SIZE]> {
    let mut resp = [0u8; QMK_OPENRGB_PACKET_SIZE];
    for _ in 0..QMK_OPENRGB_MAX_RETRIES {
        dev.write(req)?;
        let n = dev.read_timeout(&mut resp, QMK_OPENRGB_HID_READ_TIMEOUT)?;
        if n > 0 {
            return Ok(resp);
        }
    }
    bail!("QMK OpenRGB HID read timed out after {} attempts", QMK_OPENRGB_MAX_RETRIES)
}

fn read_cstr(slice: &[u8]) -> (String, usize) {
    let mut s = String::new();
    let mut i = 0;
    while i < slice.len() && slice[i] != 0 {
        s.push(slice[i] as char);
        i += 1;
    }
    (s, i)
}

impl QmkOpenRgbController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        location: String,
        leds_per_update_cfg: Option<usize>,
        delay_ms: u64,
    ) -> Result<Self> {
        let mut req = [0u8; QMK_OPENRGB_PACKET_SIZE];
        req[1] = QMK_OPENRGB_GET_PROTOCOL_VERSION;
        let proto_resp = qmk_openrgb_xfer(&*dev, &req)?;
        let proto_ver = proto_resp[1];
        let Some(rev) = QmkOpenRgbRev::from_protocol_version(proto_ver) else {
            bail!("Unsupported QMK OpenRGB protocol version {}", proto_ver);
        };

        let max_per = rev.max_leds_per_update();
        let leds_per_update = leds_per_update_cfg.unwrap_or(max_per).clamp(1, max_per);

        // QMK version
        req.fill(0);
        req[1] = QMK_OPENRGB_GET_QMK_VERSION;
        dev.write(&req)?;
        let mut qmk_ver_buf = [0u8; QMK_OPENRGB_PACKET_SIZE];
        let _ = dev.read_timeout(&mut qmk_ver_buf, QMK_OPENRGB_HID_READ_TIMEOUT);
        let (qmk_version, _) = read_cstr(&qmk_ver_buf[1..]);

        // Device info
        req.fill(0);
        req[1] = QMK_OPENRGB_GET_DEVICE_INFO;
        let dev_resp = qmk_openrgb_xfer(&*dev, &req)?;
        let total_leds = dev_resp[1] as usize;
        let total_leds_with_empty = dev_resp[2] as usize;
        let (device_name, name_len) = read_cstr(&dev_resp[3..]);
        let vendor_start = (3 + name_len + 1).min(dev_resp.len());
        let (device_vendor, _) = read_cstr(&dev_resp[vendor_start..]);

        // Mode info
        req.fill(0);
        req[1] = QMK_OPENRGB_GET_MODE_INFO;
        let mode_resp = qmk_openrgb_xfer(&*dev, &req)?;
        let cur_mode = mode_resp[1];
        let cur_speed = mode_resp[2];
        let converted_hue = (mode_resp[3] as u32) * 359 / 255;
        let cur_mode_color = hsv2rgb(Hsv {
            hue: converted_hue,
            saturation: mode_resp[4],
            value: mode_resp[5],
        });

        // Enabled modes
        let modes = Self::build_modes(&*dev, rev, cur_mode_color)?;
        let active_mode = modes
            .iter()
            .position(|m| m.value == cur_mode as i32)
            .unwrap_or_else(|| match rev {
                QmkOpenRgbRev::Rev9 => {
                    (cur_mode.saturating_sub(1) as usize).min(modes.len().saturating_sub(1))
                }
                _ => {
                    if (cur_mode as usize) == modes.len() {
                        0
                    } else {
                        (cur_mode as usize).min(modes.len().saturating_sub(1))
                    }
                }
            });

        // LED info
        let query_count = total_leds.max(total_leds_with_empty);
        let mut led_points: Vec<(u8, u8)> = Vec::new();
        let mut led_flags: Vec<u8> = Vec::new();
        let mut led_names: Vec<String> = Vec::new();
        let mut led_colors: Vec<RgbColor> = Vec::new();
        let mut led_values: Vec<u8> = Vec::new();

        match rev {
            QmkOpenRgbRev::Rev9 => {
                for i in 0..query_count {
                    req.fill(0);
                    req[1] = QMK_OPENRGB_GET_LED_INFO;
                    req[2] = i as u8;
                    let r = qmk_openrgb_xfer(&*dev, &req)?;
                    if r[62] != QMK_OPENRGB_FAILURE {
                        led_points.push((r[1], r[2]));
                        led_flags.push(r[3]);
                        led_colors.push(RgbColor::from_rgb(r[4], r[5], r[6]));
                        led_values.push(i as u8);
                    }
                    if r[7] != 0 {
                        led_names.push(qmk_keycode_name(r[7] as u16).to_string());
                    } else if (r[3] & 8) != 0 {
                        led_names.push("Indicator LED".to_string());
                    }
                }
            }
            QmkOpenRgbRev::RevB | QmkOpenRgbRev::RevC => {
                let mut sent = 0usize;
                while sent < query_count {
                    let batch = (query_count - sent).min(8);
                    req.fill(0);
                    req[1] = QMK_OPENRGB_GET_LED_INFO;
                    req[2] = sent as u8;
                    req[3] = batch as u8;
                    let r = qmk_openrgb_xfer(&*dev, &req)?;
                    for k in 0..batch {
                        let off = k * 7;
                        if r[off + 3] != QMK_OPENRGB_FAILURE {
                            led_points.push((r[off + 1], r[off + 2]));
                            led_flags.push(r[off + 3]);
                            led_colors.push(RgbColor::from_rgb(r[off + 4], r[off + 5], r[off + 6]));
                            led_values.push((sent + k) as u8);
                        }
                        if r[off + 7] != 0 {
                            led_names.push(qmk_keycode_name(r[off + 7] as u16).to_string());
                        } else if (r[off + 3] & 8) != 0 {
                            led_names.push("Indicator LED".to_string());
                        }
                    }
                    sent += batch;
                }
            }
            QmkOpenRgbRev::RevD | QmkOpenRgbRev::RevE => {
                let mut ug_points = Vec::new();
                let mut ug_flags = Vec::new();
                let mut ug_names = Vec::new();
                let mut ug_colors = Vec::new();
                let mut ug_values = Vec::new();

                let mut sent = 0usize;
                while sent < query_count {
                    let batch = (query_count - sent).min(8);
                    req.fill(0);
                    req[1] = QMK_OPENRGB_GET_LED_INFO;
                    req[2] = sent as u8;
                    req[3] = batch as u8;
                    let r = qmk_openrgb_xfer(&*dev, &req)?;
                    for k in 0..batch {
                        let off = k * 7;
                        if r[off + 3] != QMK_OPENRGB_FAILURE {
                            if (r[off + 3] & 2) != 0 {
                                ug_points.push((r[off + 1], r[off + 2]));
                                ug_flags.push(r[off + 3]);
                                ug_colors.push(RgbColor::from_rgb(r[off + 4], r[off + 5], r[off + 6]));
                                ug_values.push((ug_values.len() + led_values.len()) as u8);
                            } else {
                                led_points.push((r[off + 1], r[off + 2]));
                                led_flags.push(r[off + 3]);
                                led_colors.push(RgbColor::from_rgb(r[off + 4], r[off + 5], r[off + 6]));
                                led_values.push((ug_values.len() + led_values.len()) as u8);
                            }
                        }
                        if r[off + 7] != 0 {
                            led_names.push(qmk_keycode_name(r[off + 7] as u16).to_string());
                        } else if (r[off + 3] & 2) != 0 {
                            ug_names.push(format!("Underglow: {}", ug_names.len() + led_names.len()));
                        } else if (r[off + 3] & 8) != 0 {
                            led_names.push("Indicator LED".to_string());
                        }
                    }
                    sent += batch;
                }
                led_points.extend(ug_points);
                led_flags.extend(ug_flags);
                led_colors.extend(ug_colors);
                led_names.extend(ug_names);
                led_values.extend(ug_values);
            }
        }

        let valid_leds = total_leds.min(led_flags.len());
        let mut key_leds = 0u32;
        let mut ug_leds = 0u32;
        for &flag in led_flags.iter().take(valid_leds) {
            if (flag & 2) != 0 {
                ug_leds += 1;
            } else if flag != 0 {
                key_leds += 1;
            }
        }

        if matches!(rev, QmkOpenRgbRev::Rev9 | QmkOpenRgbRev::RevB | QmkOpenRgbRev::RevC) {
            for i in 0..ug_leds {
                led_names.push(format!("Underglow: {}", key_leds + i));
            }
        }

        let number_of_leds = (key_leds + ug_leds) as usize;
        let (key_matrix, ug_matrix) = Self::build_matrices(
            &led_points[..number_of_leds.min(led_points.len())],
            &led_flags[..number_of_leds.min(led_flags.len())],
            ug_leds > 0,
        );

        let mut zones = vec![Zone {
            name: "Keyboard".into(),
            zone_type: ZoneType::Matrix,
            start_idx: 0,
            leds_count: key_leds,
            leds_min: key_leds,
            leds_max: key_leds,
            matrix_map: key_matrix,
            segments: Vec::new(),
            flags: 0,
        }];
        if ug_leds > 0 {
            zones.push(Zone {
                name: "Underglow".into(),
                zone_type: ZoneType::Matrix,
                start_idx: key_leds as usize,
                leds_count: ug_leds,
                leds_min: ug_leds,
                leds_max: ug_leds,
                matrix_map: ug_matrix,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let mut leds = Vec::with_capacity(number_of_leds);
        for i in 0..number_of_leds {
            let name = led_names.get(i).cloned().unwrap_or_default();
            let val = led_values.get(i).copied().unwrap_or(i as u8) as u32;
            leds.push(Led { name, value: val });
        }

        let mut colors = vec![RgbColor::BLACK; number_of_leds];
        for (dst, src) in colors.iter_mut().zip(led_colors.iter()) {
            *dst = *src;
        }

        let mut state = ControllerState {
            name: if device_name.is_empty() { "QMK Keyboard".into() } else { device_name },
            vendor: if device_vendor.is_empty() { "QMK".into() } else { device_vendor },
            description: format!("QMK OpenRGB Device (Protocol Version {})", proto_ver),
            version: qmk_version,
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors,
            ..Default::default()
        };
        if let Some(m) = state.modes.get_mut(active_mode)
            && m.flags.contains(ModeFlags::HAS_SPEED)
        {
            m.speed = cur_speed as u32;
        }

        Ok(Self {
            dev,
            rev,
            leds_per_update,
            delay_ms,
            total_number_of_leds: total_leds,
            led_values,
            state,
        })
    }

    fn build_modes(dev: &dyn HidTransport, rev: QmkOpenRgbRev, mode_color: RgbColor) -> Result<Vec<Mode>> {
        let mut req = [0u8; QMK_OPENRGB_PACKET_SIZE];
        let enabled: Vec<u8> = if rev == QmkOpenRgbRev::Rev9 {
            let mut list = Vec::new();
            for m_id in QMK_OPENRGB_MODE_OPENRGB_DIRECT..=QMK_OPENRGB_MODE_SOLID_MULTISPLASH {
                req.fill(0);
                req[1] = QMK_OPENRGB_GET_ENABLED_MODES;
                req[2] = m_id;
                if let Ok(r) = qmk_openrgb_xfer(dev, &req)
                    && r[1] == QMK_OPENRGB_SUCCESS
                {
                    list.push(m_id);
                }
            }
            list
        } else {
            req.fill(0);
            req[1] = QMK_OPENRGB_GET_ENABLED_MODES;
            let r = qmk_openrgb_xfer(dev, &req)?;
            r[1..].iter().copied().take_while(|&b| b != 0).collect()
        };

        let is_rev_e = rev == QmkOpenRgbRev::RevE;
        let save_flag = if rev.supports_save() {
            ModeFlags::MANUAL_SAVE
        } else {
            ModeFlags::empty()
        };

        let mut specs: Vec<(u8, &str, ModeFlags, ModeColorMode)> = vec![
            (QMK_OPENRGB_MODE_SOLID_COLOR, "Static", ModeFlags::HAS_MODE_SPECIFIC_COLOR, ModeColorMode::ModeSpecific),
            (
                QMK_OPENRGB_MODE_ALPHA_MOD,
                "Alpha Mod",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED },
                ModeColorMode::ModeSpecific,
            ),
            (
                QMK_OPENRGB_MODE_GRADIENT_UP_DOWN,
                "Gradient Up Down",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED },
                ModeColorMode::ModeSpecific,
            ),
            (
                QMK_OPENRGB_MODE_GRADIENT_LEFT_RIGHT,
                "Gradient Left Right",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED },
                ModeColorMode::ModeSpecific,
            ),
            (QMK_OPENRGB_MODE_BREATHING, "Breathing", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_BAND_SAT, "Band Saturation", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_BAND_VAL, "Band Value", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_BAND_PINWHEEL_SAT, "Band Pinwheel Saturation", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_BAND_PINWHEEL_VAL, "Band Pinwheel Value", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_BAND_SPIRAL_SAT, "Band Spiral Saturation", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_BAND_SPIRAL_VAL, "Band Spiral Value", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_CYCLE_ALL, "Cycle All", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_CYCLE_LEFT_RIGHT, "Cycle Left Right", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_CYCLE_UP_DOWN, "Cycle Up Down", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_CYCLE_OUT_IN, "Cycle Out In", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_CYCLE_OUT_IN_DUAL, "Cycle Out In Dual", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_RAINBOW_MOVING_CHEVRON, "Rainbow Moving Chevron", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_CYCLE_PINWHEEL, "Cycle Pinwheel", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_CYCLE_SPIRAL, "Cycle Spiral", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (
                QMK_OPENRGB_MODE_DUAL_BEACON,
                "Dual Beacon",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED } else { ModeFlags::HAS_SPEED },
                if is_rev_e { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            ),
            (
                QMK_OPENRGB_MODE_RAINBOW_BEACON,
                "Rainbow Beacon",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED } else { ModeFlags::HAS_SPEED },
                if is_rev_e { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            ),
            (
                QMK_OPENRGB_MODE_RAINBOW_PINWHEELS,
                "Rainbow Pinwheels",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED } else { ModeFlags::HAS_SPEED },
                if is_rev_e { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            ),
            (
                QMK_OPENRGB_MODE_RAINDROPS,
                "Raindrops",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() },
                if is_rev_e { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            ),
            (
                QMK_OPENRGB_MODE_JELLYBEAN_RAINDROPS,
                "Jellybean Raindrops",
                if is_rev_e { ModeFlags::HAS_MODE_SPECIFIC_COLOR } else { ModeFlags::empty() },
                if is_rev_e { ModeColorMode::ModeSpecific } else { ModeColorMode::None },
            ),
            (QMK_OPENRGB_MODE_HUE_BREATHING, "Hue Breathing", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_HUE_PENDULUM, "Hue Pendulum", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_HUE_WAVE, "Hue Wave", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_TYPING_HEATMAP, "Typing Heatmap", ModeFlags::empty(), ModeColorMode::None),
            (QMK_OPENRGB_MODE_DIGITAL_RAIN, "Digital Rain", ModeFlags::empty(), ModeColorMode::None),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_SIMPLE, "Solid Reactive Simple", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE, "Solid Reactive", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_WIDE, "Solid Reactive Wide", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_MULTIWIDE, "Solid Reactive Multi Wide", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_CROSS, "Solid Reactive Cross", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_MULTICROSS, "Solid Reactive Multi Cross", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_NEXUS, "Solid Reactive Nexus", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_REACTIVE_MULTINEXUS, "Solid Reactive Multi Nexus", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SPLASH, "Rainbow Reactive Splash", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_MULTISPLASH, "Rainbow Reactive Multi Splash", ModeFlags::HAS_SPEED, ModeColorMode::None),
            (QMK_OPENRGB_MODE_SOLID_SPLASH, "Solid Reactive Splash", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
            (QMK_OPENRGB_MODE_SOLID_MULTISPLASH, "Solid Reactive Multi Splash", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific),
        ];

        if is_rev_e {
            specs.push((QMK_OPENRGB_MODE_PIXEL_RAIN, "Pixel Rain", ModeFlags::HAS_SPEED, ModeColorMode::None));
            specs.push((QMK_OPENRGB_MODE_PIXEL_FLOW, "Pixel Flow", ModeFlags::HAS_SPEED, ModeColorMode::None));
            specs.push((QMK_OPENRGB_MODE_PIXEL_FRACTAL, "Pixel Fractal", ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific));
        }

        let mut modes = Vec::new();
        let mut current_mode = 1i32;

        if rev == QmkOpenRgbRev::Rev9 && enabled.contains(&QMK_OPENRGB_MODE_OPENRGB_DIRECT) {
            modes.push(Mode {
                name: "Direct".into(),
                value: current_mode,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
            current_mode += 1;
        }

        for (id, name, flags, color_mode) in specs {
            if !enabled.contains(&id) {
                continue;
            }
            let mut m = Mode {
                name: name.into(),
                value: current_mode,
                flags: flags | save_flag,
                color_mode,
                ..Default::default()
            };
            current_mode += 1;
            if m.flags.contains(ModeFlags::HAS_SPEED) {
                m.speed_min = 0;
                m.speed_max = 255;
                m.speed = 0x7F;
            }
            if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                m.colors_min = 1;
                m.colors_max = 1;
                m.colors = vec![mode_color];
            }
            modes.push(m);
        }

        if rev != QmkOpenRgbRev::Rev9 && enabled.contains(&QMK_OPENRGB_MODE_OPENRGB_DIRECT) {
            modes.insert(
                0,
                Mode {
                    name: "Direct".into(),
                    value: current_mode,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            );
        }

        if modes.is_empty() {
            modes.push(Mode {
                name: "Direct".into(),
                value: 1,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
        }

        Ok(modes)
    }

    fn build_matrices(
        points: &[(u8, u8)],
        flags: &[u8],
        has_underglow: bool,
    ) -> (Option<MatrixMap>, Option<MatrixMap>) {
        if points.is_empty() {
            return (None, None);
        }

        let rows_set: BTreeSet<u8> = points.iter().map(|p| p.1).collect();
        let rows_vec: Vec<u8> = rows_set.iter().copied().collect();

        let mut distances = Vec::new();
        for &ry in &rows_vec {
            let mut last_pos = 0i32;
            for &(px, py) in points {
                if py == ry {
                    distances.push((px as i32 - last_pos).abs());
                    last_pos = px as i32;
                }
            }
        }
        let mut divisor = 1usize;
        if !distances.is_empty() {
            let mut counts: HashMap<i32, usize> = HashMap::new();
            for &d in &distances {
                *counts.entry(d).or_insert(0) += 1;
            }
            let best = counts.into_iter().max_by_key(|&(_, c)| c).map(|(d, _)| d).unwrap_or(1);
            if best > 0 {
                divisor = best as usize;
            }
        }

        let num_rows = rows_vec.len().max(1);
        let max_cols = ((255.0 / divisor as f64).round() as usize) + 10;
        let mut key_grid = vec![vec![u32::MAX; max_cols]; num_rows];
        let mut ug_grid = vec![vec![u32::MAX; max_cols]; num_rows];
        let mut ug_counter = 0u32;

        for (i, (&(px, py), &flag)) in points.iter().zip(flags.iter()).enumerate() {
            if px == 255 && py == 255 {
                continue;
            }
            let Some(y) = rows_vec.iter().position(|&r| r == py) else {
                continue;
            };
            let mut x = ((px as f64 / divisor as f64).round() as usize).min(max_cols - 1);
            if (flag & 2) == 0 {
                while x + 1 < max_cols && key_grid[y][x] != u32::MAX {
                    x += 1;
                }
                key_grid[y][x] = i as u32;
            } else {
                while x + 1 < max_cols && ug_grid[y][x] != u32::MAX {
                    x += 1;
                }
                ug_grid[y][x] = ug_counter;
                ug_counter += 1;
            }
        }

        let clean = |grid: Vec<Vec<u32>>| -> Option<MatrixMap> {
            let mut non_empty_rows: Vec<Vec<u32>> = grid
                .into_iter()
                .filter(|r| r.iter().any(|&v| v != u32::MAX))
                .collect();
            if non_empty_rows.is_empty() {
                return None;
            }
            let first_non_empty_col = non_empty_rows
                .iter()
                .filter_map(|r| r.iter().position(|&v| v != u32::MAX))
                .min()
                .unwrap_or(0);
            let last_non_empty_col = non_empty_rows
                .iter()
                .filter_map(|r| r.iter().rposition(|&v| v != u32::MAX))
                .max()
                .unwrap_or(0);
            let width = last_non_empty_col - first_non_empty_col + 1;
            let height = non_empty_rows.len();
            let mut flat = Vec::with_capacity(width * height);
            for r in &mut non_empty_rows {
                flat.extend_from_slice(&r[first_non_empty_col..=last_non_empty_col]);
            }
            Some(MatrixMap {
                height: height as u32,
                width: width as u32,
                map: flat,
            })
        };

        let key_map = clean(key_grid);
        let ug_map = if has_underglow { clean(ug_grid) } else { None };
        (key_map, ug_map)
    }

    fn send_mode(&self, hsv: Hsv, mode_val: u8, speed: u8, save: bool) -> Result<()> {
        let mut req = [0u8; QMK_OPENRGB_PACKET_SIZE];
        req[1] = QMK_OPENRGB_SET_MODE;
        req[2] = ((hsv.hue.min(359) * 255) / 359) as u8;
        req[3] = hsv.saturation;
        req[4] = hsv.value;
        req[5] = mode_val;
        req[6] = speed;
        req[7] = u8::from(save);
        self.dev.write(&req)?;
        let mut resp = [0u8; QMK_OPENRGB_PACKET_SIZE];
        let _ = self.dev.read_timeout(&mut resp, QMK_OPENRGB_HID_READ_TIMEOUT);
        Ok(())
    }
}

impl RgbController for QmkOpenRgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let total = self.total_number_of_leds.min(self.state.colors.len());
        let mut leds_sent = 0usize;
        while leds_sent < total {
            let count = (total - leds_sent).min(self.leds_per_update);
            let mut pkt = [0u8; QMK_OPENRGB_PACKET_SIZE];
            pkt[1] = QMK_OPENRGB_DIRECT_MODE_SET_LEDS;
            if self.rev.uses_indexed_direct() {
                pkt[2] = count as u8;
                for i in 0..count {
                    let c = self.state.colors[leds_sent + i];
                    let val = self.led_values.get(leds_sent + i).copied().unwrap_or((leds_sent + i) as u8);
                    pkt[3 + i * 4] = val;
                    pkt[4 + i * 4] = c.r();
                    pkt[5 + i * 4] = c.g();
                    pkt[6 + i * 4] = c.b();
                }
            } else {
                pkt[2] = leds_sent as u8;
                pkt[3] = count as u8;
                for i in 0..count {
                    let c = self.state.colors[leds_sent + i];
                    pkt[4 + i * 3] = c.r();
                    pkt[5 + i * 3] = c.g();
                    pkt[6 + i * 3] = c.b();
                }
            }
            self.dev.write(&pkt)?;
            if self.delay_ms > 0 {
                thread::sleep(Duration::from_millis(self.delay_ms));
            }
            leds_sent += count;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        let Some(&c) = self.state.colors.get(led_idx) else {
            return Ok(());
        };
        let mut pkt = [0u8; QMK_OPENRGB_PACKET_SIZE];
        pkt[1] = QMK_OPENRGB_DIRECT_MODE_SET_SINGLE_LED;
        pkt[2] = if self.rev.uses_indexed_direct() {
            self.led_values.get(led_idx).copied().unwrap_or(led_idx as u8)
        } else {
            led_idx as u8
        };
        pkt[3] = c.r();
        pkt[4] = c.g();
        pkt[5] = c.b();
        self.dev.write(&pkt)?;
        let mut resp = [0u8; QMK_OPENRGB_PACKET_SIZE];
        let _ = self.dev.read_timeout(&mut resp, QMK_OPENRGB_HID_READ_TIMEOUT);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        match mode.color_mode {
            ModeColorMode::PerLed => self.send_mode(Hsv { hue: 0, saturation: 255, value: 255 }, mode.value as u8, 127, false),
            ModeColorMode::None => self.send_mode(Hsv { hue: 0, saturation: 255, value: 255 }, mode.value as u8, mode.speed as u8, false),
            ModeColorMode::ModeSpecific | ModeColorMode::Random => {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let hsv = rgb2hsv(c);
                let spd = if mode.flags.contains(ModeFlags::HAS_SPEED) { mode.speed as u8 } else { 127 };
                self.send_mode(hsv, mode.value as u8, spd, false)
            }
        }
    }

    fn device_save_mode(&mut self) -> Result<()> {
        if !self.rev.supports_save() {
            return Ok(());
        }
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        match mode.color_mode {
            ModeColorMode::None => self.send_mode(Hsv { hue: 0, saturation: 255, value: 255 }, mode.value as u8, mode.speed as u8, true),
            ModeColorMode::ModeSpecific => {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let hsv = rgb2hsv(c);
                let spd = if mode.flags.contains(ModeFlags::HAS_SPEED) { mode.speed as u8 } else { 127 };
                self.send_mode(hsv, mode.value as u8, spd, true)
            }
            _ => Ok(()),
        }
    }
}

pub fn detect_qmk_openrgb(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let configured = parse_qmk_settings_devices(settings, "QMKOpenRGBDevices");
    if configured.is_empty() {
        return found;
    }

    let leds_per_update = settings
        .get_section("QMKOpenRGBDevices")
        .and_then(|v| v.get("leds_per_update"))
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);
    let delay_ms = settings
        .get_section("QMKOpenRGBDevices")
        .and_then(|v| v.get("delay"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let mut seen = HashSet::new();
    for info in devices {
        if info.interface_number != 1
            || info.usage_page != QMK_USAGE_PAGE
            || info.usage != QMK_USAGE
        {
            continue;
        }
        if !configured.iter().any(|&(_, vid, pid)| vid == info.vendor_id && pid == info.product_id) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match QmkOpenRgbController::open(
                Box::new(dev),
                format!("HID: {}", info.path_str),
                leds_per_update,
                delay_ms,
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("QMK OpenRGB init failed for {}: {e}", info.path_str),
            },
            Err(e) => debug!("QMK OpenRGB open failed: {e}"),
        }
    }
    found
}

/* ========================================================================= *\
| 2. QMK VialRGB Protocol                                                   |
\* ========================================================================= */

const VIAL_MSG_LEN: usize = 32;
const VIAL_CMD_GET_PROTOCOL_VERSION: u8 = 0x01;
const VIAL_CMD_DYNAMIC_KEYMAP_GET_KEYCODE: u8 = 0x04;
const VIAL_CMD_LIGHTING_SET_VALUE: u8 = 0x07;
const VIAL_CMD_LIGHTING_GET_VALUE: u8 = 0x08;
const VIAL_CMD_VIAL_COMMAND: u8 = 0xFE;

const VIAL_GET_KEYBOARD_ID: u8 = 0x00;
const VIALRGB_GET_INFO: u8 = 0x40;
const VIALRGB_GET_MODE: u8 = 0x41;
const VIALRGB_GET_SUPPORTED: u8 = 0x42;
const VIALRGB_GET_NUMBER_LEDS: u8 = 0x43;
const VIALRGB_GET_LED_INFO: u8 = 0x44;
const VIALRGB_SET_MODE: u8 = 0x41;
const VIALRGB_DIRECT_FASTSET: u8 = 0x42;

const VIALRGB_EFFECT_DIRECT: u16 = 1;
const VIALRGB_EFFECT_SOLID_COLOR: u16 = 2;
const VIALRGB_EFFECT_SKIP: u16 = 0xFFFF;

const VIALRGB_MODES: &[(u16, &str, bool)] = &[
    (0, "Off", false),
    (1, "Direct", false),
    (2, "Static", false),
    (3, "Alphas Mods", true),
    (4, "Gradient Up Down", true),
    (5, "Gradient Left Right", true),
    (6, "Breathing", true),
    (7, "Band Sat", true),
    (8, "Band Val", true),
    (9, "Band Pinwheel Sat", true),
    (10, "Band Pinwheel Val", true),
    (11, "Band Spiral Sat", true),
    (12, "Band Spiral Val", true),
    (13, "Cycle All", true),
    (14, "Cycle Left Right", true),
    (15, "Cycle Up Down", true),
    (16, "Rainbow Moving Chevron", true),
    (17, "Cycle Out In", true),
    (18, "Cycle Out In Dual", true),
    (19, "Cycle Pinwheel", true),
    (20, "Cycle Spiral", true),
    (21, "Dual Beacon", true),
    (22, "Rainbow Beacon", true),
    (23, "Rainbow Pinwheels", true),
    (24, "Raindrops", true),
    (25, "Jellybean Raindrops", true),
    (26, "Hue Breathing", true),
    (27, "Hue Pendulum", true),
    (28, "Hue Wave", true),
    (29, "Typing Heatmap", true),
    (30, "Digital Rain", true),
    (31, "Solid Reactive Simple", true),
    (32, "Solid Reactive", true),
    (33, "Solid Reactive Wide", true),
    (34, "Solid Reactive Multiwide", true),
    (35, "Solid Reactive Cross", true),
    (36, "Solid Reactive Multicross", true),
    (37, "Solid Reactive Nexus", true),
    (38, "Solid Reactive Multinexus", true),
    (39, "Splash", true),
    (40, "Multisplash", true),
    (41, "Solid Splash", true),
    (42, "Solid Multisplash", true),
    (43, "Pixel Rain", true),
    (44, "Pixel Fractal", true),
];

pub struct QmkVialRgbController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl QmkVialRgbController {
    fn send_cmd(dev: &dyn HidTransport, cmd: u8, subcmd: u8, data_in: &[u8]) -> Result<[u8; VIAL_MSG_LEN]> {
        let mut pkt = [0u8; VIAL_MSG_LEN + 1];
        pkt[0] = 0x00;
        pkt[1] = cmd;
        pkt[2] = subcmd;
        let copy_len = data_in.len().min(VIAL_MSG_LEN - 2);
        pkt[3..3 + copy_len].copy_from_slice(&data_in[..copy_len]);
        dev.write(&pkt)?;
        let mut resp = [0u8; VIAL_MSG_LEN];
        let _ = dev.read_timeout(&mut resp, 1000)?;
        Ok(resp)
    }

    pub fn open(
        dev: Box<dyn HidTransport>,
        name: String,
        vendor: String,
        serial: String,
        location: String,
    ) -> Result<Self> {
        let resp = Self::send_cmd(&*dev, VIAL_CMD_GET_PROTOCOL_VERSION, 0, &[])?;
        let via_proto = u16::from_le_bytes([resp[2], resp[3]]);
        if via_proto < 9 {
            bail!("VialRGB requires VIA protocol >= 9, got {}", via_proto);
        }

        let vial_resp = Self::send_cmd(&*dev, VIAL_CMD_VIAL_COMMAND, VIAL_GET_KEYBOARD_ID, &[])?;
        let vial_proto = u32::from_le_bytes([vial_resp[0], vial_resp[1], vial_resp[2], vial_resp[3]]);
        let uid = &vial_resp[4..12];
        let vialrgb_flag = vial_resp[12];
        if vial_proto < 4 || (vialrgb_flag & 1) == 0 {
            bail!("Device does not support VialRGB (vial_proto={}, flag={})", vial_proto, vialrgb_flag);
        }

        let info_resp = Self::send_cmd(&*dev, VIAL_CMD_LIGHTING_GET_VALUE, VIALRGB_GET_INFO, &[])?;
        let vialrgb_proto = u16::from_le_bytes([info_resp[2], info_resp[3]]);

        // Supported effects
        let mut supported_effects = vec![0u16];
        let mut max_effect = 0u16;
        for _ in 0..16 {
            if max_effect >= VIALRGB_EFFECT_SKIP {
                break;
            }
            let r = Self::send_cmd(&*dev, VIAL_CMD_LIGHTING_GET_VALUE, VIALRGB_GET_SUPPORTED, &max_effect.to_le_bytes())?;
            let mut done = false;
            for i in 0..15 {
                let val = u16::from_le_bytes([r[2 + i * 2], r[3 + i * 2]]);
                if val == VIALRGB_EFFECT_SKIP {
                    done = true;
                    break;
                }
                supported_effects.push(val);
                max_effect = val;
            }
            if done {
                break;
            }
        }

        let num_resp = Self::send_cmd(&*dev, VIAL_CMD_LIGHTING_GET_VALUE, VIALRGB_GET_NUMBER_LEDS, &[])?;
        let number_leds = u16::from_le_bytes([num_resp[2], num_resp[3]]);

        let mut led_infos = Vec::with_capacity(number_leds as usize);
        let mut keycodes = Vec::with_capacity(number_leds as usize);
        for idx in 0..number_leds {
            let r = Self::send_cmd(&*dev, VIAL_CMD_LIGHTING_GET_VALUE, VIALRGB_GET_LED_INFO, &idx.to_le_bytes())?;
            let row = r[5];
            let col = r[6];
            led_infos.push((row, col));
            let kc_resp = Self::send_cmd(&*dev, VIAL_CMD_DYNAMIC_KEYMAP_GET_KEYCODE, 0, &[row, col])?;
            let kc = u16::from_le_bytes([kc_resp[5], kc_resp[6]]);
            keycodes.push(kc);
        }

        let mut modes = Vec::new();
        for &effect_idx in &supported_effects {
            if let Some(&(val, mname, has_speed)) = VIALRGB_MODES.get(effect_idx as usize) {
                let mut m = Mode {
                    name: mname.into(),
                    value: val as i32,
                    ..Default::default()
                };
                if val == VIALRGB_EFFECT_DIRECT {
                    m.flags = ModeFlags::HAS_PER_LED_COLOR;
                    m.color_mode = ModeColorMode::PerLed;
                } else if val >= VIALRGB_EFFECT_SOLID_COLOR {
                    m.flags = ModeFlags::HAS_MODE_SPECIFIC_COLOR;
                    m.color_mode = ModeColorMode::ModeSpecific;
                    m.colors_min = 1;
                    m.colors_max = 1;
                    m.colors = vec![RgbColor::BLACK];
                }
                if has_speed {
                    m.flags |= ModeFlags::HAS_SPEED;
                    m.speed_min = 0;
                    m.speed_max = 255;
                    m.speed = 128;
                }
                modes.push(m);
            }
        }
        if modes.is_empty() {
            modes.push(Mode {
                name: "Direct".into(),
                value: VIALRGB_EFFECT_DIRECT as i32,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
        }

        let cur_resp = Self::send_cmd(&*dev, VIAL_CMD_LIGHTING_GET_VALUE, VIALRGB_GET_MODE, &[])?;
        let cur_mode = u16::from_le_bytes([cur_resp[2], cur_resp[3]]) as usize;
        let cur_speed = cur_resp[4];
        let cur_hue = cur_resp[5];
        let cur_sat = cur_resp[6];
        let cur_val = cur_resp[7];

        let active_mode = cur_mode.min(modes.len().saturating_sub(1));
        if let Some(m) = modes.get_mut(active_mode) {
            if m.flags.contains(ModeFlags::HAS_SPEED) {
                m.speed = cur_speed as u32;
            }
            if m.color_mode == ModeColorMode::ModeSpecific && !m.colors.is_empty() {
                m.colors[0] = hsv2rgb(Hsv {
                    hue: ((cur_hue as f32) * (360.0 / 256.0)) as u32,
                    saturation: cur_sat,
                    value: cur_val,
                });
            }
        }

        let mut max_row = 0u8;
        let mut max_col = 0u8;
        for &(r, c) in &led_infos {
            if r != 0xFF && c != 0xFF {
                max_row = max_row.max(r);
                max_col = max_col.max(c);
            }
        }
        let height = max_row as usize + 1;
        let width = max_col as usize + 1;
        let mut map = vec![u32::MAX; height * width];
        for (i, &(r, c)) in led_infos.iter().enumerate() {
            if r != 0xFF && c != 0xFF {
                map[width * (r as usize) + (c as usize)] = i as u32;
            }
        }

        let leds: Vec<Led> = keycodes
            .iter()
            .enumerate()
            .map(|(i, &kc)| Led {
                name: qmk_keycode_name(kc).to_string(),
                value: i as u32,
            })
            .collect();

        let version = format!(
            "VIA: {}\r\nVial: {}\r\nVialRGB: {}\r\nUID: {:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            via_proto, vial_proto, vialrgb_proto,
            uid[0], uid[1], uid[2], uid[3], uid[4], uid[5], uid[6], uid[7]
        );

        let mut state = ControllerState {
            name,
            vendor,
            description: "QMK VialRGB Device".into(),
            version,
            serial,
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "Keyboard".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: number_leds as u32,
                leds_min: number_leds as u32,
                leds_max: number_leds as u32,
                matrix_map: Some(MatrixMap {
                    height: height as u32,
                    width: width as u32,
                    map,
                }),
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: vec![RgbColor::BLACK; number_leds as usize],
            ..Default::default()
        };
        state.setup_colors();

        Ok(Self { dev, state })
    }
}

impl RgbController for QmkVialRgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let total = self.state.colors.len();
        let mut start = 0usize;
        while start < total {
            let count = (total - start).min(9);
            let mut data = [0u8; 30];
            let [lo, hi] = (start as u16).to_le_bytes();
            data[0] = lo;
            data[1] = hi;
            data[2] = count as u8;
            for i in 0..count {
                let hsv = rgb2hsv(self.state.colors[start + i]);
                data[3 + i * 3] = ((hsv.hue as f32) * (256.0 / 360.0)) as u8;
                data[4 + i * 3] = hsv.saturation;
                data[5 + i * 3] = hsv.value;
            }
            let _ = Self::send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, VIALRGB_DIRECT_FASTSET, &data)?;
            start += count;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let (hue, sat, val) = if mode.color_mode == ModeColorMode::ModeSpecific {
            let hsv = rgb2hsv(mode.colors.first().copied().unwrap_or(RgbColor::BLACK));
            (((hsv.hue as f32) * (256.0 / 360.0)) as u8, hsv.saturation, hsv.value)
        } else {
            (0, 0, 0)
        };
        let [mlo, mhi] = (mode.value as u16).to_le_bytes();
        let data = [mlo, mhi, mode.speed as u8, hue, sat, val];
        let _ = Self::send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, VIALRGB_SET_MODE, &data)?;
        Ok(())
    }
}

pub fn detect_qmk_vialrgb(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut allowed: Vec<(String, u16, u16)> = vec![
        ("Raspberry Pi 500+".into(), RASPBERRY_PI_VID, RASPBERRY_PI_500_PLUS_PID),
        ("YMDK 84".into(), YMDK_84_VID, YMDK_84_PID),
    ];
    allowed.extend(parse_qmk_settings_devices(settings, "QMKVialRGBDevices"));

    let mut seen = HashSet::new();
    for info in devices {
        if info.usage_page != QMK_USAGE_PAGE || info.usage != QMK_USAGE {
            continue;
        }
        let Some((cfg_name, _, _)) = allowed
            .iter()
            .find(|&&(_, vid, pid)| vid == info.vendor_id && pid == info.product_id)
        else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => {
                let name = if info.product_string.is_empty() {
                    cfg_name.clone()
                } else {
                    info.product_string.clone()
                };
                match QmkVialRgbController::open(
                    Box::new(dev),
                    name,
                    info.manufacturer.clone(),
                    info.serial_number.clone(),
                    format!("HID: {}", info.path_str),
                ) {
                    Ok(c) => found.push(Box::new(c)),
                    Err(e) => debug!("QMK VialRGB skipped {}: {e}", info.path_str),
                }
            }
            Err(e) => debug!("QMK VialRGB open failed: {e}"),
        }
    }
    found
}

/* ========================================================================= *\
| 3. QMK Keychron Protocol                                                  |
\* ========================================================================= */

const KEYCHRON_QHE_PACKET_SIZE: usize = 32;
const KEYCHRON_QHE_HID_READ_TIMEOUT: i32 = 1000;

const KC_GET_PROTOCOL_VERSION: u8 = 0xA0;
const KC_GET_FIRMWARE_VERSION: u8 = 0xA1;
const KC_GET_SUPPORT_FEATURE: u8 = 0xA2;
const KC_KEYCHRON_RGB: u8 = 0xA8;
const KC_WIRELESS_DEVICE_INFO: u8 = 0xB2;
const KC_WIRELESS_FIRMWARE_VERSION: u8 = 0xB3;

const KEYCHRON_RGB_PROTOCOL_VER: u8 = 0x01;
const KEYCHRON_RGB_SAVE: u8 = 0x02;
const KEYCHRON_RGB_LED_COUNT: u8 = 0x05;
const KEYCHRON_RGB_LED_IDX: u8 = 0x06;
const KEYCHRON_RGB_PER_KEY_SET_TYPE: u8 = 0x08;
const KEYCHRON_RGB_PER_KEY_SET_COLOR: u8 = 0x0A;

const KC_FEATURE_KEYCHRON_RGB: u16 = 1 << 7;
const KEYCHRON_QHE_PER_KEY_RGB_EFFECT: u8 = 23;

pub struct QmkKeychronController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl QmkKeychronController {
    fn via_send_cmd(dev: &dyn HidTransport, cmd: u8, data_in: &[u8]) -> Result<Vec<u8>> {
        let mut pkt = [0u8; KEYCHRON_QHE_PACKET_SIZE + 1];
        pkt[1] = cmd;
        let n = data_in.len().min(KEYCHRON_QHE_PACKET_SIZE - 1);
        pkt[2..2 + n].copy_from_slice(&data_in[..n]);
        dev.write(&pkt)?;
        let mut resp = [0u8; KEYCHRON_QHE_PACKET_SIZE];
        let bytes = dev.read_timeout(&mut resp, KEYCHRON_QHE_HID_READ_TIMEOUT)?;
        if bytes == 0 || resp[0] != cmd {
            bail!("Keychron VIA cmd 0x{:02X} failed", cmd);
        }
        Ok(resp[1..bytes].to_vec())
    }

    fn via_send_cmd_sub(dev: &dyn HidTransport, cmd: u8, subcmd: u8, data_in: &[u8]) -> Result<Vec<u8>> {
        let mut pkt = [0u8; KEYCHRON_QHE_PACKET_SIZE + 1];
        pkt[1] = cmd;
        pkt[2] = subcmd;
        let n = data_in.len().min(KEYCHRON_QHE_PACKET_SIZE - 2);
        pkt[3..3 + n].copy_from_slice(&data_in[..n]);
        dev.write(&pkt)?;
        let mut resp = [0u8; KEYCHRON_QHE_PACKET_SIZE];
        let bytes = dev.read_timeout(&mut resp, KEYCHRON_QHE_HID_READ_TIMEOUT)?;
        if bytes < 2 || resp[0] != cmd || resp[1] != subcmd {
            bail!("Keychron VIA subcmd 0x{:02X}:0x{:02X} failed", cmd, subcmd);
        }
        Ok(resp[2..bytes].to_vec())
    }

    pub fn open(
        dev: Box<dyn HidTransport>,
        product_id: u16,
        name: String,
        vendor: String,
        serial: String,
        location: String,
    ) -> Result<Self> {
        let mut dev_pid = product_id;
        let mut wireless_vid = 0u16;
        let mut wireless_pid = 0u16;
        if let Ok(r) = Self::via_send_cmd(&*dev, KC_WIRELESS_DEVICE_INFO, &[])
            && r.len() >= 5
            && r[0] == 0x01
        {
            wireless_vid = u16::from_le_bytes([r[1], r[2]]);
            wireless_pid = u16::from_le_bytes([r[3], r[4]]);
            if wireless_vid != 0 && wireless_pid != 0 {
                dev_pid = wireless_pid;
            }
        }

        let via_proto = Self::via_send_cmd(&*dev, VIAL_CMD_GET_PROTOCOL_VERSION, &[])
            .ok()
            .and_then(|r| if r.len() >= 2 { Some(u16::from_be_bytes([r[0], r[1]])) } else { None })
            .unwrap_or(0);

        let kc_proto = Self::via_send_cmd(&*dev, KC_GET_PROTOCOL_VERSION, &[])
            .ok()
            .and_then(|r| r.first().copied())
            .unwrap_or(0);

        let initial_fw = Self::via_send_cmd(&*dev, KC_GET_FIRMWARE_VERSION, &[])
            .ok()
            .map(|r| read_cstr(&r).0)
            .unwrap_or_default();

        let (dongle_fw, kb_fw) = if wireless_vid != 0 && wireless_pid != 0 {
            let wfw = Self::via_send_cmd(&*dev, KC_WIRELESS_FIRMWARE_VERSION, &[])
                .ok()
                .map(|r| read_cstr(&r).0)
                .unwrap_or_default();
            (initial_fw, wfw)
        } else {
            (String::new(), initial_fw)
        };

        let supported_features = Self::via_send_cmd(&*dev, KC_GET_SUPPORT_FEATURE, &[])
            .ok()
            .and_then(|r| {
                if r.len() >= 3 && r[0] == 0 {
                    Some(u16::from_le_bytes([r[1], r[2]]))
                } else if r.len() >= 2 {
                    Some(u16::from_le_bytes([r[0], r[1]]))
                } else {
                    None
                }
            })
            .unwrap_or(0);

        let kc_rgb_proto = Self::via_send_cmd_sub(&*dev, KC_KEYCHRON_RGB, KEYCHRON_RGB_PROTOCOL_VER, &[])
            .ok()
            .and_then(|r| if r.len() >= 2 { Some(u16::from_be_bytes([r[0], r[1]])) } else { None })
            .unwrap_or(0);

        if (supported_features & KC_FEATURE_KEYCHRON_RGB) == 0 && kc_rgb_proto == 0 {
            bail!("Keychron QMK RGB protocol not supported");
        }

        let number_leds = Self::via_send_cmd_sub(&*dev, KC_KEYCHRON_RGB, KEYCHRON_RGB_LED_COUNT, &[])
            .ok()
            .and_then(|r| if r.len() >= 2 { Some(u16::from_be_bytes([r[0], r[1]])) } else { None })
            .unwrap_or(0) as usize;

        let mut led_coords: Vec<Option<(u8, u8)>> = vec![None; number_leds];
        for row in 0..32u8 {
            if let Ok(r) = Self::via_send_cmd_sub(&*dev, KC_KEYCHRON_RGB, KEYCHRON_RGB_LED_IDX, &[row, 0xFF, 0xFF, 0xFF]) {
                for (col, &idx) in r.iter().skip(1).enumerate() {
                    if idx != 0xFF && (idx as usize) < number_leds && led_coords[idx as usize].is_none() {
                        led_coords[idx as usize] = Some((row, col as u8));
                    }
                }
            }
        }

        let mut keycodes = vec![0u16; number_leds];
        for (idx, coord) in led_coords.iter().enumerate() {
            if let Some((row, col)) = *coord
                && let Ok(r) = Self::via_send_cmd(&*dev, VIAL_CMD_DYNAMIC_KEYMAP_GET_KEYCODE, &[0, row, col])
                && r.len() >= 5
            {
                keycodes[idx] = u16::from_be_bytes([r[3], r[4]]);
            }
        }

        if let Some(patch) = find_keychron_patch(dev_pid) {
            let raw_coords = led_coords.clone();
            for entry in patch {
                for (led_idx, raw) in raw_coords.iter().enumerate() {
                    if let Some((sr, sc)) = *raw
                        && sr == entry.source_row
                        && sc == entry.source_col
                    {
                        led_coords[led_idx] = Some((entry.row, entry.col));
                        break;
                    }
                }
            }
        }

        let mut max_row = 0u8;
        let mut max_col = 0u8;
        for coord in &led_coords {
            if let Some((r, c)) = *coord {
                max_row = max_row.max(r);
                max_col = max_col.max(c);
            }
        }
        let height = max_row as usize + 1;
        let width = max_col as usize + 1;
        let mut map = vec![u32::MAX; height * width];
        for (idx, coord) in led_coords.iter().enumerate() {
            if let Some((r, c)) = *coord {
                map[width * (r as usize) + (c as usize)] = idx as u32;
            }
        }

        let leds: Vec<Led> = keycodes
            .iter()
            .enumerate()
            .map(|(i, &kc)| Led {
                name: qmk_keycode_name(kc).to_string(),
                value: i as u32,
            })
            .collect();

        let kc_effects: &[(&str, i32, ModeFlags)] = &[
            ("Direct", 0xFFFF, ModeFlags::HAS_PER_LED_COLOR),
            ("Solid Color", 1, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::MANUAL_SAVE),
            ("Breathing", 2, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
            ("Band Spiral", 3, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
            ("Cycle All", 4, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Cycle Left Right", 5, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Cycle Up Down", 6, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Rainbow Moving Chevron", 7, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Cycle Out In", 8, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Cycle Out In Dual", 9, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Cycle Pinwheel", 10, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Cycle Spiral", 11, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Dual Beacon", 12, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Rainbow Beacon", 13, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Jellybean Raindrops", 14, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Pixel Rain", 15, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Typing Heatmap", 16, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Digital Rain", 17, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
            ("Solid Reactive Simple", 18, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
            ("Solid Reactive Multiwide", 19, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
            ("Solid Reactive Multinexus", 20, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
            ("Splash", 21, ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE),
            ("Solid Splash", 22, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE),
        ];

        let modes = kc_effects
            .iter()
            .map(|&(mname, val, flags)| {
                let mut m = Mode {
                    name: mname.into(),
                    value: val,
                    flags,
                    ..Default::default()
                };
                if flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                    m.color_mode = ModeColorMode::ModeSpecific;
                    m.colors_min = 1;
                    m.colors_max = 1;
                    m.colors = vec![RgbColor::BLACK];
                } else if flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
                    m.color_mode = ModeColorMode::PerLed;
                } else if flags.contains(ModeFlags::HAS_RANDOM_COLOR) {
                    m.color_mode = ModeColorMode::Random;
                }
                if flags.contains(ModeFlags::HAS_SPEED) {
                    m.speed_min = 0;
                    m.speed_max = 255;
                    m.speed = 127;
                }
                if flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                    m.brightness_min = 0;
                    m.brightness_max = 255;
                    m.brightness = 255;
                }
                m
            })
            .collect();

        let version = if dongle_fw.is_empty() {
            format!("VIA: {}\r\nKeychron: {}\r\nKeychron RGB: {}\r\nKeychron FW: {}", via_proto, kc_proto, kc_rgb_proto, kb_fw)
        } else {
            format!(
                "VIA: {}\r\nKeychron: {}\r\nKeychron RGB: {}\r\nDongle FW: {}\r\nKeyboard FW: {}",
                via_proto, kc_proto, kc_rgb_proto, dongle_fw, kb_fw
            )
        };

        let mut state = ControllerState {
            name: if name.is_empty() { "Keychron Keyboard".into() } else { name },
            vendor: if vendor.is_empty() { "Keychron".into() } else { vendor },
            description: "QMK Keychron Device".into(),
            version,
            serial,
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Keyboard".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: number_leds as u32,
                leds_min: number_leds as u32,
                leds_max: number_leds as u32,
                matrix_map: Some(MatrixMap {
                    height: height as u32,
                    width: width as u32,
                    map,
                }),
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: vec![RgbColor::BLACK; number_leds],
            ..Default::default()
        };
        state.setup_colors();

        Ok(Self { dev, state })
    }
}

impl RgbController for QmkKeychronController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let total = self.state.colors.len();
        let mut start = 0usize;
        while start < total {
            let count = (total - start).min(9);
            let mut args = [0u8; KEYCHRON_QHE_PACKET_SIZE - 2];
            args[0] = start as u8;
            args[1] = count as u8;
            for i in 0..count {
                let hsv = rgb2hsv(self.state.colors[start + i]);
                args[2 + i * 3] = ((hsv.hue as f32) * (256.0 / 360.0)) as u8;
                args[3 + i * 3] = hsv.saturation;
                args[4 + i * 3] = hsv.value;
            }
            let _ = Self::via_send_cmd_sub(&*self.dev, KC_KEYCHRON_RGB, KEYCHRON_RGB_PER_KEY_SET_COLOR, &args);
            start += count;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == 0xFFFF {
            let _ = Self::via_send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, &[0x03, 0x02, KEYCHRON_QHE_PER_KEY_RGB_EFFECT]);
            let _ = Self::via_send_cmd_sub(&*self.dev, KC_KEYCHRON_RGB, KEYCHRON_RGB_PER_KEY_SET_TYPE, &[0]);
        } else {
            let (hue, sat, val) = if mode.color_mode == ModeColorMode::ModeSpecific {
                let hsv = rgb2hsv(mode.colors.first().copied().unwrap_or(RgbColor::BLACK));
                (((hsv.hue as f32) * (256.0 / 360.0)) as u8, hsv.saturation, hsv.value)
            } else {
                (0, 255, mode.brightness as u8)
            };
            let _ = Self::via_send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, &[0x03, 0x02, mode.value as u8]);
            let _ = Self::via_send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, &[0x03, 0x04, hue, sat]);
            let _ = Self::via_send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, &[0x03, 0x01, val]);
            let _ = Self::via_send_cmd(&*self.dev, VIAL_CMD_LIGHTING_SET_VALUE, &[0x03, 0x03, mode.speed as u8]);
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let _ = Self::via_send_cmd_sub(&*self.dev, KC_KEYCHRON_RGB, KEYCHRON_RGB_SAVE, &[]);
        Ok(())
    }
}

pub fn detect_qmk_keychron(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = HashSet::new();
    for info in devices {
        if info.vendor_id != KEYCHRON_QMK_VID
            || info.usage_page != QMK_USAGE_PAGE
            || info.usage != QMK_USAGE
        {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        for attempt in 0..2 {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(100));
            }
            let Ok(dev) = NativeHidDevice::open_path(api, &info.path) else {
                continue;
            };
            if let Ok(c) = QmkKeychronController::open(
                Box::new(dev),
                info.product_id,
                info.product_string.clone(),
                info.manufacturer.clone(),
                info.serial_number.clone(),
                format!("HID: {}", info.path_str),
            ) {
                found.push(Box::new(c));
                break;
            }
        }
    }
    found
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector_with_settings(
        "QMK OpenRGB Devices",
        Box::new(detect_qmk_openrgb),
    );
    rm.register_hid_detector_with_settings(
        "QMK VialRGB Devices",
        Box::new(detect_qmk_vialrgb),
    );
    rm.register_hid_detector(
        "Keychron RGB QMK/ZMK Keyboard",
        Box::new(detect_qmk_keychron),
    );

    rm.register_usb_hid_vid_pids(
        "QMK VialRGB Devices",
        &[
            (RASPBERRY_PI_VID, RASPBERRY_PI_500_PLUS_PID),
            (YMDK_84_VID, YMDK_84_PID),
        ],
    );
    rm.register_usb_hid_udev_ids(
        "Keychron RGB QMK/ZMK Keyboard",
        &[(Some(KEYCHRON_QMK_VID), None)],
    );

    let settings = rm.settings.read();
    let openrgb_devs = parse_qmk_settings_devices(&settings, "QMKOpenRGBDevices");
    if !openrgb_devs.is_empty() {
        let ids: Vec<(u16, u16)> = openrgb_devs.iter().map(|&(_, v, p)| (v, p)).collect();
        rm.register_usb_hid_vid_pids("QMK OpenRGB Devices", &ids);
    }
    let vial_devs = parse_qmk_settings_devices(&settings, "QMKVialRGBDevices");
    if !vial_devs.is_empty() {
        let ids: Vec<(u16, u16)> = vial_devs.iter().map(|&(_, v, p)| (v, p)).collect();
        rm.register_usb_hid_vid_pids("QMK VialRGB Devices", &ids);
    }
}
