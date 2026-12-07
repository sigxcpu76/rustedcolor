use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, MatrixMap, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const MSI_LAPTOP_VID: u16 = 0x1038;

pub const MSI_LAPTOP_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(MSI_LAPTOP_VID), Some(0x1122)),
    (Some(MSI_LAPTOP_VID), Some(0x1161)),
    (Some(MSI_LAPTOP_VID), Some(0x113A)),
    (Some(MSI_LAPTOP_VID), Some(0x114B)),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MsiLaptopKind {
    Klc,
    Alc,
    KlcLightbar,
}

pub struct MsiLaptopController {
    dev: Box<dyn HidTransport>,
    kind: MsiLaptopKind,
    state: ControllerState,
}

impl MsiLaptopController {
    pub fn open(dev: Box<dyn HidTransport>, name: &str, kind: MsiLaptopKind, location: String) -> Result<Self> {
        let (device_type, zones) = match kind {
            MsiLaptopKind::Klc => (
                DeviceType::Keyboard,
                vec![Zone {
                    name: "Keyboard".into(),
                    zone_type: ZoneType::Matrix,
                    leds_count: 102,
                    leds_min: 102,
                    leds_max: 102,
                    matrix_map: Some(MatrixMap {
                        height: 6,
                        width: 23,
                        map: (0..102).chain(std::iter::repeat(u32::MAX).take(6 * 23 - 102)).collect(),
                    }),
                    ..Default::default()
                }],
            ),
            MsiLaptopKind::Alc => (
                DeviceType::Laptop,
                vec![
                    Zone { name: "Lightbar".into(), zone_type: ZoneType::Linear, leds_count: 3, leds_min: 3, leds_max: 3, ..Default::default() },
                    Zone { name: "Logo".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                ],
            ),
            MsiLaptopKind::KlcLightbar => (
                DeviceType::Laptop,
                vec![
                    Zone { name: "Logo".into(), zone_type: ZoneType::Single, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                    Zone { name: "Lightbar".into(), zone_type: ZoneType::Linear, leds_count: 52, leds_min: 52, leds_max: 52, ..Default::default() },
                ],
            ),
        };

        let mut state = ControllerState {
            name: name.into(),
            vendor: "MSI".into(),
            description: format!("MSI Laptop Per-Key/Lightbar HID ({kind:?})"),
            location,
            device_type,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({} LEDs)", state.name, state.colors.len());
        Ok(Self { dev, kind, state })
    }
}

impl RgbController for MsiLaptopController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        match self.kind {
            MsiLaptopKind::Klc | MsiLaptopKind::Alc => {
                let mut pkt = [0u8; 525];
                pkt[1] = 0x0C;
                pkt[3] = if self.kind == MsiLaptopKind::Klc { 0x66 } else { 0x06 };
                for i in 0..130 {
                    let base = 5 + i * 4;
                    if i < self.state.colors.len() {
                        let c = self.state.colors[i];
                        let led_id = if self.kind == MsiLaptopKind::Klc { (i + 4) as u8 } else { i as u8 };
                        pkt[base] = led_id;
                        pkt[base + 1] = c.r();
                        pkt[base + 2] = c.g();
                        pkt[base + 3] = c.b();
                    } else {
                        pkt[base] = 0xFF;
                    }
                }
                self.dev.send_feature_report(&pkt)
            }
            MsiLaptopKind::KlcLightbar => {
                for (chunk_idx, chunk) in self.state.colors.chunks(30).enumerate() {
                    let mut pkt = [0u8; 525];
                    pkt[1] = 0x0E;
                    pkt[3] = chunk.len() as u8;
                    for (i, c) in chunk.iter().enumerate() {
                        let base = 5 + i * 12;
                        pkt[base] = c.r();
                        pkt[base + 1] = c.g();
                        pkt[base + 2] = c.b();
                        pkt[base + 9] = 0x01;
                        pkt[base + 11] = (chunk_idx * 30 + i) as u8;
                    }
                    self.dev.send_feature_report(&pkt)?;
                }
                let mut commit = [0u8; 65];
                commit[1] = 0x0D;
                commit[3] = 0x02;
                self.dev.write(&commit)?;
                Ok(())
            }
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn match_msi_laptop(info: &HidDeviceInfo) -> Option<(&'static str, MsiLaptopKind)> {
    if info.vendor_id != MSI_LAPTOP_VID {
        return None;
    }
    if info.interface_number != -1 && info.interface_number != 0 {
        return None;
    }
    match info.product_id {
        0x1122 => Some(("MSI Laptop Keyboard", MsiLaptopKind::Klc)),
        0x1161 => Some(("MSI Laptop Lightbar", MsiLaptopKind::Alc)),
        0x113A => Some(("MSI GE68HX Keyboard", MsiLaptopKind::Klc)),
        0x114B => Some(("MSI GE68HX Lightbar", MsiLaptopKind::KlcLightbar)),
        _ => None,
    }
}

pub fn detect_msi_laptop(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some((name, kind)) = match_msi_laptop(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiLaptopController::open(Box::new(dev), name, kind, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {name}: {e}"),
            },
            Err(e) => warn!("Failed to open {name}: {e}"),
        }
    }
    found
}
