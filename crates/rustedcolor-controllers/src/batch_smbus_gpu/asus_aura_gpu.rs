use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{PciGpuEntry, detect_i2c_pci_entries, format_i2c_location, is_amd_gpu_i2c_bus};
use super::pci_ids::AMD_GPU_VEN;
use super::pci_tables::ASUS_AURA_GPU_PCI_ENTRIES;

const AURA_GPU_MAGIC_VAL: u16 = 0x1589;
const AURA_GPU_APPLY_VAL: u8 = 0x01;

const AURA_GPU_REG_RED: u8 = 0x04;
const AURA_GPU_REG_GREEN: u8 = 0x05;
const AURA_GPU_REG_BLUE: u8 = 0x06;
const AURA_GPU_REG_MODE: u8 = 0x07;
const AURA_GPU_REG_APPLY: u8 = 0x0E;
const AURA_GPU_REG_MAGIC_HIGH: u8 = 0x20;
const AURA_GPU_REG_MAGIC_LOW: u8 = 0x21;

const AURA_GPU_MODE_OFF: i32 = 0;
const AURA_GPU_MODE_STATIC: i32 = 1;
const AURA_GPU_MODE_BREATHING: i32 = 2;
const AURA_GPU_MODE_FLASHING: i32 = 3;
const AURA_GPU_MODE_SPECTRUM_CYCLE: i32 = 4;
const AURA_GPU_MODE_DIRECT: i32 = 5;

pub struct AsusAuraGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    direct: bool,
    state: ControllerState,
}

impl AsusAuraGpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_info.pci_vendor == AMD_GPU_VEN && !is_amd_gpu_i2c_bus(bus_info) {
            return None;
        }
        let high = bus.read_byte_data(addr, AURA_GPU_REG_MAGIC_HIGH).ok()?;
        let low = bus.read_byte_data(addr, AURA_GPU_REG_MAGIC_LOW).ok()?;
        if ((high as u16) << 8) | (low as u16) != AURA_GPU_MAGIC_VAL {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let r = bus.read_byte_data(addr, AURA_GPU_REG_RED).unwrap_or(0);
        let g = bus.read_byte_data(addr, AURA_GPU_REG_GREEN).unwrap_or(0);
        let b = bus.read_byte_data(addr, AURA_GPU_REG_BLUE).unwrap_or(0);
        let dev_mode = bus
            .read_byte_data(addr, AURA_GPU_REG_MODE)
            .map(|m| m as i32)
            .unwrap_or(AURA_GPU_MODE_STATIC);

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: AURA_GPU_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: AURA_GPU_MODE_OFF,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: AURA_GPU_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: AURA_GPU_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: AURA_GPU_MODE_FLASHING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: AURA_GPU_MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let active_mode = modes
            .iter()
            .position(|m| m.value == dev_mode)
            .unwrap_or(0);

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "ASUS".into(),
            description: "ASUS Aura GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "GPU".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "GPU".into(),
                value: 0,
            }],
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        state.colors[0] = RgbColor::from_rgb(r, g, b);

        Self {
            bus,
            addr,
            direct: false,
            state,
        }
    }

    fn write_colors(&mut self, r: u8, g: u8, b: u8) -> Result<()> {
        self.bus.write_byte_data(self.addr, AURA_GPU_REG_RED, r)?;
        self.bus.write_byte_data(self.addr, AURA_GPU_REG_GREEN, g)?;
        self.bus.write_byte_data(self.addr, AURA_GPU_REG_BLUE, b)
    }
}

impl RgbController for AsusAuraGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if let Some(&c) = self.state.colors.first() {
            self.write_colors(c.r(), c.g(), c.b())?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        self.direct = false;
        let hw_mode = match mode.value {
            AURA_GPU_MODE_OFF => {
                self.write_colors(0, 0, 0)?;
                AURA_GPU_MODE_STATIC
            }
            AURA_GPU_MODE_DIRECT => {
                self.direct = true;
                AURA_GPU_MODE_STATIC
            }
            other => other,
        };
        self.bus
            .write_byte_data(self.addr, AURA_GPU_REG_MODE, hw_mode as u8)?;
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.bus
            .write_byte_data(self.addr, AURA_GPU_REG_APPLY, AURA_GPU_APPLY_VAL)
    }
}

pub fn probe_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    AsusAuraGpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_asus_aura_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, ASUS_AURA_GPU_PCI_ENTRIES, probe_entry)
}
