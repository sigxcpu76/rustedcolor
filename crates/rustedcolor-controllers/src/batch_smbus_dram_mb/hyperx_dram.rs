use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cTransport, Led, Mode, ModeColorMode, ModeFlags,
    RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info};

use super::spd::SpdSlot;

pub const HYPERX_ADDR: u8 = 0x27;

const HYPERX_REG_SLOT0_LED0_RED: u8 = 0x11;
const HYPERX_REG_SLOT1_LED0_RED: u8 = 0x41;
const HYPERX_REG_SLOT2_LED0_RED: u8 = 0x71;
const HYPERX_REG_SLOT3_LED0_RED: u8 = 0xA1;

const HYPERX_REG_TIMER_MSB: u8 = 0xD1;
const HYPERX_REG_TIMER_LSB: u8 = 0xD2;
const HYPERX_REG_ON_TIME_MSB: u8 = 0xD3;
const HYPERX_REG_ON_TIME_LSB: u8 = 0xD4;
const HYPERX_REG_CHANGE_TIME_MSB: u8 = 0xD5;
const HYPERX_REG_CHANGE_TIME_LSB: u8 = 0xD6;
const HYPERX_REG_FADE_IN_TIME_MSB: u8 = 0xD7;
const HYPERX_REG_FADE_IN_TIME_LSB: u8 = 0xD8;
const HYPERX_REG_FADE_OUT_TIME_MSB: u8 = 0xD9;
const HYPERX_REG_FADE_OUT_TIME_LSB: u8 = 0xDA;
const HYPERX_REG_OFF_TIME_MSB: u8 = 0xDB;
const HYPERX_REG_OFF_TIME_LSB: u8 = 0xDC;
const HYPERX_REG_EFFECT_BRIGHTNESS: u8 = 0xDD;
const HYPERX_REG_APPLY: u8 = 0xE1;
const HYPERX_REG_MODE_RANDOM: u8 = 0xE3;
const HYPERX_REG_MODE_CUSTOM: u8 = 0xE4;
const HYPERX_REG_MODE_INDEPENDENT: u8 = 0xE5;
const HYPERX_REG_DELAY_TIME_MSB: u8 = 0xEA;
const HYPERX_REG_DELAY_TIME_LSB: u8 = 0xEB;
const HYPERX_REG_EFFECT_RED: u8 = 0xEC;
const HYPERX_REG_EFFECT_GREEN: u8 = 0xED;
const HYPERX_REG_EFFECT_BLUE: u8 = 0xEE;

const HYPERX_MODE1_CYCLE: u8 = 0x04;
const HYPERX_MODE1_RAINBOW: u8 = 0x05;

const HYPERX_MODE2_BOUNCE: u8 = 0x02;
const HYPERX_MODE2_BREATHING: u8 = 0x03;
const HYPERX_MODE2_BLINK: u8 = 0x06;
const HYPERX_MODE2_HEARTBEAT: u8 = 0x07;
const HYPERX_MODE2_COMET: u8 = 0x08;
const HYPERX_MODE2_STATIC: u8 = 0x09;

const HYPERX_MODE3_DIRECT: u8 = 0x21;

pub const HYPERX_MODE_DIRECT: i32 = 0;
pub const HYPERX_MODE_STATIC: i32 = 1;
pub const HYPERX_MODE_RAINBOW: i32 = 2;
pub const HYPERX_MODE_COMET: i32 = 3;
pub const HYPERX_MODE_HEARTBEAT: i32 = 4;
pub const HYPERX_MODE_CYCLE: i32 = 5;
pub const HYPERX_MODE_BREATHING: i32 = 6;
pub const HYPERX_MODE_BOUNCE: i32 = 7;
pub const HYPERX_MODE_BLINK: i32 = 8;

const HYPERX_SPEED_DEFAULT_SLOW: u32 = 0x07D0;
const HYPERX_SPEED_DEFAULT_FAST: u32 = 0x0064;
const HYPERX_SPEED_CYCLE_SLOW: u32 = 0x05DC;
const HYPERX_SPEED_CYCLE_FAST: u32 = 0x00FA;
const HYPERX_SPEED_BLINK_FAST: u32 = 0x01F4;

const SLOT_BASE: [u8; 4] = [
    HYPERX_REG_SLOT0_LED0_RED,
    HYPERX_REG_SLOT1_LED0_RED,
    HYPERX_REG_SLOT2_LED0_RED,
    HYPERX_REG_SLOT3_LED0_RED,
];

const SLOT_MAP: [u8; 4] = [0, 2, 1, 3];

pub fn test_hyperx_dram_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    bus.read_byte(addr).is_ok()
}

pub struct HyperXDramController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    active_slots: Vec<u8>,
    state: ControllerState,
}

impl HyperXDramController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8, slots_valid: u8) -> Self {
        let name = if (slots_valid & 0xF0) != 0 && (slots_valid & 0x0F) == 0 {
            "HyperX Fury RGB"
        } else if (slots_valid & 0x0F) != 0 && (slots_valid & 0xF0) == 0 {
            "HyperX Predator RGB"
        } else {
            "HyperX DRAM"
        }
        .to_string();

        let mut active_slots = Vec::new();
        for &slot in &SLOT_MAP {
            if (slots_valid & (0x01 << slot)) != 0 || (slots_valid & (0x10 << slot)) != 0 {
                active_slots.push(slot);
            }
        }

        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let mk_speed = |name: &str, value: i32, min: u32, max: u32, random_or_spec: bool| Mode {
            name: name.into(),
            value,
            flags: if random_or_spec {
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
            } else {
                ModeFlags::HAS_SPEED
            },
            speed_min: min,
            speed_max: max,
            speed: min,
            colors_min: if random_or_spec { 1 } else { 0 },
            colors_max: if random_or_spec { 1 } else { 0 },
            color_mode: if random_or_spec {
                ModeColorMode::ModeSpecific
            } else {
                ModeColorMode::None
            },
            colors: if random_or_spec {
                vec![RgbColor::default()]
            } else {
                Vec::new()
            },
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: HYPERX_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: HYPERX_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::default()],
                ..Default::default()
            },
            mk_speed(
                "Rainbow",
                HYPERX_MODE_RAINBOW,
                HYPERX_SPEED_DEFAULT_SLOW,
                HYPERX_SPEED_DEFAULT_FAST,
                false,
            ),
            mk_speed(
                "Comet",
                HYPERX_MODE_COMET,
                HYPERX_SPEED_DEFAULT_SLOW,
                HYPERX_SPEED_DEFAULT_FAST,
                true,
            ),
            mk_speed(
                "Heartbeat",
                HYPERX_MODE_HEARTBEAT,
                HYPERX_SPEED_DEFAULT_SLOW,
                HYPERX_SPEED_BLINK_FAST,
                true,
            ),
            mk_speed(
                "Spectrum Cycle",
                HYPERX_MODE_CYCLE,
                HYPERX_SPEED_CYCLE_SLOW,
                HYPERX_SPEED_CYCLE_FAST,
                false,
            ),
            mk_speed(
                "Breathing",
                HYPERX_MODE_BREATHING,
                HYPERX_SPEED_DEFAULT_SLOW,
                HYPERX_SPEED_DEFAULT_FAST,
                true,
            ),
            mk_speed(
                "Bounce",
                HYPERX_MODE_BOUNCE,
                HYPERX_SPEED_DEFAULT_SLOW,
                HYPERX_SPEED_DEFAULT_FAST,
                true,
            ),
            mk_speed(
                "Blink",
                HYPERX_MODE_BLINK,
                HYPERX_SPEED_DEFAULT_SLOW,
                HYPERX_SPEED_BLINK_FAST,
                true,
            ),
        ];

        let mut zones = Vec::with_capacity(active_slots.len());
        let mut leds = Vec::with_capacity(active_slots.len() * 5);
        for z in 0..active_slots.len() {
            zones.push(Zone {
                name: format!("HyperX Slot {}", z + 1),
                zone_type: ZoneType::Linear,
                leds_min: 5,
                leds_max: 5,
                leds_count: 5,
                start_idx: z * 5,
                ..Default::default()
            });
            for l in 0..5 {
                leds.push(Led {
                    name: format!("HyperX Slot {}, LED {}", z + 1, l + 1),
                    value: (z * 5 + l) as u32,
                });
            }
        }
        let colors = vec![RgbColor::default(); leds.len()];

        let state = ControllerState {
            name,
            vendor: "HyperX".into(),
            description: "HyperX DRAM Device".into(),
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
            active_slots,
            state,
        }
    }

    fn send_apply(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, HYPERX_REG_APPLY, 0x02)?;
        self.bus.write_byte_data(self.addr, HYPERX_REG_APPLY, 0x03)?;
        Ok(())
    }

    fn set_effect_color(&mut self, color: RgbColor) -> Result<()> {
        self.bus.write_byte_data(self.addr, HYPERX_REG_APPLY, 0x01)?;
        self.bus
            .write_byte_data(self.addr, HYPERX_REG_EFFECT_RED, color.r())?;
        self.bus
            .write_byte_data(self.addr, HYPERX_REG_EFFECT_GREEN, color.g())?;
        self.bus
            .write_byte_data(self.addr, HYPERX_REG_EFFECT_BLUE, color.b())?;
        self.bus
            .write_byte_data(self.addr, HYPERX_REG_EFFECT_BRIGHTNESS, 0x64)?;
        self.send_apply()
    }

    fn set_slot_led(&mut self, slot: u8, led: usize, color: RgbColor) -> Result<()> {
        let base = SLOT_BASE[slot as usize];
        let off = (3 * led) as u8;
        self.bus.write_byte_data(self.addr, HYPERX_REG_APPLY, 0x01)?;
        self.bus.write_byte_data(self.addr, base + off, color.r())?;
        self.bus
            .write_byte_data(self.addr, base + 1 + off, color.g())?;
        self.bus
            .write_byte_data(self.addr, base + 2 + off, color.b())?;
        self.bus
            .write_byte_data(self.addr, base + 0x10 + off, 0x64)?;
        Ok(())
    }

    fn set_hardware_mode(&mut self, new_mode: i32, random: bool, speed: u16) -> Result<()> {
        self.bus.write_byte_data(self.addr, HYPERX_REG_APPLY, 0x01)?;
        let mode_reg = if random {
            HYPERX_REG_MODE_RANDOM
        } else {
            HYPERX_REG_MODE_CUSTOM
        };

        match new_mode {
            HYPERX_MODE_DIRECT => {
                self.bus.write_byte_data(
                    self.addr,
                    HYPERX_REG_MODE_INDEPENDENT,
                    HYPERX_MODE3_DIRECT,
                )?;
            }
            HYPERX_MODE_STATIC => {
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_MODE_CUSTOM, HYPERX_MODE2_STATIC)?;
            }
            HYPERX_MODE_RAINBOW => {
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_MODE_RANDOM, HYPERX_MODE1_RAINBOW)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_TIMER_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_TIMER_LSB, speed as u8)?;
            }
            HYPERX_MODE_COMET => {
                self.bus
                    .write_byte_data(self.addr, mode_reg, HYPERX_MODE2_COMET)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_TIMER_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_TIMER_LSB, speed as u8)?;
            }
            HYPERX_MODE_HEARTBEAT => {
                self.bus
                    .write_byte_data(self.addr, mode_reg, HYPERX_MODE2_HEARTBEAT)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_OFF_TIME_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_OFF_TIME_LSB, speed as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_ON_TIME_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_ON_TIME_LSB, speed as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_DELAY_TIME_MSB, 0x03)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_DELAY_TIME_LSB, 0xE8)?;
            }
            HYPERX_MODE_CYCLE => {
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_MODE_RANDOM, HYPERX_MODE1_CYCLE)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_ON_TIME_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_ON_TIME_LSB, speed as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_CHANGE_TIME_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_CHANGE_TIME_LSB, speed as u8)?;
            }
            HYPERX_MODE_BREATHING => {
                self.bus
                    .write_byte_data(self.addr, mode_reg, HYPERX_MODE2_BREATHING)?;
                self.bus.write_byte_data(
                    self.addr,
                    HYPERX_REG_FADE_IN_TIME_MSB,
                    (speed >> 8) as u8,
                )?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_FADE_IN_TIME_LSB, speed as u8)?;
                self.bus.write_byte_data(
                    self.addr,
                    HYPERX_REG_FADE_OUT_TIME_MSB,
                    (speed >> 8) as u8,
                )?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_FADE_OUT_TIME_LSB, speed as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_OFF_TIME_MSB, 0x00)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_OFF_TIME_LSB, 0x00)?;
            }
            HYPERX_MODE_BOUNCE => {
                self.bus
                    .write_byte_data(self.addr, mode_reg, HYPERX_MODE2_BOUNCE)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_TIMER_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_TIMER_LSB, speed as u8)?;
            }
            HYPERX_MODE_BLINK => {
                self.bus
                    .write_byte_data(self.addr, mode_reg, HYPERX_MODE2_BLINK)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_OFF_TIME_MSB, (speed >> 8) as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_OFF_TIME_LSB, speed as u8)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_ON_TIME_MSB, 0x07)?;
                self.bus
                    .write_byte_data(self.addr, HYPERX_REG_ON_TIME_LSB, 0xD4)?;
            }
            _ => {}
        }

        self.send_apply()
    }
}

impl RgbController for HyperXDramController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        if mode_val == HYPERX_MODE_DIRECT {
            let slots = self.active_slots.clone();
            for (z_idx, &slot) in slots.iter().enumerate() {
                for l in 0..5 {
                    let color = self.state.colors[z_idx * 5 + l];
                    self.set_slot_led(slot, l, color)?;
                }
            }
            self.send_apply()?;
        } else {
            let color = self.state.colors.first().copied().unwrap_or_default();
            self.set_effect_color(color)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == HYPERX_MODE_DIRECT {
            if let Some(&slot) = self.active_slots.get(zone) {
                for l in 0..5 {
                    let color = self.state.colors[zone * 5 + l];
                    self.set_slot_led(slot, l, color)?;
                }
                self.send_apply()?;
            }
        } else {
            self.device_update_leds()?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == HYPERX_MODE_DIRECT {
            let zone = led / 5;
            let led_in_zone = led % 5;
            if let Some(&slot) = self.active_slots.get(zone) {
                let color = self.state.colors[led];
                self.set_slot_led(slot, led_in_zone, color)?;
                self.send_apply()?;
            }
        } else {
            self.device_update_leds()?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let val = mode.value;
        let random = mode.color_mode == ModeColorMode::Random;
        let speed = mode.speed as u16;
        let spec_color = if mode.color_mode == ModeColorMode::ModeSpecific {
            mode.colors.first().copied()
        } else {
            None
        };

        self.set_hardware_mode(val, random, speed)?;
        if let Some(color) = spec_color {
            self.set_effect_color(color)?;
        }
        Ok(())
    }
}

pub fn detect_hyperx_dram_on_bus(
    mut bus: Box<dyn I2cTransport>,
    slots: &mut [SpdSlot],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let mut slots_valid: u8 = 0;

    for slot in slots.iter_mut() {
        let idx = slot.index();
        if idx >= 4 {
            continue;
        }
        if slot.manufacturer_data(bus.as_mut(), 0x06) == 0x01 {
            slots_valid |= 0x10 << idx;
        } else {
            slots_valid |= 0x01 << idx;
        }
    }

    if slots_valid != 0 {
        debug!("HyperX DRAM checking 0x{:02X} on {}", HYPERX_ADDR, bus.dev_path());
        if test_hyperx_dram_controller(bus.as_mut(), HYPERX_ADDR) {
            info!(
                "Detected HyperX DRAM (slots_valid=0x{:02X}) at {} (0x{:02X})",
                slots_valid,
                bus.dev_path(),
                HYPERX_ADDR
            );
            out.push(Box::new(HyperXDramController::new(
                bus,
                HYPERX_ADDR,
                slots_valid,
            )));
        }
    }

    out
}
