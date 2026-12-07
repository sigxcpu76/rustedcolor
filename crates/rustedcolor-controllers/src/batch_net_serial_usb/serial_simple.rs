use anyhow::{Result, bail};
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, Led, MatrixMap, Mode, ModeColorMode,
    ModeFlags, NativeSerialPort, RgbColor, RgbController, SerialConfig, SerialParity,
    SerialPortInfo, SerialStopBits, SerialTransport, SettingsManager, Zone, ZoneType,
};
use tracing::warn;

// ============================================================================
// 14. ArcticController (USB Serial 1A86:7523, 250000 8N2)
// ============================================================================

pub const ARCTIC_VID: u16 = 0x1A86;
pub const ARCTIC_PID: u16 = 0x7523;
const ARCTIC_HEADER: [u8; 8] = [0x01, 0x02, 0x03, 0xFF, 0x05, 0xFF, 0x02, 0x03];
const ARCTIC_IDENTIFY_PAYLOAD: [u8; 4] = [0x01, 0xFE, 0x01, 0xFE];
const ARCTIC_CMD_SET_RGB: u8 = 0x00;
const ARCTIC_CMD_IDENTIFY: u8 = 0x5C;

pub struct ArcticController {
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl ArcticController {
    pub fn with_serial(mut serial: Box<dyn SerialTransport>) -> Result<Self> {
        let _ = serial.set_dtr(true);
        if !Self::check_present(&mut *serial)? {
            let _ = serial.set_dtr(false);
            bail!("Arctic RGB controller did not respond to identify handshake");
        }

        let mut zones = Vec::with_capacity(4);
        let mut leds = Vec::with_capacity(4);
        for ch in 0..4u32 {
            let zname = format!("LED Strip {ch}");
            leds.push(Led {
                name: format!("{zname} LED"),
                value: ch,
            });
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let mut state = ControllerState {
            name: "Arctic RGB Controller".into(),
            vendor: "Arctic".into(),
            description: "Arctic 4-Channel RGB Controller".into(),
            version: String::new(),
            serial: String::new(),
            location: serial.port_name().to_string(),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self { serial, state })
    }

    fn check_present(serial: &mut dyn SerialTransport) -> Result<bool> {
        let mut cmd = Vec::with_capacity(ARCTIC_HEADER.len() + 1 + ARCTIC_IDENTIFY_PAYLOAD.len());
        cmd.extend_from_slice(&ARCTIC_HEADER);
        cmd.push(ARCTIC_CMD_IDENTIFY);
        cmd.extend_from_slice(&ARCTIC_IDENTIFY_PAYLOAD);

        serial.flush_rx()?;
        if serial.write(&cmd)? != cmd.len() {
            return Ok(false);
        }
        let mut resp = [0u8; 15];
        let n = serial.read(&mut resp, 100)?;
        if n != 15 || resp[0] != ARCTIC_CMD_IDENTIFY {
            return Ok(false);
        }
        let xor_sum = resp[1..13].iter().fold(0u8, |a, &b| a ^ b);
        let add_sum = resp[1..13].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        Ok(resp[13] == xor_sum && resp[14] == add_sum)
    }

    pub fn build_set_channels_packet(colors: &[RgbColor]) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(ARCTIC_HEADER.len() + 1 + colors.len() * 3);
        pkt.extend_from_slice(&ARCTIC_HEADER);
        pkt.push(ARCTIC_CMD_SET_RGB);
        for &c in colors {
            pkt.push(c.r().min(254));
            pkt.push(c.g().min(254));
            pkt.push(c.b().min(254));
        }
        pkt
    }
}

impl Drop for ArcticController {
    fn drop(&mut self) {
        let _ = self.serial.set_dtr(false);
    }
}

impl RgbController for ArcticController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let pkt = Self::build_set_channels_packet(&self.state.colors);
        self.serial.write(&pkt)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_arctic(ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for p in ports {
        if p.vendor_id == Some(ARCTIC_VID) && p.product_id == Some(ARCTIC_PID) {
            let cfg = SerialConfig {
                baud: 250_000,
                data_bits: 8,
                stop_bits: SerialStopBits::Two,
                parity: SerialParity::None,
            };
            if let Ok(sp) = NativeSerialPort::open(&p.port_path, cfg)
                && let Ok(ctrl) = ArcticController::with_serial(Box::new(sp))
            {
                out.push(Box::new(ctrl));
            }
        }
    }
    out
}

// ============================================================================
// 15. BlinkyTapeController (USB Serial 1D50:605E, 115200 8N1)
// ============================================================================

pub const BLINKINLABS_VID: u16 = 0x1D50;
pub const BLINKYTAPE_PID: u16 = 0x605E;

pub struct BlinkyTapeController {
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl BlinkyTapeController {
    pub fn with_serial(serial: Box<dyn SerialTransport>) -> Self {
        let location = format!("COM: {}", serial.port_name());
        let mut state = ControllerState {
            name: "BlinkyTape".into(),
            vendor: "Blinkinlabs".into(),
            description: "BlinkyTape Controller Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Addressable RGB Header".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 512,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: Vec::new(),
            colors: Vec::new(),
        };
        state.setup_colors();
        Self { serial, state }
    }

    pub fn build_packet(colors: &[RgbColor]) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(colors.len() * 3 + 1);
        for &c in colors {
            pkt.push(c.r().min(254));
            pkt.push(c.g().min(254));
            pkt.push(c.b().min(254));
        }
        pkt.push(0xFF);
        pkt
    }
}

impl RgbController for BlinkyTapeController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let pkt = Self::build_packet(&self.state.colors);
        self.serial.write(&pkt)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_blinkytape(ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for p in ports {
        if p.vendor_id == Some(BLINKINLABS_VID) && p.product_id == Some(BLINKYTAPE_PID) {
            match NativeSerialPort::open_baud(&p.port_path, 115_200) {
                Ok(sp) => out.push(Box::new(BlinkyTapeController::with_serial(Box::new(sp)))),
                Err(e) => warn!("BlinkyTape failed to open {}: {e}", p.port_path),
            }
        }
    }
    out
}

// ============================================================================
// 16. DMXController (Serial 250000 8N2 + BREAK)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmxDevice {
    pub name: String,
    pub port: String,
    pub keepalive_time: u32,
    pub red_channel: usize,
    pub green_channel: usize,
    pub blue_channel: usize,
    pub brightness_channel: usize,
}

pub struct DmxController {
    devices: Vec<DmxDevice>,
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl DmxController {
    pub fn with_serial(devices: Vec<DmxDevice>, mut serial: Box<dyn SerialTransport>) -> Self {
        let _ = serial.set_rts(false);
        let name = if devices.len() == 1 {
            devices[0].name.clone()
        } else {
            "DMX Device Group".to_string()
        };
        let port_str = devices.first().map(|d| d.port.as_str()).unwrap_or("");
        let location = format!("DMX: {port_str}");

        let mut zones = Vec::with_capacity(devices.len());
        let mut leds = Vec::with_capacity(devices.len());
        for d in &devices {
            zones.push(Zone {
                name: d.name.clone(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            leds.push(Led {
                name: format!("{} LED 0", d.name),
                value: 0,
            });
        }

        let mut state = ControllerState {
            name,
            vendor: String::new(),
            description: "DMX Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness: 255,
                brightness_min: 0,
                brightness_max: 255,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            devices,
            serial,
            state,
        }
    }

    pub fn build_dmx_frame(&self) -> [u8; 513] {
        let mut dmx_data = [0u8; 513];
        let brightness = self
            .state
            .modes
            .first()
            .map(|m| m.brightness as u8)
            .unwrap_or(255);
        for (idx, dev) in self.devices.iter().enumerate() {
            let c = self.state.colors.get(idx).copied().unwrap_or_default();
            if dev.brightness_channel > 0 && dev.brightness_channel < 513 {
                dmx_data[dev.brightness_channel] = brightness;
            }
            if dev.red_channel > 0 && dev.red_channel < 513 {
                dmx_data[dev.red_channel] = c.r();
            }
            if dev.green_channel > 0 && dev.green_channel < 513 {
                dmx_data[dev.green_channel] = c.g();
            }
            if dev.blue_channel > 0 && dev.blue_channel < 513 {
                dmx_data[dev.blue_channel] = c.b();
            }
        }
        dmx_data
    }
}

impl RgbController for DmxController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let frame = self.build_dmx_frame();
        self.serial.send_break(1)?;
        self.serial.write(&frame)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_dmx(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("DMXDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    let mut group = Vec::new();
    for entry in devices {
        let port = entry
            .get("port")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if port.is_empty() {
            continue;
        }
        group.push(DmxDevice {
            name: entry
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            port,
            keepalive_time: entry
                .get("keepalive_time")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            red_channel: entry
                .get("red_channel")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize,
            green_channel: entry
                .get("green_channel")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize,
            blue_channel: entry
                .get("blue_channel")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize,
            brightness_channel: entry
                .get("brightness_channel")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize,
        });
    }
    if let Some(first) = group.first() {
        let cfg = SerialConfig {
            baud: 250_000,
            data_bits: 8,
            stop_bits: SerialStopBits::Two,
            parity: SerialParity::None,
        };
        match NativeSerialPort::open(&first.port, cfg) {
            Ok(sp) => out.push(Box::new(DmxController::with_serial(group, Box::new(sp)))),
            Err(e) => warn!("DMX failed to open {}: {e}", first.port),
        }
    }
    out
}

// ============================================================================
// 17. DygmaRaiseController (USB Serial 1209:2201 Focus protocol)
// ============================================================================

pub const DYGMA_RAISE_VID: u16 = 0x1209;
pub const DYGMA_RAISE_PID: u16 = 0x2201;

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const DYGMA_KB_MATRIX: [u32; 6 * 14] = [
     0,  1,  2,  3,  4,  5,  6, 39, 38, 37, 36, 35, 34, 33,
     7,  8,  9, 10, 11, 12, 47, 46, 45, 44, 43, 42, 41, 40,
    13, 14, 15, 16, 17, 18, 54, 53, 52, 51, 50, 49, 48, NA,
    19, 20, 21, 22, 23, 24, 25, 60, 59, 58, 57, 56, 55, NA,
    26, 27, 28, NA, 29, 30, NA, 66, 65, NA, 64, 63, 62, 61,
    NA, NA, NA, NA, 31, 32, NA, 68, 67, NA, NA, NA, NA, NA,
];

#[rustfmt::skip]
const DYGMA_UNDERGLOW_MATRIX: [u32; 11 * 14] = [
     2,  3,  4,  5,  6,  7, NA, 38, 37, 36, 35, 34, 33, 32,
     1, NA, NA, NA, NA,  8, NA, 39, NA, NA, NA, NA, NA, 31,
     0, NA, NA, NA, NA,  9, NA, 40, NA, NA, NA, NA, NA, 30,
    29, NA, NA, NA, NA, 10, NA, 41, NA, NA, NA, NA, NA, 61,
    28, NA, NA, NA, NA, 11, NA, 42, NA, NA, NA, NA, NA, 60,
    27, NA, NA, NA, NA, 12, NA, 43, NA, NA, NA, NA, NA, 59,
    26, NA, NA, NA, NA, 13, NA, 44, NA, NA, NA, NA, NA, 58,
    25, NA, NA, NA, NA, 14, NA, 45, NA, NA, NA, NA, NA, 57,
    24, NA, NA, NA, NA, 15, NA, 46, NA, NA, NA, NA, NA, 56,
    23, NA, NA, NA, NA, 16, NA, 47, NA, NA, NA, NA, NA, 55,
    22, 21, 20, 19, 18, 17, NA, 48, 49, 50, 51, 52, 53, 54,
];

const DYGMA_KEY_NAMES: [&str; 69] = [
    "Key: Escape",
    "Key: 1",
    "Key: 2",
    "Key: 3",
    "Key: 4",
    "Key: 5",
    "Key: 6",
    "Key: Tab",
    "Key: Q",
    "Key: W",
    "Key: E",
    "Key: R",
    "Key: T",
    "Key: Caps Lock",
    "Key: A",
    "Key: S",
    "Key: D",
    "Key: F",
    "Key: G",
    "Key: Left Shift",
    "Key: \\ (ISO)",
    "Key: Z",
    "Key: X",
    "Key: C",
    "Key: V",
    "Key: B",
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: T1",
    "Key: T2",
    "Key: T3",
    "Key: T4",
    "Key: Backspace",
    "Key: =",
    "Key: -",
    "Key: 0",
    "Key: 9",
    "Key: 8",
    "Key: 7",
    "Key: Enter",
    "Key: ]",
    "Key: [",
    "Key: P",
    "Key: O",
    "Key: I",
    "Key: U",
    "Key: Y",
    "Key: #",
    "Key: '",
    "Key: ;",
    "Key: L",
    "Key: K",
    "Key: J",
    "Key: H",
    "Key: Right Shift",
    "Key: /",
    "Key: .",
    "Key: ,",
    "Key: M",
    "Key: N",
    "Key: Right Control",
    "Key: Right Windows",
    "Key: Right Fn",
    "Key: Right Alt",
    "Key: T6",
    "Key: T5",
    "Key: T8",
    "Key: T7",
];

pub struct DygmaRaiseController {
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl DygmaRaiseController {
    pub fn with_serial(serial: Box<dyn SerialTransport>) -> Self {
        let location = format!("COM: {}", serial.port_name());
        let zones = vec![
            Zone {
                name: "Keyboard".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: 69,
                leds_min: 69,
                leds_max: 69,
                matrix_map: Some(MatrixMap {
                    height: 6,
                    width: 14,
                    map: DYGMA_KB_MATRIX.to_vec(),
                }),
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Underglow".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: 62,
                leds_min: 62,
                leds_max: 62,
                matrix_map: Some(MatrixMap {
                    height: 11,
                    width: 14,
                    map: DYGMA_UNDERGLOW_MATRIX.to_vec(),
                }),
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Neuron".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            },
        ];

        let mut leds = Vec::with_capacity(132);
        for (idx, &kname) in DYGMA_KEY_NAMES.iter().enumerate() {
            leds.push(Led {
                name: kname.into(),
                value: idx as u32,
            });
        }
        for i in 0..62u32 {
            leds.push(Led {
                name: "Underglow".into(),
                value: 69 + i,
            });
        }
        leds.push(Led {
            name: "Neuron".into(),
            value: 131,
        });

        let mut state = ControllerState {
            name: "Raise".into(),
            vendor: "Dygma".into(),
            description: "Dygma Raise Split Mech KB".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { serial, state }
    }

    pub fn format_focus_led_theme(colors: &[RgbColor]) -> String {
        use std::fmt::Write as _;
        let mut s = String::from("led.theme");
        for &c in colors {
            let _ = write!(s, " {} {} {}", c.r(), c.g(), c.b());
        }
        s.push('\n');
        s
    }
}

impl RgbController for DygmaRaiseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let cmd = Self::format_focus_led_theme(&self.state.colors);
        self.serial.write(cmd.as_bytes())?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_dygma_raise(ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for p in ports {
        if p.vendor_id == Some(DYGMA_RAISE_VID) && p.product_id == Some(DYGMA_RAISE_PID) {
            match NativeSerialPort::open_baud(&p.port_path, 115_200) {
                Ok(sp) => out.push(Box::new(DygmaRaiseController::with_serial(Box::new(sp)))),
                Err(e) => warn!("Dygma Raise failed to open {}: {e}", p.port_path),
            }
        }
    }
    out
}

// ============================================================================
// 18. FanBusController (Serial 38400 via FanBusDevices)
// ============================================================================

pub struct FanBusInterface {
    serial: Box<dyn SerialTransport>,
    half_duplex: bool,
    queue: Vec<u8>,
}

impl FanBusInterface {
    pub fn new(mut serial: Box<dyn SerialTransport>) -> Self {
        let mut buf = [0u8; 6];
        while let Ok(n) = serial.read(&mut buf, 5) {
            if n == 0 {
                break;
            }
        }
        let _ = serial.write(&[0xFF]);
        let half_duplex = matches!(serial.read(&mut buf, 20), Ok(n) if n > 0);
        Self {
            serial,
            half_duplex,
            queue: Vec::new(),
        }
    }

    pub fn read_reg(&mut self, dev_addr: u8, int_addr: u8) -> Option<u8> {
        let msg = [0x01, int_addr, dev_addr, 0x00, 0xFF];
        if self.serial.write(&msg).is_err() {
            return None;
        }
        let mut buf = [0u8; 6];
        if self.half_duplex {
            if matches!(self.serial.read(&mut buf, 20), Ok(6)) {
                Some(buf[5])
            } else {
                None
            }
        } else if matches!(self.serial.read(&mut buf, 20), Ok(1)) {
            Some(buf[0])
        } else {
            None
        }
    }

    pub fn write_queue(&mut self, dev_addr: u8, int_addr: u8, val: u8) {
        self.queue
            .extend_from_slice(&[0x00, int_addr, dev_addr, val, 0xFF]);
    }

    pub fn process_queue(&mut self) -> Result<usize> {
        if self.queue.is_empty() {
            return Ok(0);
        }
        let n = self.serial.write(&self.queue)?;
        self.queue.clear();
        Ok(n)
    }

    pub fn detect_controllers(&mut self) -> Vec<u8> {
        let mut found = Vec::new();
        for addr in 0x03u8..0xFF {
            if self.read_reg(addr, 0x00).is_some() {
                found.push(addr);
            }
        }
        found
    }
}

pub struct FanBusController {
    bus: FanBusInterface,
    dev_addr: u8,
    state: ControllerState,
}

impl FanBusController {
    pub fn with_serial(serial: Box<dyn SerialTransport>, dev_addr: u8) -> Self {
        let bus = FanBusInterface::new(serial);
        Self::with_interface(bus, dev_addr)
    }

    pub fn with_interface(bus: FanBusInterface, dev_addr: u8) -> Self {
        let location = format!("FanBus: {}:{}", bus.serial.port_name(), dev_addr);
        let leds = (0..4u32)
            .map(|i| Led {
                name: format!("LED {i}"),
                value: i,
            })
            .collect();
        let mut state = ControllerState {
            name: "FanBus Device".into(),
            vendor: String::new(),
            description: "FanBus Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Cooler,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Fan LEDs".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 4,
                leds_min: 4,
                leds_max: 4,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Self {
            bus,
            dev_addr,
            state,
        }
    }
}

impl RgbController for FanBusController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for led_idx in 0..4u8 {
            let c = self
                .state
                .colors
                .get(led_idx as usize)
                .copied()
                .unwrap_or_default();
            self.bus.write_queue(self.dev_addr, 0x10 + led_idx * 3, c.r());
            self.bus.write_queue(self.dev_addr, 0x11 + led_idx * 3, c.g());
            self.bus.write_queue(self.dev_addr, 0x12 + led_idx * 3, c.b());
        }
        self.bus.write_queue(self.dev_addr, 0x0C, 0x01);
        self.bus.process_queue()?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_fanbus(
    settings: &SettingsManager,
    _i2c_buses: &[I2cBusInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("FanBusDevices") else {
        return out;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return out;
    };
    for entry in devices {
        let Some(port) = entry.get("port").and_then(|v| v.as_str()) else {
            continue;
        };
        let Ok(sp) = NativeSerialPort::open_baud(port, 38_400) else {
            continue;
        };
        let mut iface = FanBusInterface::new(Box::new(sp));
        let addrs = iface.detect_controllers();
        drop(iface);
        for addr in addrs {
            if let Ok(sp_dev) = NativeSerialPort::open_baud(port, 38_400) {
                out.push(Box::new(FanBusController::with_serial(
                    Box::new(sp_dev),
                    addr,
                )));
            }
        }
    }
    out
}
