use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const ASUS_VID: u16 = 0x0B05;

pub const ASUS_AURA_CORE_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ASUS_VID), Some(0x1854)),
    (Some(ASUS_VID), Some(0x1866)),
    (Some(ASUS_VID), Some(0x1869)),
    (Some(ASUS_VID), Some(0x19B6)),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AuraCoreVariant {
    Keyboard,
    Ga15dh,
    Laptop { single_zone: bool },
}

pub struct AsusAuraCoreController {
    dev: Box<dyn HidTransport>,
    variant: AuraCoreVariant,
    state: ControllerState,
}

impl AsusAuraCoreController {
    pub fn open_core(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let mut probe_5d = [0u8; 64];
        probe_5d[0] = 0x5D;
        let variant = if dev.get_feature_report(&mut probe_5d).is_ok() {
            AuraCoreVariant::Keyboard
        } else {
            let mut probe_5e = [0u8; 64];
            probe_5e[0] = 0x5E;
            if dev.get_feature_report(&mut probe_5e).is_ok() {
                AuraCoreVariant::Ga15dh
            } else {
                AuraCoreVariant::Keyboard
            }
        };

        if variant == AuraCoreVariant::Ga15dh {
            let mut hs1 = [0u8; 64];
            hs1[0] = 0x5E;
            hs1[1..15].copy_from_slice(b"ASUS Tech.Inc.");
            let _ = dev.send_feature_report(&hs1);
            let mut r1 = [0u8; 64];
            r1[0] = 0x5E;
            let _ = dev.get_feature_report(&mut r1);

            let mut hs2 = [0u8; 64];
            hs2[0] = 0x5E;
            hs2[1] = 0x05;
            hs2[2] = 0x20;
            hs2[3] = 0x31;
            hs2[5] = 0x10;
            let _ = dev.send_feature_report(&hs2);
            let mut r2 = [0u8; 64];
            r2[0] = 0x5E;
            let _ = dev.get_feature_report(&mut r2);
        }

        Self::open_with_variant(dev, &format!("ASUS Aura Core (0x{pid:04X})"), variant, location)
    }

    pub fn open_laptop(dev: Box<dyn HidTransport>, name: &str, single_zone: bool, location: String) -> Result<Self> {
        let mut req = [0u8; 64];
        req[0] = 0x5D;
        req[1] = 0x05;
        req[2] = 0x20;
        req[3] = 0x31;
        req[5] = 0x10;
        let _ = dev.send_feature_report(&req);
        let mut resp = [0u8; 64];
        resp[0] = 0x5D;
        let _ = dev.get_feature_report(&mut resp);
        let mut init = [0u8; 64];
        init[0] = 0x5D;
        init[1] = 0xBC;
        let _ = dev.send_feature_report(&init);
        Self::open_with_variant(dev, name, AuraCoreVariant::Laptop { single_zone }, location)
    }

    pub fn open_with_variant(
        dev: Box<dyn HidTransport>,
        name: &str,
        variant: AuraCoreVariant,
        location: String,
    ) -> Result<Self> {
        let (device_type, zones, modes) = match variant {
            AuraCoreVariant::Keyboard => (
                DeviceType::Keyboard,
                vec![Zone {
                    name: "Keyboard".into(),
                    zone_type: ZoneType::Single,
                    leds_count: 4,
                    leds_min: 4,
                    leds_max: 4,
                    ..Default::default()
                }],
                vec![
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Color Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, color_mode: ModeColorMode::None, ..Default::default() },
                ],
            ),
            AuraCoreVariant::Ga15dh => (
                DeviceType::DesktopOrCase_Placeholder,
                vec![Zone {
                    name: "GA15DH".into(),
                    zone_type: ZoneType::Linear,
                    leds_count: 20,
                    leds_min: 20,
                    leds_max: 20,
                    ..Default::default()
                }],
                vec![
                    Mode { name: "Direct".into(), value: 255, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                    Mode { name: "Static".into(), value: 0, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Breathing".into(), value: 1, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                    Mode { name: "Color Cycle".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Rainbow".into(), value: 3, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, color_mode: ModeColorMode::None, ..Default::default() },
                    Mode { name: "Strobe".into(), value: 10, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                ],
            ),
            AuraCoreVariant::Laptop { single_zone } => {
                let zones = if single_zone {
                    vec![Zone {
                        name: "Keyboard".into(),
                        zone_type: ZoneType::Single,
                        leds_count: 1,
                        leds_min: 1,
                        leds_max: 1,
                        ..Default::default()
                    }]
                } else {
                    vec![
                        Zone {
                            name: "Keyboard".into(),
                            zone_type: ZoneType::Matrix,
                            leds_count: 167,
                            leds_min: 167,
                            leds_max: 167,
                            ..Default::default()
                        },
                        Zone {
                            name: "Lightbar".into(),
                            zone_type: ZoneType::Linear,
                            leds_count: 6,
                            leds_min: 6,
                            leds_max: 6,
                            ..Default::default()
                        },
                    ]
                };
                (
                    DeviceType::Laptop,
                    zones,
                    vec![
                        Mode { name: "Direct".into(), value: 0xFF, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::PerLed, ..Default::default() },
                        Mode { name: "Static".into(), value: 0x00, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                        Mode { name: "Breathing".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 2, colors: vec![RgbColor::WHITE, RgbColor::BLACK], brightness_max: 3, brightness: 3, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                        Mode { name: "Spectrum Cycle".into(), value: 0x02, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, brightness_max: 3, brightness: 3, color_mode: ModeColorMode::None, ..Default::default() },
                    ],
                )
            }
        };

        let mut state = ControllerState {
            name: name.into(),
            vendor: "ASUS".into(),
            description: "ASUS Aura Core Device".into(),
            location,
            device_type: match device_type {
                DeviceType::DesktopOrCase_Placeholder => DeviceType::Case,
                other => other,
            },
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({variant:?})", state.name);
        Ok(Self { dev, variant, state })
    }

    pub fn variant(&self) -> AuraCoreVariant {
        self.variant
    }
}

#[allow(non_upper_case_globals)]
trait DeviceTypeExt {
    const DesktopOrCase_Placeholder: DeviceType = DeviceType::Case;
}
impl DeviceTypeExt for DeviceType {}

impl RgbController for AsusAuraCoreController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.variant {
            AuraCoreVariant::Keyboard => {
                for (z, &c) in self.state.colors.iter().enumerate() {
                    let mut pkt = [0u8; 17];
                    pkt[0] = 0x5D;
                    pkt[1] = 0xB3;
                    pkt[2] = (z + 1) as u8;
                    pkt[3] = mode.value as u8;
                    pkt[4] = c.r();
                    pkt[5] = c.g();
                    pkt[6] = c.b();
                    pkt[7] = match mode.speed { 0 => 0xE1, 1 => 0xEB, _ => 0xF5 };
                    pkt[8] = if mode.direction == ModeDirection::Left { 1 } else { 0 };
                    self.dev.send_feature_report(&pkt)?;
                }
                let mut set_pkt = [0u8; 17];
                set_pkt[0] = 0x5D; set_pkt[1] = 0xB5;
                self.dev.send_feature_report(&set_pkt)
            }
            AuraCoreVariant::Ga15dh => {
                if mode.value == 255 {
                    let mut init = [0u8; 64];
                    init[0] = 0x5E; init[1] = 0xBC; init[2] = 0xD0;
                    self.dev.send_feature_report(&init)?;
                    for (msg_num, chunk) in self.state.colors.chunks(16).enumerate() {
                        let mut pkt = [0u8; 64];
                        pkt[0] = 0x5E; pkt[1] = 0xBC; pkt[2] = 0xD0;
                        pkt[3] = 0x01; pkt[4] = 0x02; pkt[6] = msg_num as u8; pkt[7] = chunk.len() as u8;
                        for (i, c) in chunk.iter().enumerate() {
                            pkt[9 + i * 3] = c.r();
                            pkt[10 + i * 3] = c.g();
                            pkt[11 + i * 3] = c.b();
                        }
                        self.dev.send_feature_report(&pkt)?;
                    }
                    Ok(())
                } else {
                    self.device_update_mode()
                }
            }
            AuraCoreVariant::Laptop { single_zone } => {
                if mode.value == 0xFF {
                    if single_zone {
                        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                        let mut pkt = [0u8; 64];
                        pkt[0] = 0x5D; pkt[1] = 0xBC; pkt[2] = 0x01; pkt[3] = 0x01;
                        pkt[9] = c.r(); pkt[10] = c.g(); pkt[11] = c.b();
                        self.dev.send_feature_report(&pkt)
                    } else {
                        let kb_len = self.state.colors.len().min(167);
                        for (pkt_idx, chunk) in self.state.colors[..kb_len].chunks(16).enumerate() {
                            let mut pkt = [0u8; 64];
                            pkt[0] = 0x5D; pkt[1] = 0xBC; pkt[3] = 0x01; pkt[4] = 0x01; pkt[5] = 0x01;
                            pkt[6] = (pkt_idx * 16) as u8;
                            pkt[7] = chunk.len() as u8;
                            for (i, c) in chunk.iter().enumerate() {
                                pkt[9 + i * 3] = c.r();
                                pkt[10 + i * 3] = c.g();
                                pkt[11 + i * 3] = c.b();
                            }
                            self.dev.send_feature_report(&pkt)?;
                        }
                        if self.state.colors.len() > 167 {
                            let mut pkt = [0u8; 64];
                            pkt[0] = 0x5D;
                            pkt[1] = 0xBC;
                            pkt[3] = 0x01;
                            pkt[4] = 0x04;
                            for (i, c) in self.state.colors[167..].iter().take(18).enumerate() {
                                pkt[9 + i * 3] = c.r();
                                pkt[10 + i * 3] = c.g();
                                pkt[11 + i * 3] = c.b();
                            }
                            self.dev.send_feature_report(&pkt)?;
                        }
                        Ok(())
                    }
                } else {
                    self.device_update_mode()
                }
            }
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        let c = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
        match self.variant {
            AuraCoreVariant::Keyboard => self.device_update_leds(),
            AuraCoreVariant::Ga15dh => {
                if mode.value == 255 {
                    return self.device_update_leds();
                }
                let mut pkt = [0u8; 64];
                pkt[0] = 0x5E; pkt[1] = 0xB3; pkt[3] = mode.value as u8;
                pkt[4] = c.r(); pkt[5] = c.g(); pkt[6] = c.b();
                pkt[7] = match mode.speed { 0 => 0xE1, 1 => 0xEB, _ => 0xF5 };
                pkt[8] = if mode.direction == ModeDirection::Left { 1 } else { 0 };
                self.dev.send_feature_report(&pkt)?;
                let mut set_pkt = [0u8; 64];
                set_pkt[0] = 0x5E; set_pkt[1] = 0xB5;
                self.dev.send_feature_report(&set_pkt)
            }
            AuraCoreVariant::Laptop { .. } => {
                if mode.value == 0xFF {
                    let mut init = [0u8; 64];
                    init[0] = 0x5D;
                    init[1] = 0xBC;
                    self.dev.send_feature_report(&init)?;
                    return self.device_update_leds();
                }
                let mut br = [0u8; 64];
                br[0] = 0x5D; br[1] = 0xBA; br[2] = 0xC5; br[3] = 0xC4; br[4] = mode.brightness as u8;
                self.dev.send_feature_report(&br)?;
                let mut pkt = [0u8; 64];
                pkt[0] = 0x5D; pkt[1] = 0xB3; pkt[3] = mode.value as u8;
                pkt[4] = c.r(); pkt[5] = c.g(); pkt[6] = c.b();
                pkt[7] = match mode.speed { 0 => 0xE1, 1 => 0xEB, _ => 0xF5 };
                pkt[8] = if mode.direction == ModeDirection::Left { 1 } else { 0 };
                self.dev.send_feature_report(&pkt)?;
                let mut app = [0u8; 64];
                app[0] = 0x5D; app[1] = 0xB4;
                self.dev.send_feature_report(&app)
            }
        }
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let report_id = match self.variant {
            AuraCoreVariant::Ga15dh => 0x5E,
            _ => 0x5D,
        };
        let mut pkt = [0u8; 64];
        pkt[0] = report_id;
        pkt[1] = 0xB4;
        self.dev.send_feature_report(&pkt)
    }
}

pub fn detect_asus_aura_core(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != ASUS_VID {
            continue;
        }
        let is_laptop = matches!(info.product_id, 0x19B6 | 0x1866)
            && (info.usage_page == 0xFF31 && info.usage == 0x79);
        let is_core = matches!(info.product_id, 0x1854 | 0x1866 | 0x1869) && !is_laptop;
        if !is_laptop && !is_core {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => {
                let res = if is_laptop {
                    let name = if info.product_id == 0x19B6 { "ASUS ROG Strix SCAR 15" } else { "ASUS ROG Strix SCAR 17" };
                    AsusAuraCoreController::open_laptop(Box::new(dev), name, false, format!("HID: {}", info.path_str))
                } else {
                    AsusAuraCoreController::open_core(Box::new(dev), info.product_id, format!("HID: {}", info.path_str))
                };
                match res {
                    Ok(c) => found.push(Box::new(c)),
                    Err(e) => warn!("Failed to init ASUS Aura Core: {e}"),
                }
            }
            Err(e) => warn!("Failed to open ASUS Aura Core: {e}"),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;

    #[test]
    fn regression_laptop_167_keys_and_0x04_lightbar_packet() {
        let mock = MockHidTransport::new();
        let mut laptop = AsusAuraCoreController::open_laptop(
            Box::new(mock.clone()),
            "ASUS ROG Strix SCAR 15",
            false,
            "HID: 0".into(),
        )
        .unwrap();
        let init_reports = mock.feature_reports_sent();
        assert!(init_reports.iter().any(|p| p[0] == 0x5D && p[1] == 0xBC && p[4] == 0x00));
        assert_eq!(laptop.state().zones[0].leds_count, 167);
        assert!(laptop.state().colors.len() > 167);

        mock.clear();
        laptop.state_mut().set_led(0, RgbColor::RED).unwrap();
        laptop.state_mut().set_led(167, RgbColor::BLUE).unwrap();
        laptop.device_update_leds().unwrap();
        let reports = mock.feature_reports_sent();
        let kb_packets: Vec<_> = reports.iter().filter(|p| p[1] == 0xBC && p[4] == 0x01).collect();
        assert_eq!(kb_packets.len(), 11);
        assert_eq!(kb_packets[10][6], 160);
        assert_eq!(kb_packets[10][7], 7);
        let lid = reports.iter().find(|p| p[1] == 0xBC && p[4] == 0x04).expect("missing 0x04 lid/lightbar packet");
        assert_eq!(&lid[9..12], &[0x00, 0x00, 0xFF]);
    }
}
