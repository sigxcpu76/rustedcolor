use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{PciGpuEntry, detect_i2c_pci_entries, format_i2c_location};
use super::pci_tables::{GALAX_GPU_PCI_ENTRIES, TwoVersion};

// V1 constants
const GALAX_V1_REG_RED: u8 = 0x02;
const GALAX_V1_REG_GREEN: u8 = 0x03;
const GALAX_V1_REG_BLUE: u8 = 0x04;
const GALAX_V1_REG_MODE1: u8 = 0x05;
const GALAX_V1_REG_MODE2: u8 = 0x06;

const GALAX_V1_STATIC: (u8, u8) = (0x00, 0x01);
const GALAX_V1_BREATHING: (u8, u8) = (0x04, 0x00);
const GALAX_V1_RAINBOW: (u8, u8) = (0x84, 0x02);
const GALAX_V1_CYCLE_BREATHING: (u8, u8) = (0x84, 0x40);

// V2 constants
const GALAX_V2_REG_RED: u8 = 0x02;
const GALAX_V2_REG_GREEN: u8 = 0x03;
const GALAX_V2_REG_BLUE: u8 = 0x04;
const GALAX_V2_REG_SPEED_A: u8 = 0x21;
const GALAX_V2_REG_SPEED_B: u8 = 0x22;
const GALAX_V2_REG_SYNC: u8 = 0x27;
const GALAX_V2_REG_BRIGHTNESS: u8 = 0x2D;
const GALAX_V2_REG_MODE: u8 = 0x30;
const GALAX_V2_REG_SAVE: u8 = 0x40;

const GALAX_V2_MODE_STATIC: u8 = 0x01;
const GALAX_V2_MODE_BREATHING: u8 = 0x02;
const GALAX_V2_MODE_RAINBOW: u8 = 0x16;
const GALAX_V2_MODE_OFF: u8 = 0x19;
const GALAX_V2_SYNC_OFF: u8 = 0x00;
const GALAX_V2_SYNC_ON: u8 = 0x01;
const GALAX_V2_SAVE_VALUE: u8 = 0x5A;

pub fn test_galax_gpu(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    match addr {
        0x32 => {
            let Ok(r0) = bus.read_byte_data(addr, 0x00) else {
                return false;
            };
            if r0 != 0x27 && r0 != 0x26 {
                return false;
            }
            let Ok(r1) = bus.read_byte_data(addr, 0x01) else {
                return false;
            };
            r1 == 0x10 || r1 == 0x20
        }
        0x23 => matches!(bus.read_byte_data(addr, 0x00), Ok(0x27 | 0x30)),
        0x51 => matches!(bus.read_byte_data(addr, 0x00), Ok(0x80)),
        0x50 => {
            matches!(bus.read_byte_data(addr, 0x00), Ok(0x01))
                && matches!(bus.read_byte_data(addr, 0x01), Ok(0x08))
        }
        _ => false,
    }
}

pub struct GalaxGpuV1Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl GalaxGpuV1Controller {
    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let r = bus.read_byte_data(addr, GALAX_V1_REG_RED).unwrap_or(0);
        let g = bus.read_byte_data(addr, GALAX_V1_REG_GREEN).unwrap_or(0);
        let b = bus.read_byte_data(addr, GALAX_V1_REG_BLUE).unwrap_or(0);
        let m1 = bus.read_byte_data(addr, GALAX_V1_REG_MODE1).unwrap_or(0);
        let m2 = bus.read_byte_data(addr, GALAX_V1_REG_MODE2).unwrap_or(0);

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 1,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 2,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 3,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Cycle Breathing".into(),
                value: 4,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let active_mode = match (m1, m2) {
            x if x == GALAX_V1_STATIC => 0,
            x if x == GALAX_V1_BREATHING => 1,
            x if x == GALAX_V1_RAINBOW => 2,
            x if x == GALAX_V1_CYCLE_BREATHING => 3,
            _ => 0,
        };

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "GALAX".into(),
            description: "GALAX / KFA2 RTX GPU".into(),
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

        Self { bus, addr, state }
    }
}

impl RgbController for GalaxGpuV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if let Some(&c) = self.state.colors.first() {
            self.bus.write_byte_data(self.addr, GALAX_V1_REG_RED, c.r())?;
            self.bus
                .write_byte_data(self.addr, GALAX_V1_REG_GREEN, c.g())?;
            self.bus
                .write_byte_data(self.addr, GALAX_V1_REG_BLUE, c.b())?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(m) = self.state.modes.get(self.state.active_mode) else {
            return Ok(());
        };
        let (v1, v2) = match m.value {
            1 => GALAX_V1_STATIC,
            2 => GALAX_V1_BREATHING,
            3 => GALAX_V1_RAINBOW,
            4 => GALAX_V1_CYCLE_BREATHING,
            _ => return Ok(()),
        };
        self.bus
            .write_byte_data(self.addr, GALAX_V1_REG_MODE1, v1)?;
        self.bus.write_byte_data(self.addr, GALAX_V1_REG_MODE2, v2)
    }
}

pub struct GalaxGpuV2Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl GalaxGpuV2Controller {
    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let r = bus.read_byte_data(addr, GALAX_V2_REG_RED).unwrap_or(0);
        let g = bus.read_byte_data(addr, GALAX_V2_REG_GREEN).unwrap_or(0);
        let b = bus.read_byte_data(addr, GALAX_V2_REG_BLUE).unwrap_or(0);
        let modereg = bus.read_byte_data(addr, GALAX_V2_REG_MODE).unwrap_or(0);
        let syncreg = bus.read_byte_data(addr, GALAX_V2_REG_SYNC).unwrap_or(0);
        let brightness = bus
            .read_byte_data(addr, GALAX_V2_REG_BRIGHTNESS)
            .unwrap_or(1);
        let speed = bus.read_byte_data(addr, GALAX_V2_REG_SPEED_A).unwrap_or(0);

        let mut modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0,
                brightness_min: 0x01,
                brightness_max: 0x03,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 1,
                brightness_min: 0x01,
                brightness_max: 0x03,
                speed_min: 0x00,
                speed_max: 0x09,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 2,
                brightness_min: 0x01,
                brightness_max: 0x03,
                speed_min: 0x00,
                speed_max: 0x09,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "External Sync".into(),
                value: 3,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: 4,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let active_mode = if syncreg == GALAX_V2_SYNC_ON {
            3
        } else {
            match modereg {
                GALAX_V2_MODE_BREATHING => 1,
                GALAX_V2_MODE_RAINBOW => 2,
                GALAX_V2_MODE_OFF => 4,
                _ => 0,
            }
        };
        modes[active_mode].brightness = brightness as u32;
        modes[active_mode].speed = speed as u32;

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "GALAX".into(),
            description: "GALAX RTX 40+ GPU".into(),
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

        Self { bus, addr, state }
    }
}

impl RgbController for GalaxGpuV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if let Some(&c) = self.state.colors.first() {
            self.bus.write_byte_data(self.addr, GALAX_V2_REG_RED, c.r())?;
            self.bus
                .write_byte_data(self.addr, GALAX_V2_REG_GREEN, c.g())?;
            self.bus
                .write_byte_data(self.addr, GALAX_V2_REG_BLUE, c.b())?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(m) = self.state.modes.get(self.state.active_mode) else {
            return Ok(());
        };
        let mut mode_val = GALAX_V2_MODE_STATIC;
        let mut sync_val = GALAX_V2_SYNC_OFF;
        match m.value {
            1 => mode_val = GALAX_V2_MODE_BREATHING,
            2 => mode_val = GALAX_V2_MODE_RAINBOW,
            3 => sync_val = GALAX_V2_SYNC_ON,
            4 => mode_val = GALAX_V2_MODE_OFF,
            _ => {}
        }
        let speed = m.speed as u8;
        let brightness = m.brightness as u8;
        self.bus
            .write_byte_data(self.addr, GALAX_V2_REG_SYNC, sync_val)?;
        self.bus
            .write_byte_data(self.addr, GALAX_V2_REG_MODE, mode_val)?;
        self.bus
            .write_byte_data(self.addr, GALAX_V2_REG_SPEED_A, speed)?;
        self.bus
            .write_byte_data(self.addr, GALAX_V2_REG_SPEED_B, speed)?;
        self.bus
            .write_byte_data(self.addr, GALAX_V2_REG_BRIGHTNESS, brightness)
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.device_update_mode()?;
        self.bus
            .write_byte_data(self.addr, GALAX_V2_REG_SAVE, GALAX_V2_SAVE_VALUE)
    }
}

pub fn probe_entry(
    _bus_info: &I2cBusInfo,
    entry: &PciGpuEntry<TwoVersion>,
    mut bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    if !test_galax_gpu(&mut *bus, entry.i2c_addr) {
        return Vec::new();
    }
    match entry.variant {
        TwoVersion::V1 => {
            vec![Box::new(GalaxGpuV1Controller::from_transport(
                bus,
                entry.i2c_addr,
                entry.name,
            ))]
        }
        TwoVersion::V2 => {
            vec![Box::new(GalaxGpuV2Controller::from_transport(
                bus,
                entry.i2c_addr,
                entry.name,
            ))]
        }
    }
}

pub fn detect_galax_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, GALAX_GPU_PCI_ENTRIES, probe_entry)
}
