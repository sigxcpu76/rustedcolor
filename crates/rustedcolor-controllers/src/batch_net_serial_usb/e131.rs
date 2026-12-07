use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags,
    NativeUdpTransport, RgbController, SettingsManager, UdpTransport, Zone, ZoneType,
};
use tracing::warn;

pub const E131_DEFAULT_PORT: u16 = 5568;
pub const E131_DEFAULT_PRIORITY: u8 = 0x64;
const E131_PREAMBLE_SIZE: u16 = 0x0010;
const E131_POSTAMBLE_SIZE: u16 = 0x0000;
const E131_ACN_PID: [u8; 12] = [
    0x41, 0x53, 0x43, 0x2d, 0x45, 0x31, 0x2e, 0x31, 0x37, 0x00, 0x00, 0x00,
];
const E131_ROOT_VECTOR: u32 = 0x0000_0004;
const E131_FRAME_VECTOR: u32 = 0x0000_0002;
const E131_DMP_VECTOR: u8 = 0x02;
const E131_DMP_TYPE: u8 = 0xA1;
const E131_DMP_FIRST_ADDR: u16 = 0x0000;
const E131_DMP_ADDR_INC: u16 = 0x0001;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct E131Device {
    pub name: String,
    pub ip: String,
    pub num_leds: u32,
    pub start_universe: u16,
    pub start_channel: u16,
    pub keepalive_time: u32,
    pub universe_size: u16,
}

impl Default for E131Device {
    fn default() -> Self {
        Self {
            name: String::new(),
            ip: String::new(),
            num_leds: 0,
            start_universe: 1,
            start_channel: 1,
            keepalive_time: 0,
            universe_size: 512,
        }
    }
}

#[derive(Clone, Debug)]
struct UniversePacket {
    universe: u16,
    dest_addr: String,
    seq_number: u8,
    num_slots: u16,
    prop_val: [u8; 513],
}

impl UniversePacket {
    fn new(universe: u16, num_slots: u16, multicast: bool, unicast_ip: &str) -> Self {
        let dest_addr = if multicast {
            format!(
                "239.255.{}.{}:{}",
                (universe >> 8) & 0xFF,
                universe & 0xFF,
                E131_DEFAULT_PORT
            )
        } else {
            format!("{unicast_ip}:{E131_DEFAULT_PORT}")
        };
        Self {
            universe,
            dest_addr,
            seq_number: 0,
            num_slots: num_slots.clamp(1, 512),
            prop_val: [0u8; 513],
        }
    }

    fn encode(&self) -> Vec<u8> {
        let prop_val_cnt = self.num_slots + 1;
        let dmp_length = 10 + prop_val_cnt;
        let frame_length = 77 + dmp_length;
        let root_length = 22 + frame_length;

        let mut pkt = Vec::with_capacity(126 + self.num_slots as usize);
        // Root Layer (38 bytes)
        pkt.extend_from_slice(&E131_PREAMBLE_SIZE.to_be_bytes());
        pkt.extend_from_slice(&E131_POSTAMBLE_SIZE.to_be_bytes());
        pkt.extend_from_slice(&E131_ACN_PID);
        pkt.extend_from_slice(&(0x7000 | root_length).to_be_bytes());
        pkt.extend_from_slice(&E131_ROOT_VECTOR.to_be_bytes());
        pkt.extend_from_slice(&[0u8; 16]); // CID

        // Framing Layer (77 bytes)
        pkt.extend_from_slice(&(0x7000 | frame_length).to_be_bytes());
        pkt.extend_from_slice(&E131_FRAME_VECTOR.to_be_bytes());
        let mut source_name = [0u8; 64];
        let src_bytes = b"OpenRGB";
        source_name[..src_bytes.len()].copy_from_slice(src_bytes);
        pkt.extend_from_slice(&source_name);
        pkt.push(E131_DEFAULT_PRIORITY);
        pkt.extend_from_slice(&0u16.to_be_bytes()); // reserved
        pkt.push(self.seq_number);
        pkt.push(0); // options
        pkt.extend_from_slice(&self.universe.to_be_bytes());

        // DMP Layer (10 + prop_val_cnt bytes)
        pkt.extend_from_slice(&(0x7000 | dmp_length).to_be_bytes());
        pkt.push(E131_DMP_VECTOR);
        pkt.push(E131_DMP_TYPE);
        pkt.extend_from_slice(&E131_DMP_FIRST_ADDR.to_be_bytes());
        pkt.extend_from_slice(&E131_DMP_ADDR_INC.to_be_bytes());
        pkt.extend_from_slice(&prop_val_cnt.to_be_bytes());
        pkt.extend_from_slice(&self.prop_val[..prop_val_cnt as usize]);

        pkt
    }
}

pub struct E131Controller {
    devices: Vec<E131Device>,
    transport: Box<dyn UdpTransport>,
    packets: Vec<UniversePacket>,
    state: ControllerState,
}

impl E131Controller {
    pub fn with_transport(devices: Vec<E131Device>, transport: Box<dyn UdpTransport>) -> Self {
        let mut multicast = false;
        let mut name = "E1.31 Device Group".to_string();
        if devices.len() == 1 {
            name = devices[0].name.clone();
        } else if let Some(first) = devices.first()
            && !first.ip.is_empty()
        {
            name = format!("E1.31 Device Group ({})", first.ip);
        }

        let mut location = "E1.31: ".to_string();
        if let Some(first) = devices.first()
            && !first.ip.is_empty()
        {
            location.push_str(&format!("Unicast {}, ", first.ip));
        } else {
            location.push_str("Multicast, ");
            multicast = true;
        }

        let mut universe_list: Vec<u16> = Vec::new();
        let mut packets: Vec<UniversePacket> = Vec::new();

        for dev in &devices {
            let usize_f = dev.universe_size.max(1) as f32;
            let total_universes =
                (((dev.num_leds * 3) + dev.start_channel as u32) as f32 / usize_f).ceil() as u16;
            for u_idx in 0..total_universes {
                let univ = dev.start_universe.saturating_add(u_idx);
                if !universe_list.contains(&univ) {
                    universe_list.push(univ);
                    let unicast_ip = devices.first().map(|d| d.ip.as_str()).unwrap_or("");
                    packets.push(UniversePacket::new(
                        univ,
                        dev.universe_size,
                        multicast,
                        unicast_ip,
                    ));
                }
            }
        }

        if universe_list.len() > 1 {
            location.push_str("Universes ");
        } else {
            location.push_str("Universe ");
        }
        let u_strs: Vec<String> = universe_list.iter().map(|u| u.to_string()).collect();
        location.push_str(&u_strs.join(", "));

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
                    name: format!("{} LED {}", dev.name, led_idx),
                    value: led_idx,
                });
            }
        }

        let mut state = ControllerState {
            name,
            vendor: String::new(),
            description: "E1.31 Streaming ACN Device".into(),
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
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            devices,
            transport,
            packets,
            state,
        }
    }
}

impl RgbController for E131Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_idx = 0usize;

        for dev in &self.devices {
            if dev.num_leds == 0 {
                continue;
            }
            let usize_f = dev.universe_size.max(1) as f32;
            let total_universes =
                (((dev.num_leds * 3) + dev.start_channel as u32) as f32 / usize_f).ceil() as u16;
            let mut channel_idx = dev.start_channel.max(1) as usize;
            let mut led_idx = 0u32;
            let mut rgb_idx = 0u8;
            let mut done = false;

            for u_idx in 0..total_universes {
                let universe = dev.start_universe.saturating_add(u_idx);
                for pkt in &mut self.packets {
                    if !done && pkt.universe == universe {
                        while !done && channel_idx <= dev.universe_size as usize && channel_idx < 513
                        {
                            let c = self
                                .state
                                .colors
                                .get(color_idx)
                                .copied()
                                .unwrap_or_default();
                            match rgb_idx {
                                0 => {
                                    pkt.prop_val[channel_idx] = c.r();
                                    rgb_idx = 1;
                                }
                                1 => {
                                    pkt.prop_val[channel_idx] = c.g();
                                    rgb_idx = 2;
                                }
                                _ => {
                                    pkt.prop_val[channel_idx] = c.b();
                                    rgb_idx = 0;
                                    led_idx += 1;
                                    color_idx += 1;
                                }
                            }
                            if led_idx >= dev.num_leds {
                                done = true;
                            }
                            channel_idx += 1;
                        }
                    }
                }
                channel_idx = 1;
            }
        }

        for pkt in &mut self.packets {
            let raw = pkt.encode();
            self.transport.send_to(&pkt.dest_addr, &raw)?;
            pkt.seq_number = pkt.seq_number.wrapping_add(1);
        }

        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn parse_e131_groups(settings: &SettingsManager) -> Vec<Vec<E131Device>> {
    let mut device_lists: Vec<Vec<E131Device>> = Vec::new();
    let Some(section) = settings.get_section("E131Devices") else {
        return device_lists;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return device_lists;
    };
    for entry in devices {
        let mut dev = E131Device::default();
        if let Some(s) = entry.get("name").and_then(|v| v.as_str()) {
            dev.name = s.to_string();
        }
        if let Some(s) = entry.get("ip").and_then(|v| v.as_str()) {
            dev.ip = s.to_string();
        }
        if let Some(n) = entry.get("num_leds").and_then(|v| v.as_u64()) {
            dev.num_leds = n as u32;
        }
        if let Some(n) = entry.get("start_universe").and_then(|v| v.as_u64()) {
            dev.start_universe = n as u16;
        }
        if let Some(n) = entry.get("start_channel").and_then(|v| v.as_u64()) {
            dev.start_channel = n as u16;
        }
        if let Some(n) = entry.get("keepalive_time").and_then(|v| v.as_u64()) {
            dev.keepalive_time = n as u32;
        }
        if let Some(n) = entry.get("universe_size").and_then(|v| v.as_u64()) {
            dev.universe_size = n as u16;
        }

        let dev_start = dev.start_universe as u32;
        let dev_end = dev_start
            + ((dev.start_channel as u32 + (3 * dev.num_leds)).saturating_sub(2)) / 512;

        let mut added = false;
        for group in &mut device_lists {
            for existing in group.iter() {
                let list_start = existing.start_universe as u32;
                let list_end = list_start
                    + ((existing.start_channel as u32 + (3 * existing.num_leds)).saturating_sub(2))
                        / 512;
                let overlap =
                    dev.ip == existing.ip && !(dev_end < list_start || list_end < dev_start);
                if overlap {
                    group.push(dev.clone());
                    added = true;
                    break;
                }
            }
            if added {
                break;
            }
        }
        if !added {
            device_lists.push(vec![dev]);
        }
    }
    device_lists
}

pub fn detect_e131(
    settings: &SettingsManager,
    _i2c_buses: &[rustedcolor_core::I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for group in parse_e131_groups(settings) {
        match NativeUdpTransport::bind("0.0.0.0:0") {
            Ok(sock) => {
                out.push(Box::new(E131Controller::with_transport(
                    group,
                    Box::new(sock),
                )));
            }
            Err(e) => warn!("E1.31 failed to bind UDP socket: {e}"),
        }
    }
    out
}
