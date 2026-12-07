use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info};

use super::pci_helpers::{GIGABYTE_SUB_VEN, is_mobo_smbus};

pub const RGB_FUSION_SMBUS_ADDR: u8 = 0x28;

const BANK_0_CH0_MODE: u8 = 0x03;
const BANK_0_CH0_TIMER0_MSB: u8 = 0x06;
const BANK_0_CH0_TIMER0_LSB: u8 = 0x07;
const BANK_0_CH0_TIMER1_MSB: u8 = 0x08;
const BANK_0_CH0_TIMER1_LSB: u8 = 0x09;
const BANK_0_CH1_MODE: u8 = 0x13;
const BANK_0_CH1_TIMER0_MSB: u8 = 0x16;
const BANK_0_CH1_TIMER0_LSB: u8 = 0x17;
const BANK_0_CH1_TIMER1_MSB: u8 = 0x18;
const BANK_0_CH1_TIMER1_LSB: u8 = 0x19;
const BANK_1_CH0_R: u8 = 0x00;
const BANK_1_CH0_G: u8 = 0x01;
const BANK_1_CH0_B: u8 = 0x02;
const BANK_1_CH1_R: u8 = 0x08;
const BANK_1_CH1_G: u8 = 0x09;
const BANK_1_CH1_B: u8 = 0x0A;
const BANK_SWITCH_REG: u8 = 0xF0;

const WRITE_MODE_OFST: u8 = 0x10;
const SPEED_TABLE: [[u16; 3]; 2] = [[0x01E0, 0x00F0, 0x0078], [0x4000, 0x2000, 0x1000]];

pub const RGB_FUSION_MODE_STATIC: i32 = 0x00;
pub const RGB_FUSION_MODE_BREATHING: i32 = 0x01;
pub const RGB_FUSION_MODE_FLASHING: i32 = 0x02;

pub fn test_gigabyte_fusion_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    if bus.write_quick(addr, 0).is_err() {
        return false;
    }
    bus.read_byte_data(addr, 0xF2).ok() == Some(0xC4)
}

pub struct GigabyteFusionController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl GigabyteFusionController {
    pub fn new(mut bus: Box<dyn I2cTransport>, addr: u8) -> Self {
        let _ = bus.write_byte_data(addr, BANK_SWITCH_REG, 0);
        let _ = bus.write_byte_data(addr, 0x02, 0x09);
        let raw_mode = bus.read_byte_data(addr, BANK_0_CH0_MODE).unwrap_or(0) as i32;

        let zone_names = ["Motherboard", "RGB Header"];
        let zones = zone_names
            .iter()
            .enumerate()
            .map(|(i, &n)| Zone {
                name: n.into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            })
            .collect();
        let leds = zone_names
            .iter()
            .enumerate()
            .map(|(i, &n)| Led {
                name: n.into(),
                value: i as u32,
            })
            .collect();

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: RGB_FUSION_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: RGB_FUSION_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 2,
                speed: 1,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: RGB_FUSION_MODE_FLASHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 2,
                speed: 1,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let active_mode = modes.iter().position(|m| m.value == raw_mode).unwrap_or(0);
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let state = ControllerState {
            name: "Gigabyte Motherboard".into(),
            vendor: "Gigabyte".into(),
            description: "RGB Fusion 1.0".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; 2],
        };
        info!("Detected Gigabyte RGB Fusion at {}", state.location);
        Self { bus, addr, state }
    }

    fn switch_bank(&mut self, bank: u8) -> Result<()> {
        self.bus.write_byte_data(self.addr, BANK_SWITCH_REG, bank)
    }

    fn set_led_color(&mut self, led: usize, c: RgbColor) -> Result<()> {
        match led {
            0 => {
                self.switch_bank(1)?;
                self.bus.write_byte_data(self.addr, BANK_1_CH0_R, c.r())?;
                self.bus.write_byte_data(self.addr, BANK_1_CH0_G, c.g())?;
                self.bus.write_byte_data(self.addr, BANK_1_CH0_B, c.b())?;
                self.bus.write_byte_data(self.addr, 0x03, 0x01)?;
                self.switch_bank(0)?;
                let mode = self.bus.read_byte_data(self.addr, BANK_0_CH0_MODE).unwrap_or(0);
                self.bus
                    .write_byte_data(self.addr, BANK_0_CH0_MODE, mode.wrapping_add(WRITE_MODE_OFST))?;
            }
            1 => {
                self.switch_bank(1)?;
                self.bus.write_byte_data(self.addr, BANK_1_CH1_R, c.r())?;
                self.bus.write_byte_data(self.addr, BANK_1_CH1_G, c.g())?;
                self.bus.write_byte_data(self.addr, BANK_1_CH1_B, c.b())?;
                self.bus.write_byte_data(self.addr, 0x0B, 0x01)?;
                self.switch_bank(0)?;
                let mode = self.bus.read_byte_data(self.addr, BANK_0_CH1_MODE).unwrap_or(0);
                self.bus
                    .write_byte_data(self.addr, BANK_0_CH1_MODE, mode.wrapping_add(WRITE_MODE_OFST))?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl RgbController for GigabyteFusionController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for led in 0..self.state.colors.len() {
            let c = self.state.colors[led];
            self.set_led_color(led, c)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if let Some(&c) = self.state.colors.get(zone_idx) {
            self.set_led_color(zone_idx, c)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.device_update_zone_leds(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let m = mode.value as u8;
        let spd_idx = (mode.speed as usize).min(2);
        let t0 = SPEED_TABLE[0][spd_idx];
        let t1 = SPEED_TABLE[1][spd_idx];

        self.switch_bank(0)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH0_MODE, m + WRITE_MODE_OFST)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH0_TIMER0_MSB, (t0 >> 8) as u8)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH0_TIMER0_LSB, (t0 & 0xFF) as u8)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH0_TIMER1_MSB, (t1 >> 8) as u8)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH0_TIMER1_LSB, (t1 & 0xFF) as u8)?;

        self.bus
            .write_byte_data(self.addr, BANK_0_CH1_MODE, m + WRITE_MODE_OFST)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH1_TIMER0_MSB, (t0 >> 8) as u8)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH1_TIMER0_LSB, (t0 & 0xFF) as u8)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH1_TIMER1_MSB, (t1 >> 8) as u8)?;
        self.bus
            .write_byte_data(self.addr, BANK_0_CH1_TIMER1_LSB, (t1 & 0xFF) as u8)?;
        Ok(())
    }
}

pub fn detect_gigabyte_fusion_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_mobo_smbus(bus_info.pci_vendor, bus_info.pci_device)
        || bus_info.pci_subsystem_vendor != GIGABYTE_SUB_VEN
    {
        return found;
    }
    if test_gigabyte_fusion_controller(probe_bus, RGB_FUSION_SMBUS_ADDR)
        && let Some(ctrl_bus) = open_bus()
    {
        found.push(
            Box::new(GigabyteFusionController::new(ctrl_bus, RGB_FUSION_SMBUS_ADDR))
                as Box<dyn RgbController>,
        );
    }
    found
}

pub fn detect_gigabyte_fusion(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for info in buses {
        if !is_mobo_smbus(info.pci_vendor, info.pci_device)
            || info.pci_subsystem_vendor != GIGABYTE_SUB_VEN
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
        found.extend(detect_gigabyte_fusion_on_bus(
            info,
            &mut probe_bus,
            &mut open_bus,
        ));
    }
    found
}
