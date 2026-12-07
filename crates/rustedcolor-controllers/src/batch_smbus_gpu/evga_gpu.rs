use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, SettingsManager, Zone,
    ZoneType,
};

use super::common::{PciGpuEntry, bus_port_id, detect_i2c_pci_entries, format_i2c_location};
use super::pci_tables::{
    EVGA_AMPERE_GPU_PCI_ENTRIES, EVGA_GP102_GPU_PCI_ENTRIES, EVGA_PASCAL_GPU_PCI_ENTRIES,
    EVGA_TURING_GPU_PCI_ENTRIES,
};

// ============================================================================
// EVGA Ampere (V3) GPU
// ============================================================================

const EVGA_V3_MODE_PACKET_SIZE: usize = 10;
const EVGA_V3_INIT: u8 = 0xFF;

const EVGA_V3_REG_FIRMWARE: u8 = 0xB1;
const EVGA_V3_REG_ENABLE: u8 = 0xB2;
const EVGA_V3_REG_MODE: u8 = 0xC0;
const EVGA_V3_REG_STATIC: u8 = 0xC1;
const EVGA_V3_REG_BREATHING: u8 = 0xC5;
const EVGA_V3_REG_COLOR_CYCLE_COUNT: u8 = 0xE5;
const EVGA_V3_REG_COLOR_STACK_COLOR_COUNT: u8 = 0xE6;
const EVGA_V3_REG_COLOR_STACK_DIRECTION: u8 = 0xEB;
const EVGA_V3_REG_SAVE: u8 = 0x90;

const EVGA_V3_MODE_OFF: i32 = 0x00;
const EVGA_V3_MODE_STATIC: i32 = 0x01;
const EVGA_V3_MODE_BREATHING: i32 = 0x02;
const EVGA_V3_MODE_RAINBOW: i32 = 0x03;
const EVGA_V3_MODE_COLOR_CYCLE: i32 = 0x04;
const EVGA_V3_MODE_RAINBOW_WAVE: i32 = 0x05;
const EVGA_V3_MODE_WAVE: i32 = 0x06;
const EVGA_V3_MODE_STAR: i32 = 0x07;
const EVGA_V3_MODE_COLOR_STACK: i32 = 0x08;

const EVGA_V3_BRIGHTNESS_MIN: u32 = 0x00;
const EVGA_V3_BRIGHTNESS_DEFAULT: u32 = 0xFF;
const EVGA_V3_BRIGHTNESS_MAX: u32 = 0xFF;
const EVGA_V3_SPEED_GENERIC_SLOWEST: u32 = 0x4E20;
const EVGA_V3_SPEED_GENERIC_NORMAL: u32 = 0x1388;
const EVGA_V3_SPEED_GENERIC_FASTEST: u32 = 0x03E8;
const EVGA_V3_SPEED_WAVE_SLOWEST: u32 = 0x0148;
const EVGA_V3_SPEED_WAVE_NORMAL: u32 = 0x0028;
const EVGA_V3_SPEED_WAVE_FASTEST: u32 = 0x000A;
const EVGA_V3_SPEED_STAR_SLOWEST: u32 = 0x2710;
const EVGA_V3_SPEED_STAR_NORMAL: u32 = 0x07D0;
const EVGA_V3_SPEED_STAR_FASTEST: u32 = 0x01F4;

const EVGA_V3_ZONE_NAMES: [&str; 4] = [
    "Front Logo",
    "End plate Logo",
    "Back Logo",
    "Addressable Header",
];

#[derive(Clone, Copy)]
struct EvgaV3Config {
    brightness: u8,
    colors: [RgbColor; 7],
    num_colors: u8,
    speed: u16,
    direction: u8,
}

pub struct EvgaAmpereGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    zone_index_map: Vec<u8>,
    state: ControllerState,
}

impl EvgaAmpereGpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_port_id(bus_info) != Some(1) {
            return None;
        }
        let fw = bus.read_i2c_block_data(addr, EVGA_V3_REG_FIRMWARE, 6).ok()?;
        if fw.len() != 6 {
            return None;
        }
        let fw_version = format!("1.{:02}.{:02}", fw[4], fw[5]);
        Some(Self::with_fw_version(bus, addr, name, fw_version))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let fw_version = bus
            .read_i2c_block_data(addr, EVGA_V3_REG_FIRMWARE, 6)
            .ok()
            .filter(|fw| fw.len() == 6)
            .map(|fw| format!("1.{:02}.{:02}", fw[4], fw[5]))
            .unwrap_or_default();
        Self::with_fw_version(bus, addr, name, fw_version)
    }

    fn with_fw_version(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        fw_version: String,
    ) -> Self {
        let mut zone_led_count = [0u8; 4];
        let mut zone_modes = [0u8; 4];
        if let Ok(pkt) = bus.read_i2c_block_data(addr, EVGA_V3_REG_MODE, 10)
            && pkt.len() == 10
        {
            for z in 0..4 {
                zone_modes[z] = pkt[z + 1];
                zone_led_count[z] = pkt[z + 5];
            }
        }
        let _ = bus.write_block_data(addr, EVGA_V3_REG_ENABLE, &[0x04, 0xC6, 0xEB, 0xEA, 0x15]);

        let mut zones = Vec::new();
        let mut leds = Vec::new();
        let mut zone_index_map = Vec::new();
        for z in 0..4usize {
            if zone_led_count[z] > 0 {
                zones.push(Zone {
                    name: EVGA_V3_ZONE_NAMES[z].into(),
                    zone_type: ZoneType::Single,
                    start_idx: 0,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    ..Default::default()
                });
                leds.push(Led {
                    name: EVGA_V3_ZONE_NAMES[z].into(),
                    value: z as u32,
                });
                zone_index_map.push(z as u8);
            }
        }

        let mut modes = vec![
            Mode {
                name: "Off".into(),
                value: EVGA_V3_MODE_OFF,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: EVGA_V3_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                colors_min: 1,
                colors_max: 1,
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: EVGA_V3_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_GENERIC_SLOWEST,
                speed: EVGA_V3_SPEED_GENERIC_NORMAL,
                speed_max: EVGA_V3_SPEED_GENERIC_FASTEST,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: EVGA_V3_MODE_RAINBOW,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_GENERIC_SLOWEST,
                speed: EVGA_V3_SPEED_GENERIC_NORMAL,
                speed_max: EVGA_V3_SPEED_GENERIC_FASTEST,
                color_mode: ModeColorMode::None,
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Color Cycle".into(),
                value: EVGA_V3_MODE_COLOR_CYCLE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_GENERIC_SLOWEST,
                speed: EVGA_V3_SPEED_GENERIC_NORMAL,
                speed_max: EVGA_V3_SPEED_GENERIC_FASTEST,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 7,
                colors: vec![RgbColor::BLACK; 2],
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: EVGA_V3_MODE_RAINBOW_WAVE,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_GENERIC_SLOWEST,
                speed: EVGA_V3_SPEED_GENERIC_NORMAL,
                speed_max: EVGA_V3_SPEED_GENERIC_FASTEST,
                color_mode: ModeColorMode::None,
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: EVGA_V3_MODE_WAVE,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_WAVE_SLOWEST,
                speed: EVGA_V3_SPEED_WAVE_NORMAL,
                speed_max: EVGA_V3_SPEED_WAVE_FASTEST,
                color_mode: ModeColorMode::PerLed,
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Star".into(),
                value: EVGA_V3_MODE_STAR,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_STAR_SLOWEST,
                speed: EVGA_V3_SPEED_STAR_NORMAL,
                speed_max: EVGA_V3_SPEED_STAR_FASTEST,
                color_mode: ModeColorMode::None,
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Color Stack".into(),
                value: EVGA_V3_MODE_COLOR_STACK,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V3_SPEED_WAVE_SLOWEST,
                speed: EVGA_V3_SPEED_WAVE_NORMAL,
                speed_max: EVGA_V3_SPEED_WAVE_FASTEST,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 7,
                colors: vec![RgbColor::BLACK; 2],
                brightness_min: EVGA_V3_BRIGHTNESS_MIN,
                brightness: EVGA_V3_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V3_BRIGHTNESS_MAX,
                ..Default::default()
            },
        ];

        let mut active_mode = 0usize;
        let mut init_colors = vec![RgbColor::BLACK; zone_index_map.len()];
        for (ui_idx, &hw_zone) in zone_index_map.iter().enumerate() {
            let m_idx = (zone_modes[0] as usize).min(modes.len().saturating_sub(1));
            active_mode = m_idx;
            if m_idx != EVGA_V3_MODE_OFF as usize
                && let Some(cfg) = read_v3_zone_config(&mut *bus, addr, hw_zone, m_idx as u8)
            {
                init_colors[ui_idx] = cfg.colors[0];
                if modes[m_idx].color_mode == ModeColorMode::ModeSpecific && ui_idx == 0 {
                    for j in 0..(cfg.num_colors as usize).min(7) {
                        if j < modes[m_idx].colors.len() {
                            modes[m_idx].colors[j] = cfg.colors[j];
                        } else {
                            modes[m_idx].colors.push(cfg.colors[j]);
                        }
                    }
                }
                modes[m_idx].speed = cfg.speed as u32;
                modes[m_idx].brightness = cfg.brightness as u32;
                modes[m_idx].direction = ModeDirection::from_u32(cfg.direction as u32);
            }
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "EVGA".into(),
            description: "EVGA Ampere RGB GPU Device".into(),
            version: fw_version,
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        for (i, c) in init_colors.into_iter().enumerate() {
            if i < state.colors.len() {
                state.colors[i] = c;
            }
        }

        Self {
            bus,
            addr,
            zone_index_map,
            state,
        }
    }

    fn init_card(&mut self) -> Result<()> {
        self.bus
            .write_block_data(self.addr, EVGA_V3_REG_ENABLE, &[0x04, 0xC6, 0xEB, 0xEA, 0x15])
    }

    fn set_all_modes(&mut self, m0: u8, m1: u8, m2: u8, m3: u8, sync: bool) -> Result<()> {
        self.init_card()?;
        let pkt = [
            (EVGA_V3_MODE_PACKET_SIZE - 1) as u8,
            m0,
            m1,
            m2,
            m3,
            EVGA_V3_INIT,
            EVGA_V3_INIT,
            EVGA_V3_INIT,
            EVGA_V3_INIT,
            u8::from(sync),
        ];
        self.bus.write_block_data(self.addr, EVGA_V3_REG_MODE, &pkt)
    }

    fn set_zone(&mut self, zone: u8, mode: u8, cfg: EvgaV3Config) -> Result<()> {
        let [lsb, msb] = cfg.speed.to_le_bytes();
        match mode as i32 {
            EVGA_V3_MODE_OFF => Ok(()),
            EVGA_V3_MODE_STATIC => {
                let pkt = [
                    4,
                    cfg.brightness,
                    cfg.colors[0].r(),
                    cfg.colors[0].g(),
                    cfg.colors[0].b(),
                ];
                self.bus
                    .write_block_data(self.addr, EVGA_V3_REG_STATIC + zone, &pkt)
            }
            EVGA_V3_MODE_BREATHING => {
                let c2 = if cfg.num_colors == 1 {
                    RgbColor::BLACK
                } else {
                    cfg.colors[1]
                };
                let pkt = [
                    9,
                    cfg.brightness,
                    cfg.colors[0].r(),
                    cfg.colors[0].g(),
                    cfg.colors[0].b(),
                    c2.r(),
                    c2.g(),
                    c2.b(),
                    lsb,
                    msb,
                ];
                self.bus
                    .write_block_data(self.addr, EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone, &pkt)
            }
            EVGA_V3_MODE_RAINBOW | EVGA_V3_MODE_RAINBOW_WAVE | EVGA_V3_MODE_STAR => {
                let pkt = [3, cfg.brightness, lsb, msb];
                self.bus
                    .write_block_data(self.addr, EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone, &pkt)
            }
            EVGA_V3_MODE_WAVE => {
                let pkt = [
                    6,
                    cfg.brightness,
                    cfg.colors[0].r(),
                    cfg.colors[0].g(),
                    cfg.colors[0].b(),
                    lsb,
                    msb,
                ];
                self.bus
                    .write_block_data(self.addr, EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone, &pkt)
            }
            EVGA_V3_MODE_COLOR_CYCLE | EVGA_V3_MODE_COLOR_STACK => {
                let mut pkt = [EVGA_V3_INIT; 31];
                pkt[0] = 30;
                for ci in 0..(cfg.num_colors as usize).min(7) {
                    pkt[1 + ci * 4] = cfg.brightness;
                    pkt[2 + ci * 4] = cfg.colors[ci].r();
                    pkt[3 + ci * 4] = cfg.colors[ci].g();
                    pkt[4 + ci * 4] = cfg.colors[ci].b();
                }
                pkt[29] = lsb;
                pkt[30] = msb;
                let mut cnt_pkt = [EVGA_V3_INIT; 5];
                cnt_pkt[0] = 4;
                if (zone as usize) + 1 < 5 {
                    cnt_pkt[(zone as usize) + 1] = cfg.num_colors;
                }
                self.bus.write_block_data(
                    self.addr,
                    EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone,
                    &pkt,
                )?;
                if mode as i32 == EVGA_V3_MODE_COLOR_STACK {
                    self.bus.write_block_data(
                        self.addr,
                        EVGA_V3_REG_COLOR_STACK_COLOR_COUNT,
                        &cnt_pkt,
                    )?;
                    let mut dir_pkt = [EVGA_V3_INIT; 5];
                    dir_pkt[0] = 4;
                    if (zone as usize) + 1 < 5 {
                        dir_pkt[(zone as usize) + 1] = cfg.direction;
                    }
                    self.bus.write_block_data(
                        self.addr,
                        EVGA_V3_REG_COLOR_STACK_DIRECTION,
                        &dir_pkt,
                    )
                } else {
                    self.bus
                        .write_block_data(self.addr, EVGA_V3_REG_COLOR_CYCLE_COUNT, &cnt_pkt)
                }
            }
            _ => Ok(()),
        }
    }
}

fn read_v3_zone_config(
    bus: &mut dyn I2cTransport,
    addr: u8,
    zone: u8,
    mode: u8,
) -> Option<EvgaV3Config> {
    let mut cfg = EvgaV3Config {
        brightness: EVGA_V3_BRIGHTNESS_DEFAULT as u8,
        colors: [RgbColor::BLACK; 7],
        num_colors: 0,
        speed: EVGA_V3_SPEED_GENERIC_NORMAL as u16,
        direction: 0,
    };
    match mode as i32 {
        EVGA_V3_MODE_STATIC => {
            let pkt = bus.read_i2c_block_data(addr, EVGA_V3_REG_STATIC + zone, 5).ok()?;
            if pkt.len() != 5 {
                return None;
            }
            cfg.brightness = pkt[1];
            cfg.colors[0] = RgbColor::from_rgb(pkt[2], pkt[3], pkt[4]);
            cfg.num_colors = 1;
            cfg.speed = 0;
        }
        EVGA_V3_MODE_BREATHING => {
            let pkt = bus
                .read_i2c_block_data(addr, EVGA_V3_REG_BREATHING + zone, 10)
                .ok()?;
            if pkt.len() != 10 {
                return None;
            }
            cfg.brightness = pkt[1];
            cfg.colors[0] = RgbColor::from_rgb(pkt[2], pkt[3], pkt[4]);
            cfg.colors[1] = RgbColor::from_rgb(pkt[5], pkt[6], pkt[7]);
            cfg.num_colors = if cfg.colors[1] != RgbColor::BLACK {
                2
            } else {
                1
            };
            cfg.speed = u16::from_le_bytes([pkt[8], pkt[9]]);
        }
        EVGA_V3_MODE_RAINBOW | EVGA_V3_MODE_RAINBOW_WAVE | EVGA_V3_MODE_STAR => {
            let pkt = bus
                .read_i2c_block_data(addr, EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone, 4)
                .ok()?;
            if pkt.len() != 4 {
                return None;
            }
            cfg.brightness = pkt[1];
            cfg.speed = u16::from_le_bytes([pkt[2], pkt[3]]);
        }
        EVGA_V3_MODE_WAVE => {
            let pkt = bus
                .read_i2c_block_data(addr, EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone, 7)
                .ok()?;
            if pkt.len() != 7 {
                return None;
            }
            cfg.brightness = pkt[1];
            cfg.colors[0] = RgbColor::from_rgb(pkt[2], pkt[3], pkt[4]);
            cfg.num_colors = 1;
            cfg.speed = u16::from_le_bytes([pkt[5], pkt[6]]);
        }
        EVGA_V3_MODE_COLOR_CYCLE | EVGA_V3_MODE_COLOR_STACK => {
            if mode as i32 == EVGA_V3_MODE_COLOR_STACK {
                let cc = bus
                    .read_i2c_block_data(addr, EVGA_V3_REG_COLOR_STACK_COLOR_COUNT, 5)
                    .ok()?;
                if cc.len() != 5 {
                    return None;
                }
                cfg.num_colors = cc[(zone as usize) + 1];
                let dir = bus
                    .read_i2c_block_data(addr, EVGA_V3_REG_COLOR_STACK_DIRECTION, 5)
                    .ok()?;
                if dir.len() != 5 {
                    return None;
                }
                cfg.direction = dir[(zone as usize) + 1];
            } else {
                let cc = bus
                    .read_i2c_block_data(addr, EVGA_V3_REG_COLOR_CYCLE_COUNT, 5)
                    .ok()?;
                if cc.len() != 5 {
                    return None;
                }
                cfg.num_colors = cc[(zone as usize) + 1];
            }
            let pkt = bus
                .read_i2c_block_data(addr, EVGA_V3_REG_STATIC + (mode - 1) * 4 + zone, 31)
                .ok()?;
            if pkt.len() != 31 {
                return None;
            }
            cfg.brightness = pkt[1];
            for ci in 0..(cfg.num_colors as usize).min(7) {
                cfg.colors[ci] =
                    RgbColor::from_rgb(pkt[ci * 4 + 2], pkt[ci * 4 + 3], pkt[ci * 4 + 4]);
            }
            cfg.speed = u16::from_le_bytes([pkt[29], pkt[30]]);
        }
        _ => {}
    }
    Some(cfg)
}

impl RgbController for EvgaAmpereGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let mut cfg = EvgaV3Config {
            brightness: mode.brightness as u8,
            colors: [RgbColor::BLACK; 7],
            num_colors: mode.colors.len().min(7) as u8,
            speed: mode.speed as u16,
            direction: mode.direction as u8,
        };
        let zones = self.zone_index_map.clone();
        for (ui_idx, hw_zone) in zones.into_iter().enumerate() {
            cfg.colors[0] = self.state.colors.get(ui_idx).copied().unwrap_or(RgbColor::BLACK);
            if mode.color_mode == ModeColorMode::ModeSpecific {
                for (i, &c) in mode.colors.iter().take(7).enumerate() {
                    cfg.colors[i] = c;
                }
            }
            self.set_zone(hw_zone, mode.value as u8, cfg)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()?;
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value as u8)
            .unwrap_or(0);
        self.set_all_modes(mode_val, mode_val, mode_val, mode_val, true)
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.bus
            .write_block_data(self.addr, EVGA_V3_REG_SAVE, &[0x04, 0x9E, 0xEB, 0x00, 0x90])
    }
}

pub fn probe_evga_ampere_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    EvgaAmpereGpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_evga_ampere_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        EVGA_AMPERE_GPU_PCI_ENTRIES,
        probe_evga_ampere_entry,
    )
}

// ============================================================================
// EVGA GP102 GPU
// ============================================================================

const EVGA_GP102_REG_MODE: u8 = 0x0C;
const EVGA_GP102_REG_CMD: u8 = 0x0E;
const EVGA_GP102_REG_VALID: u8 = 0x04;
const EVGA_GP102_MODE_OFF: i32 = 0x00;
const EVGA_GP102_MODE_CUSTOM: i32 = 0x01;
const EVGA_GP102_CMD_BEGIN: u8 = 0xE5;
const EVGA_GP102_CMD_COLOR: u8 = 0xE9;
const EVGA_GP102_CMD_END: u8 = 0xE0;

#[derive(Copy, Clone)]
struct Gp102ZoneInfo {
    zone_name: &'static str,
    dev_addr: u8,
    color_addrs: [u8; 3],
    resp_ready: u8,
}

const GP102_ZONE_INFOS: [Gp102ZoneInfo; 3] = [
    Gp102ZoneInfo {
        zone_name: "Nameplate",
        dev_addr: 0x4A,
        color_addrs: [0x09, 0x0A, 0x0B],
        resp_ready: 0x03,
    },
    Gp102ZoneInfo {
        zone_name: "Backplate",
        dev_addr: 0x2A,
        color_addrs: [0x30, 0x31, 0x32],
        resp_ready: 0xE9,
    },
    Gp102ZoneInfo {
        zone_name: "Backplate",
        dev_addr: 0x4F,
        color_addrs: [0x30, 0x31, 0x32],
        resp_ready: 0x03,
    },
];

pub struct EvgaGp102GpuController {
    bus: Box<dyn I2cTransport>,
    active_zones: Vec<Gp102ZoneInfo>,
    state: ControllerState,
}

impl EvgaGp102GpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        name: &str,
    ) -> Option<Self> {
        if bus_port_id(bus_info) != Some(1) {
            return None;
        }
        let mut active_zones = Vec::new();
        for &zi in &GP102_ZONE_INFOS {
            for _ in 0..3 {
                if let Ok(res) = bus.read_byte_data(zi.dev_addr, EVGA_GP102_REG_VALID)
                    && (res == 0x1F || res == 0x91)
                {
                    active_zones.push(zi);
                    break;
                }
            }
        }
        if active_zones.is_empty() {
            return None;
        }
        Some(Self::with_zones(bus, active_zones, name))
    }

    pub fn from_transport(bus: Box<dyn I2cTransport>, name: &str) -> Self {
        Self::with_zones(bus, vec![GP102_ZONE_INFOS[0]], name)
    }

    fn with_zones(
        mut bus: Box<dyn I2cTransport>,
        active_zones: Vec<Gp102ZoneInfo>,
        name: &str,
    ) -> Self {
        let raw_mode = bus
            .read_byte_data(active_zones[0].dev_addr, EVGA_GP102_REG_MODE)
            .map(|m| m as i32)
            .unwrap_or(0);

        let modes = vec![
            Mode {
                name: "Off".into(),
                value: EVGA_GP102_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: EVGA_GP102_MODE_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let active_mode = modes.iter().position(|m| m.value == raw_mode).unwrap_or(0);

        let mut zones = Vec::with_capacity(active_zones.len());
        let mut leds = Vec::with_capacity(active_zones.len());
        let mut init_colors = Vec::with_capacity(active_zones.len());
        for (idx, zi) in active_zones.iter().enumerate() {
            zones.push(Zone {
                name: zi.zone_name.into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            });
            leds.push(Led {
                name: zi.zone_name.into(),
                value: idx as u32,
            });
            let r = bus.read_byte_data(zi.dev_addr, zi.color_addrs[0]).unwrap_or(0);
            let g = bus.read_byte_data(zi.dev_addr, zi.color_addrs[1]).unwrap_or(0);
            let b = bus.read_byte_data(zi.dev_addr, zi.color_addrs[2]).unwrap_or(0);
            init_colors.push(RgbColor::from_rgb(r, g, b));
        }

        let location = active_zones
            .iter()
            .map(|zi| format_i2c_location(bus.as_ref(), zi.dev_addr))
            .collect::<Vec<_>>()
            .join(" ");

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "EVGA".into(),
            description: "EVGA GP102-based RGB GPU Device".into(),
            location,
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        for (i, c) in init_colors.into_iter().enumerate() {
            state.colors[i] = c;
        }

        Self {
            bus,
            active_zones,
            state,
        }
    }

    fn set_zone_color(&mut self, zone_idx: usize, color: RgbColor) -> Result<()> {
        let Some(&zi) = self.active_zones.get(zone_idx) else {
            return Ok(());
        };
        self.bus
            .write_byte_data(zi.dev_addr, EVGA_GP102_REG_CMD, EVGA_GP102_CMD_BEGIN)?;
        self.bus
            .write_byte_data(zi.dev_addr, EVGA_GP102_REG_CMD, EVGA_GP102_CMD_COLOR)?;
        if self.bus.read_byte_data(zi.dev_addr, EVGA_GP102_REG_CMD)? == zi.resp_ready {
            let rgb = [color.r(), color.g(), color.b()];
            for i in 0..3 {
                self.bus
                    .write_byte_data(zi.dev_addr, zi.color_addrs[i], rgb[i])?;
            }
            self.bus
                .write_byte_data(zi.dev_addr, EVGA_GP102_REG_CMD, EVGA_GP102_CMD_END)?;
            let _ = self.bus.read_byte_data(zi.dev_addr, EVGA_GP102_REG_CMD);
        }
        Ok(())
    }
}

impl RgbController for EvgaGp102GpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let colors = self.state.colors.clone();
        for (idx, c) in colors.into_iter().enumerate() {
            self.set_zone_color(idx, c)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if let Some(&c) = self.state.colors.get(zone_idx) {
            self.set_zone_color(zone_idx, c)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value as u8)
            .unwrap_or(0);
        let zones = self.active_zones.clone();
        for zi in zones {
            self.bus
                .write_byte_data(zi.dev_addr, EVGA_GP102_REG_MODE, mode_val)?;
        }
        Ok(())
    }
}

pub fn probe_evga_gp102_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    EvgaGp102GpuController::probe(bus, bus_info, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_evga_gp102_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        EVGA_GP102_GPU_PCI_ENTRIES,
        probe_evga_gp102_entry,
    )
}

// ============================================================================
// EVGA Pascal (V1) GPU
// ============================================================================

const EVGA_V1_REG_MODE: u8 = 0x0C;
const EVGA_V1_REG_RED: u8 = 0x09;
const EVGA_V1_REG_GREEN: u8 = 0x0A;
const EVGA_V1_REG_BLUE: u8 = 0x0B;

const EVGA_V1_MODE_OFF: i32 = 0x00;
const EVGA_V1_MODE_CUSTOM: i32 = 0x01;
const EVGA_V1_MODE_RAINBOW: i32 = 0x02;
const EVGA_V1_MODE_BREATHING: i32 = 0x05;

pub struct EvgaPascalGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl EvgaPascalGpuController {
    pub fn probe(
        bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_port_id(bus_info) != Some(1) {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let raw_mode = bus
            .read_byte_data(addr, EVGA_V1_REG_MODE)
            .map(|m| m as i32)
            .unwrap_or(0);
        let r = bus.read_byte_data(addr, EVGA_V1_REG_RED).unwrap_or(0);
        let g = bus.read_byte_data(addr, EVGA_V1_REG_GREEN).unwrap_or(0);
        let b = bus.read_byte_data(addr, EVGA_V1_REG_BLUE).unwrap_or(0);

        let modes = vec![
            Mode {
                name: "Off".into(),
                value: EVGA_V1_MODE_OFF,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: EVGA_V1_MODE_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: EVGA_V1_MODE_RAINBOW,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: EVGA_V1_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let active_mode = modes.iter().position(|m| m.value == raw_mode).unwrap_or(0);

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "EVGA".into(),
            description: "EVGA RGB v1 GPU Device".into(),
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
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        state.colors[0] = RgbColor::from_rgb(r, g, b);

        Self { bus, addr, state }
    }
}

impl RgbController for EvgaPascalGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if let Some(&c) = self.state.colors.first() {
            self.bus.write_byte_data(self.addr, EVGA_V1_REG_RED, c.r())?;
            self.bus
                .write_byte_data(self.addr, EVGA_V1_REG_GREEN, c.g())?;
            self.bus.write_byte_data(self.addr, EVGA_V1_REG_BLUE, c.b())?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if let Some(m) = self.state.modes.get(self.state.active_mode) {
            self.bus
                .write_byte_data(self.addr, EVGA_V1_REG_MODE, m.value as u8)?;
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, 0x23, 0xE5)
    }
}

pub fn probe_evga_pascal_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    EvgaPascalGpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_evga_pascal_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        EVGA_PASCAL_GPU_PCI_ENTRIES,
        probe_evga_pascal_entry,
    )
}

// ============================================================================
// EVGA Turing (V2) GPU
// ============================================================================

const EVGA_V2_SPEED_MULTIPLIER: u16 = 10;
const EVGA_V2_BRIGHTNESS_MIN: u32 = 0x01;
const EVGA_V2_BRIGHTNESS_DEFAULT: u32 = 0x64;
const EVGA_V2_BRIGHTNESS_MAX: u32 = 0x64;

const EVGA_V2_REG_MODE: u8 = 0x60;
const EVGA_V2_REG_A_TO_B_SPEED_LSB: u8 = 0x62;
const EVGA_V2_REG_A_TO_B_SPEED_MSB: u8 = 0x63;
const EVGA_V2_REG_B_TO_A_SPEED_LSB: u8 = 0x64;
const EVGA_V2_REG_B_TO_A_SPEED_MSB: u8 = 0x65;
const EVGA_V2_REG_COLOR_A_ONTIME_LSB: u8 = 0x66;
const EVGA_V2_REG_COLOR_A_ONTIME_MSB: u8 = 0x67;
const EVGA_V2_REG_COLOR_B_ONTIME_LSB: u8 = 0x68;
const EVGA_V2_REG_COLOR_B_ONTIME_MSB: u8 = 0x69;
const EVGA_V2_REG_COLOR_A_RED: u8 = 0x6C;
const EVGA_V2_REG_COLOR_A_GREEN: u8 = 0x6D;
const EVGA_V2_REG_COLOR_A_BLUE: u8 = 0x6E;
const EVGA_V2_REG_COLOR_A_BRIGHTNESS: u8 = 0x6F;
const EVGA_V2_REG_COLOR_B_RED: u8 = 0x70;
const EVGA_V2_REG_COLOR_B_GREEN: u8 = 0x71;
const EVGA_V2_REG_COLOR_B_BLUE: u8 = 0x72;
const EVGA_V2_REG_COLOR_B_UN_LSB: u8 = 0x74;
const EVGA_V2_REG_COLOR_B_UN_MSB: u8 = 0x75;

const EVGA_V2_RGB_MODE_OFF: i32 = 0x00;
const EVGA_V2_RGB_MODE_STATIC: i32 = 0x01;
const EVGA_V2_RGB_MODE_RAINBOW: i32 = 0x02;
const EVGA_V2_RGB_MODE_BREATHING: i32 = 0x03;
const EVGA_V2_RGB_MODE_PULSE: i32 = 0x04;

const EVGA_V2_HW_MODE_OFF: u8 = 0x00;
const EVGA_V2_HW_MODE_STATIC: u8 = 0x01;
const EVGA_V2_HW_MODE_RAINBOW: u8 = 0x0F;
const EVGA_V2_HW_MODE_BREATHING: u8 = 0x22;

const EVGA_V2_SPEED_BREATHING_SLOWEST: u32 = 0x7D;
const EVGA_V2_SPEED_BREATHING_NORMAL: u32 = 0x4B;
const EVGA_V2_SPEED_BREATHING_FASTEST: u32 = 0x19;
const EVGA_V2_SPEED_PULSE_SLOWEST: u32 = 0xFA;
const EVGA_V2_SPEED_PULSE_NORMAL: u32 = 0x96;
const EVGA_V2_SPEED_PULSE_FASTEST: u32 = 0x32;

pub struct EvgaTuringGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl EvgaTuringGpuController {
    pub fn probe(
        bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_port_id(bus_info) != Some(1) {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mut modes = vec![
            Mode {
                name: "Off".into(),
                value: EVGA_V2_RGB_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: EVGA_V2_RGB_MODE_STATIC,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                colors_min: 1,
                colors_max: 1,
                brightness_min: EVGA_V2_BRIGHTNESS_MIN,
                brightness: EVGA_V2_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V2_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: EVGA_V2_RGB_MODE_RAINBOW,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                brightness_min: EVGA_V2_BRIGHTNESS_MIN,
                brightness: EVGA_V2_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V2_BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: EVGA_V2_RGB_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V2_SPEED_BREATHING_SLOWEST,
                speed: EVGA_V2_SPEED_BREATHING_NORMAL,
                speed_max: EVGA_V2_SPEED_BREATHING_FASTEST,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: EVGA_V2_BRIGHTNESS_MIN,
                brightness: EVGA_V2_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V2_BRIGHTNESS_MAX,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: EVGA_V2_RGB_MODE_PULSE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::MANUAL_SAVE,
                speed_min: EVGA_V2_SPEED_PULSE_SLOWEST,
                speed: EVGA_V2_SPEED_PULSE_NORMAL,
                speed_max: EVGA_V2_SPEED_PULSE_FASTEST,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 2,
                brightness_min: EVGA_V2_BRIGHTNESS_MIN,
                brightness: EVGA_V2_BRIGHTNESS_DEFAULT,
                brightness_max: EVGA_V2_BRIGHTNESS_MAX,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
        ];

        let mut hw_mode = bus.read_byte_data(addr, EVGA_V2_REG_MODE).unwrap_or(0);
        if hw_mode == 0xFF {
            hw_mode = bus.read_byte_data(addr, EVGA_V2_REG_MODE).unwrap_or(0);
        }
        let rgb_mode = match hw_mode {
            EVGA_V2_HW_MODE_OFF => EVGA_V2_RGB_MODE_OFF,
            EVGA_V2_HW_MODE_STATIC => EVGA_V2_RGB_MODE_STATIC,
            EVGA_V2_HW_MODE_RAINBOW => EVGA_V2_RGB_MODE_RAINBOW,
            EVGA_V2_HW_MODE_BREATHING => {
                let lsb = bus
                    .read_byte_data(addr, EVGA_V2_REG_B_TO_A_SPEED_LSB)
                    .unwrap_or(0);
                let msb = bus
                    .read_byte_data(addr, EVGA_V2_REG_B_TO_A_SPEED_MSB)
                    .unwrap_or(0);
                if u16::from_le_bytes([lsb, msb]) == 0 {
                    EVGA_V2_RGB_MODE_PULSE
                } else {
                    EVGA_V2_RGB_MODE_BREATHING
                }
            }
            _ => 0,
        };
        let active_mode = modes.iter().position(|m| m.value == rgb_mode).unwrap_or(0);

        let color_a = RgbColor::from_rgb(
            bus.read_byte_data(addr, EVGA_V2_REG_COLOR_A_RED).unwrap_or(0),
            bus.read_byte_data(addr, EVGA_V2_REG_COLOR_A_GREEN).unwrap_or(0),
            bus.read_byte_data(addr, EVGA_V2_REG_COLOR_A_BLUE).unwrap_or(0),
        );
        let color_b = RgbColor::from_rgb(
            bus.read_byte_data(addr, EVGA_V2_REG_COLOR_B_RED).unwrap_or(0),
            bus.read_byte_data(addr, EVGA_V2_REG_COLOR_B_GREEN).unwrap_or(0),
            bus.read_byte_data(addr, EVGA_V2_REG_COLOR_B_BLUE).unwrap_or(0),
        );

        modes[3].colors[0] = color_a;
        modes[4].colors[0] = color_a;
        if color_b != RgbColor::BLACK {
            modes[3].colors.push(color_b);
            modes[4].colors.push(color_b);
        }

        let speed_lsb = bus
            .read_byte_data(addr, EVGA_V2_REG_COLOR_A_ONTIME_LSB)
            .unwrap_or(0);
        let speed_msb = bus
            .read_byte_data(addr, EVGA_V2_REG_COLOR_A_ONTIME_MSB)
            .unwrap_or(0);
        let speed_val = u16::from_le_bytes([speed_lsb, speed_msb]) / EVGA_V2_SPEED_MULTIPLIER;
        if let Some(m) = modes.get_mut(active_mode) {
            if m.flags.contains(ModeFlags::HAS_SPEED) {
                m.speed = speed_val as u32;
            }
            if let Ok(brt) = bus.read_byte_data(addr, EVGA_V2_REG_COLOR_A_BRIGHTNESS) {
                m.brightness = brt as u32;
            }
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "EVGA".into(),
            description: "EVGA Turing RGB GPU Device".into(),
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
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        state.colors[0] = color_a;

        Self { bus, addr, state }
    }

    fn enable_write(&mut self, enable: bool) -> Result<()> {
        if enable {
            for val in [0xE5, 0xE9, 0xF5, 0xF9] {
                self.bus.write_byte_data(self.addr, 0x0E, val)?;
            }
        } else {
            self.bus.write_byte_data(self.addr, 0x08, 0x01)?;
            self.bus.write_byte_data(self.addr, 0x0E, 0xF0)?;
            self.bus.write_byte_data(self.addr, 0x0E, 0xE0)?;
        }
        Ok(())
    }

    fn send_color(&mut self, start_reg: u8, color: RgbColor, brightness: u8) -> Result<()> {
        self.bus.write_byte_data(self.addr, start_reg, color.r())?;
        self.bus
            .write_byte_data(self.addr, start_reg + 1, color.g())?;
        self.bus
            .write_byte_data(self.addr, start_reg + 2, color.b())?;
        self.bus
            .write_byte_data(self.addr, start_reg + 3, brightness)
    }

    fn send_speed(&mut self, speed: u16, rise_fall: u16) -> Result<()> {
        let [s_lsb, s_msb] = speed.to_le_bytes();
        let [rf_lsb, rf_msb] = rise_fall.to_le_bytes();
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_COLOR_B_UN_LSB, rf_lsb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_COLOR_B_UN_MSB, rf_msb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_B_TO_A_SPEED_LSB, rf_lsb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_B_TO_A_SPEED_MSB, rf_msb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_COLOR_B_ONTIME_LSB, s_lsb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_COLOR_B_ONTIME_MSB, s_msb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_A_TO_B_SPEED_LSB, rf_lsb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_A_TO_B_SPEED_MSB, rf_msb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_COLOR_A_ONTIME_LSB, s_lsb)?;
        self.bus
            .write_byte_data(self.addr, EVGA_V2_REG_COLOR_A_ONTIME_MSB, s_msb)
    }
}

impl RgbController for EvgaTuringGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let color_a = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let brightness = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.brightness as u8)
            .unwrap_or(EVGA_V2_BRIGHTNESS_DEFAULT as u8);
        self.enable_write(true)?;
        self.send_color(EVGA_V2_REG_COLOR_A_RED, color_a, brightness)?;
        self.send_color(EVGA_V2_REG_COLOR_B_RED, RgbColor::BLACK, brightness)?;
        self.enable_write(false)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let mut color_a = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mut color_b = RgbColor::BLACK;
        if mode.color_mode == ModeColorMode::ModeSpecific {
            color_a = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
            color_b = mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        }
        let brightness = mode.brightness as u8;
        let speed = mode.speed as u16;

        self.enable_write(true)?;
        match mode.value {
            EVGA_V2_RGB_MODE_OFF => {
                self.bus
                    .write_byte_data(self.addr, EVGA_V2_REG_MODE, EVGA_V2_HW_MODE_OFF)?;
            }
            EVGA_V2_RGB_MODE_STATIC => {
                self.bus
                    .write_byte_data(self.addr, EVGA_V2_REG_MODE, EVGA_V2_HW_MODE_STATIC)?;
                self.send_color(EVGA_V2_REG_COLOR_A_RED, color_a, brightness)?;
            }
            EVGA_V2_RGB_MODE_RAINBOW => {
                self.bus
                    .write_byte_data(self.addr, EVGA_V2_REG_MODE, EVGA_V2_HW_MODE_RAINBOW)?;
                self.bus
                    .write_byte_data(self.addr, EVGA_V2_REG_COLOR_A_BRIGHTNESS, brightness)?;
                self.bus.write_byte_data(self.addr, 0x19, 0x11)?;
            }
            EVGA_V2_RGB_MODE_BREATHING | EVGA_V2_RGB_MODE_PULSE => {
                self.bus
                    .write_byte_data(self.addr, EVGA_V2_REG_MODE, EVGA_V2_HW_MODE_BREATHING)?;
                self.send_color(EVGA_V2_REG_COLOR_A_RED, color_a, brightness)?;
                self.send_color(EVGA_V2_REG_COLOR_B_RED, color_b, brightness)?;
                let sp16 = speed.saturating_mul(EVGA_V2_SPEED_MULTIPLIER);
                let rf = if mode.value == EVGA_V2_RGB_MODE_PULSE {
                    0
                } else {
                    sp16
                };
                self.send_speed(sp16, rf)?;
                self.bus.write_byte_data(self.addr, 0x61, 0x01)?;
                self.bus.write_byte_data(self.addr, 0x6A, 0x00)?;
                self.bus.write_byte_data(self.addr, 0x6B, 0x00)?;
            }
            _ => {}
        }
        self.enable_write(false)
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, 0x0E, 0xE5)?;
        self.bus.write_byte_data(self.addr, 0x0E, 0xE9)?;
        self.bus.write_byte_data(self.addr, 0x0E, 0xF0)?;
        self.bus.write_byte_data(self.addr, 0x1F, 0xE5)?;
        self.bus.write_byte_data(self.addr, 0x23, 0xE5)?;
        self.bus.write_byte_data(self.addr, 0x0E, 0xE0)?;
        self.bus.write_byte_data(self.addr, 0x0E, 0xE0)
    }
}

pub fn probe_evga_turing_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    EvgaTuringGpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_evga_turing_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        EVGA_TURING_GPU_PCI_ENTRIES,
        probe_evga_turing_entry,
    )
}
