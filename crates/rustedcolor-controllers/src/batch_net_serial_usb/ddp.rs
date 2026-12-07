use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags,
    NativeUdpTransport, RgbColor, RgbController, SettingsManager, UdpTransport, Zone, ZoneType,
};
use tracing::warn;

pub const DDP_DEFAULT_PORT: u16 = 4048;
pub const DDP_HEADER_SIZE: usize = 10;
pub const DDP_MAX_DATA_SIZE: usize = 1440;
pub const DDP_FLAG_VER_1: u8 = 0x40;
pub const DDP_FLAG_PUSH: u8 = 0x01;
pub const DDP_TYPE_RGB_SIMPLE: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DdpDevice {
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub num_leds: u32,
}

pub struct DdpController {
    devices: Vec<DdpDevice>,
    transports: Vec<Box<dyn UdpTransport>>,
    sequence_number: u8,
    state: ControllerState,
}

impl DdpController {
    pub fn with_transports(
        devices: Vec<DdpDevice>,
        transports: Vec<Box<dyn UdpTransport>>,
    ) -> Self {
        let mut name = "DDP Device Group".to_string();
        if devices.len() == 1 {
            name = devices[0].name.clone();
        } else if let Some(first) = devices.first()
            && !first.ip.is_empty()
        {
            name = format!("DDP Device Group ({})", first.ip);
        }

        let location = if let Some(first) = devices.first()
            && !first.ip.is_empty()
        {
            format!("DDP: {}:{}", first.ip, first.port)
        } else {
            "DDP: ".to_string()
        };

        let mut zones = Vec::with_capacity(devices.len());
        let mut leds = Vec::new();
        for dev in &devices {
            zones.push(Zone {
                name: dev.name.clone(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: dev.num_leds,
                leds_min: dev.num_leds,
                leds_max: dev.num_leds,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            for led_idx in 0..dev.num_leds {
                leds.push(Led {
                    name: format!("{} LED {}", dev.name, led_idx + 1),
                    value: led_idx,
                });
            }
        }

        let mut state = ControllerState {
            name,
            vendor: String::new(),
            description: "Distributed Display Protocol Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            devices,
            transports,
            sequence_number: 0,
            state,
        }
    }

    pub fn build_packet(sequence: u8, offset: u32, payload: &[u8]) -> Vec<u8> {
        let length = payload.len() as u16;
        let mut packet = Vec::with_capacity(DDP_HEADER_SIZE + payload.len());
        packet.push(DDP_FLAG_VER_1 | DDP_FLAG_PUSH);
        packet.push(sequence & 0x0F);
        packet.push(DDP_TYPE_RGB_SIMPLE);
        packet.push(1); // dest_id
        packet.extend_from_slice(&offset.to_be_bytes());
        packet.extend_from_slice(&length.to_be_bytes());
        packet.extend_from_slice(payload);
        packet
    }

    fn send_colors(&mut self) -> Result<()> {
        if self.transports.is_empty() {
            return Ok(());
        }
        let brightness_scale = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.brightness as f32 / 100.0)
            .unwrap_or(1.0);

        let mut color_index = 0usize;
        for (dev_idx, dev) in self.devices.iter().enumerate() {
            if color_index >= self.state.colors.len() {
                break;
            }
            let num_leds = dev.num_leds as usize;
            let total_bytes = num_leds * 3;
            let mut device_data = vec![0u8; total_bytes];
            for led_idx in 0..num_leds {
                let Some(&c) = self.state.colors.get(color_index + led_idx) else {
                    break;
                };
                let off = led_idx * 3;
                device_data[off] = ((c.r() as f32) * brightness_scale) as u8;
                device_data[off + 1] = ((c.g() as f32) * brightness_scale) as u8;
                device_data[off + 2] = ((c.b() as f32) * brightness_scale) as u8;
            }

            let transport_idx = dev_idx.min(self.transports.len() - 1);
            let mut bytes_sent = 0usize;
            while bytes_sent < total_bytes {
                let chunk_size = DDP_MAX_DATA_SIZE.min(total_bytes - bytes_sent);
                let pkt = Self::build_packet(
                    self.sequence_number,
                    bytes_sent as u32,
                    &device_data[bytes_sent..bytes_sent + chunk_size],
                );
                let target = format!("{}:{}", dev.ip, dev.port);
                let _ = self.transports[transport_idx].send_to(&target, &pkt)?;
                bytes_sent += chunk_size;
            }
            color_index += num_leds;
        }
        self.sequence_number = self.sequence_number.wrapping_add(1);
        Ok(())
    }
}

impl RgbController for DdpController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_colors()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn parse_ddp_groups(settings: &SettingsManager) -> Vec<Vec<DdpDevice>> {
    let mut device_lists: Vec<Vec<DdpDevice>> = Vec::new();
    let Some(section) = settings.get_section("DDPDevices") else {
        return device_lists;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return device_lists;
    };
    for (idx, entry) in devices.iter().enumerate() {
        let mut name = entry
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let ip = entry
            .get("ip")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let port = entry
            .get("port")
            .and_then(|v| v.as_u64())
            .map(|p| p as u16)
            .unwrap_or(DDP_DEFAULT_PORT);
        let num_leds = entry
            .get("num_leds")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;

        if name.is_empty() {
            name = format!("DDP Device {}", idx + 1);
        }
        if ip.is_empty() || num_leds == 0 {
            continue;
        }
        let dev = DdpDevice {
            name,
            ip,
            port,
            num_leds,
        };

        if let Some(group) = device_lists
            .iter_mut()
            .find(|g| g.iter().any(|e| e.ip == dev.ip && e.port == dev.port))
        {
            group.push(dev);
        } else {
            device_lists.push(vec![dev]);
        }
    }
    device_lists
}

pub fn detect_ddp(
    settings: &SettingsManager,
    _i2c_buses: &[rustedcolor_core::I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for group in parse_ddp_groups(settings) {
        let mut transports: Vec<Box<dyn UdpTransport>> = Vec::with_capacity(group.len());
        let mut ok = true;
        for dev in &group {
            let remote = format!("{}:{}", dev.ip, dev.port);
            match NativeUdpTransport::bind("0.0.0.0:0") {
                Ok(sock) => transports.push(Box::new(sock)),
                Err(e) => {
                    warn!("DDP failed to create UDP socket for {remote}: {e}");
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            out.push(Box::new(DdpController::with_transports(group, transports)));
        }
    }
    out
}

#[allow(dead_code)]
fn _scale_color(c: RgbColor, s: f32) -> [u8; 3] {
    [
        (c.r() as f32 * s) as u8,
        (c.g() as f32 * s) as u8,
        (c.b() as f32 * s) as u8,
    ]
}
