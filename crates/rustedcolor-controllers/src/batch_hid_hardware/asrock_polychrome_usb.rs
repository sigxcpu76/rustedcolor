use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use super::common::{new_state, register_hid_entry, zone_colors, zone_for_led, HardwareHidMatch};

const POLYCHROME_USB_VID: u16 = 0x26CE;
const POLYCHROME_USB_PID: u16 = 0x01A2;
const DESKMINI_USB_PID: u16 = 0x01A6;

const POLYCHROME_USB_SET_ZONE: u8 = 0x10;
const POLYCHROME_USB_READ_HEADER: u8 = 0x14;
const POLYCHROME_USB_WRITE_HEADER: u8 = 0x15;
const POLYCHROME_USB_COMMIT: u8 = 0x12;

const POLYCHROME_USB_LEDCOUNT_CFG: u8 = 0x02;
const POLYCHROME_USB_RGSWAP_CFG: u8 = 0x03;

const POLYCHROME_USB_INITIAL_CHUNK: u8 = 0xE3;
const POLYCHROME_USB_SEND_CHUNK: u8 = 0xE4;

const POLYCHROME_USB_ZONE_MAX_NUM: usize = 8;
const POLYCHROME_USB_CHANNEL_INVALID: u8 = 0x1E;

const POLYCHROME_USB_MODE_OFF: i32 = 0x00;
const POLYCHROME_USB_MODE_STATIC: i32 = 0x01;
const POLYCHROME_USB_MODE_BREATHING: i32 = 0x02;
const POLYCHROME_USB_MODE_STROBE: i32 = 0x03;
const POLYCHROME_USB_MODE_SPECTRUM_CYCLE: i32 = 0x04;
const POLYCHROME_USB_MODE_RANDOM: i32 = 0x05;
const POLYCHROME_USB_MODE_MUSIC: i32 = 0x06;
const POLYCHROME_USB_MODE_WAVE: i32 = 0x07;
const POLYCHROME_USB_MODE_SPRING: i32 = 0x08;
const POLYCHROME_USB_MODE_STACK: i32 = 0x09;
const POLYCHROME_USB_MODE_CRAM: i32 = 0x0A;
const POLYCHROME_USB_MODE_SCAN: i32 = 0x0B;
const POLYCHROME_USB_MODE_NEON: i32 = 0x0C;
const POLYCHROME_USB_MODE_WATER: i32 = 0x0D;
const POLYCHROME_USB_MODE_RAINBOW: i32 = 0x0E;
const POLYCHROME_USB_MODE_DIRECT: i32 = 0x0F;

const POLYCHROME_USB_SPEED_MIN: u32 = 0xFF;
const POLYCHROME_USB_SPEED_MAX: u32 = 0x00;
const POLYCHROME_USB_SPEED_DEFAULT: u32 = 0xE0;

const ZONE_NAMES: [&str; 8] = [
    "RGB LED 1 Header",
    "RGB LED 2 Header",
    "Addressable Header 1",
    "Addressable Header 2",
    "PCH",
    "IO Cover",
    "PCB",
    "Addressable Header 3/Audio",
];

#[derive(Clone, Copy, Debug)]
struct PolychromeDeviceInfo {
    zone_type: u8,
    num_leds: u8,
    rgswap: bool,
}

pub struct ASRockPolychromeUsbController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
    config_table: [u8; 10],
    device_info: Vec<PolychromeDeviceInfo>,
}

impl ASRockPolychromeUsbController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, reg_name: &str) -> Self {
        let mut config_table = [0u8; 10];
        let mut buf = [0u8; 65];

        // Read LED counts (0x02)
        buf[1] = POLYCHROME_USB_READ_HEADER;
        buf[3] = POLYCHROME_USB_LEDCOUNT_CFG;
        let _ = dev.write(&buf);
        let mut rbuf = [0u8; 64];
        if dev.read(&mut rbuf).unwrap_or(0) >= 12 {
            config_table[0..8].copy_from_slice(&rbuf[4..12]);
        }

        // Read RGSWAP (0x03)
        buf.fill(0);
        buf[1] = POLYCHROME_USB_READ_HEADER;
        buf[3] = POLYCHROME_USB_RGSWAP_CFG;
        let _ = dev.write(&buf);
        rbuf.fill(0);
        if dev.read(&mut rbuf).unwrap_or(0) >= 5 {
            config_table[8] = rbuf[4];
        }

        // Read Header1 bitmask (0x01)
        buf.fill(0);
        buf[1] = POLYCHROME_USB_READ_HEADER;
        buf[3] = 0x01;
        let _ = dev.write(&buf[..64]);
        rbuf.fill(0);
        if dev.read(&mut rbuf).unwrap_or(0) >= 5 {
            config_table[9] = rbuf[4];
        }

        let mut device_info = Vec::new();
        for z in 0..POLYCHROME_USB_ZONE_MAX_NUM {
            if config_table[z] != POLYCHROME_USB_CHANNEL_INVALID && ((config_table[9] >> z) & 1) != 0 {
                device_info.push(PolychromeDeviceInfo {
                    zone_type: z as u8,
                    num_leds: config_table[z],
                    rgswap: ((config_table[8] >> z) & 1) != 0,
                });
            }
        }

        let mut state = new_state(
            reg_name.to_string(),
            "ASRock".to_string(),
            DeviceType::Motherboard,
        );
        state.description = "ASRock Polychrome USB Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();
        state.flags = ControllerFlags::LOCAL;

        state.modes = vec![
            Mode {
                name: "Off".to_string(),
                value: POLYCHROME_USB_MODE_OFF,
                flags: ModeFlags::empty(),
                speed_min: 0,
                speed_max: 0,
                speed: 0,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: POLYCHROME_USB_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: POLYCHROME_USB_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Strobe".to_string(),
                value: POLYCHROME_USB_MODE_STROBE,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: POLYCHROME_USB_MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Random".to_string(),
                value: POLYCHROME_USB_MODE_RANDOM,
                flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Music".to_string(),
                value: POLYCHROME_USB_MODE_MUSIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: POLYCHROME_USB_MODE_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spring".to_string(),
                value: POLYCHROME_USB_MODE_SPRING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Stack".to_string(),
                value: POLYCHROME_USB_MODE_STACK,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Cram".to_string(),
                value: POLYCHROME_USB_MODE_CRAM,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Scan".to_string(),
                value: POLYCHROME_USB_MODE_SCAN,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Neon".to_string(),
                value: POLYCHROME_USB_MODE_NEON,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Water".to_string(),
                value: POLYCHROME_USB_MODE_WATER,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".to_string(),
                value: POLYCHROME_USB_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: POLYCHROME_USB_SPEED_MIN,
                speed_max: POLYCHROME_USB_SPEED_MAX,
                speed: POLYCHROME_USB_SPEED_DEFAULT,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".to_string(),
                value: POLYCHROME_USB_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let mut ctrl = Self {
            dev,
            state,
            config_table,
            device_info,
        };
        ctrl.setup_zones();
        ctrl
    }

    fn setup_zones(&mut self) {
        self.state.zones.clear();
        self.state.leds.clear();

        for dev_info in &self.device_info {
            let zt = dev_info.zone_type as usize;
            let count = dev_info.num_leds as u32;
            let is_argb = matches!(zt, 2 | 3 | 7);
            let z_name = ZONE_NAMES.get(zt).copied().unwrap_or("Unknown Header");

            let start_idx = self.state.leds.len();
            for i in 0..count {
                self.state.leds.push(Led {
                    name: format!("{z_name} LED {}", i + 1),
                    value: zt as u32,
                });
            }

            self.state.zones.push(Zone {
                name: z_name.to_string(),
                zone_type: if count > 1 || is_argb {
                    ZoneType::Linear
                } else {
                    ZoneType::Single
                },
                leds_min: if is_argb { 0 } else { count },
                leds_max: if is_argb { 100 } else { count },
                leds_count: count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
                start_idx,
            });
        }
        self.state.setup_colors();
    }

    fn write_header(&self, cfg: u8, config: &[u8]) {
        let mut usb_buf = [0u8; 65];
        usb_buf[1] = POLYCHROME_USB_WRITE_HEADER;
        usb_buf[3] = cfg;
        let n = config.len().min(61);
        usb_buf[4..4 + n].copy_from_slice(&config[..n]);
        let _ = self.dev.write(&usb_buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn set_rg_swap(&self, reset: bool) {
        let mut rg = 0u8;
        if reset {
            for info in &self.device_info {
                if info.rgswap && info.zone_type < 8 {
                    rg |= 1 << info.zone_type;
                }
            }
        }
        self.write_header(POLYCHROME_USB_RGSWAP_CFG, &[rg]);
    }

    fn write_zone(&self, zone_idx: usize, mode: u8, speed: u8, rgb: RgbColor, all_zone: bool) {
        let Some(info) = self.device_info.get(zone_idx) else {
            return;
        };
        let mut usb_buf = [0u8; 65];
        usb_buf[1] = POLYCHROME_USB_SET_ZONE;
        usb_buf[3] = info.zone_type;
        usb_buf[4] = mode;
        if info.rgswap {
            usb_buf[5] = rgb.r();
            usb_buf[6] = rgb.g();
        } else {
            usb_buf[5] = rgb.g();
            usb_buf[6] = rgb.r();
        }
        usb_buf[7] = rgb.b();
        usb_buf[8] = speed;
        usb_buf[9] = 0xFF;
        usb_buf[16] = u8::from(all_zone);
        let _ = self.dev.write(&usb_buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn write_all_zones(&self) {
        let mut combined = Vec::new();
        let mut max_led_count = 0usize;

        for (zone_idx, zone) in self.state.zones.iter().enumerate() {
            let rgswap = self.device_info.get(zone_idx).is_some_and(|i| i.rgswap);
            for c in zone_colors(&self.state, zone_idx) {
                if rgswap {
                    combined.push(c.r());
                    combined.push(c.g());
                } else {
                    combined.push(c.g());
                    combined.push(c.r());
                }
                combined.push(c.b());
            }
            max_led_count += zone.leds_max as usize;
        }
        combined.resize((max_led_count + 8) * 3, 0);

        let mut usb_buf = [0u8; 65];
        usb_buf[1] = POLYCHROME_USB_SET_ZONE;
        usb_buf[3] = 0xFF;
        usb_buf[4] = POLYCHROME_USB_INITIAL_CHUNK;
        usb_buf[7] = 0xFF;
        usb_buf[0x40] = 0x65;

        let mut offset = 9usize;
        let mut capacity = 54usize;
        let mut idx = 0usize;

        while idx < combined.len() {
            for b in 0..capacity {
                usb_buf[offset + b] = combined[idx];
                idx += 1;
                if idx >= combined.len() {
                    break;
                }
            }
            let _ = self.dev.write(&usb_buf);
            let mut rbuf = [0u8; 64];
            let _ = self.dev.read(&mut rbuf);

            usb_buf.fill(0);
            usb_buf[1] = POLYCHROME_USB_SET_ZONE;
            usb_buf[3] = 0xFF;
            usb_buf[4] = POLYCHROME_USB_SEND_CHUNK;
            usb_buf[0x40] = 0x65;
            offset = 5;
            capacity = 57;
        }
    }

    fn commit(&self) {
        let mut usb_buf = [0u8; 65];
        usb_buf[1] = POLYCHROME_USB_COMMIT;
        let _ = self.dev.write(&usb_buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }
}

impl RgbController for ASRockPolychromeUsbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(0);
        if mode_val == POLYCHROME_USB_MODE_DIRECT {
            self.write_all_zones();
        } else {
            let speed = self
                .state
                .modes
                .get(self.state.active_mode)
                .map(|m| m.speed as u8)
                .unwrap_or(0);
            for zone_idx in 0..self.state.zones.len() {
                let color = zone_colors(&self.state, zone_idx)
                    .first()
                    .copied()
                    .unwrap_or_default();
                self.write_zone(zone_idx, mode_val as u8, speed, color, false);
            }
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let mode = match self.state.modes.get(self.state.active_mode) {
            Some(m) => m.clone(),
            None => return Ok(()),
        };
        if mode.value == POLYCHROME_USB_MODE_DIRECT {
            self.write_all_zones();
        } else if zone_idx < self.state.zones.len() {
            let color = zone_colors(&self.state, zone_idx)
                    .first()
                    .copied()
                    .unwrap_or_default();
            self.write_zone(zone_idx, mode.value as u8, mode.speed as u8, color, false);
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(zone_idx) = zone_for_led(&self.state, led_idx) {
            self.device_update_zone_leds(zone_idx)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let is_direct = mode.value == POLYCHROME_USB_MODE_DIRECT;
        self.set_rg_swap(!is_direct);
        for zone_idx in 0..self.state.zones.len() {
            let color = if mode.value == POLYCHROME_USB_MODE_OFF {
                RgbColor::from_rgb(0, 0, 0)
            } else {
                zone_colors(&self.state, zone_idx)
                    .first()
                    .copied()
                    .unwrap_or_default()
            };
            self.write_zone(zone_idx, mode.value as u8, mode.speed as u8, color, false);
        }
        Ok(())
    }

    fn set_custom_mode(&mut self) -> Result<()> {
        if let Some(idx) = self
            .state
            .modes
            .iter()
            .position(|m| m.value == POLYCHROME_USB_MODE_DIRECT)
        {
            self.state.active_mode = idx;
        }
        self.device_update_mode()
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let Some(z) = self.state.zones.get(zone_idx) else {
            anyhow::bail!("zone index {zone_idx} out of range");
        };
        if new_size < z.leds_min || new_size > z.leds_max {
            anyhow::bail!("zone size {new_size} out of bounds");
        }
        if let Some(info) = self.device_info.get_mut(zone_idx) {
            info.num_leds = new_size as u8;
            let zt = info.zone_type as usize;
            if zt < 8 {
                self.config_table[zt] = new_size as u8;
                self.write_header(POLYCHROME_USB_LEDCOUNT_CFG, &self.config_table[..8]);
            }
        }
        self.setup_zones();
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.commit();
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    for (name, pid) in [
        ("ASRock Polychrome USB", POLYCHROME_USB_PID),
        ("ASRock Deskmini Addressable LED Strip", DESKMINI_USB_PID),
    ] {
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(Some(POLYCHROME_USB_VID), Some(pid), None, None, None),
            move |dev, info| Some(Box::new(ASRockPolychromeUsbController::open(dev, info, name))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mock_info(pid: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: POLYCHROME_USB_VID,
            product_id: pid,
            serial_number: "ASROCK1".to_string(),
            manufacturer: "ASRock".to_string(),
            product_string: "Polychrome USB".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        }
    }

    #[test]
    fn polychrome_usb_reads_zones_and_updates_direct() {
        let mock = MockHidTransport::new();
        // cfg 0x02 counts: RGB1=1, RGB2=0x1E (invalid), ARGB1=12
        let mut counts = vec![0u8; 64];
        counts[4] = 1;
        counts[5] = 0x1E;
        counts[6] = 12;
        mock.push_read_response(counts);

        // cfg 0x03 rgswap: bit 0 set
        let mut rgswap = vec![0u8; 64];
        rgswap[4] = 0x01;
        mock.push_read_response(rgswap);

        // cfg 0x01 header1 bitmask: bits 0 and 2 enabled
        let mut hdr1 = vec![0u8; 64];
        hdr1[4] = 0b0000_0101;
        mock.push_read_response(hdr1);

        let mut ctrl = ASRockPolychromeUsbController::open(
            Box::new(mock.clone()),
            &mock_info(POLYCHROME_USB_PID),
            "ASRock Polychrome USB",
        );

        assert_eq!(ctrl.state().zones.len(), 2);
        assert_eq!(ctrl.state().zones[0].name, "RGB LED 1 Header");
        assert_eq!(ctrl.state().zones[0].leds_count, 1);
        assert_eq!(ctrl.state().zones[1].name, "Addressable Header 1");
        assert_eq!(ctrl.state().zones[1].leds_count, 12);
        assert_eq!(ctrl.state().modes.len(), 16);

        mock.clear();
        ctrl.set_custom_mode().unwrap();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        ctrl.device_update_leds().unwrap();

        let writes = mock.writes();
        let initial_chunk = writes
            .iter()
            .find(|w| w.len() == 65 && w[1] == POLYCHROME_USB_SET_ZONE && w[4] == POLYCHROME_USB_INITIAL_CHUNK)
            .expect("initial direct chunk missing");
        assert_eq!(initial_chunk[0x40], 0x65);
        // Zone 0 has rgswap=true -> R,G,B
        assert_eq!(&initial_chunk[9..12], &[0xAA, 0xBB, 0xCC]);
        // Zone 1 has rgswap=false -> G,R,B
        assert_eq!(&initial_chunk[12..15], &[0x20, 0x10, 0x30]);

        ctrl.device_save_mode().unwrap();
        assert!(mock.writes().last().unwrap()[1] == POLYCHROME_USB_COMMIT);
    }
}
