use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, SettingsManager, Zone,
    ZoneType,
};
use std::time::{Duration, Instant};

use super::common::{
    PciGpuEntry, bus_port_id, detect_i2c_pci_entries, format_i2c_location, is_amd_gpu_i2c_bus,
};
use super::pci_ids::*;
use super::pci_tables::{MSI_GPU_PCI_ENTRIES, TwoVersion};

const MSI_SPEED_VALUES: [u8; 3] = [0x04, 0x02, 0x01];

// ============================================================================
// MSI GPU V1
// ============================================================================

const MSI_V1_REG_UNKNOWN: u8 = 0x26;
const MSI_V1_REG_R2: u8 = 0x27;
const MSI_V1_REG_G2: u8 = 0x28;
const MSI_V1_REG_B2: u8 = 0x29;
const MSI_V1_REG_R3: u8 = 0x2A;
const MSI_V1_REG_G3: u8 = 0x2B;
const MSI_V1_REG_B3: u8 = 0x2C;
const MSI_V1_REG_R1: u8 = 0x30;
const MSI_V1_REG_G1: u8 = 0x31;
const MSI_V1_REG_B1: u8 = 0x32;
const MSI_V1_REG_BRIGHTNESS: u8 = 0x36;
const MSI_V1_REG_SPEED: u8 = 0x38;
const MSI_V1_REG_MODE: u8 = 0x22;
const MSI_V1_REG_SAVE: u8 = 0x3F;

const MSI_V1_BRIGHTNESS_MIN: u32 = 0;
const MSI_V1_BRIGHTNESS_MAX: u32 = 5;
const MSI_V1_BRIGHTNESS_MULTI: u32 = 20;

const MSI_V1_MODE_OFF: i32 = 0x01;
const MSI_V1_MODE_FLASHING: i32 = 0x02;
const MSI_V1_MODE_DOUBLEFLASHING: i32 = 0x03;
const MSI_V1_MODE_BREATHING: i32 = 0x04;
const MSI_V1_MODE_PATROLLING: i32 = 0x05;
const MSI_V1_MODE_STREAMING: i32 = 0x06;
const MSI_V1_MODE_MAGIC: i32 = 0x07;
const MSI_V1_MODE_RAINBOW: i32 = 0x08;
const MSI_V1_MODE_FLOWING: i32 = 0x09;
const MSI_V1_MODE_RHYTHM: i32 = 0x0B;
const MSI_V1_MODE_STACK: i32 = 0x0D;
const MSI_V1_MODE_WHIRLING: i32 = 0x0F;
const MSI_V1_MODE_TWISTING: i32 = 0x11;
const MSI_V1_MODE_STATIC: i32 = 0x13;
const MSI_V1_MODE_FADEIN: i32 = 0x14;
const MSI_V1_MODE_LIGHTNING: i32 = 0x15;
const MSI_V1_MODE_METEOR: i32 = 0x16;
const MSI_V1_MODE_RAINDROP: i32 = 0x1A;
const MSI_V1_MODE_LAMINATING: i32 = 0x1D;
const MSI_V1_MODE_WAVE: i32 = 0x1F;

pub struct MsiGpuV1Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    last_commit: Option<Instant>,
    rate_limit_enabled: bool,
    state: ControllerState,
}

impl MsiGpuV1Controller {
    pub fn probe(
        bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        let nv_ok = bus_info.pci_vendor != NVIDIA_VEN || bus_port_id(bus_info) == Some(1);
        let amd_ok = bus_info.pci_vendor != AMD_GPU_VEN || is_amd_gpu_i2c_bus(bus_info);
        if !(nv_ok && amd_ok) {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mk_speed_brt = |mname: &str, value: i32, cm: ModeColorMode| {
            let mut flags = ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::MANUAL_SAVE;
            if cm == ModeColorMode::PerLed {
                flags |= ModeFlags::HAS_PER_LED_COLOR;
            }
            Mode {
                name: mname.into(),
                value,
                flags,
                speed_min: 0,
                speed_max: 2,
                speed: 1,
                brightness_min: MSI_V1_BRIGHTNESS_MIN,
                brightness_max: MSI_V1_BRIGHTNESS_MAX,
                brightness: MSI_V1_BRIGHTNESS_MAX,
                color_mode: cm,
                ..Default::default()
            }
        };

        let mut modes = vec![
            Mode {
                name: "Direct".into(),
                value: MSI_V1_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                brightness_min: MSI_V1_BRIGHTNESS_MIN,
                brightness_max: MSI_V1_BRIGHTNESS_MAX,
                brightness: MSI_V1_BRIGHTNESS_MAX,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            mk_speed_brt("Rainbow", MSI_V1_MODE_RAINBOW, ModeColorMode::None),
            mk_speed_brt("Raindrop", MSI_V1_MODE_RAINDROP, ModeColorMode::PerLed),
            mk_speed_brt("Magic", MSI_V1_MODE_MAGIC, ModeColorMode::None),
            mk_speed_brt("Patrolling", MSI_V1_MODE_PATROLLING, ModeColorMode::PerLed),
            mk_speed_brt("Streaming", MSI_V1_MODE_STREAMING, ModeColorMode::None),
            mk_speed_brt("Lightning", MSI_V1_MODE_LIGHTNING, ModeColorMode::None),
            mk_speed_brt("Wave", MSI_V1_MODE_WAVE, ModeColorMode::PerLed),
            mk_speed_brt("Meteor", MSI_V1_MODE_METEOR, ModeColorMode::PerLed),
            mk_speed_brt("Stack", MSI_V1_MODE_STACK, ModeColorMode::PerLed),
            mk_speed_brt("Rhythm", MSI_V1_MODE_RHYTHM, ModeColorMode::PerLed),
            mk_speed_brt("Flowing", MSI_V1_MODE_FLOWING, ModeColorMode::PerLed),
            mk_speed_brt("Whirling", MSI_V1_MODE_WHIRLING, ModeColorMode::PerLed),
            mk_speed_brt("Twisting", MSI_V1_MODE_TWISTING, ModeColorMode::PerLed),
            mk_speed_brt("Laminating", MSI_V1_MODE_LAMINATING, ModeColorMode::PerLed),
            mk_speed_brt("Fadein", MSI_V1_MODE_FADEIN, ModeColorMode::PerLed),
            mk_speed_brt("Breathing", MSI_V1_MODE_BREATHING, ModeColorMode::PerLed),
            mk_speed_brt("Flashing", MSI_V1_MODE_FLASHING, ModeColorMode::PerLed),
            mk_speed_brt(
                "Doubleflashing",
                MSI_V1_MODE_DOUBLEFLASHING,
                ModeColorMode::PerLed,
            ),
            Mode {
                name: "Off".into(),
                value: MSI_V1_MODE_OFF,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let dev_mode = bus
            .read_byte_data(addr, MSI_V1_REG_MODE)
            .map(|m| m as i32)
            .unwrap_or(MSI_V1_MODE_STATIC);
        let active_mode = modes.iter().position(|m| m.value == dev_mode).unwrap_or(0);
        let raw_speed = bus.read_byte_data(addr, MSI_V1_REG_SPEED).unwrap_or(0);
        let speed_idx = MSI_SPEED_VALUES
            .iter()
            .position(|&v| v == raw_speed)
            .unwrap_or(0) as u32;
        let brt = bus
            .read_byte_data(addr, MSI_V1_REG_BRIGHTNESS)
            .map(|v| (v as u32) / MSI_V1_BRIGHTNESS_MULTI)
            .unwrap_or(MSI_V1_BRIGHTNESS_MAX);
        if modes[active_mode].flags.contains(ModeFlags::HAS_SPEED) {
            modes[active_mode].speed = speed_idx;
        }
        if modes[active_mode].flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            modes[active_mode].brightness = brt.min(MSI_V1_BRIGHTNESS_MAX);
        }

        let c1 = RgbColor::from_rgb(
            bus.read_byte_data(addr, MSI_V1_REG_R1).unwrap_or(0),
            bus.read_byte_data(addr, MSI_V1_REG_G1).unwrap_or(0),
            bus.read_byte_data(addr, MSI_V1_REG_B1).unwrap_or(0),
        );
        let c2 = RgbColor::from_rgb(
            bus.read_byte_data(addr, MSI_V1_REG_R2).unwrap_or(0),
            bus.read_byte_data(addr, MSI_V1_REG_G2).unwrap_or(0),
            bus.read_byte_data(addr, MSI_V1_REG_B2).unwrap_or(0),
        );
        let c3 = RgbColor::from_rgb(
            bus.read_byte_data(addr, MSI_V1_REG_R3).unwrap_or(0),
            bus.read_byte_data(addr, MSI_V1_REG_G3).unwrap_or(0),
            bus.read_byte_data(addr, MSI_V1_REG_B3).unwrap_or(0),
        );

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "MSI".into(),
            description: name.to_string(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "GPU".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 3,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![
                Led {
                    name: "Color 1".into(),
                    value: 0,
                },
                Led {
                    name: "Color 2".into(),
                    value: 1,
                },
                Led {
                    name: "Color 3".into(),
                    value: 2,
                },
            ],
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        state.colors[0] = c1;
        state.colors[1] = c2;
        state.colors[2] = c3;

        Self {
            bus,
            addr,
            last_commit: None,
            rate_limit_enabled: true,
            state,
        }
    }

    pub fn set_rate_limit_enabled(&mut self, enabled: bool) {
        self.rate_limit_enabled = enabled;
    }

    fn time_to_send(&self) -> bool {
        if !self.rate_limit_enabled {
            return true;
        }
        match self.last_commit {
            None => true,
            Some(prev) => prev.elapsed() > Duration::from_millis(33),
        }
    }

    fn write_rgb1(&mut self, c: RgbColor) -> Result<()> {
        self.bus.write_byte_data(self.addr, MSI_V1_REG_R1, c.r())?;
        self.bus.write_byte_data(self.addr, MSI_V1_REG_G1, c.g())?;
        self.bus.write_byte_data(self.addr, MSI_V1_REG_B1, c.b())
    }

    fn write_rgb2(&mut self, c: RgbColor) -> Result<()> {
        self.bus.write_byte_data(self.addr, MSI_V1_REG_R2, c.r())?;
        self.bus.write_byte_data(self.addr, MSI_V1_REG_G2, c.g())?;
        self.bus.write_byte_data(self.addr, MSI_V1_REG_B2, c.b())
    }

    fn write_rgb3(&mut self, c: RgbColor) -> Result<()> {
        self.bus.write_byte_data(self.addr, MSI_V1_REG_R3, c.r())?;
        self.bus.write_byte_data(self.addr, MSI_V1_REG_G3, c.g())?;
        self.bus.write_byte_data(self.addr, MSI_V1_REG_B3, c.b())
    }
}

impl RgbController for MsiGpuV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if !self.time_to_send() {
            return Ok(());
        }
        self.bus
            .write_byte_data(self.addr, MSI_V1_REG_UNKNOWN, 0x00)?;
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MSI_V1_MODE_STATIC);
        if mode_val == MSI_V1_MODE_FADEIN {
            let c2 = self.state.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
            let c3 = self.state.colors.get(2).copied().unwrap_or(RgbColor::BLACK);
            self.write_rgb2(c2)?;
            self.write_rgb3(c3)?;
        } else {
            let c1 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
            self.write_rgb1(c1)?;
        }
        self.last_commit = Some(Instant::now());
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(m) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if m.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            self.bus.write_byte_data(
                self.addr,
                MSI_V1_REG_BRIGHTNESS,
                (m.brightness * MSI_V1_BRIGHTNESS_MULTI) as u8,
            )?;
        }
        if m.flags.contains(ModeFlags::HAS_SPEED) {
            let sp = MSI_SPEED_VALUES
                .get(m.speed as usize)
                .copied()
                .unwrap_or(MSI_SPEED_VALUES[1]);
            self.bus.write_byte_data(self.addr, MSI_V1_REG_SPEED, sp)?;
        }
        self.bus
            .write_byte_data(self.addr, MSI_V1_REG_MODE, m.value as u8)
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.bus.write_byte_data(self.addr, MSI_V1_REG_SAVE, 0x01)
    }
}

// ============================================================================
// MSI GPU V2 (ITE9)
// ============================================================================

const MSI_V2_BRIGHTNESS_MIN: u32 = 1;
const MSI_V2_BRIGHTNESS_MAX: u32 = 5;
const MSI_V2_BRIGHTNESS_MULTI: u32 = 20;

const MSI_V2_REG_MODE: u8 = 0x22;
const MSI_V2_REG_BLOCK1: u8 = 0x27;
const MSI_V2_REG_BLOCK2: u8 = 0x28;
const MSI_V2_REG_BLOCK3: u8 = 0x29;
const MSI_V2_REG_UNKNOWN: u8 = 0x2E;
const MSI_V2_REG_R1: u8 = 0x30;
const MSI_V2_REG_G1: u8 = 0x31;
const MSI_V2_REG_B1: u8 = 0x32;
const MSI_V2_REG_BRIGHTNESS: u8 = 0x36;
const MSI_V2_REG_SPEED: u8 = 0x38;
const MSI_V2_REG_SAVE: u8 = 0x3F;
const MSI_V2_REG_CONTROL: u8 = 0x46;

const MSI_V2_CONTROL_DIR_RIGHT: u8 = 0x00;
const MSI_V2_CONTROL_DIR_LEFT: u8 = 0x02;
const MSI_V2_CONTROL_NON_RGBMODE: u8 = 0x01;

const MSI_V2_MODE_IDLE: u8 = 0x1C;
const MSI_V2_MODE_OFF: i32 = 0x01;
const MSI_V2_MODE_FLASHING: i32 = 0x02;
const MSI_V2_MODE_DOUBLEFLASHING: i32 = 0x03;
const MSI_V2_MODE_BREATHING: i32 = 0x04;
const MSI_V2_MODE_PATROLLING: i32 = 0x05;
const MSI_V2_MODE_STREAMING: i32 = 0x06;
const MSI_V2_MODE_MAGIC: i32 = 0x07;
const MSI_V2_MODE_RAINBOW: i32 = 0x08;
const MSI_V2_MODE_FLOWING: i32 = 0x09;
const MSI_V2_MODE_RHYTHM_COLOR: i32 = 0x0B;
const MSI_V2_MODE_RHYTHM: i32 = 0x0C;
const MSI_V2_MODE_STACK: i32 = 0x0D;
const MSI_V2_MODE_WHIRLING: i32 = 0x0F;
const MSI_V2_MODE_TWISTING: i32 = 0x11;
const MSI_V2_MODE_STATIC: i32 = 0x13;
const MSI_V2_MODE_FADEIN: i32 = 0x14;
const MSI_V2_MODE_LIGHTNING: i32 = 0x15;
const MSI_V2_MODE_METEOR: i32 = 0x16;
const MSI_V2_MODE_MARQUEE: i32 = 0x18;
const MSI_V2_MODE_LAMINATING: i32 = 0x1D;
const MSI_V2_MODE_ARROW: i32 = 0x21;

pub struct MsiGpuV2Controller {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    rainbow_variants: bool,
    delay_enabled: bool,
    state: ControllerState,
}

impl MsiGpuV2Controller {
    pub fn probe(
        bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_info.pci_vendor == NVIDIA_VEN && bus_port_id(bus_info) != Some(1) {
            return None;
        }
        Some(Self::from_transport(
            bus,
            addr,
            name,
            bus_info.pci_device,
            bus_info.pci_subsystem_device,
        ))
    }

    pub fn from_transport(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        pci_device: u16,
        pci_subsystem_device: u16,
    ) -> Self {
        let mk = |mname: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, n_colors: usize| {
            Mode {
                name: mname.into(),
                value,
                flags,
                speed_min: 0,
                speed_max: 2,
                speed: 1,
                brightness_min: MSI_V2_BRIGHTNESS_MIN,
                brightness_max: MSI_V2_BRIGHTNESS_MAX,
                brightness: MSI_V2_BRIGHTNESS_MAX,
                color_mode: cm,
                colors_min: if n_colors > 0 { 1 } else { 0 },
                colors_max: n_colors as u32,
                colors: vec![RgbColor::BLACK; n_colors],
                ..Default::default()
            }
        };

        let mut modes = vec![
            mk(
                "Off",
                MSI_V2_MODE_OFF,
                ModeFlags::MANUAL_SAVE,
                ModeColorMode::None,
                0,
            ),
            mk(
                "Direct",
                MSI_V2_MODE_STATIC,
                ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Rainbow Wave",
                MSI_V2_MODE_RAINBOW,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::Random,
                0,
            ),
            mk(
                "Magic",
                MSI_V2_MODE_MAGIC,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::Random,
                0,
            ),
            mk(
                "Color Cycle",
                MSI_V2_MODE_MAGIC,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                3,
            ),
            mk(
                "Patrolling",
                MSI_V2_MODE_PATROLLING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Streaming",
                MSI_V2_MODE_STREAMING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::Random,
                0,
            ),
            mk(
                "Lightning",
                MSI_V2_MODE_LIGHTNING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::Random,
                0,
            ),
            mk(
                "Wave",
                MSI_V2_MODE_RAINBOW,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                3,
            ),
            mk(
                "Meteor",
                MSI_V2_MODE_METEOR,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
        ];

        let skip_stack_rhythm = matches!(
            (pci_device, pci_subsystem_device),
            (
                NVIDIA_RTX4060TI_16G_DEV,
                MSI_RTX4060TI_GAMING_X_16G_SLIM_WHITE_SUB_DEV
            ) | (NVIDIA_RTX4070S_DEV, MSI_RTX4070S_GAMING_X_SLIM_SUB_DEV)
                | (
                    NVIDIA_RTX4070TIS_DEV,
                    MSI_RTX4070TI_GAMING_X_TRIO_WHITE_SUB_DEV
                )
                | (NVIDIA_RTX4080S_DEV, MSI_RTX4080S_GAMING_X_TRIO_SUB_DEV)
                | (
                    NVIDIA_RTX4080_DEV,
                    MSI_RTX4080S_GAMING_X_SLIM_WHITE_SUB_DEV
                )
                | (
                    NVIDIA_RTX4080S_DEV,
                    MSI_RTX4080S_GAMING_X_SLIM_WHITE_SUB_DEV
                )
        );
        if !skip_stack_rhythm {
            modes.push(mk(
                "Stack",
                MSI_V2_MODE_STACK,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ));
            modes.push(mk(
                "Rhythm",
                MSI_V2_MODE_RHYTHM,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ));
        }

        modes.push(mk(
            "Flowing",
            MSI_V2_MODE_FLOWING,
            ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
            0,
        ));
        modes.push(mk(
            "Whirling",
            MSI_V2_MODE_WHIRLING,
            ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
            0,
        ));
        modes.push(mk(
            "Fade In",
            MSI_V2_MODE_FADEIN,
            ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::MANUAL_SAVE,
            ModeColorMode::ModeSpecific,
            2,
        ));
        modes.push(mk(
            "Breathing",
            MSI_V2_MODE_BREATHING,
            ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::MANUAL_SAVE,
            ModeColorMode::ModeSpecific,
            2,
        ));
        modes.push(mk(
            "Flashing",
            MSI_V2_MODE_FLASHING,
            ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
            0,
        ));
        modes.push(mk(
            "Double Flashing",
            MSI_V2_MODE_DOUBLEFLASHING,
            ModeFlags::HAS_SPEED
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::HAS_PER_LED_COLOR
                | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
            0,
        ));

        let rainbow_variants = matches!(
            pci_device,
            NVIDIA_RTX5060_DEV
                | NVIDIA_RTX5060TI_DEV
                | NVIDIA_RTX5070_DEV
                | NVIDIA_RTX5070TI_DEV
                | NVIDIA_RTX5080_DEV
                | NVIDIA_RTX5090_DEV
                | NVIDIA_RTX5090D_DEV
                | NVIDIA_RTX5090D_V2_DEV
        );

        if rainbow_variants {
            for m in &mut modes {
                match m.value {
                    MSI_V2_MODE_RHYTHM => {
                        m.value = MSI_V2_MODE_RHYTHM_COLOR;
                        m.flags |= ModeFlags::HAS_RANDOM_COLOR;
                        m.color_mode = ModeColorMode::Random;
                    }
                    MSI_V2_MODE_FLOWING
                    | MSI_V2_MODE_WHIRLING
                    | MSI_V2_MODE_STACK
                    | MSI_V2_MODE_METEOR => {
                        m.flags |= ModeFlags::HAS_RANDOM_COLOR;
                    }
                    _ => {}
                }
            }
            modes.push(mk(
                "Twisting",
                MSI_V2_MODE_TWISTING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ));
            modes.push(mk(
                "Laminating",
                MSI_V2_MODE_LAMINATING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ));
            modes.push(mk(
                "Marquee",
                MSI_V2_MODE_MARQUEE,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ));
            modes.push(mk(
                "Arrow",
                MSI_V2_MODE_ARROW,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                2,
            ));
        }

        for m in &mut modes {
            if m.color_mode == ModeColorMode::ModeSpecific {
                if m.colors.len() > 2 {
                    m.colors[2] = RgbColor::BLUE;
                }
                if m.colors.len() > 1 {
                    m.colors[1] = RgbColor::GREEN;
                }
                if !m.colors.is_empty() {
                    m.colors[0] = RgbColor::RED;
                }
            }
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "MSI".into(),
            description: "MSI GPU V2 Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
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
                name: "Color".into(),
                value: 0,
            }],
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();
        state.colors[0] = RgbColor::RED;

        Self {
            bus,
            addr,
            rainbow_variants,
            delay_enabled: true,
            state,
        }
    }

    pub fn set_delay_enabled(&mut self, enabled: bool) {
        self.delay_enabled = enabled;
    }

    fn reg_write(&mut self, reg: u8, val: u8) -> Result<()> {
        self.bus.write_byte_data(self.addr, reg, val)?;
        if self.delay_enabled {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    fn block_write(&mut self, reg: u8, data: &[u8]) -> Result<()> {
        self.bus.write_block_data(self.addr, reg, data)?;
        if self.delay_enabled {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    fn set_rgb1(&mut self, c: RgbColor) -> Result<()> {
        self.reg_write(MSI_V2_REG_R1, c.r())?;
        self.reg_write(MSI_V2_REG_G1, c.g())?;
        self.reg_write(MSI_V2_REG_B1, c.b())
    }

    fn set_rgb_block(&mut self, reg: u8, c: RgbColor) -> Result<()> {
        self.block_write(reg, &[c.b(), c.g(), c.r()])
    }
}

impl RgbController for MsiGpuV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(m) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let c0 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mc0 = m.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mc1 = m.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        let mc2 = m.colors.get(2).copied().unwrap_or(RgbColor::BLACK);

        match m.value {
            MSI_V2_MODE_RAINBOW => {
                let dir_byte = if m.direction == ModeDirection::Left {
                    MSI_V2_CONTROL_DIR_LEFT
                } else {
                    MSI_V2_CONTROL_DIR_RIGHT
                };
                if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                    self.reg_write(
                        MSI_V2_REG_CONTROL,
                        dir_byte | MSI_V2_CONTROL_NON_RGBMODE,
                    )?;
                    self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                    self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                    self.set_rgb_block(MSI_V2_REG_BLOCK1, mc0)?;
                    self.set_rgb_block(MSI_V2_REG_BLOCK2, mc1)?;
                    self.set_rgb_block(MSI_V2_REG_BLOCK3, mc2)?;
                } else {
                    self.reg_write(MSI_V2_REG_CONTROL, dir_byte)?;
                    self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                    self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                }
            }
            MSI_V2_MODE_MAGIC => {
                if m.flags.contains(ModeFlags::HAS_MODE_SPECIFIC_COLOR) {
                    self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                    self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                    self.reg_write(MSI_V2_REG_CONTROL, MSI_V2_CONTROL_NON_RGBMODE)?;
                    self.set_rgb_block(MSI_V2_REG_BLOCK1, mc0)?;
                    self.set_rgb_block(MSI_V2_REG_BLOCK2, mc1)?;
                    self.set_rgb_block(MSI_V2_REG_BLOCK3, mc2)?;
                } else {
                    self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                    self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                    self.reg_write(MSI_V2_REG_CONTROL, MSI_V2_CONTROL_DIR_RIGHT)?;
                }
            }
            MSI_V2_MODE_BREATHING | MSI_V2_MODE_FADEIN | MSI_V2_MODE_ARROW => {
                self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                self.set_rgb_block(MSI_V2_REG_BLOCK1, mc0)?;
                self.set_rgb_block(MSI_V2_REG_BLOCK2, mc1)?;
            }
            MSI_V2_MODE_FLOWING
            | MSI_V2_MODE_WHIRLING
            | MSI_V2_MODE_PATROLLING
            | MSI_V2_MODE_FLASHING
            | MSI_V2_MODE_DOUBLEFLASHING
            | MSI_V2_MODE_STATIC
            | MSI_V2_MODE_RHYTHM
            | MSI_V2_MODE_STACK
            | MSI_V2_MODE_METEOR => {
                self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                self.set_rgb1(c0)?;
            }
            MSI_V2_MODE_TWISTING
            | MSI_V2_MODE_LAMINATING
            | MSI_V2_MODE_MARQUEE
            | MSI_V2_MODE_RHYTHM_COLOR => {
                self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                self.set_rgb_block(MSI_V2_REG_BLOCK1, c0)?;
            }
            MSI_V2_MODE_STREAMING | MSI_V2_MODE_LIGHTNING | MSI_V2_MODE_OFF => {
                self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
            }
            _ => {
                self.reg_write(MSI_V2_REG_UNKNOWN, 0x00)?;
                self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_IDLE)?;
                self.reg_write(MSI_V2_REG_MODE, MSI_V2_MODE_OFF as u8)?;
            }
        }

        if m.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            self.reg_write(
                MSI_V2_REG_BRIGHTNESS,
                (MSI_V2_BRIGHTNESS_MULTI * m.brightness) as u8,
            )?;
            if m.flags.contains(ModeFlags::HAS_SPEED) {
                let sp = MSI_SPEED_VALUES
                    .get(m.speed as usize)
                    .copied()
                    .unwrap_or(MSI_SPEED_VALUES[1]);
                self.reg_write(MSI_V2_REG_SPEED, sp)?;
            }
        }

        let final_mode = if self.rainbow_variants
            && m.flags.contains(ModeFlags::HAS_PER_LED_COLOR)
            && m.flags.contains(ModeFlags::HAS_RANDOM_COLOR)
            && m.color_mode == ModeColorMode::Random
        {
            (m.value + 1) as u8
        } else {
            m.value as u8
        };
        self.reg_write(MSI_V2_REG_MODE, final_mode)
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.reg_write(MSI_V2_REG_SAVE, 0x00)
    }
}

pub fn probe_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry<TwoVersion>,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    match entry.variant {
        TwoVersion::V1 => MsiGpuV1Controller::probe(bus, bus_info, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default(),
        TwoVersion::V2 => MsiGpuV2Controller::probe(bus, bus_info, entry.i2c_addr, entry.name)
            .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
            .unwrap_or_default(),
    }
}

pub fn detect_msi_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, MSI_GPU_PCI_ENTRIES, probe_entry)
}
