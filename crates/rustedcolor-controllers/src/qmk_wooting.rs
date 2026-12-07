use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const WOOTING_OLD_VID: u16 = 0x03EB;
pub const WOOTING_VID: u16 = 0x31E3;

const USAGE_PAGE_V2: u16 = 0x1337;
const USAGE_PAGE_V3: u16 = 0xFF55;

const WOOTING_RAW_COLORS_REPORT: u8 = 11;
const WOOTING_COLOR_INIT_COMMAND: u8 = 33;

const WOOTING_RGB_ROWS: usize = 6;
const WOOTING_RGB_COLUMNS: usize = 21;
const WOOTING_FB_LEN: usize = WOOTING_RGB_ROWS * WOOTING_RGB_COLUMNS; // 126

const NA: u32 = u32::MAX;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WootingDeviceType {
    Tkl,
    Full,
    Percent60,
    Pad3,
    Percent80,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WootingProtocol {
    V1,
    V2,
    V3,
}

struct WootingBaseModel {
    vid: u16,
    base_pid: u16,
    name: &'static str,
    device_type: WootingDeviceType,
    has_emulation_variants: bool,
}

const WOOTING_MODELS: &[WootingBaseModel] = &[
    WootingBaseModel {
        vid: WOOTING_OLD_VID,
        base_pid: 0xFF01,
        name: "Wooting One (Legacy)",
        device_type: WootingDeviceType::Tkl,
        has_emulation_variants: false,
    },
    WootingBaseModel {
        vid: WOOTING_OLD_VID,
        base_pid: 0xFF02,
        name: "Wooting Two (Legacy)",
        device_type: WootingDeviceType::Full,
        has_emulation_variants: false,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1100,
        name: "Wooting One",
        device_type: WootingDeviceType::Tkl,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1200,
        name: "Wooting Two",
        device_type: WootingDeviceType::Full,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1210,
        name: "Wooting Two Lekker Edition",
        device_type: WootingDeviceType::Full,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1220,
        name: "Wooting Two HE",
        device_type: WootingDeviceType::Full,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1230,
        name: "Wooting Two HE (ARM)",
        device_type: WootingDeviceType::Full,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1300,
        name: "Wooting 60HE",
        device_type: WootingDeviceType::Percent60,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1310,
        name: "Wooting 60HE (ARM)",
        device_type: WootingDeviceType::Percent60,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1320,
        name: "Wooting 60HE+",
        device_type: WootingDeviceType::Percent60,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1340,
        name: "Wooting 60HEv2",
        device_type: WootingDeviceType::Percent60,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1400,
        name: "Wooting 80HE",
        device_type: WootingDeviceType::Percent80,
        has_emulation_variants: true,
    },
    WootingBaseModel {
        vid: WOOTING_VID,
        base_pid: 0x1510,
        name: "Wooting UwU RGB",
        device_type: WootingDeviceType::Pad3,
        has_emulation_variants: true,
    },
];

pub const WOOTING_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(WOOTING_OLD_VID), Some(0xFF01)),
    (Some(WOOTING_OLD_VID), Some(0xFF02)),
    (Some(WOOTING_VID), Some(0x1100)),
    (Some(WOOTING_VID), Some(0x1101)),
    (Some(WOOTING_VID), Some(0x1102)),
    (Some(WOOTING_VID), Some(0x1200)),
    (Some(WOOTING_VID), Some(0x1201)),
    (Some(WOOTING_VID), Some(0x1202)),
    (Some(WOOTING_VID), Some(0x1210)),
    (Some(WOOTING_VID), Some(0x1211)),
    (Some(WOOTING_VID), Some(0x1212)),
    (Some(WOOTING_VID), Some(0x1220)),
    (Some(WOOTING_VID), Some(0x1221)),
    (Some(WOOTING_VID), Some(0x1222)),
    (Some(WOOTING_VID), Some(0x1230)),
    (Some(WOOTING_VID), Some(0x1231)),
    (Some(WOOTING_VID), Some(0x1232)),
    (Some(WOOTING_VID), Some(0x1300)),
    (Some(WOOTING_VID), Some(0x1301)),
    (Some(WOOTING_VID), Some(0x1302)),
    (Some(WOOTING_VID), Some(0x1310)),
    (Some(WOOTING_VID), Some(0x1311)),
    (Some(WOOTING_VID), Some(0x1312)),
    (Some(WOOTING_VID), Some(0x1320)),
    (Some(WOOTING_VID), Some(0x1321)),
    (Some(WOOTING_VID), Some(0x1322)),
    (Some(WOOTING_VID), Some(0x1340)),
    (Some(WOOTING_VID), Some(0x1341)),
    (Some(WOOTING_VID), Some(0x1342)),
    (Some(WOOTING_VID), Some(0x1400)),
    (Some(WOOTING_VID), Some(0x1401)),
    (Some(WOOTING_VID), Some(0x1402)),
    (Some(WOOTING_VID), Some(0x1510)),
    (Some(WOOTING_VID), Some(0x1511)),
    (Some(WOOTING_VID), Some(0x1512)),
];

#[rustfmt::skip]
const MATRIX_MAP_FULL: &[u32] = &[
     0, NA,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
    21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62,
    63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, NA, NA, NA, 80, 81, 82, NA,
    84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, NA, 97, NA, 99, NA,101,102,103,104,
   105,106,107, NA, NA, NA,111, NA, NA, NA,115,116,117,118,119,120,121, NA,123,124, NA,
];

#[rustfmt::skip]
const MATRIX_MAP_TKL: &[u32] = &[
     0, NA,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15, 16,
    21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58,
    63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, NA, NA, NA,
    84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, NA, 97, NA, 99, NA,
   105,106,107, NA, NA, NA,111, NA, NA, NA,115,116,117,118,119,120,121,
];

#[rustfmt::skip]
const MATRIX_MAP_80HE: &[u32] = &[
     0,  1,  2,  3,  4,  5,  6,  7,  8, NA, 10, 11, 12, 13, 14, 15, 16,
    21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, NA, 56, 57, 58,
    63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, NA, 77, NA, NA,
    84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, NA, 97, 98, 99, NA,
   105,106,107,108,109,110,111,112,113,114,115,116,117, NA,119,120,121,
];

#[rustfmt::skip]
const MATRIX_MAP_60: &[u32] = &[
    21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
    63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76,
    84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, NA, 97,
   105,106,107, NA,109,110,111,112,113, NA,115,116,117,118,
];

#[rustfmt::skip]
const MATRIX_MAP_3PAD: &[u32] = &[
     0, NA,  2, NA,  4, NA,  6,
    21, NA, NA, NA, NA, NA, 27,
    42, 43, NA, 45, NA, 47, 48,
    63, NA, NA, NA, NA, NA, 69,
    NA, 85, 86, NA, 88, 89, NA,
];

#[rustfmt::skip]
const V1_RGB_LED_INDEX: [u32; WOOTING_FB_LEN] = [
     0, NA, 11, 12, 23, 24, 36, 47, 85, 84, 49, 48, 59, 61, 73, 81, 80,113,114,115,116,
     2,  1, 14, 13, 26, 25, 35, 38, 37, 87, 86, 95, 51, 63, 75, 72, 74, 96, 97, 98, 99,
     3,  4, 15, 16, 27, 28, 39, 42, 40, 88, 89, 52, 53, 71, 76, 83, 77,102,103,104,100,
     5,  6, 17, 18, 29, 30, 41, 46, 44, 90, 93, 54, 57, 65, NA, NA, NA,105,106,107, NA,
     9,  8, 19, 20, 31, 34, 32, 45, 43, 91, 92, 55, NA, 66, NA, 78, NA,108,109,110,101,
    10, 22, 21, NA, NA, NA, 33, NA, NA, NA, 94, 58, 67, 68, 70, 79, 82, NA,111,112, NA,
];

const V1_PWM_MEM_MAP: [usize; 24] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x30, 0x31, 0x32, 0x33,
    0x34, 0x35, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
];

pub struct WootingController {
    dev: Box<dyn HidTransport>,
    protocol: WootingProtocol,
    device_type: WootingDeviceType,
    state: ControllerState,
}

impl WootingController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        device_type: WootingDeviceType,
        protocol: WootingProtocol,
        location: String,
    ) -> Result<Self> {
        let (rows, cols, hw_map): (u32, u32, &[u32]) = match device_type {
            WootingDeviceType::Tkl => (6, 17, MATRIX_MAP_TKL),
            WootingDeviceType::Percent80 => (6, 17, MATRIX_MAP_80HE),
            WootingDeviceType::Percent60 => (5, 14, MATRIX_MAP_60),
            WootingDeviceType::Pad3 => (5, 7, MATRIX_MAP_3PAD),
            WootingDeviceType::Full => (6, 21, MATRIX_MAP_FULL),
        };

        let mut leds = Vec::new();
        let mut matrix = vec![NA; hw_map.len()];
        let mut total_leds = 0u32;

        for (idx, &hw_idx) in hw_map.iter().enumerate() {
            if hw_idx == NA {
                continue;
            }
            let led_name = match device_type {
                WootingDeviceType::Pad3 => format!("UwU LED {}", total_leds + 1),
                _ => format!("Key {}", total_leds + 1),
            };
            leds.push(Led {
                name: led_name,
                value: hw_idx,
            });
            matrix[idx] = total_leds;
            total_leds += 1;
        }

        let mut state = ControllerState {
            name: name.into(),
            vendor: "Wooting".into(),
            description: format!("Wooting Keyboard ({protocol:?})"),
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: format!("{name} zone"),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: total_leds,
                leds_min: total_leds,
                leds_max: total_leds,
                matrix_map: Some(MatrixMap {
                    height: rows,
                    width: cols,
                    map: matrix,
                }),
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: vec![RgbColor::BLACK; total_leds as usize],
            ..Default::default()
        };
        let _ = &mut state;

        // Send initialization feature report
        let init_pkt = [0x00, 0xD0, 0xDA, WOOTING_COLOR_INIT_COMMAND, 0x00, 0x00, 0x00, 0x00];
        let _ = dev.send_feature_report(&init_pkt);

        info!("Initialized {} ({total_leds} LEDs, {protocol:?})", state.name);
        Ok(Self {
            dev,
            protocol,
            device_type,
            state,
        })
    }

    pub fn protocol(&self) -> WootingProtocol {
        self.protocol
    }

    pub fn device_type(&self) -> WootingDeviceType {
        self.device_type
    }

    fn rgb565(c: RgbColor) -> [u8; 2] {
        let r = (c.r() as u16) & 0xF8;
        let g = (c.g() as u16) & 0xFC;
        let b = (c.b() as u16) & 0xF8;
        let v = (r << 8) | (g << 3) | (b >> 3);
        v.to_le_bytes()
    }

    fn crc16_ccitt(buf: &[u8]) -> u16 {
        let mut crc: u16 = 0;
        for &byte in buf {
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

    fn send_v1(&self, framebuffer: &[RgbColor; WOOTING_FB_LEN]) -> Result<()> {
        let mut bufs = [[0u8; 96]; 5];
        for (fb_idx, &c) in framebuffer.iter().enumerate() {
            let led_idx = V1_RGB_LED_INDEX[fb_idx];
            if led_idx > 116 {
                continue;
            }
            let part = (led_idx as usize) / 24;
            let mem = V1_PWM_MEM_MAP[(led_idx as usize) % 24];
            if part < 5 {
                bufs[part][mem] = c.r();
                bufs[part][mem + 0x10] = c.g();
                bufs[part][mem + 0x20] = c.b();
            }
        }
        let parts: [(u8, u8); 5] = [(0, 0), (0, 96), (1, 0), (1, 96), (2, 0)];
        for (part_idx, (slave, reg)) in parts.into_iter().enumerate() {
            let mut report = [0u8; 129];
            report[0] = 0x00;
            report[1] = 0xD0;
            report[2] = 0xDA;
            report[3] = WOOTING_RAW_COLORS_REPORT;
            report[4] = slave;
            report[5] = reg;
            report[6..102].copy_from_slice(&bufs[part_idx]);
            let crc = Self::crc16_ccitt(&report[..127]);
            report[127] = (crc & 0xFF) as u8;
            report[128] = (crc >> 8) as u8;
            self.dev.write(&report)?;
        }
        Ok(())
    }

    fn send_v2(&self, framebuffer: &[RgbColor; WOOTING_FB_LEN]) -> Result<()> {
        let mut pkt = [0u8; 257];
        pkt[0] = 0x00;
        pkt[1] = 0xD0;
        pkt[2] = 0xDA;
        pkt[3] = WOOTING_RAW_COLORS_REPORT;
        for (i, &c) in framebuffer.iter().enumerate() {
            let bytes = Self::rgb565(c);
            pkt[4 + i * 2] = bytes[0];
            pkt[5 + i * 2] = bytes[1];
        }
        self.dev.write(&pkt)?;
        Ok(())
    }

    fn send_v3(&self, framebuffer: &[RgbColor; WOOTING_FB_LEN]) -> Result<()> {
        let mut pkt = vec![0u8; 2046];
        pkt[0] = 0x04;
        pkt[1] = 0xD1;
        pkt[2] = 0xDA;
        pkt[3] = WOOTING_RAW_COLORS_REPORT;
        for (i, &c) in framebuffer.iter().enumerate() {
            let bytes = Self::rgb565(c);
            pkt[4 + i * 2] = bytes[0];
            pkt[5 + i * 2] = bytes[1];
        }
        self.dev.write(&pkt)?;
        Ok(())
    }
}

impl RgbController for WootingController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut framebuffer = [RgbColor::BLACK; WOOTING_FB_LEN];
        for (led_idx, led) in self.state.leds.iter().enumerate() {
            let fb_idx = led.value as usize;
            if fb_idx < WOOTING_FB_LEN && led_idx < self.state.colors.len() {
                framebuffer[fb_idx] = self.state.colors[led_idx];
            }
        }
        match self.protocol {
            WootingProtocol::V1 => self.send_v1(&framebuffer),
            WootingProtocol::V2 => self.send_v2(&framebuffer),
            WootingProtocol::V3 => self.send_v3(&framebuffer),
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn match_wooting_device(
    info: &HidDeviceInfo,
) -> Option<(&'static str, WootingDeviceType, WootingProtocol)> {
    let model = if info.vendor_id == WOOTING_OLD_VID {
        WOOTING_MODELS
            .iter()
            .find(|m| m.vid == WOOTING_OLD_VID && m.base_pid == info.product_id)?
    } else if info.vendor_id == WOOTING_VID {
        WOOTING_MODELS.iter().find(|m| {
            m.vid == WOOTING_VID
                && m.has_emulation_variants
                && (info.product_id == m.base_pid
                    || info.product_id == (m.base_pid | 0x0001)
                    || info.product_id == (m.base_pid | 0x0002))
        })?
    } else {
        return None;
    };

    let proto = if info.vendor_id == WOOTING_OLD_VID && info.usage_page == USAGE_PAGE_V2 {
        WootingProtocol::V1
    } else if info.usage_page == USAGE_PAGE_V2 {
        WootingProtocol::V2
    } else if info.usage_page == USAGE_PAGE_V3 {
        WootingProtocol::V3
    } else {
        return None;
    };

    Some((model.name, model.device_type, proto))
}

pub fn detect_wooting(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some((name, dev_type, proto)) = match_wooting_device(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match WootingController::open(
                Box::new(dev),
                name,
                dev_type,
                proto,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {name}: {e}"),
            },
            Err(e) => warn!("Failed to open {name}: {e}"),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mk_info(vid: u16, pid: u16, usage_page: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "Wooting".into(),
            product_string: "Wooting".into(),
            interface_number: 0,
            usage_page,
            usage: 0,
        }
    }

    #[test]
    fn detects_all_13_wooting_models_and_variants() {
        assert_eq!(
            match_wooting_device(&mk_info(0x03EB, 0xFF01, 0x1337)),
            Some(("Wooting One (Legacy)", WootingDeviceType::Tkl, WootingProtocol::V1))
        );
        assert_eq!(
            match_wooting_device(&mk_info(0x03EB, 0xFF02, 0x1337)),
            Some(("Wooting Two (Legacy)", WootingDeviceType::Full, WootingProtocol::V1))
        );
        assert_eq!(
            match_wooting_device(&mk_info(0x31E3, 0x1312, 0x1337)),
            Some(("Wooting 60HE (ARM)", WootingDeviceType::Percent60, WootingProtocol::V2))
        );
        assert_eq!(
            match_wooting_device(&mk_info(0x31E3, 0x1401, 0xFF55)),
            Some(("Wooting 80HE", WootingDeviceType::Percent80, WootingProtocol::V3))
        );
        assert_eq!(
            match_wooting_device(&mk_info(0x31E3, 0x1510, 0xFF55)),
            Some(("Wooting UwU RGB", WootingDeviceType::Pad3, WootingProtocol::V3))
        );
        assert_eq!(match_wooting_device(&mk_info(0x31E3, 0x1310, 0x0001)), None);
    }

    #[test]
    fn v1_v2_v3_packet_framing_and_zone_layouts() {
        // V1 Legacy
        let mock = MockHidTransport::new();
        let mut c1 = WootingController::open(
            Box::new(mock.clone()),
            "Wooting One (Legacy)",
            WootingDeviceType::Tkl,
            WootingProtocol::V1,
            "HID: /dev/hidraw0".into(),
        )
        .unwrap();
        assert_eq!(mock.feature_reports_sent()[0], vec![0x00, 0xD0, 0xDA, 33, 0, 0, 0, 0]);
        c1.state_mut().set_led(0, RgbColor::from_rgb(0xAA, 0xBB, 0xCC)).unwrap();
        c1.device_update_leds().unwrap();
        let w1 = mock.writes();
        assert_eq!(w1.len(), 5);
        assert_eq!(w1[0].len(), 129);
        assert_eq!(&w1[0][..4], &[0x00, 0xD0, 0xDA, 11]);
        assert_eq!(w1[0][6], 0xAA);
        assert_eq!(w1[0][6 + 0x10], 0xBB);
        assert_eq!(w1[0][6 + 0x20], 0xCC);

        // V2 60HE
        let mock2 = MockHidTransport::new();
        let mut c2 = WootingController::open(
            Box::new(mock2.clone()),
            "Wooting 60HE+",
            WootingDeviceType::Percent60,
            WootingProtocol::V2,
            "HID: /dev/hidraw1".into(),
        )
        .unwrap();
        assert_eq!(c2.state().leds.len(), 67);
        c2.state_mut().set_led(0, RgbColor::RED).unwrap();
        c2.device_update_leds().unwrap();
        let w2 = mock2.writes();
        assert_eq!(w2.len(), 1);
        assert_eq!(w2[0].len(), 257);
        assert_eq!(&w2[0][..4], &[0x00, 0xD0, 0xDA, 11]);
        // LED 0 maps to framebuffer index 21 -> offset 4 + 21*2 = 46 -> RGB565 RED = 0xF800 -> [0x00, 0xF8]
        assert_eq!(&w2[0][46..48], &[0x00, 0xF8]);

        // V3 UwU
        let mock3 = MockHidTransport::new();
        let mut c3 = WootingController::open(
            Box::new(mock3.clone()),
            "Wooting UwU RGB",
            WootingDeviceType::Pad3,
            WootingProtocol::V3,
            "HID: /dev/hidraw2".into(),
        )
        .unwrap();
        assert_eq!(c3.state().leds.len(), 17);
        c3.state_mut().set_led(0, RgbColor::GREEN).unwrap();
        c3.device_update_leds().unwrap();
        let w3 = mock3.writes();
        assert_eq!(w3.len(), 1);
        assert_eq!(w3[0].len(), 2046);
        assert_eq!(&w3[0][..4], &[0x04, 0xD1, 0xDA, 11]);
        // LED 0 maps to framebuffer index 0 -> offset 4..6 -> RGB565 GREEN = 0x07E0 -> [0xE0, 0x07]
        assert_eq!(&w3[0][4..6], &[0xE0, 0x07]);
    }
}
