use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{PciGpuEntry, bus_port_id, detect_i2c_pci_entries, format_i2c_location};
use super::pci_tables::{PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES, PNY_LOVELACE_GPU_PCI_ENTRIES};

// ============================================================================
// PNY ARGB Epic-X (Blackwell)
// ============================================================================

const PNY_EPIC_X_ZONE_ARROW: u8 = 0x02;
const PNY_EPIC_X_ZONE_FRONT: u8 = 0x04;
const PNY_EPIC_X_ZONE_LOGO: u8 = 0x0F;

const PNY_EPIC_X_MODE_OFF: i32 = 0x00;
const PNY_EPIC_X_MODE_CYCLE: i32 = 0x03;
const PNY_EPIC_X_MODE_NEON: i32 = 0x04;
const PNY_EPIC_X_MODE_INFINITY: i32 = 0x07;
const PNY_EPIC_X_MODE_STREAMER: i32 = 0x08;
const PNY_EPIC_X_MODE_DIRECT: i32 = 0x09;
const PNY_EPIC_X_MODE_WAVE: i32 = 0x0A;

pub struct PnyArgbEpicXGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    large_variant: bool,
    zone_led_indices: Vec<u8>,
    state: ControllerState,
}

impl PnyArgbEpicXGpuController {
    pub fn from_transport(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        large_variant: bool,
    ) -> Self {
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: PNY_EPIC_X_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                brightness_min: 0x00,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: PNY_EPIC_X_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: PNY_EPIC_X_MODE_CYCLE,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0x0F,
                speed_max: 0x00,
                speed: 0x09,
                brightness_min: 0x00,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Neon".into(),
                value: PNY_EPIC_X_MODE_NEON,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0x5F,
                speed_max: 0x00,
                speed: 0x09,
                brightness_min: 0x00,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Infinity".into(),
                value: PNY_EPIC_X_MODE_INFINITY,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0x5F,
                speed_max: 0x00,
                speed: 0x09,
                brightness_min: 0x00,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Streamer".into(),
                value: PNY_EPIC_X_MODE_STREAMER,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0x5F,
                speed_max: 0x00,
                speed: 0x09,
                brightness_min: 0x00,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: PNY_EPIC_X_MODE_WAVE,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0x5F,
                speed_max: 0x00,
                speed: 0x09,
                brightness_min: 0x00,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
        ];

        let mut zones = Vec::new();
        let mut leds = Vec::new();
        let mut zone_led_indices = Vec::new();

        // Zone 1: Side Logo / Logo (4 LEDs mapped at front indices 20..24)
        let logo_name = if large_variant { "Side Logo" } else { "Logo" };
        zones.push(Zone {
            name: logo_name.into(),
            zone_type: ZoneType::Linear,
            start_idx: leds.len(),
            leds_count: 4,
            leds_min: 4,
            leds_max: 4,
            ..Default::default()
        });
        for i in 0..4u8 {
            leds.push(Led {
                name: format!("{logo_name} LED {}", i + 1),
                value: PNY_EPIC_X_ZONE_FRONT as u32,
            });
            zone_led_indices.push(20 + i);
        }

        // Zone 2: Front (20 LEDs)
        zones.push(Zone {
            name: "Front".into(),
            zone_type: ZoneType::Linear,
            start_idx: leds.len(),
            leds_count: 20,
            leds_min: 20,
            leds_max: 20,
            ..Default::default()
        });
        for i in 0..20u8 {
            leds.push(Led {
                name: format!("Front LED {}", i + 1),
                value: PNY_EPIC_X_ZONE_FRONT as u32,
            });
            zone_led_indices.push(i);
        }

        // Zone 3: Arrow (19 LEDs on 5080/5090 large variant, else 17 LEDs)
        let arrow_count: u8 = if large_variant { 19 } else { 17 };
        zones.push(Zone {
            name: "Arrow".into(),
            zone_type: ZoneType::Linear,
            start_idx: leds.len(),
            leds_count: arrow_count as u32,
            leds_min: arrow_count as u32,
            leds_max: arrow_count as u32,
            ..Default::default()
        });
        for i in 0..arrow_count {
            leds.push(Led {
                name: format!("Arrow LED {}", i + 1),
                value: PNY_EPIC_X_ZONE_ARROW as u32,
            });
            zone_led_indices.push(i);
        }

        // Zone 4 (large variant only): Rear Logo (1 LED)
        if large_variant {
            zones.push(Zone {
                name: "Rear Logo".into(),
                zone_type: ZoneType::Single,
                start_idx: leds.len(),
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            });
            leds.push(Led {
                name: "Rear Logo LED".into(),
                value: PNY_EPIC_X_ZONE_LOGO as u32,
            });
            zone_led_indices.push(0);
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "PNY".into(),
            description: "PNY ARGB Epic-X GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            ..Default::default()
        };
        state.setup_colors();

        Self {
            bus,
            addr,
            large_variant,
            zone_led_indices,
            state,
        }
    }

    fn set_zone_mode(
        &mut self,
        zone_reg: u8,
        mode: u8,
        speed: u8,
        brightness: u8,
        subcmd: u8,
        color: RgbColor,
    ) -> Result<()> {
        let data = [
            mode,
            brightness,
            speed,
            subcmd,
            color.r(),
            color.g(),
            color.b(),
        ];
        self.bus.write_block_data(self.addr, zone_reg, &data)
    }

    fn set_led_direct(&mut self, zone_reg: u8, led_idx: u8, mode: u8, color: RgbColor) -> Result<()> {
        let data = [mode, 0xFF, led_idx, 0x00, color.r(), color.g(), color.b()];
        self.bus.write_block_data(self.addr, zone_reg, &data)
    }

    pub fn probe_entry(
        bus_info: &I2cBusInfo,
        entry: &PciGpuEntry<bool>,
        bus: Box<dyn I2cTransport>,
    ) -> Vec<Box<dyn RgbController>> {
        if bus_port_id(bus_info) != Some(1) {
            return Vec::new();
        }
        vec![Box::new(Self::from_transport(
            bus,
            entry.i2c_addr,
            entry.name,
            entry.variant,
        ))]
    }
}

impl RgbController for PnyArgbEpicXGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for i in 0..self.state.leds.len() {
            let zone_reg = self.state.leds[i].value as u8;
            let led_idx = self.zone_led_indices[i];
            let color = self.state.colors[i];
            self.set_led_direct(zone_reg, led_idx, PNY_EPIC_X_MODE_DIRECT as u8, color)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let Some(zone) = self.state.zones.get(zone_idx).cloned() else {
            return Ok(());
        };
        let end = (zone.start_idx + zone.leds_count as usize).min(self.state.leds.len());
        for i in zone.start_idx..end {
            let zone_reg = self.state.leds[i].value as u8;
            let led_idx = self.zone_led_indices[i];
            let color = self.state.colors[i];
            self.set_led_direct(zone_reg, led_idx, PNY_EPIC_X_MODE_DIRECT as u8, color)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if led_idx >= self.state.leds.len() {
            return Ok(());
        }
        let zone_reg = self.state.leds[led_idx].value as u8;
        let zone_led = self.zone_led_indices[led_idx];
        let color = self.state.colors[led_idx];
        self.set_led_direct(zone_reg, zone_led, PNY_EPIC_X_MODE_DIRECT as u8, color)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let mode_val = mode.value as u8;
        let (speed, brightness) = if mode.color_mode == ModeColorMode::PerLed {
            (0u8, 0xFFu8)
        } else {
            (mode.speed as u8, mode.brightness as u8)
        };
        let color = if mode.color_mode == ModeColorMode::ModeSpecific {
            mode.colors.first().copied().unwrap_or(RgbColor::BLACK)
        } else {
            RgbColor::BLACK
        };

        self.set_zone_mode(PNY_EPIC_X_ZONE_FRONT, mode_val, speed, brightness, 0x00, color)?;
        self.set_zone_mode(PNY_EPIC_X_ZONE_ARROW, mode_val, speed, brightness, 0x00, color)?;
        if self.large_variant {
            self.set_zone_mode(PNY_EPIC_X_ZONE_LOGO, mode_val, speed, brightness, 0x00, color)?;
        }

        if mode.color_mode == ModeColorMode::PerLed {
            self.device_update_leds()?;
        }
        Ok(())
    }
}

pub fn detect_pny_argb_epic_x_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES, PnyArgbEpicXGpuController::probe_entry)
}

// ============================================================================
// PNY Lovelace (RTX 40xx)
// ============================================================================

const PNY_LOVELACE_REG_LIGHTING: u8 = 0x02;

const PNY_LOVELACE_MODE_OFF: i32 = 0x00;
const PNY_LOVELACE_MODE_BREATH: i32 = 0x02;
const PNY_LOVELACE_MODE_CYCLE: i32 = 0x03;
const PNY_LOVELACE_MODE_WAVE: i32 = 0x04;
const PNY_LOVELACE_MODE_FLASH: i32 = 0x05;
const PNY_LOVELACE_MODE_DIRECT: i32 = 0x06;

const PNY_LOVELACE_SPEED_MAX_CYCLE: u32 = 0xB2;
const PNY_LOVELACE_SPEED_MAX_BREATH: u32 = 0x19;
const PNY_LOVELACE_SPEED_MAX_WAVE: u32 = 0xBF;
const PNY_LOVELACE_SPEED_MAX_FLASH: u32 = 0x4D;

pub struct PnyLovelaceGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl PnyLovelaceGpuController {
    pub fn from_transport(bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: PNY_LOVELACE_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Cycle".into(),
                value: PNY_LOVELACE_MODE_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: PNY_LOVELACE_SPEED_MAX_CYCLE,
                speed: 0x89,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breath".into(),
                value: PNY_LOVELACE_MODE_BREATH,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: PNY_LOVELACE_SPEED_MAX_BREATH,
                speed: 0x09,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::WHITE],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: PNY_LOVELACE_MODE_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: PNY_LOVELACE_SPEED_MAX_WAVE,
                speed: 0x60,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Flash".into(),
                value: PNY_LOVELACE_MODE_FLASH,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: PNY_LOVELACE_SPEED_MAX_FLASH,
                speed: 0x27,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::WHITE],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: PNY_LOVELACE_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "PNY".into(),
            description: "PNY Lovelace GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "GPU Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 3,
                leds_min: 3,
                leds_max: 3,
                ..Default::default()
            }],
            leds: vec![
                Led {
                    name: "Fan LED".into(),
                    value: 0,
                },
                Led {
                    name: "Right LED".into(),
                    value: 1,
                },
                Led {
                    name: "Left LED".into(),
                    value: 2,
                },
            ],
            ..Default::default()
        };
        state.setup_colors();

        Self { bus, addr, state }
    }

    fn write_lighting(&mut self, data: &[u8; 7]) -> Result<()> {
        self.bus
            .write_block_data(self.addr, PNY_LOVELACE_REG_LIGHTING, data)
    }

    pub fn probe_entry(
        bus_info: &I2cBusInfo,
        entry: &PciGpuEntry<()>,
        bus: Box<dyn I2cTransport>,
    ) -> Vec<Box<dyn RgbController>> {
        if bus_port_id(bus_info) != Some(1) {
            return Vec::new();
        }
        vec![Box::new(Self::from_transport(bus, entry.i2c_addr, entry.name))]
    }
}

impl RgbController for PnyLovelaceGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        match mode.value {
            PNY_LOVELACE_MODE_OFF => {
                self.write_lighting(&[0x00; 7])?;
            }
            PNY_LOVELACE_MODE_DIRECT => {
                for i in 0..3usize {
                    let c = self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK);
                    self.write_lighting(&[0x06, 0xFF, i as u8, 0x00, c.r(), c.g(), c.b()])?;
                }
            }
            PNY_LOVELACE_MODE_CYCLE => {
                let speed = PNY_LOVELACE_SPEED_MAX_CYCLE.saturating_sub(mode.speed) as u8;
                self.write_lighting(&[0x03, mode.brightness as u8, speed, 0x00, 0xAA, 0x00, 0x00])?;
            }
            PNY_LOVELACE_MODE_BREATH => {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
                let speed = PNY_LOVELACE_SPEED_MAX_BREATH.saturating_sub(mode.speed) as u8;
                self.write_lighting(&[0x02, 0xFF, speed, 0x01, c.r(), c.g(), c.b()])?;
            }
            PNY_LOVELACE_MODE_WAVE => {
                let speed = PNY_LOVELACE_SPEED_MAX_WAVE.saturating_sub(mode.speed) as u8;
                self.write_lighting(&[0x04, mode.brightness as u8, speed, 0x00, 0xAA, 0x00, 0x00])?;
            }
            PNY_LOVELACE_MODE_FLASH => {
                let c = mode.colors.first().copied().unwrap_or(RgbColor::WHITE);
                let speed = PNY_LOVELACE_SPEED_MAX_FLASH.saturating_sub(mode.speed) as u8;
                self.write_lighting(&[0x05, mode.brightness as u8, speed, 0x00, c.r(), c.g(), c.b()])?;
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn detect_pny_lovelace_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, PNY_LOVELACE_GPU_PCI_ENTRIES, PnyLovelaceGpuController::probe_entry)
}
