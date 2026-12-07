use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{
    PciGpuEntry, detect_i2c_pci_entries, format_i2c_location, is_amd_gpu_i2c_bus,
};
use super::pci_ids::AMD_GPU_VEN;
use super::pci_tables::{SAPPHIRE_GPU_PCI_ENTRIES, SapphireVersion};

// ============================================================================
// Sapphire Nitro Glow V1 (addr 0x55)
// ============================================================================

const SAPPHIRE_V1_REG_MODE: u8 = 0x00;
const SAPPHIRE_V1_REG_BRIGHTNESS: u8 = 0x01;
const SAPPHIRE_V1_REG_RED: u8 = 0x03;
const SAPPHIRE_V1_REG_GREEN: u8 = 0x04;
const SAPPHIRE_V1_REG_BLUE: u8 = 0x05;

const SAPPHIRE_V1_MODE_SAPPHIRE_BLUE: i32 = 0x00;
const SAPPHIRE_V1_MODE_RAINBOW: i32 = 0x01;
const SAPPHIRE_V1_MODE_TEMPERATURE: i32 = 0x02;
const SAPPHIRE_V1_MODE_FAN_SPEED: i32 = 0x03;
const SAPPHIRE_V1_MODE_CUSTOM: i32 = 0x04;
const SAPPHIRE_V1_MODE_OFF: i32 = 0x05;

pub struct SapphireNitroGlowV1Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl SapphireNitroGlowV1Controller {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        bus.read_byte(addr).ok()?;
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mut modes = vec![
            Mode {
                name: "Sapphire Blue".into(),
                value: SAPPHIRE_V1_MODE_SAPPHIRE_BLUE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 2,
                brightness_max: 0,
                brightness: 0,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: SAPPHIRE_V1_MODE_RAINBOW,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 2,
                brightness_max: 0,
                brightness: 0,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "PCB Temperature".into(),
                value: SAPPHIRE_V1_MODE_TEMPERATURE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 2,
                brightness_max: 0,
                brightness: 0,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Fan Speed".into(),
                value: SAPPHIRE_V1_MODE_FAN_SPEED,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 2,
                brightness_max: 0,
                brightness: 0,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: SAPPHIRE_V1_MODE_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 2,
                brightness_max: 0,
                brightness: 0,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: SAPPHIRE_V1_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let reg_mode = bus.read_byte_data(addr, SAPPHIRE_V1_REG_MODE).unwrap_or(0) as i32;
        let reg_brt = bus
            .read_byte_data(addr, SAPPHIRE_V1_REG_BRIGHTNESS)
            .unwrap_or(0) as u32;
        let active_mode = modes.iter().position(|m| m.value == reg_mode).unwrap_or(0);
        modes[active_mode].brightness = reg_brt;

        let r = bus.read_byte_data(addr, SAPPHIRE_V1_REG_RED).unwrap_or(0);
        let g = bus.read_byte_data(addr, SAPPHIRE_V1_REG_GREEN).unwrap_or(0);
        let b = bus.read_byte_data(addr, SAPPHIRE_V1_REG_BLUE).unwrap_or(0);

        let state = ControllerState {
            name: name.to_string(),
            vendor: "Sapphire".into(),
            description: "Sapphire Nitro Glow V1 Device".into(),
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
            colors: vec![RgbColor::from_rgb(r, g, b)],
            ..Default::default()
        };

        Self { bus, addr, state }
    }
}

impl RgbController for SapphireNitroGlowV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.bus.write_byte_data(self.addr, SAPPHIRE_V1_REG_RED, c.r())?;
        self.bus.write_byte_data(self.addr, SAPPHIRE_V1_REG_GREEN, c.g())?;
        self.bus.write_byte_data(self.addr, SAPPHIRE_V1_REG_BLUE, c.b())?;
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mode_val = mode.value as u8;
        let brt_val = mode.brightness as u8;
        self.bus.write_byte_data(self.addr, SAPPHIRE_V1_REG_MODE, mode_val)?;
        self.bus
            .write_byte_data(self.addr, SAPPHIRE_V1_REG_BRIGHTNESS, brt_val)?;
        Ok(())
    }
}

// ============================================================================
// Sapphire Nitro Glow V3 (addr 0x28)
// ============================================================================

const SAPPHIRE_V3_REG_EXTERNAL_CONTROL: u8 = 0x0F;
const SAPPHIRE_V3_REG_MODE: u8 = 0x10;
const SAPPHIRE_V3_REG_RUNWAY_SPEED: u8 = 0x11;
const SAPPHIRE_V3_REG_COLOR_CYCLE_SPEED: u8 = 0x13;
const SAPPHIRE_V3_REG_RAINBOW_SPEED: u8 = 0x15;
const SAPPHIRE_V3_REG_SERIAL_SPEED: u8 = 0x16;
const SAPPHIRE_V3_REG_RED: u8 = 0x1A;
const SAPPHIRE_V3_REG_GREEN: u8 = 0x1B;
const SAPPHIRE_V3_REG_BLUE: u8 = 0x1C;
const SAPPHIRE_V3_REG_BRIGHTNESS: u8 = 0x3E;

const SAPPHIRE_V3_MODE_RAINBOW: i32 = 0x00;
const SAPPHIRE_V3_MODE_RUNWAY: i32 = 0x01;
const SAPPHIRE_V3_MODE_COLOR_CYCLE: i32 = 0x02;
const SAPPHIRE_V3_MODE_SERIAL: i32 = 0x03;
const SAPPHIRE_V3_MODE_STATIC: i32 = 0x06;
const SAPPHIRE_V3_MODE_OFF: i32 = 0x07;
const SAPPHIRE_V3_MODE_EXTERNAL_CONTROL: i32 = 0xFF;

pub struct SapphireNitroGlowV3Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl SapphireNitroGlowV3Controller {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        bus.read_byte(addr).ok()?;
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mut modes = vec![
            Mode {
                name: "Static".into(),
                value: SAPPHIRE_V3_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: SAPPHIRE_V3_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 10,
                speed_max: 250,
                speed: 10,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Runway".into(),
                value: SAPPHIRE_V3_MODE_RUNWAY,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 5,
                speed_max: 50,
                speed: 5,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: SAPPHIRE_V3_MODE_COLOR_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 30,
                speed_max: 1,
                speed: 30,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Serial".into(),
                value: SAPPHIRE_V3_MODE_SERIAL,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 255,
                speed_max: 5,
                speed: 255,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "External Control".into(),
                value: SAPPHIRE_V3_MODE_EXTERNAL_CONTROL,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: SAPPHIRE_V3_MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let ext_ctrl = bus
            .read_byte_data(addr, SAPPHIRE_V3_REG_EXTERNAL_CONTROL)
            .unwrap_or(0)
            != 0;
        let _brt = bus.read_byte_data(addr, SAPPHIRE_V3_REG_BRIGHTNESS).unwrap_or(0);

        let active_mode = if ext_ctrl {
            modes
                .iter()
                .position(|m| m.value == SAPPHIRE_V3_MODE_EXTERNAL_CONTROL)
                .unwrap_or(0)
        } else {
            let mode_val = bus.read_byte_data(addr, SAPPHIRE_V3_REG_MODE).unwrap_or(0) as i32;
            let idx = modes.iter().position(|m| m.value == mode_val).unwrap_or(0);
            match modes[idx].value {
                SAPPHIRE_V3_MODE_RAINBOW => {
                    modes[idx].speed = bus
                        .read_byte_data(addr, SAPPHIRE_V3_REG_RAINBOW_SPEED)
                        .unwrap_or(10) as u32;
                }
                SAPPHIRE_V3_MODE_RUNWAY => {
                    modes[idx].speed = bus
                        .read_byte_data(addr, SAPPHIRE_V3_REG_RUNWAY_SPEED)
                        .unwrap_or(5) as u32;
                }
                SAPPHIRE_V3_MODE_COLOR_CYCLE => {
                    modes[idx].speed = bus
                        .read_byte_data(addr, SAPPHIRE_V3_REG_COLOR_CYCLE_SPEED)
                        .unwrap_or(30) as u32;
                }
                SAPPHIRE_V3_MODE_SERIAL => {
                    modes[idx].speed = bus
                        .read_byte_data(addr, SAPPHIRE_V3_REG_SERIAL_SPEED)
                        .unwrap_or(255) as u32;
                }
                _ => {}
            }
            idx
        };

        let r = bus.read_byte_data(addr, SAPPHIRE_V3_REG_RED).unwrap_or(0);
        let g = bus.read_byte_data(addr, SAPPHIRE_V3_REG_GREEN).unwrap_or(0);
        let b = bus.read_byte_data(addr, SAPPHIRE_V3_REG_BLUE).unwrap_or(0);

        let state = ControllerState {
            name: name.to_string(),
            vendor: "Sapphire".into(),
            description: "Sapphire Nitro Glow V3 Device".into(),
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
            colors: vec![RgbColor::from_rgb(r, g, b)],
            ..Default::default()
        };

        Self { bus, addr, state }
    }

    fn set_color(&mut self, color: RgbColor) -> Result<()> {
        self.bus
            .write_byte_data(self.addr, SAPPHIRE_V3_REG_RED, color.r())?;
        self.bus
            .write_byte_data(self.addr, SAPPHIRE_V3_REG_GREEN, color.g())?;
        self.bus
            .write_byte_data(self.addr, SAPPHIRE_V3_REG_BLUE, color.b())?;
        Ok(())
    }
}

impl RgbController for SapphireNitroGlowV3Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.set_color(c)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == SAPPHIRE_V3_MODE_EXTERNAL_CONTROL {
            self.bus
                .write_byte_data(self.addr, SAPPHIRE_V3_REG_EXTERNAL_CONTROL, 0x01)?;
            return Ok(());
        }

        self.bus
            .write_byte_data(self.addr, SAPPHIRE_V3_REG_EXTERNAL_CONTROL, 0x00)?;

        match mode.value {
            SAPPHIRE_V3_MODE_RAINBOW => {
                self.bus.write_byte_data(
                    self.addr,
                    SAPPHIRE_V3_REG_RAINBOW_SPEED,
                    mode.speed as u8,
                )?;
                self.bus
                    .write_byte_data(self.addr, SAPPHIRE_V3_REG_MODE, SAPPHIRE_V3_MODE_RAINBOW as u8)?;
            }
            SAPPHIRE_V3_MODE_RUNWAY => {
                self.bus.write_byte_data(
                    self.addr,
                    SAPPHIRE_V3_REG_RUNWAY_SPEED,
                    mode.speed as u8,
                )?;
                self.bus
                    .write_byte_data(self.addr, SAPPHIRE_V3_REG_MODE, SAPPHIRE_V3_MODE_RUNWAY as u8)?;
            }
            SAPPHIRE_V3_MODE_COLOR_CYCLE => {
                self.bus.write_byte_data(
                    self.addr,
                    SAPPHIRE_V3_REG_COLOR_CYCLE_SPEED,
                    mode.speed as u8,
                )?;
                self.bus.write_byte_data(
                    self.addr,
                    SAPPHIRE_V3_REG_MODE,
                    SAPPHIRE_V3_MODE_COLOR_CYCLE as u8,
                )?;
            }
            SAPPHIRE_V3_MODE_SERIAL => {
                self.bus.write_byte_data(
                    self.addr,
                    SAPPHIRE_V3_REG_SERIAL_SPEED,
                    mode.speed as u8,
                )?;
                self.bus
                    .write_byte_data(self.addr, SAPPHIRE_V3_REG_MODE, SAPPHIRE_V3_MODE_SERIAL as u8)?;
            }
            SAPPHIRE_V3_MODE_OFF => {
                self.set_color(RgbColor::BLACK)?;
                self.bus
                    .write_byte_data(self.addr, SAPPHIRE_V3_REG_MODE, SAPPHIRE_V3_MODE_OFF as u8)?;
            }
            SAPPHIRE_V3_MODE_STATIC => {
                self.bus
                    .write_byte_data(self.addr, SAPPHIRE_V3_REG_MODE, SAPPHIRE_V3_MODE_STATIC as u8)?;
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn probe_sapphire_gpu_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry<SapphireVersion>,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    if bus_info.pci_vendor == AMD_GPU_VEN && !is_amd_gpu_i2c_bus(bus_info) {
        return Vec::new();
    }
    match entry.variant {
        SapphireVersion::V1 => SapphireNitroGlowV1Controller::probe(bus, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default(),
        SapphireVersion::V3 => SapphireNitroGlowV3Controller::probe(bus, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default(),
    }
}

pub fn detect_sapphire_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, SAPPHIRE_GPU_PCI_ENTRIES, probe_sapphire_gpu_entry)
}
