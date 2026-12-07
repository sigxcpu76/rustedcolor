use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType, read_dmi_board_name,
};
use tracing::{info, warn};

pub const ASUS_VID: u16 = 0x0B05;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AuraUsbKind {
    Mainboard,
    Addressable,
    Keyboard { claymore: bool, tuf_zone: bool },
    Mouse { pnk: bool, direct: bool },
    MouseGen1 { spatha: bool },
    Monitor { two_stage: bool, offset: u8 },
    HeadsetStand,
    RogAlly,
    Mousemat,
    RyuoAio { leds: u32 },
    RogStrixLc,
}

#[derive(Copy, Clone)]
struct AuraSpec {
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    kind: AuraUsbKind,
    iface: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
}

const fn spec(
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    kind: AuraUsbKind,
    iface: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
) -> AuraSpec {
    AuraSpec {
        pid,
        name,
        device_type,
        kind,
        iface,
        usage_page,
        usage,
    }
}

const KB_STD: AuraUsbKind = AuraUsbKind::Keyboard { claymore: false, tuf_zone: false };
const KB_CLAY: AuraUsbKind = AuraUsbKind::Keyboard { claymore: true, tuf_zone: false };
const KB_TUF: AuraUsbKind = AuraUsbKind::Keyboard { claymore: false, tuf_zone: true };
const M_STD: AuraUsbKind = AuraUsbKind::Mouse { pnk: false, direct: false };
const M_DIR: AuraUsbKind = AuraUsbKind::Mouse { pnk: false, direct: true };
const M_PNK: AuraUsbKind = AuraUsbKind::Mouse { pnk: true, direct: false };

const AURA_SPECS: &[AuraSpec] = &[
    // Addressable / Terminal (5)
    spec(0x1867, "ASUS Aura Addressable", DeviceType::LedStrip, AuraUsbKind::Addressable, None, None, None),
    spec(0x1872, "ASUS Aura Addressable", DeviceType::LedStrip, AuraUsbKind::Addressable, None, None, None),
    spec(0x18A3, "ASUS Aura Addressable", DeviceType::LedStrip, AuraUsbKind::Addressable, None, None, None),
    spec(0x18A5, "ASUS Aura Addressable", DeviceType::LedStrip, AuraUsbKind::Addressable, None, None, None),
    spec(0x1889, "ASUS ROG AURA Terminal", DeviceType::LedStrip, AuraUsbKind::Addressable, None, None, None),
    // Motherboards & Strix LC III (6)
    spec(0x1B29, "ASUS ROG Strix LC III", DeviceType::Cooler, AuraUsbKind::Mainboard, None, None, None),
    spec(0x18F3, "ASUS Aura Motherboard", DeviceType::Motherboard, AuraUsbKind::Mainboard, None, None, None),
    spec(0x1939, "ASUS Aura Motherboard", DeviceType::Motherboard, AuraUsbKind::Mainboard, None, None, None),
    spec(0x19AF, "ASUS Aura Motherboard", DeviceType::Motherboard, AuraUsbKind::Mainboard, None, Some(0xFF72), Some(0x00A1)),
    spec(0x1AA6, "ASUS Aura Motherboard", DeviceType::Motherboard, AuraUsbKind::Mainboard, None, None, None),
    spec(0x1BED, "ASUS Aura Motherboard", DeviceType::Motherboard, AuraUsbKind::Mainboard, None, None, None),
    // Keyboards (29)
    spec(0x190C, "ASUS ROG Strix Scope TKL", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1954, "ASUS ROG Strix Scope TKL PNK LTD", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1A05, "ASUS ROG Strix Scope RX TKL Wireless Deluxe", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x19D0, "ASUS ROG Strix Scope NX TKL Moonlight White", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1A83, "ASUS ROG Azoth USB", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1A85, "ASUS ROG Azoth 2.4GHz", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x184D, "ASUS ROG Claymore", DeviceType::Keyboard, KB_CLAY, Some(1), Some(0xFF00), None),
    spec(0x193C, "ASUS ROG Falchion (Wired)", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x193E, "ASUS ROG Falchion (Wireless)", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1875, "ASUS ROG Strix Flare", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x18CF, "ASUS ROG Strix Flare PNK LTD", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x18AF, "ASUS ROG Strix Flare CoD Black Ops 4 Edition", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x19FC, "ASUS ROG Strix Flare II Animate", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x19FE, "ASUS ROG Strix Flare II", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x18F8, "ASUS ROG Strix Scope", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1951, "ASUS ROG Strix Scope RX", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1B12, "ASUS ROG Strix Scope RX EVA-02 Edition", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x19F6, "ASUS ROG Strix Scope NX Wireless Deluxe USB", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x19F8, "ASUS ROG Strix Scope NX Wireless Deluxe 2.4GHz", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1AB3, "ASUS ROG Strix Scope II", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1AB5, "ASUS ROG Strix Scope II RX", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1AAE, "ASUS ROG Strix Scope II 96 Wireless USB", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1B78, "ASUS ROG Strix Scope II 96 RX Wireless USB", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1945, "ASUS TUF Gaming K1", DeviceType::Keyboard, KB_TUF, Some(2), Some(0xFF00), None),
    spec(0x194B, "ASUS TUF Gaming K3", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1B30, "ASUS TUF Gaming K3 GEN II", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1899, "ASUS TUF Gaming K5", DeviceType::Keyboard, KB_TUF, Some(2), Some(0xFF00), None),
    spec(0x18AA, "ASUS TUF Gaming K7", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    spec(0x1C5E, "ASUS TUF Gaming K3 GEN II MIKU EDITION", DeviceType::Keyboard, KB_STD, Some(1), Some(0xFF00), None),
    // Mice (42 regs; 0x189E and 0x1979 have multiple descriptors)
    spec(0x18DD, "ASUS ROG Gladius II Core", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1845, "ASUS ROG Gladius II", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x1877, "ASUS ROG Gladius II Origin", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x18CD, "ASUS ROG Gladius II Origin PNK LTD", DeviceType::Mouse, M_PNK, Some(2), Some(0xFF01), None),
    spec(0x18B1, "ASUS ROG Gladius II Origin COD", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x189E, "ASUS ROG Gladius II Wireless", DeviceType::Mouse, M_STD, Some(1), Some(0xFF13), None),
    spec(0x18A0, "ASUS ROG Gladius II Wireless", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x197B, "ASUS ROG Gladius III", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1C8D, "ASUS ROG Gladius III Core", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x197D, "ASUS ROG Gladius III Wireless USB", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x197F, "ASUS ROG Gladius III Wireless 2.4Ghz", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1981, "ASUS ROG Gladius III Wireless Bluetooth", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1A70, "ASUS ROG Gladius III Wireless AimPoint USB", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1A72, "ASUS ROG Gladius III Wireless AimPoint 2.4Ghz", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x18E5, "ASUS ROG Chakram (Wireless)", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x18E3, "ASUS ROG Chakram (Wired)", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1958, "ASUS ROG Chakram Core", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1A18, "ASUS ROG Chakram X USB", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1A1A, "ASUS ROG Chakram X 2.4GHz", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1977, "Asus ROG Spatha X USB", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1979, "Asus ROG Spatha X 2.4GHz", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1846, "ASUS ROG Pugio", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x1906, "ASUS ROG Pugio II (Wired)", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1908, "ASUS ROG Pugio II (Wireless)", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1847, "ASUS ROG Strix Impact", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x18E1, "ASUS ROG Strix Impact II", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x189E, "ASUS ROG Strix Impact II Gundam", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1956, "ASUS ROG Strix Impact II Electro Punk", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x19D2, "ASUS ROG Strix Impact II Moonlight White", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1947, "ASUS ROG Strix Impact II Wireless USB", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1949, "ASUS ROG Strix Impact II Wireless 2.4 Ghz", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1A88, "ASUS ROG Strix Impact III", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x195C, "ASUS ROG Keris", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x195E, "ASUS ROG Keris Wireless USB", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1960, "ASUS ROG Keris Wireless 2.4Ghz", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1962, "ASUS ROG Keris Wireless Bluetooth", DeviceType::Mouse, M_STD, Some(0), Some(0xFF01), None),
    spec(0x1A66, "ASUS ROG Keris Wireless AimPoint USB", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1A68, "ASUS ROG Keris Wireless AimPoint 2.4Ghz", DeviceType::Mouse, M_DIR, Some(0), Some(0xFF01), None),
    spec(0x1910, "ASUS TUF Gaming M3", DeviceType::Mouse, M_STD, Some(1), Some(0xFF01), None),
    spec(0x1A9B, "ASUS TUF Gaming M3 Gen II", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    spec(0x1898, "ASUS TUF Gaming M5", DeviceType::Mouse, M_STD, Some(2), Some(0xFF01), None),
    // Mouse Gen 1 (3)
    spec(0x185B, "ASUS ROG Strix Evolve", DeviceType::Mouse, AuraUsbKind::MouseGen1 { spatha: false }, Some(1), Some(0x0008), None),
    spec(0x181C, "ASUS ROG Spatha Wired", DeviceType::Mouse, AuraUsbKind::MouseGen1 { spatha: true }, Some(1), Some(0x0008), None),
    spec(0x1824, "ASUS ROG Spatha Wireless", DeviceType::Mouse, AuraUsbKind::MouseGen1 { spatha: true }, Some(1), Some(0x0008), None),
    // Monitors (6)
    spec(0x198C, "ASUS ROG Strix XG27AQ", DeviceType::Monitor, AuraUsbKind::Monitor { two_stage: false, offset: 16 }, None, Some(0xFFA0), Some(1)),
    spec(0x19BB, "ASUS ROG Strix XG27AQM", DeviceType::Monitor, AuraUsbKind::Monitor { two_stage: false, offset: 16 }, None, Some(0xFFA0), Some(1)),
    spec(0x1919, "ASUS ROG Strix XG279Q", DeviceType::Monitor, AuraUsbKind::Monitor { two_stage: false, offset: 0 }, None, Some(0xFFA0), Some(1)),
    spec(0x1933, "ASUS ROG Strix XG27W", DeviceType::Monitor, AuraUsbKind::Monitor { two_stage: false, offset: 16 }, None, Some(0xFFA0), Some(1)),
    spec(0x1968, "ASUS ROG Strix XG32VC", DeviceType::Monitor, AuraUsbKind::Monitor { two_stage: true, offset: 16 }, None, Some(0xFFA0), Some(1)),
    spec(0x19B9, "ASUS ROG PG32UQ", DeviceType::Monitor, AuraUsbKind::Monitor { two_stage: true, offset: 16 }, None, Some(0xFFA0), Some(1)),
    // Headset Stand (3)
    spec(0x18D9, "ASUS ROG Throne", DeviceType::HeadsetStand, AuraUsbKind::HeadsetStand, Some(0), None, None),
    spec(0x18C5, "ASUS ROG Throne QI", DeviceType::HeadsetStand, AuraUsbKind::HeadsetStand, Some(0), None, None),
    spec(0x1994, "ASUS ROG Throne QI GUNDAM", DeviceType::HeadsetStand, AuraUsbKind::HeadsetStand, Some(0), None, None),
    // ROG Ally (2)
    spec(0x1ABE, "ASUS ROG Ally", DeviceType::Gamepad, AuraUsbKind::RogAlly, Some(2), Some(0xFF31), Some(0x0076)),
    spec(0x1B4C, "ASUS ROG Ally X", DeviceType::Gamepad, AuraUsbKind::RogAlly, Some(2), Some(0xFF31), Some(0x0076)),
    // Mousemats (2)
    spec(0x1891, "ASUS ROG Balteus", DeviceType::Mousemat, AuraUsbKind::Mousemat, None, Some(0xFF06), Some(1)),
    spec(0x1890, "ASUS ROG Balteus Qi", DeviceType::Mousemat, AuraUsbKind::Mousemat, None, Some(0xFF06), Some(1)),
    // Coolers (3)
    spec(0x1887, "ASUS ROG Ryuo AIO", DeviceType::Cooler, AuraUsbKind::RyuoAio { leds: 12 }, None, Some(0xFF72), Some(0x00A1)),
    spec(0x18AE, "ASUS ROG Ryujin AIO", DeviceType::Cooler, AuraUsbKind::RyuoAio { leds: 5 }, None, Some(0xFF72), Some(0x00A1)),
    spec(0x879E, "ASUS ROG Strix LC", DeviceType::Cooler, AuraUsbKind::RogStrixLc, None, Some(0x00FF), Some(1)),
];

pub fn asus_aura_usb_udev_ids() -> Vec<(Option<u16>, Option<u16>)> {
    AURA_SPECS
        .iter()
        .map(|s| (Some(ASUS_VID), Some(s.pid)))
        .collect()
}

const AURA_PKT_LEN: usize = 65;
const MODE_DIRECT: i32 = 0xFFFF;
const MODE_OFF: i32 = 0;
const MODE_STATIC: i32 = 1;
const MODE_BREATHING: i32 = 2;
const MODE_FLASHING: i32 = 3;
const MODE_SPECTRUM_CYCLE: i32 = 4;
const MODE_RAINBOW: i32 = 5;

pub struct AsusAuraUsbController {
    dev: Box<dyn HidTransport>,
    kind: AuraUsbKind,
    state: ControllerState,
}

impl AsusAuraUsbController {
    pub fn open(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let matched = AURA_SPECS.iter().find(|s| s.pid == pid);
        let name = matched
            .map(|s| s.name.to_string())
            .unwrap_or_else(|| format!("ASUS Aura Motherboard (0x{pid:04X})"));
        let device_type = matched.map(|s| s.device_type).unwrap_or(DeviceType::Motherboard);
        let kind = matched.map(|s| s.kind).unwrap_or(AuraUsbKind::Mainboard);
        Self::open_with_kind(dev, pid, &name, device_type, kind, location)
    }

    pub fn open_with_kind(
        dev: Box<dyn HidTransport>,
        pid: u16,
        spec_name: &str,
        device_type: DeviceType,
        kind: AuraUsbKind,
        location: String,
    ) -> Result<Self> {
        let mut fw = String::new();
        let mut zones = Vec::new();
        let mut modes = build_aura_modes();
        let mut display_name = spec_name.to_string();

        match kind {
            AuraUsbKind::Mainboard | AuraUsbKind::Addressable | AuraUsbKind::RyuoAio { .. } | AuraUsbKind::RogStrixLc => {
                // Query FW (0xEC 0x82) and config table (0xEC 0xB0)
                let mut req = [0u8; AURA_PKT_LEN];
                req[0] = 0xEC;
                req[1] = 0x82;
                let _ = dev.write(&req);
                let mut resp = [0u8; AURA_PKT_LEN];
                if let Ok(n) = dev.read_timeout(&mut resp, 30)
                    && n >= 18 && resp[1] == 0x02
                {
                    fw = String::from_utf8_lossy(&resp[2..18]).trim_end_matches('\0').to_string();
                }

                let mut cfg_req = [0u8; AURA_PKT_LEN];
                cfg_req[0] = 0xEC;
                cfg_req[1] = 0xB0;
                let _ = dev.write(&cfg_req);
                let mut cfg = [0u8; AURA_PKT_LEN];
                let has_cfg = matches!(dev.read_timeout(&mut cfg, 30), Ok(n) if n >= 34 && cfg[1] == 0x30);

                match kind {
                    AuraUsbKind::Mainboard => {
                        let board = read_dmi_board_name();
                        if !board.is_empty() && device_type == DeviceType::Motherboard {
                            display_name = format!("ASUS {board}");
                        }
                        if has_cfg {
                            let num_mb = cfg[4 + 0x1B] as u32;
                            let num_argb = cfg[4 + 0x02] as u32;
                            if num_mb > 0 {
                                zones.push(Zone {
                                    name: "Aura Mainboard".into(),
                                    zone_type: ZoneType::Linear,
                                    leds_count: num_mb,
                                    leds_min: num_mb,
                                    leds_max: num_mb,
                                    ..Default::default()
                                });
                            }
                            for i in 0..num_argb {
                                zones.push(Zone {
                                    name: format!("Addressable RGB Header {}", i + 1),
                                    zone_type: ZoneType::Linear,
                                    leds_count: 0,
                                    leds_min: 0,
                                    leds_max: 500,
                                    ..Default::default()
                                });
                            }
                        } else {
                            zones = vec![
                                Zone { name: "Aura Mainboard".into(), zone_type: ZoneType::Linear, leds_count: 6, leds_min: 1, leds_max: 12, ..Default::default() },
                                Zone { name: "Addressable 1".into(), zone_type: ZoneType::Linear, leds_count: 0, leds_min: 0, leds_max: 120, ..Default::default() },
                                Zone { name: "Addressable 2".into(), zone_type: ZoneType::Linear, leds_count: 0, leds_min: 0, leds_max: 120, ..Default::default() },
                            ];
                        }
                        let mut gen1 = [0u8; AURA_PKT_LEN];
                        gen1[0] = 0xEC; gen1[1] = 0x52; gen1[2] = 0x53; gen1[4] = 0x01;
                        let _ = dev.write(&gen1);
                    }
                    AuraUsbKind::Addressable => {
                        let num_argb = if has_cfg { (cfg[4 + 0x02] as u32).max(1) } else { 2 };
                        for i in 0..num_argb {
                            zones.push(Zone {
                                name: format!("Addressable RGB Header {}", i + 1),
                                zone_type: ZoneType::Linear,
                                leds_count: 0,
                                leds_min: 0,
                                leds_max: 500,
                                ..Default::default()
                            });
                        }
                    }
                    AuraUsbKind::RyuoAio { leds } => {
                        zones.push(Zone {
                            name: format!("{spec_name} Zone 0"),
                            zone_type: ZoneType::Linear,
                            leds_count: leds,
                            leds_min: leds,
                            leds_max: leds,
                            ..Default::default()
                        });
                    }
                    AuraUsbKind::RogStrixLc => {
                        zones.push(Zone {
                            name: format!("{spec_name} Zone 0"),
                            zone_type: ZoneType::Linear,
                            leds_count: 4,
                            leds_min: 4,
                            leds_max: 4,
                            ..Default::default()
                        });
                    }
                    _ => {}
                }
            }
            AuraUsbKind::Keyboard { tuf_zone, .. } => {
                let leds = if tuf_zone { 5 } else { 105 };
                zones.push(Zone {
                    name: "Keyboard".into(),
                    zone_type: if tuf_zone { ZoneType::Linear } else { ZoneType::Matrix },
                    leds_count: leds,
                    leds_min: leds,
                    leds_max: leds,
                    ..Default::default()
                });
                modes = vec![
                    Mode { name: "Direct".into(), value: 15, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, colors_min: 1, colors_max: 2, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Spectrum Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Rainbow Wave".into(), value: 4, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                ];
            }
            AuraUsbKind::Mouse { direct, .. } => {
                zones.push(Zone { name: "Logo".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() });
                zones.push(Zone { name: "Scroll Wheel".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() });
                zones.push(Zone { name: "Underglow".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() });
                modes = vec![
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Color Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Rainbow Wave".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Comet".into(), value: 4, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 255, speed: 128, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                ];
                if direct {
                    modes.insert(0, Mode { name: "Direct".into(), value: 254, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() });
                }
            }
            AuraUsbKind::MouseGen1 { spatha } => {
                if spatha {
                    zones = vec![
                        Zone { name: "Side".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                        Zone { name: "Scroll Wheel".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                        Zone { name: "Logo".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                    ];
                } else {
                    zones = vec![Zone { name: "Underglow".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() }];
                }
                modes = vec![Mode { name: "Direct".into(), value: 0x01, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() }];
            }
            AuraUsbKind::Monitor { .. } => {
                zones.push(Zone { name: "Backlight".into(), zone_type: ZoneType::Linear, leds_count: 3, leds_min: 3, leds_max: 3, ..Default::default() });
                modes = vec![Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() }];
            }
            AuraUsbKind::HeadsetStand => {
                zones.push(Zone { name: "Underglow".into(), zone_type: ZoneType::Linear, leds_count: 17, leds_min: 17, leds_max: 17, ..Default::default() });
                zones.push(Zone { name: "Logo".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() });
                modes = vec![
                    Mode { name: "Direct".into(), value: 0, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                    Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Flashing".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Spectrum Cycle".into(), value: 4, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Rainbow Wave".into(), value: 5, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                ];
            }
            AuraUsbKind::RogAlly => {
                let init1 = [0x5Du8, 0xB9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                let _ = dev.send_feature_report(&init1);
                let mut init2 = [0u8; 64];
                init2[0] = 0x5D;
                init2[1..15].copy_from_slice(b"ASUS Tech.Inc.");
                let _ = dev.send_feature_report(&init2);
                zones.push(Zone { name: "Left Stick".into(), zone_type: ZoneType::Single, leds_count: 2, leds_min: 2, leds_max: 2, ..Default::default() });
                zones.push(Zone { name: "Right Stick".into(), zone_type: ZoneType::Single, leds_count: 2, leds_min: 2, leds_max: 2, ..Default::default() });
                modes = vec![
                    Mode { name: "Direct".into(), value: 0xFF, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Spectrum Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Rainbow Wave".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Strobing".into(), value: 10, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                ];
            }
            AuraUsbKind::Mousemat => {
                zones.push(Zone { name: "Mousemat".into(), zone_type: ZoneType::Linear, leds_count: 15, leds_min: 15, leds_max: 15, ..Default::default() });
                modes = vec![
                    Mode { name: "Direct".into(), value: 0xFF, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 127, speed_max: 0, speed: 64, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 4, brightness: 4, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Color Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_min: 127, speed_max: 0, speed: 64, brightness_max: 4, brightness: 4, color_mode: ModeColorMode::None, ..Default::default() },
                ];
            }
        }

        let mut state = ControllerState {
            name: display_name,
            vendor: "ASUS".into(),
            description: format!("ASUS Aura USB Device (0x{pid:04X})"),
            version: fw,
            location,
            device_type,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        for (i, led) in state.leds.iter_mut().enumerate() {
            led.name = format!("Aura LED {}", i + 1);
        }

        info!("Initialized ASUS Aura USB '{}' ({} LEDs)", state.name, state.colors.len());
        Ok(Self { dev, kind, state })
    }

    fn send_direct_channel(&self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        const MAX_PER_PKT: usize = 20;
        let mut offset = 0usize;
        while offset < colors.len() {
            let chunk = &colors[offset..(offset + MAX_PER_PKT).min(colors.len())];
            let is_last = offset + chunk.len() >= colors.len();
            let mut pkt = [0u8; AURA_PKT_LEN];
            pkt[0] = 0xEC;
            pkt[1] = 0x40;
            pkt[2] = if is_last { 0x80 | channel } else { channel };
            pkt[3] = offset as u8;
            pkt[4] = chunk.len() as u8;
            for (i, c) in chunk.iter().enumerate() {
                pkt[5 + i * 3] = c.r();
                pkt[6 + i * 3] = c.g();
                pkt[7 + i * 3] = c.b();
            }
            self.dev.write(&pkt)?;
            offset += chunk.len();
        }
        Ok(())
    }

    fn send_effect_mode(
        &self,
        channel: u8,
        start_led: usize,
        led_count: usize,
        mode_val: u8,
        color: RgbColor,
    ) -> Result<()> {
        let mut pkt = [0u8; AURA_PKT_LEN];
        pkt[0] = 0xEC;
        pkt[1] = 0x35;
        pkt[2] = channel;
        pkt[5] = mode_val;
        self.dev.write(&pkt)?;

        if mode_val == MODE_DIRECT as u8 || led_count == 0 {
            return Ok(());
        }

        let capped_count = led_count.min(20);
        let raw_mask = 1u32
            .checked_shl(capped_count as u32)
            .map(|v| v.wrapping_sub(1))
            .unwrap_or(u32::MAX);
        let mask: u16 = raw_mask.checked_shl(start_led as u32).unwrap_or(0) as u16;
        let mut col_pkt = [0u8; AURA_PKT_LEN];
        col_pkt[0] = 0xEC;
        col_pkt[1] = 0x36;
        col_pkt[2] = (mask >> 8) as u8;
        col_pkt[3] = (mask & 0xFF) as u8;
        for led_idx in 0..capped_count {
            let base = 5 + (start_led + led_idx) * 3;
            if base + 2 < AURA_PKT_LEN {
                col_pkt[base] = color.r();
                col_pkt[base + 1] = color.g();
                col_pkt[base + 2] = color.b();
            }
        }
        self.dev.write(&col_pkt)?;
        Ok(())
    }
}

impl RgbController for AsusAuraUsbController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.kind {
            AuraUsbKind::Mainboard => {
                if mode.value == MODE_DIRECT {
                    for z_idx in 0..self.state.zones.len() {
                        if let Some(cols) = self.state.zone_colors(z_idx) {
                            let cols = cols.to_vec();
                            let ch = if z_idx == 0 { 0x04 } else { (z_idx - 1) as u8 };
                            self.send_direct_channel(ch, &cols)?;
                        }
                    }
                } else {
                    self.device_update_mode()?;
                }
            }
            AuraUsbKind::Addressable => {
                if mode.value == MODE_DIRECT {
                    for z_idx in 0..self.state.zones.len() {
                        if let Some(cols) = self.state.zone_colors(z_idx) {
                            let cols = cols.to_vec();
                            self.send_direct_channel(z_idx as u8, &cols)?;
                        }
                    }
                } else {
                    self.device_update_mode()?;
                }
            }
            AuraUsbKind::RyuoAio { .. } => {
                if mode.value == MODE_DIRECT {
                    let mut pkt = [0u8; AURA_PKT_LEN];
                    pkt[0] = 0xEC; pkt[1] = 0x40; pkt[2] = 0x80; pkt[4] = self.state.colors.len() as u8;
                    for (i, c) in self.state.colors.iter().take(20).enumerate() {
                        pkt[5 + i * 3] = c.r(); pkt[6 + i * 3] = c.g(); pkt[7 + i * 3] = c.b();
                    }
                    self.dev.write(&pkt)?;
                } else {
                    self.device_update_mode()?;
                }
            }
            AuraUsbKind::RogStrixLc => {
                if mode.value == MODE_DIRECT {
                    let mut pkt = [0u8; AURA_PKT_LEN];
                    pkt[0] = 0xEC; pkt[1] = 0x40; pkt[3] = 0xFF; pkt[4] = self.state.colors.len() as u8;
                    for (i, c) in self.state.colors.iter().take(19).enumerate() {
                        pkt[5 + i * 3] = c.r(); pkt[6 + i * 3] = c.g(); pkt[7 + i * 3] = c.b();
                    }
                    let tail = 5 + self.state.colors.len().min(19) * 3;
                    if tail + 2 < AURA_PKT_LEN {
                        pkt[tail] = 0x77; pkt[tail + 1] = 0x10; pkt[tail + 2] = 0xF3;
                    }
                    self.dev.write(&pkt)?;
                } else {
                    self.device_update_mode()?;
                }
            }
            AuraUsbKind::Keyboard { .. } => {
                for (pkt_idx, chunk) in self.state.colors.chunks(15).enumerate() {
                    let mut pkt = [0u8; AURA_PKT_LEN];
                    pkt[1] = 0xC0; pkt[2] = 0x81; pkt[3] = chunk.len() as u8;
                    for (j, c) in chunk.iter().enumerate() {
                        pkt[5 + j * 4] = (pkt_idx * 15 + j) as u8;
                        pkt[6 + j * 4] = c.r();
                        pkt[7 + j * 4] = c.g();
                        pkt[8 + j * 4] = c.b();
                    }
                    self.dev.write(&pkt)?;
                }
            }
            AuraUsbKind::Mouse { direct, pnk } => {
                if direct && mode.value == 254 {
                    for (pkt_idx, chunk) in self.state.colors.chunks(5).enumerate() {
                        let mut pkt = [0u8; AURA_PKT_LEN];
                        pkt[1] = 0x51; pkt[2] = 0x29; pkt[3] = chunk.len() as u8; pkt[5] = (pkt_idx * 5) as u8;
                        for (j, c) in chunk.iter().enumerate() {
                            pkt[6 + j * 3] = c.r(); pkt[7 + j * 3] = c.g(); pkt[8 + j * 3] = c.b();
                        }
                        self.dev.write(&pkt)?;
                    }
                } else {
                    let dir = mode.direction as u8;
                    let random = u8::from(mode.color_mode == ModeColorMode::Random);
                    let speed = mode.speed as u8;
                    for (z, &c) in self.state.colors.iter().enumerate() {
                        let mut pkt = [0u8; AURA_PKT_LEN];
                        pkt[1] = 0x51; pkt[2] = 0x28; pkt[3] = z as u8; pkt[5] = mode.value as u8; pkt[6] = mode.brightness as u8;
                        if pnk {
                            pkt[8] = c.r(); pkt[9] = c.g(); pkt[10] = c.b();
                            pkt[14] = dir; pkt[15] = random; pkt[16] = speed;
                        } else {
                            pkt[7] = c.r(); pkt[8] = c.g(); pkt[9] = c.b();
                            pkt[10] = dir; pkt[11] = random; pkt[12] = speed;
                        }
                        self.dev.write(&pkt)?;
                    }
                }
            }
            AuraUsbKind::MouseGen1 { spatha } => {
                if spatha {
                    let mut pkt = [0u8; 33];
                    pkt[0] = 0x10; pkt[2] = 0xF0;
                    for (i, c) in self.state.colors.iter().take(3).enumerate() {
                        pkt[4 + i * 3] = c.r(); pkt[5 + i * 3] = c.g(); pkt[6 + i * 3] = c.b();
                    }
                    self.dev.send_feature_report(&pkt)?;
                } else {
                    let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                    for (k, v) in [(0x1Cu8, c.r()), (0x1D, c.g()), (0x1E, c.b())] {
                        self.dev.send_feature_report(&[0x0C, 0xC4, 0x0F, 0x00, k, v, 0, 0, 0])?;
                    }
                }
            }
            AuraUsbKind::Monitor { two_stage, offset } => {
                if two_stage {
                    self.dev.send_feature_report(&[0x03, 0x02, 0xA1, 0x80, 0x20, 0, 0, 0])?;
                    self.dev.send_feature_report(&[0x03, 0x02, 0xA1, 0x80, 0x30, 0, 0, 0])?;
                }
                for (i, c) in self.state.colors.iter().take(3).enumerate() {
                    let base = offset + (i as u8) * 3;
                    self.dev.send_feature_report(&[0x03, 0x02, 0xA1, 0x80, base, c.r(), 0, 0])?;
                    self.dev.send_feature_report(&[0x03, 0x02, 0xA1, 0x80, base + 1, c.b(), 0, 0])?;
                    self.dev.send_feature_report(&[0x03, 0x02, 0xA1, 0x80, base + 2, c.g(), 0, 0])?;
                }
                self.dev.send_feature_report(&[0x03, 0x02, 0xA1, 0x80, 0xA0, 0x01, 0, 0])?;
            }
            AuraUsbKind::HeadsetStand => {
                for (pkt_idx, chunk) in self.state.colors.chunks(15).enumerate() {
                    let mut pkt = [0u8; AURA_PKT_LEN];
                    pkt[1] = 0xC0; pkt[2] = 0x81; pkt[3] = pkt_idx as u8;
                    for (j, c) in chunk.iter().enumerate() {
                        pkt[6 + j * 4] = c.r(); pkt[7 + j * 4] = c.g(); pkt[8 + j * 4] = c.b();
                    }
                    self.dev.write(&pkt)?;
                }
            }
            AuraUsbKind::RogAlly => {
                let mut pkt = [0u8; 64];
                pkt[0] = 0x5A; pkt[1] = 0xD1; pkt[2] = 0x08; pkt[3] = 0x0C;
                for (i, c) in self.state.colors.iter().take(4).enumerate() {
                    pkt[4 + i * 3] = c.r(); pkt[5 + i * 3] = c.g(); pkt[6 + i * 3] = c.b();
                }
                self.dev.send_feature_report(&pkt)?;
            }
            AuraUsbKind::Mousemat => {
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[0] = 0xEE; pkt[1] = 0xC0; pkt[2] = 0x81;
                for (i, c) in self.state.colors.iter().take(15).enumerate() {
                    pkt[6 + i * 4] = c.r(); pkt[7 + i * 4] = c.g(); pkt[8 + i * 4] = c.b();
                }
                self.dev.write(&pkt)?;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let color = mode.colors.first().copied()
            .or_else(|| self.state.colors.first().copied())
            .unwrap_or(RgbColor::WHITE);
        match self.kind {
            AuraUsbKind::Mainboard => {
                if mode.value == MODE_DIRECT {
                    return self.device_update_leds();
                }
                let mut start_led = 0usize;
                for (z_idx, z) in self.state.zones.iter().enumerate() {
                    let slot_count = if z.name.starts_with("Addressable") {
                        1
                    } else {
                        z.leds_count as usize
                    };
                    if z.leds_count > 0 {
                        self.send_effect_mode(z_idx as u8, start_led, slot_count, mode.value as u8, color)?;
                    }
                    start_led += slot_count;
                }
                let mut commit = [0u8; AURA_PKT_LEN];
                commit[0] = 0xEC; commit[1] = 0x3F; commit[2] = 0x55;
                self.dev.write(&commit)?;
            }
            AuraUsbKind::Addressable => {
                if mode.value == MODE_DIRECT {
                    return self.device_update_leds();
                }
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[0] = 0xEC; pkt[1] = 0x3B; pkt[4] = mode.value as u8;
                pkt[5] = color.r(); pkt[6] = color.g(); pkt[7] = color.b();
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::RyuoAio { .. } => {
                if mode.value == MODE_DIRECT {
                    return self.device_update_leds();
                }
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[0] = 0xEC;
                pkt[1] = 0x3B;
                pkt[2] = 0x00;
                pkt[3] = 0x22;
                pkt[4] = mode.value as u8;
                pkt[5] = color.r();
                pkt[6] = color.g();
                pkt[7] = color.b();
                pkt[8] = mode.direction as u8;
                pkt[9] = mode.speed as u8;
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::RogStrixLc => {
                if mode.value == MODE_DIRECT {
                    return self.device_update_leds();
                }
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[0] = 0xEC;
                pkt[1] = 0x3B;
                pkt[2] = 0x00;
                pkt[3] = mode.value as u8;
                pkt[4] = color.r();
                pkt[5] = color.g();
                pkt[6] = color.b();
                pkt[7] = mode.direction as u8;
                pkt[8] = mode.speed as u8;
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::Keyboard { claymore, .. } => {
                if mode.value == 15 {
                    return self.device_update_leds();
                }
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[1] = 0x51; pkt[2] = if claymore { 0x28 } else { 0x2C };
                pkt[3] = mode.value as u8;
                pkt[5] = mode.speed as u8;
                pkt[6] = (mode.brightness * 25) as u8;
                pkt[8] = if mode.direction == ModeDirection::Left { 4 } else { 0 };
                pkt[10] = color.r(); pkt[11] = color.g(); pkt[12] = color.b();
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::RogAlly => {
                if mode.value == 0xFF {
                    return self.device_update_leds();
                }
                let mut pkt = [0u8; 64];
                pkt[0] = 0x5A; pkt[1] = 0xB3; pkt[3] = mode.value as u8;
                pkt[4] = color.r(); pkt[5] = color.g(); pkt[6] = color.b();
                pkt[7] = match mode.speed { 0 => 0xE1, 1 => 0xEB, _ => 0xF5 };
                pkt[8] = if mode.direction == ModeDirection::Left { 1 } else { 0 };
                self.dev.send_feature_report(&pkt)?;
                let mut set_pkt = [0u8; 64];
                set_pkt[0] = 0x5A; set_pkt[1] = 0xB5;
                self.dev.send_feature_report(&set_pkt)?;
            }
            _ => return self.device_update_leds(),
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        match self.kind {
            AuraUsbKind::Keyboard { .. } | AuraUsbKind::HeadsetStand => {
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[1] = 0x50; pkt[2] = 0x55;
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::Mouse { .. } => {
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[1] = 0x50; pkt[2] = 0x03;
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::Mousemat => {
                let mut pkt = [0u8; AURA_PKT_LEN];
                pkt[0] = 0xEE; pkt[1] = 0x50; pkt[2] = 0x03;
                self.dev.write(&pkt)?;
            }
            AuraUsbKind::RogAlly => {
                let mut pkt = [0u8; 64];
                pkt[0] = 0x5A; pkt[1] = 0xB4;
                self.dev.send_feature_report(&pkt)?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn build_aura_modes() -> Vec<Mode> {
    let mk = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
        name: name.into(),
        value,
        flags,
        color_mode: cm,
        ..Default::default()
    };
    vec![
        mk("Direct", MODE_DIRECT, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Off", MODE_OFF, ModeFlags::MANUAL_SAVE, ModeColorMode::None),
        mk("Static", MODE_STATIC, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
        mk("Breathing", MODE_BREATHING, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
        mk("Flashing", MODE_FLASHING, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
        mk("Spectrum Cycle", MODE_SPECTRUM_CYCLE, ModeFlags::MANUAL_SAVE, ModeColorMode::None),
        mk("Rainbow", MODE_RAINBOW, ModeFlags::MANUAL_SAVE, ModeColorMode::None),
        mk("Chase Fade", 7, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
        mk("Chase", 9, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
    ]
}

pub fn match_asus_aura_usb(info: &HidDeviceInfo) -> Option<(&'static str, DeviceType, AuraUsbKind)> {
    if info.vendor_id != ASUS_VID {
        return None;
    }
    AURA_SPECS.iter().find_map(|s| {
        if s.pid != info.product_id {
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
        Some((s.name, s.device_type, s.kind))
    })
}

pub fn detect_asus_aura_usb(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some((name, device_type, kind)) = match_asus_aura_usb(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match AsusAuraUsbController::open_with_kind(
                Box::new(dev),
                info.product_id,
                name,
                device_type,
                kind,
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

    fn mk_info(pid: u16, iface: i32, up: u16, u: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: ASUS_VID,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "ASUS".into(),
            product_string: "Aura".into(),
            interface_number: iface,
            usage_page: up,
            usage: u,
        }
    }

    #[test]
    fn matches_all_aura_usb_families() {
        assert!(match_asus_aura_usb(&mk_info(0x19AF, 0, 0xFF72, 0x00A1)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x1889, 0, 0, 0)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x1A83, 1, 0xFF00, 0)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x197B, 0, 0xFF01, 0)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x1824, 1, 0x0008, 0)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x198C, 0, 0xFFA0, 1)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x18D9, 0, 0, 0)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x1ABE, 2, 0xFF31, 0x0076)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x1891, 0, 0xFF06, 1)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x1887, 0, 0xFF72, 0x00A1)).is_some());
        assert!(match_asus_aura_usb(&mk_info(0x879E, 0, 0x00FF, 1)).is_some());
    }

    #[test]
    fn aura_usb_motherboard_ally_and_monitor_framing() {
        // Mainboard
        let mock = MockHidTransport::new();
        let mut mb = AsusAuraUsbController::open(Box::new(mock.clone()), 0x19AF, "HID: 0".into()).unwrap();
        mock.clear();
        mb.state_mut().set_led(0, RgbColor::from_rgb(0x11, 0x22, 0x33)).unwrap();
        mb.device_update_leds().unwrap();
        let w = mock.writes();
        assert_eq!(&w[0][..5], &[0xEC, 0x40, 0x84, 0x00, 0x06]);
        assert_eq!(&w[0][5..8], &[0x11, 0x22, 0x33]);

        // ROG Ally
        let mock2 = MockHidTransport::new();
        let mut ally = AsusAuraUsbController::open_with_kind(
            Box::new(mock2.clone()),
            0x1ABE,
            "ASUS ROG Ally",
            DeviceType::Gamepad,
            AuraUsbKind::RogAlly,
            "HID: 1".into(),
        )
        .unwrap();
        assert_eq!(ally.state().colors.len(), 4);
        mock2.clear();
        ally.state_mut().set_led(0, RgbColor::RED).unwrap();
        ally.device_update_leds().unwrap();
        let f = mock2.feature_reports_sent();
        assert_eq!(&f[0][..7], &[0x5A, 0xD1, 0x08, 0x0C, 0xFF, 0x00, 0x00]);
    }

    #[test]
    fn regression_mainboard_effect_bitmask_all_leds() {
        let mock = MockHidTransport::new();
        let mut mb = AsusAuraUsbController::open(Box::new(mock.clone()), 0x19AF, "HID: 0".into()).unwrap();
        mock.clear();
        mb.state_mut().active_mode = 2; // Static
        mb.state_mut().set_led(0, RgbColor::RED).unwrap();
        mb.device_update_mode().unwrap();
        let w = mock.writes();
        assert_eq!(&w[0][..6], &[0xEC, 0x35, 0x00, 0x00, 0x00, 1]);
        let col = w.iter().find(|p| p[1] == 0x36).expect("missing 0x36 packet");
        assert_eq!(&col[2..4], &[0x00, 0x3F]); // 6-LED bitmask
        assert_eq!(&col[5..11], &[0xFF, 0, 0, 0xFF, 0, 0]);
        assert_eq!(&col[20..23], &[0xFF, 0, 0]); // 6th LED
    }

    #[test]
    fn regression_ryuo_and_strix_lc_mode_packets() {
        let mock_ryuo = MockHidTransport::new();
        let mut ryuo = AsusAuraUsbController::open(Box::new(mock_ryuo.clone()), 0x1887, "HID: 0".into()).unwrap();
        mock_ryuo.clear();
        ryuo.state_mut().active_mode = 2; // Static
        ryuo.state_mut().modes[2].direction = ModeDirection::Right;
        ryuo.state_mut().modes[2].speed = 3;
        ryuo.state_mut().set_led(0, RgbColor::GREEN).unwrap();
        ryuo.device_update_mode().unwrap();
        let w_r = mock_ryuo.writes();
        assert_eq!(&w_r[0][..10], &[0xEC, 0x3B, 0x00, 0x22, 1, 0x00, 0xFF, 0x00, 1, 3]);

        let mock_lc = MockHidTransport::new();
        let mut lc = AsusAuraUsbController::open(Box::new(mock_lc.clone()), 0x879E, "HID: 0".into()).unwrap();
        mock_lc.clear();
        lc.state_mut().active_mode = 2; // Static
        lc.state_mut().modes[2].direction = ModeDirection::Right;
        lc.state_mut().modes[2].speed = 4;
        lc.state_mut().set_led(0, RgbColor::BLUE).unwrap();
        lc.device_update_mode().unwrap();
        let w_l = mock_lc.writes();
        assert_eq!(&w_l[0][..9], &[0xEC, 0x3B, 0x00, 1, 0x00, 0x00, 0xFF, 1, 4]);
    }

    #[test]
    fn regression_mouse_direction_random_speed() {
        // Standard Aura mouse (Gladius II 0x1845)
        let mock = MockHidTransport::new();
        let mut mouse = AsusAuraUsbController::open(Box::new(mock.clone()), 0x1845, "HID: 0".into()).unwrap();
        let wave_idx = mouse.state().modes.iter().position(|m| m.name == "Rainbow Wave").unwrap();
        mouse.state_mut().active_mode = wave_idx;
        mouse.state_mut().modes[wave_idx].direction = ModeDirection::Right;
        mouse.state_mut().modes[wave_idx].color_mode = ModeColorMode::Random;
        mouse.state_mut().modes[wave_idx].speed = 0x42;
        mock.clear();
        mouse.device_update_mode().unwrap();
        let w = mock.writes();
        assert_eq!(&w[0][10..13], &[1, 1, 0x42]);

        // PNK mouse (0x18CD)
        let mock_pnk = MockHidTransport::new();
        let mut pnk = AsusAuraUsbController::open(Box::new(mock_pnk.clone()), 0x18CD, "HID: 0".into()).unwrap();
        let comet_idx = pnk.state().modes.iter().position(|m| m.name == "Comet").unwrap();
        pnk.state_mut().active_mode = comet_idx;
        pnk.state_mut().modes[comet_idx].direction = ModeDirection::Right;
        pnk.state_mut().modes[comet_idx].color_mode = ModeColorMode::Random;
        pnk.state_mut().modes[comet_idx].speed = 0x24;
        mock_pnk.clear();
        pnk.device_update_mode().unwrap();
        let wp = mock_pnk.writes();
        assert_eq!(&wp[0][14..17], &[1, 1, 0x24]);
    }

    #[test]
    fn regression_mainboard_addressable_40_leds_no_overflow() {
        let mock = MockHidTransport::new();
        let mut mb = AsusAuraUsbController::open(Box::new(mock.clone()), 0x19AF, "HID: 0".into()).unwrap();
        // Resize Addressable 1 to 40 LEDs and add a trailing RGB header zone
        mb.state_mut().zones[1].leds_count = 40;
        mb.state_mut().zones[2] = Zone {
            name: "RGB Header 1".into(),
            zone_type: ZoneType::Linear,
            leds_count: 2,
            leds_min: 1,
            leds_max: 2,
            ..Default::default()
        };
        mb.state_mut().setup_colors();
        mb.state_mut().active_mode = 2; // Static
        mb.state_mut().set_led(0, RgbColor::RED).unwrap();
        mock.clear();
        mb.device_update_mode().unwrap();

        let cols: Vec<_> = mock.writes().into_iter().filter(|p| p[1] == 0x36).collect();
        assert_eq!(cols.len(), 3);
        // Zone 0 (Mainboard, 6 LEDs, start_led = 0): mask = 0x003F
        assert_eq!(&cols[0][2..4], &[0x00, 0x3F]);
        // Zone 1 (Addressable 1 resized to 40 LEDs -> 1 slot at start_led = 6): mask = 0x0040, slot byte = 5 + 6*3 = 23
        assert_eq!(&cols[1][2..4], &[0x00, 0x40]);
        assert_eq!(&cols[1][23..26], &[0xFF, 0x00, 0x00]);
        // Zone 2 (RGB Header 1, 2 LEDs, start_led = 7): mask = 0x0180, slots at bytes 26..32
        assert_eq!(&cols[2][2..4], &[0x01, 0x80]);
        assert_eq!(&cols[2][26..32], &[0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00]);

        // Also verify send_effect_mode directly does not panic for start_led >= 16 or led_count >= 32
        mb.send_effect_mode(0, 16, 40, 1, RgbColor::GREEN).unwrap();
    }
}
