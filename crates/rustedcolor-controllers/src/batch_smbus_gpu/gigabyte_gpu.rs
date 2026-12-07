use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{PciGpuEntry, detect_i2c_pci_entries, format_i2c_location, is_amd_gpu_i2c_bus};
use super::pci_ids::AMD_GPU_VEN;
use super::pci_tables::{
    GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES, GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES,
    GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES, GigabyteBlackwellLayout,
};

// ============================================================================
// 1. Gigabyte RGB Fusion GPU (V1)
// ============================================================================

const FUSION_REG_COLOR: u8 = 0x40;
const FUSION_REG_MODE: u8 = 0x88;
const FUSION_REG_SAVE: u8 = 0xAA;

const FUSION_MODE_STATIC: i32 = 0x01;
const FUSION_MODE_BREATHING: i32 = 0x02;
const FUSION_MODE_FLASHING: i32 = 0x04;
const FUSION_MODE_DUAL_FLASHING: i32 = 0x08;
const FUSION_MODE_COLOR_CYCLE: i32 = 0x10;
const FUSION_MODE_SPECTRUM_CYCLE: i32 = 0x11;

const FUSION_SPEED_SLOWEST: u32 = 0x00;
const FUSION_SPEED_NORMAL: u32 = 0x05;
const FUSION_SPEED_FASTEST: u32 = 0x09;
const FUSION_BRIGHTNESS_MIN: u32 = 0x00;
const FUSION_BRIGHTNESS_MAX: u32 = 0x63;

pub struct GigabyteRgbFusionGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl GigabyteRgbFusionGpuController {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Option<Self> {
        bus.write_byte(addr, 0xAB).ok()?;
        let _ = bus.write_byte(addr, 0x00);
        let _ = bus.write_byte(addr, 0x00);
        let _ = bus.write_byte(addr, 0x00);
        if addr == 0x62 {
            let _ = bus.write_byte(addr, 0x00);
            let _ = bus.write_byte(addr, 0x00);
            let _ = bus.write_byte(addr, 0x00);
            let _ = bus.write_byte(addr, 0x00);
        }

        let b0 = bus.read_byte(addr).ok();
        let b1 = bus.read_byte(addr).ok();
        let _ = bus.read_byte(addr);
        let _ = bus.read_byte(addr);

        let pass = if addr == 0x48 {
            true
        } else {
            b0 == Some(0xAB) && matches!(b1, Some(0x10 | 0x11 | 0x12 | 0x14))
        };

        if !pass {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mk = |mname: &str, value: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
            name: mname.into(),
            value,
            flags,
            speed_min: if flags.contains(ModeFlags::HAS_SPEED) {
                FUSION_SPEED_SLOWEST
            } else {
                0
            },
            speed_max: if flags.contains(ModeFlags::HAS_SPEED) {
                FUSION_SPEED_FASTEST
            } else {
                0
            },
            speed: if flags.contains(ModeFlags::HAS_SPEED) {
                FUSION_SPEED_NORMAL
            } else {
                0
            },
            color_mode: cm,
            brightness_min: FUSION_BRIGHTNESS_MIN,
            brightness_max: FUSION_BRIGHTNESS_MAX,
            brightness: FUSION_BRIGHTNESS_MAX,
            ..Default::default()
        };

        let modes = vec![
            mk(
                "Direct",
                FUSION_MODE_STATIC,
                ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
            ),
            mk(
                "Breathing",
                FUSION_MODE_BREATHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
            ),
            mk(
                "Flashing",
                FUSION_MODE_FLASHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
            ),
            mk(
                "Dual Flashing",
                FUSION_MODE_DUAL_FLASHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
            ),
            mk(
                "Color Cycle",
                FUSION_MODE_COLOR_CYCLE,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                ModeColorMode::None,
            ),
            mk(
                "Spectrum Cycle",
                FUSION_MODE_SPECTRUM_CYCLE,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                ModeColorMode::None,
            ),
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Gigabyte".into(),
            description: "RGB Fusion GPU Device".into(),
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

        Self { bus, addr, state }
    }

    fn write_4(&mut self, b0: u8, b1: u8, b2: u8, b3: u8) -> Result<()> {
        self.bus.write_byte(self.addr, b0)?;
        self.bus.write_byte(self.addr, b1)?;
        self.bus.write_byte(self.addr, b2)?;
        self.bus.write_byte(self.addr, b3)?;
        if self.addr == 0x62 {
            for _ in 0..4 {
                self.bus.write_byte(self.addr, 0x00)?;
            }
        }
        Ok(())
    }
}

impl RgbController for GigabyteRgbFusionGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return Ok(());
        };
        if mode.color_mode == ModeColorMode::None {
            return Ok(());
        }
        if let Some(&c) = self.state.colors.first() {
            self.write_4(FUSION_REG_COLOR, c.r(), c.g(), c.b())?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        if let Some(m) = self.state.modes.get(self.state.active_mode).cloned() {
            self.write_4(
                FUSION_REG_MODE,
                m.value as u8,
                m.speed as u8,
                m.brightness as u8,
            )?;
        }
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.device_update_mode()?;
        self.write_4(FUSION_REG_SAVE, 0x00, 0x00, 0x00)
    }
}

pub fn probe_fusion_entry(
    _bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    GigabyteRgbFusionGpuController::probe(bus, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_gigabyte_rgb_fusion_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES,
        probe_fusion_entry,
    )
}

// ============================================================================
// 2. Gigabyte RGB Fusion 2 GPU
// ============================================================================

const FUSION2_NUM_ZONES: usize = 5;
const FUSION2_REG_COLOR: u8 = 0x40;
const FUSION2_REG_MODE: u8 = 0x88;
const FUSION2_REG_COLOR_LEFT_MID: u8 = 0xB0;
const FUSION2_REG_COLOR_RIGHT: u8 = 0xB1;

const FUSION2_MODE_STATIC: i32 = 0x01;
const FUSION2_MODE_BREATHING: i32 = 0x02;
const FUSION2_MODE_COLOR_CYCLE: i32 = 0x03;
const FUSION2_MODE_FLASHING: i32 = 0x04;
const FUSION2_MODE_GRADIENT: i32 = 0x05;
const FUSION2_MODE_COLOR_SHIFT: i32 = 0x06;
const FUSION2_MODE_WAVE: i32 = 0x07;
const FUSION2_MODE_DUAL_FLASHING: i32 = 0x08;
const FUSION2_MODE_TRICOLOR: i32 = 0x0B;

const FUSION2_SPEED_SLOWEST: u32 = 0x00;
const FUSION2_SPEED_NORMAL: u32 = 0x02;
const FUSION2_SPEED_FASTEST: u32 = 0x05;
const FUSION2_BRIGHTNESS_MIN: u32 = 0x00;
const FUSION2_BRIGHTNESS_MAX: u32 = 0x63;

pub struct GigabyteRgbFusion2GpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    zone_color: [RgbColor; 4],
    state: ControllerState,
}

impl GigabyteRgbFusion2GpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_info.pci_vendor == AMD_GPU_VEN && !is_amd_gpu_i2c_bus(bus_info) {
            return None;
        }
        let pkt = [0xAB, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let _ = bus.i2c_write_raw(addr, &pkt);
        let mut rdata = [0u8; 4];
        let n = bus.i2c_read_raw(addr, &mut rdata).ok()?;
        if n < 4
            || rdata[0] != 0xAB
            || (rdata[1] == 0xAB && rdata[2] == 0xAB && rdata[3] == 0xAB)
        {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mk = |mname: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, n_colors: usize| {
            Mode {
                name: mname.into(),
                value,
                flags,
                speed_min: if flags.contains(ModeFlags::HAS_SPEED) {
                    FUSION2_SPEED_SLOWEST
                } else {
                    0
                },
                speed_max: if flags.contains(ModeFlags::HAS_SPEED) {
                    FUSION2_SPEED_FASTEST
                } else {
                    0
                },
                speed: if flags.contains(ModeFlags::HAS_SPEED) {
                    FUSION2_SPEED_NORMAL
                } else {
                    0
                },
                color_mode: cm,
                colors_min: if n_colors > 0 { 1 } else { 0 },
                colors_max: n_colors as u32,
                colors: vec![RgbColor::BLACK; n_colors],
                brightness_min: FUSION2_BRIGHTNESS_MIN,
                brightness_max: FUSION2_BRIGHTNESS_MAX,
                brightness: FUSION2_BRIGHTNESS_MAX,
                ..Default::default()
            }
        };

        let modes = vec![
            mk(
                "Direct",
                FUSION2_MODE_STATIC,
                ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Pulse",
                FUSION2_MODE_BREATHING,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Flash",
                FUSION2_MODE_FLASHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Double Flash",
                FUSION2_MODE_DUAL_FLASHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Color Cycle",
                FUSION2_MODE_COLOR_CYCLE,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                ModeColorMode::None,
                0,
            ),
            mk(
                "Gradient",
                FUSION2_MODE_GRADIENT,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Wave",
                FUSION2_MODE_WAVE,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                ModeColorMode::None,
                0,
            ),
            mk(
                "Color Shift",
                FUSION2_MODE_COLOR_SHIFT,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                8,
            ),
            mk(
                "Tricolor",
                FUSION2_MODE_TRICOLOR,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                3,
            ),
        ];

        let mut zones = Vec::with_capacity(FUSION2_NUM_ZONES);
        let mut leds = Vec::with_capacity(FUSION2_NUM_ZONES);
        for z in 0..FUSION2_NUM_ZONES {
            let zname = format!("GPU zone {}", z + 1);
            zones.push(Zone {
                name: zname.clone(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            });
            leds.push(Led {
                name: zname,
                value: z as u32,
            });
        }

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Gigabyte".into(),
            description: "Gigabyte RGB Fusion 2 GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();

        Self {
            bus,
            addr,
            zone_color: [RgbColor::BLACK; 4],
            state,
        }
    }

    fn set_mode_pkt(
        &mut self,
        zone: u8,
        mode: u8,
        speed: u8,
        brightness: u8,
        color0: RgbColor,
        mystery_flag: u8,
    ) -> Result<()> {
        if (zone as usize) < 4 {
            self.zone_color[zone as usize] = color0;
        }
        let zone_pkt = [
            FUSION2_REG_MODE,
            mode,
            speed,
            brightness,
            mystery_flag,
            zone + 1,
            0x00,
            0x00,
        ];
        self.bus.i2c_write_raw(self.addr, &zone_pkt)?;

        let zone_pkt2 = match zone {
            0 | 1 => [
                FUSION2_REG_COLOR_LEFT_MID,
                mode,
                self.zone_color[0].r(),
                self.zone_color[0].g(),
                self.zone_color[0].b(),
                self.zone_color[1].r(),
                self.zone_color[1].g(),
                self.zone_color[1].b(),
            ],
            2 => [
                FUSION2_REG_COLOR_RIGHT,
                mode,
                self.zone_color[2].r(),
                self.zone_color[2].g(),
                self.zone_color[2].b(),
                0x00,
                0x00,
                0x00,
            ],
            _ => [
                FUSION2_REG_COLOR,
                color0.r(),
                color0.g(),
                color0.b(),
                zone + 1,
                0x00,
                0x00,
                0x00,
            ],
        };
        self.bus.i2c_write_raw(self.addr, &zone_pkt2)
    }

    fn set_zone(
        &mut self,
        zone: u8,
        mode: i32,
        speed: u8,
        mut brightness: u8,
        colors: &[RgbColor; 8],
        num_colors: u8,
    ) -> Result<()> {
        let m = mode as u8;
        match mode {
            FUSION2_MODE_STATIC
            | FUSION2_MODE_FLASHING
            | FUSION2_MODE_DUAL_FLASHING
            | FUSION2_MODE_WAVE => self.set_mode_pkt(zone, m, speed, brightness, colors[0], 0x00),
            FUSION2_MODE_BREATHING => {
                brightness = FUSION2_BRIGHTNESS_MAX as u8;
                self.set_mode_pkt(zone, m, speed, brightness, colors[0], 0x00)
            }
            FUSION2_MODE_GRADIENT => {
                self.set_mode_pkt(zone, m, speed, brightness, colors[0], 0x08)
            }
            FUSION2_MODE_COLOR_CYCLE => {
                let pkt = [FUSION2_REG_MODE, m, speed, brightness, 0x00, zone + 1, 0, 0];
                self.bus.i2c_write_raw(self.addr, &pkt)
            }
            FUSION2_MODE_COLOR_SHIFT | FUSION2_MODE_TRICOLOR => {
                let mystery = if mode == FUSION2_MODE_COLOR_SHIFT {
                    num_colors
                } else {
                    0x08
                };
                let pkt = [FUSION2_REG_MODE, m, speed, brightness, mystery, zone + 1, 0, 0];
                self.bus.i2c_write_raw(self.addr, &pkt)?;
                let bank = 0xB0 + zone * 4;
                for pair in 0..4u8 {
                    let c1 = colors[(pair * 2) as usize];
                    let c2 = colors[(pair * 2 + 1) as usize];
                    let pk = [
                        bank + pair,
                        m,
                        c1.r(),
                        c1.g(),
                        c1.b(),
                        c2.r(),
                        c2.g(),
                        c2.b(),
                    ];
                    self.bus.i2c_write_raw(self.addr, &pk)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl RgbController for GigabyteRgbFusion2GpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let mut cfg_colors = [RgbColor::BLACK; 8];
        let num_colors = mode.colors.len().min(8) as u8;
        for zone_idx in 0..FUSION2_NUM_ZONES {
            cfg_colors[0] = self.state.colors.get(zone_idx).copied().unwrap_or(RgbColor::BLACK);
            if mode.color_mode == ModeColorMode::ModeSpecific {
                for (i, &c) in mode.colors.iter().take(8).enumerate() {
                    cfg_colors[i] = c;
                }
            }
            self.set_zone(
                zone_idx as u8,
                mode.value,
                mode.speed as u8,
                mode.brightness as u8,
                &cfg_colors,
                num_colors,
            )?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.bus
            .i2c_write_raw(self.addr, &[0xAA, 0, 0, 0, 0, 0, 0, 0])
    }
}

pub fn probe_fusion2_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    GigabyteRgbFusion2GpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_gigabyte_rgb_fusion2_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES,
        probe_fusion2_entry,
    )
}

// ============================================================================
// 3. Gigabyte RGB Fusion 2 Blackwell GPU
// ============================================================================

const BLACKWELL_NUM_ZONES: usize = 6;
const BLACKWELL_AORUS_MASTER_FAN_LEDS: usize = 8;

const BLACKWELL_REG_MODE: u8 = 0x12;
const BLACKWELL_REG_COLOR: u8 = 0x16;

const BLACKWELL_MODE_DIRECT: i32 = 0x00;
const BLACKWELL_MODE_STATIC: i32 = 0x01;
const BLACKWELL_MODE_BREATHING: i32 = 0x02;
const BLACKWELL_MODE_FLASHING: i32 = 0x03;
const BLACKWELL_MODE_DUAL_FLASHING: i32 = 0x04;
const BLACKWELL_MODE_COLOR_CYCLE: i32 = 0x05;
const BLACKWELL_MODE_WAVE: i32 = 0x06;
const BLACKWELL_MODE_GRADIENT: i32 = 0x07;
const BLACKWELL_MODE_COLOR_SHIFT: i32 = 0x08;
const BLACKWELL_MODE_DAZZLE: i32 = 0x0A;
const BLACKWELL_MODE_CLAWS: i32 = 0x0C;

const BLACKWELL_SPEED_SLOWEST: u32 = 0x01;
const BLACKWELL_SPEED_NORMAL: u32 = 0x03;
const BLACKWELL_SPEED_FASTEST: u32 = 0x06;
const BLACKWELL_BRIGHTNESS_MIN: u32 = 0x01;
const BLACKWELL_BRIGHTNESS_MAX: u32 = 0x0A;

pub struct GigabyteRgbFusion2BlackwellGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    layout: GigabyteBlackwellLayout,
    zone_color: [RgbColor; BLACKWELL_NUM_ZONES],
    state: ControllerState,
}

impl GigabyteRgbFusion2BlackwellGpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
        layout: GigabyteBlackwellLayout,
    ) -> Option<Self> {
        if bus_info.pci_vendor == AMD_GPU_VEN && !is_amd_gpu_i2c_bus(bus_info) {
            return None;
        }
        let mut pkt = [0u8; 64];
        pkt[0] = 0x10;
        pkt[1] = 0x01;
        let _ = bus.i2c_write_raw(addr, &pkt);
        let mut rdata = [0u8; 4];
        let n = bus.i2c_read_raw(addr, &mut rdata).ok()?;
        if n < 3 || rdata[0] != 0x01 || (rdata[1] != 0x01 && rdata[1] != 0x02) || rdata[2] != 0x01
        {
            return None;
        }
        Some(Self::from_transport(bus, addr, name, layout))
    }

    pub fn from_transport(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        layout: GigabyteBlackwellLayout,
    ) -> Self {
        let mk = |mname: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, n_colors: usize| {
            Mode {
                name: mname.into(),
                value,
                flags,
                speed_min: if flags.contains(ModeFlags::HAS_SPEED) {
                    BLACKWELL_SPEED_SLOWEST
                } else {
                    0
                },
                speed_max: if flags.contains(ModeFlags::HAS_SPEED) {
                    BLACKWELL_SPEED_FASTEST
                } else {
                    0
                },
                speed: if flags.contains(ModeFlags::HAS_SPEED) {
                    BLACKWELL_SPEED_NORMAL
                } else {
                    0
                },
                color_mode: cm,
                colors_min: if n_colors > 0 { 1 } else { 0 },
                colors_max: n_colors as u32,
                colors: vec![RgbColor::BLACK; n_colors],
                brightness_min: BLACKWELL_BRIGHTNESS_MIN,
                brightness_max: BLACKWELL_BRIGHTNESS_MAX,
                brightness: BLACKWELL_BRIGHTNESS_MAX,
                ..Default::default()
            }
        };

        let mut modes = vec![
            mk(
                "Static",
                BLACKWELL_MODE_STATIC,
                ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Direct",
                BLACKWELL_MODE_DIRECT,
                ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Pulse",
                BLACKWELL_MODE_BREATHING,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Flash",
                BLACKWELL_MODE_FLASHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Double Flash",
                BLACKWELL_MODE_DUAL_FLASHING,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ),
            mk(
                "Color Cycle",
                BLACKWELL_MODE_COLOR_CYCLE,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                ModeColorMode::None,
                0,
            ),
        ];

        if layout != GigabyteBlackwellLayout::SingleZone {
            modes.push(mk(
                "Wave",
                BLACKWELL_MODE_WAVE,
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
                ModeColorMode::None,
                0,
            ));
            modes.push(mk(
                "Gradient",
                BLACKWELL_MODE_GRADIENT,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::PerLed,
                0,
            ));
            modes.push(mk(
                "Color Shift",
                BLACKWELL_MODE_COLOR_SHIFT,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                8,
            ));
            if layout != GigabyteBlackwellLayout::AorusWaterforce {
                modes.push(mk(
                    "Dazzle",
                    BLACKWELL_MODE_DAZZLE,
                    ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    ModeColorMode::ModeSpecific,
                    8,
                ));
            }
        }

        if layout == GigabyteBlackwellLayout::AorusMaster5080 {
            modes.push(mk(
                "Claws",
                BLACKWELL_MODE_CLAWS,
                ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                ModeColorMode::ModeSpecific,
                0,
            ));
            for m in &mut modes {
                if m.color_mode == ModeColorMode::PerLed {
                    m.colors_min = 1;
                    m.colors_max = BLACKWELL_AORUS_MASTER_FAN_LEDS as u32;
                    m.colors.resize(BLACKWELL_AORUS_MASTER_FAN_LEDS, RgbColor::BLACK);
                }
            }
        }

        let (zones, leds) = build_blackwell_zones(layout);

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Gigabyte".into(),
            description: "Gigabyte RGB Fusion 2 Blackwell GPU Device".into(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();

        Self {
            bus,
            addr,
            layout,
            zone_color: [RgbColor::BLACK; BLACKWELL_NUM_ZONES],
            state,
        }
    }

    fn set_zone(
        &mut self,
        zone: u8,
        mut mode: i32,
        speed: u8,
        mut brightness: u8,
        colors: &[RgbColor; 8],
        num_colors: u8,
    ) -> Result<()> {
        if mode == BLACKWELL_MODE_BREATHING {
            brightness = BLACKWELL_BRIGHTNESS_MAX as u8;
        }
        if self.layout == GigabyteBlackwellLayout::AorusMaster5090DV2Ice
            && mode == BLACKWELL_MODE_DIRECT
        {
            mode = BLACKWELL_MODE_STATIC;
        }
        let pkt_type = if mode != BLACKWELL_MODE_DIRECT {
            BLACKWELL_REG_MODE
        } else {
            BLACKWELL_REG_COLOR
        };

        if num_colors == 0 && (zone as usize) < BLACKWELL_NUM_ZONES {
            self.zone_color[zone as usize] = colors[0];
        }
        let zc = self.zone_color[(zone as usize).min(BLACKWELL_NUM_ZONES - 1)];

        let mut pkt = [0u8; 64];
        pkt[0] = pkt_type;
        pkt[1] = 0x01;
        pkt[2] = mode as u8;
        pkt[3] = speed;
        pkt[4] = brightness;
        pkt[5] = zc.r();
        pkt[6] = zc.g();
        pkt[7] = zc.b();
        pkt[8] = 0x00;
        pkt[9] = zone;
        pkt[10] = num_colors;

        if num_colors > 0 {
            let mut cur = match self.layout {
                GigabyteBlackwellLayout::AorusMaster5080
                | GigabyteBlackwellLayout::AorusMaster5090DV2Ice => 11,
                _ => 12,
            };
            for &c in colors.iter().take(num_colors as usize) {
                if cur + 2 < pkt.len() {
                    pkt[cur] = c.r();
                    pkt[cur + 1] = c.g();
                    pkt[cur + 2] = c.b();
                    cur += 3;
                }
            }
        }
        self.bus.i2c_write_raw(self.addr, &pkt)
    }
}

fn build_blackwell_zones(layout: GigabyteBlackwellLayout) -> (Vec<Zone>, Vec<Led>) {
    let mut zones = Vec::new();
    let mut leds = Vec::new();
    let push_single = |zname: &str, zones: &mut Vec<Zone>, leds: &mut Vec<Led>| {
        zones.push(Zone {
            name: zname.into(),
            zone_type: ZoneType::Single,
            start_idx: 0,
            leds_count: 1,
            leds_min: 1,
            leds_max: 1,
            ..Default::default()
        });
        leds.push(Led {
            name: zname.into(),
            value: leds.len() as u32,
        });
    };

    match layout {
        GigabyteBlackwellLayout::SingleZone => {
            push_single("Side", &mut zones, &mut leds);
        }
        GigabyteBlackwellLayout::Gaming => {
            for zname in ["Right fan", "Left fan", "Center fan", "Side"] {
                push_single(zname, &mut zones, &mut leds);
            }
        }
        GigabyteBlackwellLayout::Waterforce => {
            for zname in ["Waterblock", "Backplate"] {
                push_single(zname, &mut zones, &mut leds);
            }
        }
        GigabyteBlackwellLayout::AorusWaterforce => {
            for zname in ["Bottom Logo", "Radiator Fans", "Top Logo", "Side Logo"] {
                push_single(zname, &mut zones, &mut leds);
            }
        }
        GigabyteBlackwellLayout::AorusMaster5080 => {
            for fname in ["Right Fan", "Left Fan", "Middle Fan"] {
                zones.push(Zone {
                    name: fname.into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: BLACKWELL_AORUS_MASTER_FAN_LEDS as u32,
                    leds_min: BLACKWELL_AORUS_MASTER_FAN_LEDS as u32,
                    leds_max: BLACKWELL_AORUS_MASTER_FAN_LEDS as u32,
                    ..Default::default()
                });
                for i in 0..BLACKWELL_AORUS_MASTER_FAN_LEDS {
                    leds.push(Led {
                        name: format!("{} LED {}", fname, i + 1),
                        value: leds.len() as u32,
                    });
                }
            }
            push_single("Side Logo", &mut zones, &mut leds);
            push_single("Top Logo", &mut zones, &mut leds);
        }
        GigabyteBlackwellLayout::AorusMaster5090DV2Ice => {
            for zname in ["Right Fan", "Left Fan", "Middle Fan", "Backplate", "Side Logo"] {
                push_single(zname, &mut zones, &mut leds);
            }
        }
    }

    (zones, leds)
}

impl RgbController for GigabyteRgbFusion2BlackwellGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let gpu_zones: u8 = match self.layout {
            GigabyteBlackwellLayout::SingleZone => 1,
            GigabyteBlackwellLayout::Gaming => 6,
            GigabyteBlackwellLayout::Waterforce => 3,
            GigabyteBlackwellLayout::AorusWaterforce => 5,
            GigabyteBlackwellLayout::AorusMaster5080 => 6,
            GigabyteBlackwellLayout::AorusMaster5090DV2Ice => 6,
        };

        for zone_idx in 0..gpu_zones {
            let hw_zone = zone_idx;
            let ui_zone: usize = if self.layout == GigabyteBlackwellLayout::AorusWaterforce {
                if zone_idx == 0 {
                    continue;
                }
                (zone_idx - 1) as usize
            } else if matches!(
                self.layout,
                GigabyteBlackwellLayout::AorusMaster5080
                    | GigabyteBlackwellLayout::AorusMaster5090DV2Ice
            ) && zone_idx == 5
            {
                (zone_idx - 1) as usize
            } else {
                zone_idx as usize
            };

            let mut cfg_colors = [RgbColor::BLACK; 8];
            let mut num_colors: u8 = if mode.color_mode == ModeColorMode::ModeSpecific {
                mode.colors.len().min(8) as u8
            } else {
                0
            };

            if ui_zone >= self.state.zones.len() {
                cfg_colors[0] = self.state.colors.last().copied().unwrap_or(RgbColor::BLACK);
            } else {
                let z = &self.state.zones[ui_zone];
                let count = (z.leds_count as usize).min(8);
                for i in 0..count {
                    cfg_colors[i] = self
                        .state
                        .colors
                        .get(z.start_idx + i)
                        .copied()
                        .unwrap_or(RgbColor::BLACK);
                }
                if count > 1 && !cfg_colors[..count].iter().all(|&c| c == cfg_colors[0]) {
                    num_colors = count as u8;
                }
            }

            if mode.color_mode == ModeColorMode::ModeSpecific {
                for i in 0..(num_colors as usize).min(mode.colors.len()) {
                    cfg_colors[i] = mode.colors[i];
                }
            }

            self.set_zone(
                hw_zone,
                mode.value,
                mode.speed as u8,
                mode.brightness as u8,
                &cfg_colors,
                num_colors,
            )?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let mut pkt = [0u8; 64];
        pkt[0] = 0x13;
        pkt[1] = 0x01;
        self.bus.i2c_write_raw(self.addr, &pkt)
    }
}

pub fn probe_blackwell_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry<GigabyteBlackwellLayout>,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    GigabyteRgbFusion2BlackwellGpuController::probe(
        bus,
        bus_info,
        entry.i2c_addr,
        entry.name,
        entry.variant,
    )
    .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
    .unwrap_or_default()
}

pub fn detect_gigabyte_rgb_fusion2_blackwell_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES,
        probe_blackwell_entry,
    )
}
