use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
    read_dmi_board_name, read_dmi_board_vendor,
};
use tracing::{debug, info};

use super::pci_helpers::{GIGABYTE_SUB_VEN, is_mobo_smbus};

pub const RGB_FUSION_2_SMBUS_ADDR: u8 = 0x68;
const RGB_FUSION_2_APPLY_ADDR: u8 = 0x17;
const RGB_FUSION_2_LED_START_ADDR: u8 = 0x20;
const RGB_FUSION_2_ACTION_APPLY: u16 = 0x01FF;

const IDX_MODE: usize = 0x01;
const IDX_BRIGHTNESS: usize = 0x02;
const IDX_BLUE: usize = 0x04;
const IDX_GREEN: usize = 0x05;
const IDX_RED: usize = 0x06;
const TIMER_1_LSB: usize = 0x08;
const TIMER_1_MSB: usize = 0x09;
const TIMER_2_LSB: usize = 0x0A;
const TIMER_2_MSB: usize = 0x0B;
const TIMER_3_LSB: usize = 0x0C;
const TIMER_3_MSB: usize = 0x0D;
const IDX_OPT_1: usize = 0x0E;
const IDX_OPT_2: usize = 0x0F;

pub const RGB_FUSION_2_MODE_PULSE: i32 = 0x01;
pub const RGB_FUSION_2_MODE_COLOR_CYCLE: i32 = 0x03;
pub const RGB_FUSION_2_MODE_STATIC: i32 = 0x04;
pub const RGB_FUSION_2_MODE_FLASHING: i32 = 0x05;
pub const RGB_FUSION_2_MODE_DIGITAL_WAVE: i32 = 0x0A;
pub const RGB_FUSION_2_MODE_DIGITAL_A: i32 = 0x0B;
pub const RGB_FUSION_2_MODE_DIGITAL_B: i32 = 0x0C;
pub const RGB_FUSION_2_MODE_DIGITAL_C: i32 = 0x0D;
pub const RGB_FUSION_2_MODE_DIGITAL_D: i32 = 0x0F;
pub const RGB_FUSION_2_MODE_DIGITAL_E: i32 = 0x10;
pub const RGB_FUSION_2_MODE_DIGITAL_F: i32 = 0x11;
pub const RGB_FUSION_2_MODE_DIGITAL_G: i32 = 0x12;

const GB_VENDOR_DMI: &str = "Gigabyte Technology Co., Ltd.";

pub const DEFAULT_FUSION2_SMBUS_MOTHERBOARDS: &[&str] = &[
    "B450 AORUS ELITE",
    "B450 AORUS ELITE V2",
    "B450 AORUS M",
    "B450 AORUS PRO WIFI-CF",
    "B450 AORUS PRO-CF",
    "B450 AORUS PRO-CF4",
    "B450 I AORUS PRO WIFI-CF",
    "B450M DS3H-CF",
    "X299 DESIGNARE EX-CF",
    "X399 AORUS XTREME-CF",
    "X399 DESIGNARE EX-CF",
    "X470 AORUS GAMING 5 WIFI",
    "X470 AORUS GAMING 5 WIFI-CF",
    "X470 AORUS GAMING 7 WIFI-CF",
    "X470 AORUS GAMING 7 WIFI-50-CF",
    "X470 AORUS ULTRA GAMING",
    "X470 AORUS ULTRA GAMING-CF",
    "B360M AORUS Gaming 3-CF",
    "B360 AORUS GAMING 3 WIFI-CF",
    "Z370 AORUS Gaming 5-CF",
    "Z370 AORUS Ultra Gaming-CF",
];

struct Fusion2SmbusZoneSpec {
    division: usize,
    name: &'static str,
}

const GENERIC_LAYOUT: &[Fusion2SmbusZoneSpec] = &[
    Fusion2SmbusZoneSpec { division: 0, name: "CPU" },
    Fusion2SmbusZoneSpec { division: 1, name: "???" },
    Fusion2SmbusZoneSpec { division: 2, name: "Motherboard Logo" },
    Fusion2SmbusZoneSpec { division: 3, name: "Case Rear" },
    Fusion2SmbusZoneSpec { division: 4, name: "Case" },
    Fusion2SmbusZoneSpec { division: 5, name: "???" },
    Fusion2SmbusZoneSpec { division: 6, name: "???" },
    Fusion2SmbusZoneSpec { division: 7, name: "ARGB Header 1" },
    Fusion2SmbusZoneSpec { division: 8, name: "ARGB Header 2" },
    Fusion2SmbusZoneSpec { division: 9, name: "???" },
];

const Z370_AORUS_ULTRA_GAMING_LAYOUT: &[Fusion2SmbusZoneSpec] = &[
    Fusion2SmbusZoneSpec { division: 0, name: "CPU" },
    Fusion2SmbusZoneSpec { division: 1, name: "DRAM" },
    Fusion2SmbusZoneSpec { division: 2, name: "Accent" },
    Fusion2SmbusZoneSpec { division: 3, name: "PCIe" },
    Fusion2SmbusZoneSpec { division: 4, name: "LED C1/C2 (12V)" },
    Fusion2SmbusZoneSpec { division: 7, name: "Digital LED C1" },
    Fusion2SmbusZoneSpec { division: 8, name: "Digital LED C2" },
];

fn board_layout(board_name: &str) -> &'static [Fusion2SmbusZoneSpec] {
    if board_name == "Z370 AORUS Ultra Gaming-CF" {
        Z370_AORUS_ULTRA_GAMING_LAYOUT
    } else {
        GENERIC_LAYOUT
    }
}

pub fn is_supported_fusion2_smbus_board(
    vendor: &str,
    board_name: &str,
    settings: &SettingsManager,
) -> bool {
    if vendor != GB_VENDOR_DMI {
        return false;
    }
    if let Some(section) = settings.get_section("Gigabyte RGB Fusion 2 SMBus")
        && let Some(arr) = section.get("SupportedDevices").and_then(|v| v.as_array())
    {
        return arr.iter().any(|v| v.as_str() == Some(board_name));
    }
    DEFAULT_FUSION2_SMBUS_MOTHERBOARDS.contains(&board_name)
}

pub fn test_gigabyte_fusion2_smbus(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    bus.write_quick(addr, 0).is_ok()
}

pub struct GigabyteFusion2SmbusController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    led_data: [[u8; 16]; 10],
    zone_division: Vec<usize>,
    state: ControllerState,
}

impl GigabyteFusion2SmbusController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8, mb_name: &str) -> Self {
        let mut led_data = [[0u8; 16]; 10];
        for slot in &mut led_data {
            slot[IDX_MODE] = RGB_FUSION_2_MODE_STATIC as u8;
            slot[IDX_BRIGHTNESS] = 0x64;
        }

        let layout = board_layout(mb_name);
        let mut zones = Vec::with_capacity(layout.len());
        let mut leds = Vec::with_capacity(layout.len());
        let mut zone_division = Vec::with_capacity(layout.len());
        for (i, z) in layout.iter().enumerate() {
            zones.push(Zone {
                name: z.name.into(),
                zone_type: ZoneType::Single,
                start_idx: i,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            });
            leds.push(Led {
                name: z.name.into(),
                value: i as u32,
            });
            zone_division.push(z.division);
        }

        let mk = |name: &str, value: i32, flags: ModeFlags, smin: u32, smax: u32, sdef: u32| Mode {
            name: name.into(),
            value,
            flags: flags | ModeFlags::HAS_PER_LED_COLOR,
            speed_min: smin,
            speed_max: smax,
            speed: sdef,
            brightness_min: 0x0F,
            brightness_max: 0x64,
            brightness: 0x64,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        };

        let modes = vec![
            mk("Direct", RGB_FUSION_2_MODE_STATIC, ModeFlags::HAS_BRIGHTNESS, 0, 0, 0),
            mk("Pulse", RGB_FUSION_2_MODE_PULSE, ModeFlags::HAS_SPEED, 0x04, 0x01, 0x02),
            mk("Flashing", RGB_FUSION_2_MODE_FLASHING, ModeFlags::HAS_SPEED, 0x01, 0x04, 0x02),
            mk("Color Cycle", RGB_FUSION_2_MODE_COLOR_CYCLE, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0x04, 0x01, 0x02),
            mk("Digital Wave", RGB_FUSION_2_MODE_DIGITAL_WAVE, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0xFF, 0x49, 0xC1),
            mk("Star Slide", RGB_FUSION_2_MODE_DIGITAL_A, ModeFlags::HAS_SPEED, 0xE6, 0x32, 0x91),
            mk("Meteor", RGB_FUSION_2_MODE_DIGITAL_B, ModeFlags::HAS_SPEED, 0xF0, 0x3C, 0xA0),
            mk("Shaking", RGB_FUSION_2_MODE_DIGITAL_C, ModeFlags::HAS_SPEED, 0xE6, 0x32, 0x91),
            mk("Recover", RGB_FUSION_2_MODE_DIGITAL_D, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0xE6, 0x32, 0x91),
            mk("Double Meteor", RGB_FUSION_2_MODE_DIGITAL_E, ModeFlags::HAS_SPEED, 0x96, 0x32, 0x6E),
            mk("Color Stack", RGB_FUSION_2_MODE_DIGITAL_F, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0xE6, 0x32, 0x91),
            mk("Color Rain", RGB_FUSION_2_MODE_DIGITAL_G, ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS, 0x8C, 0x46, 0x6E),
        ];

        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let n_leds = leds.len();
        let state = ControllerState {
            name: mb_name.to_string(),
            vendor: "Gigabyte".into(),
            description: "RGB Fusion 2 SMBus".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; n_leds],
        };
        info!("Detected Gigabyte RGB Fusion 2 SMBus at {}", state.location);
        Self {
            bus,
            addr,
            led_data,
            zone_division,
            state,
        }
    }

    fn write_led_pair(&mut self, div: usize) -> Result<()> {
        let register_offset = (div / 2) as u8;
        let write_reg = RGB_FUSION_2_LED_START_ADDR + 2 * register_offset;
        let first = div & !1;
        let mut chunk = [0u8; 32];
        chunk[..16].copy_from_slice(&self.led_data[first]);
        chunk[16..].copy_from_slice(&self.led_data[first + 1]);
        self.bus.write_smbus_block_data(self.addr, write_reg, &chunk)
    }

    fn set_led_effect(
        &mut self,
        div: usize,
        mode_val: i32,
        brightness: u32,
        speed: u32,
        c: RgbColor,
    ) -> Result<()> {
        let br = if brightness == 0 { 0x64 } else { brightness as u8 };
        let spd = speed as u8;
        let slot = &mut self.led_data[div];
        slot[IDX_MODE] = mode_val as u8;
        slot[IDX_RED] = c.r();
        slot[IDX_GREEN] = c.g();
        slot[IDX_BLUE] = c.b();
        slot[IDX_BRIGHTNESS] = br;

        match mode_val {
            RGB_FUSION_2_MODE_PULSE => {
                slot[TIMER_1_LSB] = 0x20u8.wrapping_mul(spd);
                slot[TIMER_1_MSB] = 0x03u8.wrapping_mul(spd);
                slot[TIMER_2_LSB] = 0x20u8.wrapping_mul(spd);
                slot[TIMER_2_MSB] = 0x03u8.wrapping_mul(spd);
            }
            RGB_FUSION_2_MODE_DIGITAL_WAVE => {
                slot[TIMER_1_LSB] = spd;
                slot[TIMER_1_MSB] = 0x00;
            }
            RGB_FUSION_2_MODE_DIGITAL_A => {
                slot[TIMER_1_LSB] = spd;
                slot[TIMER_1_MSB] = 0x00;
                slot[IDX_OPT_1] = 0x01;
            }
            RGB_FUSION_2_MODE_DIGITAL_B => {
                slot[TIMER_1_LSB] = spd;
                slot[TIMER_1_MSB] = 0x00;
                slot[IDX_OPT_1] = 0x05u8.saturating_sub(spd / 60);
            }
            RGB_FUSION_2_MODE_DIGITAL_C
            | RGB_FUSION_2_MODE_DIGITAL_D
            | RGB_FUSION_2_MODE_DIGITAL_F
            | RGB_FUSION_2_MODE_DIGITAL_G => {
                slot[TIMER_1_LSB] = spd;
                slot[TIMER_1_MSB] = 0x00;
                slot[IDX_OPT_1] = 0x04;
            }
            RGB_FUSION_2_MODE_DIGITAL_E => {
                slot[TIMER_1_LSB] = spd;
                slot[TIMER_1_MSB] = 0x00;
                slot[IDX_OPT_1] = 0x05u8.saturating_sub(spd / 50);
            }
            RGB_FUSION_2_MODE_COLOR_CYCLE => {
                slot[TIMER_1_LSB] = 0x00;
                slot[TIMER_1_MSB] = 0x03u8.wrapping_mul(spd);
                slot[IDX_OPT_1] = 0x07;
                slot[IDX_OPT_2] = 0x00;
            }
            RGB_FUSION_2_MODE_FLASHING => {
                slot[TIMER_1_LSB] = 0x64;
                slot[TIMER_1_MSB] = 0x00;
                slot[TIMER_2_LSB] = 0xC8;
                slot[TIMER_2_MSB] = 0x00;
                slot[TIMER_3_LSB] = 0xD0;
                slot[TIMER_3_MSB] = 0x07;
                slot[IDX_OPT_1] = spd;
            }
            _ => {}
        }

        self.write_led_pair(div)
    }

    fn apply(&mut self) -> Result<()> {
        self.bus
            .write_word_data(self.addr, RGB_FUSION_2_APPLY_ADDR, RGB_FUSION_2_ACTION_APPLY)
    }
}

impl RgbController for GigabyteFusion2SmbusController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        let divs = self.zone_division.clone();
        for (idx, div) in divs.into_iter().enumerate() {
            let c = self.state.colors.get(idx).copied().unwrap_or(RgbColor::BLACK);
            self.set_led_effect(div, mode.value, mode.brightness, mode.speed, c)?;
        }
        self.apply()
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let Some(&div) = self.zone_division.get(zone_idx) else {
            return Ok(());
        };
        let mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .cloned()
            .unwrap_or_default();
        let c = self
            .state
            .colors
            .get(zone_idx)
            .copied()
            .unwrap_or(RgbColor::BLACK);
        self.set_led_effect(div, mode.value, mode.brightness, mode.speed, c)?;
        self.apply()
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.device_update_zone_leds(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_gigabyte_fusion2_smbus_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    vendor: &str,
    board_name: &str,
    settings: &SettingsManager,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_supported_fusion2_smbus_board(vendor, board_name, settings) {
        return found;
    }
    if !is_mobo_smbus(bus_info.pci_vendor, bus_info.pci_device)
        || bus_info.pci_subsystem_vendor != GIGABYTE_SUB_VEN
        || bus_info.name.contains("dmdc")
    {
        return found;
    }
    if test_gigabyte_fusion2_smbus(probe_bus, RGB_FUSION_2_SMBUS_ADDR)
        && let Some(ctrl_bus) = open_bus()
    {
        found.push(Box::new(GigabyteFusion2SmbusController::new(
            ctrl_bus,
            RGB_FUSION_2_SMBUS_ADDR,
            board_name,
        )) as Box<dyn RgbController>);
    }
    found
}

pub fn detect_gigabyte_fusion2_smbus(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let vendor = read_dmi_board_vendor();
    let board = read_dmi_board_name();
    if !is_supported_fusion2_smbus_board(&vendor, &board, settings) {
        return Vec::new();
    }

    let mut found = Vec::new();
    for info in buses {
        if !is_mobo_smbus(info.pci_vendor, info.pci_device)
            || info.pci_subsystem_vendor != GIGABYTE_SUB_VEN
            || info.name.contains("dmdc")
        {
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
        found.extend(detect_gigabyte_fusion2_smbus_on_bus(
            info,
            &mut probe_bus,
            &vendor,
            &board,
            settings,
            &mut open_bus,
        ));
    }
    found
}
