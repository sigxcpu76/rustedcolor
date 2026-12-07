use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, ScsiTransport,
    SettingsManager, Zone, ZoneType,
};
use tracing::{debug, info};

use crate::batch_smbus_dram_mb::pci_helpers::is_dram_smbus;

pub const ENE_APPLY_VAL: u8 = 0x01;
pub const ENE_SAVE_VAL: u8 = 0xAA;
pub const ENE_NUM_ZONES: usize = 8;

pub const ENE_REG_DEVICE_NAME: u16 = 0x1000;
pub const ENE_REG_MICRON_CHECK: u16 = 0x1030;
pub const ENE_REG_CONFIG_TABLE: u16 = 0x1C00;
pub const ENE_REG_COLORS_DIRECT: u16 = 0x8000;
pub const ENE_REG_COLORS_EFFECT: u16 = 0x8010;
pub const ENE_REG_DIRECT: u16 = 0x8020;
pub const ENE_REG_MODE: u16 = 0x8021;
pub const ENE_REG_SPEED: u16 = 0x8022;
pub const ENE_REG_DIRECTION: u16 = 0x8023;
pub const ENE_REG_APPLY: u16 = 0x80A0;
pub const ENE_REG_SLOT_INDEX: u16 = 0x80F8;
pub const ENE_REG_I2C_ADDRESS: u16 = 0x80F9;
pub const ENE_REG_COLORS_DIRECT_V2: u16 = 0x8100;
pub const ENE_REG_COLORS_EFFECT_V2: u16 = 0x8160;

pub const ENE_MODE_DIRECT: i32 = 0xFFFF;
pub const ENE_MODE_OFF: i32 = 0;
pub const ENE_MODE_STATIC: i32 = 1;
pub const ENE_MODE_BREATHING: i32 = 2;
pub const ENE_MODE_FLASHING: i32 = 3;
pub const ENE_MODE_SPECTRUM_CYCLE: i32 = 4;
pub const ENE_MODE_RAINBOW: i32 = 5;
pub const ENE_MODE_SPECTRUM_CYCLE_BREATHING: i32 = 6;
pub const ENE_MODE_CHASE_FADE: i32 = 7;
pub const ENE_MODE_SPECTRUM_CYCLE_CHASE_FADE: i32 = 8;
pub const ENE_MODE_CHASE: i32 = 9;
pub const ENE_MODE_SPECTRUM_CYCLE_CHASE: i32 = 10;
pub const ENE_MODE_RANDOM_FLICKER: i32 = 13;
pub const ENE_MODE_DOUBLE_FADE: i32 = 14;

pub const ENE_SPEED_SLOWEST: u32 = 0x04;
pub const ENE_SPEED_NORMAL: u32 = 0x02;
pub const ENE_SPEED_FASTEST: u32 = 0x00;

const ENE_DIRECTION_FORWARD: u8 = 0x0;
const ENE_DIRECTION_REVERSE: u8 = 0x1;

const ENE_LED_CHANNEL_DRAM_2: u8 = 0x05;
const ENE_LED_CHANNEL_DRAM_3: u8 = 0x0E;
const ENE_LED_CHANNEL_CENTER_START: u8 = 0x82;
const ENE_LED_CHANNEL_CENTER: u8 = 0x83;
const ENE_LED_CHANNEL_AUDIO: u8 = 0x84;
const ENE_LED_CHANNEL_BACK_IO: u8 = 0x85;
const ENE_LED_CHANNEL_RGB_HEADER: u8 = 0x86;
const ENE_LED_CHANNEL_RGB_HEADER_2: u8 = 0x87;
const ENE_LED_CHANNEL_BACKPLATE: u8 = 0x88;
const ENE_LED_CHANNEL_DRAM: u8 = 0x8A;
const ENE_LED_CHANNEL_PCIE: u8 = 0x8B;
const ENE_LED_CHANNEL_RGB_HEADER_3: u8 = 0x91;

const ENE_CONFIG_LED_COUNT: usize = 0x02;
const ENE_CONFIG_LED_COUNT_0107: usize = 0x03;
const ENE_CONFIG_CHANNEL_V1: usize = 0x13;
const ENE_CONFIG_CHANNEL_V2: usize = 0x1B;

pub const ENE_RAM_ADDRESSES: &[u8] = &[
    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x4F, 0x66, 0x67, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
];

pub const AURA_MOBO_ADDRESSES: &[u8] = &[0x40, 0x4E, 0x4F];

/// Transport backend for ENE SMBus / SCSI-bridge / NVMe-bridge controllers.
pub trait EneIoBackend: Send {
    fn is_rog_arion(&self) -> bool {
        false
    }
    fn location(&self) -> String;
    fn max_block(&self) -> usize;
    fn ene_read(&mut self, reg: u16) -> Result<u8>;
    fn ene_write(&mut self, reg: u16, val: u8) -> Result<()>;
    fn ene_write_block(&mut self, reg: u16, data: &[u8]) -> Result<()>;
}

pub struct EneI2cBackend {
    bus: Box<dyn I2cTransport>,
    addr: u8,
}

impl EneI2cBackend {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8) -> Self {
        Self { bus, addr }
    }
}

impl EneIoBackend for EneI2cBackend {
    fn location(&self) -> String {
        format!("I2C: {} (0x{:02X})", self.bus.dev_path(), self.addr)
    }

    fn max_block(&self) -> usize {
        3
    }

    fn ene_read(&mut self, reg: u16) -> Result<u8> {
        ene_i2c_read_raw(self.bus.as_mut(), self.addr, reg)
    }

    fn ene_write(&mut self, reg: u16, val: u8) -> Result<()> {
        ene_i2c_write_raw(self.bus.as_mut(), self.addr, reg, val)
    }

    fn ene_write_block(&mut self, reg: u16, data: &[u8]) -> Result<()> {
        self.bus
            .write_word_data(self.addr, 0x00, reg.swap_bytes())?;
        if self.bus.write_smbus_block_data(self.addr, 0x03, data).is_err() {
            for &b in data {
                self.bus.write_byte_data(self.addr, 0x01, b)?;
            }
        }
        Ok(())
    }
}

pub struct EneScsiArionBackend {
    scsi: Box<dyn ScsiTransport>,
}

impl EneScsiArionBackend {
    pub fn new(scsi: Box<dyn ScsiTransport>) -> Self {
        Self { scsi }
    }

    fn send_packet(&mut self, reg: u16, packet: &[u8]) -> Result<()> {
        let mut cdb = [0u8; 16];
        cdb[0] = 0xEC;
        cdb[1] = 0x41;
        cdb[2] = 0x53;
        cdb[3] = (reg >> 8) as u8;
        cdb[4] = (reg & 0xFF) as u8;
        cdb[13] = packet.len().min(u8::MAX as usize) as u8;
        self.scsi.send_cdb(&cdb, Some(packet), None)?;
        Ok(())
    }
}

impl EneIoBackend for EneScsiArionBackend {
    fn is_rog_arion(&self) -> bool {
        true
    }

    fn location(&self) -> String {
        format!("SCSI: {}", self.scsi.device_path())
    }

    fn max_block(&self) -> usize {
        24
    }

    fn ene_read(&mut self, _reg: u16) -> Result<u8> {
        Ok(0)
    }

    fn ene_write(&mut self, reg: u16, val: u8) -> Result<()> {
        self.send_packet(reg, &[val])
    }

    fn ene_write_block(&mut self, reg: u16, data: &[u8]) -> Result<()> {
        self.send_packet(reg, data)
    }
}

pub fn ene_i2c_read_raw(bus: &mut dyn I2cTransport, addr: u8, reg: u16) -> Result<u8> {
    bus.write_word_data(addr, 0x00, reg.swap_bytes())?;
    bus.read_byte_data(addr, 0x81)
}

pub fn ene_i2c_write_raw(bus: &mut dyn I2cTransport, addr: u8, reg: u16, val: u8) -> Result<()> {
    bus.write_word_data(addr, 0x00, reg.swap_bytes())?;
    bus.write_byte_data(addr, 0x01, val)
}

pub fn test_ene_smbus_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    let ok = bus.read_byte(addr).is_ok() || bus.read_byte_data(addr, 0x00).is_ok();
    if !ok {
        return false;
    }

    for i in 0xA0u8..0xB0u8 {
        match bus.read_byte_data(addr, i) {
            Ok(v) if v == (i - 0xA0) => {}
            _ => return false,
        }
    }

    let mut micron_buf = [0u8; 16];
    for (i, slot) in micron_buf.iter_mut().enumerate() {
        let Ok(b) = ene_i2c_read_raw(bus, addr, ENE_REG_MICRON_CHECK + i as u16) else {
            return false;
        };
        *slot = b;
    }

    let micron_str = c_str_from_bytes(&micron_buf);
    if micron_str == "Micron" {
        debug!("ENE SMBus: device 0x{:02X} is Micron, skipping", addr);
        return false;
    }

    true
}

fn c_str_from_bytes(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub struct EneSmbusDramController {
    backend: Box<dyn EneIoBackend>,
    direct_reg: u16,
    effect_reg: u16,
    led_count: usize,
    state: ControllerState,
}

impl EneSmbusDramController {
    /// Probe an ENE SMBus device over `Box<dyn I2cTransport>` with default DRAM metadata.
    pub fn probe(bus: Box<dyn I2cTransport>, addr: u8) -> Option<Self> {
        let enable_save = read_ene_enable_save(&SettingsManager::load(None));
        Self::probe_i2c(
            bus,
            addr,
            &format!("ENE DRAM (0x{:02X})", addr),
            DeviceType::Dram,
            enable_save,
        )
    }

    /// Probe an ENE SMBus device over `Box<dyn I2cTransport>` (DRAM / Motherboard / GPU).
    pub fn probe_i2c(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        dev_name: &str,
        device_type: DeviceType,
        enable_save: bool,
    ) -> Option<Self> {
        let backend: Box<dyn EneIoBackend> = Box::new(EneI2cBackend::new(bus, addr));
        Self::from_backend(backend, dev_name, device_type, enable_save)
    }

    /// Construct an ASUS ROG Strix Arion controller over `Box<dyn ScsiTransport>`.
    pub fn from_scsi_arion(scsi: Box<dyn ScsiTransport>, enable_save: bool) -> Option<Self> {
        let backend: Box<dyn EneIoBackend> = Box::new(EneScsiArionBackend::new(scsi));
        Self::from_backend(
            backend,
            "Asus ROG Strix Arion",
            DeviceType::Storage,
            enable_save,
        )
    }

    pub fn from_backend(
        mut backend: Box<dyn EneIoBackend>,
        dev_name: &str,
        device_type: DeviceType,
        enable_save: bool,
    ) -> Option<Self> {
        let mut config_table = [0u8; 64];
        let device_version: String;

        if backend.is_rog_arion() {
            config_table[ENE_CONFIG_LED_COUNT] = 4;
            config_table[0x03] = 4;
            device_version = "ROG STRIX ARION".to_string();
        } else {
            let mut ver_bytes = [0u8; 16];
            for (i, slot) in ver_bytes.iter_mut().enumerate() {
                *slot = backend.ene_read(ENE_REG_DEVICE_NAME + i as u16).ok()?;
            }
            ver_bytes[15] = 0;
            device_version = c_str_from_bytes(&ver_bytes);

            for (i, slot) in config_table.iter_mut().enumerate() {
                *slot = backend.ene_read(ENE_REG_CONFIG_TABLE + i as u16).ok()?;
            }
        }

        let mut led_count = config_table[ENE_CONFIG_LED_COUNT] as usize;
        let mut supports_mode_14 = false;

        let (direct_reg, effect_reg, channel_cfg) = match device_version.as_str() {
            "LED-0116" | "DIMM_LED-0102" | "DIMM_LED-0103" | "AUMA0-E8K4-0101" => {
                (ENE_REG_COLORS_DIRECT, ENE_REG_COLORS_EFFECT, ENE_CONFIG_CHANNEL_V1)
            }
            "AUDA0-E6K5-0101" => {
                for cfg_zone_idx in 0..ENE_NUM_ZONES {
                    if config_table[ENE_CONFIG_CHANNEL_V1 + cfg_zone_idx] == ENE_LED_CHANNEL_DRAM_3
                    {
                        supports_mode_14 = true;
                        break;
                    }
                }
                (
                    ENE_REG_COLORS_DIRECT_V2,
                    ENE_REG_COLORS_EFFECT_V2,
                    ENE_CONFIG_CHANNEL_V1,
                )
            }
            "AUMA0-E6K5-0106" | "AUMA0-E6K5-0105" | "AUMA0-E6K5-0104" | "ROG STRIX ARION" => (
                ENE_REG_COLORS_DIRECT_V2,
                ENE_REG_COLORS_EFFECT_V2,
                ENE_CONFIG_CHANNEL_V2,
            ),
            "AUMA0-E6K5-0107"
            | "AUMA0-E6K5-1110"
            | "AUMA0-E6K5-1111"
            | "AUMA0-E6K5-1107"
            | "AUMA0-E6K5-1113"
            | "AUMA0-E6K5-1114" => {
                led_count = config_table[ENE_CONFIG_LED_COUNT_0107] as usize;
                (
                    ENE_REG_COLORS_DIRECT_V2,
                    ENE_REG_COLORS_EFFECT_V2,
                    ENE_CONFIG_CHANNEL_V2,
                )
            }
            "AUMA0-E6K5-0008" => {
                led_count = config_table[ENE_CONFIG_LED_COUNT_0107] as usize;
                (
                    ENE_REG_COLORS_DIRECT_V2,
                    ENE_REG_COLORS_EFFECT_V2,
                    ENE_CONFIG_CHANNEL_V1,
                )
            }
            _ => return None,
        };

        if led_count == 0 {
            return None;
        }

        let location = backend.location();
        let vendor = if device_version.contains("DIMM_LED") || device_version.contains("AUDA") {
            "ENE"
        } else if device_version.contains("ROG STRIX ARION") {
            "ASUS"
        } else if location.contains("NVMe:") {
            "XPG"
        } else {
            "ASUS"
        };

        let modes = build_ene_modes(enable_save, supports_mode_14);
        let (zones, leds) = build_ene_zones(&config_table, channel_cfg, backend.is_rog_arion(), led_count);
        let total_leds = leds.len();

        let mut state = ControllerState {
            name: dev_name.to_string(),
            vendor: vendor.into(),
            description: "ENE SMBus Device".into(),
            version: device_version,
            serial: String::new(),
            location,
            device_type,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; total_leds],
        };
        state.setup_colors();

        let mut ctrl = Self {
            backend,
            direct_reg,
            effect_reg,
            led_count: total_leds,
            state,
        };

        ctrl.init_device_mode();
        info!("Detected ENE SMBus device at {}", ctrl.state.location);
        Some(ctrl)
    }

    fn init_device_mode(&mut self) {
        if self.backend.is_rog_arion() {
            return;
        }

        let Ok(raw_mode) = self.backend.ene_read(ENE_REG_MODE) else {
            return;
        };
        let speed = self.backend.ene_read(ENE_REG_SPEED).unwrap_or(2);
        let direction = self.backend.ene_read(ENE_REG_DIRECTION).unwrap_or(0);
        let direct = self.backend.ene_read(ENE_REG_DIRECT).unwrap_or(0);

        let mut dev_mode = if direct != 0 {
            ENE_MODE_DIRECT
        } else {
            raw_mode as i32
        };

        let mut color_mode = ModeColorMode::PerLed;
        match dev_mode {
            ENE_MODE_OFF | ENE_MODE_RAINBOW | ENE_MODE_SPECTRUM_CYCLE | ENE_MODE_RANDOM_FLICKER
            | ENE_MODE_DOUBLE_FADE => {
                color_mode = ModeColorMode::None;
            }
            ENE_MODE_SPECTRUM_CYCLE_CHASE => {
                dev_mode = ENE_MODE_CHASE;
                color_mode = ModeColorMode::Random;
            }
            ENE_MODE_SPECTRUM_CYCLE_BREATHING => {
                dev_mode = ENE_MODE_BREATHING;
                color_mode = ModeColorMode::Random;
            }
            ENE_MODE_SPECTRUM_CYCLE_CHASE_FADE => {
                dev_mode = ENE_MODE_CHASE_FADE;
                color_mode = ModeColorMode::Random;
            }
            _ => {}
        }

        if let Some(idx) = self.state.modes.iter().position(|m| m.value == dev_mode) {
            self.state.active_mode = idx;
            let mode = &mut self.state.modes[idx];
            mode.color_mode = color_mode;
            if mode.flags.contains(ModeFlags::HAS_SPEED) {
                mode.speed = speed as u32;
            }
            if mode.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
                mode.direction = if direction == ENE_DIRECTION_REVERSE {
                    ModeDirection::Right
                } else {
                    ModeDirection::Left
                };
            }
        }

        let base = if self.state.active_mode == 0 {
            self.direct_reg
        } else {
            self.effect_reg
        };
        for idx in 0..self.state.leds.len() {
            let led = self.state.leds[idx].value as u16;
            let r = self.backend.ene_read(base + 3 * led).unwrap_or(0);
            let b = self.backend.ene_read(base + 3 * led + 1).unwrap_or(0);
            let g = self.backend.ene_read(base + 3 * led + 2).unwrap_or(0);
            self.state.colors[idx] = RgbColor::from_rgb(r, g, b);
        }
    }

    fn write_all_colors(&mut self, base_reg: u16, apply: bool) -> Result<()> {
        let mut buf = vec![0u8; self.led_count * 3];
        for (i, c) in self.state.colors.iter().take(self.led_count).enumerate() {
            buf[i * 3] = c.r();
            buf[i * 3 + 1] = c.b();
            buf[i * 3 + 2] = c.g();
        }

        let max_blk = self.backend.max_block().max(1);
        let mut sent = 0usize;
        while sent < buf.len() {
            let chunk_len = (buf.len() - sent).min(max_blk);
            self.backend
                .ene_write_block(base_reg + sent as u16, &buf[sent..sent + chunk_len])?;
            sent += chunk_len;
        }

        if apply {
            self.backend.ene_write(ENE_REG_APPLY, ENE_APPLY_VAL)?;
        }
        Ok(())
    }
}

impl RgbController for EneSmbusDramController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.active_mode == 0 {
            self.write_all_colors(self.direct_reg, false)
        } else {
            self.write_all_colors(self.effect_reg, true)
        }
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let Some(zone) = self.state.zones.get(zone_idx).cloned() else {
            return Ok(());
        };
        let is_direct = self.state.active_mode == 0;
        let base = if is_direct {
            self.direct_reg
        } else {
            self.effect_reg
        };

        for idx in zone.start_idx..zone.start_idx + zone.leds_count as usize {
            if let (Some(led), Some(c)) = (self.state.leds.get(idx), self.state.colors.get(idx)) {
                let rgb = [c.r(), c.b(), c.g()];
                self.backend
                    .ene_write_block(base + 3 * (led.value as u16), &rgb)?;
            }
        }
        if !is_direct {
            self.backend.ene_write(ENE_REG_APPLY, ENE_APPLY_VAL)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        let Some(&c) = self.state.colors.get(led_idx) else {
            return Ok(());
        };
        let is_direct = self.state.active_mode == 0;
        let base = if is_direct {
            self.direct_reg
        } else {
            self.effect_reg
        };
        let rgb = [c.r(), c.b(), c.g()];
        self.backend
            .ene_write_block(base + 3 * (led_idx as u16), &rgb)?;
        if !is_direct {
            self.backend.ene_write(ENE_REG_APPLY, ENE_APPLY_VAL)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == ENE_MODE_DIRECT {
            self.backend.ene_write(ENE_REG_DIRECT, 0x01)?;
            self.backend.ene_write(ENE_REG_APPLY, ENE_APPLY_VAL)?;
            return Ok(());
        }

        let mut new_mode = mode.value;
        if mode.color_mode == ModeColorMode::Random {
            new_mode = match new_mode {
                ENE_MODE_CHASE => ENE_MODE_SPECTRUM_CYCLE_CHASE,
                ENE_MODE_BREATHING => ENE_MODE_SPECTRUM_CYCLE_BREATHING,
                ENE_MODE_CHASE_FADE => ENE_MODE_SPECTRUM_CYCLE_CHASE_FADE,
                other => other,
            };
        }

        let new_speed = if mode.flags.contains(ModeFlags::HAS_SPEED) {
            mode.speed as u8
        } else {
            0
        };
        let new_dir = if mode.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
            match mode.direction {
                ModeDirection::Right => ENE_DIRECTION_REVERSE,
                _ => ENE_DIRECTION_FORWARD,
            }
        } else {
            0
        };

        self.backend.ene_write(ENE_REG_MODE, new_mode as u8)?;
        self.backend.ene_write(ENE_REG_SPEED, new_speed)?;
        self.backend.ene_write(ENE_REG_DIRECTION, new_dir)?;
        self.backend.ene_write(ENE_REG_APPLY, ENE_APPLY_VAL)?;
        self.backend.ene_write(ENE_REG_DIRECT, 0x00)?;
        self.backend.ene_write(ENE_REG_APPLY, ENE_APPLY_VAL)?;
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.device_update_mode()?;
        self.backend.ene_write(ENE_REG_APPLY, ENE_SAVE_VAL)?;
        Ok(())
    }
}

fn ene_channel_name(channel_id: u8, is_rog_arion: bool) -> &'static str {
    if is_rog_arion {
        return "SSD";
    }
    match channel_id {
        ENE_LED_CHANNEL_AUDIO => "Audio",
        ENE_LED_CHANNEL_BACKPLATE => "Backplate",
        ENE_LED_CHANNEL_BACK_IO => "Back I/O",
        ENE_LED_CHANNEL_CENTER | ENE_LED_CHANNEL_CENTER_START => "Center",
        ENE_LED_CHANNEL_DRAM | ENE_LED_CHANNEL_DRAM_2 | ENE_LED_CHANNEL_DRAM_3 => "DRAM",
        ENE_LED_CHANNEL_PCIE => "PCIe",
        ENE_LED_CHANNEL_RGB_HEADER | ENE_LED_CHANNEL_RGB_HEADER_3 => "RGB Header",
        ENE_LED_CHANNEL_RGB_HEADER_2 => "RGB Header 2",
        _ => "Unknown",
    }
}

fn build_ene_zones(
    config_table: &[u8; 64],
    channel_cfg: usize,
    is_rog_arion: bool,
    fallback_led_count: usize,
) -> (Vec<Zone>, Vec<Led>) {
    let mut zones: Vec<Zone> = Vec::new();

    for cfg_zone_idx in 0..ENE_NUM_ZONES {
        let leds_in_zone = config_table[0x03 + cfg_zone_idx] as u32;
        if leds_in_zone == 0 {
            continue;
        }
        let ch_name = ene_channel_name(config_table[channel_cfg + cfg_zone_idx], is_rog_arion);
        if let Some(existing) = zones.iter_mut().find(|z| z.name == ch_name) {
            existing.leds_count += leds_in_zone;
        } else {
            zones.push(Zone {
                name: ch_name.to_string(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: leds_in_zone,
                leds_min: leds_in_zone,
                leds_max: leds_in_zone,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }
    }

    if zones.is_empty() && fallback_led_count > 0 {
        zones.push(Zone {
            name: "DRAM".to_string(),
            zone_type: if fallback_led_count > 1 {
                ZoneType::Linear
            } else {
                ZoneType::Single
            },
            start_idx: 0,
            leds_count: fallback_led_count as u32,
            leds_min: fallback_led_count as u32,
            leds_max: fallback_led_count as u32,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        });
    }

    let mut leds = Vec::new();
    let mut led_idx = 0u32;
    for z in &mut zones {
        z.start_idx = led_idx as usize;
        z.leds_min = z.leds_count;
        z.leds_max = z.leds_count;
        z.zone_type = if z.leds_count > 1 {
            ZoneType::Linear
        } else {
            ZoneType::Single
        };
        for zone_led_idx in 0..z.leds_count {
            leds.push(Led {
                name: format!("{} LED {}", z.name, zone_led_idx + 1),
                value: led_idx,
            });
            led_idx += 1;
        }
    }

    (zones, leds)
}

fn build_ene_modes(enable_save: bool, supports_mode_14: bool) -> Vec<Mode> {
    let save_flag = if enable_save {
        ModeFlags::MANUAL_SAVE
    } else {
        ModeFlags::empty()
    };

    let mk = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
        name: name.into(),
        value,
        flags,
        speed_min: ENE_SPEED_SLOWEST,
        speed_max: ENE_SPEED_FASTEST,
        speed: ENE_SPEED_NORMAL,
        direction: ModeDirection::Left,
        color_mode: cm,
        ..Default::default()
    };

    let mut modes = vec![
        mk(
            "Direct",
            ENE_MODE_DIRECT,
            ModeFlags::HAS_PER_LED_COLOR,
            ModeColorMode::PerLed,
        ),
        mk("Off", ENE_MODE_OFF, save_flag, ModeColorMode::None),
        mk(
            "Static",
            ENE_MODE_STATIC,
            ModeFlags::HAS_PER_LED_COLOR | save_flag,
            ModeColorMode::PerLed,
        ),
        mk(
            "Breathing",
            ENE_MODE_BREATHING,
            ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_SPEED
                | save_flag,
            ModeColorMode::PerLed,
        ),
        mk(
            "Flashing",
            ENE_MODE_FLASHING,
            ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED | save_flag,
            ModeColorMode::PerLed,
        ),
        mk(
            "Spectrum Cycle",
            ENE_MODE_SPECTRUM_CYCLE,
            ModeFlags::HAS_SPEED | save_flag,
            ModeColorMode::None,
        ),
        mk(
            "Rainbow",
            ENE_MODE_RAINBOW,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | save_flag,
            ModeColorMode::None,
        ),
        mk(
            "Chase Fade",
            ENE_MODE_CHASE_FADE,
            ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_DIRECTION_LR
                | save_flag,
            ModeColorMode::PerLed,
        ),
        mk(
            "Chase",
            ENE_MODE_CHASE,
            ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_DIRECTION_LR
                | save_flag,
            ModeColorMode::PerLed,
        ),
        mk(
            "Random Flicker",
            ENE_MODE_RANDOM_FLICKER,
            ModeFlags::HAS_SPEED | save_flag,
            ModeColorMode::None,
        ),
    ];

    if supports_mode_14 {
        modes.push(mk(
            "Double Fade",
            ENE_MODE_DOUBLE_FADE,
            ModeFlags::HAS_SPEED,
            ModeColorMode::None,
        ));
    }

    modes
}

pub fn read_ene_enable_save(settings: &SettingsManager) -> bool {
    settings
        .get_section("ENESMBusSettings")
        .and_then(|v| v.get("enable_save"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Remap ENE DRAM modules on `0x77` and probe all `ENE_RAM_ADDRESSES` on a bus.
pub fn detect_ene_dram_on_bus(
    probe_bus: &mut dyn I2cTransport,
    enable_save: bool,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    let mut addr_idx: isize = -1;

    for slot in 0u8..8 {
        if probe_bus.read_byte(0x77).is_err() {
            break;
        }
        loop {
            addr_idx += 1;
            if (addr_idx as usize) >= ENE_RAM_ADDRESSES.len() {
                break;
            }
            if probe_bus
                .read_byte(ENE_RAM_ADDRESSES[addr_idx as usize])
                .is_err()
            {
                break;
            }
        }
        if (addr_idx as usize) < ENE_RAM_ADDRESSES.len() {
            let target_addr = ENE_RAM_ADDRESSES[addr_idx as usize];
            let _ = ene_i2c_write_raw(probe_bus, 0x77, ENE_REG_SLOT_INDEX, slot);
            let _ = ene_i2c_write_raw(probe_bus, 0x77, ENE_REG_I2C_ADDRESS, target_addr << 1);
        }
    }

    for &addr in ENE_RAM_ADDRESSES {
        if test_ene_smbus_controller(probe_bus, addr)
            && let Some(ctrl_bus) = open_bus()
            && let Some(ctrl) = EneSmbusDramController::probe_i2c(
                ctrl_bus,
                addr,
                "ENE DRAM",
                DeviceType::Dram,
                enable_save,
            )
        {
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
    }

    found
}

/// Probe AMD PIIX4 / Intel I801 SMBus adapters for ENE DRAM.
pub fn detect_ene_smbus_dram(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let enable_save = read_ene_enable_save(&SettingsManager::load(None));
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    for info in buses {
        if !is_dram_smbus(info.pci_vendor, info.pci_device) {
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
        found.extend(detect_ene_dram_on_bus(
            &mut probe_bus,
            enable_save,
            &mut open_bus,
        ));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MultiZoneBackend {
        config: [u8; 64],
    }

    impl EneIoBackend for MultiZoneBackend {
        fn location(&self) -> String {
            "I2C: /dev/i2c-9 (0x4E)".into()
        }
        fn max_block(&self) -> usize {
            3
        }
        fn ene_read(&mut self, reg: u16) -> Result<u8> {
            if (ENE_REG_DEVICE_NAME..ENE_REG_DEVICE_NAME + 16).contains(&reg) {
                let bytes = b"AUMA0-E6K5-0106\0";
                return Ok(bytes[(reg - ENE_REG_DEVICE_NAME) as usize]);
            }
            if (ENE_REG_CONFIG_TABLE..ENE_REG_CONFIG_TABLE + 64).contains(&reg) {
                return Ok(self.config[(reg - ENE_REG_CONFIG_TABLE) as usize]);
            }
            Ok(0)
        }
        fn ene_write(&mut self, _reg: u16, _val: u8) -> Result<()> {
            Ok(())
        }
        fn ene_write_block(&mut self, _reg: u16, _data: &[u8]) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn multi_zone_start_idx_accumulates_sequentially() {
        let mut config = [0u8; 64];
        // Motherboard AUMA0-E6K5-0106: total LED count at ENE_CONFIG_LED_COUNT (0x02),
        // zone LED counts at 0x03..0x0B, channel IDs at ENE_CONFIG_CHANNEL_V2 (0x1B..)
        config[ENE_CONFIG_LED_COUNT] = 13;
        config[0x03] = 4; // zone 0 -> start_idx = 0
        config[0x04] = 3; // zone 1 -> start_idx = 4
        config[0x05] = 5; // zone 2 -> start_idx = 7
        config[0x06] = 1; // zone 3 -> start_idx = 12
        config[ENE_CONFIG_CHANNEL_V2] = ENE_LED_CHANNEL_AUDIO;
        config[ENE_CONFIG_CHANNEL_V2 + 1] = ENE_LED_CHANNEL_PCIE;
        config[ENE_CONFIG_CHANNEL_V2 + 2] = ENE_LED_CHANNEL_RGB_HEADER;
        config[ENE_CONFIG_CHANNEL_V2 + 3] = ENE_LED_CHANNEL_RGB_HEADER_2;
        let ctrl = EneSmbusDramController::from_backend(
            Box::new(MultiZoneBackend { config }),
            "ASUS Test Mobo",
            DeviceType::Motherboard,
            false,
        )
        .expect("from_backend");

        let zones = &ctrl.state().zones;
        assert_eq!(zones.len(), 4);
        assert_eq!(
            zones.iter().map(|z| z.start_idx).collect::<Vec<_>>(),
            vec![0, 4, 7, 12]
        );
        assert_eq!(ctrl.state().leds.len(), 13);
    }
}
