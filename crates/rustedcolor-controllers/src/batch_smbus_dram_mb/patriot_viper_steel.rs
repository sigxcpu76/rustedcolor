use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cTransport, Led, Mode, ModeColorMode, ModeFlags,
    RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info};

use super::spd::{JEDEC_PATRIOT_STEEL, SpdSlot};

pub const VIPER_STEEL_ADDR: u8 = 0x77;
const VIPER_STEEL_LED_BASE: u8 = 0x17;
const VIPER_STEEL_SIG: [u8; 8] = [0x50, 0x44, 0x41, 0x31, 0x00, 0x00, 0x00, 0x00];

pub fn test_patriot_viper_steel_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    bus.write_quick(addr, 0).is_ok()
}

pub struct PatriotViperSteelController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    slots_valid: u8,
    state: ControllerState,
}

impl PatriotViperSteelController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8, slots_valid: u8) -> Self {
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let modes = vec![Mode {
            name: "Direct".into(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];
        let zones = vec![Zone {
            name: "Patriot Viper Steel RGB".into(),
            zone_type: ZoneType::Linear,
            leds_min: 5,
            leds_max: 5,
            leds_count: 5,
            start_idx: 0,
            ..Default::default()
        }];
        let leds = (0..5)
            .map(|i| Led {
                name: format!("Patriot Viper Steel RGB LED {}", i + 1),
                value: i as u32,
            })
            .collect::<Vec<_>>();
        let colors = vec![RgbColor::default(); 5];

        let state = ControllerState {
            name: "Patriot Viper Steel RGB".into(),
            vendor: "Patriot".into(),
            description: "Patriot Viper Steel Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors,
        };

        Self {
            bus,
            addr,
            slots_valid,
            state,
        }
    }

    pub fn slots_valid(&self) -> u8 {
        self.slots_valid
    }

    fn viper_reg_write(&mut self, reg: u8, val0: u8, val1: u8, val2: u8) -> Result<()> {
        self.bus.write_byte_data(self.addr, reg, val0)?;
        self.bus.write_byte_data(self.addr, val2, val1)?;
        Ok(())
    }
}

impl RgbController for PatriotViperSteelController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for i in 0..self.state.colors.len() {
            let c = self.state.colors[i];
            self.viper_reg_write(VIPER_STEEL_LED_BASE + i as u8, c.r(), c.b(), c.g())?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        let c = self.state.colors[led];
        self.viper_reg_write(VIPER_STEEL_LED_BASE + led as u8, c.r(), c.b(), c.g())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_patriot_viper_steel_on_bus(
    mut bus: Box<dyn I2cTransport>,
    slots: &mut [SpdSlot],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let mut slots_valid: u8 = 0;

    for slot in slots.iter_mut() {
        if slot.jedec_id != JEDEC_PATRIOT_STEEL {
            continue;
        }
        let mut sig = [0u8; 8];
        for (i, byte) in sig.iter_mut().enumerate() {
            *byte = slot.manufacturer_data(bus.as_mut(), i as u16);
        }
        if sig == VIPER_STEEL_SIG && slot.index() < 8 {
            slots_valid |= 1 << slot.index();
        }
    }

    if slots_valid != 0 {
        debug!(
            "Patriot Viper Steel checking 0x{:02X} on {}",
            VIPER_STEEL_ADDR,
            bus.dev_path()
        );
        if test_patriot_viper_steel_controller(bus.as_mut(), VIPER_STEEL_ADDR) {
            info!(
                "Detected Patriot Viper Steel RGB (slots_valid=0x{:02X}) at {} (0x{:02X})",
                slots_valid,
                bus.dev_path(),
                VIPER_STEEL_ADDR
            );
            out.push(Box::new(PatriotViperSteelController::new(
                bus,
                VIPER_STEEL_ADDR,
                slots_valid,
            )));
        }
    }

    out
}
