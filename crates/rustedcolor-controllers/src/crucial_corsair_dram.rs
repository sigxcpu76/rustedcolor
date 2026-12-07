use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeDirection, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{debug, info, warn};

use crate::batch_smbus_dram_mb::pci_helpers::{crc8_smbus, is_dram_smbus};
use crate::batch_smbus_dram_mb::spd::SpdSlot;

const CORSAIR_DRAM_REG_RESET_BUFFER: u8 = 0x0B;
const CORSAIR_DRAM_REG_SET_BINARY_DATA: u8 = 0x20;
const CORSAIR_DRAM_REG_BINARY_START: u8 = 0x21;
const CORSAIR_DRAM_REG_STATUS: u8 = 0x30;
const CORSAIR_DRAM_REG_COLOR_BUFFER_BLOCK_1: u8 = 0x31;
const CORSAIR_DRAM_REG_COLOR_BUFFER_BLOCK_2: u8 = 0x32;
const CORSAIR_DRAM_REG_GET_BINARY_DATA: u8 = 0x40;
const CORSAIR_DRAM_REG_GET_CHECKSUM: u8 = 0x42;
const CORSAIR_DRAM_REG_GET_DEVICE_INFO: u8 = 0x61;
const CORSAIR_DRAM_REG_WRITE_CONFIGURATION: u8 = 0x82;

const CORSAIR_DRAM_ID_EFFECT_CONFIGURATION: u8 = 1;
const CORSAIR_DRAM_ID_COLOR_DATA: u8 = 2;

pub const CORSAIR_DRAM_MODE_DIRECT: i32 = 0xDD;
pub const CORSAIR_DRAM_MODE_COLOR_SHIFT: i32 = 0x00;
pub const CORSAIR_DRAM_MODE_COLOR_PULSE: i32 = 0x01;
pub const CORSAIR_DRAM_MODE_RAINBOW_WAVE: i32 = 0x03;
pub const CORSAIR_DRAM_MODE_COLOR_WAVE: i32 = 0x04;
pub const CORSAIR_DRAM_MODE_VISOR: i32 = 0x05;
pub const CORSAIR_DRAM_MODE_RAIN: i32 = 0x06;
pub const CORSAIR_DRAM_MODE_MARQUEE: i32 = 0x07;
pub const CORSAIR_DRAM_MODE_RAINBOW: i32 = 0x08;
pub const CORSAIR_DRAM_MODE_SEQUENTIAL: i32 = 0x09;
pub const CORSAIR_DRAM_MODE_STATIC: i32 = 0x10;

const CORSAIR_DRAM_SPEED_SLOW: u32 = 0x00;
const CORSAIR_DRAM_SPEED_FAST: u32 = 0x02;

const CORSAIR_DRAM_EFFECT_RANDOM_COLORS: u8 = 0x00;
const CORSAIR_DRAM_EFFECT_CUSTOM_COLORS: u8 = 0x01;

const CORSAIR_DRAM_DIRECTION_UP: u8 = 0x00;
const CORSAIR_DRAM_DIRECTION_DOWN: u8 = 0x01;
const CORSAIR_DRAM_DIRECTION_LEFT: u8 = 0x02;
const CORSAIR_DRAM_DIRECTION_RIGHT: u8 = 0x03;
const CORSAIR_DRAM_DIRECTION_VERTICAL: u8 = 0x01;
const CORSAIR_DRAM_DIRECTION_HORIZONTAL: u8 = 0x03;

struct CorsairDramDeviceDesc {
    name: &'static str,
    pids: &'static [u16],
    led_count: usize,
    reverse: bool,
}

const CORSAIR_DRAM_DEVICES: &[CorsairDramDeviceDesc] = &[
    CorsairDramDeviceDesc {
        name: "Corsair Vengeance RGB Pro DDR4",
        pids: &[0x0100, 0x0101],
        led_count: 10,
        reverse: false,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Dominator Platinum RGB DDR4",
        pids: &[0x0200, 0x0201],
        led_count: 12,
        reverse: true,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Vengeance RGB Pro SL DDR4",
        pids: &[0x0300, 0x0301],
        led_count: 10,
        reverse: false,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Vengeance RGB RS DDR4",
        pids: &[0x0400, 0x0401],
        led_count: 6,
        reverse: false,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Dominator Platinum RGB DDR5",
        pids: &[0x0600, 0x0601],
        led_count: 12,
        reverse: true,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Dominator Titanium RGB DDR5",
        pids: &[0x0800, 0x0801, 0x0810, 0x0811],
        led_count: 12,
        reverse: true,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Vengeance RGB DDR5",
        pids: &[0x0700, 0x0701, 0x0900, 0x0901, 0x0910, 0x0911],
        led_count: 10,
        reverse: false,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Vengeance Shugo Series DDR5",
        pids: &[0x0A00, 0x0A01, 0x0A10, 0x0A11],
        led_count: 10,
        reverse: false,
    },
    CorsairDramDeviceDesc {
        name: "Corsair Vengeance RGB RS DDR5",
        pids: &[0x0B00, 0x0B01],
        led_count: 6,
        reverse: false,
    },
];

pub fn test_corsair_dram_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    let Ok(r43) = bus.read_byte_data(addr, 0x43) else {
        return false;
    };
    if !matches!(r43, 0x1A | 0x1B | 0x1C) {
        return false;
    }
    let Ok(r44) = bus.read_byte_data(addr, 0x44) else {
        return false;
    };
    matches!(r44, 0x01 | 0x03 | 0x04)
}

/// Corsair Vengeance RGB Pro / Dominator Platinum / Titanium DDR4 & DDR5 SMBus DRAM controller.
pub struct CorsairDramController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    led_count: usize,
    reverse: bool,
    protocol_version: u8,
    direct_mode: bool,
    state: ControllerState,
}

impl CorsairDramController {
    pub fn probe(mut bus: Box<dyn I2cTransport>, addr: u8) -> Option<Self> {
        if !test_corsair_dram_controller(bus.as_mut(), addr) {
            return None;
        }

        // ReadDeviceInfo
        let _ = bus.write_byte_data(addr, CORSAIR_DRAM_REG_GET_DEVICE_INFO, 0x00);
        let _ = bus.write_byte_data(addr, CORSAIR_DRAM_REG_BINARY_START, 0x00);

        let mut info_data = [0u8; 32];
        let mut info_ok = true;
        for slot in &mut info_data {
            if let Ok(b) = bus.read_byte_data(addr, CORSAIR_DRAM_REG_GET_BINARY_DATA) {
                *slot = b;
            } else {
                info_ok = false;
                break;
            }
        }

        let (firmware_version, protocol_version, device_index) = if info_ok {
            let calc_crc = crc8_smbus(&info_data);
            if let Ok(dev_crc) = bus.read_byte_data(addr, CORSAIR_DRAM_REG_GET_CHECKSUM)
                && dev_crc != calc_crc
            {
                warn!(
                    "Corsair DRAM 0x{:02X} ReadDeviceInfo CRC mismatch (got 0x{:02X}, expected 0x{:02X})",
                    addr, dev_crc, calc_crc
                );
            }
            let pid = ((info_data[3] as u16) << 8) | (info_data[2] as u16);
            let fw = format!(
                "{}.{}.{}",
                info_data[9],
                info_data[8],
                ((info_data[11] as u16) << 8) | (info_data[10] as u16)
            );
            let proto = info_data[28];
            let idx = CORSAIR_DRAM_DEVICES
                .iter()
                .position(|d| d.pids.contains(&pid))
                .unwrap_or(0);
            (fw, proto, idx)
        } else {
            // Minimal fallback when device info buffer is not populated
            ("0.0.0".to_string(), 4, 0)
        };

        let desc = &CORSAIR_DRAM_DEVICES[device_index];
        let led_count = desc.led_count;
        let leds: Vec<Led> = (0..led_count)
            .map(|i| Led {
                name: format!("Corsair DRAM LED {}", i),
                value: i as u32,
            })
            .collect();

        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let modes = build_corsair_dram_modes(protocol_version);
        let direct_mode = protocol_version >= 4;

        let state = ControllerState {
            name: desc.name.to_string(),
            vendor: "Corsair".into(),
            description: "Corsair DRAM RGB Device".into(),
            version: firmware_version,
            serial: String::new(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Corsair DRAM".into(),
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

        info!("Detected {} at {}", state.name, state.location);
        Some(Self {
            bus,
            addr,
            led_count,
            reverse: desc.reverse,
            protocol_version,
            direct_mode,
            state,
        })
    }

    fn wait_ready(&mut self) -> bool {
        for _ in 0..5 {
            if let Ok(status) = self.bus.read_byte_data(self.addr, CORSAIR_DRAM_REG_STATUS)
                && (status & 0x08) == 0
            {
                return true;
            }
        }
        false
    }

    fn set_effect(
        &mut self,
        mode: u8,
        speed: u8,
        direction: u8,
        random: bool,
        brightness: u8,
        c1: RgbColor,
        c2: RgbColor,
    ) -> Result<()> {
        let random_byte = if random {
            CORSAIR_DRAM_EFFECT_RANDOM_COLORS
        } else {
            CORSAIR_DRAM_EFFECT_CUSTOM_COLORS
        };

        let mut effect_data = [0u8; 20];
        effect_data[0] = mode;
        effect_data[1] = speed;
        effect_data[2] = random_byte;
        effect_data[3] = direction;
        effect_data[4] = c1.r();
        effect_data[5] = c1.g();
        effect_data[6] = c1.b();
        effect_data[7] = brightness;
        effect_data[8] = c2.r();
        effect_data[9] = c2.g();
        effect_data[10] = c2.b();
        effect_data[11] = brightness;

        self.bus
            .write_byte_data(self.addr, CORSAIR_DRAM_REG_RESET_BUFFER, 0x00)?;
        self.bus
            .write_byte_data(self.addr, CORSAIR_DRAM_REG_BINARY_START, 0x00)?;
        for &b in &effect_data {
            self.bus
                .write_byte_data(self.addr, CORSAIR_DRAM_REG_SET_BINARY_DATA, b)?;
        }

        let calc_crc = crc8_smbus(&effect_data);
        let device_crc = self
            .bus
            .read_byte_data(self.addr, CORSAIR_DRAM_REG_GET_CHECKSUM)
            .unwrap_or(calc_crc ^ 0xFF);
        if calc_crc == device_crc {
            self.bus.write_byte_data(
                self.addr,
                CORSAIR_DRAM_REG_WRITE_CONFIGURATION,
                CORSAIR_DRAM_ID_EFFECT_CONFIGURATION,
            )?;
            self.wait_ready();
        }
        Ok(())
    }

    fn write_direct_word_fallback(&mut self, packet: &[u8]) -> Result<()> {
        let mut idx = 0usize;
        while idx < packet.len() {
            let mut reg0 = if idx == 0 { 0x90u8 } else { 0xA0u8 };
            let mut reg1 = 0x00u8;
            let mut word0 = packet[idx] as u16;
            idx += 1;

            if idx < packet.len() {
                word0 |= (packet[idx] as u16) << 8;
                idx += 1;
            }
            if idx < packet.len() {
                reg1 = 0xA0;
                reg0 |= packet[idx] & 0x0F;
                reg1 |= (packet[idx] & 0xF0) >> 4;
                idx += 1;
            }
            let mut word1 = 0u16;
            if idx < packet.len() {
                word1 = packet[idx] as u16;
                idx += 1;
            }
            if idx < packet.len() {
                word1 |= (packet[idx] as u16) << 8;
                idx += 1;
            }

            self.bus.write_word_data(self.addr, reg0, word0)?;
            if reg1 > 0 {
                self.bus.write_word_data(self.addr, reg1, word1)?;
            }
        }
        Ok(())
    }
}

impl RgbController for CorsairDramController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.direct_mode {
            if self.protocol_version < 4 {
                return Ok(());
            }
            let pkt_len = self.led_count * 3 + 2;
            let mut pkt = vec![0u8; pkt_len];
            pkt[0] = self.led_count as u8;
            for i in 0..self.led_count {
                let color_idx = if self.reverse {
                    (self.led_count - 1) - i
                } else {
                    i
                };
                let c = self.state.colors.get(color_idx).copied().unwrap_or(RgbColor::BLACK);
                let off = i * 3 + 1;
                pkt[off] = c.r();
                pkt[off + 1] = c.g();
                pkt[off + 2] = c.b();
            }
            pkt[pkt_len - 1] = crc8_smbus(&pkt[..pkt_len - 1]);

            let first_len = pkt_len.min(32);
            if self
                .bus
                .write_smbus_block_data(self.addr, CORSAIR_DRAM_REG_COLOR_BUFFER_BLOCK_1, &pkt[..first_len])
                .is_ok()
            {
                if pkt_len > 32 {
                    self.bus.write_smbus_block_data(
                        self.addr,
                        CORSAIR_DRAM_REG_COLOR_BUFFER_BLOCK_2,
                        &pkt[32..],
                    )?;
                }
            } else {
                self.write_direct_word_fallback(&pkt)?;
            }
            Ok(())
        } else {
            let mut pkt = Vec::with_capacity(self.led_count * 4);
            for i in 0..self.led_count {
                let color_idx = if self.reverse {
                    (self.led_count - 1) - i
                } else {
                    i
                };
                let c = self.state.colors.get(color_idx).copied().unwrap_or(RgbColor::BLACK);
                pkt.push(c.r());
                pkt.push(c.g());
                pkt.push(c.b());
                pkt.push(0xFF);
            }

            self.bus
                .write_byte_data(self.addr, CORSAIR_DRAM_REG_RESET_BUFFER, 0x00)?;
            self.bus
                .write_byte_data(self.addr, CORSAIR_DRAM_REG_BINARY_START, 0x00)?;
            for &b in &pkt {
                self.bus
                    .write_byte_data(self.addr, CORSAIR_DRAM_REG_SET_BINARY_DATA, b)?;
            }

            let calc_crc = crc8_smbus(&pkt);
            let device_crc = self
                .bus
                .read_byte_data(self.addr, CORSAIR_DRAM_REG_GET_CHECKSUM)
                .unwrap_or(calc_crc ^ 0xFF);
            if calc_crc == device_crc {
                self.bus.write_byte_data(
                    self.addr,
                    CORSAIR_DRAM_REG_WRITE_CONFIGURATION,
                    CORSAIR_DRAM_ID_COLOR_DATA,
                )?;
                self.wait_ready();
            }
            Ok(())
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        self.direct_mode = mode.value == CORSAIR_DRAM_MODE_DIRECT;
        if self.direct_mode {
            return Ok(());
        }

        let dir = match mode.direction {
            ModeDirection::Left => CORSAIR_DRAM_DIRECTION_LEFT,
            ModeDirection::Right => CORSAIR_DRAM_DIRECTION_RIGHT,
            ModeDirection::Up => CORSAIR_DRAM_DIRECTION_UP,
            ModeDirection::Down => CORSAIR_DRAM_DIRECTION_DOWN,
            ModeDirection::Horizontal => CORSAIR_DRAM_DIRECTION_HORIZONTAL,
            ModeDirection::Vertical => CORSAIR_DRAM_DIRECTION_VERTICAL,
            _ => 0,
        };
        let random = mode.color_mode == ModeColorMode::Random;
        let (c1, c2) = if mode.color_mode == ModeColorMode::ModeSpecific {
            (
                mode.colors.first().copied().unwrap_or(RgbColor::BLACK),
                mode.colors.get(1).copied().unwrap_or(RgbColor::BLACK),
            )
        } else {
            (RgbColor::BLACK, RgbColor::BLACK)
        };

        self.set_effect(
            mode.value as u8,
            mode.speed as u8,
            dir,
            random,
            mode.brightness as u8,
            c1,
            c2,
        )
    }
}

fn build_corsair_dram_modes(protocol_version: u8) -> Vec<Mode> {
    let mut modes = Vec::new();
    if protocol_version >= 4 {
        modes.push(Mode {
            name: "Direct".into(),
            value: CORSAIR_DRAM_MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        });
    }
    modes.push(Mode {
        name: "Custom".into(),
        value: CORSAIR_DRAM_MODE_STATIC,
        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
        color_mode: ModeColorMode::PerLed,
        ..Default::default()
    });

    let mk_effect = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, n_colors: usize, dir: ModeDirection| Mode {
        name: name.into(),
        value,
        flags: flags | ModeFlags::AUTOMATIC_SAVE,
        speed_min: CORSAIR_DRAM_SPEED_SLOW,
        speed_max: CORSAIR_DRAM_SPEED_FAST,
        speed: CORSAIR_DRAM_SPEED_SLOW,
        brightness_min: 0,
        brightness_max: 255,
        brightness: 255,
        direction: dir,
        color_mode: cm,
        colors_min: n_colors as u32,
        colors_max: n_colors as u32,
        colors: vec![RgbColor::BLACK; n_colors],
    };

    modes.push(mk_effect(
        "Color Shift",
        CORSAIR_DRAM_MODE_COLOR_SHIFT,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        2,
        ModeDirection::Left,
    ));
    modes.push(mk_effect(
        "Color Pulse",
        CORSAIR_DRAM_MODE_COLOR_PULSE,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        2,
        ModeDirection::Left,
    ));
    modes.push(mk_effect(
        "Rainbow Wave",
        CORSAIR_DRAM_MODE_RAINBOW_WAVE,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD,
        ModeColorMode::None,
        0,
        ModeDirection::Down,
    ));
    modes.push(mk_effect(
        "Color Wave",
        CORSAIR_DRAM_MODE_COLOR_WAVE,
        ModeFlags::HAS_SPEED
            | ModeFlags::HAS_DIRECTION_LR
            | ModeFlags::HAS_DIRECTION_UD
            | ModeFlags::HAS_MODE_SPECIFIC_COLOR
            | ModeFlags::HAS_RANDOM_COLOR
            | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        2,
        ModeDirection::Down,
    ));
    modes.push(mk_effect(
        "Visor",
        CORSAIR_DRAM_MODE_VISOR,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_HV | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        2,
        ModeDirection::Vertical,
    ));
    modes.push(mk_effect(
        "Rain",
        CORSAIR_DRAM_MODE_RAIN,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        2,
        ModeDirection::Down,
    ));
    modes.push(mk_effect(
        "Marquee",
        CORSAIR_DRAM_MODE_MARQUEE,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        1,
        ModeDirection::Left,
    ));
    modes.push(mk_effect(
        "Rainbow",
        CORSAIR_DRAM_MODE_RAINBOW,
        ModeFlags::HAS_SPEED,
        ModeColorMode::None,
        0,
        ModeDirection::Left,
    ));
    modes.push(mk_effect(
        "Sequential",
        CORSAIR_DRAM_MODE_SEQUENTIAL,
        ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_UD | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
        ModeColorMode::ModeSpecific,
        1,
        ModeDirection::Down,
    ));
    modes
}

pub fn detect_corsair_dram_on_bus(
    probe_bus: &mut dyn I2cTransport,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    let addrs: Vec<u8> = (0x58u8..=0x5F).chain(0x18u8..=0x1F).collect();
    for addr in addrs {
        if test_corsair_dram_controller(probe_bus, addr)
            && let Some(ctrl_bus) = open_bus()
            && let Some(ctrl) = CorsairDramController::probe(ctrl_bus, addr)
        {
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
    }
    found
}

pub fn detect_corsair_dram(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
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
        found.extend(detect_corsair_dram_on_bus(&mut probe_bus, &mut open_bus));
    }
    found
}

// ============================================================================
// Corsair Vengeance RGB (original single-zone DDR4)
// ============================================================================

const CORSAIR_VENGEANCE_CMD_FADE_TIME: u8 = 0xA4;
const CORSAIR_VENGEANCE_CMD_MODE: u8 = 0xA6;
const CORSAIR_VENGEANCE_CMD_RED_VAL: u8 = 0xB0;
const CORSAIR_VENGEANCE_CMD_GREEN_VAL: u8 = 0xB1;
const CORSAIR_VENGEANCE_CMD_BLUE_VAL: u8 = 0xB2;

pub const CORSAIR_VENGEANCE_MODE_SINGLE: i32 = 0x00;
pub const CORSAIR_VENGEANCE_MODE_FADE: i32 = 0x01;
pub const CORSAIR_VENGEANCE_MODE_PULSE: i32 = 0x02;

pub fn test_corsair_vengeance_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    if bus.write_quick(addr, 0).is_err() {
        return false;
    }
    for reg in 0xA0u8..0xB0 {
        if !matches!(bus.read_byte_data(addr, reg), Ok(0xBA)) {
            return false;
        }
    }
    true
}

pub struct CorsairVengeanceController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl CorsairVengeanceController {
    pub fn new(bus: Box<dyn I2cTransport>, addr: u8) -> Self {
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let state = ControllerState {
            name: "Corsair Vengeance RGB".into(),
            vendor: "Corsair".into(),
            description: "Corsair Vengeance RGB Device".into(),
            location,
            device_type: DeviceType::Dram,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Static".into(),
                    value: CORSAIR_VENGEANCE_MODE_SINGLE,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Fade".into(),
                    value: CORSAIR_VENGEANCE_MODE_FADE,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Pulse".into(),
                    value: CORSAIR_VENGEANCE_MODE_PULSE,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
            active_mode: 0,
            zones: vec![Zone {
                name: "Corsair Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Corsair LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
            ..Default::default()
        };
        info!("Detected Corsair Vengeance RGB at {}", state.location);
        Self { bus, addr, state }
    }
}

impl RgbController for CorsairVengeanceController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.bus
            .write_byte_data(self.addr, CORSAIR_VENGEANCE_CMD_FADE_TIME, 0x00)?;
        self.bus
            .write_byte_data(self.addr, CORSAIR_VENGEANCE_CMD_RED_VAL, c.r())?;
        self.bus
            .write_byte_data(self.addr, CORSAIR_VENGEANCE_CMD_GREEN_VAL, c.g())?;
        self.bus
            .write_byte_data(self.addr, CORSAIR_VENGEANCE_CMD_BLUE_VAL, c.b())?;
        self.bus.write_byte_data(
            self.addr,
            CORSAIR_VENGEANCE_CMD_MODE,
            CORSAIR_VENGEANCE_MODE_SINGLE as u8,
        )?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.bus.write_byte_data(
            self.addr,
            CORSAIR_VENGEANCE_CMD_MODE,
            CORSAIR_VENGEANCE_MODE_SINGLE as u8,
        )?;
        Ok(())
    }
}

pub fn detect_corsair_vengeance_on_bus(
    probe_bus: &mut dyn I2cTransport,
    slots: &[SpdSlot],
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for slot in slots {
        let addr1 = slot.address.wrapping_add(8);
        if test_corsair_vengeance_controller(probe_bus, addr1)
            && let Some(ctrl_bus) = open_bus()
        {
            found.push(Box::new(CorsairVengeanceController::new(ctrl_bus, addr1))
                as Box<dyn RgbController>);
        }
        let addr2 = slot.address.wrapping_sub(0x40).wrapping_add(8);
        if test_corsair_vengeance_controller(probe_bus, addr2)
            && let Some(ctrl_bus) = open_bus()
        {
            found.push(Box::new(CorsairVengeanceController::new(ctrl_bus, addr2))
                as Box<dyn RgbController>);
        }
    }
    found
}

// ============================================================================
// Crucial Ballistix RGB DRAM
// ============================================================================

const CRUCIAL_REG_DEVICE_VERSION: u16 = 0x1000;
const CRUCIAL_REG_MICRON_CHECK_1: u16 = 0x1025;
const CRUCIAL_REG_MICRON_CHECK_2: u16 = 0x1030;

const CRUCIAL_ADDRESSES: &[u8] = &[0x39, 0x3A, 0x3B, 0x3C, 0x20, 0x21, 0x22, 0x23];

pub fn crucial_register_read(bus: &mut dyn I2cTransport, addr: u8, reg: u16) -> Result<u8> {
    bus.write_word_data(addr, 0x00, reg.swap_bytes())?;
    bus.read_byte_data(addr, 0x81)
}

pub fn crucial_register_write(bus: &mut dyn I2cTransport, addr: u8, reg: u16, val: u8) -> Result<()> {
    bus.write_word_data(addr, 0x00, reg.swap_bytes())?;
    bus.write_byte_data(addr, 0x01, val)
}

fn crucial_read_cstr(bus: &mut dyn I2cTransport, addr: u8, base: u16) -> String {
    let mut bytes = [0u8; 16];
    for (i, slot) in bytes.iter_mut().enumerate() {
        *slot = crucial_register_read(bus, addr, base + i as u16).unwrap_or(0);
    }
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub fn test_crucial_controller(bus: &mut dyn I2cTransport, addr: u8) -> bool {
    if bus.read_byte(addr).is_err() {
        return false;
    }
    let mut ok = true;
    for i in 0xA0u8..0xB0 {
        if bus.read_byte_data(addr, i).ok() != Some(i - 0xA0) {
            ok = false;
        }
    }
    if !ok {
        return false;
    }
    crucial_read_cstr(bus, addr, CRUCIAL_REG_MICRON_CHECK_1) == "Micron"
        || crucial_read_cstr(bus, addr, CRUCIAL_REG_MICRON_CHECK_2) == "Micron"
}

pub struct CrucialController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl CrucialController {
    pub fn new(mut bus: Box<dyn I2cTransport>, addr: u8) -> Self {
        let version = crucial_read_cstr(bus.as_mut(), addr, CRUCIAL_REG_DEVICE_VERSION);
        let location = format!("I2C: {} (0x{:02X})", bus.dev_path(), addr);
        let leds: Vec<Led> = (0..8)
            .map(|i| Led {
                name: format!("DRAM LED {}", i),
                value: i as u32,
            })
            .collect();

        let mk_mode = |name: &str, value: i32| Mode {
            name: name.into(),
            value,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        };

        let modes = vec![
            mk_mode("Direct", 0xFFFF),
            mk_mode("Shift", 0x1F),
            mk_mode("Gradient Shift", 0x2F),
            mk_mode("Fill", 0x3F),
            mk_mode("Stack", 0x4F),
            mk_mode("Double Stack", 0x5F),
            mk_mode("Breathing", 0x6F),
            mk_mode("Motion Point", 0x7F),
            mk_mode("Inside Out", 0x8F),
            mk_mode("Color Step", 0x9F),
            mk_mode("Water Wave (Color Blending)", 0xAF),
            mk_mode("Flashing", 0xBF),
            mk_mode("Static", 0xCF),
        ];

        let state = ControllerState {
            name: "Crucial DRAM".into(),
            vendor: "Crucial".into(),
            description: "Crucial DRAM Device".into(),
            version,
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
                leds_count: 8,
                leds_min: 8,
                leds_max: 8,
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; 8],
        };
        info!("Detected Crucial Ballistix DRAM at {}", state.location);
        Self { bus, addr, state }
    }

    fn write_block(&mut self, reg: u16, data: &[u8]) -> Result<()> {
        self.bus
            .write_word_data(self.addr, 0x00, reg.swap_bytes())?;
        if self
            .bus
            .write_smbus_block_data(self.addr, 0x03, data)
            .is_err()
        {
            for &b in data {
                self.bus.write_byte_data(self.addr, 0x01, b)?;
            }
        }
        Ok(())
    }

    fn send_direct_colors(&mut self) -> Result<()> {
        let mut r_blk = [0u8; 8];
        let mut g_blk = [0u8; 8];
        let mut b_blk = [0u8; 8];
        for i in 0..8 {
            let c = self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK);
            r_blk[i] = c.r();
            g_blk[i] = c.g();
            b_blk[i] = c.b();
        }
        self.write_block(0x8300, &r_blk)?;
        self.write_block(0x8340, &g_blk)?;
        self.write_block(0x8380, &b_blk)?;
        Ok(())
    }

    fn send_effect_colors(&mut self) -> Result<()> {
        for led_idx in 0..8usize {
            let c = self
                .state
                .colors
                .get(led_idx)
                .copied()
                .unwrap_or(RgbColor::BLACK);
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82E9, 1u8 << led_idx)?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82EA, 0x00)?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82EB, 0x00)?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82EC, 0x00)?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82ED, c.r())?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82EE, c.g())?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82EF, c.b())?;
            crucial_register_write(self.bus.as_mut(), self.addr, 0x82F0, 0x01)?;
        }
        Ok(())
    }

    fn send_effect_mode(&mut self, mode: u8, speed: u8) -> Result<()> {
        crucial_register_write(self.bus.as_mut(), self.addr, 0x820F, mode)?;
        crucial_register_write(self.bus.as_mut(), self.addr, 0x82EE, 0x00)?;
        crucial_register_write(self.bus.as_mut(), self.addr, 0x82EF, speed)?;
        crucial_register_write(self.bus.as_mut(), self.addr, 0x82F0, 0x84)?;
        Ok(())
    }
}

impl RgbController for CrucialController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(0xFFFF);
        if mode_val == 0xFFFF {
            self.send_direct_colors()
        } else {
            self.send_effect_colors()?;
            if mode_val == 0xCF {
                self.send_effect_mode(mode_val as u8, 0x10)?;
            }
            Ok(())
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == 0xFFFF {
            self.send_effect_mode(0xCF, 0x10)?;
            self.send_effect_colors()?;
            return Ok(());
        }
        if mode.color_mode == ModeColorMode::PerLed {
            self.send_effect_colors()?;
        }
        self.send_effect_mode(mode.value as u8, 0x10)
    }
}

pub fn detect_crucial_on_bus(
    probe_bus: &mut dyn I2cTransport,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    let mut addr_idx: isize = -1;

    for slot in 0u8..4 {
        if probe_bus.read_byte(0x27).is_err() {
            break;
        }
        loop {
            addr_idx += 1;
            if (addr_idx as usize) >= CRUCIAL_ADDRESSES.len() {
                break;
            }
            if probe_bus
                .read_byte(CRUCIAL_ADDRESSES[addr_idx as usize])
                .is_err()
            {
                break;
            }
        }
        if (addr_idx as usize) < CRUCIAL_ADDRESSES.len() {
            let target = CRUCIAL_ADDRESSES[addr_idx as usize];
            let _ = crucial_register_write(probe_bus, 0x27, 0x82EE, slot);
            let _ = crucial_register_write(probe_bus, 0x27, 0x82EF, target << 1);
            let _ = crucial_register_write(probe_bus, 0x27, 0x82F0, 0xF0);
        }
    }

    for &addr in CRUCIAL_ADDRESSES {
        if test_crucial_controller(probe_bus, addr)
            && let Some(ctrl_bus) = open_bus()
        {
            found.push(Box::new(CrucialController::new(ctrl_bus, addr))
                as Box<dyn RgbController>);
        }
    }
    found
}

pub fn detect_crucial_dram(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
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
        found.extend(detect_crucial_on_bus(&mut probe_bus, &mut open_bus));
    }
    found
}
