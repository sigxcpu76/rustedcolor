use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const MSI_VID: u16 = 0x1462;
pub const MSI_MONITOR_PID: u16 = 0x3FA4;

pub const MSI_MONITOR_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(MSI_VID), Some(MSI_MONITOR_PID))];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MsiMonitorProto {
    Legacy0x71,
    Extended0x72 { leds: u32 },
}

pub struct MsiMonitorController {
    dev: Box<dyn HidTransport>,
    proto: MsiMonitorProto,
    state: ControllerState,
}

impl MsiMonitorController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let mut req = [0u8; 64];
        req[0] = 0x01;
        req[1] = 0xB0;
        let _ = dev.write(&req);
        let mut reply = [0u8; 64];
        let proto = match dev.read_timeout(&mut reply, 50) {
            Ok(n) if n >= 4 && reply[1] == 0x5A => MsiMonitorProto::Extended0x72 { leds: 24 },
            _ => MsiMonitorProto::Legacy0x71,
        };
        Self::open_with_proto(dev, proto, location)
    }

    pub fn open_with_proto(dev: Box<dyn HidTransport>, proto: MsiMonitorProto, location: String) -> Result<Self> {
        let led_count = match proto {
            MsiMonitorProto::Legacy0x71 => 9,
            MsiMonitorProto::Extended0x72 { leds } => leds,
        };
        let modes = match proto {
            MsiMonitorProto::Legacy0x71 => vec![
                Mode { name: "Direct".into(), value: 0x01, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Static".into(), value: 0x01, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                Mode { name: "Breathing".into(), value: 0x02, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                Mode { name: "Rainbow".into(), value: 0x1A, flags: ModeFlags::empty(), color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Off".into(), value: 0x00, flags: ModeFlags::empty(), color_mode: ModeColorMode::None, ..Default::default() },
            ],
            MsiMonitorProto::Extended0x72 { .. } => vec![
                Mode { name: "Direct".into(), value: 1, flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, brightness_max: 100, brightness: 100, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Static".into(), value: 1, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 100, brightness: 100, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                Mode { name: "Breathing".into(), value: 2, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], brightness_max: 100, brightness: 100, color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                Mode { name: "Rainbow Wave".into(), value: 26, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, speed_max: 2, speed: 1, brightness_max: 100, brightness: 100, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Off".into(), value: 0, flags: ModeFlags::MANUAL_SAVE, color_mode: ModeColorMode::None, ..Default::default() },
            ],
        };

        let mut state = ControllerState {
            name: "MSI Monitor (Gaming Controller)".into(),
            vendor: "MSI".into(),
            description: format!("MSI Gaming Monitor ({proto:?})"),
            location,
            device_type: DeviceType::Monitor,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Rear".into(),
                zone_type: ZoneType::Linear,
                leds_count: led_count,
                leds_min: led_count,
                leds_max: led_count,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({led_count} LEDs)", state.name);
        Ok(Self { dev, proto, state })
    }

    fn send_packet(&self, is_direct: bool, save: bool) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        match self.proto {
            MsiMonitorProto::Legacy0x71 => {
                let mut pkt = [0u8; 78];
                pkt[0] = 0x71;
                pkt[1] = 0x01;
                pkt[5] = 0x01;
                pkt[6] = 0x64;
                pkt[12] = mode.value as u8;
                pkt[16] = 0x01;
                pkt[17] = 0x64;
                for i in 0..9 {
                    pkt[23 + i * 3] = 0xFF;
                    let c = if is_direct {
                        self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK)
                    } else {
                        mode.colors.first().copied().unwrap_or(RgbColor::WHITE)
                    };
                    pkt[50 + i * 3] = c.r();
                    pkt[51 + i * 3] = c.g();
                    pkt[52 + i * 3] = c.b();
                }
                pkt[77] = if is_direct { 0x00 } else { 0x01 };
                self.dev.send_feature_report(&pkt)
            }
            MsiMonitorProto::Extended0x72 { .. } => {
                let mut pkt = [0u8; 168];
                pkt[0] = 0x72;
                let c1 = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
                for off in [1usize, 12] {
                    pkt[off] = mode.value as u8;
                    pkt[off + 1] = c1.r();
                    pkt[off + 2] = c1.g();
                    pkt[off + 3] = c1.b();
                    pkt[off + 4] = mode.speed as u8;
                    pkt[off + 5] = mode.brightness as u8;
                    pkt[off + 9] = if is_direct { 0x80 } else { 0x00 };
                }
                if is_direct {
                    for (i, c) in self.state.colors.iter().take(24).enumerate() {
                        pkt[95 + i * 3] = c.r();
                        pkt[96 + i * 3] = c.g();
                        pkt[97 + i * 3] = c.b();
                    }
                }
                pkt[167] = if save { 0x01 } else { 0x00 };
                self.dev.send_feature_report(&pkt)
            }
        }
    }
}

impl RgbController for MsiMonitorController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.send_packet(true, false) }
    fn device_update_mode(&mut self) -> Result<()> {
        let is_direct = self.state.active_mode == 0;
        self.send_packet(is_direct, false)
    }
    fn device_save_mode(&mut self) -> Result<()> {
        let is_direct = self.state.active_mode == 0;
        self.send_packet(is_direct, true)
    }
}

pub fn matches_msi_monitor(info: &HidDeviceInfo) -> bool {
    info.vendor_id == MSI_VID
        && info.product_id == MSI_MONITOR_PID
        && (info.interface_number == -1 || info.interface_number == 0)
        && (info.usage_page == 0 || (info.usage_page == 0x01 && info.usage == 0))
}

pub fn detect_msi_monitor(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_msi_monitor(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match MsiMonitorController::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init MSI Monitor: {e}"),
            },
            Err(e) => warn!("Failed to open MSI Monitor: {e}"),
        }
    }
    found
}
