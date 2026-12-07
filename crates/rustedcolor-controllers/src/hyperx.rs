use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, MatrixMap, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const HYPERX_VID: u16 = 0x0951;
pub const HP_HYPERX_VID: u16 = 0x03F0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HyperXVariant {
    // Keyboards (8 families, 20 regs)
    AlloyElite2,
    AlloyEliteRgb,
    AlloyFpsRgb,
    AlloyOrigins60,
    AlloyOrigins65,
    AlloyOrigins,
    AlloyOriginsCore,
    Eve1800,
    Origins2_65,
    // Mice (5 families, 14 regs)
    PulsefireSurge,
    PulsefireFpsPro,
    PulsefireDart,
    PulsefireRaid,
    PulsefireHaste,
}

#[derive(Copy, Clone)]
struct HyperXSpec {
    vid: u16,
    pid: u16,
    name: &'static str,
    variant: HyperXVariant,
    iface: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
}

const HYPERX_SPECS: &[HyperXSpec] = &[
    // Keyboards (20 regs)
    HyperXSpec { vid: HYPERX_VID, pid: 0x1711, name: "HyperX Alloy Elite 2", variant: HyperXVariant::AlloyElite2, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x1711, name: "HyperX Alloy Elite 2", variant: HyperXVariant::AlloyElite2, iface: Some(3), usage_page: Some(0xFF90), usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x058F, name: "HyperX Alloy Elite 2 (HP)", variant: HyperXVariant::AlloyElite2, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x058F, name: "HyperX Alloy Elite 2 (HP)", variant: HyperXVariant::AlloyElite2, iface: Some(3), usage_page: Some(0xFF90), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16BE, name: "HyperX Alloy Elite RGB", variant: HyperXVariant::AlloyEliteRgb, iface: Some(2), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16DC, name: "HyperX Alloy FPS RGB", variant: HyperXVariant::AlloyFpsRgb, iface: Some(2), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x1734, name: "HyperX Alloy Origins 60", variant: HyperXVariant::AlloyOrigins60, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x1734, name: "HyperX Alloy Origins 60", variant: HyperXVariant::AlloyOrigins60, iface: Some(3), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0C8E, name: "HyperX Alloy Origins 60 (HP)", variant: HyperXVariant::AlloyOrigins60, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0C8E, name: "HyperX Alloy Origins 60 (HP)", variant: HyperXVariant::AlloyOrigins60, iface: Some(3), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x038F, name: "HyperX Alloy Origins 65 (HP)", variant: HyperXVariant::AlloyOrigins65, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x038F, name: "HyperX Alloy Origins 65 (HP)", variant: HyperXVariant::AlloyOrigins65, iface: Some(3), usage_page: None, usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E5, name: "HyperX Alloy Origins", variant: HyperXVariant::AlloyOrigins, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E5, name: "HyperX Alloy Origins", variant: HyperXVariant::AlloyOrigins, iface: Some(3), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0591, name: "HyperX Alloy Origins (HP)", variant: HyperXVariant::AlloyOrigins, iface: Some(0), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0591, name: "HyperX Alloy Origins (HP)", variant: HyperXVariant::AlloyOrigins, iface: Some(3), usage_page: Some(0xFF90), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E6, name: "HyperX Alloy Origins Core", variant: HyperXVariant::AlloyOriginsCore, iface: Some(2), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x098F, name: "HyperX Alloy Origins Core (HP)", variant: HyperXVariant::AlloyOriginsCore, iface: Some(2), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x08C2, name: "HyperX Eve 1800 (HP)", variant: HyperXVariant::Eve1800, iface: Some(2), usage_page: None, usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0CC2, name: "HyperX Origins 2 65 (HP)", variant: HyperXVariant::Origins2_65, iface: Some(3), usage_page: None, usage: None },
    // Mice (14 regs)
    HyperXSpec { vid: HYPERX_VID, pid: 0x16D3, name: "HyperX Pulsefire Surge", variant: HyperXVariant::PulsefireSurge, iface: Some(1), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0490, name: "HyperX Pulsefire Surge (HP)", variant: HyperXVariant::PulsefireSurge, iface: Some(1), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16D7, name: "HyperX Pulsefire FPS Pro", variant: HyperXVariant::PulsefireFpsPro, iface: Some(1), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16DE, name: "HyperX Pulsefire Core", variant: HyperXVariant::PulsefireFpsPro, iface: Some(1), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0D8F, name: "HyperX Pulsefire Core (HP)", variant: HyperXVariant::PulsefireFpsPro, iface: Some(1), usage_page: Some(0xFF01), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E1, name: "HyperX Pulsefire Dart (Wireless)", variant: HyperXVariant::PulsefireDart, iface: Some(2), usage_page: Some(0xFF00), usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x068E, name: "HyperX Pulsefire Dart (Wireless)", variant: HyperXVariant::PulsefireDart, iface: Some(2), usage_page: Some(0xFF00), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E2, name: "HyperX Pulsefire Dart (Wired)", variant: HyperXVariant::PulsefireDart, iface: Some(1), usage_page: Some(0xFF13), usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x088E, name: "HyperX Pulsefire Dart (Wired)", variant: HyperXVariant::PulsefireDart, iface: Some(1), usage_page: Some(0xFF13), usage: None },
    HyperXSpec { vid: HYPERX_VID, pid: 0x16E4, name: "HyperX Pulsefire Raid", variant: HyperXVariant::PulsefireRaid, iface: Some(1), usage_page: Some(0xFF01), usage: Some(0x01) },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0F8F, name: "HyperX Pulsefire Haste", variant: HyperXVariant::PulsefireHaste, iface: Some(3), usage_page: Some(0xFF90), usage: None },
    HyperXSpec { vid: HP_HYPERX_VID, pid: 0x0F8F, name: "HyperX Pulsefire Haste", variant: HyperXVariant::PulsefireHaste, iface: Some(0), usage_page: Some(0x0001), usage: Some(0x01) },
    HyperXSpec { vid: HYPERX_VID, pid: 0x1727, name: "HyperX Pulsefire Haste", variant: HyperXVariant::PulsefireHaste, iface: None, usage_page: Some(1), usage: Some(2) },
    HyperXSpec { vid: HYPERX_VID, pid: 0x1727, name: "HyperX Pulsefire Haste", variant: HyperXVariant::PulsefireHaste, iface: Some(3), usage_page: Some(0xFF90), usage: None },
];

pub const HYPERX_KEYBOARD_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(HYPERX_VID), Some(0x1711)),
    (Some(HP_HYPERX_VID), Some(0x058F)),
    (Some(HYPERX_VID), Some(0x16BE)),
    (Some(HYPERX_VID), Some(0x16DC)),
    (Some(HYPERX_VID), Some(0x1734)),
    (Some(HP_HYPERX_VID), Some(0x0C8E)),
    (Some(HP_HYPERX_VID), Some(0x038F)),
    (Some(HYPERX_VID), Some(0x16E5)),
    (Some(HP_HYPERX_VID), Some(0x0591)),
    (Some(HYPERX_VID), Some(0x16E6)),
    (Some(HP_HYPERX_VID), Some(0x098F)),
    (Some(HP_HYPERX_VID), Some(0x08C2)),
    (Some(HP_HYPERX_VID), Some(0x0CC2)),
];

pub const HYPERX_MOUSE_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(HYPERX_VID), Some(0x16D3)),
    (Some(HP_HYPERX_VID), Some(0x0490)),
    (Some(HYPERX_VID), Some(0x16D7)),
    (Some(HYPERX_VID), Some(0x16DE)),
    (Some(HP_HYPERX_VID), Some(0x0D8F)),
    (Some(HYPERX_VID), Some(0x16E1)),
    (Some(HP_HYPERX_VID), Some(0x068E)),
    (Some(HYPERX_VID), Some(0x16E2)),
    (Some(HP_HYPERX_VID), Some(0x088E)),
    (Some(HYPERX_VID), Some(0x16E4)),
    (Some(HP_HYPERX_VID), Some(0x0F8F)),
    (Some(HYPERX_VID), Some(0x1727)),
];

const ELITE_KEYS: [usize; 106] = [
    0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14,
    0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x20, 0x21, 0x22,
    0x23, 0x24, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
    0x31, 0x32, 0x33, 0x34, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3E, 0x3F, 0x41,
    0x44, 0x45, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x51, 0x54, 0x55,
    0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5E, 0x5F, 0x61, 0x64, 0x65, 0x68, 0x69, 0x6A,
    0x6B, 0x6C, 0x6E, 0x6F, 0x74, 0x75, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E,
    0x7F, 0x81, 0x84, 0x85, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E, 0x8F, 0x91,
    0x94, 0x95,
];
const ELITE_EXT_RED: [usize; 22] = [0x08, 0x48, 0x88, 0x09, 0x89, 0x0A, 0x8A, 0x0B, 0x8B, 0x0C, 0x8C, 0x0D, 0x8D, 0x0E, 0x8F, 0x8E, 0x0F, 0x4F, 0x92, 0x13, 0x93, 0x12];
const ELITE_EXT_GRN: [usize; 22] = [0x29, 0x28, 0x78, 0x19, 0x79, 0x1A, 0x7A, 0x1B, 0x7B, 0x1C, 0x7C, 0x1D, 0x7D, 0x1E, 0x6E, 0x7E, 0x1F, 0x6F, 0x82, 0x23, 0x83, 0x22];
const ELITE_EXT_BLU: [usize; 22] = [0x39, 0x38, 0x68, 0x3A, 0x69, 0x2A, 0x6A, 0x2B, 0x6B, 0x2C, 0x6C, 0x2D, 0x6D, 0x2E, 0x5E, 0x5D, 0x2F, 0x5F, 0x72, 0x33, 0x73, 0x32];

const ELITE2_SKIP: &[usize] = &[23, 29, 41, 47, 70, 71, 76, 77, 87, 88, 93, 99, 100, 102, 108, 113];
const ORIGINS_SKIP: &[usize] = &[23, 29, 41, 47, 59, 70, 71, 87, 88, 93, 99, 100, 102, 108, 113, 114, 120, 123, 124];

#[rustfmt::skip]
const ORIGINS_CORE_LED_VALS: [u32; 89] = [
     0,  1,  2,  3,  4,  5,  6,  7, 48, 49, 50, 51, 52, 53, 54, 55,
     8,  9, 10, 11, 12, 13, 14, 15, 16, 56, 57, 58, 59, 60, 61, 62, 63,
    17, 18, 19, 20, 21, 22, 23, 24, 64, 65, 66, 67, 68, 69, 70, 71, 72,
    25, 26, 27, 28, 29, 30, 31, 32, 73, 74, 75, 76, 77, 78,
    33, 34, 35, 36, 37, 38, 39, 40, 79, 80, 81, 82, 84, 85,
    41, 42, 43, 45, 86, 87, 88, 89, 90, 91, 92,
];

pub struct HyperXController {
    dev: Box<dyn HidTransport>,
    variant: HyperXVariant,
    state: ControllerState,
}

impl HyperXController {
    pub fn open_for_variant(
        dev: Box<dyn HidTransport>,
        name: &str,
        variant: HyperXVariant,
        location: String,
    ) -> Result<Self> {
        let (device_type, zones, modes) = build_zones_and_modes(variant);
        let mut state = ControllerState {
            name: name.into(),
            vendor: "HyperX".into(),
            description: format!("HyperX USB HID Device ({variant:?})"),
            location,
            device_type,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();

        if variant == HyperXVariant::AlloyOriginsCore {
            for (led, &val) in state.leds.iter_mut().zip(ORIGINS_CORE_LED_VALS.iter()) {
                led.value = val;
            }
            // Query variant (bounded timeout so mocks do not block)
            let mut pkt = [0u8; 65];
            pkt[1] = 0x10;
            let _ = dev.write(&pkt);
            let mut resp = [0u8; 65];
            let _ = dev.read_timeout(&mut resp, 50);
        }

        info!("Initialized {} ({} LEDs)", state.name, state.colors.len());
        Ok(Self {
            dev,
            variant,
            state,
        })
    }

    fn send_feature_65_f2(&self, init_param9: u8, colors: &[RgbColor], skip: &[usize], pkts: usize) -> Result<()> {
        let mut init = [0u8; 65];
        init[1] = 0x04;
        init[2] = 0xF2;
        init[9] = init_param9;
        self.dev.send_feature_report(&init)?;

        let mut expanded = colors.to_vec();
        for &idx in skip {
            if idx <= expanded.len() {
                expanded.insert(idx, RgbColor::BLACK);
            }
        }
        for pkt_idx in 0..pkts {
            let start = pkt_idx * 16;
            let chunk = if start < expanded.len() {
                &expanded[start..(start + 16).min(expanded.len())]
            } else {
                &[]
            };
            let mut buf = [0u8; 65];
            if chunk.is_empty() && pkt_idx * 16 >= expanded.len() && !expanded.is_empty() {
                if self.variant == HyperXVariant::AlloyElite2 {
                    self.dev.send_feature_report(&buf)?;
                    continue;
                }
                buf[1] = 0x81;
                self.dev.send_feature_report(&buf)?;
                continue;
            }
            for (i, c) in chunk.iter().enumerate() {
                buf[i * 4 + 1] = 0x81;
                buf[i * 4 + 2] = c.r();
                buf[i * 4 + 3] = c.g();
                buf[i * 4 + 4] = c.b();
            }
            self.dev.send_feature_report(&buf)?;
        }
        Ok(())
    }

    fn send_elite_direct(&self, include_extended: bool) -> Result<()> {
        let colors = &self.state.colors;
        for (ch, ext) in [
            (0x01u8, &ELITE_EXT_RED),
            (0x02u8, &ELITE_EXT_GRN),
            (0x03u8, &ELITE_EXT_BLU),
        ] {
            let mut buf = [0u8; 264];
            buf[0] = 0x07;
            buf[1] = 0x16;
            buf[2] = ch;
            buf[3] = 0xA0;
            for (i, &k) in ELITE_KEYS.iter().enumerate() {
                let c = colors.get(i).copied().unwrap_or(RgbColor::BLACK);
                buf[k] = match ch {
                    0x01 => c.r(),
                    0x02 => c.g(),
                    _ => c.b(),
                };
            }
            let _ = ext;
            self.dev.send_feature_report(&buf)?;
        }

        if include_extended {
            let mut buf = [0u8; 264];
            buf[0] = 0x07;
            buf[1] = 0x16;
            buf[2] = 0x04;
            buf[3] = 0xA0;
            for i in 0..22 {
                let c = colors.get(106 + i).copied().unwrap_or(RgbColor::BLACK);
                buf[ELITE_EXT_RED[i]] = c.r();
                buf[ELITE_EXT_GRN[i]] = c.g();
                buf[ELITE_EXT_BLU[i]] = c.b();
            }
            self.dev.send_feature_report(&buf)?;
        }
        Ok(())
    }

    fn send_origins_core_direct(&self) -> Result<()> {
        let mut color_buf = [0u8; 380];
        for (i, &c) in self.state.colors.iter().take(94).enumerate() {
            let color_idx = self.state.leds.get(i).map(|l| l.value as usize).unwrap_or(i);
            let segment = (color_idx / 12) * 48;
            let sector = ((color_idx / 6) & 1) * 8;
            let sequence = color_idx % 6;
            let pos = segment + sector + sequence;
            if pos + 32 < color_buf.len() {
                color_buf[pos] = c.g();
                color_buf[pos + 16] = c.r();
                color_buf[pos + 32] = c.b();
            }
        }
        let mut sent = 0usize;
        let mut seq = 0u8;
        while sent < color_buf.len() {
            let payload_len = (color_buf.len() - sent).min(60);
            let mut pkt = vec![0u8; payload_len + 5];
            pkt[1] = 0xA2;
            pkt[2] = seq;
            pkt[4] = payload_len as u8;
            pkt[5..].copy_from_slice(&color_buf[sent..sent + payload_len]);
            self.dev.write(&pkt)?;
            sent += payload_len;
            seq = seq.wrapping_add(1);
        }
        Ok(())
    }

    fn send_44_direct(&self, max_packets: usize) -> Result<()> {
        let mut init = [0u8; 65];
        init[0] = 0x44;
        init[1] = 0x01;
        init[2] = 0x04;
        self.dev.write(&init)?;

        for seq in 0..max_packets {
            let start = seq * 20;
            let chunk = if start < self.state.colors.len() {
                &self.state.colors[start..(start + 20).min(self.state.colors.len())]
            } else {
                &[]
            };
            let mut buf = [0u8; 65];
            buf[0] = 0x44;
            buf[1] = 0x02;
            buf[2] = seq as u8;
            for (i, c) in chunk.iter().enumerate() {
                buf[4 + i * 3] = c.r();
                buf[5 + i * 3] = c.g();
                buf[6 + i * 3] = c.b();
            }
            self.dev.write(&buf)?;
        }
        Ok(())
    }
}

fn build_zones_and_modes(variant: HyperXVariant) -> (DeviceType, Vec<Zone>, Vec<Mode>) {
    let direct_mode = Mode {
        name: "Direct".into(),
        value: 0xFFFF,
        flags: ModeFlags::HAS_PER_LED_COLOR,
        color_mode: ModeColorMode::PerLed,
        ..Default::default()
    };
    let mk_zone = |name: &str, zt: ZoneType, count: u32, mm: Option<MatrixMap>| Zone {
        name: name.into(),
        zone_type: zt,
        start_idx: 0,
        leds_count: count,
        leds_min: count,
        leds_max: count,
        matrix_map: mm,
        segments: Vec::new(),
        flags: 0,
    };

    match variant {
        HyperXVariant::AlloyElite2 => (
            DeviceType::Keyboard,
            vec![mk_zone("Keyboard", ZoneType::Matrix, 128, None)],
            vec![direct_mode],
        ),
        HyperXVariant::AlloyEliteRgb => (
            DeviceType::Keyboard,
            vec![
                mk_zone("Keyboard", ZoneType::Matrix, 106, None),
                mk_zone("RGB Strip", ZoneType::Linear, 18, None),
                mk_zone("Media Keys", ZoneType::Single, 4, None),
            ],
            vec![direct_mode],
        ),
        HyperXVariant::AlloyFpsRgb => (
            DeviceType::Keyboard,
            vec![mk_zone("Keyboard", ZoneType::Matrix, 106, None)],
            vec![direct_mode],
        ),
        HyperXVariant::AlloyOrigins60 => (
            DeviceType::Keyboard,
            vec![mk_zone("Keyboard", ZoneType::Matrix, 71, None)],
            vec![direct_mode],
        ),
        HyperXVariant::AlloyOrigins65 => (
            DeviceType::Keyboard,
            vec![mk_zone("Keyboard", ZoneType::Matrix, 77, None)],
            vec![direct_mode],
        ),
        HyperXVariant::AlloyOrigins => (
            DeviceType::Keyboard,
            vec![mk_zone("Keyboard", ZoneType::Matrix, 107, None)],
            vec![direct_mode],
        ),
        HyperXVariant::AlloyOriginsCore => {
            let mut m = direct_mode;
            m.flags |= ModeFlags::HAS_BRIGHTNESS;
            m.brightness_min = 0;
            m.brightness_max = 255;
            m.brightness = 255;
            (
                DeviceType::Keyboard,
                vec![mk_zone("Keyboard", ZoneType::Matrix, 87, None)],
                vec![m],
            )
        }
        HyperXVariant::Eve1800 => {
            let mut m = direct_mode;
            m.flags |= ModeFlags::HAS_BRIGHTNESS;
            m.brightness_min = 0;
            m.brightness_max = 255;
            m.brightness = 255;
            (
                DeviceType::Keyboard,
                vec![mk_zone("Keyboard", ZoneType::Linear, 10, None)],
                vec![m],
            )
        }
        HyperXVariant::Origins2_65 => (
            DeviceType::Keyboard,
            vec![mk_zone("Keyboard", ZoneType::Matrix, 74, None)],
            vec![direct_mode],
        ),
        HyperXVariant::PulsefireSurge => (
            DeviceType::Mouse,
            vec![
                mk_zone("LED Strip", ZoneType::Linear, 32, None),
                mk_zone("Logo", ZoneType::Single, 1, None),
            ],
            vec![direct_mode],
        ),
        HyperXVariant::PulsefireFpsPro => (
            DeviceType::Mouse,
            vec![mk_zone("Logo", ZoneType::Single, 1, None)],
            vec![direct_mode],
        ),
        HyperXVariant::PulsefireDart => (
            DeviceType::Mouse,
            vec![
                mk_zone("Scroll Wheel", ZoneType::Single, 1, None),
                mk_zone("Logo", ZoneType::Single, 1, None),
            ],
            vec![
                Mode {
                    name: "Direct".into(),
                    value: 0x00,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                    brightness_min: 0,
                    brightness_max: 0x64,
                    brightness: 0x64,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    value: 0x20,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                    speed_min: 0x64,
                    speed_max: 0x00,
                    speed: 0x32,
                    brightness_min: 0,
                    brightness_max: 0x64,
                    brightness: 0x64,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Spectrum Cycle".into(),
                    value: 0x12,
                    flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                    speed_min: 0x64,
                    speed_max: 0x00,
                    speed: 0x32,
                    brightness_min: 0,
                    brightness_max: 0x64,
                    brightness: 0x64,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Reactive".into(),
                    value: 0x30,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                    speed_min: 0x64,
                    speed_max: 0x00,
                    speed: 0x32,
                    brightness_min: 0,
                    brightness_max: 0x64,
                    brightness: 0x64,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
        ),
        HyperXVariant::PulsefireRaid => (
            DeviceType::Mouse,
            vec![
                mk_zone("Scroll Wheel", ZoneType::Single, 1, None),
                mk_zone("Logo", ZoneType::Single, 1, None),
            ],
            vec![Mode {
                name: "Direct".into(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
        ),
        HyperXVariant::PulsefireHaste => (
            DeviceType::Mouse,
            vec![mk_zone("Logo", ZoneType::Single, 1, None)],
            vec![direct_mode],
        ),
    }
}

impl RgbController for HyperXController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        match self.variant {
            HyperXVariant::AlloyElite2 => self.send_feature_65_f2(0x00, &self.state.colors, ELITE2_SKIP, 9),
            HyperXVariant::AlloyOrigins => self.send_feature_65_f2(0x09, &self.state.colors, ORIGINS_SKIP, 9),
            HyperXVariant::AlloyOrigins60 | HyperXVariant::AlloyOrigins65 => {
                self.send_feature_65_f2(0x05, &self.state.colors, &[], 5)
            }
            HyperXVariant::AlloyEliteRgb => self.send_elite_direct(true),
            HyperXVariant::AlloyFpsRgb => self.send_elite_direct(false),
            HyperXVariant::AlloyOriginsCore => self.send_origins_core_direct(),
            HyperXVariant::Eve1800 => self.send_44_direct(1),
            HyperXVariant::Origins2_65 => self.send_44_direct(4),
            HyperXVariant::PulsefireSurge => {
                let mut buf = [0u8; 264];
                buf[0] = 0x07;
                buf[1] = 0x14;
                buf[3] = 0xA0;
                for i in 0..32 {
                    let c = self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK);
                    buf[0x08 + i] = c.r();
                    buf[0x28 + i] = c.g();
                    buf[0x48 + i] = c.b();
                }
                let logo = self.state.colors.get(32).copied().unwrap_or(RgbColor::BLACK);
                buf[0x6C] = logo.r();
                buf[0x6D] = logo.g();
                buf[0x6E] = logo.b();
                self.dev.send_feature_report(&buf)
            }
            HyperXVariant::PulsefireFpsPro => {
                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let mut buf = [0u8; 264];
                buf[0] = 0x07;
                buf[1] = 0x0A;
                buf[2] = c.r();
                buf[3] = c.g();
                buf[4] = c.b();
                buf[8] = 0xA0;
                self.dev.send_feature_report(&buf)
            }
            HyperXVariant::PulsefireDart => {
                let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
                let leds = [(0usize, 0x10u8), (1usize, 0x00u8)];
                if mode.color_mode == ModeColorMode::PerLed {
                    for (idx, led_id) in leds {
                        let c = self.state.colors.get(idx).copied().unwrap_or(RgbColor::BLACK);
                        let mut buf = [0u8; 65];
                        buf[1] = 0xD2;
                        buf[2] = led_id;
                        buf[3] = mode.value as u8;
                        buf[4] = 0x08;
                        buf[5] = c.r();
                        buf[6] = c.g();
                        buf[7] = c.b();
                        buf[8] = c.r();
                        buf[9] = c.g();
                        buf[10] = c.b();
                        buf[11] = mode.brightness as u8;
                        buf[12] = mode.speed as u8;
                        self.dev.write(&buf)?;
                    }
                } else {
                    let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                    let mut buf = [0u8; 65];
                    buf[1] = 0xD2;
                    buf[2] = 0x20;
                    buf[3] = mode.value as u8;
                    buf[4] = 0x08;
                    buf[5] = c.r();
                    buf[6] = c.g();
                    buf[7] = c.b();
                    buf[8] = c.r();
                    buf[9] = c.g();
                    buf[10] = c.b();
                    buf[11] = mode.brightness as u8;
                    buf[12] = mode.speed as u8;
                    self.dev.write(&buf)?;
                }
                Ok(())
            }
            HyperXVariant::PulsefireRaid => {
                let mut buf = [0u8; 264];
                buf[0] = 0x07;
                buf[1] = 0x0A;
                for i in 0..2 {
                    let c = self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK);
                    buf[3 * i + 2] = c.r();
                    buf[3 * i + 3] = c.g();
                    buf[3 * i + 4] = c.b();
                }
                buf[8] = 0xA0;
                self.dev.send_feature_report(&buf)
            }
            HyperXVariant::PulsefireHaste => {
                let mut setup = [0u8; 65];
                setup[1] = 0x04;
                setup[2] = 0xF2;
                setup[8] = 0x02;
                self.dev.send_feature_report(&setup)?;

                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let mut col = [0u8; 65];
                col[1] = 0x81;
                col[2] = c.r();
                col[3] = c.g();
                col[4] = c.b();
                col[8] = 0x02;
                self.dev.send_feature_report(&col)
            }
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if self.variant == HyperXVariant::AlloyOriginsCore {
            let b = self.state.modes.get(self.state.active_mode).map(|m| m.brightness).unwrap_or(255);
            let mut pkt = [0u8; 65];
            pkt[1] = 0xA7;
            pkt[4] = 0x01;
            pkt[5] = b as u8;
            self.dev.write(&pkt)?;
        } else if self.variant == HyperXVariant::Eve1800 {
            let b = self.state.modes.get(self.state.active_mode).map(|m| m.brightness).unwrap_or(255);
            let mut pkt = [0u8; 65];
            pkt[0] = 0x40;
            pkt[1] = 0x01;
            pkt[4] = b as u8;
            self.dev.write(&pkt)?;
        }
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        if self.variant == HyperXVariant::PulsefireDart {
            let mut buf = [0u8; 65];
            buf[1] = 0xDE;
            buf[2] = 0xFF;
            self.dev.write(&buf)?;
        }
        Ok(())
    }
}

pub fn match_hyperx(info: &HidDeviceInfo) -> Option<(&'static str, HyperXVariant)> {
    HYPERX_SPECS.iter().find_map(|s| {
        if s.vid != info.vendor_id || s.pid != info.product_id {
            return None;
        }
        if let Some(iface) = s.iface
            && info.interface_number != -1
            && info.interface_number != iface
        {
            return None;
        }
        if let Some(up) = s.usage_page
            && info.usage_page != 0
            && info.usage_page != up
        {
            return None;
        }
        if let Some(u) = s.usage
            && info.usage != 0
            && info.usage != u
        {
            return None;
        }
        Some((s.name, s.variant))
    })
}

pub fn detect_hyperx(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some((name, variant)) = match_hyperx(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match HyperXController::open_for_variant(
                Box::new(dev),
                name,
                variant,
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

    fn mk_info(vid: u16, pid: u16, iface: i32, up: u16, u: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "HyperX".into(),
            product_string: "HyperX".into(),
            interface_number: iface,
            usage_page: up,
            usage: u,
        }
    }

    #[test]
    fn matches_all_hyperx_keyboard_and_mouse_regs() {
        assert_eq!(HYPERX_SPECS.len(), 34);
        assert_eq!(match_hyperx(&mk_info(0x0951, 0x1711, 0, 0, 0)).map(|x| x.1), Some(HyperXVariant::AlloyElite2));
        assert_eq!(match_hyperx(&mk_info(0x03F0, 0x058F, 3, 0xFF90, 0)).map(|x| x.1), Some(HyperXVariant::AlloyElite2));
        assert_eq!(match_hyperx(&mk_info(0x0951, 0x16E6, 2, 0, 0)).map(|x| x.1), Some(HyperXVariant::AlloyOriginsCore));
        assert_eq!(match_hyperx(&mk_info(0x03F0, 0x0CC2, 3, 0, 0)).map(|x| x.1), Some(HyperXVariant::Origins2_65));
        assert_eq!(match_hyperx(&mk_info(0x0951, 0x16D3, 1, 0xFF01, 0)).map(|x| x.1), Some(HyperXVariant::PulsefireSurge));
        assert_eq!(match_hyperx(&mk_info(0x0951, 0x16E4, 1, 0xFF01, 1)).map(|x| x.1), Some(HyperXVariant::PulsefireRaid));
        assert_eq!(match_hyperx(&mk_info(0x03F0, 0x0F8F, 0, 1, 1)).map(|x| x.1), Some(HyperXVariant::PulsefireHaste));
        assert_eq!(match_hyperx(&mk_info(0x0951, 0x1727, 0, 1, 2)).map(|x| x.1), Some(HyperXVariant::PulsefireHaste));
    }

    #[test]
    fn keyboard_and_mouse_packet_framing() {
        // Alloy Origins Core
        let mock = MockHidTransport::new();
        let mut core = HyperXController::open_for_variant(
            Box::new(mock.clone()),
            "HyperX Alloy Origins Core",
            HyperXVariant::AlloyOriginsCore,
            "HID: /dev/hidraw0".into(),
        )
        .unwrap();
        assert_eq!(core.state().colors.len(), 87);
        mock.clear();
        core.state_mut().set_led(0, RgbColor::from_rgb(0x12, 0x34, 0x56)).unwrap();
        core.device_update_leds().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 7); // 380 / 60 = 6*60 + 1*20
        assert_eq!(w[0][1], 0xA2);
        assert_eq!(w[0][5], 0x34); // G
        assert_eq!(w[0][5 + 16], 0x12); // R
        assert_eq!(w[0][5 + 32], 0x56); // B

        // Pulsefire Surge (33 LEDs)
        let mock2 = MockHidTransport::new();
        let mut surge = HyperXController::open_for_variant(
            Box::new(mock2.clone()),
            "HyperX Pulsefire Surge",
            HyperXVariant::PulsefireSurge,
            "HID: /dev/hidraw1".into(),
        )
        .unwrap();
        assert_eq!(surge.state().colors.len(), 33);
        surge.state_mut().set_led(0, RgbColor::from_rgb(0xAA, 0xBB, 0xCC)).unwrap();
        surge.state_mut().set_led(32, RgbColor::from_rgb(0x11, 0x22, 0x33)).unwrap();
        surge.device_update_leds().unwrap();
        let f = mock2.feature_reports_sent();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].len(), 264);
        assert_eq!(&f[0][..4], &[0x07, 0x14, 0x00, 0xA0]);
        assert_eq!(f[0][0x08], 0xAA);
        assert_eq!(f[0][0x28], 0xBB);
        assert_eq!(f[0][0x48], 0xCC);
        assert_eq!(&f[0][0x6C..0x6F], &[0x11, 0x22, 0x33]);

        // Pulsefire Dart (save + direct)
        let mock3 = MockHidTransport::new();
        let mut dart = HyperXController::open_for_variant(
            Box::new(mock3.clone()),
            "HyperX Pulsefire Dart",
            HyperXVariant::PulsefireDart,
            "HID: /dev/hidraw2".into(),
        )
        .unwrap();
        dart.state_mut().set_led(0, RgbColor::RED).unwrap();
        dart.device_update_leds().unwrap();
        dart.device_save_mode().unwrap();
        let dw = mock3.writes();
        assert_eq!(dw.len(), 3);
        assert_eq!(&dw[0][1..4], &[0xD2, 0x10, 0x00]);
        assert_eq!(&dw[1][1..4], &[0xD2, 0x00, 0x00]);
        assert_eq!(&dw[2][1..3], &[0xDE, 0xFF]);
    }
}
