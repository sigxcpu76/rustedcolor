use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, SettingsManager, Zone,
    ZoneType, read_dmi_board_name,
};
use tracing::{debug, info};

use super::pci_helpers::{
    AMD_GPU_VEN, ASROCK_SUB_VEN, INTEL_VEN, bus_matches_pci, is_amd_gpu_i2c_bus,
    is_intel_gpu_i2c_bus, is_mobo_smbus,
};

pub const ASROCK_MOBO_SMBUS_ADDR: u8 = 0x6A;
pub const ASROCK_GPU_SMBUS_ADDR: u8 = 0x36;

const ASROCK_TYPE_ASRLED: u8 = 0x01;
const ASROCK_TYPE_POLYCHROME_V1: u8 = 0x02;
const ASROCK_TYPE_POLYCHROME_V2: u8 = 0x03;
const ASROCK_REG_FIRMWARE_VER: u8 = 0x00;

// ============================================================================
// ASRock ASR RGB SMBus
// ============================================================================

const ASR_REG_MODE: u8 = 0x30;
const ASR_REG_LED_SELECT: u8 = 0x31;

pub const ASRLED_MODE_OFF: i32 = 0x10;
pub const ASRLED_MODE_STATIC: i32 = 0x11;
pub const ASRLED_MODE_BREATHING: i32 = 0x12;
pub const ASRLED_MODE_STROBE: i32 = 0x13;
pub const ASRLED_MODE_SPECTRUM_CYCLE: i32 = 0x14;
pub const ASRLED_MODE_RANDOM: i32 = 0x15;
pub const ASRLED_MODE_MUSIC: i32 = 0x17;
pub const ASRLED_MODE_WAVE: i32 = 0x18;

pub struct AsrockAsrRgbController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    active_mode_byte: u8,
    active_speed: u8,
    state: ControllerState,
}

impl AsrockAsrRgbController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8, fw_version: (u8, u8), board: &str) -> Self {
        let name = format!("ASRock {}", board);
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let mk = |n: &str, v: i32, flags: ModeFlags, cm: ModeColorMode, has_speed: bool| Mode {
            name: n.into(),
            value: v,
            flags: flags | ModeFlags::AUTOMATIC_SAVE,
            speed_min: if has_speed { 0x05 } else { 0 },
            speed_max: 0,
            speed: if has_speed { 0x03 } else { 0 },
            color_mode: cm,
            ..Default::default()
        };
        let modes = vec![
            mk("Off", ASRLED_MODE_OFF, ModeFlags::empty(), ModeColorMode::None, false),
            mk("Static", ASRLED_MODE_STATIC, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed, false),
            mk("Breathing", ASRLED_MODE_BREATHING, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed, true),
            mk("Strobe", ASRLED_MODE_STROBE, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed, true),
            mk("Spectrum Cycle", ASRLED_MODE_SPECTRUM_CYCLE, ModeFlags::HAS_SPEED, ModeColorMode::None, true),
            mk("Random", ASRLED_MODE_RANDOM, ModeFlags::HAS_SPEED, ModeColorMode::None, true),
            mk("Music", ASRLED_MODE_MUSIC, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed, false),
            mk("Wave", ASRLED_MODE_WAVE, ModeFlags::HAS_SPEED, ModeColorMode::None, true),
        ];

        let state = ControllerState {
            name,
            vendor: "ASRock".into(),
            description: "ASRock ASR RGB LED Device".into(),
            version: format!("{}.{}", fw_version.0, fw_version.1),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Motherboard".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Motherboard".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
        };
        Self {
            bus,
            addr,
            active_mode_byte: ASRLED_MODE_OFF as u8,
            active_speed: 0x03,
            state,
        }
    }

    fn send_led(&mut self, led_idx: usize) -> Result<()> {
        let c = self.state.colors.get(led_idx).copied().unwrap_or(RgbColor::BLACK);
        let hw_led = self.state.leds.get(led_idx).map(|l| l.value).filter(|&v| v != 0).unwrap_or(led_idx as u32) as u8;
        let pkt = [c.r(), c.g(), c.b(), self.active_speed];

        if self.active_mode_byte != ASRLED_MODE_OFF as u8 {
            self.bus
                .write_smbus_block_data(self.addr, ASR_REG_LED_SELECT, &[hw_led])?;
        }
        match self.active_mode_byte as i32 {
            ASRLED_MODE_BREATHING | ASRLED_MODE_STROBE | ASRLED_MODE_SPECTRUM_CYCLE => {
                self.bus
                    .write_smbus_block_data(self.addr, self.active_mode_byte, &pkt)?;
            }
            ASRLED_MODE_RANDOM | ASRLED_MODE_WAVE => {
                self.bus
                    .write_smbus_block_data(self.addr, self.active_mode_byte, &[self.active_speed])?;
            }
            ASRLED_MODE_OFF => {}
            _ => {
                self.bus
                    .write_smbus_block_data(self.addr, self.active_mode_byte, &pkt[..3])?;
            }
        }
        Ok(())
    }
}

impl RgbController for AsrockAsrRgbController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for i in 0..self.state.colors.len() {
            self.send_led(i)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.send_led(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if let Some(m) = self.state.modes.get(self.state.active_mode) {
            self.active_mode_byte = m.value as u8;
            self.active_speed = m.speed as u8;
            self.bus
                .write_smbus_block_data(self.addr, ASR_REG_MODE, &[self.active_mode_byte])?;
        }
        self.device_update_leds()
    }
}

// ============================================================================
// ASRock Polychrome V1 SMBus
// ============================================================================

const POLY_V1_REG_MODE: u8 = 0x30;
const POLY_V1_REG_ZONE_SELECT: u8 = 0x31;
const POLY_V1_REG_SET_ALL: u8 = 0x32;
const POLY_V1_REG_ZONE_SIZE: u8 = 0x33;
const POLY_V1_REG_ARGB_GRB: u8 = 0x35;

const POLY_V1_ZONE_NAMES: &[&str] = &[
    "RGB LED 1 Header",
    "RGB LED 2 Header",
    "PCH",
    "IO Cover",
    "Audio",
    "Addressable Header",
];

#[derive(Copy, Clone, Default)]
struct PolyV1ZoneCfg {
    mode: u8,
    speed: u8,
    color: RgbColor,
}

pub struct AsrockPolychromeV1Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    zone_led_count: [u8; 6],
    zone_config: [PolyV1ZoneCfg; 6],
    zone_index_map: Vec<u8>,
    state: ControllerState,
}

impl AsrockPolychromeV1Controller {
    pub fn new(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        fw_version: (u8, u8),
        board: &str,
    ) -> Self {
        let mut zone_led_count = [0u8; 6];
        if let Ok(blk) = bus.read_block_data(addr, POLY_V1_REG_ZONE_SIZE)
            && blk.len() >= 6
        {
            zone_led_count.copy_from_slice(&blk[..6]);
        }

        let argb_order = bus
            .read_block_data(addr, POLY_V1_REG_ARGB_GRB)
            .ok()
            .and_then(|b| b.first().copied())
            .unwrap_or(0);

        let mut zone_config = [PolyV1ZoneCfg::default(); 6];
        for (z_idx, &cnt) in zone_led_count.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            let zi = z_idx as u8;
            let _ = bus.write_smbus_block_data(addr, POLY_V1_REG_ZONE_SELECT, &[zi]);
            if let Ok(sel) = bus.read_block_data(addr, POLY_V1_REG_ZONE_SELECT)
                && sel.first() == Some(&zi)
                && let Ok(m) = bus.read_block_data(addr, POLY_V1_REG_MODE)
                && let Some(&mode_val) = m.first()
            {
                zone_config[z_idx].mode = mode_val;
                if let Ok(pkt) = bus.read_block_data(addr, mode_val)
                    && pkt.len() >= 4
                {
                    zone_config[z_idx].color = RgbColor::from_rgb(pkt[0], pkt[1], pkt[2]);
                    zone_config[z_idx].speed = pkt[3];
                }
            }
        }

        let mut zones = Vec::new();
        let mut leds = Vec::new();
        let mut zone_index_map = Vec::new();

        for (z_idx, &cnt) in zone_led_count.iter().enumerate() {
            if cnt > 0 {
                let zname = POLY_V1_ZONE_NAMES[z_idx];
                zones.push(Zone {
                    name: zname.into(),
                    zone_type: ZoneType::Single,
                    start_idx: leds.len(),
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: if z_idx == 5 { 0x64 } else { 1 },
                    ..Default::default()
                });
                leds.push(Led {
                    name: zname.into(),
                    value: z_idx as u32,
                });
                zone_index_map.push(z_idx as u8);
            }
        }

        let mk = |n: &str, v: i32, flags: ModeFlags, smin: u32, smax: u32, sdef: u32, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags: flags | ModeFlags::AUTOMATIC_SAVE,
            speed_min: smin,
            speed_max: smax,
            speed: sdef,
            color_mode: cm,
            ..Default::default()
        };

        let modes = vec![
            mk("Off", 0x10, ModeFlags::empty(), 0, 0, 0, ModeColorMode::None),
            mk("Static", 0x11, ModeFlags::HAS_PER_LED_COLOR, 0, 0, 0, ModeColorMode::PerLed),
            mk("Breathing", 0x12, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, 0x0A, 0x02, 0x02, ModeColorMode::PerLed),
            mk("Strobe", 0x13, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, 0xA0, 0x05, 0x14, ModeColorMode::PerLed),
            mk("Spectrum Cycle", 0x14, ModeFlags::HAS_SPEED, 0xA0, 0x0A, 0x14, ModeColorMode::PerLed),
            mk("Random", 0x15, ModeFlags::HAS_SPEED, 0xA0, 0x05, 0x28, ModeColorMode::None),
            mk("Music", 0x17, ModeFlags::empty(), 0, 0, 0, ModeColorMode::None),
            mk("Wave", 0x18, ModeFlags::HAS_SPEED, 0x06, 0x01, 0x02, ModeColorMode::None),
            mk("Spring", 0x19, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x04, ModeColorMode::PerLed),
            mk("Meteor", 0x1A, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x0A, ModeColorMode::PerLed),
            mk("Stack", 0x1B, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x04, ModeColorMode::PerLed),
            mk("Cram", 0x1C, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x04, ModeColorMode::PerLed),
            mk("Scan", 0x1D, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x0A, ModeColorMode::PerLed),
            mk("Neon", 0x1E, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x20, ModeColorMode::PerLed),
            mk("Water", 0x1F, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x0A, ModeColorMode::PerLed),
            mk("Rainbow", 0x20, ModeFlags::HAS_SPEED, 0x12, 0x01, 0x0A, ModeColorMode::None),
            Mode {
                name: "ARGB Header Config".into(),
                value: POLY_V1_REG_ARGB_GRB as i32,
                flags: ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 0x64,
                speed: zone_led_count[5] as u32,
                direction: if argb_order != 0 { ModeDirection::Right } else { ModeDirection::Left },
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let active_mode = modes
            .iter()
            .position(|m| m.value == zone_config[0].mode as i32)
            .unwrap_or(0);
        let mut colors = vec![RgbColor::BLACK; leds.len()];
        if modes[active_mode].value != 0x10 {
            for (i, &zi) in zone_index_map.iter().enumerate() {
                colors[i] = zone_config[zi as usize].color;
            }
        }

        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let state = ControllerState {
            name: format!("ASRock {}", board),
            vendor: "ASRock".into(),
            description: "ASRock Polychrome v1 Device".into(),
            version: format!("{}.{}", fw_version.0, fw_version.1),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors,
        };

        Self {
            bus,
            addr,
            zone_led_count,
            zone_config,
            zone_index_map,
            state,
        }
    }

    fn set_zone_mode(&mut self, hw_zone: u8, mode: u8, speed: u8) -> Result<()> {
        let zi = hw_zone as usize;
        if zi < self.zone_config.len() {
            self.zone_config[zi].mode = mode;
            self.zone_config[zi].speed = speed;
        }
        self.bus
            .write_smbus_block_data(self.addr, POLY_V1_REG_SET_ALL, &[0x00])?;
        self.bus
            .write_smbus_block_data(self.addr, POLY_V1_REG_ZONE_SELECT, &[hw_zone])?;
        self.bus
            .write_smbus_block_data(self.addr, POLY_V1_REG_MODE, &[mode])?;
        Ok(())
    }

    fn set_zone_color(&mut self, hw_zone: u8, c: RgbColor) -> Result<()> {
        let zi = hw_zone as usize;
        let cfg = self.zone_config.get(zi).copied().unwrap_or_default();
        let pkt = [c.r(), c.g(), c.b(), cfg.speed];
        if cfg.mode != 0x10 {
            self.bus
                .write_smbus_block_data(self.addr, POLY_V1_REG_ZONE_SELECT, &[hw_zone])?;
        }
        match cfg.mode {
            0x12..=0x14 | 0x19..=0x1F => {
                self.bus.write_smbus_block_data(self.addr, cfg.mode, &pkt)?;
            }
            0x15 | 0x18 | 0x20 => {
                self.bus
                    .write_smbus_block_data(self.addr, cfg.mode, &[cfg.speed])?;
            }
            0x10 => {}
            _ => {
                self.bus
                    .write_smbus_block_data(self.addr, cfg.mode, &pkt[..3])?;
            }
        }
        Ok(())
    }
}

impl RgbController for AsrockPolychromeV1Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for idx in 0..self.zone_index_map.len() {
            self.device_update_single_led(idx)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        let Some(&hw_zone) = self.zone_index_map.get(led_idx) else {
            return Ok(());
        };
        let c = self.state.colors.get(led_idx).copied().unwrap_or(RgbColor::BLACK);
        self.set_zone_color(hw_zone, c)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value != POLY_V1_REG_ARGB_GRB as i32 {
            let indices = self.zone_index_map.clone();
            for (i, hw_zone) in indices.into_iter().enumerate() {
                self.set_zone_mode(hw_zone, mode.value as u8, mode.speed as u8)?;
                self.device_update_single_led(i)?;
            }
        } else {
            let order = if mode.direction == ModeDirection::Left { 0 } else { 1 };
            self.bus
                .write_smbus_block_data(self.addr, POLY_V1_REG_ARGB_GRB, &[order])?;
            let mut new_counts = self.zone_led_count;
            new_counts[5] = mode.speed as u8;
            self.zone_led_count[5] = mode.speed as u8;
            self.bus
                .write_smbus_block_data(self.addr, POLY_V1_REG_ZONE_SIZE, &new_counts)?;
        }
        Ok(())
    }
}

// ============================================================================
// ASRock Polychrome V2 SMBus
// ============================================================================

const POLY_V2_REG_MODE: u8 = 0x30;
const POLY_V2_REG_LED_SELECT: u8 = 0x31;
const POLY_V2_REG_LED_COUNT: u8 = 0x32;
const POLY_V2_REG_LED_CONFIG: u8 = 0x33;
const POLY_V2_REG_COLOR: u8 = 0x34;

const POLY_V2_ZONE_NAMES: &[&str] = &[
    "RGB LED 1 Header",
    "RGB LED 2 Header",
    "Audio",
    "PCH",
    "IO Cover",
    "Addressable Header",
];

pub struct AsrockPolychromeV2Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    active_mode_byte: u8,
    state: ControllerState,
}

impl AsrockPolychromeV2Controller {
    pub fn new(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        fw_version: (u8, u8),
        board: &str,
    ) -> Self {
        let mut zone_led_count = [0u8; 6];
        if let Ok(blk) = bus.read_block_data(addr, POLY_V2_REG_LED_CONFIG)
            && blk.len() >= 6
        {
            zone_led_count.copy_from_slice(&blk[..6]);
        }

        let mut zones = Vec::new();
        let mut leds = Vec::new();
        for (z_idx, &cnt) in zone_led_count.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            let z_cnt = if z_idx == 5 { 1 } else { cnt as u32 };
            zones.push(Zone {
                name: POLY_V2_ZONE_NAMES[z_idx].into(),
                zone_type: if z_cnt > 1 { ZoneType::Linear } else { ZoneType::Single },
                start_idx: leds.len(),
                leds_count: z_cnt,
                leds_min: z_cnt,
                leds_max: z_cnt,
                ..Default::default()
            });
            for led_i in 0..z_cnt {
                leds.push(Led {
                    name: format!("{} {}", POLY_V2_ZONE_NAMES[z_idx], led_i + 1),
                    value: if z_idx == 5 { 0x19 } else { 0 },
                });
            }
        }

        let mk = |n: &str, v: i32, flags: ModeFlags, smin: u32, smax: u32, sdef: u32, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags: flags | ModeFlags::AUTOMATIC_SAVE,
            speed_min: smin,
            speed_max: smax,
            speed: sdef,
            color_mode: cm,
            ..Default::default()
        };

        let modes = vec![
            mk("Off", 0x10, ModeFlags::empty(), 0, 0, 0, ModeColorMode::None),
            mk("Static", 0x11, ModeFlags::HAS_PER_LED_COLOR, 0, 0, 0, ModeColorMode::PerLed),
            mk("Breathing", 0x12, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, 0x0A, 0x02, 0x06, ModeColorMode::PerLed),
            mk("Strobe", 0x13, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, 0xA0, 0x05, 0x4D, ModeColorMode::PerLed),
            mk("Spectrum Cycle", 0x14, ModeFlags::HAS_SPEED, 0xA0, 0x0A, 0x50, ModeColorMode::None),
            mk("Random", 0x15, ModeFlags::HAS_SPEED, 0xA0, 0x05, 0x4D, ModeColorMode::None),
            mk("Wave", 0x17, ModeFlags::HAS_SPEED, 0x06, 0x01, 0x03, ModeColorMode::None),
            mk("Spring", 0x18, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x11, ModeColorMode::None),
            mk("Stack", 0x19, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x11, ModeColorMode::None),
            mk("Cram", 0x1A, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x11, ModeColorMode::None),
            mk("Scan", 0x1B, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x11, ModeColorMode::None),
            mk("Neon", 0x1C, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x11, ModeColorMode::None),
            mk("Water", 0x1D, ModeFlags::HAS_SPEED, 0x20, 0x02, 0x11, ModeColorMode::None),
            mk("Rainbow", 0x1E, ModeFlags::HAS_SPEED, 0x12, 0x02, 0x08, ModeColorMode::None),
        ];

        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let total = leds.len();
        let state = ControllerState {
            name: format!("ASRock {}", board),
            vendor: "ASRock".into(),
            description: "ASRock Polychrome v2 Device".into(),
            version: format!("{}.{}", fw_version.0, fw_version.1),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; total],
        };
        Self {
            bus,
            addr,
            active_mode_byte: 0x10,
            state,
        }
    }
}

impl RgbController for AsrockPolychromeV2Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for i in 0..self.state.colors.len() {
            self.device_update_single_led(i)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        let c = self.state.colors.get(led_idx).copied().unwrap_or(RgbColor::BLACK);
        let hw_led = self.state.leds.get(led_idx).map(|l| l.value).filter(|&v| v != 0).unwrap_or(led_idx as u32) as u8;
        match self.active_mode_byte {
            0x10 | 0x14 | 0x1E => {}
            _ => {
                self.bus
                    .write_smbus_block_data(self.addr, POLY_V2_REG_LED_SELECT, &[hw_led])?;
                self.bus.write_smbus_block_data(
                    self.addr,
                    POLY_V2_REG_COLOR,
                    &[c.r(), c.g(), c.b()],
                )?;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if let Some(m) = self.state.modes.get(self.state.active_mode) {
            self.active_mode_byte = m.value as u8;
            let speed = m.speed as u8;
            self.bus
                .write_smbus_block_data(self.addr, POLY_V2_REG_MODE, &[self.active_mode_byte])?;
            self.bus
                .write_smbus_block_data(self.addr, POLY_V2_REG_LED_COUNT, &[])?;
            if self.active_mode_byte != 0x10 && self.active_mode_byte != 0x11 {
                self.bus
                    .write_smbus_block_data(self.addr, self.active_mode_byte, &[speed])?;
            }
        }
        self.device_update_leds()
    }
}

pub fn detect_asrock_mobo_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    board_name: &str,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_mobo_smbus(bus_info.pci_vendor, bus_info.pci_device)
        || bus_info.pci_subsystem_vendor != ASROCK_SUB_VEN
    {
        return found;
    }

    if probe_bus.write_quick(ASROCK_MOBO_SMBUS_ADDR, 0).is_err() {
        return found;
    }

    let Ok(ver) = probe_bus.read_block_data(ASROCK_MOBO_SMBUS_ADDR, ASROCK_REG_FIRMWARE_VER) else {
        return found;
    };
    if ver.len() < 2 {
        return found;
    }
    let fw = (ver[0], ver[1]);
    let Some(ctrl_bus) = open_bus() else {
        return found;
    };

    match fw.0 {
        ASROCK_TYPE_ASRLED => {
            let ctrl = AsrockAsrRgbController::new(ctrl_bus, ASROCK_MOBO_SMBUS_ADDR, fw, board_name);
            info!("Detected ASRock ASR RGB at {}", ctrl.state.location);
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
        ASROCK_TYPE_POLYCHROME_V1 => {
            let ctrl =
                AsrockPolychromeV1Controller::new(ctrl_bus, ASROCK_MOBO_SMBUS_ADDR, fw, board_name);
            info!("Detected ASRock Polychrome V1 at {}", ctrl.state.location);
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
        ASROCK_TYPE_POLYCHROME_V2 => {
            let ctrl =
                AsrockPolychromeV2Controller::new(ctrl_bus, ASROCK_MOBO_SMBUS_ADDR, fw, board_name);
            info!("Detected ASRock Polychrome V2 at {}", ctrl.state.location);
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
        _ => {}
    }

    found
}

pub fn detect_asrock_smbus_mobos(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let board = read_dmi_board_name();
    let mut found = Vec::new();
    for info in buses {
        if !is_mobo_smbus(info.pci_vendor, info.pci_device)
            || info.pci_subsystem_vendor != ASROCK_SUB_VEN
        {
            continue;
        }
        let Ok(mut probe_bus) = LinuxI2cBus::open(info.clone()) else {
            debug!("Cannot open {} (permissions?)", info.dev_path.display());
            continue;
        };
        let mut open_bus = || {
            LinuxI2cBus::open(info.clone())
                .ok()
                .map(|b| Box::new(b) as Box<dyn I2cTransport>)
        };
        found.extend(detect_asrock_mobo_on_bus(
            info,
            &mut probe_bus,
            &board,
            &mut open_bus,
        ));
    }
    found
}

// ============================================================================
// ASRock GPU SMBus
// ============================================================================

#[derive(Copy, Clone, Debug)]
pub struct AsrockGpuPciEntry {
    pub name: &'static str,
    pub pci_vendor: u16,
    pub pci_device: u16,
    pub pci_subsystem_vendor: u16,
    pub pci_subsystem_device: u16,
    pub i2c_addr: u8,
}

pub const ASROCK_GPU_PCI_TABLE: &[AsrockGpuPciEntry] = &[
    AsrockGpuPciEntry { name: "ASRock Radeon RX 7900 XTX Phantom Gaming", pci_vendor: AMD_GPU_VEN, pci_device: 0x744C, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5304, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 7900 XTX Taichi 24GB OC", pci_vendor: AMD_GPU_VEN, pci_device: 0x744C, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5305, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 7900 XTX Taichi White 24GB OC", pci_vendor: AMD_GPU_VEN, pci_device: 0x744C, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5302, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 7900 XT Phantom Gaming 20GB OC", pci_vendor: AMD_GPU_VEN, pci_device: 0x744C, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5308, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 9070 XT Steel Legend", pci_vendor: AMD_GPU_VEN, pci_device: 0x7550, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5403, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 9070 XT Steel Legend Dark", pci_vendor: AMD_GPU_VEN, pci_device: 0x7550, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5414, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 9070 XT Taichi 16GB OC", pci_vendor: AMD_GPU_VEN, pci_device: 0x7550, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5401, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Radeon RX 9060 XT Steel Legend", pci_vendor: AMD_GPU_VEN, pci_device: 0x7590, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x5407, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
    AsrockGpuPciEntry { name: "ASRock Intel Arc B580 Steel Legend 12GB OC", pci_vendor: INTEL_VEN, pci_device: 0xE20B, pci_subsystem_vendor: ASROCK_SUB_VEN, pci_subsystem_device: 0x6020, i2c_addr: ASROCK_GPU_SMBUS_ADDR },
];

pub const ASROCK_GPU_MODE_DIRECT: i32 = 0x11;

pub struct AsrockGpuSmbusController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    enabled_channels: Vec<u8>,
    state: ControllerState,
}

impl AsrockGpuSmbusController {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        // Query enabled channels (cmd 0x14, subcmd 0x01)
        if !asrock_gpu_write_raw(bus.as_mut(), addr, 0x14, 0x01, &[]) {
            return None;
        }
        let mut resp = [0u8; 32];
        if bus.i2c_read_raw(addr, &mut resp).is_err() {
            return None;
        }
        let channel_bits = u16::from_le_bytes([resp[4], resp[5]]);
        if channel_bits == 0 {
            return None;
        }

        // Query LED counts (cmd 0x14, subcmd 0x02)
        if !asrock_gpu_write_raw(bus.as_mut(), addr, 0x14, 0x02, &[]) {
            return None;
        }
        let mut count_resp = [0u8; 32];
        if bus.i2c_read_raw(addr, &mut count_resp).is_err() {
            return None;
        }

        let mut enabled_channels = Vec::new();
        let mut zones = Vec::new();
        let mut leds = Vec::new();

        for ch in 0u8..16 {
            if (channel_bits & (1u16 << ch)) != 0 {
                let zname = match ch {
                    3 => "ARGB Header".to_string(),
                    6 => "Top Side".to_string(),
                    7 => "Fan".to_string(),
                    _ => format!("Channel {}", ch),
                };
                zones.push(Zone {
                    name: zname.clone(),
                    zone_type: ZoneType::Single,
                    start_idx: leds.len(),
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    ..Default::default()
                });
                leds.push(Led {
                    name: zname,
                    value: ch as u32,
                });
                enabled_channels.push(ch);
            }
        }
        if enabled_channels.is_empty() {
            return None;
        }

        let mk = |n: &str, v: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
            name: n.into(),
            value: v,
            flags,
            speed_min: 0xFF,
            speed_max: 0x00,
            speed: 0x80,
            brightness_min: 0x00,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: cm,
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: ASROCK_GPU_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk("Static", 0x01, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Breathing", 0x02, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Strobe", 0x03, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Random", 0x05, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, ModeColorMode::None),
            mk("Wave", 0x07, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, ModeColorMode::None),
            mk("Spring", 0x08, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Stack", 0x09, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Cram", 0x0A, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Scan", 0x0B, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Neon", 0x0C, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE, ModeColorMode::PerLed),
            mk("Water", 0x0D, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, ModeColorMode::None),
            mk("Rainbow", 0x0E, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, ModeColorMode::None),
            mk("Rainbow Wave", 0x0F, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE, ModeColorMode::None),
            Mode {
                name: "Off".into(),
                value: 0x00,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let n_leds = leds.len();
        let state = ControllerState {
            name: name.to_string(),
            vendor: "ASRock".into(),
            description: "ASRock GPU RGB Controller".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; n_leds],
        };
        info!("Detected ASRock GPU SMBus at {}", state.location);
        Some(Self {
            bus,
            addr,
            enabled_channels,
            state,
        })
    }

    fn set_channel_mode(
        &mut self,
        ch: u8,
        mode: u8,
        speed: u8,
        brightness: u8,
        c: RgbColor,
    ) -> Result<()> {
        let data = [mode, c.r(), c.g(), c.b(), speed, brightness, 0x00, 0x1A];
        if !asrock_gpu_write_raw(self.bus.as_mut(), self.addr, 0x10, ch, &data) {
            anyhow::bail!("ASRock GPU I2C write failed for channel {}", ch);
        }
        Ok(())
    }
}

fn asrock_gpu_write_raw(
    bus: &mut dyn I2cTransport,
    addr: u8,
    cmd: u8,
    subcmd: u8,
    data: &[u8],
) -> bool {
    let mut pkt = [0u8; 12];
    pkt[0] = cmd;
    pkt[1] = 0x00;
    pkt[2] = subcmd;
    let copy_len = data.len().min(9);
    pkt[3..3 + copy_len].copy_from_slice(&data[..copy_len]);
    bus.i2c_write_raw(addr, &pkt).is_ok()
}

impl RgbController for AsrockGpuSmbusController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        if mode.value == ASROCK_GPU_MODE_DIRECT
            && !self.state.colors.is_empty()
            && self.state.colors.iter().all(|&c| c == self.state.colors[0])
        {
            return self.set_channel_mode(
                self.enabled_channels[0],
                ASROCK_GPU_MODE_DIRECT as u8,
                0x80,
                0xFF,
                self.state.colors[0],
            );
        }

        for z in 0..self.enabled_channels.len() {
            self.device_update_zone_leds(z)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let Some(&ch) = self.enabled_channels.get(zone_idx) else {
            return Ok(());
        };
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        let c = if mode.color_mode == ModeColorMode::PerLed {
            self.state.colors.get(zone_idx).copied().unwrap_or(RgbColor::BLACK)
        } else {
            RgbColor::BLACK
        };
        if mode.value == ASROCK_GPU_MODE_DIRECT {
            self.set_channel_mode(ch, 0x01, 0x80, 0xFF, c)
        } else {
            let speed = if mode.flags.contains(ModeFlags::HAS_SPEED) {
                mode.speed as u8
            } else {
                0x80
            };
            let brightness = if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                mode.brightness as u8
            } else {
                0xFF
            };
            self.set_channel_mode(ch, mode.value as u8, speed, brightness, c)
        }
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.device_update_zone_leds(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.device_update_mode()?;
        if !asrock_gpu_write_raw(self.bus.as_mut(), self.addr, 0x12, 0x00, &[]) {
            anyhow::bail!("ASRock GPU SaveConfig failed");
        }
        Ok(())
    }
}

pub fn detect_asrock_gpu_on_bus(
    bus_info: &I2cBusInfo,
    settings: Option<&SettingsManager>,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_amd_gpu_i2c_bus(&bus_info.name)
        && !is_intel_gpu_i2c_bus(bus_info.pci_vendor, &bus_info.name)
    {
        return found;
    }

    for entry in ASROCK_GPU_PCI_TABLE {
        if let Some(s) = settings
            && !s.is_detector_enabled(entry.name)
        {
            continue;
        }
        if bus_matches_pci(
            bus_info,
            entry.pci_vendor,
            entry.pci_device,
            entry.pci_subsystem_vendor,
            entry.pci_subsystem_device,
        ) && let Some(ctrl_bus) = open_bus()
            && let Some(ctrl) =
                AsrockGpuSmbusController::probe(ctrl_bus, entry.i2c_addr, entry.name)
        {
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
    }
    found
}

pub fn detect_asrock_gpus(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for info in buses {
        if !is_amd_gpu_i2c_bus(&info.name) && !is_intel_gpu_i2c_bus(info.pci_vendor, &info.name) {
            continue;
        }
        let any_match = ASROCK_GPU_PCI_TABLE.iter().any(|e| {
            settings.is_detector_enabled(e.name)
                && bus_matches_pci(
                    info,
                    e.pci_vendor,
                    e.pci_device,
                    e.pci_subsystem_vendor,
                    e.pci_subsystem_device,
                )
        });
        if !any_match {
            continue;
        }
        let mut open_bus = || {
            LinuxI2cBus::open(info.clone())
                .ok()
                .map(|b| Box::new(b) as Box<dyn I2cTransport>)
        };
        found.extend(detect_asrock_gpu_on_bus(info, Some(settings), &mut open_bus));
    }
    found
}
