use std::collections::HashMap;

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, HidMatch};
use crate::batch_hid_keyboards::keyboard_layout::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardLed, KeyboardMapFillType, KeyboardOpcode,
    KeyboardSize, LayoutValues,
};

const SKYLOONG_KEYBOARD_VID: u16 = 0x1EA7;
const SKYLOONG_GK104_PRO_PID: u16 = 0x0907;
const SKYLOONG_GK104_PRO_I: i32 = 1;

const PACKET_SIZE: usize = 65;
const TOTAL_LED_BYTES: usize = 528;
const LED_BYTES_IN_CHUNK: usize = 56;
const SUBCOMMAND_NONE: u8 = 0x00;
const MODE_OFFLINE: u8 = 0x04;
const MODE_ONLINE: u8 = 0x05;
const LE_DEFINE_SET: u8 = 0x01;
const LE_DEFINE_SAVE: u8 = 0x02;

const CMD_MODE: u8 = 0x0B;
const CMD_PING: u8 = 0x0C;
const CMD_LE_DEFINE: u8 = 0x1A;

const BRIGHTNESS_MIN: u32 = 0;
const BRIGHTNESS_MAX: u32 = 100;

const GK104_DEFAULT_VALUES: &[u32] = &[
    0, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
    22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 36, 37, 38, 39, 40, 41, 42, 43,
    44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 58, 59, 60, 61, 62, 63, 64, 65,
    66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 84, 85, 86,
    88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 102, 104, 106, 107, 108, 109,
    110, 111, 112, 116, 120, 121, 122, 124, 125, 126, 127, 128, 130,
];

pub struct SkyloongGK104ProController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SkyloongGK104ProController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mut kb = KeyboardLayoutManager::with_values(
            KeyboardLayout::AnsiQwerty,
            KeyboardSize::Full,
            LayoutValues {
                default_values: GK104_DEFAULT_VALUES.to_vec(),
                regional_overlay: HashMap::new(),
            },
        );
        kb.change_keys(&[
            KeyboardLed::new(0, 4, 12, 0, KEY_EN_RIGHT_SHIFT, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
            KeyboardLed::new(0, 4, 14, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
            KeyboardLed::new(0, 5, 4, 114, "Key: Left Space", KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
            KeyboardLed::new(0, 5, 8, 118, "Key: Right Space", KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        ]);

        let leds_count = kb.get_key_count();
        let leds = (0..leds_count)
            .map(|i| Led {
                name: kb.get_key_name_at(i).to_string(),
                value: kb.get_key_value_at(i),
            })
            .collect();

        let zones = vec![Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: leds_count as u32,
            leds_max: leds_count as u32,
            leds_count: leds_count as u32,
            start_idx: 0,
            matrix_map: Some(kb.get_key_map(KeyboardMapFillType::Count)),
            segments: Vec::new(),
            flags: 0,
        }];

        let modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            color_mode: ModeColorMode::PerLed,
            brightness_min: BRIGHTNESS_MIN,
            brightness_max: BRIGHTNESS_MAX,
            brightness: BRIGHTNESS_MAX,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Skyloong".to_string(),
            description: "Skyloong GK104 Pro Keyboard".to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            modes,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        let ctrl = Self { dev, state };
        ctrl.send_command(CMD_PING, SUBCOMMAND_NONE);
        ctrl.send_command(CMD_MODE, MODE_ONLINE);
        ctrl.send_command(CMD_PING, SUBCOMMAND_NONE);
        ctrl
    }

    fn crc16_ccitt_false(buffer: &[u8]) -> u16 {
        let mut crc = 0xFFFFu16;
        for &byte in buffer {
            crc ^= (byte as u16) << 8;
            for _ in 0..8 {
                if (crc & 0x8000) != 0 {
                    crc = (crc << 1) ^ 0x1021;
                } else {
                    crc <<= 1;
                }
            }
        }
        crc
    }

    fn send_command(&self, command: u8, sub_command: u8) {
        let mut buf = [0u8; PACKET_SIZE];
        buf[0x01] = command;
        buf[0x02] = sub_command;
        let crc = Self::crc16_ccitt_false(&buf);
        buf[0x07] = (crc & 0xFF) as u8;
        buf[0x08] = (crc >> 8) as u8;
        let _ = self.dev.write(&buf);
    }

    fn set_le_define(&self, address: usize, le_data: &[u8]) {
        let mut buf = [0u8; PACKET_SIZE];
        buf[0x01] = CMD_LE_DEFINE;
        buf[0x02] = LE_DEFINE_SET;
        let header = (address as u32) + (((le_data.len() as u32) << 24) & 0xFF00_0000);
        buf[0x03] = (header & 0xFF) as u8;
        buf[0x04] = ((header >> 8) & 0xFF) as u8;
        buf[0x05] = ((header >> 16) & 0xFF) as u8;
        buf[0x06] = ((header >> 24) & 0xFF) as u8;
        let n = le_data.len().min(PACKET_SIZE - 9);
        buf[9..9 + n].copy_from_slice(&le_data[..n]);
        let crc = Self::crc16_ccitt_false(&buf);
        buf[0x07] = (crc & 0xFF) as u8;
        buf[0x08] = (crc >> 8) as u8;
        let _ = self.dev.write(&buf);
    }
}

impl RgbController for SkyloongGK104ProController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let brightness = self.state.modes[self.state.active_mode].brightness as u8;
        let mut le_data = [0u8; TOTAL_LED_BYTES];
        for (i, led) in self.state.leds.iter().enumerate() {
            let idx = (led.value as usize) * 4;
            if idx + 3 < TOTAL_LED_BYTES {
                let c = self.state.colors[i];
                le_data[idx] = c.r();
                le_data[idx + 1] = c.g();
                le_data[idx + 2] = c.b();
                le_data[idx + 3] = brightness;
            }
        }
        let mut n = 0usize;
        while n < TOTAL_LED_BYTES {
            let chunk = (TOTAL_LED_BYTES - n).min(LED_BYTES_IN_CHUNK);
            self.set_le_define(n, &le_data[n..n + chunk]);
            n += LED_BYTES_IN_CHUNK;
        }
        self.send_command(CMD_LE_DEFINE, LE_DEFINE_SAVE);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Drop for SkyloongGK104ProController {
    fn drop(&mut self) {
        self.send_command(CMD_MODE, MODE_OFFLINE);
    }
}

// =========================================================================
// Detectors & Registrations (1 upstream registration)
// =========================================================================

pub const SKYLOONG_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(SKYLOONG_KEYBOARD_VID), Some(SKYLOONG_GK104_PRO_PID))];

pub fn skyloong_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(SkyloongGK104ProController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Skyloong GK104 Pro",
        skyloong_detector(
            HidMatch::iface(SKYLOONG_KEYBOARD_VID, SKYLOONG_GK104_PRO_PID, SKYLOONG_GK104_PRO_I),
            "Skyloong GK104 Pro",
        ),
    );
    rm.register_usb_hid_udev_ids("SkyloongController", SKYLOONG_UDEV_IDS);
}
