use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info};

use super::pci_helpers::is_dram_smbus;

pub const RGB_FUSION2_DRAM_ADDR: u8 = 0x67;

const IDX_LED_EN_MASK: usize = 0x00;
const IDX_MODE: usize = 0x09;
const IDX_BRIGHTNESS: usize = 0x0A;
const IDX_BLUE: usize = 0x0C;
const IDX_GREEN: usize = 0x0D;
const IDX_RED: usize = 0x0E;

const LED_START_ADDR: u8 = 0x20;
const APPLY_ADDR: u8 = 0x28;
const ACTION_APPLY: u8 = 0x0F;

pub const RGB_FUSION2_DRAM_MODE_OFF: i32 = 0x00;
pub const RGB_FUSION2_DRAM_MODE_STATIC: i32 = 0x01;
pub const RGB_FUSION2_DRAM_MODE_PULSE: i32 = 0x02;
pub const RGB_FUSION2_DRAM_MODE_DIRECT: i32 = 0xFF;

pub fn test_gigabyte_fusion2_dram(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    if bus.write_quick(addr, 0).is_err() {
        return false;
    }
    let _ = bus.write_byte_data(addr, 0xE1, 0x01);
    if !matches!(bus.read_word_data(addr, 0xED).ok(), Some(0x3282 | 0x3202)) {
        return false;
    }
    bus.read_word_data(addr, 0xEB).ok() == Some(0x0800)
}

pub struct GigabyteFusion2DramController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    direct_initialized: bool,
    led_data: [u8; 32],
    state: ControllerState,
}

impl GigabyteFusion2DramController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8) -> Self {
        let led_count = 6usize;
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let leds = (0..led_count)
            .map(|i| Led {
                name: "DRAM LED".into(),
                value: i as u32,
            })
            .collect();
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: RGB_FUSION2_DRAM_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: RGB_FUSION2_DRAM_MODE_OFF,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: RGB_FUSION2_DRAM_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK],
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
        ];

        let state = ControllerState {
            name: "RGB Fusion 2 DRAM".into(),
            vendor: "Gigabyte".into(),
            description: "RGB Fusion 2 DRAM Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "DRAM".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: led_count as u32,
                leds_min: led_count as u32,
                leds_max: led_count as u32,
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; led_count],
        };
        info!("Detected Gigabyte RGB Fusion 2 DRAM at {}", state.location);
        Self {
            bus,
            addr,
            direct_initialized: false,
            led_data: [0u8; 32],
            state,
        }
    }

    fn set_led_effect(&mut self, led: usize, mode_val: i32, brightness: u8, c: RgbColor) -> Result<()> {
        let mut truncate_packet = false;
        let hw_mode = if mode_val == RGB_FUSION2_DRAM_MODE_DIRECT {
            self.led_data[IDX_LED_EN_MASK] = 1u8 << led;
            self.led_data[16] = 1;
            self.led_data[22] = 2;
            self.led_data[29] = 1;
            self.led_data[30] = 1;
            if self.direct_initialized {
                truncate_packet = true;
            }
            self.direct_initialized = true;
            RGB_FUSION2_DRAM_MODE_PULSE as u8
        } else {
            self.led_data[IDX_LED_EN_MASK] = 0x3F;
            self.direct_initialized = false;
            mode_val as u8
        };

        self.led_data[IDX_MODE] = hw_mode;
        self.led_data[IDX_BRIGHTNESS] = brightness;
        self.led_data[IDX_RED] = c.r();
        self.led_data[IDX_GREEN] = c.g();
        self.led_data[IDX_BLUE] = c.b();

        if truncate_packet {
            self.bus
                .write_smbus_block_data(self.addr, LED_START_ADDR, &self.led_data[..15])?;
        } else {
            self.bus
                .write_smbus_block_data(self.addr, LED_START_ADDR, &self.led_data)?;
        }
        self.bus
            .write_byte_data(self.addr, APPLY_ADDR, ACTION_APPLY)?;
        Ok(())
    }
}

impl RgbController for GigabyteFusion2DramController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        let brightness = mode.brightness as u8;
        let n_leds = self.state.colors.len();

        for led_idx in 0..n_leds {
            let color = match mode.color_mode {
                ModeColorMode::PerLed => self.state.colors[led_idx],
                ModeColorMode::ModeSpecific => mode.colors.first().copied().unwrap_or(RgbColor::BLACK),
                _ => RgbColor::BLACK,
            };
            self.set_led_effect(led_idx, mode.value, brightness, color)?;
            if mode.value != RGB_FUSION2_DRAM_MODE_DIRECT {
                break;
            }
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_gigabyte_fusion2_dram_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_dram_smbus(bus_info.pci_vendor, bus_info.pci_device) {
        return found;
    }
    if test_gigabyte_fusion2_dram(probe_bus, RGB_FUSION2_DRAM_ADDR)
        && let Some(ctrl_bus) = open_bus()
    {
        found.push(Box::new(GigabyteFusion2DramController::new(
            ctrl_bus,
            RGB_FUSION2_DRAM_ADDR,
        )) as Box<dyn RgbController>);
    }
    found
}

pub fn detect_gigabyte_fusion2_dram(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for info in buses {
        if !is_dram_smbus(info.pci_vendor, info.pci_device) {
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
        found.extend(detect_gigabyte_fusion2_dram_on_bus(
            info,
            &mut probe_bus,
            &mut open_bus,
        ));
    }
    found
}
