use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const STEELSERIES_VID: u16 = 0x1038;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SteelSeriesProto {
    Rival100,
    Rival300,
    Rival600,
    Rival650,
    Rival700,
    Rival3,
    Rival5,
    Aerox3,
    Aerox5,
    AeroxWireless { is_wireless: bool, reactive: bool, is_rival3_wl: bool },
    Sensei,
    Siberia,
    Arctis5,
    ArctisNova3,
    QckMat,
    Apex { generation: u8, is_9: bool, is_wireless: bool },
    ApexM,
    ApexTZone,
    Apex8Zone,
    OldApex,
}

#[derive(Copy, Clone)]
struct SteelSeriesSpec {
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    proto: SteelSeriesProto,
    iface: i32,
    usage_page: Option<u16>,
    usage: Option<u16>,
}

const fn ss(
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    proto: SteelSeriesProto,
    iface: i32,
) -> SteelSeriesSpec {
    SteelSeriesSpec {
        pid,
        name,
        device_type,
        proto,
        iface,
        usage_page: None,
        usage: None,
    }
}

const fn ss_ipu(
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    proto: SteelSeriesProto,
    iface: i32,
    up: u16,
    u: u16,
) -> SteelSeriesSpec {
    SteelSeriesSpec {
        pid,
        name,
        device_type,
        proto,
        iface,
        usage_page: Some(up),
        usage: Some(u),
    }
}

const AEROX3_WL: SteelSeriesProto = SteelSeriesProto::AeroxWireless { is_wireless: true, reactive: false, is_rival3_wl: false };
const AEROX3_WD: SteelSeriesProto = SteelSeriesProto::AeroxWireless { is_wireless: false, reactive: false, is_rival3_wl: false };
const AEROX9_WL: SteelSeriesProto = SteelSeriesProto::AeroxWireless { is_wireless: true, reactive: true, is_rival3_wl: false };
const AEROX9_WD: SteelSeriesProto = SteelSeriesProto::AeroxWireless { is_wireless: false, reactive: true, is_rival3_wl: false };
const RIVAL3_WL: SteelSeriesProto = SteelSeriesProto::AeroxWireless { is_wireless: false, reactive: false, is_rival3_wl: true };

const STEELSERIES_SPECS: &[SteelSeriesSpec] = &[
    // Mice (45 regs)
    ss_ipu(0x1838, "SteelSeries Aerox 3 Wireless", DeviceType::Mouse, AEROX3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x183A, "SteelSeries Aerox 3 Wireless Wired", DeviceType::Mouse, AEROX3_WD, 3, 0xFFC0, 1),
    ss_ipu(0x1878, "SteelSeries Aerox 3 CS2 Dragon Lore Edition Wireless", DeviceType::Mouse, AEROX3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x187A, "SteelSeries Aerox 3 CS2 Dragon Lore Edition Wireless Wired", DeviceType::Mouse, AEROX3_WD, 3, 0xFFC0, 1),
    ss_ipu(0x1890, "SteelSeries Aerox 3 Wireless Gen 2", DeviceType::Mouse, AEROX3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x1836, "SteelSeries Aerox 3 Wired", DeviceType::Mouse, SteelSeriesProto::Aerox3, 3, 0xFFC0, 1),
    ss_ipu(0x1852, "SteelSeries Aerox 5 Wireless", DeviceType::Mouse, AEROX3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x1854, "SteelSeries Aerox 5 Wireless Wired", DeviceType::Mouse, AEROX3_WD, 3, 0xFFC0, 1),
    ss_ipu(0x185C, "SteelSeries Aerox 5 Destiny 2 Edition Wireless", DeviceType::Mouse, AEROX3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x185E, "SteelSeries Aerox 5 Destiny 2 Edition Wireless Wired", DeviceType::Mouse, AEROX3_WD, 3, 0xFFC0, 1),
    ss_ipu(0x1860, "SteelSeries Aerox 5 Diablo IV Edition Wireless", DeviceType::Mouse, AEROX3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x1862, "SteelSeries Aerox 5 Diablo IV Edition Wireless Wired", DeviceType::Mouse, AEROX3_WD, 3, 0xFFC0, 1),
    ss_ipu(0x1850, "SteelSeries Aerox 5 Wired", DeviceType::Mouse, SteelSeriesProto::Aerox5, 3, 0xFFC0, 1),
    ss_ipu(0x1858, "SteelSeries Aerox 9 Wireless", DeviceType::Mouse, AEROX9_WL, 3, 0xFFC0, 1),
    ss_ipu(0x185A, "SteelSeries Aerox 9 Wireless Wired", DeviceType::Mouse, AEROX9_WD, 3, 0xFFC0, 1),
    ss(0x1702, "SteelSeries Rival 100", DeviceType::Mouse, SteelSeriesProto::Rival100, 0),
    ss(0x170C, "SteelSeries Rival 100 DotA 2 Edition", DeviceType::Mouse, SteelSeriesProto::Rival100, 0),
    ss(0x1814, "SteelSeries Rival 105", DeviceType::Mouse, SteelSeriesProto::Rival100, 0),
    ss(0x1816, "SteelSeries Rival 106", DeviceType::Mouse, SteelSeriesProto::Rival100, 0),
    ss(0x1729, "SteelSeries Rival 110", DeviceType::Mouse, SteelSeriesProto::Rival100, 0),
    ss(0x1710, "SteelSeries Rival 300", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x1714, "Acer Predator Gaming Mouse (Rival 300)", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x1394, "SteelSeries Rival 300 CS:GO Fade Edition", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x1716, "SteelSeries Rival 300 CS:GO Fade Edition (stm32)", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x171A, "SteelSeries Rival 300 CS:GO Hyperbeast Edition", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x1392, "SteelSeries Rival 300 Dota 2 Edition", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x1718, "SteelSeries Rival 300 HP Omen Edition", DeviceType::Mouse, SteelSeriesProto::Rival300, 0),
    ss(0x1720, "SteelSeries Rival 310", DeviceType::Mouse, SteelSeriesProto::Sensei, 0),
    ss(0x171E, "SteelSeries Rival 310 CS:GO Howl Edition", DeviceType::Mouse, SteelSeriesProto::Sensei, 0),
    ss(0x1736, "SteelSeries Rival 310 PUBG Edition", DeviceType::Mouse, SteelSeriesProto::Sensei, 0),
    ss(0x1724, "SteelSeries Rival 600", DeviceType::Mouse, SteelSeriesProto::Rival600, 0),
    ss(0x172E, "SteelSeries Rival 600 Dota 2 Edition", DeviceType::Mouse, SteelSeriesProto::Rival600, 0),
    ss(0x172B, "SteelSeries Rival 650", DeviceType::Mouse, SteelSeriesProto::Rival650, 0),
    ss(0x1726, "SteelSeries Rival 650 Wireless", DeviceType::Mouse, SteelSeriesProto::Rival650, 0),
    ss(0x1700, "SteelSeries Rival 700", DeviceType::Mouse, SteelSeriesProto::Rival700, 0),
    ss(0x1730, "SteelSeries Rival 710", DeviceType::Mouse, SteelSeriesProto::Rival700, 0),
    ss(0x1824, "SteelSeries Rival 3 (Old Firmware)", DeviceType::Mouse, SteelSeriesProto::Rival3, 3),
    ss(0x184C, "SteelSeries Rival 3", DeviceType::Mouse, SteelSeriesProto::Rival3, 3),
    ss_ipu(0x1830, "SteelSeries Rival 3 Wireless", DeviceType::Mouse, RIVAL3_WL, 3, 0xFFC0, 1),
    ss_ipu(0x183C, "SteelSeries Rival 5", DeviceType::Mouse, SteelSeriesProto::Rival5, 0, 0xFFC0, 1),
    ss(0x1832, "SteelSeries Sensei TEN", DeviceType::Mouse, SteelSeriesProto::Sensei, 0),
    ss(0x1834, "SteelSeries Sensei TEN CS:GO Neon Rider Edition", DeviceType::Mouse, SteelSeriesProto::Sensei, 0),
    ss(0x1722, "SteelSeries Sensei 310", DeviceType::Mouse, SteelSeriesProto::Sensei, 0),
    // Headsets (4 regs)
    ss(0x1229, "SteelSeries Siberia 350", DeviceType::Headset, SteelSeriesProto::Siberia, 3),
    ss_ipu(0x12EC, "SteelSeries Arctis Nova 3", DeviceType::Headset, SteelSeriesProto::ArctisNova3, 4, 0xFFC0, 1),
    ss(0x1250, "SteelSeries Arctis 5", DeviceType::Headset, SteelSeriesProto::Arctis5, 5),
    ss(0x12AA, "SteelSeries Arctis 5", DeviceType::Headset, SteelSeriesProto::Arctis5, 5),
    // Mousemats (9 regs)
    ss(0x150A, "SteelSeries QCK Prism Cloth Medium", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x150D, "SteelSeries QCK Prism Cloth XL", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x151E, "SteelSeries QCK Prism Cloth XL Destiny Ed.", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x1520, "SteelSeries QCK Prism Cloth XL Destiny 2 Lightfall Ed.", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x1514, "SteelSeries QCK Prism Cloth XL CS:GO Neon Rider Ed.", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x151C, "SteelSeries QCK Prism Cloth XL CS:GO Neo Noir Ed.", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x1516, "SteelSeries QCK Prism Cloth 3XL", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x1518, "SteelSeries QCK Prism Cloth 4XL", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    ss(0x151A, "SteelSeries QCK Prism Cloth 5XL", DeviceType::Mousemat, SteelSeriesProto::QckMat, 0),
    // Keyboards (19 regs)
    ss(0x161A, "SteelSeries Apex 3", DeviceType::Keyboard, SteelSeriesProto::ApexTZone, 3),
    ss_ipu(0x1622, "SteelSeries Apex 3 TKL", DeviceType::Keyboard, SteelSeriesProto::Apex8Zone, 1, 0xFFC0, 1),
    ss(0x161C, "SteelSeries Apex 5", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 0, is_9: false, is_wireless: false }, 1),
    ss(0x1612, "SteelSeries Apex 7", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 0, is_9: false, is_wireless: false }, 1),
    ss(0x1618, "SteelSeries Apex 7 TKL", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 0, is_9: false, is_wireless: false }, 1),
    ss(0x1634, "SteelSeries Apex 9 TKL", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 1, is_9: true, is_wireless: false }, 1),
    ss(0x1620, "SteelSeries Apex 9 Mini", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 1, is_9: true, is_wireless: false }, 1),
    ss(0x1610, "SteelSeries Apex Pro", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 0, is_9: false, is_wireless: false }, 1),
    ss(0x1614, "SteelSeries Apex Pro TKL", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 0, is_9: false, is_wireless: false }, 1),
    ss(0x1628, "SteelSeries Apex Pro TKL 2023 Wired", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 1, is_9: false, is_wireless: false }, 1),
    ss_ipu(0x1630, "SteelSeries Apex Pro TKL 2023 Wireless", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 2, is_9: false, is_wireless: true }, 3, 0xFFC0, 1),
    ss_ipu(0x1632, "SteelSeries Apex Pro TKL 2023 Wireless", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 2, is_9: false, is_wireless: true }, 3, 0xFFC0, 1),
    ss(0x1642, "SteelSeries Apex Pro TKL Gen 3 Wired", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 2, is_9: false, is_wireless: false }, 1),
    ss_ipu(0x1644, "SteelSeries Apex Pro TKL Gen 3 Wireless", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 2, is_9: false, is_wireless: true }, 3, 0xFFC0, 1),
    ss_ipu(0x1646, "SteelSeries Apex Pro TKL Gen 3 Wireless", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 2, is_9: false, is_wireless: true }, 3, 0xFFC0, 1),
    ss(0x0616, "SteelSeries Apex M750", DeviceType::Keyboard, SteelSeriesProto::ApexM, 2),
    ss(0x1202, "SteelSeries Apex (OG)/Apex Fnatic", DeviceType::Keyboard, SteelSeriesProto::OldApex, 0),
    ss(0x1206, "SteelSeries Apex 350", DeviceType::Keyboard, SteelSeriesProto::OldApex, 0),
    ss(0x1640, "SteelSeries Apex Pro 3", DeviceType::Keyboard, SteelSeriesProto::Apex { generation: 0, is_9: false, is_wireless: false }, 1),
];

pub const STEELSERIES_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(STEELSERIES_VID), Some(0x1838)), (Some(STEELSERIES_VID), Some(0x183A)),
    (Some(STEELSERIES_VID), Some(0x1878)), (Some(STEELSERIES_VID), Some(0x187A)),
    (Some(STEELSERIES_VID), Some(0x1890)), (Some(STEELSERIES_VID), Some(0x1836)),
    (Some(STEELSERIES_VID), Some(0x1852)), (Some(STEELSERIES_VID), Some(0x1854)),
    (Some(STEELSERIES_VID), Some(0x185C)), (Some(STEELSERIES_VID), Some(0x185E)),
    (Some(STEELSERIES_VID), Some(0x1860)), (Some(STEELSERIES_VID), Some(0x1862)),
    (Some(STEELSERIES_VID), Some(0x1850)), (Some(STEELSERIES_VID), Some(0x1858)),
    (Some(STEELSERIES_VID), Some(0x185A)), (Some(STEELSERIES_VID), Some(0x1702)),
    (Some(STEELSERIES_VID), Some(0x170C)), (Some(STEELSERIES_VID), Some(0x1814)),
    (Some(STEELSERIES_VID), Some(0x1816)), (Some(STEELSERIES_VID), Some(0x1729)),
    (Some(STEELSERIES_VID), Some(0x1710)), (Some(STEELSERIES_VID), Some(0x1714)),
    (Some(STEELSERIES_VID), Some(0x1394)), (Some(STEELSERIES_VID), Some(0x1716)),
    (Some(STEELSERIES_VID), Some(0x171A)), (Some(STEELSERIES_VID), Some(0x1392)),
    (Some(STEELSERIES_VID), Some(0x1718)), (Some(STEELSERIES_VID), Some(0x1720)),
    (Some(STEELSERIES_VID), Some(0x171E)), (Some(STEELSERIES_VID), Some(0x1736)),
    (Some(STEELSERIES_VID), Some(0x1724)), (Some(STEELSERIES_VID), Some(0x172E)),
    (Some(STEELSERIES_VID), Some(0x172B)), (Some(STEELSERIES_VID), Some(0x1726)),
    (Some(STEELSERIES_VID), Some(0x1700)), (Some(STEELSERIES_VID), Some(0x1730)),
    (Some(STEELSERIES_VID), Some(0x1824)), (Some(STEELSERIES_VID), Some(0x184C)),
    (Some(STEELSERIES_VID), Some(0x1830)), (Some(STEELSERIES_VID), Some(0x183C)),
    (Some(STEELSERIES_VID), Some(0x1832)), (Some(STEELSERIES_VID), Some(0x1834)),
    (Some(STEELSERIES_VID), Some(0x1722)), (Some(STEELSERIES_VID), Some(0x1229)),
    (Some(STEELSERIES_VID), Some(0x12EC)), (Some(STEELSERIES_VID), Some(0x1250)),
    (Some(STEELSERIES_VID), Some(0x12AA)), (Some(STEELSERIES_VID), Some(0x150A)),
    (Some(STEELSERIES_VID), Some(0x150D)), (Some(STEELSERIES_VID), Some(0x151E)),
    (Some(STEELSERIES_VID), Some(0x1520)), (Some(STEELSERIES_VID), Some(0x1514)),
    (Some(STEELSERIES_VID), Some(0x151C)), (Some(STEELSERIES_VID), Some(0x1516)),
    (Some(STEELSERIES_VID), Some(0x1518)), (Some(STEELSERIES_VID), Some(0x151A)),
    (Some(STEELSERIES_VID), Some(0x161A)), (Some(STEELSERIES_VID), Some(0x1622)),
    (Some(STEELSERIES_VID), Some(0x161C)), (Some(STEELSERIES_VID), Some(0x1612)),
    (Some(STEELSERIES_VID), Some(0x1618)), (Some(STEELSERIES_VID), Some(0x1634)),
    (Some(STEELSERIES_VID), Some(0x1620)), (Some(STEELSERIES_VID), Some(0x1610)),
    (Some(STEELSERIES_VID), Some(0x1614)), (Some(STEELSERIES_VID), Some(0x1628)),
    (Some(STEELSERIES_VID), Some(0x1630)), (Some(STEELSERIES_VID), Some(0x1632)),
    (Some(STEELSERIES_VID), Some(0x1642)), (Some(STEELSERIES_VID), Some(0x1644)),
    (Some(STEELSERIES_VID), Some(0x1646)), (Some(STEELSERIES_VID), Some(0x0616)),
    (Some(STEELSERIES_VID), Some(0x1202)), (Some(STEELSERIES_VID), Some(0x1206)),
    (Some(STEELSERIES_VID), Some(0x1640)),
];

const APEX_KEYCODES: [u8; 112] = [
    41, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72,
    53, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 45, 46, 42, 73, 74, 75, 83, 84, 85, 86,
    43, 20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 49, 76, 77, 78, 95, 96, 97, 87,
    57, 4, 22, 7, 9, 10, 11, 13, 14, 15, 51, 52, 50, 40, 92, 93, 94,
    225, 100, 29, 27, 6, 25, 5, 17, 16, 54, 55, 56, 229, 82, 89, 90, 91, 88,
    224, 227, 226, 44, 230, 231, 240, 228, 80, 81, 79, 98, 99,
    0xEF, 0xF0, 0xF1, 0xF2, 0xF3, 0xF4,
];

const NOVA3_SPEED_MAP: [[u8; 2]; 10] = [
    [0x30, 0x75], [0x2E, 0x68], [0x2C, 0x5B], [0x20, 0x4E], [0x1E, 0x41],
    [0x1C, 0x34], [0x1A, 0x27], [0x0E, 0x1A], [0x0C, 0x0D], [0x94, 0x02],
];

pub struct SteelSeriesController {
    dev: Box<dyn HidTransport>,
    proto: SteelSeriesProto,
    state: ControllerState,
}

impl SteelSeriesController {
    pub fn open_for_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let spec = STEELSERIES_SPECS
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported SteelSeries PID 0x{pid:04X}"))?;
        Self::open(dev, spec, location)
    }

    fn open(dev: Box<dyn HidTransport>, spec: &SteelSeriesSpec, location: String) -> Result<Self> {
        let mut fw = String::new();
        match spec.proto {
            SteelSeriesProto::Aerox3 | SteelSeriesProto::Aerox5 | SteelSeriesProto::AeroxWireless { .. } => {
                let mut init = [0u8; 65];
                init[1] = 0x2D;
                let _ = dev.send_feature_report(&init);
                let mut req = [0u8; 65];
                req[1] = 0x90;
                let _ = dev.send_feature_report(&req);
                let mut resp = [0u8; 65];
                if let Ok(n) = dev.read_timeout(&mut resp, 50)
                    && n > 1 && resp[0] == 0x90
                {
                    fw = String::from_utf8_lossy(&resp[1..n.min(17)]).trim_end_matches('\0').to_string();
                }
            }
            SteelSeriesProto::Apex { generation, .. } => {
                if generation >= 2 {
                    let mut init = [0u8; 65];
                    init[1] = 0x4B;
                    let _ = dev.send_feature_report(&init);
                }
            }
            SteelSeriesProto::ApexM => {
                let mut p1 = [0u8; 513];
                p1[4] = 0x01;
                p1[6] = 0x85;
                let _ = dev.send_feature_report(&p1);
                let mut p2 = [0u8; 513];
                p2[4] = 0x03;
                p2[5] = 0x01;
                p2[7] = 0xFF;
                let _ = dev.send_feature_report(&p2);
                let _ = dev.send_feature_report(&p1);
            }
            _ => {}
        }

        let (zones, leds, modes) = build_zones_leds_modes(spec.proto);
        let count = leds.len();
        let state = ControllerState {
            name: spec.name.into(),
            vendor: "SteelSeries".into(),
            description: format!("SteelSeries HID Device ({:?})", spec.proto),
            version: fw,
            location,
            device_type: spec.device_type,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; count],
            ..Default::default()
        };
        info!("Initialized {} ({count} LEDs)", state.name);
        Ok(Self {
            dev,
            proto: spec.proto,
            state,
        })
    }

    fn write_aerox_wl(&self, mut buf: Vec<u8>, is_wireless: bool) -> Result<()> {
        if is_wireless && buf.len() > 1 {
            buf[1] |= 0x40;
        }
        self.dev.write(&buf)?;
        if is_wireless {
            let mut resp = vec![0u8; buf.len()];
            let _ = self.dev.read_timeout(&mut resp, 50);
        }
        Ok(())
    }

    fn nova3_send_zone(&self, zone_id: usize, mode: &Mode, color: RgbColor) -> Result<()> {
        let flag_byte = if zone_id == 0 { 0x01u8 } else { 0x00 };
        let sel_byte = if zone_id == 0 { 0x02u8 } else { 0x01 };
        let apply_cmd = if zone_id == 0 { 0x09u8 } else { 0xA3 };

        if mode.value == 0x00 {
            let mut sel = [0u8; 64];
            sel[0] = 0x06;
            sel[1] = 0xA5;
            sel[2] = sel_byte;
            sel[3] = 0x00;
            self.dev.write(&sel)?;
            let mut app = [0u8; 64];
            app[0] = 0x06;
            app[1] = apply_cmd;
            self.dev.write(&app)?;
            return Ok(());
        }

        let mut pkt = vec![0u8; 521];
        pkt[0] = 0x06;
        pkt[1] = 0xAA;
        pkt[2] = flag_byte;
        pkt[0x15] = 0x55;
        pkt[0x17] = 0x96;
        let sp_idx = mode.speed.clamp(1, 10) as usize - 1;
        let [s0, s1] = NOVA3_SPEED_MAP[sp_idx];

        match mode.value {
            0x01 => {
                pkt[0x0D] = 0x98;
                pkt[0x0E] = 0x3A;
                pkt[0x1D] = 0x01;
                pkt[0x25] = 0x02;
                pkt[0x2D] = color.r();
                pkt[0x2E] = color.g();
                pkt[0x2F] = color.b();
                pkt[0x30] = 0xFF;
            }
            0x02 => {
                pkt[0x0D] = s0;
                pkt[0x0E] = s1;
                pkt[0x25] = 0x03;
                pkt[0x29] = color.r();
                pkt[0x2A] = color.g();
                pkt[0x2B] = color.b();
                pkt[0x30] = 0x7F;
                pkt[0x31] = color.r();
                pkt[0x32] = color.g();
                pkt[0x33] = color.b();
                pkt[0x34] = 0x7F;
            }
            0x03 => {
                pkt[0x0D] = s0;
                pkt[0x0E] = s1;
                pkt[0x25] = 0x07;
                const RAINBOW: [u8; 31] = [
                    0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x2B, 0x00, 0xFF, 0x00, 0x2B, 0x00,
                    0xFF, 0xFF, 0x2B, 0x00, 0x00, 0xFF, 0x2B, 0xFF, 0x00, 0xFF, 0x2B, 0xFF, 0x00, 0x00, 0x26,
                ];
                pkt[0x26..0x45].copy_from_slice(&RAINBOW);
            }
            0x04 => {
                pkt[0x0D] = s0;
                pkt[0x0E] = s1;
                pkt[0x25] = 0x03;
                const ORANGE: [u8; 15] = [0xFF, 0xEA, 0x00, 0xFF, 0xEA, 0x00, 0x00, 0xFF, 0x4D, 0x00, 0x7F, 0xFF, 0xEA, 0x00, 0x7F];
                pkt[0x26..0x35].copy_from_slice(&ORANGE);
            }
            _ => {
                pkt[0x0D] = s0;
                pkt[0x0E] = s1;
                pkt[0x25] = 0x03;
                const BLUE: [u8; 15] = [0x8C, 0x00, 0xFF, 0x8C, 0x00, 0xFF, 0x00, 0x3B, 0xD1, 0xFF, 0x7F, 0x8C, 0x00, 0xFF, 0x7F];
                pkt[0x26..0x35].copy_from_slice(&BLUE);
            }
        }
        self.dev.write(&pkt)?;
        let mut sel = [0u8; 64];
        sel[0] = 0x06;
        sel[1] = 0xA5;
        sel[2] = sel_byte;
        sel[3] = 0x0A;
        self.dev.write(&sel)?;
        let mut app = [0u8; 64];
        app[0] = 0x06;
        app[1] = apply_cmd;
        self.dev.write(&app)?;
        Ok(())
    }
}

fn build_zones_leds_modes(proto: SteelSeriesProto) -> (Vec<Zone>, Vec<Led>, Vec<Mode>) {
    let mk_single = |names: &[(&str, u32)]| -> (Vec<Zone>, Vec<Led>) {
        let zones = names
            .iter()
            .enumerate()
            .map(|(i, &(n, _))| Zone {
                name: n.into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            })
            .collect();
        let leds = names
            .iter()
            .map(|&(n, v)| Led {
                name: n.into(),
                value: v,
            })
            .collect();
        (zones, leds)
    };
    let mk_direct = |flags: ModeFlags, b_max: u32| Mode {
        name: "Direct".into(),
        value: 0x04,
        flags,
        brightness_min: 0,
        brightness_max: b_max,
        brightness: b_max,
        color_mode: ModeColorMode::PerLed,
        ..Default::default()
    };

    match proto {
        SteelSeriesProto::Rival100 => {
            let (z, l) = mk_single(&[("Logo", 0)]);
            (z, l, vec![
                Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Pulsate".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, speed_min: 2, speed_max: 4, speed: 3, color_mode: ModeColorMode::PerLed, ..Default::default() },
            ])
        }
        SteelSeriesProto::Rival300 | SteelSeriesProto::Rival700 => {
            let (z, l) = mk_single(&[("Logo", 0), ("Scroll Wheel", 1)]);
            (z, l, vec![
                Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Pulsate".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, speed_min: 2, speed_max: 4, speed: 3, color_mode: ModeColorMode::PerLed, ..Default::default() },
            ])
        }
        SteelSeriesProto::Rival600 => {
            let zones = vec![
                Zone { name: "Logo".into(), zone_type: ZoneType::Single, start_idx: 0, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                Zone { name: "Scroll Wheel".into(), zone_type: ZoneType::Single, start_idx: 1, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                Zone { name: "Mouse".into(), zone_type: ZoneType::Linear, start_idx: 2, leds_count: 6, leds_min: 6, leds_max: 6, ..Default::default() },
            ];
            let leds = [("Logo", 1u32), ("Scroll Wheel", 0), ("Left top", 2), ("Left mid", 4), ("Left bottom", 6), ("Right top", 3), ("Right mid", 5), ("Right bottom", 7)]
                .into_iter().map(|(n, v)| Led { name: n.into(), value: v }).collect();
            (zones, leds, vec![Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
        SteelSeriesProto::Rival650 => {
            let zones = vec![
                Zone { name: "Logo".into(), zone_type: ZoneType::Single, start_idx: 0, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                Zone { name: "Scroll Wheel".into(), zone_type: ZoneType::Single, start_idx: 1, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                Zone { name: "Mouse".into(), zone_type: ZoneType::Linear, start_idx: 2, leds_count: 6, leds_min: 6, leds_max: 6, ..Default::default() },
            ];
            let leds = [("Logo", 0x11u32), ("Scroll Wheel", 0x10), ("Left 1", 0x12), ("Left 2", 0x14), ("Left 3", 0x16), ("Right 1", 0x13), ("Right 2", 0x15), ("Right 3", 0x17)]
                .into_iter().map(|(n, v)| Led { name: n.into(), value: v }).collect();
            (zones, leds, vec![Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
        SteelSeriesProto::Rival3 => {
            let (z, l) = mk_single(&[("Front", 1), ("Middle", 2), ("Rear", 3), ("Logo", 4)]);
            (z, l, vec![
                mk_direct(ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, 0x64),
                Mode { name: "Breathing".into(), value: 0x03, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_min: 0, speed_max: 2, speed: 1, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Spectrum Cycle".into(), value: 0x00, flags: ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Rainbow Breathing".into(), value: 0x05, flags: ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
            ])
        }
        SteelSeriesProto::Rival5 => {
            let zones = vec![Zone { name: "Whole Mouse".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 10, leds_min: 10, leds_max: 10, ..Default::default() }];
            let leds = ["Scroll Wheel", "Body Left 1", "Body Right 1", "Body Left 2", "Body Right 2", "Body Left 3", "Body Right 3", "Body Left 4", "Body Right 4", "Logo"]
                .into_iter().enumerate().map(|(i, n)| Led { name: n.into(), value: i as u32 }).collect();
            (zones, leds, vec![
                mk_direct(ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, 0x64),
                Mode { name: "Reactive".into(), value: 0x07, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                Mode { name: "Rainbow".into(), value: 0x08, flags: ModeFlags::HAS_BRIGHTNESS, brightness_min: 0, brightness_max: 0x64, brightness: 0x64, color_mode: ModeColorMode::None, ..Default::default() },
            ])
        }
        SteelSeriesProto::Aerox3 => {
            let (z, l) = mk_single(&[("Front", 0), ("Middle", 1), ("Rear", 2)]);
            (z, l, vec![mk_direct(ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, 0x64)])
        }
        SteelSeriesProto::Aerox5 => {
            let (z, l) = mk_single(&[("Front", 0), ("Middle", 1), ("Rear", 2), ("Reactive", 3)]);
            (z, l, vec![mk_direct(ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, 0x64)])
        }
        SteelSeriesProto::AeroxWireless { reactive, is_rival3_wl, .. } => {
            if is_rival3_wl {
                let (z, l) = mk_single(&[("Scroll Wheel", 1)]);
                (z, l, vec![mk_direct(ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, 0x64)])
            } else {
                let names: &[(&str, u32)] = if reactive {
                    &[("Front", 0), ("Middle", 1), ("Rear", 2), ("Reactive", 3)]
                } else {
                    &[("Front", 0), ("Middle", 1), ("Rear", 2)]
                };
                let (z, l) = mk_single(names);
                (z, l, vec![
                    mk_direct(ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, 0x64),
                    Mode { name: "Rainbow Breathing".into(), value: 0x05, flags: ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
                ])
            }
        }
        SteelSeriesProto::Sensei => {
            let (z, l) = mk_single(&[("Logo", 0), ("Scroll Wheel", 1)]);
            (z, l, vec![
                Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Breathing".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, speed_min: 2, speed_max: 4, speed: 3, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Rainbow".into(), value: 0x02, flags: ModeFlags::HAS_SPEED, speed_min: 5, speed_max: 7, speed: 6, color_mode: ModeColorMode::None, ..Default::default() },
            ])
        }
        SteelSeriesProto::Siberia => {
            let (z, l) = mk_single(&[("Headset", 0)]);
            (z, l, vec![Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
        SteelSeriesProto::Arctis5 => {
            let (z, l) = mk_single(&[("Left", 0), ("Right", 1)]);
            (z, l, vec![Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
        SteelSeriesProto::ArctisNova3 => {
            let zones = vec![Zone { name: "Nova 3".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 2, leds_min: 2, leds_max: 2, ..Default::default() }];
            let leds = vec![Led { name: "Right".into(), value: 0 }, Led { name: "Left".into(), value: 1 }];
            let modes = vec![
                Mode { name: "Direct".into(), value: 0x01, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Off".into(), value: 0x00, flags: ModeFlags::empty(), color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Breathe".into(), value: 0x02, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_min: 1, speed_max: 10, speed: 9, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Color Shift - Rainbow".into(), value: 0x03, flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_min: 1, speed_max: 10, speed: 6, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Color Shift - Heat Orange".into(), value: 0x04, flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_min: 1, speed_max: 10, speed: 6, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Color Shift - Frost Blue".into(), value: 0x05, flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_min: 1, speed_max: 10, speed: 6, color_mode: ModeColorMode::None, ..Default::default() },
            ];
            (zones, leds, modes)
        }
        SteelSeriesProto::QckMat => {
            let zones = vec![Zone { name: "Mousemat".into(), zone_type: ZoneType::Single, start_idx: 0, leds_count: 2, leds_min: 2, leds_max: 2, ..Default::default() }];
            let leds = vec![Led { name: "Mat Bottom LED".into(), value: 0 }, Led { name: "Mat Top LED".into(), value: 1 }];
            (zones, leds, vec![Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
        SteelSeriesProto::Apex { .. } | SteelSeriesProto::ApexM => {
            let map: Vec<u32> = (0..112).chain(std::iter::repeat(u32::MAX).take(6 * 22 - 112)).collect();
            let zones = vec![Zone {
                name: "Keyboard".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: 112,
                leds_min: 112,
                leds_max: 112,
                matrix_map: Some(MatrixMap { height: 6, width: 22, map }),
                ..Default::default()
            }];
            let leds = APEX_KEYCODES.iter().enumerate().map(|(i, &k)| Led { name: format!("Key {}", i + 1), value: k as u32 }).collect();
            (zones, leds, vec![
                Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Onboard".into(), value: 1, flags: ModeFlags::HAS_BRIGHTNESS, brightness_min: 0, brightness_max: 10, brightness: 10, color_mode: ModeColorMode::None, ..Default::default() },
            ])
        }
        SteelSeriesProto::ApexTZone => {
            let zones = vec![Zone { name: "Keyboard".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 10, leds_min: 10, leds_max: 10, ..Default::default() }];
            let leds = (0..10).map(|i| Led { name: format!("LED {i}"), value: i }).collect();
            (zones, leds, vec![Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_min: 0, brightness_max: 0x64, brightness: 0x64, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
        SteelSeriesProto::Apex8Zone => {
            let zones = vec![Zone { name: "Keyboard".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 8, leds_min: 8, leds_max: 8, ..Default::default() }];
            let leds = (0..8).map(|i| Led { name: format!("LED {i}"), value: i }).collect();
            (zones, leds, vec![
                Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, brightness_min: 0, brightness_max: 0x10, brightness: 0x10, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Rainbow Wave".into(), value: 1, flags: ModeFlags::HAS_BRIGHTNESS, brightness_min: 0, brightness_max: 0x10, brightness: 0x10, color_mode: ModeColorMode::None, ..Default::default() },
            ])
        }
        SteelSeriesProto::OldApex => {
            let zones = ["QWERTY", "TenKey", "FunctionKeys", "MXKeys", "Logo"].into_iter().enumerate()
                .map(|(i, n)| Zone { name: n.into(), zone_type: ZoneType::Linear, start_idx: i, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() }).collect();
            let leds = ["QWERTY", "TenKey", "FunctionKeys", "MXKeys", "Logo"].into_iter().enumerate()
                .map(|(i, n)| Led { name: n.into(), value: i as u32 }).collect();
            (zones, leds, vec![Mode { name: "Direct".into(), value: 0x08, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() }])
        }
    }
}

impl RgbController for SteelSeriesController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.proto {
            SteelSeriesProto::Rival100 => {
                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                self.dev.write(&[0x00, 0x05, 0x00, c.r(), c.g(), c.b(), 0, 0, 0, 0])?;
            }
            SteelSeriesProto::Rival300 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    self.dev.write(&[0x00, 0x08, (i + 1) as u8, c.r(), c.g(), c.b(), 0, 0, 0, 0])?;
                }
            }
            SteelSeriesProto::Rival600 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let zone_id = self.state.leds[i].value as u8;
                    self.dev.write(&[0x1C, 0x27, 0x00, 1u8 << zone_id, c.r(), c.g(), c.b()])?;
                }
            }
            SteelSeriesProto::Rival650 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let zone_id = self.state.leds[i].value as u8;
                    let mut p1 = [0u8; 61];
                    p1[1] = 0x03; p1[5] = 0x30; p1[7] = 0x10; p1[8] = 0x27; p1[0x17] = 0x01;
                    p1[0x1F] = 0x04; p1[0x20] = c.r(); p1[0x21] = c.g(); p1[0x22] = c.b();
                    p1[0x23] = 0xFF; p1[0x28] = 0xFF; p1[0x2A] = 0x54; p1[0x2D] = 0xFF;
                    p1[0x2E] = 0x54; p1[0x2F] = c.r(); p1[0x30] = c.g(); p1[0x31] = c.b(); p1[0x32] = 0x56;
                    self.dev.write(&p1)?;
                    let mut p2 = [0u8; 61];
                    p2[1] = 0x03; p2[3] = 0x30; p2[5] = 0x2C;
                    self.dev.write(&p2)?;
                    let mut p3 = [0u8; 61];
                    p3[1] = 0x05; p3[3] = zone_id; p3[4] = 0xFF; p3[9] = 0x5C;
                    self.dev.write(&p3)?;
                    let mut p4 = [0u8; 61];
                    p4[1] = 0x1C; p4[3] = 0x55; p4[5] = 0x46;
                    self.dev.write(&p4)?;
                }
            }
            SteelSeriesProto::Rival700 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let mut pkt = [0u8; 579];
                    pkt[1] = 0x05;
                    pkt[3] = i as u8;
                    pkt[4] = c.r();
                    pkt[5] = c.g();
                    pkt[6] = c.b();
                    pkt[0x0C] = i as u8;
                    pkt[0x0D] = 0x01;
                    self.dev.send_feature_report(&pkt)?;
                }
            }
            SteelSeriesProto::Rival3 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let zid = self.state.leds[i].value as u8;
                    self.dev.write(&[0x00, 0x05, 0x00, zid, c.r(), c.g(), c.b(), mode.brightness as u8])?;
                }
            }
            SteelSeriesProto::Rival5 => {
                let br_val = match mode.brightness {
                    88.. => 0x64,
                    63.. => 0x32,
                    38.. => 0x19,
                    13.. => 0x0C,
                    _ => 0x00,
                };
                let mut br = [0u8; 64];
                br[1] = 0x23;
                br[2] = br_val;
                self.dev.send_feature_report(&br)?;
                if mode.value == 0x04 {
                    let mut pkt = [0u8; 64];
                    pkt[1] = 0x21;
                    pkt[2] = 0xFF;
                    pkt[3] = 0x03;
                    for (i, c) in self.state.colors.iter().take(10).enumerate() {
                        pkt[4 + i * 3] = c.r();
                        pkt[5 + i * 3] = c.g();
                        pkt[6 + i * 3] = c.b();
                    }
                    self.dev.send_feature_report(&pkt)?;
                } else if mode.value == 0x07 {
                    let c = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
                    let mut pkt = [0u8; 64];
                    pkt[1] = 0x26; pkt[2] = 0x01;
                    pkt[4] = c.r(); pkt[5] = c.g(); pkt[6] = c.b();
                    self.dev.send_feature_report(&pkt)?;
                } else {
                    let mut pkt = [0u8; 64];
                    pkt[1] = 0x22; pkt[2] = 0xFF; pkt[3] = 0x03;
                    self.dev.send_feature_report(&pkt)?;
                }
            }
            SteelSeriesProto::Aerox3 => {
                let mut br = [0u8; 65];
                br[1] = 0x23;
                br[2] = mode.brightness as u8;
                self.dev.write(&br)?;
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let mut pkt = [0u8; 65];
                    pkt[1] = 0x21;
                    pkt[2] = 1u8 << i;
                    pkt[3 + i * 3] = c.r();
                    pkt[4 + i * 3] = c.g();
                    pkt[5 + i * 3] = c.b();
                    self.dev.write(&pkt)?;
                }
            }
            SteelSeriesProto::Aerox5 => {
                let mut br = [0u8; 65];
                br[1] = 0x23;
                br[2] = mode.brightness as u8;
                self.dev.write(&br)?;
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let mut pkt = [0u8; 65];
                    if i < 3 {
                        pkt[1] = 0x21;
                        pkt[2] = 1u8 << i;
                        pkt[3 + i * 3] = c.r();
                        pkt[4 + i * 3] = c.g();
                        pkt[5 + i * 3] = c.b();
                    } else {
                        pkt[1] = 0x26;
                        pkt[2] = 0x01;
                        pkt[4] = c.r();
                        pkt[5] = c.g();
                        pkt[6] = c.b();
                    }
                    self.dev.write(&pkt)?;
                }
            }
            SteelSeriesProto::AeroxWireless { is_wireless, is_rival3_wl, .. } => {
                if !is_rival3_wl {
                    let mut br = vec![0u8; 64];
                    br[1] = 0x23;
                    br[2] = (mode.brightness / 10) as u8;
                    self.write_aerox_wl(br, is_wireless)?;
                }
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let zid = self.state.leds[i].value as u8;
                    let mut pkt = vec![0u8; 64];
                    if is_rival3_wl {
                        pkt[1] = 0x13;
                        pkt[2] = zid;
                        pkt[3] = c.r();
                        pkt[4] = c.g();
                        pkt[5] = c.b();
                    } else if zid == 3 {
                        pkt[1] = 0x26;
                        pkt[2] = 0x01;
                        pkt[4] = c.r();
                        pkt[5] = c.g();
                        pkt[6] = c.b();
                    } else {
                        pkt[1] = 0x21;
                        pkt[2] = 0x01;
                        pkt[3] = zid;
                        pkt[4] = c.r();
                        pkt[5] = c.g();
                        pkt[6] = c.b();
                    }
                    self.write_aerox_wl(pkt, is_wireless)?;
                }
            }
            SteelSeriesProto::Sensei => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let mut pkt = [0u8; 66];
                    pkt[1] = 0x5B;
                    pkt[3] = i as u8;
                    pkt[0x14] = 0x01;
                    pkt[0x1C] = 0x01;
                    pkt[0x1D] = c.r(); pkt[0x1E] = c.g(); pkt[0x1F] = c.b();
                    pkt[0x20] = c.r(); pkt[0x21] = c.g(); pkt[0x22] = c.b();
                    self.dev.write(&pkt)?;
                }
            }
            SteelSeriesProto::Siberia => {
                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                self.dev.write(&[0x01, 0x00, 0x95, 2, 0x80, 0xBF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])?;
                self.dev.write(&[0x01, 0x00, 0x80, 2, 0x52, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])?;
                self.dev.write(&[0x01, 0x00, 0x83, 3, c.r(), c.g(), c.b(), 0, 0, 0, 0, 0, 0, 0, 0, 0])?;
                self.dev.write(&[0x01, 0x00, 0x93, 2, 0x03, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])?;
            }
            SteelSeriesProto::Arctis5 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    let mut p1 = [0u8; 37]; p1[0] = 0x06; p1[1] = 0x81; p1[2] = 0x43; p1[3] = 0x01; p1[4] = 0x22;
                    let mut p2 = [0u8; 37]; p2[0] = 0x06; p2[1] = 0x81; p2[2] = 0x43; p2[3] = 0x01; p2[4] = 0x23;
                    let mut p3 = [0u8; 37]; p3[0] = 0x06; p3[1] = 0x8A; p3[2] = 0x42; p3[4] = 0x20; p3[5] = 0x41;
                    p3[7] = c.r(); p3[8] = c.g(); p3[9] = c.b(); p3[10] = 0xFF; p3[11] = 0x32; p3[12] = 0xC8; p3[13] = 0xC8;
                    let mut p4 = [0u8; 37]; p4[0] = 0x06; p4[1] = 0x8A; p4[2] = 0x42; p4[4] = 0x20; p4[5] = 0x41; p4[6] = 0x08; p4[7] = i as u8; p4[8] = 0x01;
                    let mut p5 = [0u8; 37]; p5[0] = 0x06; p5[1] = 0x8A; p5[2] = 0x42; p5[4] = 0x20; p5[5] = 0x60; p5[6] = i as u8;
                    let mut p6 = [0u8; 37]; p6[0] = 0x06; p6[1] = 0x8A; p6[2] = 0x42; p6[4] = 0x20; p6[5] = 0x05;
                    for p in [&p1, &p2, &p3, &p4, &p5, &p6] {
                        self.dev.write(p)?;
                    }
                }
            }
            SteelSeriesProto::ArctisNova3 => {
                for (i, &c) in self.state.colors.iter().enumerate() {
                    self.nova3_send_zone(i, &mode, c)?;
                }
            }
            SteelSeriesProto::QckMat => {
                let c0 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let c1 = self.state.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
                let mut pkt = [0u8; 525];
                pkt[1] = 0x0E; pkt[3] = 0x02;
                pkt[5] = c0.r(); pkt[6] = c0.g(); pkt[7] = c0.b(); pkt[8] = 0xFF; pkt[9] = 0x32; pkt[10] = 0xC8; pkt[14] = 0x01;
                pkt[17] = c1.r(); pkt[18] = c1.g(); pkt[19] = c1.b(); pkt[20] = 0xFF; pkt[21] = 0x32; pkt[22] = 0xC8; pkt[25] = 0x01; pkt[26] = 0x01; pkt[28] = 0x01;
                self.dev.send_feature_report(&pkt)?;
                let mut commit = [0u8; 65];
                commit[1] = 0x0D;
                self.dev.write(&commit)?;
            }
            SteelSeriesProto::Apex { generation, is_9, is_wireless } => {
                if mode.value == 1 {
                    return Ok(());
                }
                let pkt_len = if is_9 { 513 } else { 643 };
                let mut pkt = vec![0u8; pkt_len];
                pkt[1] = if is_wireless { 0x61 } else if generation >= 1 { 0x40 } else { 0x3A };
                let num_keys = self.state.colors.len().min(112);
                pkt[2] = num_keys as u8;
                for i in 0..num_keys {
                    let c = self.state.colors[i];
                    pkt[i * 4 + 3] = self.state.leds[i].value as u8;
                    pkt[i * 4 + 4] = c.r();
                    pkt[i * 4 + 5] = c.g();
                    pkt[i * 4 + 6] = c.b();
                }
                self.dev.send_feature_report(&pkt)?;
            }
            SteelSeriesProto::ApexM => {
                let mut pkt = [0u8; 513];
                pkt[3] = 0x01; pkt[4] = 0x8E; pkt[5] = 0x01; pkt[6] = 0x03; pkt[7] = 0x06; pkt[8] = 0x16;
                for i in 0..132 {
                    let (r, g, b) = if i < self.state.colors.len() {
                        let c = self.state.colors[i];
                        (c.r(), c.g(), c.b())
                    } else {
                        (0xFF, 0x32, 0x00)
                    };
                    pkt[9 + i * 3] = r;
                    pkt[10 + i * 3] = g;
                    pkt[11 + i * 3] = b;
                }
                self.dev.send_feature_report(&pkt)?;
            }
            SteelSeriesProto::ApexTZone => {
                let mut br = [0u8; 33];
                br[1] = 0x0A; br[3] = mode.brightness as u8;
                self.dev.write(&br)?;
                let mut pkt = [0u8; 33];
                pkt[1] = 0x0B;
                for (i, c) in self.state.colors.iter().take(10).enumerate() {
                    pkt[3 + i * 3] = c.r();
                    pkt[4 + i * 3] = c.g();
                    pkt[5 + i * 3] = c.b();
                }
                self.dev.write(&pkt)?;
            }
            SteelSeriesProto::Apex8Zone => {
                let mut pkt = [0u8; 65];
                pkt[1] = 0x21 + (mode.value as u8);
                pkt[2] = 0xFF;
                for (i, c) in self.state.colors.iter().take(8).enumerate() {
                    pkt[3 + i * 3] = c.r();
                    pkt[4 + i * 3] = c.g();
                    pkt[5 + i * 3] = c.b();
                }
                self.dev.write(&pkt)?;
            }
            SteelSeriesProto::OldApex => {
                let mut pkt = [0u8; 33];
                pkt[1] = 0x07;
                for (i, c) in self.state.colors.iter().take(5).enumerate() {
                    pkt[3 + i * 4] = c.r();
                    pkt[4 + i * 4] = c.g();
                    pkt[5 + i * 4] = c.b();
                    pkt[6 + i * 4] = 0x08;
                }
                self.dev.write(&pkt)?;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.proto {
            SteelSeriesProto::Rival100 => {
                let eff = if mode.value == 0 { 0x01 } else { mode.speed as u8 };
                self.dev.write(&[0x00, 0x07, 0x00, eff, 0, 0, 0, 0, 0, 0])?;
            }
            SteelSeriesProto::Rival300 => {
                let eff = if mode.value == 0 { 0x01 } else { mode.speed as u8 };
                for i in 0..self.state.colors.len() {
                    self.dev.write(&[0x00, 0x07, (i + 1) as u8, eff, 0, 0, 0, 0, 0, 0])?;
                }
            }
            SteelSeriesProto::Rival3 => {
                let eff = (mode.value - mode.speed as i32) as u8;
                self.dev.write(&[0x00, 0x06, 0x00, eff])?;
            }
            SteelSeriesProto::AeroxWireless { is_wireless, is_rival3_wl: false, .. } if mode.value == 0x05 => {
                let mut pkt = vec![0u8; 64];
                pkt[1] = 0x22;
                pkt[2] = 0xFF;
                self.write_aerox_wl(pkt, is_wireless)?;
            }
            SteelSeriesProto::Apex { generation, .. } if mode.value == 1 => {
                let mut pkt = [0u8; 65];
                pkt[1] = if generation >= 2 { 0x41 } else { 0x3B };
                self.dev.write(&pkt)?;
                return Ok(());
            }
            SteelSeriesProto::Apex8Zone => {
                let mut br = [0u8; 65];
                br[1] = 0x23;
                br[2] = mode.brightness as u8;
                self.dev.write(&br)?;
            }
            _ => {}
        }
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        match self.proto {
            SteelSeriesProto::Rival100
            | SteelSeriesProto::Rival300
            | SteelSeriesProto::Rival600
            | SteelSeriesProto::Rival650
            | SteelSeriesProto::Rival700
            | SteelSeriesProto::Rival3 => {
                self.dev.write(&[0x00, 0x09, 0, 0, 0, 0, 0, 0, 0, 0])?;
            }
            SteelSeriesProto::Aerox3 | SteelSeriesProto::Aerox5 => {
                let mut pkt = [0u8; 65];
                pkt[1] = 0x11;
                self.dev.write(&pkt)?;
            }
            SteelSeriesProto::AeroxWireless { is_wireless, is_rival3_wl: false, .. } => {
                let mut pkt = vec![0u8; 64];
                pkt[1] = 0x11;
                self.write_aerox_wl(pkt, is_wireless)?;
            }
            SteelSeriesProto::ArctisNova3 => {
                for z in 0..2 {
                    let mut app = [0u8; 64];
                    app[0] = 0x06;
                    app[1] = if z == 0 { 0x09 } else { 0xA3 };
                    self.dev.write(&app)?;
                }
            }
            SteelSeriesProto::ApexTZone => {
                let mut p1 = [0u8; 33]; p1[1] = 0x06; p1[3] = 0x08;
                let mut p2 = [0u8; 33]; p2[1] = 0x09;
                self.dev.write(&p1)?;
                self.dev.write(&p2)?;
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn match_steelseries(info: &HidDeviceInfo) -> Option<(&'static str, SteelSeriesProto)> {
    if info.vendor_id != STEELSERIES_VID {
        return None;
    }
    STEELSERIES_SPECS.iter().find_map(|s| {
        if s.pid != info.product_id {
            return None;
        }
        if info.interface_number != -1 && info.interface_number != s.iface {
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
        Some((s.name, s.proto))
    })
}

pub fn detect_steelseries(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != STEELSERIES_VID {
            continue;
        }
        let Some(spec) = STEELSERIES_SPECS.iter().find(|s| {
            s.pid == info.product_id
                && (info.interface_number == -1 || info.interface_number == s.iface)
                && s.usage_page.is_none_or(|up| info.usage_page == 0 || info.usage_page == up)
                && s.usage.is_none_or(|u| info.usage == 0 || info.usage == u)
        }) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match SteelSeriesController::open(Box::new(dev), spec, format!("HID: {}", info.path_str)) {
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

    fn mk_info(pid: u16, iface: i32, up: u16, u: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: STEELSERIES_VID,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "SteelSeries".into(),
            product_string: "SteelSeries".into(),
            interface_number: iface,
            usage_page: up,
            usage: u,
        }
    }

    #[test]
    fn matches_all_steelseries_categories() {
        assert_eq!(STEELSERIES_SPECS.len(), 75);
        assert!(match_steelseries(&mk_info(0x1838, 3, 0xFFC0, 1)).is_some()); // Aerox 3 WL
        assert!(match_steelseries(&mk_info(0x1824, 3, 0, 0)).is_some()); // Rival 3
        assert!(match_steelseries(&mk_info(0x1610, 1, 0, 0)).is_some()); // Apex Pro
        assert!(match_steelseries(&mk_info(0x12EC, 4, 0xFFC0, 1)).is_some()); // Arctis Nova 3
        assert!(match_steelseries(&mk_info(0x150D, 0, 0, 0)).is_some()); // QcK Prism
        assert!(match_steelseries(&mk_info(0x1229, 3, 0, 0)).is_some()); // Siberia 350
        assert!(match_steelseries(&mk_info(0x1838, 0, 0xFFC0, 1)).is_none()); // wrong iface
    }

    #[test]
    fn rival3_apex_nova3_qck_packet_framing() {
        // Rival 3
        let mock = MockHidTransport::new();
        let mut r3 = SteelSeriesController::open_for_pid(Box::new(mock.clone()), 0x184C, "HID: 0".into()).unwrap();
        assert_eq!(r3.state().zones.len(), 4);
        r3.state_mut().set_led(0, RgbColor::from_rgb(0x11, 0x22, 0x33)).unwrap();
        r3.device_update_leds().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 4);
        assert_eq!(w[0], vec![0x00, 0x05, 0x00, 0x01, 0x11, 0x22, 0x33, 0x64]);

        // Apex Pro
        let mock2 = MockHidTransport::new();
        let mut apex = SteelSeriesController::open_for_pid(Box::new(mock2.clone()), 0x1610, "HID: 1".into()).unwrap();
        assert_eq!(apex.state().colors.len(), 112);
        apex.state_mut().set_led(0, RgbColor::RED).unwrap();
        apex.device_update_leds().unwrap();
        let f = mock2.feature_reports_sent();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].len(), 643);
        assert_eq!(&f[0][..7], &[0x00, 0x3A, 112, 41, 0xFF, 0x00, 0x00]);

        // QcK Prism
        let mock3 = MockHidTransport::new();
        let mut qck = SteelSeriesController::open_for_pid(Box::new(mock3.clone()), 0x150D, "HID: 2".into()).unwrap();
        qck.state_mut().set_led(0, RgbColor::from_rgb(1, 2, 3)).unwrap();
        qck.state_mut().set_led(1, RgbColor::from_rgb(4, 5, 6)).unwrap();
        qck.device_update_leds().unwrap();
        assert_eq!(mock3.feature_reports_sent()[0].len(), 525);
        assert_eq!(mock3.writes()[0][1], 0x0D);
    }

    #[test]
    fn regression_apex_onboard_and_aerox_rival5_brightness() {
        // Bug 22: Apex Onboard mode does not follow up with Direct feature report
        let mock_apex = MockHidTransport::new();
        let mut apex = SteelSeriesController::open_for_pid(Box::new(mock_apex.clone()), 0x1610, "HID: 0".into()).unwrap();
        apex.state_mut().active_mode = 1; // Onboard
        mock_apex.clear();
        apex.device_update_mode().unwrap();
        assert_eq!(mock_apex.writes()[0][1], 0x3B);
        assert!(mock_apex.feature_reports_sent().is_empty());

        // Bug 23a: Aerox 3 & Aerox 5 0x23 brightness write
        let m_a3 = MockHidTransport::new();
        let mut a3 = SteelSeriesController::open_for_pid(Box::new(m_a3.clone()), 0x1836, "HID: 1".into()).unwrap();
        a3.state_mut().modes[0].brightness = 50;
        m_a3.clear();
        a3.device_update_leds().unwrap();
        assert_eq!(&m_a3.writes()[0][..3], &[0x00, 0x23, 50]);

        let m_a5 = MockHidTransport::new();
        let mut a5 = SteelSeriesController::open_for_pid(Box::new(m_a5.clone()), 0x1850, "HID: 2".into()).unwrap();
        a5.state_mut().modes[0].brightness = 75;
        m_a5.clear();
        a5.device_update_leds().unwrap();
        assert_eq!(&m_a5.writes()[0][..3], &[0x00, 0x23, 75]);

        // Bug 23b: Aerox Wireless 0x23|0x40 = 0x63 with brightness/10, wired 0x23
        let m_wl = MockHidTransport::new();
        let mut awl = SteelSeriesController::open_for_pid(Box::new(m_wl.clone()), 0x1838, "HID: 3".into()).unwrap();
        awl.state_mut().modes[0].brightness = 80;
        m_wl.clear();
        awl.device_update_leds().unwrap();
        assert_eq!(&m_wl.writes()[0][..3], &[0x00, 0x63, 8]);

        let m_wd = MockHidTransport::new();
        let mut awd = SteelSeriesController::open_for_pid(Box::new(m_wd.clone()), 0x183A, "HID: 4".into()).unwrap();
        awd.state_mut().modes[0].brightness = 80;
        m_wd.clear();
        awd.device_update_leds().unwrap();
        assert_eq!(&m_wd.writes()[0][..3], &[0x00, 0x23, 8]);

        // Bug 23c: Rival 5 stepped 0x23 feature report
        let m_r5 = MockHidTransport::new();
        let mut r5 = SteelSeriesController::open_for_pid(Box::new(m_r5.clone()), 0x183C, "HID: 5".into()).unwrap();
        r5.state_mut().modes[0].brightness = 70;
        m_r5.clear();
        r5.device_update_leds().unwrap();
        assert_eq!(&m_r5.feature_reports_sent()[0][..3], &[0x00, 0x23, 0x32]);
    }
}
