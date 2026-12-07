use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2C_SMBUS_WRITE, I2cBusInfo, I2cTransport, Led,
    Mode, ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{PciGpuEntry, bus_port_id, detect_i2c_pci_entries, format_i2c_location};
use super::pci_tables::{PALIT_GPU_PCI_ENTRIES, TwoVersion};

// ============================================================================
// Palit V1
// ============================================================================

const PALIT_V1_RED_REGISTER: u8 = 0x03;

pub fn test_palit_v1(bus: &mut dyn I2cTransport, bus_info: &I2cBusInfo, addr: u8) -> bool {
    if bus_port_id(bus_info) != Some(1) {
        return false;
    }
    const PALIT: [u8; 5] = [b'P', b'A', b'L', b'I', b'T'];
    let mut matched = true;
    for (i, &expected) in PALIT.iter().enumerate() {
        if bus.read_byte_data(addr, 0x07 + i as u8).ok() != Some(expected) {
            matched = false;
        }
    }
    if matched {
        return true;
    }
    if addr == 0x08 {
        return bus.write_quick(addr, I2C_SMBUS_WRITE).is_ok();
    }
    false
}

pub struct PalitGpuV1Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl PalitGpuV1Controller {
    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let r = bus.read_byte_data(addr, PALIT_V1_RED_REGISTER).unwrap_or(0);
        let g = bus
            .read_byte_data(addr, PALIT_V1_RED_REGISTER + 1)
            .unwrap_or(0);
        let b = bus
            .read_byte_data(addr, PALIT_V1_RED_REGISTER + 2)
            .unwrap_or(0);

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Palit".into(),
            description: "Palit GPU V1 Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 1,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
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

impl RgbController for PalitGpuV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if let Some(&c) = self.state.colors.first() {
            self.bus
                .write_byte_data(self.addr, PALIT_V1_RED_REGISTER, c.r())?;
            self.bus
                .write_byte_data(self.addr, PALIT_V1_RED_REGISTER + 1, c.g())?;
            self.bus
                .write_byte_data(self.addr, PALIT_V1_RED_REGISTER + 2, c.b())?;
            self.bus
                .write_byte_data(self.addr, PALIT_V1_RED_REGISTER + 3, 0xFF)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// ============================================================================
// Palit V2
// ============================================================================

const PALIT_V2_CONTROL_REGISTER: u8 = 0x60;
const PALIT_V2_BREATHE_SPEED_A: u8 = 0x62;
const PALIT_V2_BREATHE_SPEED_B: u8 = 0x63;
const PALIT_V2_BREATHE_SPEED_SEC_A: u8 = 0x64;
const PALIT_V2_BREATHE_SPEED_SEC_B: u8 = 0x65;
const PALIT_V2_RED_REGISTER: u8 = 0x6C;
const PALIT_V2_GREEN_REGISTER: u8 = 0x6D;
const PALIT_V2_BLUE_REGISTER: u8 = 0x6E;
const PALIT_V2_BRIGHTNESS_REGISTER: u8 = 0x6F;
const PALIT_V2_RED_SECONDARY: u8 = 0x70;
const PALIT_V2_GREEN_SECONDARY: u8 = 0x71;
const PALIT_V2_BLUE_SECONDARY: u8 = 0x72;
const PALIT_V2_MODE_REGISTER: u8 = 0xE0;
const PALIT_V2_DIRECTION_REGISTER: u8 = 0xE1;
const PALIT_V2_SPEED_REGISTER: u8 = 0xE2;
const PALIT_V2_RED_TERTIARY: u8 = 0xE4;
const PALIT_V2_GREEN_TERTIARY: u8 = 0xE5;
const PALIT_V2_BLUE_TERTIARY: u8 = 0xE6;

const PALIT_V2_HW_STATIC: u8 = 0x00;
const PALIT_V2_HW_CYCLE: u8 = 0x01;
const PALIT_V2_HW_STROBE: u8 = 0x02;

const PALIT_V2_STATIC_SOFTWARE: u8 = 0x01;
const PALIT_V2_STATIC_BREATHING: u8 = 0x22;

const PALIT_V2_ID_OFF: i32 = 0;
const PALIT_V2_ID_DIRECT: i32 = 1;
const PALIT_V2_ID_BREATHING: i32 = 2;
const PALIT_V2_ID_CYCLE: i32 = 3;
const PALIT_V2_ID_STROBE: i32 = 4;

pub fn test_palit_v2(bus: &mut dyn I2cTransport, bus_info: &I2cBusInfo, addr: u8) -> bool {
    if bus_port_id(bus_info) != Some(1) || addr != 0x49 {
        return false;
    }
    let Ok(data) = bus.read_byte_data(addr, 0x00) else {
        return false;
    };
    let Ok(mode_data) = bus.read_byte_data(addr, PALIT_V2_MODE_REGISTER) else {
        return false;
    };
    data == 0x00 && mode_data < 0x05
}

pub struct PalitGpuV2Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl PalitGpuV2Controller {
    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let r = bus.read_byte_data(addr, PALIT_V2_RED_REGISTER).unwrap_or(0);
        let g = bus
            .read_byte_data(addr, PALIT_V2_GREEN_REGISTER)
            .unwrap_or(0);
        let b = bus.read_byte_data(addr, PALIT_V2_BLUE_REGISTER).unwrap_or(0);

        let modes = vec![
            Mode {
                name: "Off".into(),
                value: PALIT_V2_ID_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: PALIT_V2_ID_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness: 255,
                brightness_min: 0,
                brightness_max: 100,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: PALIT_V2_ID_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                speed_max: 0x000A,
                speed_min: 0x1324,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: PALIT_V2_ID_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                speed: 3,
                speed_max: 0,
                speed_min: 100,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Strobe".into(),
                value: PALIT_V2_ID_STROBE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                speed_max: 0x00,
                speed_min: 0x0F,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Palit".into(),
            description: "Palit GPU V2 Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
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

    fn set_primary(&mut self, c: RgbColor) -> Result<()> {
        self.bus
            .write_byte_data(self.addr, PALIT_V2_RED_REGISTER, c.r())?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_GREEN_REGISTER, c.g())?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_BLUE_REGISTER, c.b())
    }

    fn set_secondary(&mut self, c: RgbColor) -> Result<()> {
        self.bus
            .write_byte_data(self.addr, PALIT_V2_RED_SECONDARY, c.r())?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_GREEN_SECONDARY, c.g())?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_BLUE_SECONDARY, c.b())
    }

    fn set_tertiary(&mut self, c: RgbColor) -> Result<()> {
        self.bus
            .write_byte_data(self.addr, PALIT_V2_RED_TERTIARY, c.r())?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_GREEN_TERTIARY, c.g())?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_BLUE_TERTIARY, c.b())
    }

    fn set_hw_mode(&mut self, mode: u8, speed: u8, control_mode: u8) -> Result<()> {
        self.bus
            .write_byte_data(self.addr, PALIT_V2_MODE_REGISTER, mode)?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_CONTROL_REGISTER, control_mode)?;
        self.bus
            .write_byte_data(self.addr, PALIT_V2_SPEED_REGISTER, speed)
    }
}

impl RgbController for PalitGpuV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if let Some(&c) = self.state.colors.first() {
            self.set_primary(c)?;
            self.set_hw_mode(PALIT_V2_HW_STATIC, 0x02, PALIT_V2_STATIC_SOFTWARE)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(m) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let c0 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        match m.value {
            PALIT_V2_ID_OFF => {
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_MODE_REGISTER, 0x00)?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_CONTROL_REGISTER, 0x00)?;
            }
            PALIT_V2_ID_DIRECT => {
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_MODE_REGISTER, 0x00)?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_CONTROL_REGISTER, 0x01)?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_RED_REGISTER, c0.r())?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_BLUE_REGISTER, c0.b())?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_GREEN_REGISTER, c0.g())?;
                self.bus.write_byte_data(
                    self.addr,
                    PALIT_V2_BRIGHTNESS_REGISTER,
                    m.brightness as u8,
                )?;
            }
            PALIT_V2_ID_BREATHING => {
                let lower = (m.speed & 0xFF) as u8;
                let upper = ((m.speed >> 8) & 0xFF) as u8;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_BREATHE_SPEED_A, lower)?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_BREATHE_SPEED_SEC_A, lower)?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_BREATHE_SPEED_B, upper)?;
                self.bus
                    .write_byte_data(self.addr, PALIT_V2_BREATHE_SPEED_SEC_B, upper)?;
                let p = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                let s = m.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
                self.set_primary(p)?;
                self.set_secondary(s)?;
                self.set_hw_mode(PALIT_V2_HW_STATIC, 0x02, PALIT_V2_STATIC_BREATHING)?;
            }
            PALIT_V2_ID_CYCLE => {
                self.set_hw_mode(
                    PALIT_V2_HW_CYCLE,
                    m.speed as u8,
                    PALIT_V2_STATIC_SOFTWARE,
                )?;
                self.bus.write_byte_data(
                    self.addr,
                    PALIT_V2_DIRECTION_REGISTER,
                    m.direction as u8,
                )?;
            }
            PALIT_V2_ID_STROBE => {
                let st = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
                self.set_tertiary(st)?;
                self.set_hw_mode(
                    PALIT_V2_HW_STROBE,
                    m.speed as u8,
                    PALIT_V2_STATIC_SOFTWARE,
                )?;
                self.bus.write_byte_data(
                    self.addr,
                    PALIT_V2_DIRECTION_REGISTER,
                    m.direction as u8,
                )?;
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn probe_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry<TwoVersion>,
    mut bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    match entry.variant {
        TwoVersion::V1 => {
            if !test_palit_v1(&mut *bus, bus_info, entry.i2c_addr) {
                return Vec::new();
            }
            vec![Box::new(PalitGpuV1Controller::from_transport(
                bus,
                entry.i2c_addr,
                entry.name,
            ))]
        }
        TwoVersion::V2 => {
            if !test_palit_v2(&mut *bus, bus_info, entry.i2c_addr) {
                return Vec::new();
            }
            vec![Box::new(PalitGpuV2Controller::from_transport(
                bus,
                entry.i2c_addr,
                entry.name,
            ))]
        }
    }
}

pub fn detect_palit_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, PALIT_GPU_PCI_ENTRIES, probe_entry)
}
