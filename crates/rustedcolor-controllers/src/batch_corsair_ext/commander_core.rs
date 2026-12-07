use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;

pub const PID_COMMANDER_CORE: u16 = 0x0C1C;
pub const PID_COMMANDER_CORE2: u16 = 0x0C32;
pub const PID_COMMANDER_CORE3: u16 = 0x0C1D;
pub const PID_COMMANDER_CORE4: u16 = 0x0C3C;
pub const PID_COMMANDER_CORE5: u16 = 0x0C3D;
pub const PID_COMMANDER_CORE6: u16 = 0x0C3E;
pub const PID_COMMANDER_CORE_XT: u16 = 0x0C2A;

const PKT_SIZE_V1: usize = 1025;
const PKT_SIZE_V2: usize = 97;
const PKT_SIZE_V3: usize = 65;
const PKT_SIZE_XT: usize = 385;

const NUM_FAN_CHANNELS: usize = 6;
const NA: u32 = u32::MAX;

#[rustfmt::skip]
const MATRIX_MAP_29: [u32; 49] = [
    28, NA, 27, NA, 26, NA, 25,
    NA, 16, NA, 15, NA, 14, NA,
    17, NA,  0,  5,  3, NA, 24,
    NA,  9,  4,  8,  6, 13, NA,
    18, NA,  1,  7,  2, NA, 23,
    NA, 10, NA, 11, NA, 12, NA,
    19, NA, 20, NA, 21, NA, 22,
];

#[rustfmt::skip]
const MATRIX_MAP_24: [u32; 121] = [
    NA, NA, NA, NA, NA,  6, NA, NA, NA, NA, NA,
    NA, NA, NA,  4,  5, NA,  7,  8, NA, NA, NA,
    NA, NA,  3, NA, NA, NA, NA, NA,  9, NA, NA,
    NA,  2, NA, NA, NA, NA, NA, NA, NA, 10, NA,
    NA,  1, NA, NA, NA, NA, NA, NA, NA, 11, NA,
     0, NA, NA, NA, NA, NA, NA, NA, NA, NA, 12,
    NA, 23, NA, NA, NA, NA, NA, NA, NA, 13, NA,
    NA, 22, NA, NA, NA, NA, NA, NA, NA, 14, NA,
    NA, NA, 21, NA, NA, NA, NA, NA, 15, NA, NA,
    NA, NA, NA, 20, 19, NA, 17, 16, NA, NA, NA,
    NA, NA, NA, NA, NA, 18, NA, NA, NA, NA, NA,
];

#[derive(Clone, Copy)]
pub struct CommanderCoreSpec {
    pub pid: u16,
    pub name: &'static str,
}

pub const COMMANDER_CORE_SPECS: &[CommanderCoreSpec] = &[
    CommanderCoreSpec { pid: PID_COMMANDER_CORE, name: "Corsair Commander Core" },
    CommanderCoreSpec { pid: PID_COMMANDER_CORE2, name: "Corsair Commander Core" },
    CommanderCoreSpec { pid: PID_COMMANDER_CORE3, name: "Corsair Commander Core" },
    CommanderCoreSpec { pid: PID_COMMANDER_CORE4, name: "Corsair Commander Core" },
    CommanderCoreSpec { pid: PID_COMMANDER_CORE5, name: "Corsair Commander Core" },
    CommanderCoreSpec { pid: PID_COMMANDER_CORE6, name: "Corsair Commander Core" },
    CommanderCoreSpec { pid: PID_COMMANDER_CORE_XT, name: "Corsair Commander Core XT" },
];

pub struct CorsairCommanderCoreController {
    dev: Box<dyn HidTransport>,
    pid: u16,
    packet_size: usize,
    state: ControllerState,
}

impl CorsairCommanderCoreController {
    pub fn open_with_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let spec = COMMANDER_CORE_SPECS
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported Commander Core PID 0x{:04X}", pid))?;

        let packet_size = if pid == PID_COMMANDER_CORE2 {
            PKT_SIZE_V3
        } else if pid == PID_COMMANDER_CORE_XT {
            PKT_SIZE_XT
        } else {
            PKT_SIZE_V2
        };

        let mut ctrl = Self {
            dev,
            pid,
            packet_size,
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Corsair".into(),
                description: "Corsair Commander Core Device".into(),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: DeviceType::Cooler,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".into(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: Vec::new(),
                leds: Vec::new(),
                colors: Vec::new(),
            },
        };

        ctrl.init_controller()?;
        ctrl.setup_zones()?;
        info!("Initialized {} ({})", ctrl.state.name, ctrl.state.version);
        Ok(ctrl)
    }

    fn command_res_size(&self) -> usize {
        self.packet_size.saturating_sub(4)
    }

    fn send_command(&self, command: [u8; 2], data: &[u8], dev_read: bool) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; self.packet_size];
        buf[0] = 0x00;
        buf[1] = 0x08;
        buf[2] = command[0];
        buf[3] = command[1];
        let copy_len = data.len().min(self.packet_size.saturating_sub(4));
        buf[4..4 + copy_len].copy_from_slice(&data[..copy_len]);

        self.dev.write(&buf)?;

        let mut res = vec![0u8; self.command_res_size()];
        if dev_read {
            let mut rbuf = vec![0u8; self.packet_size];
            for _ in 0..8 {
                let n = self.dev.read_timeout(&mut rbuf, 100).unwrap_or(0);
                if n == 0 {
                    break;
                }
                if rbuf[0] == 0x00 {
                    let avail = n.saturating_sub(3).min(res.len());
                    res[..avail].copy_from_slice(&rbuf[3..3 + avail]);
                    break;
                }
            }
        }
        Ok(res)
    }

    fn write_data(&self, endpoint: [u8; 2], data_type: [u8; 2], data: &[u8]) -> Result<()> {
        let _ = self.send_command([0x0D, 0x00], &endpoint, true)?;

        let mut data_start = 0usize;
        while data_start < data.len() {
            if data_start == 0 {
                let max_first = self.packet_size.saturating_sub(10);
                let pkt_data_len = data.len().min(max_first);
                let mut buf = vec![0u8; pkt_data_len + 6];
                let real_len = (data.len() + 2) as u16;
                buf[0] = (real_len & 0xFF) as u8;
                buf[1] = (real_len >> 8) as u8;
                buf[2] = 0x00;
                buf[3] = 0x00;
                buf[4] = data_type[0];
                buf[5] = data_type[1];
                buf[6..6 + pkt_data_len].copy_from_slice(&data[..pkt_data_len]);
                let _ = self.send_command([0x06, 0x00], &buf, true)?;
                data_start += pkt_data_len;
            } else {
                let max_next = self.packet_size.saturating_sub(4);
                let pkt_data_len = (data.len() - data_start).min(max_next);
                let _ = self.send_command(
                    [0x07, 0x00],
                    &data[data_start..data_start + pkt_data_len],
                    true,
                )?;
                data_start += pkt_data_len;
            }
        }

        let _ = self.send_command([0x05, 0x01], &[], true)?;
        Ok(())
    }

    fn read_data(&self, endpoint: [u8; 2]) -> Result<Vec<u8>> {
        let _ = self.send_command([0x0D, 0x00], &endpoint, true)?;
        let res = self.send_command([0x08, 0x00], &[], true)?;
        let _ = self.send_command([0x05, 0x01], &[], true)?;
        Ok(res)
    }

    fn init_controller(&mut self) -> Result<()> {
        let res = self.send_command([0x02, 0x13], &[], true)?;
        let v0 = *res.first().unwrap_or(&0);
        let v1 = *res.get(1).unwrap_or(&0);
        let v2 = *res.get(2).unwrap_or(&0);
        self.state.version = format!("v{v0}.{v1}.{v2}");

        if self.pid == PID_COMMANDER_CORE && v0 == 1 {
            self.packet_size = PKT_SIZE_V1;
        }

        self.set_fan_mode(false)?;
        Ok(())
    }

    fn set_fan_mode(&self, external_rgb_port: bool) -> Result<()> {
        let mut buf = [0u8; 15];
        buf[0] = 0x07;
        let (index, max_index) = if self.pid == PID_COMMANDER_CORE_XT {
            if external_rgb_port {
                buf[1] = 0x01;
                buf[2] = 0x01;
                (3usize, 15usize)
            } else {
                buf[1] = 0x00;
                buf[2] = 0x00;
                (2usize, 14usize)
            }
        } else {
            buf[1] = 0x01;
            buf[2] = 0x08;
            (3usize, 15usize)
        };

        let mut i = index;
        while i + 1 < max_index {
            buf[i] = 0x01;
            buf[i + 1] = 0x06;
            i += 2;
        }

        self.write_data([0x1E, 0x00], [0x0D, 0x00], &buf)?;
        let _ = self.send_command([0x01, 0x03], &[0x00, 0x02], true)?;
        Ok(())
    }

    fn set_led_amount(&self, led_amount: u32) -> Result<()> {
        let mut buf = [0u8; 15];
        buf[0] = 0x07;
        buf[1] = led_amount as u8;
        self.write_data([0x1D, 0x00], [0x0C, 0x00], &buf)?;
        Ok(())
    }

    fn query_pump_led_count(&self) -> u32 {
        if let Ok(res) = self.read_data([0x20, 0x00])
            && res.len() >= 7
            && res[2] > 0
        {
            let count = ((res[6] as u32) << 8) | (res[5] as u32);
            if count == 24 || count == 29 {
                return count;
            }
        }
        29
    }

    fn setup_zones(&mut self) -> Result<()> {
        let mut zones = Vec::with_capacity(1 + NUM_FAN_CHANNELS);
        if self.pid == PID_COMMANDER_CORE_XT {
            zones.push(Zone {
                name: "Corsair RGB Header".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 204,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        } else {
            let pump_leds = self.query_pump_led_count();
            let matrix_map = if pump_leds == 24 {
                MatrixMap {
                    height: 11,
                    width: 11,
                    map: MATRIX_MAP_24.to_vec(),
                }
            } else {
                MatrixMap {
                    height: 7,
                    width: 7,
                    map: MATRIX_MAP_29.to_vec(),
                }
            };
            zones.push(Zone {
                name: "Pump".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: pump_leds,
                leds_min: pump_leds,
                leds_max: pump_leds,
                matrix_map: Some(matrix_map),
                segments: Vec::new(),
                flags: 0,
            });
        }

        for idx in 1..=NUM_FAN_CHANNELS {
            zones.push(Zone {
                name: format!("Corsair Fan Header {}", idx),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 34,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        self.state.zones = zones;
        self.rebuild_leds();
        Ok(())
    }

    fn rebuild_leds(&mut self) {
        let mut leds = Vec::new();
        for zone in &self.state.zones {
            for led_idx in 0..zone.leds_count {
                leds.push(Led {
                    name: format!("{}, LED {}", zone.name, led_idx + 1),
                    value: leds.len() as u32,
                });
            }
        }
        self.state.leds = leds;
        self.state.setup_colors();
    }
}

impl Drop for CorsairCommanderCoreController {
    fn drop(&mut self) {
        let _ = self.send_command([0x01, 0x03], &[0x00, 0x01], false);
    }
}

impl RgbController for CorsairCommanderCoreController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let max_buf = if self.pid == PID_COMMANDER_CORE_XT { 1224 } else { 699 };
        let mut usb_buf = vec![0u8; max_buf];
        let mut packet_offset = 0usize;

        for zone_idx in 0..self.state.zones.len() {
            let count = self.state.zones[zone_idx].leds_count as usize;
            let start = self.state.zones[zone_idx].start_idx;
            for i in start..(start + count).min(self.state.colors.len()) {
                let c = self.state.colors[i];
                if packet_offset + 3 <= usb_buf.len() {
                    usb_buf[packet_offset] = c.r();
                    usb_buf[packet_offset + 1] = c.g();
                    usb_buf[packet_offset + 2] = c.b();
                }
                packet_offset += 3;
            }
            if zone_idx != 0 {
                packet_offset += 3 * 34usize.saturating_sub(count);
            }
        }

        let send_len = packet_offset.min(usb_buf.len());
        self.write_data([0x22, 0x00], [0x12, 0x00], &usb_buf[..send_len])?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let Some(zone) = self.state.zones.get_mut(zone_idx) else {
            anyhow::bail!("zone index {} out of range", zone_idx);
        };
        if new_size < zone.leds_min || new_size > zone.leds_max {
            anyhow::bail!(
                "zone '{}' size {} outside [{}..={}]",
                zone.name,
                new_size,
                zone.leds_min,
                zone.leds_max
            );
        }
        zone.leds_count = new_size;
        if zone_idx == 0 && self.pid == PID_COMMANDER_CORE_XT {
            if new_size > 0 {
                self.set_fan_mode(true)?;
                self.set_led_amount(new_size)?;
            } else {
                self.set_fan_mode(false)?;
            }
        }
        self.rebuild_leds();
        Ok(())
    }
}

pub fn detect_corsair_commander_core(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        let Some(spec) = COMMANDER_CORE_SPECS.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if info.interface_number != -1 && info.interface_number != 0x00 {
            continue;
        }
        if info.usage_page != 0 && (info.usage_page != 0xFF42 || info.usage != 0x01) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairCommanderCoreController::open_with_pid(
                Box::new(dev),
                spec.pid,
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
