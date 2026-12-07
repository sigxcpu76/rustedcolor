use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, SettingsManager, Zone,
    ZoneType,
};

use super::common::{
    PciGpuEntry, bus_port_id, detect_i2c_pci_entries, format_i2c_location,
};
use super::pci_ids::{COLORFUL_IGAME_RTX_4070_VULCAN_OCV, COLORFUL_IGAME_RTX_4090_NEPTUNE_OCV};
use super::pci_tables::{COLORFUL_GPU_PCI_ENTRIES, COLORFUL_TURING_GPU_PCI_ENTRIES};

const COLORFUL_PACKET_LENGTH_V1: usize = 11;
const COLORFUL_PACKET_LENGTH_V2: usize = 122;
const COLORFUL_PACKET_LENGTH_OFF: usize = 7;
const COLORFUL_PACKET_LENGTH_BREATHING: usize = 20;
const COLORFUL_PACKET_LENGTH_SPECTRUM: usize = 15;

const COLORFUL_GPU_MODE_OFF: i32 = 0x00;
const COLORFUL_GPU_MODE_DIRECT: i32 = 0x01;
const COLORFUL_GPU_MODE_BREATHING: i32 = 0x02;
const COLORFUL_GPU_MODE_SPECTRUM_CYCLE: i32 = 0x03;

const COLORFUL_GPU_SPEED_MIN: u32 = 0x00;
const COLORFUL_GPU_SPEED_MAX: u32 = 0x04;
const COLORFUL_GPU_SPEED_DEFAULT: u32 = 0x02;
const COLORFUL_GPU_BRIGHTNESS_MIN: u32 = 0x00;
const COLORFUL_GPU_BRIGHTNESS_MAX: u32 = 0xFF;
const COLORFUL_GPU_BRIGHTNESS_DEFAULT: u32 = 0xFF;

pub struct ColorfulGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    is_v2: bool,
    state: ControllerState,
}

impl ColorfulGpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        let write_pkt = [0xAA, 0xEF, 0x81, 0x02, 0x1C, 0x02];
        bus.i2c_write_raw(addr, &write_pkt).ok()?;
        let mut read_pkt = [0u8; 0x40];
        let n = bus.i2c_read_raw(addr, &mut read_pkt).ok()?;
        if n < 3 || read_pkt[0] != 0xAA || read_pkt[1] != 0xEF || read_pkt[2] != 0x81 {
            return None;
        }
        let is_v2 = matches!(
            bus_info.pci_subsystem_device,
            COLORFUL_IGAME_RTX_4070_VULCAN_OCV | COLORFUL_IGAME_RTX_4090_NEPTUNE_OCV
        );
        Some(Self::from_transport(bus, addr, name, is_v2))
    }

    pub fn from_transport(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        is_v2: bool,
    ) -> Self {
        let modes = if is_v2 {
            vec![Mode {
                name: "Direct".into(),
                value: COLORFUL_GPU_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }]
        } else {
            vec![
                Mode {
                    name: "Direct".into(),
                    value: COLORFUL_GPU_MODE_DIRECT,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::PerLed,
                    brightness_min: COLORFUL_GPU_BRIGHTNESS_MIN,
                    brightness_max: COLORFUL_GPU_BRIGHTNESS_MAX,
                    brightness: COLORFUL_GPU_BRIGHTNESS_DEFAULT,
                    ..Default::default()
                },
                Mode {
                    name: "Off".into(),
                    value: COLORFUL_GPU_MODE_OFF,
                    flags: ModeFlags::empty(),
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    value: COLORFUL_GPU_MODE_BREATHING,
                    flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                    color_mode: ModeColorMode::ModeSpecific,
                    colors_min: 1,
                    colors_max: 1,
                    colors: vec![RgbColor::RED],
                    speed_min: COLORFUL_GPU_SPEED_MIN,
                    speed_max: COLORFUL_GPU_SPEED_MAX,
                    speed: COLORFUL_GPU_SPEED_DEFAULT,
                    ..Default::default()
                },
                Mode {
                    name: "Spectrum Cycle".into(),
                    value: COLORFUL_GPU_MODE_SPECTRUM_CYCLE,
                    flags: ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_DIRECTION_LR
                        | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::None,
                    speed_min: COLORFUL_GPU_SPEED_MIN,
                    speed_max: COLORFUL_GPU_SPEED_MAX,
                    speed: COLORFUL_GPU_SPEED_DEFAULT,
                    direction: ModeDirection::Left,
                    brightness_min: COLORFUL_GPU_BRIGHTNESS_MIN,
                    brightness_max: COLORFUL_GPU_BRIGHTNESS_MAX,
                    brightness: COLORFUL_GPU_BRIGHTNESS_DEFAULT,
                    ..Default::default()
                },
            ]
        };

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Colorful".into(),
            description: name.to_string(),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "GPU".into(),
                zone_type: ZoneType::Linear,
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

        Self {
            bus,
            addr,
            is_v2,
            state,
        }
    }

    fn send_packet(&mut self, data: &mut [u8]) -> Result<()> {
        if data.len() < 2 {
            return Ok(());
        }
        let len = data.len();
        let crc: u16 = data[..len - 2].iter().map(|&b| b as u16).sum();
        data[len - 2] = (crc & 0xFF) as u8;
        data[len - 1] = (crc >> 8) as u8;
        self.bus.i2c_write_raw(self.addr, data)
    }

    fn set_off(&mut self) -> Result<()> {
        if self.is_v2 {
            return Ok(());
        }
        let mut pkt = [
            0xAA,
            0xEF,
            0x12,
            0x03,
            COLORFUL_GPU_MODE_OFF as u8,
            0x00,
            0x00,
        ];
        debug_assert_eq!(pkt.len(), COLORFUL_PACKET_LENGTH_OFF);
        self.send_packet(&mut pkt)
    }

    fn set_direct(&mut self, color: RgbColor, brightness: u8) -> Result<()> {
        let (r, g, b) = (color.r(), color.g(), color.b());
        if self.is_v2 {
            let mut pkt = [0u8; COLORFUL_PACKET_LENGTH_V2];
            pkt[..6].copy_from_slice(&[0xAA, 0xEF, 0x01, 0x04, 0x88, 0x26]);
            let mut i = 6;
            while i < COLORFUL_PACKET_LENGTH_V2 - 2 {
                pkt[i] = r;
                pkt[i + 1] = g;
                pkt[i + 2] = b;
                i += 3;
            }
            self.send_packet(&mut pkt)
        } else {
            let mut pkt = [
                0xAA,
                0xEF,
                0x12,
                0x03,
                COLORFUL_GPU_MODE_DIRECT as u8,
                brightness,
                r,
                g,
                b,
                0x00,
                0x00,
            ];
            debug_assert_eq!(pkt.len(), COLORFUL_PACKET_LENGTH_V1);
            self.send_packet(&mut pkt)
        }
    }

    fn set_breathing(&mut self, color: RgbColor, speed: u8) -> Result<()> {
        if self.is_v2 {
            return Ok(());
        }
        const TIMING: [[u8; 4]; 5] = [
            [0x02, 0x03, 0x02, 0x03],
            [0x01, 0x02, 0x01, 0x02],
            [0x01, 0x01, 0x01, 0x01],
            [0x03, 0x02, 0x03, 0x02],
            [0x02, 0x01, 0x02, 0x01],
        ];
        let spd = speed.min(COLORFUL_GPU_SPEED_MAX as u8) as usize;
        let mut pkt = [
            0xAA,
            0xEF,
            0x12,
            0x03,
            COLORFUL_GPU_MODE_BREATHING as u8,
            color.r(),
            color.g(),
            color.b(),
            0x00,
            0xFF,
            0x78,
            0x00,
            0x78,
            0x00,
            TIMING[spd][0],
            TIMING[spd][1],
            TIMING[spd][2],
            TIMING[spd][3],
            0x00,
            0x00,
        ];
        debug_assert_eq!(pkt.len(), COLORFUL_PACKET_LENGTH_BREATHING);
        self.send_packet(&mut pkt)
    }

    fn set_spectrum_cycle(
        &mut self,
        speed: u8,
        direction: ModeDirection,
        brightness: u8,
    ) -> Result<()> {
        if self.is_v2 {
            return Ok(());
        }
        let spd = speed.min(COLORFUL_GPU_SPEED_MAX as u8);
        let speed_val = 7 - spd;
        let dir_val = if direction == ModeDirection::Right {
            0x01
        } else {
            0x00
        };
        let mut pkt = [
            0xAA,
            0xEF,
            0x12,
            0x03,
            COLORFUL_GPU_MODE_SPECTRUM_CYCLE as u8,
            0x00,
            0x00,
            0x68,
            0x01,
            brightness,
            0x01,
            speed_val,
            dir_val,
            0x00,
            0x00,
        ];
        debug_assert_eq!(pkt.len(), COLORFUL_PACKET_LENGTH_SPECTRUM);
        self.send_packet(&mut pkt)
    }
}

impl RgbController for ColorfulGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let Some(&color) = self.state.colors.first() else {
            return Ok(());
        };
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return Ok(());
        };
        if mode.value == COLORFUL_GPU_MODE_DIRECT {
            let brightness = if self.is_v2 {
                COLORFUL_GPU_BRIGHTNESS_DEFAULT as u8
            } else {
                mode.brightness as u8
            };
            self.set_direct(color, brightness)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        match mode.value {
            COLORFUL_GPU_MODE_OFF => self.set_off(),
            COLORFUL_GPU_MODE_DIRECT => self.device_update_leds(),
            COLORFUL_GPU_MODE_BREATHING => {
                if let Some(&color) = mode.colors.first() {
                    self.set_breathing(color, mode.speed as u8)?;
                }
                Ok(())
            }
            COLORFUL_GPU_MODE_SPECTRUM_CYCLE => {
                self.set_spectrum_cycle(mode.speed as u8, mode.direction, mode.brightness as u8)
            }
            _ => Ok(()),
        }
    }
}

pub fn probe_colorful_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    ColorfulGpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_colorful_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, COLORFUL_GPU_PCI_ENTRIES, probe_colorful_entry)
}

// ============================================================================
// Colorful Turing GPU
// ============================================================================

const COLORFUL_COLOR_PACKET_LENGTH: usize = 8;
const COLORFUL_NON_COLOR_PACKET_LENGTH: usize = 5;
const COLORFUL_MODE_PACKET_LENGTH: usize = 0x1B;

const COLORFUL_TURING_MODE_STATE_DISPLAY: i32 = 0x013204;
const COLORFUL_TURING_MODE_OFF: i32 = 0x00000A;
const COLORFUL_TURING_MODE_STATIC: i32 = 0x023202;
const COLORFUL_TURING_MODE_RAINBOW: i32 = 0x043202;
const COLORFUL_TURING_MODE_BREATHING: i32 = 0x013202;

pub struct ColorfulTuringGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl ColorfulTuringGpuController {
    pub fn probe(
        bus: Box<dyn I2cTransport>,
        bus_info: &I2cBusInfo,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        if bus_port_id(bus_info) != Some(1) {
            return None;
        }
        Some(Self::from_transport(bus, addr, name))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let mut init_mode = 0i32;
        let mut init_color = RgbColor::BLACK;
        let mut buf = [0u8; COLORFUL_MODE_PACKET_LENGTH];
        if let Ok(n) = bus.i2c_read_raw(addr, &mut buf)
            && n >= 8
        {
            init_mode = ((buf[2] as i32) << 16) | ((buf[3] as i32) << 8) | (buf[4] as i32);
            init_color = RgbColor::from_rgb(buf[5], buf[6], buf[7]);
        }

        let modes = vec![
            Mode {
                name: "Off".into(),
                value: COLORFUL_TURING_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".into(),
                value: COLORFUL_TURING_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "State Display".into(),
                value: COLORFUL_TURING_MODE_STATE_DISPLAY,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: COLORFUL_TURING_MODE_RAINBOW,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: COLORFUL_TURING_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let active_mode = modes.iter().position(|m| m.value == init_mode).unwrap_or(0);

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Colorful".into(),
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
        state.colors[0] = init_color;

        Self { bus, addr, state }
    }

    fn send_with_crc(&mut self, pkt: &mut [u8]) -> Result<()> {
        let len = pkt.len();
        let sum: u32 = pkt[..len - 1].iter().map(|&b| b as u32).sum();
        let crc = (1 + sum) & 0xFF;
        pkt[len - 1] = ((256 - crc) & 0xFF) as u8;
        self.bus.i2c_write_raw(self.addr, pkt)
    }

    fn set_direct(&mut self, color: RgbColor, save: bool) -> Result<()> {
        let mut pkt = [0u8; COLORFUL_COLOR_PACKET_LENGTH];
        if save {
            pkt[0] = 0x88;
            pkt[1] = 0x02;
            pkt[2] = 0x32;
            pkt[3] = 0x02;
        } else {
            pkt[0] = 0x08;
            pkt[1] = 0x00;
            pkt[2] = 0x20;
            pkt[3] = 0x10;
        }
        pkt[4] = color.r();
        pkt[5] = color.g();
        pkt[6] = color.b();
        self.send_with_crc(&mut pkt)
    }

    fn set_state_display(&mut self, color: RgbColor) -> Result<()> {
        let mut pkt = [0x08, 0x01, 0x32, 0x04, color.r(), color.g(), color.b(), 0x00];
        self.send_with_crc(&mut pkt)
    }

    fn set_breathing(&mut self, color: RgbColor) -> Result<()> {
        let mut pkt = [0x88, 0x01, 0x32, 0x02, color.r(), color.g(), color.b(), 0x00];
        self.send_with_crc(&mut pkt)
    }

    fn set_off(&mut self) -> Result<()> {
        let mut pkt = [0x85, 0x00, 0x00, 0x0A, 0x00];
        debug_assert_eq!(pkt.len(), COLORFUL_NON_COLOR_PACKET_LENGTH);
        self.send_with_crc(&mut pkt)
    }

    fn set_rainbow(&mut self) -> Result<()> {
        let mut pkt = [0x85, 0x04, 0x32, 0x02, 0x00];
        self.send_with_crc(&mut pkt)
    }
}

impl RgbController for ColorfulTuringGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let color = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(COLORFUL_TURING_MODE_STATIC);
        match val {
            COLORFUL_TURING_MODE_BREATHING => self.set_breathing(color),
            COLORFUL_TURING_MODE_OFF => self.set_off(),
            COLORFUL_TURING_MODE_RAINBOW => self.set_rainbow(),
            COLORFUL_TURING_MODE_STATE_DISPLAY => self.set_state_display(color),
            _ => self.set_direct(color, false),
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let color = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(COLORFUL_TURING_MODE_STATIC);
        if val == COLORFUL_TURING_MODE_STATIC {
            self.set_direct(color, true)
        } else {
            self.device_update_leds()
        }
    }
}

pub fn probe_colorful_turing_entry(
    bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    ColorfulTuringGpuController::probe(bus, bus_info, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_colorful_turing_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(
        buses,
        settings,
        COLORFUL_TURING_GPU_PCI_ENTRIES,
        probe_colorful_turing_entry,
    )
}
