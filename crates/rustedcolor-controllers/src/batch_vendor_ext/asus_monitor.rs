use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const ASUS_VID: u16 = 0x0B05;

struct MonitorSpec {
    pid: u16,
    name: &'static str,
    iface: i32,
}

const ASUS_MONITORS: &[MonitorSpec] = &[
    MonitorSpec { pid: 0x1BA3, name: "Asus ROG STRIX XG27AQDMG", iface: 1 },
    MonitorSpec { pid: 0x1BC9, name: "Asus ROG STRIX XG27ACDNG", iface: 1 },
    MonitorSpec { pid: 0x1BB4, name: "Asus ROG STRIX XG27UCG", iface: 1 },
    MonitorSpec { pid: 0x1B2B, name: "Asus ROG SWIFT PG32UCDM", iface: 1 },
    MonitorSpec { pid: 0x1C9B, name: "Asus ROG SWIFT PG32UCDMR", iface: 1 },
    MonitorSpec { pid: 0x1BCA, name: "Asus ROG SWIFT PG32UCDP", iface: 1 },
    MonitorSpec { pid: 0x1AC8, name: "Asus ROG Aura Monitor Light Bar", iface: 2 },
];

pub const ASUS_MONITOR_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(ASUS_VID), Some(0x1BA3)),
    (Some(ASUS_VID), Some(0x1BC9)),
    (Some(ASUS_VID), Some(0x1BB4)),
    (Some(ASUS_VID), Some(0x1B2B)),
    (Some(ASUS_VID), Some(0x1C9B)),
    (Some(ASUS_VID), Some(0x1BCA)),
    (Some(ASUS_VID), Some(0x1AC8)),
];

pub struct AsusMonitorController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AsusMonitorController {
    pub fn open(dev: Box<dyn HidTransport>, name: &str, location: String) -> Result<Self> {
        let mut req = [0u8; 65];
        req[0] = 0xEC;
        req[1] = 0xB0;
        let _ = dev.write(&req);
        let mut resp = [0u8; 65];
        let num_leds = match dev.read_timeout(&mut resp, 30) {
            Ok(n) if n > 32 && resp[32] > 0 => resp[32] as u32,
            _ => 12,
        };

        let mut init = [0u8; 65];
        init[0] = 0xEC;
        init[1] = 0x35;
        init[5] = 0xFF;
        init[8] = 0x01;
        let _ = dev.write(&init);

        let mut state = ControllerState {
            name: name.into(),
            vendor: "ASUS".into(),
            description: "ASUS ROG Monitor HID Device".into(),
            location,
            device_type: DeviceType::Monitor,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Monitor".into(),
                zone_type: ZoneType::Linear,
                leds_count: num_leds,
                leds_min: num_leds,
                leds_max: num_leds,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({num_leds} LEDs)", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for AsusMonitorController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let count = self.state.colors.len().min(20);
        let mut pkt = [0u8; 65];
        pkt[0] = 0xEC;
        pkt[1] = 0x40;
        pkt[2] = 0x84;
        pkt[4] = count as u8;
        for (i, c) in self.state.colors.iter().take(count).enumerate() {
            pkt[5 + i * 3] = c.r();
            pkt[6 + i * 3] = c.g();
            pkt[7 + i * 3] = c.b();
        }
        self.dev.write(&pkt)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn match_asus_monitor(info: &HidDeviceInfo) -> Option<&'static str> {
    if info.vendor_id != ASUS_VID {
        return None;
    }
    let spec = ASUS_MONITORS.iter().find(|s| s.pid == info.product_id)?;
    if info.interface_number != -1 && info.interface_number != spec.iface {
        return None;
    }
    if info.usage_page != 0 && (info.usage_page != 0xFF72 || info.usage != 0x00A1) {
        return None;
    }
    Some(spec.name)
}

pub fn detect_asus_monitor(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some(name) = match_asus_monitor(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match AsusMonitorController::open(Box::new(dev), name, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {name}: {e}"),
            },
            Err(e) => warn!("Failed to open {name}: {e}"),
        }
    }
    found
}
