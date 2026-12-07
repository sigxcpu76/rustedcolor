use std::thread;
use std::time::Duration;

use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, SettingsManager, Zone,
    ZoneType,
};

use super::common::{PciGpuEntry, detect_i2c_pci_entries, format_i2c_location};
use super::pci_ids::{
    NVIDIA_RTX5080_DEV, NVIDIA_RTX5090_DEV, NVIDIA_RTX5090D_DEV, ZOTAC_RTX5080_AMP_EXTREME_SUB_DEV,
    ZOTAC_RTX5090_SOLID_OC_SUB_DEV, ZOTAC_RTX5090D_SOLID_OC_SUB_DEV,
};
use super::pci_tables::{
    ZOTAC_BLACKWELL_GPU_PCI_ENTRIES, ZOTAC_TURING_GPU_PCI_ENTRIES, ZOTAC_V2_GPU_PCI_ENTRIES,
};

// ============================================================================
// Zotac Blackwell (RTX 50xx)
// ============================================================================

const ZOTAC_BW_REG_PROBE: u8 = 0x10;
const ZOTAC_BW_REG_COMMIT: u8 = 0x17;
const ZOTAC_BW_REG_PACKET_BASE: u8 = 0x20;
const ZOTAC_BW_REG_VERSION: u8 = 0xF0;

const ZOTAC_BW_MODE_STATIC: i32 = 0x01;
const ZOTAC_BW_MODE_BREATHE: i32 = 0x02;
const ZOTAC_BW_MODE_FADE: i32 = 0x03;
const ZOTAC_BW_MODE_WINK: i32 = 0x04;
const ZOTAC_BW_MODE_GLIDE: i32 = 0x08;
const ZOTAC_BW_MODE_PRISM: i32 = 0x09;
const ZOTAC_BW_MODE_BOKEH: i32 = 0x0A;
const ZOTAC_BW_MODE_BEACON: i32 = 0x0B;
const ZOTAC_BW_MODE_TANDEM: i32 = 0x18;
const ZOTAC_BW_MODE_TIDAL: i32 = 0x19;
const ZOTAC_BW_MODE_ASTRA: i32 = 0x20;
const ZOTAC_BW_MODE_COSMIC: i32 = 0x21;
const ZOTAC_BW_MODE_VOLTA: i32 = 0x22;

pub struct ZotacBlackwellGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    version: String,
    delay_enabled: bool,
    state: ControllerState,
}

impl ZotacBlackwellGpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        pci_device: u16,
        pci_sub_dev: u16,
        name: &str,
    ) -> Option<Self> {
        bus.read_byte_data(addr, ZOTAC_BW_REG_PROBE).ok()?;
        Some(Self::from_transport(bus, addr, pci_device, pci_sub_dev, name))
    }

    pub fn from_transport(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        pci_device: u16,
        pci_sub_dev: u16,
        name: &str,
    ) -> Self {
        Self::from_transport_with_delay(bus, addr, pci_device, pci_sub_dev, name, true)
    }

    pub fn from_transport_with_delay(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        pci_device: u16,
        pci_sub_dev: u16,
        name: &str,
        delay_enabled: bool,
    ) -> Self {
        let version = Self::read_version_str(&mut *bus, addr);
        let zone_names: Vec<&'static str> = match (pci_device, pci_sub_dev) {
            (NVIDIA_RTX5080_DEV, ZOTAC_RTX5080_AMP_EXTREME_SUB_DEV) => {
                vec!["Logo", "Side Bar", "Infinity Mirror"]
            }
            (NVIDIA_RTX5090_DEV, ZOTAC_RTX5090_SOLID_OC_SUB_DEV)
            | (NVIDIA_RTX5090D_DEV, ZOTAC_RTX5090D_SOLID_OC_SUB_DEV) => {
                vec!["ZOTAC Gaming", "Logo"]
            }
            _ => vec!["Zone 0", "Zone 1", "Zone 2"],
        };

        let modes = vec![
            bw_mode("Static", ZOTAC_BW_MODE_STATIC, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Breathe", ZOTAC_BW_MODE_BREATHE, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Fade", ZOTAC_BW_MODE_FADE, ModeFlags::HAS_SPEED, ModeColorMode::None),
            bw_mode("Wink", ZOTAC_BW_MODE_WINK, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Glide", ZOTAC_BW_MODE_GLIDE, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Prism", ZOTAC_BW_MODE_PRISM, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::None),
            bw_mode("Bokeh", ZOTAC_BW_MODE_BOKEH, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Beacon", ZOTAC_BW_MODE_BEACON, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Tandem", ZOTAC_BW_MODE_TANDEM, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Tidal", ZOTAC_BW_MODE_TIDAL, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Astra", ZOTAC_BW_MODE_ASTRA, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Cosmic", ZOTAC_BW_MODE_COSMIC, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
            bw_mode("Volta", ZOTAC_BW_MODE_VOLTA, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        ];

        let mut zones = Vec::with_capacity(zone_names.len());
        let mut leds = Vec::with_capacity(zone_names.len());
        for (i, zname) in zone_names.iter().enumerate() {
            zones.push(Zone {
                name: (*zname).into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            });
            leds.push(Led {
                name: format!("{zname} LED"),
                value: i as u32,
            });
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "ZOTAC".into(),
            description: format!("ZOTAC Blackwell GPU Device (Firmware: {version})"),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        Self {
            bus,
            addr,
            version,
            delay_enabled,
            state,
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn set_delay_enabled(&mut self, enabled: bool) {
        self.delay_enabled = enabled;
    }

    fn read_version_str(bus: &mut dyn I2cTransport, addr: u8) -> String {
        let Ok(raw) = bus.read_i2c_block_data(addr, ZOTAC_BW_REG_VERSION, 32) else {
            return "Unknown".into();
        };
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let mut slice = &raw[..end];
        while let Some(&last) = slice.last() {
            if last == 0xFF || last == b' ' {
                slice = &slice[..slice.len() - 1];
            } else {
                break;
            }
        }
        let s: String = slice
            .iter()
            .filter(|&&b| (0x20..=0x7E).contains(&b))
            .map(|&b| b as char)
            .collect();
        if s.is_empty() {
            "Unknown".into()
        } else {
            s
        }
    }

    fn set_zone_mode(&mut self, zone_idx: usize) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let color = self.state.colors.get(zone_idx).copied().unwrap_or(RgbColor::BLACK);
        let dir = if mode.direction == ModeDirection::Right {
            1u8
        } else {
            0u8
        };
        let pkt = [
            0x00,
            zone_idx as u8,
            mode.value as u8,
            color.r(),
            color.g(),
            color.b(),
            0x00,
            0x00,
            0x00,
            mode.brightness as u8,
            mode.speed as u8,
            dir,
            0x00,
            0x00,
            0x00,
            0x00,
        ];
        for (i, &b) in pkt.iter().enumerate() {
            self.bus
                .write_byte_data(self.addr, ZOTAC_BW_REG_PACKET_BASE + i as u8, b)?;
            if self.delay_enabled {
                thread::sleep(Duration::from_millis(3));
            }
        }
        Ok(())
    }

    fn commit(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, ZOTAC_BW_REG_COMMIT, 0x01)?;
        if self.delay_enabled {
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    pub fn probe_entry(
        _bus_info: &I2cBusInfo,
        entry: &PciGpuEntry<()>,
        bus: Box<dyn I2cTransport>,
    ) -> Vec<Box<dyn RgbController>> {
        Self::probe(
            bus,
            entry.i2c_addr,
            entry.pci_device,
            entry.pci_subsystem_device,
            entry.name,
        )
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
    }
}

fn bw_mode(name: &str, value: i32, extra_flags: ModeFlags, color_mode: ModeColorMode) -> Mode {
    Mode {
        name: name.into(),
        value,
        flags: extra_flags | ModeFlags::AUTOMATIC_SAVE,
        brightness_min: 0,
        brightness_max: 100,
        brightness: 100,
        speed_min: 0,
        speed_max: 100,
        speed: 20,
        color_mode,
        ..Default::default()
    }
}

impl RgbController for ZotacBlackwellGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..self.state.zones.len() {
            self.set_zone_mode(z)?;
        }
        self.commit()
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if zone_idx < self.state.zones.len() {
            self.set_zone_mode(zone_idx)?;
            self.commit()?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.device_update_zone_leds(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_zotac_blackwell_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        ZOTAC_BLACKWELL_GPU_PCI_ENTRIES,
        ZotacBlackwellGpuController::probe_entry,
    )
}

// ============================================================================
// Zotac Turing (RTX 20xx)
// ============================================================================

const ZOTAC_TURING_REG: u8 = 0xA0;

const ZOTAC_TURING_MODE_STATIC: i32 = 0x00;
const ZOTAC_TURING_MODE_STROBE: i32 = 0x01;
const ZOTAC_TURING_MODE_WAVE: i32 = 0x02;
const ZOTAC_TURING_MODE_BREATHING: i32 = 0x03;
const ZOTAC_TURING_MODE_COLOR_CYCLE: i32 = 0x04;

pub struct ZotacTuringGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl ZotacTuringGpuController {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        let probe_pkt = [ZOTAC_TURING_REG, 0xF1, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00];
        bus.i2c_write_raw(addr, &probe_pkt).ok()?;
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mut modes = vec![
            Mode {
                name: "Direct".into(),
                value: ZOTAC_TURING_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: ZOTAC_TURING_MODE_STROBE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0x09,
                speed_max: 0x00,
                speed: 0x04,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: ZOTAC_TURING_MODE_WAVE,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 0x09,
                speed_max: 0x00,
                speed: 0x04,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: ZOTAC_TURING_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0x09,
                speed_max: 0x00,
                speed: 0x04,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: ZOTAC_TURING_MODE_COLOR_CYCLE,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 0x09,
                speed_max: 0x00,
                speed: 0x04,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut active_mode = 0usize;
        let mut initial_color = RgbColor::BLACK;
        let mut buf = [0u8; 32];
        if let Ok(n) = bus.i2c_read_raw(addr, &mut buf) {
            if n >= 6 {
                let mode_val = buf[0] as i32;
                if let Some(pos) = modes.iter().position(|m| m.value == mode_val) {
                    active_mode = pos;
                    modes[pos].speed = buf[5] as u32;
                }
                initial_color = RgbColor::from_rgb(buf[1], buf[2], buf[3]);
            }
        }

        let state = ControllerState {
            name: name.to_string(),
            vendor: "ZOTAC".into(),
            description: "ZOTAC Turing GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "GPU Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "GPU LED".into(),
                value: 0,
            }],
            colors: vec![initial_color],
            ..Default::default()
        };

        Self { bus, addr, state }
    }

    pub fn probe_entry(
        _bus_info: &I2cBusInfo,
        entry: &PciGpuEntry<()>,
        bus: Box<dyn I2cTransport>,
    ) -> Vec<Box<dyn RgbController>> {
        Self::probe(bus, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default()
    }
}

impl RgbController for ZotacTuringGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let color = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let pkt = [
            ZOTAC_TURING_REG,
            0x00,
            mode.value as u8,
            color.r(),
            color.g(),
            color.b(),
            0x00,
            mode.speed as u8,
        ];
        self.bus.i2c_write_raw(self.addr, &pkt)?;
        let mut rbuf = [0u8; 32];
        let _ = self.bus.i2c_read_raw(self.addr, &mut rbuf);
        Ok(())
    }
}

pub fn detect_zotac_turing_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        ZOTAC_TURING_GPU_PCI_ENTRIES,
        ZotacTuringGpuController::probe_entry,
    )
}

// ============================================================================
// Zotac V2 (RTX 30xx / 40xx)
// ============================================================================

const ZOTAC_V2_REG: u8 = 0xA0;

const ZOTAC_V2_MODE_STATIC: i32 = 0x00;
const ZOTAC_V2_MODE_BREATH: i32 = 0x01;
const ZOTAC_V2_MODE_FADE: i32 = 0x02;
const ZOTAC_V2_MODE_WINK: i32 = 0x03;
const ZOTAC_V2_MODE_FLASH: i32 = 0x04;
const ZOTAC_V2_MODE_RANDOM: i32 = 0x06;
const ZOTAC_V2_MODE_SLIDE: i32 = 0x07;
const ZOTAC_V2_MODE_RAINBOW: i32 = 0x08;
const ZOTAC_V2_MODE_MARQUEE: i32 = 0x09;
const ZOTAC_V2_MODE_DRIP: i32 = 0x0A;
const ZOTAC_V2_MODE_DUET: i32 = 0x17;
const ZOTAC_V2_MODE_PATH: i32 = 0x18;

const ZOTAC_V2_DUET_PRESETS: [([u8; 3], [u8; 3]); 4] = [
    ([0x32, 0xCF, 0xA7], [0x93, 0x34, 0xC2]),
    ([0x00, 0xC9, 0x14], [0x00, 0x20, 0xF5]),
    ([0xD1, 0xFC, 0x00], [0xF1, 0x0C, 0x00]),
    ([0xFF, 0x68, 0x7C], [0xD4, 0x00, 0x4D]),
];

const ZOTAC_V2_KNOWN_CONFIGS: &[(&str, usize, bool)] = &[
    ("N653E-1013", 2, false),
    ("N653A-1013", 1, false),
    ("N612E-1011", 2, false),
    ("N612A-1012", 2, false),
    ("N617E-1011", 3, false),
    ("N618E-1013", 4, true),
    ("N618A-1015", 4, true),
    ("N696E-1040", 1, false),
    ("N675E-1019", 1, true),
    ("N675E-1062", 1, true),
    ("N675A-1019", 5, true),
    ("N675A-1062", 5, true),
];

fn lookup_zotac_v2_config(version: &str) -> (usize, bool) {
    ZOTAC_V2_KNOWN_CONFIGS
        .iter()
        .find(|&&(v, _, _)| v == version)
        .map(|&(_, z, ext)| (z, ext))
        .unwrap_or((0, false))
}

fn parse_cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub struct ZotacV2GpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    version: String,
    number_of_zones: usize,
    zone_num: u8,
    state: ControllerState,
}

impl ZotacV2GpuController {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        let mut rdata = [0u8; 32];
        bus.i2c_read_raw(addr, &mut rdata).ok()?;
        let pkt = [ZOTAC_V2_REG, 0xF1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        bus.i2c_write_raw(addr, &pkt).ok()?;
        let n = bus.i2c_read_raw(addr, &mut rdata).ok()?;
        let version = parse_cstr(&rdata[..n]);
        let (number_of_zones, supports_ext) = lookup_zotac_v2_config(&version);
        if number_of_zones == 0 {
            return None;
        }
        Some(Self::with_config(bus, addr, name, version, number_of_zones, supports_ext))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let pkt = [ZOTAC_V2_REG, 0xF1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let version = if bus.i2c_write_raw(addr, &pkt).is_ok() {
            let mut rdata = [0u8; 32];
            bus.i2c_read_raw(addr, &mut rdata)
                .ok()
                .map(|n| parse_cstr(&rdata[..n]))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let (num, ext) = lookup_zotac_v2_config(&version);
        let (number_of_zones, supports_ext) = if num == 0 { (1, false) } else { (num, ext) };
        Self::with_config(bus, addr, name, version, number_of_zones, supports_ext)
    }

    fn with_config(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        version: String,
        number_of_zones: usize,
        supports_ext: bool,
    ) -> Self {
        let last_real_zone = (number_of_zones - 1) + usize::from(supports_ext);
        let zone_num = (last_real_zone + 1) as u8;

        let mut modes = vec![
            z2_mode("Static", ZOTAC_V2_MODE_STATIC, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_MODE_SPECIFIC_COLOR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Breath", ZOTAC_V2_MODE_BREATH, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Fade", ZOTAC_V2_MODE_FADE, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_RANDOM_COLOR, ModeColorMode::Random, 0),
            z2_mode("Wink", ZOTAC_V2_MODE_WINK, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR, ModeColorMode::ModeSpecific, 1),
        ];

        if number_of_zones > 1 {
            modes.push(z2_mode(
                "Flash",
                ZOTAC_V2_MODE_FLASH,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                0,
            ));
        }

        modes.extend([
            z2_mode("Random", ZOTAC_V2_MODE_RANDOM, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Slide", ZOTAC_V2_MODE_SLIDE, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Rainbow", ZOTAC_V2_MODE_RAINBOW, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::Random, 0),
            z2_mode("Rainbow (circuit)", ZOTAC_V2_MODE_RAINBOW, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::Random, 0),
            z2_mode("Marquee", ZOTAC_V2_MODE_MARQUEE, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Marquee (circuit)", ZOTAC_V2_MODE_MARQUEE, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Drip", ZOTAC_V2_MODE_DRIP, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::ModeSpecific, 1),
            z2_mode("Drip (circuit)", ZOTAC_V2_MODE_DRIP, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::ModeSpecific, 1),
            Mode {
                name: "Duet".into(),
                value: ZOTAC_V2_MODE_DUET,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_DIRECTION_LR,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::GREEN, RgbColor::BLUE],
                ..Default::default()
            },
            Mode {
                name: "Duet (circuit)".into(),
                value: ZOTAC_V2_MODE_DUET,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_DIRECTION_LR,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::GREEN, RgbColor::BLUE],
                ..Default::default()
            },
            z2_mode("Path", ZOTAC_V2_MODE_PATH, ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::Random, 0),
        ]);

        // Read initial configuration for zoneNum (IDLE=0)
        let mut active_mode = 0usize;
        let get_pkt = [ZOTAC_V2_REG, 0xF0, 0x00, 0x00, 0x00, 0x00, zone_num, 0x00];
        if bus.i2c_write_raw(addr, &get_pkt).is_ok() {
            let mut rdata = [0u8; 32];
            if let Ok(n) = bus.i2c_read_raw(addr, &mut rdata) {
                if n >= 20 {
                    let mode_val = rdata[6] as i32;
                    let is_circuit = rdata[15] != 0;
                    if let Some(pos) = modes.iter().position(|m| {
                        if m.value != mode_val {
                            return false;
                        }
                        if matches!(
                            m.value,
                            ZOTAC_V2_MODE_RAINBOW
                                | ZOTAC_V2_MODE_MARQUEE
                                | ZOTAC_V2_MODE_DRIP
                                | ZOTAC_V2_MODE_DUET
                        ) {
                            m.name.contains("(circuit)") == is_circuit
                        } else {
                            true
                        }
                    }) {
                        active_mode = pos;
                        modes[pos].speed = rdata[10] as u32;
                        modes[pos].brightness = rdata[11] as u32;
                        modes[pos].direction = if rdata[12] == 0 {
                            ModeDirection::Left
                        } else {
                            ModeDirection::Right
                        };
                        if !modes[pos].colors.is_empty() {
                            modes[pos].colors[0] = RgbColor::from_rgb(rdata[7], rdata[8], rdata[9]);
                        }
                        if modes[pos].colors.len() >= 2 {
                            modes[pos].colors[1] = RgbColor::from_rgb(rdata[16], rdata[17], rdata[18]);
                        }
                    }
                }
            }
        }

        let state = ControllerState {
            name: name.to_string(),
            vendor: "ZOTAC".into(),
            description: format!("ZOTAC V2 GPU Device (Version: {version})"),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "GPU Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "GPU LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
            ..Default::default()
        };

        Self {
            bus,
            addr,
            version,
            number_of_zones,
            zone_num,
            state,
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn number_of_zones(&self) -> usize {
        self.number_of_zones
    }

    fn turn_on(&mut self) -> Result<()> {
        let mut pkt = [0u8; 21];
        pkt[0] = ZOTAC_V2_REG;
        pkt[1] = 0x01; // on = true, zone = 0, mode = 0
        self.bus.i2c_write_raw(self.addr, &pkt)
    }

    fn send_mode_packet(&mut self, idle_active: u8, mode: &Mode) -> Result<()> {
        let color1 = mode.colors.first().copied().unwrap_or(RgbColor::BLUE);
        let color2 = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        let is_circuit = if mode.name.contains("(circuit)") {
            1u8
        } else {
            0u8
        };
        let direction = if mode.direction == ModeDirection::Left {
            0u8
        } else {
            1u8
        };
        let color_preset = if mode.value == ZOTAC_V2_MODE_DUET {
            ZOTAC_V2_DUET_PRESETS
                .iter()
                .position(|&(p1, p2)| {
                    color1 == RgbColor::from_rgb(p1[0], p1[1], p1[2])
                        && color2 == RgbColor::from_rgb(p2[0], p2[1], p2[2])
                })
                .unwrap_or(ZOTAC_V2_DUET_PRESETS.len()) as u8
        } else {
            0u8
        };

        let pkt = [
            ZOTAC_V2_REG,
            0x01, // on
            0x00, // reset
            0x00,
            0x00,
            idle_active,
            self.zone_num,
            mode.value as u8,
            color1.r(),
            color1.g(),
            color1.b(),
            mode.speed as u8,
            mode.brightness as u8,
            direction,
            0x00,
            0x01, // synchronized
            is_circuit,
            color2.r(),
            color2.g(),
            color2.b(),
            color_preset,
        ];
        self.bus.i2c_write_raw(self.addr, &pkt)
    }

    pub fn probe_entry(
        _bus_info: &I2cBusInfo,
        entry: &PciGpuEntry<()>,
        bus: Box<dyn I2cTransport>,
    ) -> Vec<Box<dyn RgbController>> {
        Self::probe(bus, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default()
    }
}

fn z2_mode(
    name: &str,
    value: i32,
    extra_flags: ModeFlags,
    color_mode: ModeColorMode,
    color_count: usize,
) -> Mode {
    let has_speed = extra_flags.contains(ModeFlags::HAS_SPEED);
    Mode {
        name: name.into(),
        value,
        flags: ModeFlags::AUTOMATIC_SAVE | extra_flags,
        brightness_min: 0,
        brightness_max: 100,
        brightness: 100,
        speed_min: 0,
        speed_max: if has_speed { 100 } else { 0 },
        speed: if has_speed { 50 } else { 0 },
        color_mode,
        colors_min: color_count as u32,
        colors_max: color_count as u32,
        colors: vec![RgbColor::BLUE; color_count],
        ..Default::default()
    }
}

impl RgbController for ZotacV2GpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        // Turn on (TurnOnOff(true)) before IDLE=0 then ACTIVE=1
        self.turn_on()?;
        self.send_mode_packet(0, &mode)?;
        self.send_mode_packet(1, &mode)?;
        Ok(())
    }
}

pub fn detect_zotac_v2_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        ZOTAC_V2_GPU_PCI_ENTRIES,
        ZotacV2GpuController::probe_entry,
    )
}
