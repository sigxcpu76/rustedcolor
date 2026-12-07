use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info};

use super::spd::{JEDEC_TEAMGROUP, SpdSlot};

const XTREEM_LED_COUNT: usize = 15;
const XTREEM_APPLY_VAL: u8 = 0x01;

const XTREEM_REG_DIRECT: u16 = 0xE020;
const XTREEM_REG_MODE: u16 = 0xE021;
const XTREEM_REG_SPEED: u16 = 0xE022;
const XTREEM_REG_DIRECTION: u16 = 0xE023;
const XTREEM_REG_APPLY: u16 = 0xE02F;
const XTREEM_REG_SLOT_INDEX: u16 = 0xE0F8;
const XTREEM_REG_I2C_ADDRESS: u16 = 0xE0F9;
const XTREEM_REG_COLORS_DIRECT: u16 = 0xE100;
const XTREEM_REG_COLORS_EFFECT: u16 = 0xE300;

pub const XTREEM_MODE_DIRECT: i32 = 0xFFFF;
pub const XTREEM_MODE_OFF: i32 = 0;
pub const XTREEM_MODE_STATIC: i32 = 1;
pub const XTREEM_MODE_BREATHING: i32 = 2;
pub const XTREEM_MODE_FLASHING: i32 = 3;
pub const XTREEM_MODE_SPECTRUM_CYCLE: i32 = 4;
pub const XTREEM_MODE_RAINBOW: i32 = 5;
pub const XTREEM_MODE_SPECTRUM_CYCLE_BREATHING: i32 = 6;
pub const XTREEM_MODE_CHASE_FADE: i32 = 7;
pub const XTREEM_MODE_SPECTRUM_CYCLE_CHASE_FADE: i32 = 8;
pub const XTREEM_MODE_CHASE: i32 = 9;
pub const XTREEM_MODE_SPECTRUM_CYCLE_CHASE: i32 = 10;
pub const XTREEM_MODE_RANDOM_FLICKER: i32 = 13;
pub const XTREEM_MODE_STACK: i32 = 14;
pub const XTREEM_MODE_PONG: i32 = 15;
pub const XTREEM_MODE_FILLUP: i32 = 16;
pub const XTREEM_MODE_NEON: i32 = 17;
pub const XTREEM_MODE_COLOR_WAVE: i32 = 18;
pub const XTREEM_MODE_COLOR_DOUBLE_WAVE: i32 = 19;
pub const XTREEM_MODE_MIXER: i32 = 20;
pub const XTREEM_MODE_SPECTRUM_CYCLE_2: i32 = 21;
pub const XTREEM_MODE_FIRE_BREATHING: i32 = 22;
pub const XTREEM_MODE_SPECTRUM_CYCLE_3: i32 = 23;
pub const XTREEM_MODE_SLITHER: i32 = 24;
pub const XTREEM_MODE_TFORCE_XTREEM: i32 = 25;

const XTREEM_SPEED_SLOWEST: u32 = 0x04;
const XTREEM_SPEED_FASTEST: u32 = 0x00;
const XTREEM_SPEED_NORMAL: u32 = 0x02;

const XTREEM_DIRECTION_FORWARD: u8 = 0x00;
const XTREEM_DIRECTION_REVERSE: u8 = 0x01;

const XTREEM_RAM_ADDRESSES: [u8; 13] = [
    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x78, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
];

#[inline]
fn xtreem_led_offset(x: usize) -> usize {
    if (x & 1) > 0 {
        14 - (x >> 1)
    } else {
        x >> 1
    }
}

fn ene_register_read(bus: &mut dyn I2cTransport, dev: u8, reg: u16) -> Result<u8> {
    let swapped = ((reg << 8) & 0xFF00) | ((reg >> 8) & 0x00FF);
    bus.write_word_data(dev, 0x00, swapped)?;
    bus.read_byte_data(dev, 0x81)
}

fn ene_register_write(bus: &mut dyn I2cTransport, dev: u8, reg: u16, val: u8) -> Result<()> {
    let swapped = ((reg << 8) & 0xFF00) | ((reg >> 8) & 0x00FF);
    bus.write_word_data(dev, 0x00, swapped)?;
    bus.write_byte_data(dev, 0x01, val)
}

fn ene_register_write_block(
    bus: &mut dyn I2cTransport,
    dev: u8,
    reg: u16,
    data: &[u8],
) -> Result<()> {
    let swapped = ((reg << 8) & 0xFF00) | ((reg >> 8) & 0x00FF);
    bus.write_word_data(dev, 0x00, swapped)?;
    bus.write_smbus_block_data(dev, 0x03, data)
}

pub fn test_tforce_xtreem_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    if bus.read_byte(addr).is_ok() || bus.read_byte_data(addr, 0x00).is_ok() {
        for i in 0x90u16..=0xA0u16 {
            if !matches!(ene_register_read(bus, addr, i), Ok(v) if v == (i - 0x80) as u8) {
                return false;
            }
        }
        return true;
    }
    false
}

pub struct TForceXtreemController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl TForceXtreemController {
    pub fn new(mut bus: Box<dyn I2cTransport>, addr: u8) -> Self {
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let mk_speed = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, dir: bool| Mode {
            name: name.into(),
            value,
            flags,
            color_mode: cm,
            speed_min: XTREEM_SPEED_SLOWEST,
            speed_max: XTREEM_SPEED_FASTEST,
            speed: XTREEM_SPEED_NORMAL,
            direction: if dir { ModeDirection::Left } else { ModeDirection::Left },
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: XTREEM_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: XTREEM_MODE_OFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: XTREEM_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk_speed(
                "Breathing",
                XTREEM_MODE_BREATHING,
                ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED,
                ModeColorMode::PerLed,
                false,
            ),
            mk_speed(
                "Flashing",
                XTREEM_MODE_FLASHING,
                ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED,
                ModeColorMode::PerLed,
                false,
            ),
            mk_speed(
                "Spectrum Cycle",
                XTREEM_MODE_SPECTRUM_CYCLE,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Rainbow",
                XTREEM_MODE_RAINBOW,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                ModeColorMode::None,
                true,
            ),
            mk_speed(
                "Chase Fade",
                XTREEM_MODE_CHASE_FADE,
                ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                ModeColorMode::PerLed,
                true,
            ),
            mk_speed(
                "Chase",
                XTREEM_MODE_CHASE,
                ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR,
                ModeColorMode::PerLed,
                true,
            ),
            mk_speed(
                "Random Flicker",
                XTREEM_MODE_RANDOM_FLICKER,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Stack",
                XTREEM_MODE_STACK,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                ModeColorMode::None,
                true,
            ),
            mk_speed(
                "Pong",
                XTREEM_MODE_PONG,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                ModeColorMode::None,
                true,
            ),
            mk_speed(
                "Fill up",
                XTREEM_MODE_FILLUP,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                ModeColorMode::None,
                true,
            ),
            mk_speed(
                "Neon Sign",
                XTREEM_MODE_NEON,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Wave",
                XTREEM_MODE_COLOR_WAVE,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Double Wave",
                XTREEM_MODE_COLOR_DOUBLE_WAVE,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Mixer",
                XTREEM_MODE_MIXER,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Spectrum Cycle 2",
                XTREEM_MODE_SPECTRUM_CYCLE_2,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Fire Breathing",
                XTREEM_MODE_FIRE_BREATHING,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Spectrum Cycle 3",
                XTREEM_MODE_SPECTRUM_CYCLE_3,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "Slither",
                XTREEM_MODE_SLITHER,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
            mk_speed(
                "T-Force Xtreem",
                XTREEM_MODE_TFORCE_XTREEM,
                ModeFlags::HAS_SPEED,
                ModeColorMode::None,
                false,
            ),
        ];

        let zones = vec![Zone {
            name: "DRAM".into(),
            zone_type: ZoneType::Linear,
            leds_min: XTREEM_LED_COUNT as u32,
            leds_max: XTREEM_LED_COUNT as u32,
            leds_count: XTREEM_LED_COUNT as u32,
            start_idx: 0,
            ..Default::default()
        }];
        let leds = (0..XTREEM_LED_COUNT)
            .map(|i| Led {
                name: format!("DRAM LED {}", i),
                value: i as u32,
            })
            .collect::<Vec<_>>();

        let hw_direct = ene_register_read(bus.as_mut(), addr, XTREEM_REG_DIRECT).unwrap_or(0);
        let hw_mode = ene_register_read(bus.as_mut(), addr, XTREEM_REG_MODE).unwrap_or(0) as i32;
        let hw_speed = ene_register_read(bus.as_mut(), addr, XTREEM_REG_SPEED).unwrap_or(0) as u32;
        let hw_dir = ene_register_read(bus.as_mut(), addr, XTREEM_REG_DIRECTION).unwrap_or(0);

        let (target_mode_val, target_cm) = if hw_direct != 0 {
            (XTREEM_MODE_DIRECT, Some(ModeColorMode::PerLed))
        } else {
            match hw_mode {
                XTREEM_MODE_SPECTRUM_CYCLE_CHASE => (XTREEM_MODE_CHASE, Some(ModeColorMode::Random)),
                XTREEM_MODE_SPECTRUM_CYCLE_BREATHING => {
                    (XTREEM_MODE_BREATHING, Some(ModeColorMode::Random))
                }
                XTREEM_MODE_SPECTRUM_CYCLE_CHASE_FADE => {
                    (XTREEM_MODE_CHASE_FADE, Some(ModeColorMode::Random))
                }
                other => (other, None),
            }
        };

        let mut active_mode = 0;
        let mut modes = modes;
        if let Some(idx) = modes.iter().position(|m| m.value == target_mode_val) {
            active_mode = idx;
            if let Some(cm) = target_cm {
                modes[idx].color_mode = cm;
            }
            if modes[idx].flags.contains(ModeFlags::HAS_SPEED) {
                modes[idx].speed = hw_speed;
            }
            if modes[idx].flags.contains(ModeFlags::HAS_DIRECTION_LR) {
                modes[idx].direction = if hw_dir == XTREEM_DIRECTION_FORWARD {
                    ModeDirection::Right
                } else {
                    ModeDirection::Left
                };
            }
        }

        let mut colors = Vec::with_capacity(XTREEM_LED_COUNT);
        let base_color_reg = if active_mode == 0 {
            XTREEM_REG_COLORS_DIRECT
        } else {
            XTREEM_REG_COLORS_EFFECT
        };
        for i in 0..XTREEM_LED_COUNT {
            let off = (xtreem_led_offset(i) * 3) as u16;
            let r = ene_register_read(bus.as_mut(), addr, base_color_reg + off).unwrap_or(0);
            let b = ene_register_read(bus.as_mut(), addr, base_color_reg + off + 1).unwrap_or(0);
            let g = ene_register_read(bus.as_mut(), addr, base_color_reg + off + 2).unwrap_or(0);
            colors.push(RgbColor::from_rgb(r, g, b));
        }

        let state = ControllerState {
            name: "T-Force Xtreem RGB".into(),
            vendor: "TeamGroup".into(),
            description: "TeamGroup T-Force Xtreem DRAM".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors,
        };

        Self { bus, addr, state }
    }

    fn write_all_colors(&mut self, base_reg: u16) -> Result<()> {
        let mut buf = [0u8; XTREEM_LED_COUNT * 3];
        for (i, &c) in self.state.colors.iter().take(XTREEM_LED_COUNT).enumerate() {
            let off = xtreem_led_offset(i) * 3;
            buf[off] = c.r();
            buf[off + 1] = c.b();
            buf[off + 2] = c.g();
        }
        let mut bytes_sent = 0usize;
        while bytes_sent < buf.len() {
            let chunk_len = 3.min(buf.len() - bytes_sent);
            ene_register_write_block(
                self.bus.as_mut(),
                self.addr,
                base_reg + bytes_sent as u16,
                &buf[bytes_sent..bytes_sent + chunk_len],
            )?;
            bytes_sent += chunk_len;
        }
        Ok(())
    }

    fn write_single_led(&mut self, base_reg: u16, led: usize) -> Result<()> {
        if led >= self.state.colors.len() {
            return Ok(());
        }
        let c = self.state.colors[led];
        let off = (xtreem_led_offset(led) * 3) as u16;
        let data = [c.r(), c.b(), c.g()];
        ene_register_write_block(self.bus.as_mut(), self.addr, base_reg + off, &data)
    }
}

impl RgbController for TForceXtreemController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == XTREEM_MODE_DIRECT {
            self.write_all_colors(XTREEM_REG_COLORS_DIRECT)
        } else {
            self.write_all_colors(XTREEM_REG_COLORS_EFFECT)?;
            ene_register_write(
                self.bus.as_mut(),
                self.addr,
                XTREEM_REG_APPLY,
                XTREEM_APPLY_VAL,
            )
        }
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == XTREEM_MODE_DIRECT {
            self.write_single_led(XTREEM_REG_COLORS_DIRECT, led)
        } else {
            self.write_single_led(XTREEM_REG_COLORS_EFFECT, led)?;
            ene_register_write(
                self.bus.as_mut(),
                self.addr,
                XTREEM_REG_APPLY,
                XTREEM_APPLY_VAL,
            )
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.value == XTREEM_MODE_DIRECT {
            ene_register_write(self.bus.as_mut(), self.addr, XTREEM_REG_DIRECT, 0x01)?;
            ene_register_write(
                self.bus.as_mut(),
                self.addr,
                XTREEM_REG_APPLY,
                XTREEM_APPLY_VAL,
            )
        } else {
            let mut hw_mode = mode.value;
            if mode.color_mode == ModeColorMode::Random {
                hw_mode = match hw_mode {
                    XTREEM_MODE_CHASE => XTREEM_MODE_SPECTRUM_CYCLE_CHASE,
                    XTREEM_MODE_BREATHING => XTREEM_MODE_SPECTRUM_CYCLE_BREATHING,
                    XTREEM_MODE_CHASE_FADE => XTREEM_MODE_SPECTRUM_CYCLE_CHASE_FADE,
                    other => other,
                };
            }
            let dir = if mode.direction == ModeDirection::Left {
                XTREEM_DIRECTION_REVERSE
            } else {
                XTREEM_DIRECTION_FORWARD
            };
            let speed = mode.speed as u8;
            let save_mode = hw_mode as u8;

            ene_register_write(self.bus.as_mut(), self.addr, XTREEM_REG_DIRECT, 0x00)?;
            ene_register_write(self.bus.as_mut(), self.addr, XTREEM_REG_MODE, save_mode)?;
            ene_register_write(self.bus.as_mut(), self.addr, XTREEM_REG_SPEED, speed)?;
            ene_register_write(self.bus.as_mut(), self.addr, XTREEM_REG_DIRECTION, dir)?;
            ene_register_write(
                self.bus.as_mut(),
                self.addr,
                XTREEM_REG_APPLY,
                XTREEM_APPLY_VAL,
            )
        }
    }
}

pub fn detect_tforce_xtreem_on_bus(
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
    slots: &[SpdSlot],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let team_slots: Vec<&SpdSlot> = slots
        .iter()
        .filter(|s| s.jedec_id == JEDEC_TEAMGROUP)
        .collect();
    if team_slots.is_empty() {
        return out;
    }

    let Some(mut probe_bus) = open_bus() else {
        return out;
    };

    let mut addr_idx = 0usize;
    for slot in &team_slots {
        debug!("Testing 0x77 for TeamGroup remap on {}", probe_bus.dev_path());
        if !test_tforce_xtreem_controller(probe_bus.as_mut(), 0x77) {
            break;
        }
        while addr_idx < XTREEM_RAM_ADDRESSES.len() {
            let candidate = XTREEM_RAM_ADDRESSES[addr_idx];
            addr_idx += 1;
            if probe_bus.read_byte(candidate).is_err()
                && probe_bus.read_byte_data(candidate, 0x00).is_err()
            {
                let _ = ene_register_write(probe_bus.as_mut(), 0x77, XTREEM_REG_SLOT_INDEX, slot.index());
                let _ = ene_register_write(
                    probe_bus.as_mut(),
                    0x77,
                    XTREEM_REG_I2C_ADDRESS,
                    candidate << 1,
                );
                break;
            }
        }
    }

    for &addr in &XTREEM_RAM_ADDRESSES {
        if test_tforce_xtreem_controller(probe_bus.as_mut(), addr) {
            if let Some(ctrl_bus) = open_bus() {
                info!(
                    "Detected T-Force Xtreem RGB at {} (0x{:02X})",
                    ctrl_bus.dev_path(),
                    addr
                );
                out.push(Box::new(TForceXtreemController::new(ctrl_bus, addr)));
            }
        }
    }

    out
}
