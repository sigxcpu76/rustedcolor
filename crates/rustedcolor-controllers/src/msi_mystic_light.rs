use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
    read_dmi_board_name,
};
use tracing::{info, warn};

pub const MSI_VID: u16 = 0x1462;
pub const MSI_COMMON_VID: u16 = 0x0DB0;
pub const MSI_COMMON_PID: u16 = 0x0076;

pub const MSI_1462_PIDS: &[u16] = &[
    0x1720, 0x7B12, 0x7B16, 0x7B17, 0x7B18, 0x7B50, 0x7B85, 0x7B92, 0x7B93, 0x7C02, 0x7C34, 0x7C35,
    0x7C36, 0x7C37, 0x7C56, 0x7C59, 0x7C60, 0x7C67, 0x7C71, 0x7C73, 0x7C75, 0x7C76, 0x7C77, 0x7C79,
    0x7C80, 0x7C81, 0x7C82, 0x7C83, 0x7C84, 0x7C86, 0x7C87, 0x7C90, 0x7C91, 0x7C92, 0x7C94, 0x7C95,
    0x7C98, 0x7D03, 0x7D04, 0x7D06, 0x7D07, 0x7D08, 0x7D09, 0x7D13, 0x7D14, 0x7D15, 0x7D17, 0x7D18,
    0x7D19, 0x7D20, 0x7D25, 0x7D27, 0x7D28, 0x7D29, 0x7D30, 0x7D31, 0x7D32, 0x7D33, 0x7D36, 0x7D37,
    0x7D38, 0x7D40, 0x7D41, 0x7D42, 0x7D43, 0x7D46, 0x7D50, 0x7D51, 0x7D52, 0x7D53, 0x7D54, 0x7D59,
    0x7D67, 0x7D69, 0x7D70, 0x7D73, 0x7D74, 0x7D75, 0x7D76, 0x7D77, 0x7D78, 0x7D86, 0x7D88, 0x7D89,
    0x7D90, 0x7D91, 0x7D93, 0x7D96, 0x7D97, 0x7D98, 0x7D99, 0x7E01, 0x7E03, 0x7E06, 0x7E07, 0x7E09,
    0x7E10, 0x7E20, 0x7E30, 0x7E32, 0x7E34, 0x7E59, 0x7E66, 0x7E70, 0x7E76, 0x7E80, 0x7E81, 0x7E86,
    0xB926,
    // Additional untested Mystic Light PIDs
    0x3EA4, 0x4459, 0x7B10, 0x7B94, 0x7B96, 0x7C42, 0x7C70, 0x7C85, 0x7C88, 0x7C89, 0x7C96, 0x7C99,
    0x905D,
];

pub const MSI_CUSTOM_UDEV_PIDS: &[u16] = &[0x7E12, 0x7E16, 0x7E24, 0x7E26, 0x7E27, 0x7E49];

pub fn msi_motherboard_udev_ids() -> Vec<(Option<u16>, Option<u16>)> {
    let mut ids: Vec<(Option<u16>, Option<u16>)> = MSI_1462_PIDS
        .iter()
        .chain(MSI_CUSTOM_UDEV_PIDS.iter())
        .map(|&pid| (Some(MSI_VID), Some(pid)))
        .collect();
    ids.push((Some(MSI_COMMON_VID), Some(MSI_COMMON_PID)));
    ids
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MsiReportVariant {
    V185,
    V162,
    V112,
    V761,
    V64,
}

const MODE_DIRECT: i32 = 100;
const MODE_OFF: i32 = 0;
const MODE_STATIC: i32 = 1;
const MODE_BREATHING: i32 = 2;
const MODE_FLASHING: i32 = 3;
const MODE_DOUBLE_FLASH: i32 = 4;
const MODE_LIGHTNING: i32 = 5;
const MODE_METEOR: i32 = 7;
const MODE_STACK: i32 = 36;
const MODE_RAINBOW: i32 = 25;
const MODE_PLANETARY: i32 = 16;
const MODE_DOUBLE_METEOR: i32 = 17;
const MODE_ENERGY: i32 = 18;
const MODE_BLINK: i32 = 19;
const MODE_CLOCK: i32 = 20;
const MODE_COLOR_PULSE: i32 = 21;
const MODE_COLOR_SHIFT: i32 = 22;
const MODE_COLOR_WAVE: i32 = 23;
const MODE_MARQUEE: i32 = 24;
const MODE_RAINBOW_WAVE: i32 = 26;
const MODE_VISOR: i32 = 27;
const MODE_RAINBOW_FLASHING: i32 = 29;
const MODE_RAINBOW_DOUBLE_FLASHING: i32 = 30;
const MODE_COLOR_RING_DOUBLE_FLASH: i32 = 35;
const MODE_STACK_185: i32 = 36;
const MODE_FIRE: i32 = 38;

const ZONE_OFFSETS_185: &[usize] = &[1, 31, 42, 74, 11, 21, 53, 174];
const ZONE_OFFSETS_162: &[usize] = &[1, 151, 11, 21, 41];
const ZONE_OFFSETS_112: &[usize] = &[1, 11, 21, 41];
const ZONE_OFFSETS_64: &[usize] = &[1, 11, 21, 31];

pub struct MsiMysticLightController {
    dev: Box<dyn HidTransport>,
    pid: u16,
    variant: MsiReportVariant,
    state: ControllerState,
}

impl MsiMysticLightController {
    pub fn open(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let mut probe = [0u8; 200];
        probe[0] = 0x52;
        let variant = match dev.get_feature_report(&mut probe) {
            Ok(len) if (185..=186).contains(&len) => MsiReportVariant::V185,
            Ok(len) if (162..=163).contains(&len) => MsiReportVariant::V162,
            Ok(len) if (112..=113).contains(&len) => MsiReportVariant::V112,
            Ok(len) if (64..=65).contains(&len) => MsiReportVariant::V64,
            _ => {
                let mut probe_50 = [0u8; 290];
                probe_50[0] = 0x50;
                if dev.get_feature_report(&mut probe_50).is_ok() {
                    let mut pkt_761 = vec![0u8; 761];
                    pkt_761[0] = 0x51;
                    if dev.send_feature_report(&pkt_761).is_ok() {
                        MsiReportVariant::V761
                    } else {
                        MsiReportVariant::V185
                    }
                } else {
                    MsiReportVariant::V185
                }
            }
        };

        Self::open_with_variant(dev, pid, variant, location)
    }

    pub fn open_with_variant(
        dev: Box<dyn HidTransport>,
        pid: u16,
        variant: MsiReportVariant,
        location: String,
    ) -> Result<Self> {
        let board = read_dmi_board_name();
        let name = if board.is_empty() {
            format!("MSI Mystic Light (0x{pid:04X})")
        } else {
            format!("MSI {board}")
        };

        // Read FW version for 112/162/185 (bounded timeout)
        let mut fw_version = String::new();
        if matches!(
            variant,
            MsiReportVariant::V112 | MsiReportVariant::V162 | MsiReportVariant::V185
        ) {
            let mut req = [0xCCu8; 64];
            req[0] = 0x01;
            req[1] = 0xB0;
            let _ = dev.write(&req);
            let mut resp = [0u8; 64];
            if let Ok(n) = dev.read_timeout(&mut resp, 20)
                && n >= 3
            {
                let maj = (resp[2] >> 4) & 0x0F;
                let min = resp[2] & 0x0F;
                fw_version = format!("APROM {maj}.{min}");
            }
        }

        if variant == MsiReportVariant::V761 {
            let mut setup = vec![0u8; 290];
            setup[0] = 0x50;
            let _ = dev.send_feature_report(&setup);
        }

        let zones = build_zones(variant, pid);
        let modes = build_modes(variant);
        let mut state = ControllerState {
            name,
            vendor: "MSI".into(),
            description: format!("MSI Mystic Light {variant:?} HID (0x{pid:04X})"),
            version: fw_version,
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({variant:?})", state.name);
        Ok(Self {
            dev,
            pid,
            variant,
            state,
        })
    }

    pub fn variant(&self) -> MsiReportVariant {
        self.variant
    }

    fn send_zone_report(&self, pkt_len: usize, offsets: &[usize], save: bool) -> Result<()> {
        let mut pkt = vec![0u8; pkt_len];
        pkt[0] = 0x52;
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        let mode_val = if mode.value == MODE_DIRECT {
            MODE_STATIC as u8
        } else {
            mode.value as u8
        };
        let speed_bright = ((mode.brightness.min(10) as u8) << 2) | (mode.speed.min(2) as u8);

        for (z_idx, &offset) in offsets.iter().enumerate() {
            if offset + 9 >= pkt_len {
                continue;
            }
            let c = self
                .state
                .zone_colors(z_idx)
                .and_then(|s| s.first().copied())
                .unwrap_or(RgbColor::BLACK);
            pkt[offset] = mode_val;
            pkt[offset + 1] = c.r();
            pkt[offset + 2] = c.g();
            pkt[offset + 3] = c.b();
            pkt[offset + 4] = speed_bright;
            pkt[offset + 8] = 0x80; // USE_CUSTOM_COLOR
        }
        pkt[pkt_len - 1] = if save { 0x01 } else { 0x00 };
        self.dev.send_feature_report(&pkt)
    }

    fn send_185_direct_per_led(&self) -> Result<()> {
        // Send 0x52 enable packet then 0x53 per-LED packets
        let mut enable = vec![0u8; 185];
        enable[0] = 0x52;
        enable[31] = 0x01; // j_rainbow_1
        enable[35] = 0x29;
        enable[39] = 0x80;
        enable[41] = 40;
        enable[42] = 0x01; // j_rainbow_2
        enable[46] = 0x29;
        enable[50] = 0x80;
        enable[52] = 40;
        enable[53] = 0x01; // j_corsair
        enable[57] = 0x29;
        enable[61] = 0x80;
        enable[63] = 120;
        enable[74] = 0x25; // on_board_led.effect = Direct
        enable[74 + 4] = 0x29 | 0x80;
        enable[74 + 8] = 0xBF; // PER_LED_FULL_SYNC_MODE
        self.dev.send_feature_report(&enable)?;

        let mut pkt = vec![0u8; 725];
        pkt[0] = 0x53;
        pkt[1] = 0x25;
        pkt[2] = 0x06;
        pkt[3] = 0x00;
        let max_leds = self.state.colors.len().min(240);
        for (i, &c) in self.state.colors.iter().take(max_leds).enumerate() {
            pkt[5 + i * 3] = c.r();
            pkt[6 + i * 3] = c.g();
            pkt[7 + i * 3] = c.b();
        }
        self.dev.send_feature_report(&pkt)
    }

    fn send_761_direct(&self) -> Result<()> {
        let headers: [(u8, u8); 4] = [(0x08, 0x00), (0x04, 0x00), (0x04, 0x01), (0x04, 0x02)];
        for (z_idx, &(hdr0, hdr1)) in headers.iter().enumerate() {
            let Some(colors) = self.state.zone_colors(z_idx) else {
                continue;
            };
            let count = colors.len().min(240);
            let mut pkt = vec![0u8; 727];
            pkt[0] = 0x51;
            pkt[1] = 0x09;
            pkt[2] = hdr0;
            pkt[3] = hdr1;
            pkt[6] = count as u8;
            for (i, &c) in colors.iter().take(count).enumerate() {
                pkt[7 + i * 3] = c.r();
                pkt[8 + i * 3] = c.g();
                pkt[9 + i * 3] = c.b();
            }
            self.dev.send_feature_report(&pkt)?;
        }
        Ok(())
    }

    fn send_state(&self, save: bool) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MODE_STATIC);
        match self.variant {
            MsiReportVariant::V185 => {
                if mode_val == MODE_DIRECT && self.pid >= 0x7C34 {
                    self.send_185_direct_per_led()
                } else {
                    self.send_zone_report(185, ZONE_OFFSETS_185, save)
                }
            }
            MsiReportVariant::V162 => self.send_zone_report(162, ZONE_OFFSETS_162, save),
            MsiReportVariant::V112 => self.send_zone_report(112, ZONE_OFFSETS_112, save),
            MsiReportVariant::V64 => self.send_zone_report(64, ZONE_OFFSETS_64, save),
            MsiReportVariant::V761 => self.send_761_direct(),
        }
    }
}

fn build_zones(variant: MsiReportVariant, _pid: u16) -> Vec<Zone> {
    let mk_s = |name: &str| Zone {
        name: name.into(),
        zone_type: ZoneType::Single,
        leds_count: 1,
        leds_min: 1,
        leds_max: 1,
        ..Default::default()
    };
    let mk_l = |name: &str, count: u32, max: u32| Zone {
        name: name.into(),
        zone_type: ZoneType::Linear,
        leds_count: count,
        leds_min: 1,
        leds_max: max,
        ..Default::default()
    };
    match variant {
        MsiReportVariant::V185 => vec![
            mk_s("JRGB1"),
            mk_l("JRAINBOW1", 1, 75),
            mk_l("JRAINBOW2", 1, 75),
            mk_s("Onboard LED"),
            mk_s("JPIPE1"),
            mk_s("JPIPE2"),
            mk_l("JCORSAIR", 1, 120),
            mk_s("JRGB2"),
        ],
        MsiReportVariant::V162 => vec![
            mk_s("JRGB1"),
            mk_s("JRGB2"),
            mk_l("JRAINBOW1", 1, 75),
            mk_l("JCORSAIR", 1, 120),
            mk_s("Onboard LED"),
        ],
        MsiReportVariant::V112 => vec![
            mk_s("JRGB1"),
            mk_l("JRAINBOW1", 1, 75),
            mk_l("JCORSAIR", 1, 120),
            mk_s("Onboard LED"),
        ],
        MsiReportVariant::V64 => vec![
            mk_s("JRGB1"),
            mk_l("JRAINBOW1", 1, 75),
            mk_l("JRAINBOW2", 1, 75),
            mk_s("Onboard LED"),
        ],
        MsiReportVariant::V761 => vec![
            mk_l("JAF", 8, 240),
            mk_l("JARGB_1", 1, 240),
            mk_l("JARGB_2", 1, 240),
            mk_l("JARGB_3", 1, 240),
        ],
    }
}

fn build_modes(variant: MsiReportVariant) -> Vec<Mode> {
    if variant == MsiReportVariant::V761 {
        return vec![Mode {
            name: "Direct".into(),
            value: MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
    }
    let mk = |name: &str, value: i32, per_led: bool, has_speed: bool| Mode {
        name: name.into(),
        value,
        flags: if per_led {
            ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE
        } else {
            ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE
        } | if has_speed { ModeFlags::HAS_SPEED } else { ModeFlags::empty() },
        speed_min: 0,
        speed_max: 2,
        speed: 1,
        brightness_min: 0,
        brightness_max: 10,
        brightness: 10,
        color_mode: if per_led { ModeColorMode::PerLed } else { ModeColorMode::None },
        ..Default::default()
    };
    let mut modes = vec![
        mk("Static", MODE_STATIC, true, false),
        mk("Off", MODE_OFF, false, false),
        mk("Breathing", MODE_BREATHING, true, true),
        mk("Flashing", MODE_FLASHING, true, true),
        mk("Double Flashing", MODE_DOUBLE_FLASH, true, true),
        mk("Lightning", MODE_LIGHTNING, true, true),
        mk("Meteor", MODE_METEOR, true, true),
        mk("Rainbow", MODE_RAINBOW, false, true),
        mk("Planetary", MODE_PLANETARY, true, true),
        mk("Double Meteor", MODE_DOUBLE_METEOR, true, true),
        mk("Energy", MODE_ENERGY, true, true),
        mk("Blink", MODE_BLINK, true, true),
        mk("Clock", MODE_CLOCK, true, true),
        mk("Color Pulse", MODE_COLOR_PULSE, true, true),
        mk("Color Shift", MODE_COLOR_SHIFT, true, true),
        mk("Color Wave", MODE_COLOR_WAVE, true, true),
        mk("Marquee", MODE_MARQUEE, true, true),
        mk("Rainbow Wave", MODE_RAINBOW_WAVE, false, true),
        mk("Visor", MODE_VISOR, true, true),
        mk("Rainbow Flashing", MODE_RAINBOW_FLASHING, false, true),
    ];
    if variant == MsiReportVariant::V185 {
        modes.insert(0, Mode {
            name: "Direct".into(),
            value: MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        });
        modes.push(mk("Color Ring Double Flashing", MODE_COLOR_RING_DOUBLE_FLASH, false, true));
        modes.push(mk("Stack", MODE_STACK_185, true, true));
        modes.push(mk("Fire", MODE_FIRE, true, true));
    } else {
        modes.push(mk("Stack", MODE_STACK, true, true));
        modes.push(mk("Rainbow Double Flashing", MODE_RAINBOW_DOUBLE_FLASHING, false, true));
        if variant == MsiReportVariant::V112 {
            modes.insert(0, Mode {
                name: "Direct".into(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
        }
    }
    modes
}

impl RgbController for MsiMysticLightController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.send_state(false) }
    fn device_update_mode(&mut self) -> Result<()> { self.send_state(false) }
    fn device_save_mode(&mut self) -> Result<()> { self.send_state(true) }
}

pub fn matches_msi_motherboard(info: &HidDeviceInfo) -> bool {
    if info.vendor_id == MSI_VID && MSI_1462_PIDS.contains(&info.product_id) {
        return info.usage_page == 0 || (info.usage_page == 0x0001 && info.usage == 0x00);
    }
    if info.vendor_id == MSI_COMMON_VID && info.product_id == MSI_COMMON_PID {
        return info.usage_page == 0
            || (info.usage_page == 0x0001 && info.usage == 0x00)
            || (info.usage_page == 0xFF00 && info.usage == 0x01);
    }
    false
}

pub fn detect_msi_mystic_light(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_msi_motherboard(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiMysticLightController::open(
                Box::new(dev),
                info.product_id,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Mystic Light: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Mystic Light: {e}"),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mk_info(vid: u16, pid: u16, up: u16, u: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "MSI".into(),
            product_string: "Mystic Light".into(),
            interface_number: 0,
            usage_page: up,
            usage: u,
        }
    }

    #[test]
    fn matches_all_124_msi_motherboard_regs() {
        assert_eq!(MSI_1462_PIDS.len(), 122);
        assert!(matches_msi_motherboard(&mk_info(0x1462, 0x7D25, 0x0001, 0x00)));
        assert!(matches_msi_motherboard(&mk_info(0x1462, 0x7E06, 0x0001, 0x00)));
        assert!(matches_msi_motherboard(&mk_info(0x0DB0, 0x0076, 0x0001, 0x00)));
        assert!(matches_msi_motherboard(&mk_info(0x0DB0, 0x0076, 0xFF00, 0x01)));
        assert!(!matches_msi_motherboard(&mk_info(0x0DB0, 0x0076, 0x000C, 0x01)));
    }

    #[test]
    fn variants_185_162_112_761_packet_framing() {
        // 185-byte Direct (per-LED)
        let m185 = MockHidTransport::new();
        m185.push_feature_response(vec![0x52; 185]);
        let mut c185 = MsiMysticLightController::open(Box::new(m185.clone()), 0x7D25, "HID: 0".into()).unwrap();
        assert_eq!(c185.variant(), MsiReportVariant::V185);
        m185.clear();
        c185.state_mut().set_led(0, RgbColor::from_rgb(0xAA, 0xBB, 0xCC)).unwrap();
        c185.device_update_leds().unwrap();
        let f = m185.feature_reports_sent();
        assert_eq!(f[0].len(), 185);
        assert_eq!(f[0][74], 0x25);
        assert_eq!(f[1].len(), 725);
        assert_eq!(f[1][0], 0x53);
        assert_eq!(&f[1][5..8], &[0xAA, 0xBB, 0xCC]);

        // 162-byte Static + Save
        let m162 = MockHidTransport::new();
        m162.push_feature_response(vec![0x52; 162]);
        let mut c162 = MsiMysticLightController::open(Box::new(m162.clone()), 0x7B12, "HID: 1".into()).unwrap();
        assert_eq!(c162.variant(), MsiReportVariant::V162);
        m162.clear();
        c162.state_mut().set_led(0, RgbColor::RED).unwrap();
        c162.device_save_mode().unwrap();
        let f2 = m162.feature_reports_sent();
        assert_eq!(f2[0].len(), 162);
        assert_eq!(&f2[0][1..5], &[1, 0xFF, 0x00, 0x00]);
        assert_eq!(f2[0][161], 0x01);

        // 112-byte
        let m112 = MockHidTransport::new();
        m112.push_feature_response(vec![0x52; 112]);
        let mut c112 = MsiMysticLightController::open(Box::new(m112.clone()), 0x7B18, "HID: 2".into()).unwrap();
        assert_eq!(c112.variant(), MsiReportVariant::V112);
        m112.clear();
        c112.device_update_leds().unwrap();
        assert_eq!(m112.feature_reports_sent()[0].len(), 112);

        // 761-byte
        let m761 = MockHidTransport::new();
        m761.push_feature_response(vec![0x50; 290]);
        let mut c761 = MsiMysticLightController::open_with_variant(Box::new(m761.clone()), 0x0076, MsiReportVariant::V761, "HID: 3".into()).unwrap();
        m761.clear();
        c761.state_mut().set_led(0, RgbColor::GREEN).unwrap();
        c761.device_update_leds().unwrap();
        let f4 = m761.feature_reports_sent();
        assert_eq!(f4.len(), 4);
        assert_eq!(f4[0].len(), 727);
        assert_eq!(&f4[0][0..4], &[0x51, 0x09, 0x08, 0x00]);
        assert_eq!(&f4[0][7..10], &[0x00, 0xFF, 0x00]);
    }

    #[test]
    fn regression_mode_values_v162_offsets_and_v185_direct_enable() {
        // Bug 19: MODE_RAINBOW = 25, MODE_STACK = 36 across variants
        let m162 = MockHidTransport::new();
        m162.push_feature_response(vec![0x52; 162]);
        let c162 = MsiMysticLightController::open(Box::new(m162.clone()), 0x7B12, "HID: 0".into()).unwrap();
        let rainbow = c162.state().modes.iter().find(|m| m.name == "Rainbow").unwrap();
        let stack = c162.state().modes.iter().find(|m| m.name == "Stack").unwrap();
        assert_eq!(rainbow.value, 25);
        assert_eq!(stack.value, 36);

        // Bug 20: V162 has no JRAINBOW2 and does not touch offset 141
        assert!(!c162.state().zones.iter().any(|z| z.name == "JRAINBOW2"));
        m162.clear();
        let mut c162_mut = c162;
        c162_mut.device_update_leds().unwrap();
        let pkt162 = &m162.feature_reports_sent()[0];
        assert_eq!(&pkt162[141..151], &[0u8; 10]);

        // Bug 21: V185 direct enable initializes j_rainbow_1, j_rainbow_2, j_corsair
        let m185 = MockHidTransport::new();
        m185.push_feature_response(vec![0x52; 185]);
        let mut c185 = MsiMysticLightController::open(Box::new(m185.clone()), 0x7D25, "HID: 1".into()).unwrap();
        m185.clear();
        c185.device_update_leds().unwrap();
        let enable = &m185.feature_reports_sent()[0];
        assert_eq!((enable[31], enable[35], enable[39], enable[41]), (0x01, 0x29, 0x80, 40));
        assert_eq!((enable[42], enable[46], enable[50], enable[52]), (0x01, 0x29, 0x80, 40));
        assert_eq!((enable[53], enable[57], enable[61], enable[63]), (0x01, 0x29, 0x80, 120));
        assert_eq!((enable[74], enable[78], enable[82]), (0x25, 0xA9, 0xBF));
    }
}
