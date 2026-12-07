use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, HidMatch};

const CHERRY_KEYBOARD_VID: u16 = 0x046A;
const CHERRY_KEYBOARD_USAGE_PAGE: u16 = 0xFF1C;

const MX_BOARD_3_0S_FL_NBL_PID: u16 = 0x0077;
const MX_BOARD_3_0S_FL_RGB_PID: u16 = 0x0079;
const MX_BOARD_3_0S_FL_RGB_KOR_PID: u16 = 0x0083;
const MX_1_0_FL_BL_PID: u16 = 0x00AB;
const MX_BOARD_1_0_TKL_RGB_PID: u16 = 0x00AC;
const MX_BOARD_8_0_TKL_RGB_PID: u16 = 0x00B7;
const MX_BOARD_10_0_FL_RGB_PID: u16 = 0x00BB;
const G80_3000_TKL_NBL_PID: u16 = 0x00C3;
const MX_BOARD_2_0S_FL_RGB_EU_PID: u16 = 0x01A6;
const MX_BOARD_2_0S_FL_RGB_US_PID: u16 = 0x00C4;
const MX_BOARD_2_0S_FL_NBL_PID: u16 = 0x00CE;
const G80_3000_TKL_RGB_PID: u16 = 0x00C5;
const MV_BOARD_3_0FL_RGB_PID: u16 = 0x00C7;
const CCF_MX_8_0_TKL_BL_PID: u16 = 0x00C9;
const CCF_MX_1_0_TKL_BL_PID: u16 = 0x00CA;
const CCF_MX_1_0_TKL_NBL_PID: u16 = 0x00CB;
const G80_3000_TKL_NBL_KOR_PID: u16 = 0x00CD;
const MX_1_0_FL_NBL_PID: u16 = 0x00D2;
const MX_1_0_FL_RGB_PID: u16 = 0x00D3;
const G80_3000N_TKL_RGB_EU_PID: u16 = 0x00DD;
const G80_3000N_TKL_RGB_US_PID: u16 = 0x00E0;
const G80_3000N_FL_RGB_EU_PID: u16 = 0x00DE;
const G80_3000N_FL_RGB_US_PID: u16 = 0x00E1;
const MX_BOARD_10_0N_FL_RGB_EU_PID: u16 = 0x00DF;
const MX_BOARD_10_0N_FL_RGB_US_PID: u16 = 0x00E2;

const CHERRY_KB_PACKET_SIZE: usize = 64;
const CHERRY_KB_MAX_PACKET_SIZE: usize = 0x36;
const CHERRY_MATRIX_HEIGHT: usize = 6;
const CHERRY_MATRIX_WIDTH: usize = 21;
const CHERRY_MATRIX_CELL_COUNT: usize = CHERRY_MATRIX_HEIGHT * CHERRY_MATRIX_WIDTH;
const CUSTOM_COLOR_ARRAY_BYTE_COUNT: usize = CHERRY_MATRIX_CELL_COUNT * 3;
const CHERRY_NA: u32 = 0xFFFF_FFFF;

static CHERRY_MATRIX_MAP: [u32; CHERRY_MATRIX_CELL_COUNT] = [
    0,  CHERRY_NA, 12, 18,        24,        30,        36, 42,        48,        54,        60, 66, 72, 78,        84,        90,        96,        102, 108,       114, 120,
    1,  7,         13, 19,        25,        31,        37, 43,        49,        55,        61, 67, 73, 79,        85,        91,        97,        103, 109,       115, 121,
    2,  8,         14, 20,        26,        32,        38, 44,        50,        56,        62, 68, 74, 80,        86,        92,        98,        104, 110,       116, CHERRY_NA,
    3,  9,         15, 21,        27,        33,        39, 45,        51,        57,        63, 69, 75, 81,        CHERRY_NA, CHERRY_NA, CHERRY_NA, 105, 111,       117, 122,
    4,  10,        16, 22,        28,        34,        40, 46,        52,        58,        64, 70, CHERRY_NA, 82, CHERRY_NA, 94,        CHERRY_NA, 106, 112,       118, CHERRY_NA,
    5,  11,        17, CHERRY_NA, CHERRY_NA, CHERRY_NA, 41, CHERRY_NA, CHERRY_NA, CHERRY_NA, 65, 71, 77, 83,        89,        95,        101,       113, CHERRY_NA, 119, 124,
];

fn has_unofficial_mode_support(pid: u16) -> bool {
    !matches!(
        pid,
        MX_BOARD_3_0S_FL_NBL_PID
            | G80_3000_TKL_NBL_PID
            | MX_1_0_FL_NBL_PID
            | G80_3000_TKL_NBL_KOR_PID
            | CCF_MX_1_0_TKL_NBL_PID
            | CCF_MX_8_0_TKL_BL_PID
            | CCF_MX_1_0_TKL_BL_PID
            | MX_1_0_FL_BL_PID
            | MX_BOARD_3_0S_FL_RGB_PID
            | MX_BOARD_3_0S_FL_RGB_KOR_PID
            | MX_BOARD_2_0S_FL_RGB_US_PID
            | MX_BOARD_2_0S_FL_NBL_PID
            | MX_BOARD_2_0S_FL_RGB_EU_PID
            | MV_BOARD_3_0FL_RGB_PID
    )
}

pub struct CherryKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CherryKeyboardController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let mk_spd = |name: &str, value: i32, has_col: bool, has_rand: bool| -> Mode {
            let mut flags = ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE;
            if has_col {
                flags |= ModeFlags::HAS_MODE_SPECIFIC_COLOR;
            }
            if has_rand {
                flags |= ModeFlags::HAS_RANDOM_COLOR;
            }
            Mode {
                name: name.to_string(),
                value,
                flags,
                speed_min: 0x04,
                speed_max: 0x00,
                speed: 0x02,
                brightness_min: 0x00,
                brightness_max: 0x04,
                brightness: 0x04,
                colors_min: if has_col { 1 } else { 0 },
                colors_max: if has_col { 1 } else { 0 },
                color_mode: if has_col || has_rand {
                    ModeColorMode::ModeSpecific
                } else {
                    ModeColorMode::None
                },
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            }
        };

        let unofficial = has_unofficial_mode_support(info.product_id);
        let mut modes = vec![
            Mode {
                name: "Custom".to_string(),
                value: 0x08,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0x00,
                brightness_max: 0x04,
                brightness: 0x04,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk_spd("Wave", 0x00, true, true),
            mk_spd("Spectrum", 0x01, false, false),
            mk_spd("Breathing", 0x02, true, true),
            Mode {
                name: "Static".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0x00,
                brightness_max: 0x04,
                brightness: 0x04,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
        ];
        if unofficial {
            modes.push(mk_spd("Radar", 0x04, true, true));
            modes.push(mk_spd("Vortex", 0x05, true, true));
            modes.push(mk_spd("Fire", 0x06, true, true));
            modes.push(mk_spd("Stars", 0x07, false, true));
            modes.push(mk_spd("Rain", 0x0B, true, true));
        }
        modes.push(Mode {
            colors: Vec::new(),
            ..mk_spd("Rolling", 0x0A, false, false)
        });
        modes.push(mk_spd("Curve", 0x0C, true, true));
        if unofficial {
            modes.push(mk_spd("Wave Mid", 0x0E, false, true));
        }
        modes.push(Mode {
            name: "Scan".to_string(),
            value: 0x0F,
            flags: ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::AUTOMATIC_SAVE,
            brightness_min: 0x00,
            brightness_max: 0x04,
            brightness: 0x04,
            colors_min: 1,
            colors_max: 1,
            color_mode: ModeColorMode::ModeSpecific,
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        });
        modes.push(mk_spd("Radiation", 0x12, true, true));
        modes.push(mk_spd("Ripples", 0x13, true, true));
        modes.push(mk_spd("Single Key", 0x15, true, true));

        let leds: Vec<Led> = (0..CHERRY_MATRIX_CELL_COUNT)
            .map(|i| Led {
                name: format!("Keyboard LED {}", i),
                value: 0,
            })
            .collect();

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: CHERRY_MATRIX_CELL_COUNT as u32,
            leds_max: CHERRY_MATRIX_CELL_COUNT as u32,
            leds_count: CHERRY_MATRIX_CELL_COUNT as u32,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: CHERRY_MATRIX_HEIGHT as u32,
                width: CHERRY_MATRIX_WIDTH as u32,
                map: CHERRY_MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: "Cherry".to_string(),
            description: "Cherry Keyboard Device".to_string(),
            location: format!("HID: {}", info.path_str),
            device_type: DeviceType::Keyboard,
            modes,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        Self { dev, state }
    }

    fn compute_checksum(buf: &mut [u8; CHERRY_KB_PACKET_SIZE]) {
        let sum: u16 = buf[0x03..CHERRY_KB_PACKET_SIZE].iter().map(|&b| b as u16).sum();
        buf[0x01] = (sum & 0xFF) as u8;
        buf[0x02] = ((sum >> 8) & 0xFF) as u8;
    }

    fn write_and_ack(&self, buf: &[u8; CHERRY_KB_PACKET_SIZE]) {
        let _ = self.dev.write(buf);
        let mut resp = [0u8; CHERRY_KB_PACKET_SIZE];
        let _ = self.dev.read_timeout(&mut resp, 50);
    }

    fn send_begin(&self) {
        let mut buf = [0u8; CHERRY_KB_PACKET_SIZE];
        buf[0x00] = 0x04;
        buf[0x01] = 0x01;
        buf[0x03] = 0x01;
        self.write_and_ack(&buf);
    }

    fn send_end(&self) {
        let mut buf = [0u8; CHERRY_KB_PACKET_SIZE];
        buf[0x00] = 0x04;
        buf[0x01] = 0x02;
        buf[0x03] = 0x02;
        self.write_and_ack(&buf);
    }

    fn send_data(&self, data: &[u8], offset: u16) {
        let mut buf = [0u8; CHERRY_KB_PACKET_SIZE];
        buf[0x00] = 0x04;
        buf[0x03] = 0x0B;
        buf[0x04] = data.len() as u8;
        buf[0x05] = (offset & 0xFF) as u8;
        buf[0x06] = ((offset >> 8) & 0xFF) as u8;
        buf[0x08..0x08 + data.len()].copy_from_slice(data);
        Self::compute_checksum(&mut buf);
        self.write_and_ack(&buf);
    }

    fn send_parameter(&self, parameter: u8, data: &[u8]) {
        let mut buf = [0u8; CHERRY_KB_PACKET_SIZE];
        buf[0x00] = 0x04;
        buf[0x03] = 0x06;
        buf[0x04] = data.len() as u8;
        buf[0x05] = parameter;
        buf[0x07] = 0x55;
        buf[0x08..0x08 + data.len()].copy_from_slice(data);
        Self::compute_checksum(&mut buf);
        self.write_and_ack(&buf);
    }
}

impl RgbController for CherryKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = [0u8; CUSTOM_COLOR_ARRAY_BYTE_COUNT];
        for (i, c) in self.state.colors.iter().take(CHERRY_MATRIX_CELL_COUNT).enumerate() {
            color_data[i * 3] = c.r();
            color_data[i * 3 + 1] = c.g();
            color_data[i * 3 + 2] = c.b();
        }
        self.send_begin();
        for (chunk_idx, chunk) in color_data.chunks(CHERRY_KB_MAX_PACKET_SIZE).enumerate() {
            self.send_data(chunk, (chunk_idx * CHERRY_KB_MAX_PACKET_SIZE) as u16);
        }
        self.send_end();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let random = u8::from(m.color_mode == ModeColorMode::Random);
        let c = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let params = [
            0x00,
            m.value as u8,
            m.brightness as u8,
            m.speed as u8,
            0x00,
            random,
            c.r(),
            c.g(),
            c.b(),
        ];
        self.send_parameter(0, &params);
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (25 upstream registrations)
// =========================================================================

pub const CHERRY_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_3_0S_FL_NBL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_3_0S_FL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_3_0S_FL_RGB_KOR_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_1_0_FL_BL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_1_0_TKL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_8_0_TKL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_10_0_FL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000_TKL_NBL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_2_0S_FL_RGB_EU_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_2_0S_FL_RGB_US_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_2_0S_FL_NBL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000_TKL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MV_BOARD_3_0FL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(CCF_MX_8_0_TKL_BL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(CCF_MX_1_0_TKL_BL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(CCF_MX_1_0_TKL_NBL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000_TKL_NBL_KOR_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_1_0_FL_NBL_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_1_0_FL_RGB_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000N_TKL_RGB_EU_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000N_TKL_RGB_US_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000N_FL_RGB_EU_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(G80_3000N_FL_RGB_US_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_10_0N_FL_RGB_EU_PID)),
    (Some(CHERRY_KEYBOARD_VID), Some(MX_BOARD_10_0N_FL_RGB_US_PID)),
];

pub fn cherry_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(CherryKeyboardController::new(dev, info, dev_name)))
        })
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    let regs = [
        ("Cherry Keyboard MX BOARD 3.0S FL NBL", MX_BOARD_3_0S_FL_NBL_PID),
        ("Cherry Keyboard MX BOARD 3.0S FL RGB", MX_BOARD_3_0S_FL_RGB_PID),
        ("Cherry Keyboard MX BOARD 3.0S FL RGB KOREAN", MX_BOARD_3_0S_FL_RGB_KOR_PID),
        ("Cherry Keyboard MX 1.0 FL BL", MX_1_0_FL_BL_PID),
        ("Cherry Keyboard MX BOARD 1.0 TKL RGB", MX_BOARD_1_0_TKL_RGB_PID),
        ("Cherry Keyboard MX BOARD 8.0 TKL RGB", MX_BOARD_8_0_TKL_RGB_PID),
        ("Cherry Keyboard MX BOARD 10.0 FL RGB", MX_BOARD_10_0_FL_RGB_PID),
        ("Cherry Keyboard G80-3000 TKL NBL", G80_3000_TKL_NBL_PID),
        ("Cherry Keyboard MX BOARD 2.0S FL RGB (EU)", MX_BOARD_2_0S_FL_RGB_EU_PID),
        ("Cherry Keyboard MX BOARD 2.0S FL RGB (US)", MX_BOARD_2_0S_FL_RGB_US_PID),
        ("Cherry Keyboard MX BOARD 2.0S FL NBL", MX_BOARD_2_0S_FL_NBL_PID),
        ("Cherry Keyboard G80-3000 TKL RGB", G80_3000_TKL_RGB_PID),
        ("Cherry Keyboard MV BOARD 3.0 FL RGB", MV_BOARD_3_0FL_RGB_PID),
        ("Cherry Keyboard CCF MX 8.0 TKL BL", CCF_MX_8_0_TKL_BL_PID),
        ("Cherry Keyboard CCF MX 1.0 TKL BL", CCF_MX_1_0_TKL_BL_PID),
        ("Cherry Keyboard CCF MX 1.0 TKL NBL", CCF_MX_1_0_TKL_NBL_PID),
        ("Cherry Keyboard G80-3000 TKL NBL KOREAN", G80_3000_TKL_NBL_KOR_PID),
        ("Cherry Keyboard MX 1.0 FL NBL", MX_1_0_FL_NBL_PID),
        ("Cherry Keyboard MX 1.0 FL RGB", MX_1_0_FL_RGB_PID),
        ("Cherry Keyboard G80-3000N TKL RGB (EU)", G80_3000N_TKL_RGB_EU_PID),
        ("Cherry Keyboard G80-3000N TKL RGB (US)", G80_3000N_TKL_RGB_US_PID),
        ("Cherry Keyboard G80-3000N FL RGB (EU)", G80_3000N_FL_RGB_EU_PID),
        ("Cherry Keyboard G80-3000N FL RGB (US)", G80_3000N_FL_RGB_US_PID),
        ("Cherry Keyboard MX BOARD 10.0N FL RGB (EU)", MX_BOARD_10_0N_FL_RGB_EU_PID),
        ("Cherry Keyboard MX BOARD 10.0N FL RGB (US)", MX_BOARD_10_0N_FL_RGB_US_PID),
    ];
    for &(name, pid) in &regs {
        rm.register_hid_detector(
            name,
            cherry_detector(HidMatch::ip(CHERRY_KEYBOARD_VID, pid, 1, CHERRY_KEYBOARD_USAGE_PAGE), name),
        );
    }
    rm.register_usb_hid_udev_ids("CherryKeyboardController", CHERRY_UDEV_IDS);
}
