use std::collections::{HashMap, HashSet};

use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDetectorFn, HidDeviceInfo, HidTransport, Led, MatrixMap, Mode,
    ModeColorMode, ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use crate::batch_hid_keyboards::common::{detect_matching_hid, key_names::*, open_hid_transport, HidMatch};
use crate::batch_hid_keyboards::keyboard_layout::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardLed, KeyboardMapFillType, KeyboardOpcode,
    KeyboardSize, LayoutValues,
};

const SINOWEALTH_VID: u16 = 0x258A;

const GLORIOUS_MODEL_O_PID: u16 = 0x0036;
const GLORIOUS_MODEL_OW_PID1: u16 = 0x2022;
const GLORIOUS_MODEL_OW_PID2: u16 = 0x2011;
const GLORIOUS_MODEL_D_PID: u16 = 0x0033;
const GLORIOUS_MODEL_DW_PID1: u16 = 0x2023;
const GLORIOUS_MODEL_DW_PID2: u16 = 0x2012;
const EVEREST_GT100_PID: u16 = 0x0029;
const ZET_FURY_PRO_PID: u16 = 0x1007;
const GENESIS_THOR_300_PID: u16 = 0x0090;
const GENESIS_XENON_200_PID: u16 = 0x1007;
const RGB_KEYBOARD_010C_PID: u16 = 0x010C;

const MAX_EXPECTED_REPORT_SIZE: usize = 2048;

struct ProbeSpec<'a> {
    report_id: u8,
    size: usize,
    cmd_buf: Option<&'a [u8]>,
}

pub(super) fn feature_report_len_matches(report_id: u8, expected_size: usize, actual_len: usize) -> bool {
    actual_len >= expected_size.min(MAX_EXPECTED_REPORT_SIZE)
        || (actual_len > 0 && expected_size <= 160)
        || (report_id == 0x04 && actual_len >= SINOWEALTH_CONFIG_SIZE_MIN)
}

struct ProbedHandle {
    dev: Box<dyn HidTransport>,
    path: String,
    cmd_dev: Option<Box<dyn HidTransport>>,
    response: Vec<u8>,
}

fn probe_usages(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    info: &HidDeviceInfo,
    expected_count: usize,
    specs: &[ProbeSpec<'_>],
    claimed: &mut HashSet<String>,
) -> Option<Vec<ProbedHandle>> {
    if claimed.contains(&info.path_str) {
        return None;
    }

    let mut matching_devs_info: Vec<&HidDeviceInfo> = Vec::new();
    let mut matching_paths: Vec<String> = Vec::new();
    for d in devices {
        if d.vendor_id == info.vendor_id
            && d.product_id == info.product_id
            && d.usage_page == info.usage_page
            && !claimed.contains(&d.path_str)
            && !matching_paths.contains(&d.path_str)
        {
            matching_paths.push(d.path_str.clone());
            matching_devs_info.push(d);
        }
    }

    if matching_paths.len() < expected_count {
        return None;
    }

    let mut matching_devs: Vec<Option<Box<dyn HidTransport>>> = matching_devs_info
        .iter()
        .map(|d| open_hid_transport(api, d))
        .collect();

    let mut results: Vec<ProbedHandle> = Vec::with_capacity(specs.len());
    let mut newly_claimed: Vec<String> = Vec::new();

    for spec in specs {
        let mut cmd_idx: Option<usize> = None;
        if let Some(cmd) = spec.cmd_buf {
            for (i, slot) in matching_devs.iter().enumerate() {
                if let Some(dev) = slot.as_ref() {
                    if dev.send_feature_report(cmd).is_ok() {
                        cmd_idx = Some(i);
                        break;
                    }
                }
            }
            if cmd_idx.is_none() {
                return None;
            }
        }

        let mut found_idx: Option<usize> = None;
        let mut found_resp: Vec<u8> = Vec::new();
        for (i, slot) in matching_devs.iter().enumerate() {
            if let Some(dev) = slot.as_ref() {
                let mut tmp = vec![0u8; spec.size.min(MAX_EXPECTED_REPORT_SIZE)];
                tmp[0] = spec.report_id;
                if let Ok(n) = dev.get_feature_report(&mut tmp) {
                    if feature_report_len_matches(spec.report_id, spec.size, n) {
                        found_idx = Some(i);
                        found_resp = tmp[..n].to_vec();
                        break;
                    }
                }
            }
        }

        let dev_idx = found_idx?;
        let dev = matching_devs[dev_idx].take()?;
        let dev_path = matching_paths[dev_idx].clone();
        newly_claimed.push(dev_path.clone());

        let cmd_dev = if let Some(ci) = cmd_idx {
            if ci == dev_idx {
                None
            } else {
                newly_claimed.push(matching_paths[ci].clone());
                matching_devs[ci].take()
            }
        } else {
            None
        };

        results.push(ProbedHandle {
            dev,
            path: dev_path,
            cmd_dev,
            response: found_resp,
        });
    }

    for p in newly_claimed {
        claimed.insert(p);
    }
    Some(results)
}

// =========================================================================
// 1. Sinowealth Mouse (Glorious Model O/D, Everest GT-100)
// =========================================================================

const SINOWEALTH_CONFIG_SIZE: usize = 167;
const SINOWEALTH_CONFIG_SIZE_MIN: usize = 131;
const SINOWEALTH_CONFIG_REPORT_SIZE: usize = 520;

const GLORIOUS_MODE_OFF: i32 = 0x00;
const GLORIOUS_MODE_RAINBOW: i32 = 0x01;
const GLORIOUS_MODE_STATIC: i32 = 0x02;
const GLORIOUS_MODE_SPECTRUM_BREATHING: i32 = 0x03;
const GLORIOUS_MODE_TAIL: i32 = 0x04;
const GLORIOUS_MODE_SPECTRUM_CYCLE: i32 = 0x05;
const GLORIOUS_MODE_RAVE: i32 = 0x07;
const GLORIOUS_MODE_EPILEPSY: i32 = 0x08;
const GLORIOUS_MODE_WAVE: i32 = 0x09;
const GLORIOUS_MODE_BREATHING: i32 = 0x0A;

const GLORIOUS_SPEED_SLOW: u32 = 0x01;
const GLORIOUS_SPEED_NORMAL: u32 = 0x02;
const GLORIOUS_SPEED_FAST: u32 = 0x03;

const GLORIOUS_BRIGHTNESS_LOW: u32 = 0x01;
const GLORIOUS_BRIGHTNESS_NORMAL: u32 = 0x02;
const GLORIOUS_BRIGHTNESS_HIGH: u32 = 0x04;

pub struct SinowealthMouseController {
    dev_data: Box<dyn HidTransport>,
    dev_cmd: Option<Box<dyn HidTransport>>,
    state: ControllerState,
    device_config: [u8; SINOWEALTH_CONFIG_REPORT_SIZE],
}

impl SinowealthMouseController {
    pub fn new(
        dev_data: Box<dyn HidTransport>,
        dev_cmd: Option<Box<dyn HidTransport>>,
        path: &str,
        dev_name: &str,
    ) -> Self {
        let modes = vec![
            Mode {
                name: "Custom".to_string(),
                value: GLORIOUS_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: GLORIOUS_BRIGHTNESS_LOW,
                brightness: GLORIOUS_BRIGHTNESS_NORMAL,
                brightness_max: GLORIOUS_BRIGHTNESS_HIGH,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: GLORIOUS_MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".to_string(),
                value: GLORIOUS_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_UD
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                direction: ModeDirection::Up,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Seemless Breathing".to_string(),
                value: GLORIOUS_MODE_SPECTRUM_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                colors_min: 7,
                colors_max: 7,
                colors: vec![RgbColor::BLACK; 7],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Tail".to_string(),
                value: GLORIOUS_MODE_TAIL,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                brightness_min: GLORIOUS_BRIGHTNESS_LOW,
                brightness: GLORIOUS_BRIGHTNESS_NORMAL,
                brightness_max: GLORIOUS_BRIGHTNESS_HIGH,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: GLORIOUS_MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rave".to_string(),
                value: GLORIOUS_MODE_RAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                brightness_min: GLORIOUS_BRIGHTNESS_LOW,
                brightness: GLORIOUS_BRIGHTNESS_NORMAL,
                brightness_max: GLORIOUS_BRIGHTNESS_HIGH,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Epilepsy".to_string(),
                value: GLORIOUS_MODE_EPILEPSY,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: GLORIOUS_MODE_WAVE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                brightness_min: GLORIOUS_BRIGHTNESS_LOW,
                brightness: GLORIOUS_BRIGHTNESS_NORMAL,
                brightness_max: GLORIOUS_BRIGHTNESS_HIGH,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: GLORIOUS_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: GLORIOUS_SPEED_SLOW,
                speed: GLORIOUS_SPEED_NORMAL,
                speed_max: GLORIOUS_SPEED_FAST,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            device_type: DeviceType::Mouse,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Sinowealth".to_string();
        state.description = "Sinowealth Device".to_string();
        state.location = format!("HID: {}", path);
        state.zones = vec![Zone {
            name: "Mouse".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        state.leds = vec![Led {
            name: "Mouse LED".to_string(),
            value: 0,
        }];
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        Self {
            dev_data,
            dev_cmd,
            state,
            device_config: [0u8; SINOWEALTH_CONFIG_REPORT_SIZE],
        }
    }

    fn cmd_handle(&self) -> &dyn HidTransport {
        self.dev_cmd.as_deref().unwrap_or(self.dev_data.as_ref())
    }

    fn get_profile(&mut self) -> Option<usize> {
        let cmd = [0x05u8, 0x11, 0x00, 0x00, 0x00, 0x00];
        self.cmd_handle().send_feature_report(&cmd).ok()?;
        self.device_config.fill(0);
        self.device_config[0] = 0x04;
        let actual = self.dev_data.get_feature_report(&mut self.device_config).ok()?;
        if actual < SINOWEALTH_CONFIG_SIZE_MIN {
            return None;
        }
        Some(actual)
    }

    fn send_mode(
        &mut self,
        mode: i32,
        speed: u8,
        brightness: u8,
        direction: u8,
        col_buf: &[RgbColor],
    ) -> Result<()> {
        if self.get_profile().is_none() {
            anyhow::bail!("Sinowealth mouse profile read failed");
        }
        let mut usb_buf = [0u8; SINOWEALTH_CONFIG_REPORT_SIZE];
        usb_buf[..SINOWEALTH_CONFIG_SIZE].copy_from_slice(&self.device_config[..SINOWEALTH_CONFIG_SIZE]);
        usb_buf[0x03] = 0x7B;
        usb_buf[0x06] = 0x00;
        usb_buf[0x35] = mode as u8;

        match mode {
            GLORIOUS_MODE_RAINBOW => {
                usb_buf[0x36] = ((brightness & 0xF) << 4) | (speed & 0xF);
                usb_buf[0x37] = direction;
            }
            GLORIOUS_MODE_STATIC => {
                let c = col_buf.first().copied().unwrap_or(RgbColor::BLACK);
                usb_buf[0x38] = (brightness & 0xF) << 4;
                usb_buf[0x39] = c.r();
                usb_buf[0x3A] = c.b();
                usb_buf[0x3B] = c.g();
            }
            GLORIOUS_MODE_SPECTRUM_BREATHING => {
                usb_buf[0x3C] = ((brightness & 0xF) << 4) | (speed & 0xF);
                usb_buf[0x3D] = 0x07;
                for i in 0..7 {
                    let c = col_buf.get(i).copied().unwrap_or(RgbColor::BLACK);
                    usb_buf[0x3E + i * 3] = c.r();
                    usb_buf[0x3F + i * 3] = c.b();
                    usb_buf[0x40 + i * 3] = c.g();
                }
            }
            GLORIOUS_MODE_TAIL => {
                usb_buf[0x53] = ((brightness & 0xF) << 4) | (speed & 0xF);
            }
            GLORIOUS_MODE_SPECTRUM_CYCLE => {
                usb_buf[0x54] = ((brightness & 0xF) << 4) | (speed & 0xF);
            }
            GLORIOUS_MODE_RAVE => {
                let c0 = col_buf.first().copied().unwrap_or(RgbColor::BLACK);
                let c1 = col_buf.get(1).copied().unwrap_or(RgbColor::BLACK);
                usb_buf[0x74] = ((brightness & 0xF) << 4) | (speed & 0xF);
                usb_buf[0x75] = c0.r();
                usb_buf[0x76] = c0.b();
                usb_buf[0x77] = c0.g();
                usb_buf[0x78] = c1.r();
                usb_buf[0x79] = c1.b();
                usb_buf[0x7A] = c1.g();
            }
            GLORIOUS_MODE_WAVE => {
                usb_buf[0x7C] = ((brightness & 0xF) << 4) | (speed & 0xF);
            }
            GLORIOUS_MODE_BREATHING => {
                let c0 = col_buf.first().copied().unwrap_or(RgbColor::BLACK);
                usb_buf[0x7D] = ((brightness & 0xF) << 4) | (speed & 0xF);
                usb_buf[0x7E] = c0.r();
                usb_buf[0x7F] = c0.b();
                usb_buf[0x80] = c0.g();
            }
            _ => {}
        }

        self.dev_data.send_feature_report(&usb_buf)
    }
}

impl RgbController for SinowealthMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_mode()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_mode()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let speed = if m.flags.contains(ModeFlags::HAS_SPEED) {
            m.speed as u8
        } else {
            GLORIOUS_SPEED_FAST as u8
        };
        let brightness = if m.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            m.brightness as u8
        } else {
            GLORIOUS_BRIGHTNESS_HIGH as u8
        };
        let direction = if m.flags.intersects(
            ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD | ModeFlags::HAS_DIRECTION_HV,
        ) && m.direction == ModeDirection::Up
        {
            1
        } else {
            0
        };
        let val = m.value;
        match m.color_mode {
            ModeColorMode::None => self.send_mode(val, speed, brightness, direction, &[])?,
            ModeColorMode::PerLed => {
                let c = self.state.colors.clone();
                self.send_mode(val, speed, brightness, direction, &c)?;
            }
            ModeColorMode::ModeSpecific | ModeColorMode::Random => {
                let c = m.colors.clone();
                self.send_mode(val, speed, brightness, direction, &c)?;
            }
        }
        Ok(())
    }
}

// =========================================================================
// 2. ZET Fury Pro (PID 0x1007, 59-byte report 0x04)
// =========================================================================

const ZET_STATE_BUFFER_LENGTH: usize = 59;
const ZET_COLOR_BUFFER_LENGTH: usize = 21;

const ZET_FURY_PRO_LED_NAMES: [&str; 7] = [
    "Top Left",
    "Middle Left",
    "Bottom Left",
    "Bottom Middle",
    "Bottom Right",
    "Middle Right",
    "Top Right",
];

pub struct Sinowealth1007Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
    current_mode: u8,
    current_direction: u8,
    device_colors: [u8; ZET_COLOR_BUFFER_LENGTH],
}

impl Sinowealth1007Controller {
    pub fn new(dev: Box<dyn HidTransport>, path: &str, dev_name: &str) -> Self {
        let mk_spd = |name: &str, val: i32, flags: ModeFlags, cm: ModeColorMode, ncol: usize| Mode {
            name: name.to_string(),
            value: val,
            flags: flags | ModeFlags::AUTOMATIC_SAVE,
            color_mode: cm,
            speed_min: 1,
            speed_max: 3,
            speed: 2,
            colors_min: if cm == ModeColorMode::ModeSpecific || cm == ModeColorMode::Random {
                ncol as u32
            } else {
                0
            },
            colors_max: if cm == ModeColorMode::ModeSpecific || cm == ModeColorMode::Random {
                ncol as u32
            } else {
                0
            },
            colors: vec![RgbColor::BLACK; ncol],
            direction: ModeDirection::Right,
            ..Default::default()
        };

        let modes = vec![
            Mode {
                name: "Custom".to_string(),
                value: 0x60,
                flags: ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                speed: 2,
                brightness: 9,
                ..Default::default()
            },
            mk_spd("Rainbow Wave", 0x10, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::None, 0),
            Mode {
                name: "Static".to_string(),
                value: 0x20,
                flags: ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 1,
                brightness_max: 9,
                brightness: 9,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            mk_spd("Breathing", 0x30, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::ModeSpecific, 7),
            mk_spd("Pendulum", 0x40, ModeFlags::HAS_SPEED, ModeColorMode::None, 0),
            mk_spd("Spectrum Cycle", 0x50, ModeFlags::HAS_SPEED, ModeColorMode::None, 0),
            Mode {
                name: "Two Colors".to_string(),
                value: 0x70,
                flags: ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            mk_spd("Reactive", 0x80, ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_SPEED, ModeColorMode::Random, 7),
            mk_spd("Flicker", 0x90, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, ModeColorMode::None, 0),
            mk_spd("Rain", 0xA0, ModeFlags::HAS_SPEED, ModeColorMode::None, 0),
            mk_spd("Snake", 0xB0, ModeFlags::HAS_SPEED, ModeColorMode::None, 0),
        ];

        let leds: Vec<Led> = ZET_FURY_PRO_LED_NAMES
            .iter()
            .enumerate()
            .map(|(i, n)| Led {
                name: (*n).to_string(),
                value: i as u32,
            })
            .collect();

        let mut state = ControllerState {
            device_type: DeviceType::Mouse,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "ZET".to_string();
        state.description = "ZET Fury Pro Mouse Device".to_string();
        state.location = format!("HID: {}", path);
        state.zones = vec![Zone {
            name: "Mouse".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: 7,
            leds_max: 7,
            leds_count: 7,
            start_idx: 0,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        state.leds = leds;
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        Self {
            dev,
            state,
            current_mode: 0x62,
            current_direction: 0x00,
            device_colors: [0u8; ZET_COLOR_BUFFER_LENGTH],
        }
    }

    fn send_packet(&self) {
        let mut cfg = [0u8; ZET_STATE_BUFFER_LENGTH];
        cfg[0] = 0x04;
        if self.dev.get_feature_report(&mut cfg).is_err() {
            return;
        }
        cfg[21] = self.current_mode;
        cfg[22] = self.current_direction;
        cfg[23..23 + ZET_COLOR_BUFFER_LENGTH].copy_from_slice(&self.device_colors);
        let _ = self.dev.send_feature_report(&cfg);
    }

    fn set_led_colors(&mut self, cols: &[RgbColor]) {
        self.device_colors.fill(0);
        for (i, c) in cols.iter().take(7).enumerate() {
            let p = i * 3;
            self.device_colors[p] = c.r();
            self.device_colors[p + 1] = c.g();
            self.device_colors[p + 2] = c.b();
        }
        self.send_packet();
    }
}

impl RgbController for Sinowealth1007Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.clone();
        self.set_led_colors(&c);
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let m = &mut self.state.modes[self.state.active_mode];
        let mut random = if m.flags.contains(ModeFlags::HAS_RANDOM_COLOR) {
            0x07u8
        } else {
            0x00u8
        };
        if m.color_mode == ModeColorMode::Random {
            random = 0x80;
        }
        if m.value == 0x30 {
            random = 0x07;
        }
        if !m.flags.contains(ModeFlags::HAS_DIRECTION_LR) {
            m.direction = ModeDirection::Right;
        }
        let spd_or_lum = if m.speed != 0 { m.speed as u8 } else { m.brightness as u8 };
        let dir = if m.direction == ModeDirection::Left { 0x80 } else { 0x00 };
        let has_per_led = m.color_mode == ModeColorMode::PerLed;
        let mode_val = m.value as u8;
        let mode_colors = m.colors.clone();

        self.current_mode = mode_val.wrapping_add(if spd_or_lum != 0 { spd_or_lum } else { 2 });
        self.current_direction = if random != 0 { random } else { dir };
        if !has_per_led {
            self.set_led_colors(&mode_colors);
        }
        Ok(())
    }
}

// =========================================================================
// 3. Genesis Xenon 200 Mouse (PID 0x1007, 154-byte 0x04 + 9-byte 0x08)
// =========================================================================

const XENON_STATIC_BRIGHTNESS: [u8; 3] = [0x11, 0x51, 0xA1];
const XENON_BREATHING_SPEED: [u8; 3] = [0x51, 0x31, 0x11];
const XENON_SPECTRUM_SPEED: [u8; 3] = [0xC1, 0x81, 0x41];

pub struct GenesisXenon200Controller {
    dev: Box<dyn HidTransport>,
    cmd_dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl GenesisXenon200Controller {
    pub fn new(
        dev: Box<dyn HidTransport>,
        cmd_dev: Box<dyn HidTransport>,
        path: &str,
        dev_name: &str,
    ) -> Self {
        let modes = vec![
            Mode {
                name: "Static".to_string(),
                value: 0x18,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::ModeSpecific,
                brightness: 1,
                brightness_min: 0,
                brightness_max: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x12,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::ModeSpecific,
                speed: 1,
                speed_min: 0,
                speed_max: 2,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x14,
                flags: ModeFlags::HAS_SPEED | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                speed: 1,
                speed_min: 0,
                speed_max: 2,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x11,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            device_type: DeviceType::Mouse,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Genesis".to_string();
        state.description = "Genesis Xenon 200 Mouse Device".to_string();
        state.location = format!("HID: {}", path);
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        Self {
            dev,
            cmd_dev,
            state,
        }
    }
}

impl RgbController for GenesisXenon200Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        let color = if m.color_mode == ModeColorMode::ModeSpecific {
            m.colors.first().copied().unwrap_or(RgbColor::BLACK)
        } else {
            RgbColor::BLACK
        };
        let value = match m.value {
            0x18 => XENON_STATIC_BRIGHTNESS[(m.brightness as usize).min(2)],
            0x12 => XENON_BREATHING_SPEED[(m.speed as usize).min(2)],
            0x14 => XENON_SPECTRUM_SPEED[(m.speed as usize).min(2)],
            _ => 0,
        };
        let mut buf = [0u8; 154];
        buf[0] = 0x04;
        let _ = self.dev.get_feature_report(&mut buf);
        buf[0x5D] = m.value as u8;
        buf[0x60] = value;
        buf[0x61] = color.r();
        buf[0x62] = color.g();
        buf[0x63] = color.b();
        let _ = self.dev.send_feature_report(&buf);

        let mut cmd_buf = [0u8; 9];
        cmd_buf[0] = 0x08;
        let _ = self.cmd_dev.get_feature_report(&mut cmd_buf);
        let _ = self.cmd_dev.send_feature_report(&cmd_buf);
        Ok(())
    }
}

// =========================================================================
// 4. Glorious Model O / D Wireless (GMOW)
// =========================================================================

const GMOW_PACKET_SIZE: usize = 65;

pub struct SinowealthGmowController {
    dev: Box<dyn HidTransport>,
    cable: bool,
    state: ControllerState,
}

impl SinowealthGmowController {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, cable: bool, dev_name: &str) -> Self {
        let modes = vec![
            Mode {
                name: "Off".to_string(),
                value: 0,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: 1,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x14,
                speed: 0x0B,
                speed_max: 0x01,
                direction: ModeDirection::Up,
                color_mode: ModeColorMode::None,
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 2,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x14,
                speed: 0x0B,
                speed_max: 0x01,
                color_mode: ModeColorMode::None,
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Custom Breathing".to_string(),
                value: 3,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x14,
                speed: 0x0B,
                speed_max: 0x01,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 2,
                colors_max: 7,
                colors: vec![RgbColor::BLACK; 7],
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 4,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 5,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x14,
                speed: 0x0B,
                speed_max: 0x01,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Tail".to_string(),
                value: 6,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x14,
                speed: 0x0B,
                speed_max: 0x01,
                color_mode: ModeColorMode::None,
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Rave".to_string(),
                value: 7,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xC8,
                speed: 0x6E,
                speed_max: 0x0A,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::BLACK; 2],
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: 8,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0xC8,
                speed: 0x6E,
                speed_max: 0x0A,
                color_mode: ModeColorMode::None,
                brightness_min: 0x00,
                brightness: 0x7F,
                brightness_max: 0xFF,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            device_type: DeviceType::Mouse,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Sinowealth".to_string();
        state.description = "Sinowealth Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.modes = modes;
        state.active_mode = 0;
        state.setup_colors();

        let ctrl = Self {
            dev,
            cable,
            state,
        };

        // Firmware query mirrors upstream ctor GetFirmwareVersion
        let mut buf_send = [0u8; GMOW_PACKET_SIZE];
        if ctrl.cable {
            buf_send[0x03] = 0x02;
        }
        buf_send[0x04] = 0x03;
        buf_send[0x06] = 0x81;
        let _ = ctrl.dev.send_feature_report(&buf_send);
        let mut buf_recv = [0u8; GMOW_PACKET_SIZE];
        let _ = ctrl.dev.get_feature_report(&mut buf_recv);

        ctrl
    }
}

impl RgbController for SinowealthGmowController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let active_mode = self.state.active_mode;
        let m = &self.state.modes[active_mode];
        let mut mode_buff = [0u8; GMOW_PACKET_SIZE];
        mode_buff[0x03] = 0x02;
        mode_buff[0x05] = 0x02;
        mode_buff[0x07] = 0x01;
        mode_buff[0x08] = 0xFF;
        mode_buff[0x09] = active_mode as u8;

        let mut wired_buff = [0u8; GMOW_PACKET_SIZE];
        wired_buff[0x03] = 0x02;
        wired_buff[0x04] = 0x02;
        wired_buff[0x05] = 0x02;
        wired_buff[0x06] = 0x02;
        wired_buff[0x07] = 0x01;
        wired_buff[0x08] = m.brightness as u8;

        let mut less_buff = wired_buff;
        less_buff[0x07] = 0x00;
        less_buff[0x08] = m.brightness as u8;

        let write_col = |buf: &mut [u8], idx: usize, c: RgbColor| {
            let mut r = c.r();
            let g = c.g();
            let b = c.b();
            if r == 0 && g == 0 && b == 0 {
                r = 1;
            }
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
        };

        let speed = m.speed as u8;
        match active_mode {
            1 => {
                mode_buff[0x04] = 0x05;
                mode_buff[0x0B] = speed;
            }
            2 => {
                mode_buff[0x04] = 0x05;
                mode_buff[0x0B] = speed;
                mode_buff[0x0C] = 0xFF;
            }
            3 | 7 => {
                let cnt = m.colors.len().min(7);
                mode_buff[0x04] = (cnt * 3 + 5) as u8;
                mode_buff[0x0B] = speed;
                for (i, &c) in m.colors.iter().take(cnt).enumerate() {
                    write_col(&mut mode_buff, 0x0C + 3 * i, c);
                }
            }
            4 => {
                mode_buff[0x04] = 0x05;
                mode_buff[0x0B] = 0x09;
                write_col(&mut mode_buff, 0x0C, m.colors.first().copied().unwrap_or(RgbColor::BLACK));
            }
            5 => {
                mode_buff[0x04] = 0x08;
                mode_buff[0x0B] = speed;
                write_col(&mut mode_buff, 0x0C, m.colors.first().copied().unwrap_or(RgbColor::BLACK));
            }
            6 | 8 => {
                mode_buff[0x04] = 0x05;
                mode_buff[0x0B] = speed;
            }
            0 => {
                mode_buff[0x04] = 0x05;
                mode_buff[0x0B] = 0x09;
            }
            _ => {}
        }

        let _ = self.dev.send_feature_report(&mode_buff);
        let _ = self.dev.send_feature_report(&wired_buff);
        let _ = self.dev.send_feature_report(&less_buff);
        Ok(())
    }
}

// =========================================================================
// 5. Sinowealth Keyboard 90 (Genesis Thor 300, PID 0x0090)
// =========================================================================

const THOR_NA: u32 = 0x00FF_FFFF;

static THOR300_MATRIX_MAP: [u32; 6 * 23] = [
    0,  THOR_NA, 1,  2,  3,  4,  5,  6,  7,  8,  9,  10, 11, 12, THOR_NA, 13, 14, 15, THOR_NA, THOR_NA, THOR_NA, THOR_NA, THOR_NA,
    16, 17,      18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, THOR_NA, 30, 31, 32, THOR_NA, 33,      34,      35,      36,
    37, 38,      39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, THOR_NA, THOR_NA, 50, 51, 52, THOR_NA, 53, 54, 55, THOR_NA,
    56, 57,      58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, THOR_NA, THOR_NA, THOR_NA, THOR_NA, THOR_NA, 70, 71, 72, 73,
    74, THOR_NA, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, THOR_NA, 85, THOR_NA, THOR_NA, 86, THOR_NA, THOR_NA, 87, 88, 89, THOR_NA,
    90, 91,      92, THOR_NA, THOR_NA, THOR_NA, 93, THOR_NA, THOR_NA, THOR_NA, 94, 95, 96, 97, THOR_NA, 98, 99, 100, THOR_NA, 101, THOR_NA, 102, 103,
];

static THOR300_LEDS: [(&str, u8); 104] = [
    (KEY_EN_ESCAPE, 0x01), (KEY_EN_F1, 0x03), (KEY_EN_F2, 0x04), (KEY_EN_F3, 0x05),
    (KEY_EN_F4, 0x06), (KEY_EN_F5, 0x07), (KEY_EN_F6, 0x08), (KEY_EN_F7, 0x09),
    (KEY_EN_F8, 0x0A), (KEY_EN_F9, 0x0B), (KEY_EN_F10, 0x0C), (KEY_EN_F11, 0x0D),
    (KEY_EN_F12, 0x0F), (KEY_EN_PRINT_SCREEN, 0x10), (KEY_EN_SCROLL_LOCK, 0x11), (KEY_EN_PAUSE_BREAK, 0x12),
    (KEY_EN_BACK_TICK, 0x18), (KEY_EN_1, 0x19), (KEY_EN_2, 0x1A), (KEY_EN_3, 0x1B),
    (KEY_EN_4, 0x1C), (KEY_EN_5, 0x1D), (KEY_EN_6, 0x1E), (KEY_EN_7, 0x1F),
    (KEY_EN_8, 0x20), (KEY_EN_9, 0x21), (KEY_EN_0, 0x22), (KEY_EN_MINUS, 0x23),
    (KEY_EN_EQUALS, 0x24), (KEY_EN_BACKSPACE, 0x26), (KEY_EN_INSERT, 0x27), (KEY_EN_HOME, 0x28),
    (KEY_EN_PAGE_UP, 0x29), (KEY_EN_NUMPAD_LOCK, 0x2A), (KEY_EN_NUMPAD_DIVIDE, 0x2B), (KEY_EN_NUMPAD_TIMES, 0x2C),
    (KEY_EN_NUMPAD_MINUS, 0x2D), (KEY_EN_TAB, 0x2F), (KEY_EN_Q, 0x30), (KEY_EN_W, 0x31),
    (KEY_EN_E, 0x32), (KEY_EN_R, 0x33), (KEY_EN_T, 0x34), (KEY_EN_Y, 0x35),
    (KEY_EN_U, 0x36), (KEY_EN_I, 0x37), (KEY_EN_O, 0x38), (KEY_EN_P, 0x39),
    (KEY_EN_LEFT_BRACKET, 0x3A), (KEY_EN_RIGHT_BRACKET, 0x3B), (KEY_EN_DELETE, 0x3E), (KEY_EN_END, 0x3F),
    (KEY_EN_PAGE_DOWN, 0x40), (KEY_EN_NUMPAD_7, 0x41), (KEY_EN_NUMPAD_8, 0x42), (KEY_EN_NUMPAD_9, 0x43),
    (KEY_EN_CAPS_LOCK, 0x46), (KEY_EN_A, 0x47), (KEY_EN_S, 0x48), (KEY_EN_D, 0x49),
    (KEY_EN_F, 0x4A), (KEY_EN_G, 0x4B), (KEY_EN_H, 0x4C), (KEY_EN_J, 0x4D),
    (KEY_EN_K, 0x4E), (KEY_EN_L, 0x4F), (KEY_EN_SEMICOLON, 0x50), (KEY_EN_QUOTE, 0x51),
    (KEY_EN_ANSI_BACK_SLASH, 0x52), (KEY_EN_ANSI_ENTER, 0x54), (KEY_EN_NUMPAD_4, 0x58), (KEY_EN_NUMPAD_5, 0x59),
    (KEY_EN_NUMPAD_6, 0x5A), (KEY_EN_NUMPAD_PLUS, 0x44), (KEY_EN_LEFT_SHIFT, 0x5D), (KEY_EN_Z, 0x5F),
    (KEY_EN_X, 0x60), (KEY_EN_C, 0x61), (KEY_EN_V, 0x62), (KEY_EN_B, 0x63),
    (KEY_EN_N, 0x64), (KEY_EN_M, 0x65), (KEY_EN_COMMA, 0x66), (KEY_EN_PERIOD, 0x67),
    (KEY_EN_FORWARD_SLASH, 0x68), (KEY_EN_RIGHT_SHIFT, 0x6B), (KEY_EN_UP_ARROW, 0x6D), (KEY_EN_NUMPAD_1, 0x6F),
    (KEY_EN_NUMPAD_2, 0x70), (KEY_EN_NUMPAD_3, 0x71), (KEY_EN_LEFT_CONTROL, 0x74), (KEY_EN_LEFT_WINDOWS, 0x75),
    (KEY_EN_LEFT_ALT, 0x76), (KEY_EN_SPACE, 0x79), (KEY_EN_RIGHT_ALT, 0x7C), (KEY_EN_RIGHT_FUNCTION, 0x7D),
    (KEY_EN_MENU, 0x7E), (KEY_EN_RIGHT_CONTROL, 0x80), (KEY_EN_LEFT_ARROW, 0x83), (KEY_EN_DOWN_ARROW, 0x84),
    (KEY_EN_RIGHT_ARROW, 0x85), (KEY_EN_NUMPAD_0, 0x86), (KEY_EN_NUMPAD_PERIOD, 0x88), (KEY_EN_NUMPAD_ENTER, 0x72),
];

pub struct SinowealthKeyboard90Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SinowealthKeyboard90Controller {
    pub fn new(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, dev_name: &str) -> Self {
        let add_mode = |name: &str, value: i32, color_support: bool| {
            let mut m = Mode {
                name: name.to_string(),
                value,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                ..Default::default()
            };
            if color_support {
                m.flags = ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::AUTOMATIC_SAVE;
                m.colors_min = 1;
                m.colors_max = 1;
                m.color_mode = ModeColorMode::Random;
                m.colors = vec![RgbColor::BLACK; 1];
            } else {
                m.flags = ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE;
                m.color_mode = ModeColorMode::None;
            }
            m
        };

        let mut modes = vec![
            add_mode("Breathing", 0x01, true),
            add_mode("CCW Rotation", 0x09, false),
            add_mode("CW Rotation", 0x06, false),
            add_mode("Flowers Blossom", 0x03, false),
            add_mode("Neon", 0x0D, true),
            add_mode("Prismo", 0x00, false),
            add_mode("Rainbow Wave", 0x04, false),
            add_mode("Raindrops", 0x11, true),
            add_mode("Reactive", 0x08, false),
            add_mode("Single Key Reactive", 0x0F, true),
            add_mode("Snake", 0x0A, true),
            add_mode("Stars Twinkling", 0x0E, true),
            add_mode("Static", 0x10, true),
            add_mode("Tornado", 0x0C, true),
            add_mode("Wave 1", 0x02, true),
            add_mode("Wave 2", 0x05, false),
            add_mode("Wave 3", 0x07, true),
            add_mode("Wave 4", 0x0B, true),
            add_mode("Wave 5", 0x12, false),
            Mode {
                name: "Custom".to_string(),
                value: 0x13,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x10,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];
        let active_mode = modes.len() - 1;

        let leds: Vec<Led> = THOR300_LEDS
            .iter()
            .map(|&(n, idx)| Led {
                name: n.to_string(),
                value: idx as u32,
            })
            .collect();

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: 104,
            leds_max: 104,
            leds_count: 104,
            start_idx: 0,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 23,
                map: THOR300_MATRIX_MAP.to_vec(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];

        let mut state = ControllerState {
            device_type: DeviceType::Keyboard,
            ..Default::default()
        };
        state.name = dev_name.to_string();
        state.vendor = "Sinowealth".to_string();
        state.description = "Generic Sinowealth Keyboard".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.zones = zones;
        state.leds = leds;
        state.modes = std::mem::take(&mut modes);
        state.active_mode = active_mode;
        state.setup_colors();

        Self { dev, state }
    }

    fn send_feature(&self, cmd: u8, a1: u8, a2: u8, a3: u8, a4: u8, a5: u8) -> Result<()> {
        let buf = [0x0A, cmd, a1, a2, a3, a4, a5, 0x00];
        self.dev.send_feature_report(&buf)
    }

    fn send_mode_pkt(&self, mode: u8, brightness: u8, speed: u8, color: u8) -> Result<()> {
        self.send_feature(0x03, 0x01, 0, 0, 0, 0)?;
        self.send_feature(0x0A, mode, brightness, speed, color, 0)
    }

    fn map_rgb_to_color_enum(color: RgbColor) -> u8 {
        let r = color.r();
        let g = color.g();
        let b = color.b();
        if (r & g & b) != 0 {
            0x06
        } else if (r & g) != 0 {
            0x03
        } else if (r & b) != 0 {
            0x04
        } else if (g & b) != 0 {
            0x05
        } else if r != 0 {
            0x00
        } else if g != 0 {
            0x01
        } else if b != 0 {
            0x02
        } else {
            0x07
        }
    }
}

impl RgbController for SinowealthKeyboard90Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        self.send_mode_pkt(m.value as u8, m.brightness as u8, 2, 0x07)?;
        for (i, led) in self.state.leds.iter().enumerate() {
            let c = self.state.colors[i];
            self.send_feature(0x0C, 0x01, led.value as u8, c.r(), c.g(), c.b())?;
        }
        self.send_feature(0x0C, 0x01, 0x89, 0, 0, 0)
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value == 0x13 {
            return Ok(());
        }
        let mode_color = if m.color_mode == ModeColorMode::ModeSpecific {
            m.colors
                .first()
                .map(|&c| Self::map_rgb_to_color_enum(c))
                .unwrap_or(0x07)
        } else {
            0x07
        };
        self.send_mode_pkt(m.value as u8, m.brightness as u8, m.speed as u8, mode_color)
    }
}

// =========================================================================
// 6. Sinowealth Keyboard 010C (AULA F75/F87/F99, Kreo Swarm, LEOBOG Hi75C Pro, Redragon K686)
// =========================================================================

struct Sinowealth10cDevice {
    device_name: &'static str,
    base_size: KeyboardSize,
    default_values: Vec<u32>,
    edit_keys: Vec<KeyboardLed>,
}

fn get_10c_device(model_id: u8) -> Option<Sinowealth10cDevice> {
    let aula_f99_edit = vec![
        KeyboardLed::new(0, 0, 14, 78, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 15, 90, KEY_EN_HOME, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 16, 96, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 17, 102, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 18, 108, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 1, 14, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 1, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 1, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 2, 1, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 2, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 2, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 2, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 3, 1, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 3, 13, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 3, 14, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 3, 14, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 4, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 4, 15, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 5, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
        KeyboardLed::new(0, 5, 16, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
    ];

    let full_default = vec![
        0, 6, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 0, 0, 0,
        1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 0, 0, 0, 91, 97, 103, 109,
        2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80, 0, 0, 0, 92, 98, 104, 110,
        3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 0, 81, 93, 99, 105,
        4, 0, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 82, 88, 94, 100, 106, 112,
        5, 11, 17, 35, 53, 59, 0, 65, 83, 89, 95, 101, 107,
    ];

    let mut redragon_k686_edit = vec![
        KeyboardLed::new(0, 0, 14, 78, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 15, 90, KEY_EN_INSERT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 16, 96, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 0, 17, 102, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 0, 18, 108, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
        KeyboardLed::new(0, 2, 13, 75, KEY_EN_POUND, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
        KeyboardLed::new(0, 4, 1, 76, KEY_EN_ISO_BACK_SLASH, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    ];
    redragon_k686_edit.extend(aula_f99_edit[5..].iter().cloned());

    match model_id {
        0xBE => Some(Sinowealth10cDevice {
            device_name: "Kreo Swarm",
            base_size: KeyboardSize::SeventyFive,
            default_values: vec![
                0, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78,
                1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79,
                2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80,
                3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 0, 81,
                4, 0, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 82,
                5, 11, 17, 35, 53, 59, 0, 65,
            ],
            edit_keys: vec![
                KeyboardLed::new(0, 0, 14, 84, KEY_EN_PRINT_SCREEN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 1, 14, 91, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 2, 14, 92, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 3, 14, 93, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 4, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 4, 13, 88, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 4, 14, 94, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 5, 13, 83, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 14, 89, KEY_EN_DOWN_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 15, 95, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
            ],
        }),
        0xCD => Some(Sinowealth10cDevice {
            device_name: "AULA F75",
            base_size: KeyboardSize::SeventyFive,
            default_values: vec![
                0, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78,
                1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79,
                2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80,
                3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 0, 81,
                4, 0, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70,
                5, 11, 17, 35, 0, 53, 0, 59,
            ],
            edit_keys: vec![
                KeyboardLed::new(0, 0, 0, 0, KEY_EN_ESCAPE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
                KeyboardLed::new(0, 1, 14, 85, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 2, 14, 86, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 3, 14, 87, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 4, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 4, 13, 82, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 4, 14, 88, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 10, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 5, 11, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 5, 12, 77, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 13, 83, KEY_EN_DOWN_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 14, 89, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
            ],
        }),
        0xA4 => Some(Sinowealth10cDevice {
            device_name: "AULA F99",
            base_size: KeyboardSize::Full,
            default_values: full_default,
            edit_keys: aula_f99_edit,
        }),
        0x0B => Some(Sinowealth10cDevice {
            device_name: "AULA F87 Pro",
            base_size: KeyboardSize::Tkl,
            default_values: vec![
                0, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78, 84, 90, 96,
                1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 85, 91, 97,
                2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80, 86, 92, 98,
                3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 0, 81,
                4, 0, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 82, 94,
                5, 11, 17, 35, 53, 59, 65, 83, 89, 95, 101,
            ],
            edit_keys: vec![
                KeyboardLed::new(0, 4, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 4, 14, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
            ],
        }),
        0xA3 => Some(Sinowealth10cDevice {
            device_name: "LEOBOG Hi75C Pro",
            base_size: KeyboardSize::SeventyFive,
            default_values: vec![
                0, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78,
                1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79,
                2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80,
                3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 0, 81,
                4, 0, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70,
                5, 11, 17, 35, 53, 59, 0, 65,
            ],
            edit_keys: vec![
                KeyboardLed::new(0, 0, 0, 0, KEY_EN_ESCAPE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
                KeyboardLed::new(0, 1, 14, 85, KEY_EN_DELETE, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 2, 14, 86, KEY_EN_END, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 3, 14, 87, KEY_EN_PAGE_UP, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 4, 14, 88, KEY_EN_PAGE_DOWN, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 4, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 4, 13, 82, KEY_EN_UP_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 12, 0, KEY_EN_UNUSED, KEY_EN_UNUSED, KeyboardOpcode::RemoveShiftLeft),
                KeyboardLed::new(0, 5, 13, 77, KEY_EN_LEFT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 14, 83, KEY_EN_DOWN_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
                KeyboardLed::new(0, 5, 15, 89, KEY_EN_RIGHT_ARROW, KEY_EN_UNUSED, KeyboardOpcode::InsertShiftRight),
            ],
        }),
        0x20 | 0x05 => Some(Sinowealth10cDevice {
            device_name: "Redragon K686 Eisa Pro",
            base_size: KeyboardSize::Full,
            default_values: full_default,
            edit_keys: redragon_k686_edit,
        }),
        _ => None,
    }
}

pub struct SinowealthKeyboard10cController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SinowealthKeyboard10cController {
    pub fn new(dev: Box<dyn HidTransport>, path: &str, model_id: u8) -> Option<Self> {
        let cfg = get_10c_device(model_id)?;
        let mut kb = KeyboardLayoutManager::with_values(
            KeyboardLayout::AnsiQwerty,
            cfg.base_size,
            LayoutValues {
                default_values: cfg.default_values,
                regional_overlay: HashMap::new(),
            },
        );
        kb.change_keys(&cfg.edit_keys);

        let matrix = kb.get_key_map(KeyboardMapFillType::Value);
        let max_led_count = matrix
            .map
            .iter()
            .filter(|&&v| v != 0xFFFF_FFFF)
            .map(|&v| v + 1)
            .max()
            .unwrap_or(0);

        let mut leds = vec![Led { name: String::new(), value: 0 }; max_led_count as usize];
        let mut key_idx = 0usize;
        for &slot in &matrix.map {
            if slot == 0xFFFF_FFFF {
                continue;
            }
            leds[slot as usize] = Led {
                name: kb.get_key_name_at(key_idx).to_string(),
                value: kb.get_key_value_at(key_idx),
            };
            key_idx += 1;
        }

        let zones = vec![Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: max_led_count,
            leds_max: max_led_count,
            leds_count: max_led_count,
            start_idx: 0,
            matrix_map: Some(matrix),
            segments: Vec::new(),
            flags: 0,
        }];

        let modes = vec![
            Mode {
                name: "Off".to_string(),
                value: 0,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".to_string(),
                value: 1,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            device_type: DeviceType::Keyboard,
            ..Default::default()
        };
        state.name = cfg.device_name.to_string();
        state.vendor = "Sinowealth".to_string();
        state.description = "Sinowealth Keyboard Device".to_string();
        state.location = format!("HID: {}", path);
        state.zones = zones;
        state.leds = leds;
        state.modes = modes;
        state.active_mode = 1;
        state.setup_colors();

        Some(Self { dev, state })
    }
}

impl RgbController for SinowealthKeyboard10cController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }
    fn device_update_leds(&mut self) -> Result<()> {
        let mut buf = [0u8; 520];
        buf[0x00] = 0x06;
        buf[0x01] = 0x08;
        buf[0x04] = 0x01;
        buf[0x06] = 0x7A;
        buf[0x07] = 0x01;
        for (i, &c) in self.state.colors.iter().enumerate() {
            let off = 0x08 + i * 3;
            if off + 2 >= buf.len() {
                break;
            }
            buf[off] = c.r();
            buf[off + 1] = c.g();
            buf[off + 2] = c.b();
        }
        self.dev.send_feature_report(&buf)
    }
    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }
    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// =========================================================================
// Detectors & Registrations (11 active upstream registrations)
// =========================================================================

pub const SINOWEALTH_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(SINOWEALTH_VID), Some(GLORIOUS_MODEL_O_PID)),
    (Some(SINOWEALTH_VID), Some(GLORIOUS_MODEL_D_PID)),
    (Some(SINOWEALTH_VID), Some(EVEREST_GT100_PID)),
    (Some(SINOWEALTH_VID), Some(ZET_FURY_PRO_PID)),
    (Some(SINOWEALTH_VID), Some(GLORIOUS_MODEL_OW_PID1)),
    (Some(SINOWEALTH_VID), Some(GLORIOUS_MODEL_OW_PID2)),
    (Some(SINOWEALTH_VID), Some(GLORIOUS_MODEL_DW_PID1)),
    (Some(SINOWEALTH_VID), Some(GLORIOUS_MODEL_DW_PID2)),
    (Some(SINOWEALTH_VID), Some(GENESIS_THOR_300_PID)),
    (Some(SINOWEALTH_VID), Some(RGB_KEYBOARD_010C_PID)),
];

pub fn sinowealth_mouse_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        let mut out = Vec::new();
        let mut claimed = HashSet::new();
        let cmd = [0x05u8, 0x11, 0x00, 0x00, 0x00, 0x00];
        let specs = [ProbeSpec {
            report_id: 0x04,
            size: SINOWEALTH_CONFIG_REPORT_SIZE,
            cmd_buf: Some(&cmd),
        }];
        for info in devices {
            if !m.matches(info) {
                continue;
            }
            if let Some(mut probed) = probe_usages(api, devices, info, 3, &specs, &mut claimed) {
                let p = probed.remove(0);
                out.push(Box::new(SinowealthMouseController::new(
                    p.dev,
                    p.cmd_dev,
                    &info.path_str,
                    dev_name,
                )) as Box<dyn RgbController>);
            }
        }
        out
    })
}

pub fn sinowealth_zet_fury_pro_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        let mut out = Vec::new();
        let mut claimed = HashSet::new();
        let specs = [ProbeSpec {
            report_id: 0x04,
            size: ZET_STATE_BUFFER_LENGTH,
            cmd_buf: None,
        }];
        for info in devices {
            if !m.matches(info) {
                continue;
            }
            if let Some(mut probed) = probe_usages(api, devices, info, 5, &specs, &mut claimed) {
                let p = probed.remove(0);
                if p.response.len() == ZET_STATE_BUFFER_LENGTH {
                    out.push(Box::new(Sinowealth1007Controller::new(
                        p.dev,
                        &p.path,
                        dev_name,
                    )) as Box<dyn RgbController>);
                }
            }
        }
        out
    })
}

pub fn genesis_xenon_200_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        let mut out = Vec::new();
        let mut claimed = HashSet::new();
        let specs = [
            ProbeSpec { report_id: 0x04, size: 154, cmd_buf: None },
            ProbeSpec { report_id: 0x08, size: 9, cmd_buf: None },
        ];
        for info in devices {
            if !m.matches(info) {
                continue;
            }
            if let Some(mut probed) = probe_usages(api, devices, info, 5, &specs, &mut claimed) {
                let p1 = probed.remove(1);
                let p0 = probed.remove(0);
                out.push(Box::new(GenesisXenon200Controller::new(
                    p0.dev,
                    p1.dev,
                    &info.path_str,
                    dev_name,
                )) as Box<dyn RgbController>);
            }
        }
        out
    })
}

pub fn gmow_detector(m: HidMatch, cable: bool, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(SinowealthGmowController::new(dev, info, cable, dev_name)))
        })
    })
}

pub fn sinowealth_thor_detector(m: HidMatch, dev_name: &'static str) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        detect_matching_hid(api, devices, m, |dev, info| {
            Some(Box::new(SinowealthKeyboard90Controller::new(dev, info, dev_name)))
        })
    })
}

pub fn sinowealth_10c_detector(m: HidMatch) -> HidDetectorFn {
    Box::new(move |api: &HidApi, devices: &[HidDeviceInfo]| {
        let mut out = Vec::new();
        let mut claimed = HashSet::new();
        let mut cmd = [0u8; 520];
        cmd[0] = 0x06;
        cmd[1] = 0x82;
        cmd[2] = 0x01;
        cmd[4] = 0x01;
        cmd[6] = 0x06;
        let specs = [ProbeSpec {
            report_id: 0x06,
            size: 520,
            cmd_buf: Some(&cmd),
        }];
        for info in devices {
            if !m.matches(info) {
                continue;
            }
            if let Some(mut probed) = probe_usages(api, devices, info, 3, &specs, &mut claimed) {
                let p = probed.remove(0);
                if p.response.len() > 13 {
                    let model_id = p.response[13];
                    if let Some(ctrl) = SinowealthKeyboard10cController::new(p.dev, &info.path_str, model_id) {
                        out.push(Box::new(ctrl) as Box<dyn RgbController>);
                    }
                }
            }
        }
        out
    })
}

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_hid_detector(
        "Glorious Model O / O-",
        sinowealth_mouse_detector(HidMatch::page_only(SINOWEALTH_VID, GLORIOUS_MODEL_O_PID, 0xFF00), "Glorious Model O / O-"),
    );
    rm.register_hid_detector(
        "Glorious Model D / D-",
        sinowealth_mouse_detector(HidMatch::page_only(SINOWEALTH_VID, GLORIOUS_MODEL_D_PID, 0xFF00), "Glorious Model D / D-"),
    );
    rm.register_hid_detector(
        "Everest GT-100 RGB",
        sinowealth_mouse_detector(HidMatch::page_only(SINOWEALTH_VID, EVEREST_GT100_PID, 0xFF00), "Everest GT-100 RGB"),
    );
    rm.register_hid_detector(
        "ZET Fury Pro",
        sinowealth_zet_fury_pro_detector(HidMatch::ipu(SINOWEALTH_VID, ZET_FURY_PRO_PID, 1, 0xFF00, 1), "ZET Fury Pro"),
    );
    rm.register_hid_detector(
        "Glorious Model O / O- Wireless",
        gmow_detector(HidMatch::pu(SINOWEALTH_VID, GLORIOUS_MODEL_OW_PID1, 0xFFFF, 1), false, "Glorious Model O / O- Wireless"),
    );
    rm.register_hid_detector(
        "Glorious Model O / O- Wireless",
        gmow_detector(HidMatch::pu(SINOWEALTH_VID, GLORIOUS_MODEL_OW_PID2, 0xFFFF, 0x0000), true, "Glorious Model O / O- Wireless"),
    );
    rm.register_hid_detector(
        "Glorious Model D / D- Wireless",
        gmow_detector(HidMatch::pu(SINOWEALTH_VID, GLORIOUS_MODEL_DW_PID1, 0xFFFF, 0x0000), false, "Glorious Model D / D- Wireless"),
    );
    rm.register_hid_detector(
        "Glorious Model D / D- Wireless",
        gmow_detector(HidMatch::pu(SINOWEALTH_VID, GLORIOUS_MODEL_DW_PID2, 0xFFFF, 0x0000), true, "Glorious Model D / D- Wireless"),
    );
    rm.register_hid_detector(
        "Genesis Xenon 200",
        genesis_xenon_200_detector(HidMatch::pu(SINOWEALTH_VID, GENESIS_XENON_200_PID, 0xFF00, 1), "Genesis Xenon 200"),
    );
    rm.register_hid_detector(
        "Genesis Thor 300",
        sinowealth_thor_detector(HidMatch::ipu(SINOWEALTH_VID, GENESIS_THOR_300_PID, 1, 0xFF00, 1), "Genesis Thor 300"),
    );
    rm.register_hid_detector(
        "Sinowealth Keyboard",
        sinowealth_10c_detector(HidMatch::ipu(SINOWEALTH_VID, RGB_KEYBOARD_010C_PID, 1, 0xFF00, 1)),
    );

    rm.register_usb_hid_udev_ids("SinowealthController", SINOWEALTH_UDEV_IDS);
}
