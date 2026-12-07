use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType, read_dmi_board_name,
};
use tracing::{debug, info};

use super::pci_helpers::{EVGA_SUB_VEN, is_mobo_smbus};

pub const EVGA_SMBUS_ADDRESS: u8 = 0x28;

const ACX30_REG_01: u8 = 0x01;
const ACX30_REG_PTYPE: u8 = 0x03;
const ACX30_REG_VER_LOW: u8 = 0x04;
const ACX30_REG_VER_HIGH: u8 = 0x05;
const ACX30_REG_RED: u8 = 0x09;
const ACX30_REG_GREEN: u8 = 0x0A;
const ACX30_REG_BLUE: u8 = 0x0B;
const ACX30_REG_MODE: u8 = 0x0C;
const ACX30_REG_CONTROL: u8 = 0x0E;
const ACX30_REG_SPEED: u8 = 0x19;
const ACX30_REG_21: u8 = 0x21;
const ACX30_REG_22: u8 = 0x22;

pub const ACX30_MODE_OFF: i32 = 0x00;
pub const ACX30_MODE_STATIC: i32 = 0x01;
pub const ACX30_MODE_SPECTRUM_CYCLE: i32 = 0x02;
pub const ACX30_MODE_BREATHING: i32 = 0x05;

pub fn test_evga_acx30_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    if bus.write_quick(addr, 0).is_err() {
        return false;
    }
    matches!(bus.read_byte_data(addr, ACX30_REG_01), Ok(v) if (v & 1) != 0)
}

pub struct EvgaAcx30SmbusController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl EvgaAcx30SmbusController {
    pub fn new(mut bus: Box<dyn I2cTransport>, addr: u8, board_name: &str) -> Self {
        let ver_hi = bus.read_byte_data(addr, ACX30_REG_VER_HIGH).unwrap_or(0) as u16;
        let ver_lo = bus.read_byte_data(addr, ACX30_REG_VER_LOW).unwrap_or(0) as u16;
        let ptype = bus.read_byte_data(addr, ACX30_REG_PTYPE).unwrap_or(0);
        let version = format!("0x{:X}, ptype 0x{:X}", (ver_hi << 8) | ver_lo, ptype);

        let raw_mode = bus.read_byte_data(addr, ACX30_REG_MODE).unwrap_or(0) as i32;
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);

        let modes = vec![
            Mode {
                name: "Off".into(),
                value: ACX30_MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: ACX30_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: ACX30_MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x00,
                speed_max: 0xFF,
                speed: 0x04,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: ACX30_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x00,
                speed_max: 0xFF,
                speed: 0x04,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let active_mode = modes.iter().position(|m| m.value == raw_mode).unwrap_or(0);

        let state = ControllerState {
            name: format!("EVGA {}", board_name),
            vendor: "EVGA".into(),
            description: "EVGA ACX 30 LED Device".into(),
            version,
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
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
        info!("Detected EVGA SMBus ACX30 at {}", state.location);
        Self { bus, addr, state }
    }

    fn unlock(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, ACX30_REG_CONTROL, 0xE5)?;
        self.bus.write_byte_data(self.addr, ACX30_REG_CONTROL, 0xE9)?;
        let _ = self.bus.read_byte_data(self.addr, ACX30_REG_CONTROL);
        Ok(())
    }

    fn lock(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, ACX30_REG_CONTROL, 0xE0)?;
        let _ = self.bus.read_byte_data(self.addr, ACX30_REG_CONTROL);
        Ok(())
    }
}

impl RgbController for EvgaAcx30SmbusController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.unlock()?;
        self.bus.write_byte_data(self.addr, ACX30_REG_RED, c.r())?;
        self.bus.write_byte_data(self.addr, ACX30_REG_GREEN, c.g())?;
        self.bus.write_byte_data(self.addr, ACX30_REG_BLUE, c.b())?;
        self.lock()?;
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        self.unlock()?;
        if mode.value == ACX30_MODE_OFF {
            self.bus.write_byte_data(self.addr, ACX30_REG_21, 0xE7)?;
            self.bus.write_byte_data(self.addr, ACX30_REG_22, 0xCE)?;
        } else {
            self.bus.write_byte_data(self.addr, ACX30_REG_21, 0xE5)?;
            self.bus.write_byte_data(self.addr, ACX30_REG_22, 0xE7)?;
        }
        self.bus
            .write_byte_data(self.addr, ACX30_REG_MODE, mode.value as u8)?;
        self.bus
            .write_byte_data(self.addr, ACX30_REG_SPEED, mode.speed as u8)?;
        self.lock()?;
        self.device_update_leds()
    }
}

pub fn detect_evga_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    board_name: &str,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_mobo_smbus(bus_info.pci_vendor, bus_info.pci_device)
        || bus_info.pci_subsystem_vendor != EVGA_SUB_VEN
    {
        return found;
    }
    if test_evga_acx30_controller(probe_bus, EVGA_SMBUS_ADDRESS)
        && let Some(ctrl_bus) = open_bus()
    {
        found.push(
            Box::new(EvgaAcx30SmbusController::new(ctrl_bus, EVGA_SMBUS_ADDRESS, board_name))
                as Box<dyn RgbController>,
        );
    }
    found
}

pub fn detect_evga_smbus(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let board = read_dmi_board_name();
    let mut found = Vec::new();
    for info in buses {
        if !is_mobo_smbus(info.pci_vendor, info.pci_device)
            || info.pci_subsystem_vendor != EVGA_SUB_VEN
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
        found.extend(detect_evga_on_bus(info, &mut probe_bus, &board, &mut open_bus));
    }
    found
}
