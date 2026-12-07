use std::thread;
use std::time::Duration;

use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{
    PciGpuEntry, detect_i2c_pci_entries, format_i2c_location, is_amd_gpu_i2c_bus,
};
use super::pci_ids::AMD_NAVI10_DEV;
use super::pci_tables::{POWERCOLOR_GPU_PCI_ENTRIES, TwoVersion};

// ============================================================================
// PowerColor Red Devil V1
// ============================================================================

const RED_DEVIL_V1_READ_OFFSET: u8 = 0x80;
const RED_DEVIL_V1_REG_MODE: u8 = 0x01;
const RED_DEVIL_V1_REG_LED_COLOR: u8 = 0x02;
const RED_DEVIL_V1_REG_ALL_LED_COLOR: u8 = 0x0E;
const RED_DEVIL_V1_REG_MODE_COLOR: u8 = 0x0F;
const RED_DEVIL_V1_REG_MAGIC: u8 = 0x10;
const RED_DEVIL_V1_REG_SYNC: u8 = 0x12;

const RED_DEVIL_V1_MAGIC: [u8; 3] = [0x01, 0x05, 0x00];

const RED_DEVIL_V1_MODE_OFF: i32 = 0x00;
const RED_DEVIL_V1_MODE_STATIC: i32 = 0x01;
const RED_DEVIL_V1_MODE_BREATHING: i32 = 0x02;
const RED_DEVIL_V1_MODE_NEON: i32 = 0x03;
const RED_DEVIL_V1_MODE_BLINK: i32 = 0x04;
const RED_DEVIL_V1_MODE_DOUBLE_BLINK: i32 = 0x05;
const RED_DEVIL_V1_MODE_COLOR_SHIFT: i32 = 0x06;
const RED_DEVIL_V1_MODE_METEOR: i32 = 0x07;
const RED_DEVIL_V1_MODE_RIPPLE: i32 = 0x08;
const RED_DEVIL_V1_MODE_SEVEN_COLORS: i32 = 0x09;
const RED_DEVIL_V1_MODE_MB_SYNC: i32 = 0xFF;

pub struct PowerColorRedDevilV1Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    has_sync_mode: bool,
    delay_enabled: bool,
    state: ControllerState,
}

impl PowerColorRedDevilV1Controller {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        pci_device: u16,
        name: &str,
    ) -> Option<Self> {
        let magic = bus
            .read_i2c_block_data(addr, RED_DEVIL_V1_REG_MAGIC + RED_DEVIL_V1_READ_OFFSET, 3)
            .ok()?;
        if magic.as_slice() != RED_DEVIL_V1_MAGIC {
            return None;
        }
        Some(Self::from_transport(bus, addr, pci_device, name))
    }

    pub fn from_transport(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        pci_device: u16,
        name: &str,
    ) -> Self {
        Self::from_transport_with_delay(bus, addr, pci_device, name, true)
    }

    pub fn from_transport_with_delay(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        pci_device: u16,
        name: &str,
        delay_enabled: bool,
    ) -> Self {
        let has_sync_mode = pci_device > AMD_NAVI10_DEV;
        let default_modes = build_v1_modes(has_sync_mode);

        let mut active_mode = 0usize;
        let mut modes = default_modes;
        let mut initial_led_color = RgbColor::BLACK;

        let sync_data = Self::read_reg(&mut *bus, addr, RED_DEVIL_V1_REG_SYNC, delay_enabled);
        let synced = has_sync_mode && sync_data.as_ref().is_ok_and(|d| !d.is_empty() && d[0] != 0);

        if synced {
            if let Some(pos) = modes.iter().position(|m| m.value == RED_DEVIL_V1_MODE_MB_SYNC) {
                active_mode = pos;
            }
        } else if let Ok(data) = Self::read_reg(&mut *bus, addr, RED_DEVIL_V1_REG_MODE, delay_enabled) {
            if data.len() >= 3 {
                let mode_val = data[0] as i32;
                let brightness = data[1] as u32;
                let speed = data[2] as u32;
                if let Some(pos) = modes.iter().position(|m| m.value == mode_val) {
                    active_mode = pos;
                    modes[pos].brightness = brightness;
                    modes[pos].speed = speed;
                }
            }
        }

        match modes[active_mode].color_mode {
            ModeColorMode::PerLed => {
                if let Ok(d) = Self::read_reg(&mut *bus, addr, RED_DEVIL_V1_REG_LED_COLOR, delay_enabled) {
                    if d.len() >= 3 {
                        initial_led_color = RgbColor::from_rgb(d[0], d[1], d[2]);
                    }
                }
            }
            ModeColorMode::ModeSpecific => {
                if let Ok(d) = Self::read_reg(&mut *bus, addr, RED_DEVIL_V1_REG_MODE_COLOR, delay_enabled) {
                    if d.len() >= 3 && !modes[active_mode].colors.is_empty() {
                        modes[active_mode].colors[0] = RgbColor::from_rgb(d[0], d[1], d[2]);
                    }
                }
            }
            _ => {}
        }

        let state = ControllerState {
            name: name.to_string(),
            vendor: "PowerColor".into(),
            description: "PowerColor Red Devil V1 GPU Device".into(),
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
            colors: vec![initial_led_color],
            ..Default::default()
        };

        Self {
            bus,
            addr,
            has_sync_mode,
            delay_enabled,
            state,
        }
    }

    pub fn set_delay_enabled(&mut self, enabled: bool) {
        self.delay_enabled = enabled;
    }

    fn sleep_bus(&self) {
        if self.delay_enabled {
            thread::sleep(Duration::from_millis(32));
        }
    }

    fn read_reg(bus: &mut dyn I2cTransport, addr: u8, reg: u8, delay_enabled: bool) -> Result<Vec<u8>> {
        if delay_enabled {
            thread::sleep(Duration::from_millis(32));
        }
        bus.read_i2c_block_data(addr, reg + RED_DEVIL_V1_READ_OFFSET, 3)
    }

    fn write_reg(&mut self, reg: u8, data: &[u8; 3]) -> Result<()> {
        self.sleep_bus();
        self.bus.write_block_data(self.addr, reg, data)
    }
}

fn build_v1_modes(has_sync_mode: bool) -> Vec<Mode> {
    let mut modes = vec![
        Mode {
            name: "Off".into(),
            value: RED_DEVIL_V1_MODE_OFF,
            flags: ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Static".into(),
            value: RED_DEVIL_V1_MODE_STATIC,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Breathing".into(),
            value: RED_DEVIL_V1_MODE_BREATHING,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Neon".into(),
            value: RED_DEVIL_V1_MODE_NEON,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Blink".into(),
            value: RED_DEVIL_V1_MODE_BLINK,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Double Blink".into(),
            value: RED_DEVIL_V1_MODE_DOUBLE_BLINK,
            flags: ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Color Shift".into(),
            value: RED_DEVIL_V1_MODE_COLOR_SHIFT,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Meteor".into(),
            value: RED_DEVIL_V1_MODE_METEOR,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK],
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Ripple".into(),
            value: RED_DEVIL_V1_MODE_RIPPLE,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK],
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "Seven Colors".into(),
            value: RED_DEVIL_V1_MODE_SEVEN_COLORS,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 0x64,
            speed_max: 0x00,
            speed: 0x32,
            brightness_min: 0,
            brightness_max: 0xFF,
            brightness: 0xFF,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
    ];
    if has_sync_mode {
        modes.push(Mode {
            name: "Sync with Motherboard".into(),
            value: RED_DEVIL_V1_MODE_MB_SYNC,
            flags: ModeFlags::AUTOMATIC_SAVE,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });
    }
    modes
}

impl RgbController for PowerColorRedDevilV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.color_mode == ModeColorMode::PerLed {
            let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
            self.write_reg(RED_DEVIL_V1_REG_ALL_LED_COLOR, &[c.r(), c.g(), c.b()])?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if led_idx >= self.state.leds.len() {
            return Ok(());
        }
        let c = self.state.colors[led_idx];
        self.write_reg(
            RED_DEVIL_V1_REG_LED_COLOR + led_idx as u8,
            &[c.r(), c.g(), c.b()],
        )
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == RED_DEVIL_V1_MODE_MB_SYNC && self.has_sync_mode {
            self.write_reg(RED_DEVIL_V1_REG_SYNC, &[0x01, 0x00, 0x01])?;
        } else {
            if self.has_sync_mode {
                self.write_reg(RED_DEVIL_V1_REG_SYNC, &[0x00, 0x00, 0x00])?;
            }
            self.write_reg(
                RED_DEVIL_V1_REG_MODE,
                &[mode.value as u8, mode.brightness as u8, mode.speed as u8],
            )?;
            if mode.color_mode == ModeColorMode::PerLed {
                self.device_update_leds()?;
            } else if mode.color_mode == ModeColorMode::ModeSpecific {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
                self.write_reg(RED_DEVIL_V1_REG_MODE_COLOR, &[c.r(), c.g(), c.b()])?;
            }
        }
        Ok(())
    }
}

// ============================================================================
// PowerColor Red Devil V2
// ============================================================================

const RED_DEVIL_V2_REG_MODE: u8 = 0x01;
const RED_DEVIL_V2_REG_MAGIC: u8 = 0x82;
const RED_DEVIL_V2_REG_SYNC: u8 = 0x04;
const RED_DEVIL_V2_REG_SYNC_READ: u8 = 0x84;
const RED_DEVIL_V2_REG_LED_BASE: u8 = 0x10;
const RED_DEVIL_V2_REG_LED_READ_BASE: u8 = 0x90;
const RED_DEVIL_V2_REG_ALL_LED_A: u8 = 0x30;
const RED_DEVIL_V2_REG_ALL_LED_B: u8 = 0x31;

const RED_DEVIL_V2_MAGIC_1: [u8; 3] = [0x01, 0x05, 0x00];
const RED_DEVIL_V2_MAGIC_2: [u8; 3] = [0x01, 0x32, 0x00];

const RED_DEVIL_V2_LED_COUNT: usize = 24;

const RED_DEVIL_V2_MODE_OFF: i32 = 0x00;
const RED_DEVIL_V2_MODE_CUSTOM: i32 = 0x01;
const RED_DEVIL_V2_MODE_BREATHING: i32 = 0x02;
const RED_DEVIL_V2_MODE_SECRET_RAINBOW: i32 = 0x03;
const RED_DEVIL_V2_MODE_RADIANCE: i32 = 0x04;
const RED_DEVIL_V2_MODE_DIFFUSE: i32 = 0x05;
const RED_DEVIL_V2_MODE_COLOR_SHIFT: i32 = 0x06;
const RED_DEVIL_V2_MODE_METEOR: i32 = 0x07;
const RED_DEVIL_V2_MODE_RIPPLE: i32 = 0x08;
const RED_DEVIL_V2_MODE_RAINBOW: i32 = 0x09;
const RED_DEVIL_V2_MODE_MB_SYNC: i32 = 0xFF;

pub struct PowerColorRedDevilV2Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    delay_enabled: bool,
    colors_copy: Vec<RgbColor>,
    state: ControllerState,
}

impl PowerColorRedDevilV2Controller {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        let magic = bus
            .read_i2c_block_data(addr, RED_DEVIL_V2_REG_MAGIC, 3)
            .ok()?;
        if magic.as_slice() != RED_DEVIL_V2_MAGIC_1 && magic.as_slice() != RED_DEVIL_V2_MAGIC_2 {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        Self::from_transport_with_delay(bus, addr, name, true)
    }

    pub fn from_transport_with_delay(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        delay_enabled: bool,
    ) -> Self {
        let mut modes = vec![
            Mode {
                name: "Off".into(),
                value: RED_DEVIL_V2_MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Custom".into(),
                value: RED_DEVIL_V2_MODE_CUSTOM,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: RED_DEVIL_V2_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Secret Rainbow".into(),
                value: RED_DEVIL_V2_MODE_SECRET_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Radiance".into(),
                value: RED_DEVIL_V2_MODE_RADIANCE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Diffuse".into(),
                value: RED_DEVIL_V2_MODE_DIFFUSE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Color Shift".into(),
                value: RED_DEVIL_V2_MODE_COLOR_SHIFT,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Meteor".into(),
                value: RED_DEVIL_V2_MODE_METEOR,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Ripple".into(),
                value: RED_DEVIL_V2_MODE_RIPPLE,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: RED_DEVIL_V2_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xFF,
                speed_max: 0x00,
                speed: 0x32,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Sync with motherboard".into(),
                value: RED_DEVIL_V2_MODE_MB_SYNC,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut active_mode = 0usize;
        if let Ok(d) = Self::read_block(&mut *bus, addr, RED_DEVIL_V2_REG_MODE + 0x80, delay_enabled) {
            if d.len() >= 3 {
                if let Some(pos) = modes.iter().position(|m| m.value == d[0] as i32) {
                    active_mode = pos;
                    modes[pos].brightness = d[1] as u32;
                    modes[pos].speed = d[2] as u32;
                }
            }
        }
        if let Ok(d) = Self::read_block(&mut *bus, addr, RED_DEVIL_V2_REG_SYNC_READ, delay_enabled) {
            if !d.is_empty() && d[0] == 1 {
                active_mode = modes.len() - 1;
            }
        }

        let mut zones = Vec::new();
        let mut leds = Vec::new();
        let zone_specs: &[(&str, ZoneType, u32, Option<MatrixMap>)] = &[
            ("Stripe 1", ZoneType::Linear, 3, None),
            ("Stripe 2", ZoneType::Linear, 3, None),
            (
                "Hellstone",
                ZoneType::Matrix,
                14,
                Some(MatrixMap {
                    height: 2,
                    width: 7,
                    map: vec![0, 1, 2, 3, 4, 5, 6, 13, 12, 11, 10, 9, 8, 7],
                }),
            ),
            ("Devil", ZoneType::Linear, 4, None),
        ];

        for (zname, ztype, count, matrix_map) in zone_specs {
            let start_idx = leds.len();
            zones.push(Zone {
                name: (*zname).into(),
                zone_type: *ztype,
                start_idx,
                leds_count: *count,
                leds_min: *count,
                leds_max: *count,
                matrix_map: matrix_map.clone(),
                ..Default::default()
            });
            for i in 1..=*count {
                leds.push(Led {
                    name: format!("{zname} {i}"),
                    value: (start_idx as u32) + i - 1,
                });
            }
        }

        let mut colors = Vec::with_capacity(RED_DEVIL_V2_LED_COUNT);
        for i in 0..RED_DEVIL_V2_LED_COUNT {
            let c = match Self::read_block(
                &mut *bus,
                addr,
                RED_DEVIL_V2_REG_LED_READ_BASE + i as u8,
                delay_enabled,
            ) {
                Ok(d) if d.len() >= 3 => RgbColor::from_rgb(d[0], d[1], d[2]),
                _ => RgbColor::BLACK,
            };
            colors.push(c);
        }
        let colors_copy = colors.clone();

        let state = ControllerState {
            name: name.to_string(),
            vendor: "PowerColor".into(),
            description: "PowerColor Red Devil V2 GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones,
            leds,
            colors,
            ..Default::default()
        };

        Self {
            bus,
            addr,
            delay_enabled,
            colors_copy,
            state,
        }
    }

    pub fn set_delay_enabled(&mut self, enabled: bool) {
        self.delay_enabled = enabled;
    }

    fn sleep_bus(&self) {
        if self.delay_enabled {
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn read_block(bus: &mut dyn I2cTransport, addr: u8, reg: u8, delay_enabled: bool) -> Result<Vec<u8>> {
        if delay_enabled {
            thread::sleep(Duration::from_millis(50));
        }
        bus.read_i2c_block_data(addr, reg, 3)
    }

    fn write_reg(&mut self, reg: u8, data: &[u8; 3]) -> Result<()> {
        self.sleep_bus();
        self.bus.write_block_data(self.addr, reg, data)
    }
}

impl RgbController for PowerColorRedDevilV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.colors.is_empty() {
            return Ok(());
        }
        let first = self.state.colors[0];
        let all_equal = self.state.colors.iter().all(|&c| c == first);
        if all_equal {
            let pkt = [first.r(), first.g(), first.b()];
            self.write_reg(RED_DEVIL_V2_REG_ALL_LED_A, &pkt)?;
            self.write_reg(RED_DEVIL_V2_REG_ALL_LED_B, &pkt)?;
        } else {
            for i in 0..self.state.colors.len() {
                if self.state.colors[i] != self.colors_copy[i] {
                    let c = self.state.colors[i];
                    self.write_reg(RED_DEVIL_V2_REG_LED_BASE + i as u8, &[c.r(), c.g(), c.b()])?;
                }
            }
        }
        self.colors_copy.clone_from(&self.state.colors);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if led_idx >= self.state.colors.len() {
            return Ok(());
        }
        let c = self.state.colors[led_idx];
        self.write_reg(
            RED_DEVIL_V2_REG_LED_BASE + led_idx as u8,
            &[c.r(), c.g(), c.b()],
        )?;
        self.colors_copy[led_idx] = c;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == RED_DEVIL_V2_MODE_MB_SYNC {
            self.write_reg(RED_DEVIL_V2_REG_SYNC, &[0x01, 0x01, 0x01])?;
        } else {
            self.write_reg(RED_DEVIL_V2_REG_SYNC, &[0x00, 0x00, 0x00])?;
            self.write_reg(
                RED_DEVIL_V2_REG_MODE,
                &[mode.value as u8, mode.brightness as u8, mode.speed as u8],
            )?;
        }
        Ok(())
    }
}

pub fn probe_powercolor_gpu_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry<TwoVersion>,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    if !is_amd_gpu_i2c_bus(bus_info) {
        return Vec::new();
    }
    match entry.variant {
        TwoVersion::V1 => {
            PowerColorRedDevilV1Controller::probe(bus, entry.i2c_addr, entry.pci_device, entry.name)
                .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
                .unwrap_or_default()
        }
        TwoVersion::V2 => PowerColorRedDevilV2Controller::probe(bus, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default(),
    }
}

pub fn detect_powercolor_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, POWERCOLOR_GPU_PCI_ENTRIES, probe_powercolor_gpu_entry)
}
