use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;
pub const CORSAIR_ICUE_LINK_SYSTEM_HUB_PID: u16 = 0x0C3F;

const WRITE_LEN: usize = 513;
const READ_LEN: usize = 512;
const MAX_CHUNK: usize = 508;
const WRITE_HEADER_SIZE: usize = 4;

const CMD_OPEN_ENDPOINT: &[u8] = &[0x0D, 0x01];
const CMD_OPEN_COLOR_ENDPOINT: &[u8] = &[0x0D, 0x00];
const CMD_CLOSE_ENDPOINT: &[u8] = &[0x05, 0x01, 0x01];
const CMD_GET_FIRMWARE: &[u8] = &[0x02, 0x13];
const CMD_SOFTWARE_MODE: &[u8] = &[0x01, 0x03, 0x00, 0x02];
const CMD_HARDWARE_MODE: &[u8] = &[0x01, 0x03, 0x00, 0x01];
const CMD_WRITE_COLOR: &[u8] = &[0x06, 0x00];
const CMD_WRITE_COLOR_NEXT: &[u8] = &[0x07, 0x00];
const CMD_READ: &[u8] = &[0x08, 0x01];

const MODE_GET_DEVICES: &[u8] = &[0x36];
const MODE_SET_COLOR: &[u8] = &[0x22];
const DATA_TYPE_GET_DEVICES: [u8; 2] = [0x21, 0x00];
const DATA_TYPE_SET_COLOR: [u8; 2] = [0x12, 0x00];

#[derive(Clone, Copy)]
pub struct ICueLinkEndpointSpec {
    pub dev_type: u8,
    pub model: u8,
    pub display_name: &'static str,
    pub led_channels: u8,
    pub internal: bool,
}

pub const KNOWN_ICUE_LINK_DEVICES: &[ICueLinkEndpointSpec] = &[
    ICueLinkEndpointSpec { dev_type: 0x05, model: 0x02, display_name: "iCUE LINK 5000T RGB", led_channels: 160, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x05, model: 0x01, display_name: "iCUE LINK 9000D RGB AIRFLOW", led_channels: 22, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x05, model: 0x00, display_name: "iCUE LINK ADAPTER", led_channels: 0, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x06, model: 0x00, display_name: "iCUE LINK COOLER PUMP LCD", led_channels: 24, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x11, model: 0x00, display_name: "iCUE LINK TITAN 240", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x11, model: 0x04, display_name: "iCUE LINK TITAN 240", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x07, model: 0x00, display_name: "iCUE LINK H100i RGB", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x07, model: 0x04, display_name: "iCUE LINK H100i RGB", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x11, model: 0x01, display_name: "iCUE LINK TITAN 280", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x07, model: 0x01, display_name: "iCUE LINK H115i RGB", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x11, model: 0x02, display_name: "iCUE LINK TITAN 360", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x11, model: 0x05, display_name: "iCUE LINK TITAN 360", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x07, model: 0x02, display_name: "iCUE LINK H150i RGB", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x07, model: 0x05, display_name: "iCUE LINK H150i RGB", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x11, model: 0x03, display_name: "iCUE LINK TITAN 420", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x07, model: 0x03, display_name: "iCUE LINK H170i RGB", led_channels: 20, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x10, model: 0x00, display_name: "VRM COOLER MODULE", led_channels: 0, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x02, model: 0x00, display_name: "iCUE LINK LX RGB", led_channels: 18, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x14, model: 0x00, display_name: "ORIGIN OA", led_channels: 0, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x01, model: 0x00, display_name: "iCUE LINK QX RGB", led_channels: 34, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x13, model: 0x00, display_name: "iCUE LINK RX", led_channels: 0, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x04, model: 0x00, display_name: "iCUE LINK RX MAX", led_channels: 0, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x0F, model: 0x00, display_name: "iCUE LINK RX RGB", led_channels: 8, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x03, model: 0x00, display_name: "iCUE LINK RX RGB MAX", led_channels: 8, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x09, model: 0x00, display_name: "iCUE LINK XC7 ELITE", led_channels: 24, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x0C, model: 0x00, display_name: "iCUE LINK XD5 ELITE", led_channels: 22, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x0E, model: 0x00, display_name: "iCUE LINK XD5 ELITE LCD", led_channels: 22, internal: true },
    ICueLinkEndpointSpec { dev_type: 0x19, model: 0x00, display_name: "iCUE LINK XD6 ELITE", led_channels: 22, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x0A, model: 0x00, display_name: "iCUE LINK XG3 HYBRID", led_channels: 0, internal: false },
    ICueLinkEndpointSpec { dev_type: 0x0D, model: 0x00, display_name: "iCUE LINK XG7 RGB", led_channels: 16, internal: false },
];

pub fn find_icue_link_device(dev_type: u8, model: u8) -> Option<&'static ICueLinkEndpointSpec> {
    KNOWN_ICUE_LINK_DEVICES
        .iter()
        .find(|d| d.dev_type == dev_type && d.model == model)
}

pub struct CorsairICueLinkController {
    dev: Box<dyn HidTransport>,
    endpoints: Vec<&'static ICueLinkEndpointSpec>,
    state: ControllerState,
}

impl CorsairICueLinkController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let mut ctrl = Self {
            dev,
            endpoints: Vec::new(),
            state: ControllerState {
                name: "Corsair iCUE Link System Hub".into(),
                vendor: "Corsair".into(),
                description: "iCUE Link Device".into(),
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

        ctrl.query_firmware()?;
        ctrl.set_software_mode()?;
        ctrl.query_devices();
        ctrl.setup_zones();
        info!("Initialized {} ({})", ctrl.state.name, ctrl.state.version);
        Ok(ctrl)
    }

    fn send_command(
        &self,
        command: &[u8],
        data: &[u8],
        wait_for_data_type: Option<[u8; 2]>,
    ) -> Result<Vec<u8>> {
        let mut write_buf = vec![0u8; WRITE_LEN];
        write_buf[2] = 0x01;
        let cmd_len = command.len().min(WRITE_LEN.saturating_sub(3));
        write_buf[3..3 + cmd_len].copy_from_slice(&command[..cmd_len]);
        let data_start = 3 + cmd_len;
        let data_len = data.len().min(WRITE_LEN.saturating_sub(data_start));
        write_buf[data_start..data_start + data_len].copy_from_slice(&data[..data_len]);

        self.dev.write(&write_buf)?;

        let mut read_buf = vec![0u8; READ_LEN];
        let _ = self.dev.read_timeout(&mut read_buf, 1000).unwrap_or(0);

        if let Some(dt) = wait_for_data_type {
            let mut tries = 0;
            while read_buf.get(4).copied().unwrap_or(0) != dt[0] && tries < 5 {
                read_buf.fill(0);
                let n = self.dev.read_timeout(&mut read_buf, 1000).unwrap_or(0);
                if n == 0 {
                    break;
                }
                tries += 1;
            }
        }
        Ok(read_buf)
    }

    fn read_endpoint(&self, endpoint: &[u8], data_type: [u8; 2]) -> Result<Vec<u8>> {
        let _ = self.send_command(CMD_CLOSE_ENDPOINT, endpoint, None)?;
        let _ = self.send_command(CMD_OPEN_ENDPOINT, endpoint, None)?;
        let res = self.send_command(CMD_READ, &[], Some(data_type))?;
        let _ = self.send_command(CMD_CLOSE_ENDPOINT, endpoint, None)?;
        Ok(res)
    }

    fn write_color_endpoint(&self, endpoint: &[u8], data_type: [u8; 2], data: &[u8]) -> Result<()> {
        let mut buf = Vec::with_capacity(WRITE_HEADER_SIZE + 2 + data.len());
        let data_len = (data.len() + 2) as u16;
        buf.push((data_len & 0xFF) as u8);
        buf.push((data_len >> 8) as u8);
        buf.push(0x00);
        buf.push(0x00);
        buf.extend_from_slice(&data_type);
        buf.extend_from_slice(data);

        let _ = self.send_command(CMD_CLOSE_ENDPOINT, endpoint, None)?;
        let _ = self.send_command(CMD_OPEN_COLOR_ENDPOINT, endpoint, None)?;

        for (idx, chunk) in buf.chunks(MAX_CHUNK).enumerate() {
            let cmd = if idx == 0 {
                CMD_WRITE_COLOR
            } else {
                CMD_WRITE_COLOR_NEXT
            };
            let _ = self.send_command(cmd, chunk, None)?;
        }

        let _ = self.send_command(CMD_CLOSE_ENDPOINT, endpoint, None)?;
        Ok(())
    }

    fn query_firmware(&mut self) -> Result<()> {
        let fw = self.send_command(CMD_GET_FIRMWARE, &[], None)?;
        if fw.len() >= 8 {
            let patch = (fw[6] as u16) | ((fw[7] as u16) << 8);
            self.state.version = format!("v{}.{}.{}", fw[4], fw[5], patch);
        }
        Ok(())
    }

    fn set_software_mode(&self) -> Result<()> {
        let _ = self.send_command(CMD_SOFTWARE_MODE, &[], None)?;
        Ok(())
    }

    fn query_devices(&mut self) {
        let Ok(endpoint_data) = self.read_endpoint(MODE_GET_DEVICES, DATA_TYPE_GET_DEVICES) else {
            return;
        };
        if endpoint_data.len() < 8 {
            return;
        }
        let channel_count = endpoint_data[6] as usize;
        let index = &endpoint_data[7..];
        let mut pos = 0usize;

        for _ in 0..channel_count {
            if pos + 8 > index.len() {
                break;
            }
            let device_id_len = index[pos + 7] as usize;
            if device_id_len == 0 {
                pos += 8;
                continue;
            }
            if pos + 8 + device_id_len > index.len() {
                break;
            }
            let dev_type = index[pos + 2];
            let model = index[pos + 3];
            let endpoint_id = &index[pos + 8..pos + 8 + device_id_len];

            if let Some(spec) = find_icue_link_device(dev_type, model)
                && !spec.internal
                && spec.led_channels > 0
            {
                let id_str = String::from_utf8_lossy(endpoint_id).into_owned();
                if !self.state.serial.is_empty() {
                    self.state.serial.push_str("\r\n");
                }
                self.state.serial.push_str(&id_str);
                self.endpoints.push(spec);
            }
            pos += 8 + device_id_len;
        }
    }

    fn setup_zones(&mut self) {
        let mut zones = Vec::new();
        let mut leds = Vec::new();

        for ep in &self.endpoints {
            if ep.dev_type == 0x06 {
                continue;
            }
            let count = ep.led_channels as u32;
            zones.push(Zone {
                name: ep.display_name.into(),
                zone_type: ZoneType::Linear,
                start_idx: leds.len(),
                leds_count: count,
                leds_min: count,
                leds_max: count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            for led_idx in 0..count {
                leds.push(Led {
                    name: format!("LED {}", led_idx + 1),
                    value: leds.len() as u32,
                });
            }

            if ep.dev_type == 0x07 || ep.dev_type == 0x11 {
                for lcd in &self.endpoints {
                    if lcd.dev_type == 0x06 {
                        let lcd_count = lcd.led_channels as u32;
                        zones.push(Zone {
                            name: lcd.display_name.into(),
                            zone_type: ZoneType::Linear,
                            start_idx: leds.len(),
                            leds_count: lcd_count,
                            leds_min: lcd_count,
                            leds_max: lcd_count,
                            matrix_map: None,
                            segments: Vec::new(),
                            flags: 0,
                        });
                        for led_idx in 0..lcd_count {
                            leds.push(Led {
                                name: format!("LED {}", led_idx + 1),
                                value: leds.len() as u32,
                            });
                        }
                    }
                }
            }
        }

        self.state.zones = zones;
        self.state.leds = leds;
        self.state.setup_colors();
    }
}

impl Drop for CorsairICueLinkController {
    fn drop(&mut self) {
        let _ = self.send_command(CMD_HARDWARE_MODE, &[], None);
    }
}

impl RgbController for CorsairICueLinkController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut color_data = Vec::with_capacity(self.state.colors.len() * 3);
        for c in &self.state.colors {
            color_data.push(c.r());
            color_data.push(c.g());
            color_data.push(c.b());
        }
        self.write_color_endpoint(MODE_SET_COLOR, DATA_TYPE_SET_COLOR, &color_data)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_corsair_icue_link(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != CORSAIR_VID || info.product_id != CORSAIR_ICUE_LINK_SYSTEM_HUB_PID {
            continue;
        }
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
            Ok(dev) => match CorsairICueLinkController::open(
                Box::new(dev),
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init Corsair iCUE Link System Hub: {e}"),
            },
            Err(e) => warn!("Failed to open Corsair iCUE Link System Hub: {e}"),
        }
    }
    found
}
