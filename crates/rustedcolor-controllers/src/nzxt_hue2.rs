use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const NZXT_VID: u16 = 0x1E71;

struct NzxtHue2Spec {
    pid: u16,
    name: &'static str,
    channels: usize,
}

const NZXT_DEVICES: &[NzxtHue2Spec] = &[
    NzxtHue2Spec { pid: 0x2001, name: "NZXT Hue 2", channels: 4 },
    NzxtHue2Spec { pid: 0x2002, name: "NZXT Hue 2 Ambient", channels: 2 },
    NzxtHue2Spec { pid: 0x2006, name: "NZXT Smart Device V2", channels: 2 },
    NzxtHue2Spec { pid: 0x2009, name: "NZXT RGB & Fan Controller", channels: 2 },
    NzxtHue2Spec { pid: 0x2011, name: "NZXT RGB & Fan Controller V2", channels: 6 },
];

pub struct NzxtHue2Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl NzxtHue2Controller {
    fn open(dev: Box<dyn HidTransport>, spec: &NzxtHue2Spec, location: String) -> Result<Self> {
        let zones: Vec<Zone> = (0..spec.channels)
            .map(|ch| Zone {
                name: format!("Channel {}", ch + 1),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 40,
                ..Default::default()
            })
            .collect();

        let mut state = ControllerState {
            name: spec.name.into(),
            vendor: "NZXT".into(),
            description: "NZXT Hue 2 Controller".into(),
            location,
            device_type: DeviceType::LedStrip,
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
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_channel(&self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        // Hue 2 direct packets: [0x22, 0x10|pkt_idx, 1<<ch, 0x00, GRB...] (max 20 LEDs/pkt)
        for (pkt_idx, chunk) in colors.chunks(20).enumerate() {
            let mut pkt = [0u8; 64];
            pkt[0] = 0x22;
            pkt[1] = 0x10 | (pkt_idx as u8);
            pkt[2] = 1u8 << channel;
            pkt[3] = 0x00;
            for (i, c) in chunk.iter().enumerate() {
                pkt[4 + i * 3] = c.g();
                pkt[5 + i * 3] = c.r();
                pkt[6 + i * 3] = c.b();
            }
            self.dev.write(&pkt)?;
        }
        // Apply
        let mut apply = [0u8; 64];
        apply[0] = 0x22;
        apply[1] = 0xA0;
        apply[2] = 1u8 << channel;
        apply[3] = 0x00;
        apply[4] = 0x01;
        apply[6] = 0x28;
        apply[9] = 0x80;
        apply[11] = 0x32;
        self.dev.write(&apply)?;
        Ok(())
    }
}

impl RgbController for NzxtHue2Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for z_idx in 0..self.state.zones.len() {
            if let Some(cols) = self.state.zone_colors(z_idx) {
                let cols = cols.to_vec();
                self.send_channel(z_idx as u8, &cols)?;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_nzxt_hue2(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != NZXT_VID {
            continue;
        }
        let Some(spec) = NZXT_DEVICES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match NzxtHue2Controller::open(Box::new(dev), spec, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
