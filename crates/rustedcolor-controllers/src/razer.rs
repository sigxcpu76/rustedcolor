use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use std::thread;
use std::time::Duration;
use tracing::{debug, info, warn};

pub const RAZER_VID: u16 = 0x1532;
pub const RAZER_COBRA_PID: u16 = 0x00A3;

struct RazerDeviceSpec {
    pid: u16,
    name: &'static str,
    device_type: DeviceType,
    transaction_id: u8,
    led_id: u8,
    rows: u32,
    cols: u32,
    zone_name: &'static str,
}

const RAZER_DEVICES: &[RazerDeviceSpec] = &[
    RazerDeviceSpec { pid: 0x00A3, name: "Razer Cobra", device_type: DeviceType::Mouse, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zone_name: "Logo" },
    RazerDeviceSpec { pid: 0x00AF, name: "Razer Cobra Pro (Wired)", device_type: DeviceType::Mouse, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 11, zone_name: "Underglow" },
    RazerDeviceSpec { pid: 0x0084, name: "Razer DeathAdder V2", device_type: DeviceType::Mouse, transaction_id: 0x1F, led_id: 0x04, rows: 1, cols: 2, zone_name: "Mouse" },
    RazerDeviceSpec { pid: 0x008A, name: "Razer Viper Mini", device_type: DeviceType::Mouse, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 1, zone_name: "Logo" },
    RazerDeviceSpec { pid: 0x0078, name: "Razer Viper", device_type: DeviceType::Mouse, transaction_id: 0x3F, led_id: 0x04, rows: 1, cols: 1, zone_name: "Logo" },
    RazerDeviceSpec { pid: 0x007A, name: "Razer Viper Ultimate (Wired)", device_type: DeviceType::Mouse, transaction_id: 0x3F, led_id: 0x04, rows: 1, cols: 1, zone_name: "Logo" },
    RazerDeviceSpec { pid: 0x0099, name: "Razer Basilisk V3", device_type: DeviceType::Mouse, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 11, zone_name: "Underglow" },
    RazerDeviceSpec { pid: 0x0096, name: "Razer Naga X", device_type: DeviceType::Mouse, transaction_id: 0x1F, led_id: 0x05, rows: 1, cols: 2, zone_name: "Mouse" },
    RazerDeviceSpec { pid: 0x0C04, name: "Razer Firefly V2", device_type: DeviceType::Mousemat, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 19, zone_name: "Mousemat" },
    RazerDeviceSpec { pid: 0x0C02, name: "Razer Goliathus Extended Chroma", device_type: DeviceType::Mousemat, transaction_id: 0x3F, led_id: 0x05, rows: 1, cols: 1, zone_name: "Mousemat" },
];

const RAZER_REPORT_LEN: usize = 91; // 1 byte report_id + 90 byte payload

const MODE_DIRECT: i32 = 0xFFFF;
const MODE_OFF: i32 = 0x00;
const MODE_STATIC: i32 = 0x01;
const MODE_BREATHING: i32 = 0x02;
const MODE_SPECTRUM_CYCLE: i32 = 0x03;
const MODE_REACTIVE: i32 = 0x05;

pub struct RazerController {
    dev: Box<dyn HidTransport>,
    transaction_id: u8,
    led_id: u8,
    cols: u32,
    state: ControllerState,
}

impl RazerController {
    fn open_spec(dev: Box<dyn HidTransport>, spec: &RazerDeviceSpec, location: String) -> Result<Self> {
        let led_count = (spec.rows * spec.cols).max(1);
        let leds: Vec<Led> = (0..led_count)
            .map(|i| Led {
                name: if led_count == 1 {
                    spec.zone_name.into()
                } else {
                    format!("{} LED {}", spec.zone_name, i + 1)
                },
                value: i,
            })
            .collect();

        let mut ctrl = Self {
            dev,
            transaction_id: spec.transaction_id,
            led_id: spec.led_id,
            cols: spec.cols.max(1),
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Razer".into(),
                description: "Razer Extended Matrix Device".into(),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: spec.device_type,
                flags: ControllerFlags::LOCAL,
                modes: build_cobra_modes(),
                active_mode: 0,
                zones: vec![Zone {
                    name: spec.zone_name.into(),
                    zone_type: if led_count > 1 { ZoneType::Linear } else { ZoneType::Single },
                    start_idx: 0,
                    leds_count: led_count,
                    leds_min: led_count,
                    leds_max: led_count,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                }],
                leds,
                colors: vec![RgbColor::BLACK; led_count as usize],
            },
        };

        if let Ok(fw) = ctrl.query_firmware() {
            ctrl.state.version = fw;
        }
        if let Ok(serial) = ctrl.query_serial() {
            ctrl.state.serial = serial;
        }
        info!(
            "Initialized {} (FW: {}, Serial: {})",
            ctrl.state.name, ctrl.state.version, ctrl.state.serial
        );
        Ok(ctrl)
    }

    fn build_report(&self, command_class: u8, command_id: u8, data_size: u8, args: &[u8]) -> [u8; RAZER_REPORT_LEN] {
        let mut buf = [0u8; RAZER_REPORT_LEN];
        buf[0] = 0x00; // report_id
        buf[1] = 0x00; // status
        buf[2] = self.transaction_id;
        buf[3] = 0x00; // remaining_packets hi
        buf[4] = 0x00; // remaining_packets lo
        buf[5] = 0x00; // protocol_type
        buf[6] = data_size;
        buf[7] = command_class;
        buf[8] = command_id;
        let copy_len = args.len().min(80);
        buf[9..9 + copy_len].copy_from_slice(&args[..copy_len]);

        // CRC: XOR of bytes 3..=88 (which corresponds to struct bytes 2..=87 after report_id)
        let mut crc: u8 = 0;
        for &b in &buf[3..=88] {
            crc ^= b;
        }
        buf[89] = crc;
        buf[90] = 0x00;
        buf
    }

    fn send_and_recv(
        &self,
        command_class: u8,
        command_id: u8,
        data_size: u8,
        args: &[u8],
    ) -> Result<[u8; RAZER_REPORT_LEN]> {
        let req = self.build_report(command_class, command_id, data_size, args);
        self.dev.send_feature_report(&req)?;
        thread::sleep(Duration::from_micros(800));
        let mut resp = [0u8; RAZER_REPORT_LEN];
        resp[0] = 0x00;
        let _ = self.dev.get_feature_report(&mut resp);
        Ok(resp)
    }

    fn query_firmware(&self) -> Result<String> {
        let resp = self.send_and_recv(0x00, 0x81, 0x02, &[])?;
        Ok(format!("v{}.{}", resp[9], resp[10]))
    }

    fn query_serial(&self) -> Result<String> {
        let resp = self.send_and_recv(0x00, 0x82, 0x16, &[])?;
        let s: String = resp[9..31]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();
        Ok(s)
    }

    fn set_brightness(&self, brightness: u8) -> Result<()> {
        let args = [0x00, self.led_id, brightness];
        let _ = self.send_and_recv(0x0F, 0x04, 0x03, &args)?;
        Ok(())
    }

    fn send_direct_colors(&self, colors: &[RgbColor]) -> Result<()> {
        let count = colors.len().min(self.cols as usize).min(24);
        if count == 0 {
            return Ok(());
        }
        let mut frame_args = [0u8; 80];
        frame_args[2] = 0x00; // row = 0
        frame_args[3] = 0x00; // start_col = 0
        frame_args[4] = (count - 1) as u8; // stop_col
        for (i, c) in colors.iter().take(count).enumerate() {
            frame_args[5 + i * 3] = c.r();
            frame_args[6 + i * 3] = c.g();
            frame_args[7 + i * 3] = c.b();
        }
        let data_size = (5 + count * 3) as u8;
        let _ = self.send_and_recv(0x0F, 0x03, data_size, &frame_args[..data_size as usize])?;

        // Activate custom frame effect (0x0F:0x02, effect = 0x08)
        let mut mode_args = [0u8; 12];
        mode_args[0] = 0x00; // storage: NOSTORE
        mode_args[1] = 0x00; // led_id = 0 for custom frame
        mode_args[2] = 0x08; // custom frame
        let _ = self.send_and_recv(0x0F, 0x02, 0x0C, &mode_args)?;
        Ok(())
    }

    fn send_extended_effect(&self, effect_id: u8, flags: u8, rate: u8, colors: &[RgbColor]) -> Result<()> {
        let mut args = [0u8; 16];
        args[0] = 0x00; // storage
        args[1] = self.led_id;
        args[2] = effect_id;
        args[3] = flags;
        args[4] = rate;
        let count = colors.len().min(2);
        args[5] = count as u8;
        for (i, c) in colors.iter().take(count).enumerate() {
            args[6 + i * 3] = c.r();
            args[7 + i * 3] = c.g();
            args[8 + i * 3] = c.b();
        }
        let data_size = (6 + count * 3) as u8;
        let _ = self.send_and_recv(0x0F, 0x02, data_size, &args)?;
        Ok(())
    }
}

impl RgbController for RazerController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let active_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MODE_DIRECT);

        if active_val == MODE_DIRECT {
            self.send_direct_colors(&self.state.colors)?;
        } else if active_val == MODE_STATIC {
            let color = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
            self.send_extended_effect(0x01, 0x00, 0x00, &[color])?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            let _ = self.set_brightness(mode.brightness.min(255) as u8);
        }
        match mode.value {
            MODE_DIRECT => {
                self.send_direct_colors(&self.state.colors)?;
            }
            MODE_OFF => {
                self.send_extended_effect(0x00, 0x00, 0x00, &[])?;
            }
            MODE_STATIC => {
                let color = self.state.colors.first().copied().unwrap_or(RgbColor::WHITE);
                self.send_extended_effect(0x01, 0x00, 0x00, &[color])?;
            }
            MODE_BREATHING => match mode.color_mode {
                ModeColorMode::Random => {
                    self.send_extended_effect(0x02, 0x00, 0x00, &[])?;
                }
                _ => {
                    let cols = if mode.colors.is_empty() {
                        vec![RgbColor::GREEN]
                    } else {
                        mode.colors.clone()
                    };
                    self.send_extended_effect(0x02, cols.len().min(2) as u8, 0x00, &cols)?;
                }
            },
            MODE_SPECTRUM_CYCLE => {
                self.send_extended_effect(0x03, 0x00, 0x00, &[])?;
            }
            MODE_REACTIVE => {
                let speed = mode.speed.clamp(1, 4) as u8;
                let col = mode.colors.first().copied().unwrap_or(RgbColor::GREEN);
                self.send_extended_effect(0x05, 0x00, speed, &[col])?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn build_cobra_modes() -> Vec<Mode> {
    vec![
        Mode {
            name: "Direct".into(),
            value: MODE_DIRECT,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 255,
            brightness: 255,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Off".into(),
            value: MODE_OFF,
            flags: ModeFlags::empty(),
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Static".into(),
            value: MODE_STATIC,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 255,
            brightness: 255,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Breathing".into(),
            value: MODE_BREATHING,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_RANDOM_COLOR
                | ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 255,
            brightness: 255,
            colors_min: 1,
            colors_max: 2,
            color_mode: ModeColorMode::ModeSpecific,
            colors: vec![RgbColor::GREEN],
            ..Default::default()
        },
        Mode {
            name: "Spectrum Cycle".into(),
            value: MODE_SPECTRUM_CYCLE,
            flags: ModeFlags::HAS_BRIGHTNESS,
            brightness_min: 0,
            brightness_max: 255,
            brightness: 255,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
        Mode {
            name: "Reactive".into(),
            value: MODE_REACTIVE,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                | ModeFlags::HAS_BRIGHTNESS,
            speed_min: 4,
            speed_max: 1,
            speed: 2,
            brightness_min: 0,
            brightness_max: 255,
            brightness: 255,
            colors_min: 1,
            colors_max: 1,
            color_mode: ModeColorMode::ModeSpecific,
            colors: vec![RgbColor::GREEN],
            ..Default::default()
        },
    ]
}

/// HID detector for supported Razer Extended Matrix devices.
pub fn detect_razer(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != RAZER_VID {
            continue;
        }
        let Some(spec) = RAZER_DEVICES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if info.interface_number != 0 {
            continue;
        }
        if info.usage_page != 0 && (info.usage_page != 0x01 || info.usage != 0x02) {
            continue;
        }
        if !seen_paths.insert(info.path_str.clone()) {
            continue;
        }
        debug!("Opening {} at {}", spec.name, info.path_str);
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match RazerController::open_spec(Box::new(dev), spec, format!("HID: {}", info.path_str)) {
                Ok(ctrl) => found.push(Box::new(ctrl)),
                Err(e) => warn!("Failed to init {} at {}: {e}", spec.name, info.path_str),
            },
            Err(e) => warn!("Failed to open {} at {}: {e}", spec.name, info.path_str),
        }
    }
    found
}
