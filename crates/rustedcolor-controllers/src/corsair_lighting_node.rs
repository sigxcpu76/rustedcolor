use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;
const CORSAIR_PKT_LEN: usize = 65;

struct CorsairNodeSpec {
    pid: u16,
    name: &'static str,
    channels: usize,
}

const CORSAIR_NODES: &[CorsairNodeSpec] = &[
    CorsairNodeSpec { pid: 0x0C0B, name: "Corsair Lighting Node PRO", channels: 2 },
    CorsairNodeSpec { pid: 0x0C10, name: "Corsair Commander PRO", channels: 2 },
    CorsairNodeSpec { pid: 0x0C1A, name: "Corsair Lighting Node CORE", channels: 1 },
];

pub struct CorsairLightingNodeController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CorsairLightingNodeController {
    fn open(dev: Box<dyn HidTransport>, spec: &CorsairNodeSpec, location: String) -> Result<Self> {
        let zones: Vec<Zone> = (0..spec.channels)
            .map(|ch| Zone {
                name: format!("LED Channel {}", ch + 1),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 204,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            })
            .collect();

        let mut state = ControllerState {
            name: spec.name.into(),
            vendor: "Corsair".into(),
            description: "Corsair Lighting Protocol Device".into(),
            version: String::new(),
            serial: String::new(),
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
            leds: Vec::new(),
            colors: Vec::new(),
        };
        state.setup_colors();

        let ctrl = Self { dev, state };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_channel_direct(&self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        // Reset & set software mode on channel
        let mut reset = [0u8; CORSAIR_PKT_LEN];
        reset[1] = 0x37;
        reset[2] = channel;
        let _ = self.dev.write(&reset);

        let mut mode_pkt = [0u8; CORSAIR_PKT_LEN];
        mode_pkt[1] = 0x38;
        mode_pkt[2] = channel;
        mode_pkt[3] = 0x02; // software mode
        let _ = self.dev.write(&mode_pkt);

        // Write R, G, B planes (command 0x32: max 50 bytes per packet)
        for (color_plane, extract) in [
            (0u8, (|c: RgbColor| c.r()) as fn(RgbColor) -> u8),
            (1u8, (|c: RgbColor| c.g()) as fn(RgbColor) -> u8),
            (2u8, (|c: RgbColor| c.b()) as fn(RgbColor) -> u8),
        ] {
            let mut offset = 0usize;
            while offset < colors.len() {
                let chunk = &colors[offset..(offset + 50).min(colors.len())];
                let mut pkt = [0u8; CORSAIR_PKT_LEN];
                pkt[1] = 0x32;
                pkt[2] = channel;
                pkt[3] = offset as u8;
                pkt[4] = chunk.len() as u8;
                pkt[5] = color_plane;
                for (i, &c) in chunk.iter().enumerate() {
                    pkt[6 + i] = extract(c);
                }
                self.dev.write(&pkt)?;
                offset += chunk.len();
            }
        }

        // Commit (0x33)
        let mut commit = [0u8; CORSAIR_PKT_LEN];
        commit[1] = 0x33;
        commit[2] = 0xFF;
        self.dev.write(&commit)?;
        Ok(())
    }
}

impl RgbController for CorsairLightingNodeController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for z_idx in 0..self.state.zones.len() {
            if let Some(cols) = self.state.zone_colors(z_idx) {
                let cols = cols.to_vec();
                self.send_channel_direct(z_idx as u8, &cols)?;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_corsair_lighting_node(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        let Some(spec) = CORSAIR_NODES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairLightingNodeController::open(
                Box::new(dev),
                spec,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
