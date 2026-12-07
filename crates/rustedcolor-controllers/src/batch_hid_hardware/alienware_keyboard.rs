use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const ALIENWARE_KB_VID: u16 = 0x04F2;
const AW410K_PID: u16 = 0x1968;
const AW510K_PID: u16 = 0x1830;

const MODE_STATIC: i32 = 0x01;
const MODE_PULSE: i32 = 0x02;
const MODE_MORPH: i32 = 0x04;
const MODE_BREATHING: i32 = 0x08;
const MODE_SINGLE_WAVE: i32 = 0x09;
const MODE_RAINBOW_WAVE: i32 = 0x0A;
const MODE_DIRECT: i32 = 0xFF;
const MODE_OFF: i32 = 0x00;

const BRIGHTNESS_MAX: u32 = 0x64;
const BRIGHTNESS_MIN: u32 = 0x00;
const SPEED_MAX: u32 = 0x01;
const SPEED_MIN: u32 = 0x64;
const SPEED_DEFAULT: u32 = 0x32;

const AW_NA: u32 = u32::MAX;

#[rustfmt::skip]
const AW410K_MATRIX: [u32; 6 * 24] = [
    0x00, AW_NA, 0x01, 0x02, 0x03, 0x04, AW_NA, 0x05, 0x06, 0x07, 0x08, AW_NA, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, AW_NA, 0x1D, AW_NA, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, AW_NA,
    0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, AW_NA, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, AW_NA,
    0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, AW_NA, AW_NA, 0x47, AW_NA, AW_NA, AW_NA, AW_NA, 0x48, 0x49, 0x4A, AW_NA, AW_NA,
    0x4B, AW_NA, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, AW_NA, AW_NA, 0x56, AW_NA, AW_NA, 0x57, AW_NA, 0x58, 0x59, 0x5A, 0x5B, AW_NA,
    0x5C, 0x5D, 0x5E, AW_NA, AW_NA, AW_NA, 0x5F, AW_NA, AW_NA, AW_NA, AW_NA, 0x60, 0x61, 0x62, 0x63, AW_NA, 0x64, 0x65, 0x66, 0x67, AW_NA, 0x68, AW_NA, AW_NA,
];

#[rustfmt::skip]
const AW510K_MATRIX: [u32; 7 * 24] = [
    AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA, 105,
    0x00, AW_NA, 0x01, 0x02, 0x03, 0x04, AW_NA, 0x05, 0x06, 0x07, 0x08, AW_NA, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, AW_NA, AW_NA, AW_NA, AW_NA, AW_NA,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, AW_NA, 0x1D, AW_NA, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, AW_NA,
    0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, AW_NA, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, AW_NA,
    0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, AW_NA, AW_NA, 0x47, AW_NA, AW_NA, AW_NA, AW_NA, 0x48, 0x49, 0x4A, AW_NA, AW_NA,
    0x4B, AW_NA, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, AW_NA, AW_NA, 0x56, AW_NA, AW_NA, 0x57, AW_NA, 0x58, 0x59, 0x5A, 0x5B, AW_NA,
    0x5C, 0x5D, 0x5E, AW_NA, AW_NA, AW_NA, 0x5F, AW_NA, AW_NA, AW_NA, AW_NA, 0x60, 0x61, 0x62, 0x63, AW_NA, 0x64, 0x65, 0x66, 0x67, AW_NA, 0x68, AW_NA, AW_NA,
];

const AW_BASE_KEY_NAMES: [&str; 105] = [
    "Key: Escape", "Key: F1", "Key: F2", "Key: F3", "Key: F4", "Key: F5", "Key: F6", "Key: F7",
    "Key: F8", "Key: F9", "Key: F10", "Key: F11", "Key: F12", "Key: Print Screen", "Key: Scroll Lock", "Key: Pause/Break",
    "Key: `", "Key: 1", "Key: 2", "Key: 3", "Key: 4", "Key: 5", "Key: 6", "Key: 7",
    "Key: 8", "Key: 9", "Key: 0", "Key: -", "Key: =", "Key: Backspace", "Key: Insert", "Key: Home",
    "Key: Page Up", "Key: Num Lock", "Key: Number Pad /", "Key: Number Pad *", "Key: Number Pad -",
    "Key: Tab", "Key: Q", "Key: W", "Key: E", "Key: R", "Key: T", "Key: Y", "Key: U",
    "Key: I", "Key: O", "Key: P", "Key: [", "Key: ]", "Key: \\ (ANSI)", "Key: Delete", "Key: End",
    "Key: Page Down", "Key: Number Pad 7", "Key: Number Pad 8", "Key: Number Pad 9", "Key: Number Pad +",
    "Key: Caps Lock", "Key: A", "Key: S", "Key: D", "Key: F", "Key: G", "Key: H", "Key: J",
    "Key: K", "Key: L", "Key: ;", "Key: '", "Key: Enter", "Key: Number Pad 4", "Key: Number Pad 5", "Key: Number Pad 6",
    "Key: Left Shift", "Key: Z", "Key: X", "Key: C", "Key: V", "Key: B", "Key: N", "Key: M",
    "Key: ,", "Key: .", "Key: /", "Key: Right Shift", "Key: Up Arrow", "Key: Number Pad 1", "Key: Number Pad 2",
    "Key: Number Pad 3", "Key: Number Pad Enter",
    "Key: Left Control", "Key: Left Windows", "Key: Left Alt", "Key: Space", "Key: Right Alt", "Key: Right Fn",
    "Key: Menu", "Key: Right Control", "Key: Left Arrow", "Key: Down Arrow", "Key: Right Arrow",
    "Key: Number Pad 0", "Key: Number Pad .",
    "Logo",
];

// Hardware matrix coordinates per LED index from upstream AW410K / AW510K
#[rustfmt::skip]
const AW_KEY_IDS: [u8; 105] = [
    0x00, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10,
    0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x20, 0x21, 0x22,
    0x23, 0x24, 0x25, 0x26, 0x27,
    0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
    0x38, 0x39, 0x3A, 0x3B, 0x3C,
    0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D,
    0x4E, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E,
    0x5F,
    0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C,
    0x6D,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlienwareKbModel {
    Aw410k,
    Aw510k,
}

pub struct AlienwareKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AlienwareKeyboardController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, model: AlienwareKbModel) -> Self {
        let name = match model {
            AlienwareKbModel::Aw410k => "Alienware AW410K",
            AlienwareKbModel::Aw510k => "Alienware AW510K",
        };
        let mut state = new_state(
            name.to_string(),
            "Alienware".to_string(),
            DeviceType::Keyboard,
        );
        state.description = format!("{name} Device");
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Pulse".to_string(),
                value: MODE_PULSE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Morph".to_string(),
                value: MODE_MORPH,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Single Wave".to_string(),
                value: MODE_SINGLE_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: MODE_RAINBOW_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                direction: ModeDirection::Right,
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let (height, key_count, matrix) = match model {
            AlienwareKbModel::Aw410k => (6u32, 104usize, AW410K_MATRIX.to_vec()),
            AlienwareKbModel::Aw510k => (7u32, 105usize, AW510K_MATRIX.to_vec()),
        };

        for idx in 0..key_count {
            state.leds.push(Led {
                name: AW_BASE_KEY_NAMES[idx].to_string(),
                value: AW_KEY_IDS[idx] as u32,
            });
        }

        state.zones.push(Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: key_count as u32,
            leds_max: key_count as u32,
            leds_count: key_count as u32,
            matrix_map: Some(MatrixMap {
                width: 24,
                height,
                map: matrix,
            }),
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn send_feature(&self, payload: &[u8]) {
        let mut buf = [0u8; 65];
        let n = payload.len().min(65);
        buf[..n].copy_from_slice(&payload[..n]);
        let _ = self.dev.send_feature_report(&buf);
    }

    fn send_commit(&self) {
        let mut buf = [0u8; 65];
        buf[0x00] = 0x00;
        buf[0x01] = 0x05;
        buf[0x02] = 0x01;
        buf[0x0A] = 0x10;
        buf[0x0B] = 0x0A;
        buf[0x0C] = 0x01;
        buf[0x0D] = 0x02;
        buf[0x0E] = 0x01;
        let _ = self.dev.write(&buf);
    }

    fn send_direct_leds(&self) {
        let key_ids: Vec<u8> = self.state.leds.iter().map(|l| l.value as u8).collect();
        let colors = &self.state.colors;

        self.send_feature(&[0x00, 0x0E, key_ids.len() as u8, 0x00, 0x01]);

        for (chunk_idx, chunk) in key_ids.chunks(4).enumerate() {
            let mut buf = [0u8; 65];
            buf[0x00] = 0x00;
            buf[0x01] = 0x0E;
            buf[0x02] = 0x01;
            buf[0x03] = 0x00;
            buf[0x04] = (chunk_idx + 1) as u8;
            for i in 0..4 {
                let (kid, c) = if i < chunk.len() {
                    (chunk[i], colors[chunk_idx * 4 + i])
                } else {
                    (0x00, RgbColor::default())
                };
                let base = 5 + i * 15;
                buf[base] = kid;
                buf[base + 1] = 0x81;
                buf[base + 2] = 0x00;
                buf[base + 3] = 0xA5;
                buf[base + 5] = 0x0A;
                buf[base + 6] = c.r();
                buf[base + 7] = c.g();
                buf[base + 8] = c.b();
                buf[base + 13] = 0x01;
            }
            let _ = self.dev.write(&buf);
        }
        self.send_commit();
    }

    fn send_mode_packets(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        if mode.value == MODE_DIRECT {
            return;
        }
        let mut buf = [0u8; 65];
        buf[0x00] = 0x00;
        buf[0x01] = 0x05;
        buf[0x02] = 0x01;
        buf[0x03] = mode.value as u8;
        if let Some(&c0) = mode.colors.first() {
            buf[0x04] = c0.r();
            buf[0x05] = c0.g();
            buf[0x06] = c0.b();
        }
        if mode.value == MODE_MORPH {
            if let Some(&c1) = mode.colors.get(1) {
                buf[0x07] = c1.r();
                buf[0x08] = c1.g();
                buf[0x09] = c1.b();
            }
            buf[0x0E] = 0x02;
        } else {
            buf[0x0E] = if mode.color_mode == ModeColorMode::Random {
                0x03
            } else {
                0x01
            };
            buf[0x0F] = match mode.direction {
                ModeDirection::Left => 0x01,
                ModeDirection::Right => 0x02,
                ModeDirection::Up => 0x03,
                ModeDirection::Down => 0x04,
                _ => 0x00,
            };
        }
        buf[0x0A] = mode.speed as u8;
        buf[0x0B] = 0x0A;
        buf[0x0D] = 0x01;
        let _ = self.dev.write(&buf);
        self.send_commit();
    }
}

impl RgbController for AlienwareKeyboardController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_direct_leds();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.send_direct_leds();
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.send_direct_leds();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_mode_packets();
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Alienware AW410K",
        HardwareHidMatch::new(
            Some(ALIENWARE_KB_VID),
            Some(AW410K_PID),
            Some(2),
            Some(0xFF00),
            Some(1),
        ),
        |dev, info| {
            Some(Box::new(AlienwareKeyboardController::open(
                dev,
                info,
                AlienwareKbModel::Aw410k,
            )))
        },
    );
    register_hid_entry(
        rm,
        "Alienware AW510K",
        HardwareHidMatch::new(
            Some(ALIENWARE_KB_VID),
            Some(AW510K_PID),
            Some(2),
            Some(0xFF00),
            Some(1),
        ),
        |dev, info| {
            Some(Box::new(AlienwareKeyboardController::open(
                dev,
                info,
                AlienwareKbModel::Aw510k,
            )))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn aw410k_and_aw510k_layouts_and_direct_write() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: ALIENWARE_KB_VID,
            product_id: AW510K_PID,
            serial_number: String::new(),
            manufacturer: "Alienware".to_string(),
            product_string: "AW510K".to_string(),
            interface_number: 2,
            usage_page: 0xFF00,
            usage: 1,
        };

        let mut kb = AlienwareKeyboardController::open(
            Box::new(mock.clone()),
            &info,
            AlienwareKbModel::Aw510k,
        );
        assert_eq!(kb.state().leds.len(), 105);
        assert_eq!(
            kb.state().zones[0].matrix_map.as_ref().unwrap().height,
            7
        );

        kb.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
        kb.device_update_leds().unwrap();

        let writes = mock.writes();
        // ceil(105 / 4) = 27 direct chunks + 1 commit write (0x05)
        assert_eq!(writes.len(), 28);
        assert_eq!(&writes[0][1..14], &[0x0E, 0x01, 0x00, 0x01, 0x00, 0x81, 0x00, 0xA5, 0x00, 0x0A, 10, 20, 30]);
        assert_eq!(writes[0][0x12], 0x01);
        assert_eq!(&writes[27][1..3], &[0x05, 0x01]);
        assert_eq!(&writes[27][0x0A..=0x0E], &[0x10, 0x0A, 0x01, 0x02, 0x01]);
        let feat = mock.feature_reports_sent();
        assert_eq!(feat.len(), 1);
        assert_eq!(&feat[0][0..5], &[0x00, 0x0E, 105, 0x00, 0x01]);

        mock.clear();
        kb.state_mut().active_mode = 1; // Static
        kb.state_mut().modes[1].colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        kb.device_update_mode().unwrap();
        let mw = mock.writes();
        assert_eq!(mw.len(), 2);
        assert_eq!(&mw[0][1..7], &[0x05, 0x01, MODE_STATIC as u8, 0xAA, 0xBB, 0xCC]);
        assert_eq!(&mw[1][1..3], &[0x05, 0x01]);

        let kb410 = AlienwareKeyboardController::open(
            Box::new(MockHidTransport::new()),
            &info,
            AlienwareKbModel::Aw410k,
        );
        assert_eq!(kb410.state().leds.len(), 104);
        assert_eq!(
            kb410.state().zones[0].matrix_map.as_ref().unwrap().height,
            6
        );
    }
}
