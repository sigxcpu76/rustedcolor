use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use super::klm::key_names::*;

use super::common::{new_state, register_hid_entry, sleep_ms, HardwareHidMatch};

const POSEIDONZ_VID: u16 = 0x264A;
const POSEIDONZ_PID: u16 = 0x3006;

const PACKET_ID_SET_EFFECT: u8 = 0x01;
const PACKET_ID_SET_COLOR: u8 = 0x04;
const PACKET_ID_SET_DIRECT: u8 = 0x0B;

const MODE_STATIC: i32 = 0x01;
const MODE_WAVE: i32 = 0x02;
const MODE_RIPPLE: i32 = 0x03;
const MODE_REACTIVE: i32 = 0x04;

const KEY_OFFSETS: [usize; 104] = [
    0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x15,
    0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
    0x24, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31,
    0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3E, 0x3F, 0x40,
    0x41, 0x42, 0x43, 0x44, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4E, 0x4F,
    0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C,
    0x5D, 0x5E, 0x5F, 0x60, 0x61, 0x62, 0x63, 0x64, 0x66, 0x67, 0x68, 0x69, 0x6A,
    0x6C, 0x6D, 0x6F, 0x70, 0x72, 0x73, 0x75, 0x76, 0x77, 0x78, 0x7C, 0x80, 0x81,
];

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const POSEIDONZ_MATRIX: [u32; 6 * 23] = [
    0,  NA,  8, 15, 22, 29, NA, 37, 44, 51, 58, NA, 65, 73,  81, 88, 94, 100, 102, NA, NA, NA, NA,
    1,   9, 16, 23, 30, 38, 45, 52, 59, 66, 74, NA, 82, 89, 103, NA,  7,  21,  36, 50, 64, 80, 93,
    2,  NA, 10, 17, 24, 31, NA, 39, 46, 53, 60, 67, 75, 83,  90, 95, 14,  28,  43, 57, 72, 87, 86,
    3,  NA, 11, 18, 25, 32, NA, 40, 47, 54, 61, 68, 76, 84,  96, NA, NA,  NA,  NA, 35, 99, 63, NA,
    4,  NA, 26, 33, 41, 48, NA, 55, NA, 62, 69, 77, 85, 91, 101, NA, NA,  27,  NA, 42, 49, 71, 98,
    5,  12, 19, NA, NA, NA, NA, 34, NA, NA, NA, NA, 70, 78,  92, 97,  6,  13,  20, 56, NA, 79, NA,
];

const POSEIDONZ_KEYS: [&str; 104] = [
    KEY_EN_ESCAPE, KEY_EN_BACK_TICK, KEY_EN_TAB, KEY_EN_CAPS_LOCK, KEY_EN_LEFT_SHIFT, KEY_EN_LEFT_CONTROL, KEY_EN_LEFT_ARROW, KEY_EN_INSERT,
    KEY_EN_F1, KEY_EN_1, KEY_EN_Q, KEY_EN_A, KEY_EN_LEFT_WINDOWS, KEY_EN_DOWN_ARROW, KEY_EN_DELETE,
    KEY_EN_F2, KEY_EN_2, KEY_EN_W, KEY_EN_S, KEY_EN_LEFT_ALT, KEY_EN_RIGHT_ARROW, KEY_EN_HOME,
    KEY_EN_F3, KEY_EN_3, KEY_EN_E, KEY_EN_D, KEY_EN_Z, KEY_EN_UP_ARROW, KEY_EN_END,
    KEY_EN_F4, KEY_EN_4, KEY_EN_R, KEY_EN_F, KEY_EN_X, KEY_EN_SPACE, KEY_EN_NUMPAD_4, KEY_EN_PAGE_UP,
    KEY_EN_F5, KEY_EN_5, KEY_EN_T, KEY_EN_G, KEY_EN_C, KEY_EN_NUMPAD_1, KEY_EN_PAGE_DOWN,
    KEY_EN_F6, KEY_EN_6, KEY_EN_Y, KEY_EN_H, KEY_EN_V, KEY_EN_NUMPAD_2, KEY_EN_NUMPAD_LOCK,
    KEY_EN_F7, KEY_EN_7, KEY_EN_U, KEY_EN_J, KEY_EN_B, KEY_EN_NUMPAD_0, KEY_EN_NUMPAD_7,
    KEY_EN_F8, KEY_EN_8, KEY_EN_I, KEY_EN_K, KEY_EN_N, KEY_EN_NUMPAD_6, KEY_EN_NUMPAD_DIVIDE,
    KEY_EN_F9, KEY_EN_9, KEY_EN_O, KEY_EN_L, KEY_EN_M, KEY_EN_RIGHT_ALT, KEY_EN_NUMPAD_3, KEY_EN_NUMPAD_8,
    KEY_EN_F10, KEY_EN_0, KEY_EN_P, KEY_EN_SEMICOLON, KEY_EN_COMMA, KEY_EN_RIGHT_FUNCTION, KEY_EN_NUMPAD_PERIOD, KEY_EN_NUMPAD_TIMES,
    KEY_EN_F11, KEY_EN_MINUS, KEY_EN_LEFT_BRACKET, KEY_EN_QUOTE, KEY_EN_PERIOD, KEY_EN_NUMPAD_PLUS, KEY_EN_NUMPAD_9,
    KEY_EN_F12, KEY_EN_EQUALS, KEY_EN_RIGHT_BRACKET, KEY_EN_FORWARD_SLASH, KEY_EN_MENU, KEY_EN_NUMPAD_MINUS,
    KEY_EN_PRINT_SCREEN, KEY_EN_ANSI_BACK_SLASH, KEY_EN_ANSI_ENTER, KEY_EN_RIGHT_CONTROL, KEY_EN_NUMPAD_ENTER, KEY_EN_NUMPAD_5,
    KEY_EN_SCROLL_LOCK, KEY_EN_RIGHT_SHIFT, KEY_EN_PAUSE_BREAK, KEY_EN_BACKSPACE,
];

pub struct ThermaltakePoseidonZController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl ThermaltakePoseidonZController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "Thermaltake Poseidon Z RGB".to_string(),
            "Thermaltake".to_string(),
            DeviceType::Keyboard,
        );
        state.description = "Thermaltake Poseidon Z RGB Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: MODE_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 3,
                speed_max: 0,
                speed: 0,
                direction: ModeDirection::Left,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Ripple".to_string(),
                value: MODE_RIPPLE,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Reactive".to_string(),
                value: MODE_REACTIVE,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        for (i, &kname) in POSEIDONZ_KEYS.iter().enumerate() {
            state.leds.push(Led {
                name: kname.to_string(),
                value: i as u32,
            });
        }
        state.zones.push(Zone {
            name: ZONE_EN_KEYBOARD.to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 104,
            leds_max: 104,
            leds_count: 104,
            matrix_map: Some(MatrixMap {
                width: 23,
                height: 6,
                map: POSEIDONZ_MATRIX.to_vec(),
            }),
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn send_direct(&self) {
        let mut rg_buf = [0u8; 264];
        let mut b_buf = [0u8; 264];
        rg_buf[0] = 0x07;
        rg_buf[1] = PACKET_ID_SET_DIRECT;
        rg_buf[2] = 0x01;
        rg_buf[3] = 0x02;

        b_buf[0] = 0x07;
        b_buf[1] = PACKET_ID_SET_DIRECT;
        b_buf[2] = 0x01;
        b_buf[3] = 0x01;

        for (i, &off) in KEY_OFFSETS.iter().enumerate() {
            let c = self.state.colors[i];
            rg_buf[off] = c.r();
            rg_buf[off + 128] = c.g();
            b_buf[off] = c.b();
        }
        let _ = self.dev.send_feature_report(&rg_buf);
        sleep_ms(5);
        let _ = self.dev.send_feature_report(&b_buf);
    }

    fn send_static(&self) {
        for (ch_id, ch_fn) in [
            (0x01u8, rustedcolor_core::RgbColor::r as fn(rustedcolor_core::RgbColor) -> u8),
            (0x02, rustedcolor_core::RgbColor::g as fn(rustedcolor_core::RgbColor) -> u8),
            (0x03, rustedcolor_core::RgbColor::b as fn(rustedcolor_core::RgbColor) -> u8),
        ] {
            let mut buf = [0u8; 264];
            buf[0] = 0x07;
            buf[1] = PACKET_ID_SET_COLOR;
            buf[2] = 0x01;
            buf[3] = ch_id;
            for (i, &off) in KEY_OFFSETS.iter().enumerate() {
                buf[off] = ch_fn(self.state.colors[i]);
            }
            let _ = self.dev.send_feature_report(&buf);
            sleep_ms(10);
        }
    }

    fn send_control(&self, dir: u8, mode_val: u8, speed: u8) {
        let mut buf = [0u8; 264];
        buf[0] = 0x07;
        buf[1] = PACKET_ID_SET_EFFECT;
        buf[2] = 0x01;
        buf[8] = 0x01;
        buf[10] = dir;
        buf[12] = mode_val;
        buf[13] = 0x32;
        buf[16] = 0x08;
        buf[18] = speed;
        buf[19] = 0x50;
        let _ = self.dev.send_feature_report(&buf);
        sleep_ms(200);
    }
}

impl RgbController for ThermaltakePoseidonZController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.active_mode == 0 {
            self.send_direct();
        } else {
            self.send_static();
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let dir = match mode.direction {
            ModeDirection::Left => 0x04,
            ModeDirection::Right => 0x02,
            _ => 0x04,
        };
        self.send_control(dir, mode.value as u8, mode.speed as u8);
        if mode.color_mode == ModeColorMode::PerLed {
            return self.device_update_leds();
        }
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Thermaltake Poseidon Z RGB",
        HardwareHidMatch::new(
            Some(POSEIDONZ_VID),
            Some(POSEIDONZ_PID),
            Some(1),
            Some(0xFF01),
            None,
        ),
        |dev, info| Some(Box::new(ThermaltakePoseidonZController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use rustedcolor_core::RgbColor;
    use std::ffi::CString;

    #[test]
    fn poseidon_z_matrix_and_direct_264_reports() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: POSEIDONZ_VID,
            product_id: POSEIDONZ_PID,
            serial_number: String::new(),
            manufacturer: "Thermaltake".to_string(),
            product_string: "Poseidon Z".to_string(),
            interface_number: 1,
            usage_page: 0xFF01,
            usage: 1,
        };
        let mut kb = ThermaltakePoseidonZController::open(Box::new(mock.clone()), &info);
        assert_eq!(kb.state().leds.len(), 104);
        assert_eq!(kb.state().modes.len(), 5);

        kb.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        kb.device_update_leds().unwrap();

        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 2);
        assert_eq!(reps[0].len(), 264);
        assert_eq!(&reps[0][0..4], &[0x07, PACKET_ID_SET_DIRECT, 0x01, 0x02]);
        assert_eq!(reps[0][0x08], 0x11);
        assert_eq!(reps[0][0x08 + 128], 0x22);
        assert_eq!(reps[1][0x08], 0x33);
    }
}
