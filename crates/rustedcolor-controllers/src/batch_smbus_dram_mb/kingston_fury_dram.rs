use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use std::collections::HashMap;
use tracing::{debug, info};

use super::spd::{JEDEC_KINGSTON, JEDEC_KINGSTON_2, JEDEC_KINGSTON_3, SpdSlot};

pub const FURY_BASE_ADDR_DDR4: u8 = 0x58;
pub const FURY_BASE_ADDR_DDR5: u8 = 0x60;

const FURY_LEDS_PER_DIMM_DDR4: usize = 10;
const FURY_LEDS_PER_DIMM_DDR5: usize = 12;
const FURY_MAX_MODE_COLORS: usize = 10;

const FURY_MODEL_BEAST_DDR5: u8 = 0x10;
const FURY_MODEL_RENEGADE_DDR5: u8 = 0x11;
const FURY_MODEL_BEAST_RGB_WHITE_DDR5: u8 = 0x12;
const FURY_MODEL_BEAST2_DDR5: u8 = 0x15;
const FURY_MODEL_BEAST_WHITE_DDR4: u8 = 0x21;
const FURY_MODEL_BEAST_DDR4: u8 = 0x23;

const FURY_REG_MODEL: u8 = 0x06;
const FURY_REG_APPLY: u8 = 0x08;
const FURY_REG_MODE: u8 = 0x09;
const FURY_REG_INDEX: u8 = 0x0B;
const FURY_REG_DIRECTION: u8 = 0x0C;
const FURY_REG_DELAY: u8 = 0x0D;
const FURY_REG_SPEED: u8 = 0x0E;
const FURY_REG_DYNAMIC_HOLD_A: u8 = 0x12;
const FURY_REG_DYNAMIC_HOLD_B: u8 = 0x13;
const FURY_REG_DYNAMIC_FADE_A: u8 = 0x14;
const FURY_REG_DYNAMIC_FADE_B: u8 = 0x15;
const FURY_REG_BREATH_MIN_TO_MID: u8 = 0x16;
const FURY_REG_BREATH_MID_TO_MAX: u8 = 0x17;
const FURY_REG_BREATH_MAX_TO_MID: u8 = 0x18;
const FURY_REG_BREATH_MID_TO_MIN: u8 = 0x19;
const FURY_REG_BREATH_MIN_HOLD: u8 = 0x1A;
const FURY_REG_BREATH_MAX_BRIGHTNESS: u8 = 0x1B;
const FURY_REG_BREATH_MID_BRIGHTNESS: u8 = 0x1C;
const FURY_REG_BREATH_MIN_BRIGHTNESS: u8 = 0x1D;
const FURY_REG_BRIGHTNESS: u8 = 0x20;
const FURY_REG_BG_RED: u8 = 0x23;
const FURY_REG_BG_GREEN: u8 = 0x24;
const FURY_REG_BG_BLUE: u8 = 0x25;
const FURY_REG_LENGTH: u8 = 0x26;
const FURY_REG_NUM_SLOTS: u8 = 0x27;
const FURY_REG_NUM_COLORS: u8 = 0x30;
const FURY_REG_MODE_BASE_RED: u8 = 0x31;
const FURY_REG_MODE_BASE_GREEN: u8 = 0x32;
const FURY_REG_MODE_BASE_BLUE: u8 = 0x33;
const FURY_REG_BASE_RED: u8 = 0x50;
const FURY_REG_BASE_GREEN: u8 = 0x51;
const FURY_REG_BASE_BLUE: u8 = 0x52;

const FURY_BEGIN_TRANSFER: u8 = 0x53;
const FURY_END_TRANSFER: u8 = 0x44;

pub const FURY_MODE_STATIC: i32 = 0x00;
pub const FURY_MODE_RAINBOW: i32 = 0x001;
pub const FURY_MODE_SPECTRUM: i32 = 0x101;
pub const FURY_MODE_RHYTHM: i32 = 0x02;
pub const FURY_MODE_BREATH: i32 = 0x03;
pub const FURY_MODE_DYNAMIC: i32 = 0x04;
pub const FURY_MODE_SLIDE: i32 = 0x005;
pub const FURY_MODE_SLITHER: i32 = 0x105;
pub const FURY_MODE_TELEPORT: i32 = 0x205;
pub const FURY_MODE_WIND: i32 = 0x305;
pub const FURY_MODE_COMET: i32 = 0x006;
pub const FURY_MODE_RAIN: i32 = 0x106;
pub const FURY_MODE_FIREWORK: i32 = 0x206;
pub const FURY_MODE_VOLTAGE: i32 = 0x07;
pub const FURY_MODE_COUNTDOWN: i32 = 0x08;
pub const FURY_MODE_FLAME: i32 = 0x09;
pub const FURY_MODE_TWILIGHT: i32 = 0x0A;
pub const FURY_MODE_FURY: i32 = 0x0B;
pub const FURY_MODE_DIRECT: i32 = 0x10;
pub const FURY_MODE_PRISM: i32 = 0x11;
const FURY_MODE_BREATH_DIRECT: u8 = 0x13;

const FURY_DIR_BOTTOM_TO_TOP: u8 = 0x01;
const FURY_DIR_TOP_TO_BOTTOM: u8 = 0x02;

const FURY_ALT_DIRECTIONS: [u8; 8] = [
    FURY_DIR_BOTTOM_TO_TOP,
    FURY_DIR_TOP_TO_BOTTOM,
    FURY_DIR_BOTTOM_TO_TOP,
    FURY_DIR_TOP_TO_BOTTOM,
    FURY_DIR_BOTTOM_TO_TOP,
    FURY_DIR_TOP_TO_BOTTOM,
    FURY_DIR_BOTTOM_TO_TOP,
    FURY_DIR_TOP_TO_BOTTOM,
];

fn default_colors() -> Vec<RgbColor> {
    vec![
        RgbColor::from_rgb(0xFF, 0x00, 0x00),
        RgbColor::from_rgb(0x00, 0xFF, 0x00),
        RgbColor::from_rgb(0xFF, 0x64, 0x00),
        RgbColor::from_rgb(0x00, 0x00, 0xFF),
        RgbColor::from_rgb(0xEF, 0xEF, 0x00),
        RgbColor::from_rgb(0x80, 0x00, 0x80),
        RgbColor::from_rgb(0x00, 0x6D, 0x77),
        RgbColor::from_rgb(0xFF, 0xC8, 0x00),
        RgbColor::from_rgb(0xFF, 0x55, 0xFF),
        RgbColor::from_rgb(0x3C, 0x7D, 0xFF),
    ]
}

const DEFAULT_BG_COLOR: RgbColor = RgbColor::from_rgb(16, 16, 16);

fn test_for_fury_signature(
    bus: &mut dyn I2cTransport,
    slot_addr: u8,
    is_ddr5: bool,
    spd_identified: bool,
) -> bool {
    if bus
        .write_byte_data(slot_addr, FURY_REG_APPLY, FURY_BEGIN_TRANSFER)
        .is_err()
    {
        return false;
    }

    let mut passed = true;
    if !spd_identified {
        let sig = b"FURY";
        for (i, &expected) in sig.iter().enumerate() {
            let Ok(word) = bus.read_word_data(slot_addr, (i + 1) as u8) else {
                passed = false;
                break;
            };
            if ((word >> 8) & 0xFF) as u8 != expected {
                passed = false;
                break;
            }
        }
        if passed {
            if let Ok(word) = bus.read_word_data(slot_addr, FURY_REG_MODEL) {
                let model = ((word >> 8) & 0xFF) as u8;
                passed = if is_ddr5 {
                    matches!(
                        model,
                        FURY_MODEL_BEAST_DDR5
                            | FURY_MODEL_BEAST_RGB_WHITE_DDR5
                            | FURY_MODEL_RENEGADE_DDR5
                            | FURY_MODEL_BEAST2_DDR5
                    )
                } else {
                    matches!(
                        model,
                        FURY_MODEL_BEAST_WHITE_DDR4 | FURY_MODEL_BEAST_DDR4
                    )
                };
            } else {
                passed = false;
            }
        }
    }

    let _ = bus.write_byte_data(slot_addr, FURY_REG_APPLY, FURY_END_TRANSFER);
    passed
}

pub struct KingstonFuryDramController {
    bus: Box<dyn I2cTransport>,
    base_addr: u8,
    slots: Vec<u8>,
    reg_cache: Vec<HashMap<u8, u8>>,
    state: ControllerState,
}

impl KingstonFuryDramController {
    pub fn new(
        bus: Box<dyn I2cTransport>,
        base_addr: u8,
        slots: Vec<u8>,
        dev_name: String,
    ) -> Self {
        let leds_per_dimm = if base_addr == FURY_BASE_ADDR_DDR4 {
            FURY_LEDS_PER_DIMM_DDR4
        } else {
            FURY_LEDS_PER_DIMM_DDR5
        };

        let mut loc = format!("I2C: {}", bus.dev_path());
        if !slots.is_empty() {
            let addrs: Vec<String> = slots
                .iter()
                .map(|s| format!("0x{:02X}", base_addr + s))
                .collect();
            loc.push_str(&format!(", address{} {}", if slots.len() > 1 { "es" } else { "" }, addrs.join(", ")));
        }

        let def_colors = default_colors();
        let mut def_with_bg = def_colors.clone();
        def_with_bg.push(DEFAULT_BG_COLOR);

        let mk_spec = |name: &str,
                       value: i32,
                       flags: ModeFlags,
                       cmin: u32,
                       cmax: u32,
                       smin: u32,
                       smax: u32,
                       speed: u32,
                       dir: ModeDirection,
                       colors: Vec<RgbColor>| Mode {
            name: name.into(),
            value,
            flags,
            color_mode: ModeColorMode::ModeSpecific,
            colors_min: cmin,
            colors_max: cmax,
            colors,
            speed_min: smin,
            speed_max: smax,
            speed,
            direction: dir,
            brightness_min: 0,
            brightness_max: 100,
            brightness: 80,
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: FURY_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 80,
                ..Default::default()
            },
            mk_spec(
                "Static",
                FURY_MODE_STATIC,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                1,
                1,
                0,
                0,
                0,
                ModeDirection::Left,
                vec![def_colors[0]],
            ),
            Mode {
                name: "Rainbow".into(),
                value: FURY_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                speed_min: 60,
                speed_max: 0,
                speed: 25,
                direction: ModeDirection::Up,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 80,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spectrum".into(),
                value: FURY_MODE_SPECTRUM,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                speed_min: 60,
                speed_max: 0,
                speed: 25,
                direction: ModeDirection::Up,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 80,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            mk_spec(
                "Rhythm",
                FURY_MODE_RHYTHM,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                2,
                11,
                10,
                0,
                0,
                ModeDirection::Left,
                def_with_bg.clone(),
            ),
            mk_spec(
                "Breath",
                FURY_MODE_BREATH,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS,
                1,
                10,
                10,
                1,
                5,
                ModeDirection::Left,
                def_colors.clone(),
            ),
            mk_spec(
                "Dynamic",
                FURY_MODE_DYNAMIC,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                1,
                10,
                1000,
                100,
                300,
                ModeDirection::Left,
                def_colors.clone(),
            ),
            mk_spec(
                "Slide",
                FURY_MODE_SLIDE,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                2,
                11,
                255,
                0,
                8,
                ModeDirection::Up,
                def_with_bg.clone(),
            ),
            mk_spec(
                "Slither",
                FURY_MODE_SLITHER,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                2,
                11,
                255,
                0,
                40,
                ModeDirection::Left,
                def_with_bg.clone(),
            ),
            mk_spec(
                "Teleport",
                FURY_MODE_TELEPORT,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                2,
                11,
                255,
                0,
                8,
                ModeDirection::Left,
                def_with_bg.clone(),
            ),
            mk_spec(
                "Wind",
                FURY_MODE_WIND,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                2,
                11,
                255,
                0,
                8,
                ModeDirection::Up,
                def_with_bg.clone(),
            ),
            mk_spec(
                "Comet",
                FURY_MODE_COMET,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                1,
                10,
                255,
                0,
                25,
                ModeDirection::Up,
                def_colors.clone(),
            ),
            mk_spec(
                "Rain",
                FURY_MODE_RAIN,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                1,
                10,
                28,
                8,
                25,
                ModeDirection::Down,
                def_colors.clone(),
            ),
            mk_spec(
                "Firework",
                FURY_MODE_FIREWORK,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                1,
                10,
                83,
                33,
                33,
                ModeDirection::Up,
                def_colors,
            ),
            mk_spec(
                "Voltage",
                FURY_MODE_VOLTAGE,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                2,
                11,
                18,
                5,
                16,
                ModeDirection::Up,
                def_with_bg.clone(),
            ),
            Mode {
                name: "Flame".into(),
                value: FURY_MODE_FLAME,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                speed_min: 64,
                speed_max: 40,
                speed: 64,
                direction: ModeDirection::Up,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 80,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Twilight".into(),
                value: FURY_MODE_TWILIGHT,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 255,
                speed_max: 0,
                speed: 64,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 80,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            mk_spec(
                "Fury",
                FURY_MODE_FURY,
                ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_UD,
                2,
                11,
                255,
                0,
                76,
                ModeDirection::Up,
                def_with_bg,
            ),
            Mode {
                name: "Prism".into(),
                value: FURY_MODE_PRISM,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 60,
                speed_max: 0,
                speed: 40,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 80,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut zones = Vec::with_capacity(slots.len());
        let mut leds = Vec::with_capacity(slots.len() * leds_per_dimm);
        for (z_idx, _) in slots.iter().enumerate() {
            zones.push(Zone {
                name: format!("Fury Slot {}", z_idx + 1),
                zone_type: ZoneType::Linear,
                leds_min: leds_per_dimm as u32,
                leds_max: leds_per_dimm as u32,
                leds_count: leds_per_dimm as u32,
                start_idx: z_idx * leds_per_dimm,
                ..Default::default()
            });
            for l in 0..leds_per_dimm {
                leds.push(Led {
                    name: format!("Fury Slot {}, LED {}", z_idx + 1, l + 1),
                    value: (z_idx * leds_per_dimm + l) as u32,
                });
            }
        }
        let colors = vec![RgbColor::from_rgb(0xFF, 0x00, 0x00); leds.len()];

        let reg_cache = vec![HashMap::new(); slots.len()];
        let state = ControllerState {
            name: dev_name,
            vendor: "Kingston".into(),
            description: "Kingston Fury Beast/Renegade DDR4/5 DRAM Device".into(),
            version: String::new(),
            serial: String::new(),
            location: loc,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors,
        };

        let mut ctrl = Self {
            bus,
            base_addr,
            slots,
            reg_cache,
            state,
        };
        ctrl.sync_initial_mode();
        ctrl
    }

    fn smbus_read(&mut self, slot_idx: usize, reg: u8) -> Option<u8> {
        let addr = self.base_addr + self.slots[slot_idx];
        self.bus
            .read_word_data(addr, reg)
            .ok()
            .map(|w| ((w >> 8) & 0xFF) as u8)
    }

    fn smbus_write(&mut self, slot_idx: usize, reg: u8, val: u8) -> Result<()> {
        let addr = self.base_addr + self.slots[slot_idx];
        self.bus.write_byte_data(addr, reg, val)
    }

    fn cached_read(&mut self, slot_idx: usize, reg: u8) -> Option<u8> {
        if let Some(&v) = self.reg_cache[slot_idx].get(&reg) {
            return Some(v);
        }
        let v = self.smbus_read(slot_idx, reg)?;
        self.reg_cache[slot_idx].insert(reg, v);
        Some(v)
    }

    fn cached_write(&mut self, slot_idx: usize, reg: u8, val: u8) -> Result<()> {
        if self.reg_cache[slot_idx].get(&reg) == Some(&val) {
            return Ok(());
        }
        self.smbus_write(slot_idx, reg, val)?;
        self.reg_cache[slot_idx].insert(reg, val);
        Ok(())
    }

    fn send_begin(&mut self) -> Result<()> {
        for idx in 0..self.slots.len() {
            self.smbus_write(idx, FURY_REG_APPLY, FURY_BEGIN_TRANSFER)?;
        }
        Ok(())
    }

    fn send_apply(&mut self) -> Result<()> {
        for idx in 0..self.slots.len() {
            self.smbus_write(idx, FURY_REG_APPLY, FURY_END_TRANSFER)?;
        }
        Ok(())
    }

    fn send_preamble(&mut self) -> Result<()> {
        self.send_begin()?;
        for idx in 0..self.slots.len() {
            self.cached_write(idx, FURY_REG_INDEX, 0)?;
        }
        self.send_apply()
    }

    fn set_register(&mut self, reg: u8, val: u8) -> Result<()> {
        for idx in 0..self.slots.len() {
            self.cached_write(idx, reg, val)?;
        }
        Ok(())
    }

    fn set_register_vec(&mut self, reg: u8, vals: &[u8]) -> Result<()> {
        if vals.len() < self.slots.len() {
            return Ok(());
        }
        for idx in 0..self.slots.len() {
            self.cached_write(idx, reg, vals[idx])?;
        }
        Ok(())
    }

    fn set_mode_reg(&mut self, val: u8) -> Result<()> {
        self.set_register(FURY_REG_MODE, val)
    }

    fn set_num_slots(&mut self) -> Result<()> {
        let count = self.slots.len().min(4) as u8;
        self.set_register(FURY_REG_NUM_SLOTS, count)
    }

    fn set_mode_colors(&mut self, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() || colors.len() > FURY_MAX_MODE_COLORS {
            return Ok(());
        }
        self.set_register(FURY_REG_NUM_COLORS, colors.len() as u8)?;
        for (idx, c) in colors.iter().enumerate() {
            let off = (idx * 3) as u8;
            self.set_register(FURY_REG_MODE_BASE_RED + off, c.r())?;
            self.set_register(FURY_REG_MODE_BASE_GREEN + off, c.g())?;
            self.set_register(FURY_REG_MODE_BASE_BLUE + off, c.b())?;
        }
        Ok(())
    }

    fn set_led_colors(&mut self, colors: &[RgbColor]) -> Result<()> {
        let per_dimm = if self.base_addr == FURY_BASE_ADDR_DDR4 {
            FURY_LEDS_PER_DIMM_DDR4
        } else {
            FURY_LEDS_PER_DIMM_DDR5
        };
        if colors.len() != self.slots.len() * per_dimm {
            return Ok(());
        }
        for led_idx in 0..per_dimm {
            let off = (3 * led_idx) as u8;
            let mut reds = Vec::with_capacity(self.slots.len());
            let mut greens = Vec::with_capacity(self.slots.len());
            let mut blues = Vec::with_capacity(self.slots.len());
            for slot_idx in 0..self.slots.len() {
                let c = colors[slot_idx * per_dimm + led_idx];
                reds.push(c.r());
                greens.push(c.g());
                blues.push(c.b());
            }
            self.set_register_vec(FURY_REG_BASE_RED + off, &reds)?;
            self.set_register_vec(FURY_REG_BASE_BLUE + off, &blues)?;
            self.set_register_vec(FURY_REG_BASE_GREEN + off, &greens)?;
        }
        Ok(())
    }

    fn sync_initial_mode(&mut self) {
        if self.slots.is_empty() {
            return;
        }
        let _ = self.send_begin();
        if let Some(hw_mode) = self.cached_read(0, FURY_REG_MODE) {
            if let Some(idx) = self
                .state
                .modes
                .iter()
                .position(|m| (m.value & 0xFF) as u8 == hw_mode)
            {
                self.state.active_mode = idx;
            } else if hw_mode == FURY_MODE_BREATH_DIRECT {
                if let Some(idx) = self
                    .state
                    .modes
                    .iter()
                    .position(|m| m.value == FURY_MODE_BREATH)
                {
                    self.state.active_mode = idx;
                    self.state.modes[idx].color_mode = ModeColorMode::PerLed;
                }
            }
        }
        let _ = self.send_apply();
    }

    fn real_mode_byte(&self) -> u8 {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.value == FURY_MODE_BREATH && mode.color_mode != ModeColorMode::ModeSpecific {
            FURY_MODE_BREATH_DIRECT
        } else {
            (mode.value & 0xFF) as u8
        }
    }

    fn apply_all(&mut self) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        let real_mode = self.real_mode_byte();
        let color_mode = self.state.modes[self.state.active_mode].color_mode;
        let mode_colors = self.state.modes[self.state.active_mode].colors.clone();
        let flags = self.state.modes[self.state.active_mode].flags;
        let direction = self.state.modes[self.state.active_mode].direction;
        let speed = self.state.modes[self.state.active_mode].speed;
        let brightness = self.state.modes[self.state.active_mode].brightness as u8;
        let per_led_colors = self.state.colors.clone();

        self.send_begin()?;
        self.set_mode_reg(real_mode)?;

        match mode_val {
            FURY_MODE_STATIC => {
                self.set_register(FURY_REG_DIRECTION, FURY_DIR_BOTTOM_TO_TOP)?;
                self.set_register(FURY_REG_DELAY, 0)?;
                self.set_register(FURY_REG_SPEED, 0)?;
            }
            FURY_MODE_RAINBOW
            | FURY_MODE_VOLTAGE
            | FURY_MODE_COUNTDOWN
            | FURY_MODE_FLAME
            | FURY_MODE_TWILIGHT
            | FURY_MODE_FURY => {
                self.set_register(FURY_REG_DELAY, 0)?;
            }
            FURY_MODE_RHYTHM => {
                self.set_register(FURY_REG_DIRECTION, FURY_DIR_BOTTOM_TO_TOP)?;
                self.set_register(FURY_REG_DELAY, 3)?;
            }
            FURY_MODE_BREATH => {
                self.set_register(FURY_REG_DIRECTION, FURY_DIR_BOTTOM_TO_TOP)?;
                self.set_register(FURY_REG_DELAY, 0)?;
            }
            FURY_MODE_DYNAMIC => {
                self.set_register(FURY_REG_DIRECTION, FURY_DIR_BOTTOM_TO_TOP)?;
                self.set_register(FURY_REG_DELAY, 0)?;
            }
            FURY_MODE_SLIDE => {
                self.set_register(FURY_REG_DELAY, 3)?;
                self.set_register(FURY_REG_LENGTH, 4)?;
            }
            FURY_MODE_SLITHER => {
                self.set_register(FURY_REG_DELAY, 12)?;
                self.set_register_vec(FURY_REG_DIRECTION, &FURY_ALT_DIRECTIONS)?;
                self.set_register(FURY_REG_LENGTH, 12)?;
            }
            FURY_MODE_TELEPORT => {
                self.set_register(FURY_REG_DELAY, 0)?;
                self.set_register_vec(FURY_REG_DIRECTION, &FURY_ALT_DIRECTIONS)?;
                self.set_register(FURY_REG_LENGTH, 3)?;
            }
            FURY_MODE_WIND => {
                self.set_register(FURY_REG_DELAY, 0)?;
                self.set_register(FURY_REG_LENGTH, 12)?;
            }
            FURY_MODE_COMET => {
                self.set_register(FURY_REG_DELAY, 0)?;
                self.set_register(FURY_REG_LENGTH, 7)?;
            }
            FURY_MODE_RAIN => {
                self.set_register(FURY_REG_DELAY, 0)?;
                self.set_register(FURY_REG_LENGTH, 3)?;
            }
            FURY_MODE_FIREWORK => {
                self.set_register(FURY_REG_DELAY, 0)?;
                self.set_register(FURY_REG_LENGTH, 7)?;
            }
            FURY_MODE_PRISM => {
                self.set_register(FURY_REG_DELAY, 2)?;
            }
            FURY_MODE_SPECTRUM => {
                self.set_register(FURY_REG_DELAY, 4)?;
            }
            _ => {}
        }

        match color_mode {
            ModeColorMode::PerLed => self.set_led_colors(&per_led_colors)?,
            ModeColorMode::ModeSpecific => match mode_val {
                FURY_MODE_RHYTHM
                | FURY_MODE_SLIDE
                | FURY_MODE_SLITHER
                | FURY_MODE_TELEPORT
                | FURY_MODE_WIND
                | FURY_MODE_VOLTAGE
                | FURY_MODE_COUNTDOWN
                | FURY_MODE_FURY => {
                    if mode_colors.len() >= 2 {
                        let fg = &mode_colors[..mode_colors.len() - 1];
                        let bg = mode_colors[mode_colors.len() - 1];
                        self.set_mode_colors(fg)?;
                        self.set_register(FURY_REG_BG_RED, bg.r())?;
                        self.set_register(FURY_REG_BG_GREEN, bg.g())?;
                        self.set_register(FURY_REG_BG_BLUE, bg.b())?;
                    }
                }
                _ => self.set_mode_colors(&mode_colors)?,
            },
            _ => {}
        }

        if flags.contains(ModeFlags::HAS_DIRECTION_UD) {
            let dir_val = if direction == ModeDirection::Up {
                FURY_DIR_BOTTOM_TO_TOP
            } else {
                FURY_DIR_TOP_TO_BOTTOM
            };
            self.set_register(FURY_REG_DIRECTION, dir_val)?;
        }

        if flags.contains(ModeFlags::HAS_SPEED) {
            match mode_val {
                FURY_MODE_DYNAMIC => {
                    self.set_register(FURY_REG_SPEED, 0)?;
                    self.set_register(FURY_REG_DYNAMIC_HOLD_A, (speed >> 8) as u8)?;
                    self.set_register(FURY_REG_DYNAMIC_HOLD_B, 1)?;
                    self.set_register(FURY_REG_DYNAMIC_FADE_A, ((speed * 5) >> 8) as u8)?;
                    self.set_register(FURY_REG_DYNAMIC_FADE_B, 1)?;
                }
                FURY_MODE_BREATH => {
                    self.set_register(FURY_REG_SPEED, 0)?;
                    self.set_register(FURY_REG_BREATH_MIN_TO_MID, (speed * 3) as u8)?;
                    self.set_register(FURY_REG_BREATH_MID_TO_MAX, speed as u8)?;
                    self.set_register(FURY_REG_BREATH_MAX_TO_MID, speed as u8)?;
                    self.set_register(FURY_REG_BREATH_MID_TO_MIN, (speed * 3) as u8)?;
                    self.set_register(FURY_REG_BREATH_MIN_HOLD, 1)?;
                    self.set_register(FURY_REG_BREATH_MAX_BRIGHTNESS, 100)?;
                    self.set_register(FURY_REG_BREATH_MID_BRIGHTNESS, 64)?;
                    self.set_register(FURY_REG_BREATH_MIN_BRIGHTNESS, 0)?;
                }
                FURY_MODE_RAIN => {
                    let offsets = [11u8, 0, 15, 9];
                    let speeds: Vec<u8> = (0..self.slots.len())
                        .map(|i| (speed as u8).wrapping_add(offsets[i % 4]))
                        .collect();
                    self.set_register_vec(FURY_REG_SPEED, &speeds)?;
                }
                FURY_MODE_FIREWORK => {
                    let offsets = [15u8, 0, 19, 4];
                    let speeds: Vec<u8> = (0..self.slots.len())
                        .map(|i| (speed as u8).wrapping_add(offsets[i % 4]))
                        .collect();
                    self.set_register_vec(FURY_REG_SPEED, &speeds)?;
                }
                _ => {
                    self.set_register(FURY_REG_SPEED, speed as u8)?;
                }
            }
        }

        self.set_register(FURY_REG_BRIGHTNESS, brightness)?;
        self.set_num_slots()?;
        self.send_apply()
    }
}

impl RgbController for KingstonFuryDramController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.apply_all()
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.apply_all()
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.apply_all()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_preamble()?;
        self.apply_all()
    }
}

pub fn detect_kingston_fury_on_bus(
    mut bus: Box<dyn I2cTransport>,
    slots: &mut [SpdSlot],
    is_ddr5: bool,
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let base_addr = if is_ddr5 {
        FURY_BASE_ADDR_DDR5
    } else {
        FURY_BASE_ADDR_DDR4
    };
    let mut found_slots: Vec<u8> = Vec::new();
    let mut variant_name = String::from("Kingston Fury DDR");
    variant_name.push(if is_ddr5 { '5' } else { '4' });

    for slot in slots.iter_mut() {
        let jedec = slot.jedec_id;
        let matches_jedec = if is_ddr5 {
            jedec == JEDEC_KINGSTON || jedec == JEDEC_KINGSTON_2 || jedec == JEDEC_KINGSTON_3
        } else {
            jedec == JEDEC_KINGSTON || jedec == JEDEC_KINGSTON_2
        };
        if !matches_jedec {
            continue;
        }

        let mut spd_identified = false;
        if is_ddr5 {
            let variant = slot.manufacturer_data(bus.as_mut(), 0x18);
            let model = slot.manufacturer_data(bus.as_mut(), 0x19);
            let allowed = match variant {
                0x00 => matches!(
                    model,
                    FURY_MODEL_RENEGADE_DDR5
                        | 0x13
                        | FURY_MODEL_BEAST2_DDR5
                ),
                0x01 => matches!(model, FURY_MODEL_BEAST_DDR5 | 0x13 | FURY_MODEL_BEAST2_DDR5),
                0x02 | 0x03 => matches!(
                    model,
                    FURY_MODEL_BEAST_RGB_WHITE_DDR5 | 0x13 | FURY_MODEL_BEAST2_DDR5
                ),
                _ => false,
            };
            if allowed {
                spd_identified = true;
                variant_name = match model {
                    FURY_MODEL_RENEGADE_DDR5 => "Kingston Fury Renegade DDR5".into(),
                    FURY_MODEL_BEAST_DDR5
                    | FURY_MODEL_BEAST_RGB_WHITE_DDR5
                    | FURY_MODEL_BEAST2_DDR5 => "Kingston Fury Beast DDR5".into(),
                    _ => "Kingston Fury DDR5".into(),
                };
            }
        }

        let slot_idx = slot.index();
        let slot_addr = base_addr + slot_idx;
        debug!(
            "Kingston Fury checking 0x{:02X} on {}",
            slot_addr,
            bus.dev_path()
        );
        if test_for_fury_signature(bus.as_mut(), slot_addr, is_ddr5, spd_identified) {
            found_slots.push(slot_idx);
        }
    }

    if !found_slots.is_empty() {
        info!(
            "Detected {} on {} (slots {:?})",
            variant_name,
            bus.dev_path(),
            found_slots
        );
        out.push(Box::new(KingstonFuryDramController::new(
            bus,
            base_addr,
            found_slots,
            variant_name,
        )));
    }

    out
}
