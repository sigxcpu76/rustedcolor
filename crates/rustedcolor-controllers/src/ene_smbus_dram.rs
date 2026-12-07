use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info};

const ENE_REG_DEVICE_NAME: u16 = 0x1000;
const ENE_REG_MODE: u16 = 0x8021;
const ENE_REG_SPEED: u16 = 0x8022;
const ENE_REG_DIRECTION: u16 = 0x8023;
const ENE_REG_APPLY: u16 = 0x80A0;
const ENE_REG_DIRECT_SELECT: u16 = 0x8020;
const ENE_REG_COLORS_DIRECT: u16 = 0x8000;
const ENE_REG_COLORS_EFFECT: u16 = 0x8010;

const ENE_MODE_DIRECT: i32 = 0xFFFF;
const ENE_MODE_OFF: i32 = 0;
const ENE_MODE_STATIC: i32 = 1;
const ENE_MODE_BREATHING: i32 = 2;
const ENE_MODE_FLASHING: i32 = 3;
const ENE_MODE_SPECTRUM_CYCLE: i32 = 4;
const ENE_MODE_RAINBOW: i32 = 5;

pub struct EneSmbusDramController {
    bus: LinuxI2cBus,
    addr: u8,
    led_count: usize,
    state: ControllerState,
}

impl EneSmbusDramController {
    fn ene_write(&mut self, reg: u16, val: u8) -> Result<()> {
        let swapped = reg.swap_bytes();
        self.bus.write_word_data(self.addr, 0x00, swapped)?;
        self.bus.write_byte_data(self.addr, 0x01, val)
    }

    fn probe(mut bus: LinuxI2cBus, addr: u8) -> Option<Self> {
        // Read 16-byte ENE device name at 0x1000..0x1010
        let mut name_bytes = [0u8; 16];
        for (i, slot) in name_bytes.iter_mut().enumerate() {
            let Ok(b) = ene_read_raw(&mut bus, addr, ENE_REG_DEVICE_NAME + i as u16) else {
                return None;
            };
            *slot = b;
        }
        let dev_str = String::from_utf8_lossy(&name_bytes);
        if !dev_str.starts_with("AUDA") && !dev_str.starts_with("DIMM") {
            return None;
        }

        let led_count = 5usize; // standard 5-LED ENE DRAM (e.g., G.Skill Trident Z)
        let leds: Vec<Led> = (0..led_count)
            .map(|i| Led {
                name: format!("DRAM LED {}", i + 1),
                value: i as u32,
            })
            .collect();

        let location = format!("I2C: {} (0x{:02X})", bus.info.dev_path.display(), addr);
        let state = ControllerState {
            name: format!("ENE DRAM (0x{:02X})", addr),
            vendor: "ENE".into(),
            description: format!("ENE SMBus DRAM ({})", dev_str.trim_matches('\0')),
            version: dev_str.trim_matches('\0').to_string(),
            serial: String::new(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes: build_ene_modes(),
            active_mode: 0,
            zones: vec![Zone {
                name: "DRAM".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: led_count as u32,
                leds_min: led_count as u32,
                leds_max: led_count as u32,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: vec![RgbColor::BLACK; led_count],
        };

        info!("Detected ENE SMBus DRAM at {}", state.location);
        Some(Self {
            bus,
            addr,
            led_count,
            state,
        })
    }
}

fn ene_read_raw(bus: &mut LinuxI2cBus, addr: u8, reg: u16) -> Result<u8> {
    bus.write_word_data(addr, 0x00, reg.swap_bytes())?;
    bus.read_byte_data(addr, 0x81)
}

impl RgbController for EneSmbusDramController {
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
            .unwrap_or(ENE_MODE_DIRECT);
        let base_reg = if mode_val == ENE_MODE_DIRECT {
            ENE_REG_COLORS_DIRECT
        } else {
            ENE_REG_COLORS_EFFECT
        };
        let colors = self.state.colors.clone();
        for (i, c) in colors.iter().take(self.led_count).enumerate() {
            let off = base_reg + (i as u16) * 3;
            // ENE DRAM byte order: R, B, G
            self.ene_write(off, c.r())?;
            self.ene_write(off + 1, c.b())?;
            self.ene_write(off + 2, c.g())?;
        }
        self.ene_write(ENE_REG_APPLY, 0x01)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == ENE_MODE_DIRECT {
            self.ene_write(ENE_REG_DIRECT_SELECT, 0x01)?;
        } else {
            self.ene_write(ENE_REG_DIRECT_SELECT, 0x00)?;
            self.ene_write(ENE_REG_MODE, mode.value as u8)?;
            if mode.flags.contains(ModeFlags::HAS_SPEED) {
                self.ene_write(ENE_REG_SPEED, mode.speed as u8)?;
            }
            self.ene_write(ENE_REG_DIRECTION, 0x00)?;
        }
        self.ene_write(ENE_REG_APPLY, 0x01)?;
        Ok(())
    }
}

fn build_ene_modes() -> Vec<Mode> {
    let mk = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
        name: name.into(),
        value,
        flags,
        speed_min: 4,
        speed_max: 0,
        speed: 2,
        color_mode: cm,
        ..Default::default()
    };
    vec![
        mk("Direct", ENE_MODE_DIRECT, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Off", ENE_MODE_OFF, ModeFlags::empty(), ModeColorMode::None),
        mk("Static", ENE_MODE_STATIC, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Breathing", ENE_MODE_BREATHING, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Flashing", ENE_MODE_FLASHING, ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Spectrum Cycle", ENE_MODE_SPECTRUM_CYCLE, ModeFlags::HAS_SPEED, ModeColorMode::None),
        mk("Rainbow", ENE_MODE_RAINBOW, ModeFlags::HAS_SPEED, ModeColorMode::None),
    ]
}

/// Probe AMD PIIX4 / Intel I801 SMBus adapters at addresses `0x70..=0x77` for ENE DRAM.
pub fn detect_ene_smbus_dram(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    for info in buses {
        let lower = info.name.to_ascii_lowercase();
        if !lower.contains("piix4") && !lower.contains("i801") && !lower.contains("smbus") {
            continue;
        }
        for addr in 0x70u8..=0x77 {
            let Ok(bus) = LinuxI2cBus::open(info.clone()) else {
                debug!("Cannot open {} (permissions?)", info.dev_path.display());
                break;
            };
            if let Some(ctrl) = EneSmbusDramController::probe(bus, addr) {
                found.push(Box::new(ctrl));
            }
        }
    }
    found
}
