use anyhow::{Result, bail};
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use std::collections::HashSet;
use tracing::{info, warn};

use super::common::{HidMatchSpec, make_matrix_map};

pub const KLIPSCH_VID: u16 = 0x18B5;
pub const KLIPSCH_LUMINA_PID: u16 = 0x0070;

pub const KLIPSCH_LUMINA_SPECS: &[HidMatchSpec] = &[HidMatchSpec::iface(
    "Klipsch ProMedia Lumina",
    KLIPSCH_VID,
    KLIPSCH_LUMINA_PID,
    4,
)];

const KLIPSCH_LAMPARRAY_SPEC: HidMatchSpec = HidMatchSpec::iface(
    "Klipsch ProMedia Lumina LampArray",
    KLIPSCH_VID,
    KLIPSCH_LUMINA_PID,
    5,
);

const KLIPSCH_DIRECT_MODE: i32 = 0x07;
const KLIPSCH_STATIC_MODE: i32 = 0x03;
const KLIPSCH_BREATHING_MODE: i32 = 0x02;
const KLIPSCH_RAINBOW_MODE: i32 = 0x01;
const KLIPSCH_PRESET_BASE: i32 = 0x100;
const KLIPSCH_OFF_MODE: i32 = 0x06;

const KLIPSCH_CMD_MODE: u8 = 0x0B;
const KLIPSCH_CMD_BRIGHTNESS: u8 = 0x0F;
const KLIPSCH_CMD_DIRECT_LEDS: u8 = 0x11;
const KLIPSCH_CMD_COLOR: u8 = 0x1A;

#[rustfmt::skip]
const SATELLITE_MATRIX_MAP: [u32; 2 * 3] = [
    0, 1, 2,
    3, 5, 4,
];

const SATELLITE_LED_NAMES: [&str; 6] = [
    "Top Left",
    "Top Center",
    "Top Right",
    "Bottom Left",
    "Bottom Right",
    "Bottom Center",
];

struct PresetDef {
    name: &'static str,
    hw_mode: u8,
    primary: RgbColor,
    secondary: RgbColor,
}

const PRESETS: [PresetDef; 7] = [
    PresetDef {
        name: "Aurora Cool",
        hw_mode: 0x04,
        primary: RgbColor::from_rgb(0x00, 0x00, 0xFF),
        secondary: RgbColor::from_rgb(0x00, 0xFF, 0xFF),
    },
    PresetDef {
        name: "Aurora Warm",
        hw_mode: 0x04,
        primary: RgbColor::from_rgb(0xFF, 0x00, 0x00),
        secondary: RgbColor::from_rgb(0xFF, 0x7F, 0x00),
    },
    PresetDef {
        name: "Music React",
        hw_mode: 0x05,
        primary: RgbColor::from_rgb(0x00, 0x00, 0x00),
        secondary: RgbColor::from_rgb(0x00, 0x00, 0x00),
    },
    PresetDef {
        name: "Music React Blue Purple",
        hw_mode: 0x05,
        primary: RgbColor::from_rgb(0x00, 0x00, 0xFF),
        secondary: RgbColor::from_rgb(0xFF, 0x00, 0xFF),
    },
    PresetDef {
        name: "Music React Cyan Blue",
        hw_mode: 0x05,
        primary: RgbColor::from_rgb(0x00, 0xFF, 0xFF),
        secondary: RgbColor::from_rgb(0x00, 0x00, 0xFF),
    },
    PresetDef {
        name: "Music React Red Pink",
        hw_mode: 0x05,
        primary: RgbColor::from_rgb(0xFF, 0x00, 0x00),
        secondary: RgbColor::from_rgb(0xFF, 0x00, 0x7F),
    },
    PresetDef {
        name: "Music React Yellow Orange",
        hw_mode: 0x05,
        primary: RgbColor::from_rgb(0xFF, 0xFF, 0x00),
        secondary: RgbColor::from_rgb(0xFF, 0x7F, 0x00),
    },
];

pub struct KlipschLuminaController {
    dev: Box<dyn HidTransport>,
    lamparray_dev: Option<Box<dyn HidTransport>>,
    lamparray_unlocked: bool,
    state: ControllerState,
}

impl KlipschLuminaController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        lamparray_dev: Option<Box<dyn HidTransport>>,
        location: String,
    ) -> Result<Self> {
        let mut modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: KLIPSCH_DIRECT_MODE,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: KLIPSCH_STATIC_MODE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::from_rgb(0xFF, 0xFF, 0xFF)],
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: KLIPSCH_BREATHING_MODE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::from_rgb(0xFF, 0xFF, 0xFF)],
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".to_string(),
                value: KLIPSCH_RAINBOW_MODE,
                flags: ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
        ];

        for (i, preset) in PRESETS.iter().enumerate() {
            modes.push(Mode {
                name: preset.name.to_string(),
                value: KLIPSCH_PRESET_BASE + i as i32,
                flags: ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            });
        }

        modes.push(Mode {
            name: "Off".to_string(),
            value: KLIPSCH_OFF_MODE,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });

        let mut zones = Vec::with_capacity(2);
        let mut leds = Vec::with_capacity(12);
        for (z_idx, zone_name) in ["Left Satellite", "Right Satellite"].iter().enumerate() {
            zones.push(Zone {
                name: (*zone_name).to_string(),
                zone_type: ZoneType::Matrix,
                start_idx: z_idx * 6,
                leds_min: 6,
                leds_max: 6,
                leds_count: 6,
                matrix_map: Some(make_matrix_map(2, 3, &SATELLITE_MATRIX_MAP)),
                ..Default::default()
            });
            for (l_idx, led_name) in SATELLITE_LED_NAMES.iter().enumerate() {
                leds.push(Led {
                    name: format!("{zone_name} {led_name}"),
                    value: (z_idx * 6 + l_idx) as u32,
                });
            }
        }

        let colors_len = leds.len();
        let mut ctrl = Self {
            dev,
            lamparray_dev,
            lamparray_unlocked: false,
            state: ControllerState {
                name: "Klipsch ProMedia Lumina".to_string(),
                vendor: "Klipsch".to_string(),
                description: "Klipsch ProMedia Lumina Speaker System".to_string(),
                location,
                device_type: DeviceType::Speaker,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones,
                leds,
                colors: vec![RgbColor::BLACK; colors_len],
                ..Default::default()
            },
        };

        if !ctrl.read_state()? {
            bail!("Klipsch ProMedia Lumina: no state report, skipping");
        }
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    pub fn build_command(cmd: u8, data: &[u8]) -> [u8; 257] {
        let mut buf = [0u8; 257];
        let frame_len = data.len() + 7;
        buf[1] = 0xA5;
        buf[2] = 0x5A;
        buf[3] = 0x70;
        buf[4] = cmd;
        buf[5] = frame_len as u8;
        buf[6] = 0x00;
        let copy_len = data.len().min(buf.len().saturating_sub(8));
        buf[7..7 + copy_len].copy_from_slice(&data[..copy_len]);
        let sum: u8 = buf[1..frame_len].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        buf[frame_len] = 0u8.wrapping_sub(sum);
        buf
    }

    fn send_command(&self, cmd: u8, data: &[u8]) -> Result<()> {
        let buf = Self::build_command(cmd, data);
        self.dev.write(&buf)?;
        Ok(())
    }

    fn unlock_lamparray(&mut self) -> Result<()> {
        if !self.lamparray_unlocked
            && let Some(la) = self.lamparray_dev.as_ref()
        {
            la.send_feature_report(&[0x06, 0x01])?;
            self.lamparray_unlocked = true;
        }
        Ok(())
    }

    pub fn read_state(&mut self) -> Result<bool> {
        let mut query = [0u8; 257];
        query[1] = 0xA5;
        query[2] = 0x5A;
        query[3] = 0x70;
        self.dev.write(&query)?;

        let mut buf = [0u8; 257];
        for _ in 0..16 {
            let n = self.dev.read_timeout(&mut buf, 100)?;
            if n == 0 {
                return Ok(false);
            }
            if n >= 60 && buf[1] == 0xA5 && buf[2] == 0x5A && buf[3] == 0x70 {
                let hw_mode = buf[13] as i32;
                let serial = String::from_utf8_lossy(&buf[14..29])
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                let fw = String::from_utf8_lossy(&buf[35..40])
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                if !serial.is_empty() {
                    self.state.serial = serial;
                }
                if !fw.is_empty() {
                    self.state.version = fw;
                }
                let brightness = (buf[50] as u32).min(100);
                let primary = RgbColor::from_rgb(buf[54], buf[55], buf[56]);
                let secondary = RgbColor::from_rgb(buf[57], buf[58], buf[59]);

                for mode in &mut self.state.modes {
                    if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                        mode.brightness = brightness;
                    }
                    if mode.value == KLIPSCH_STATIC_MODE || mode.value == KLIPSCH_BREATHING_MODE {
                        if let Some(c) = mode.colors.first_mut() {
                            *c = primary;
                        }
                    }
                }

                if let Some(idx) = self.state.modes.iter().position(|m| {
                    if m.value >= KLIPSCH_PRESET_BASE {
                        let p = &PRESETS[(m.value - KLIPSCH_PRESET_BASE) as usize];
                        p.hw_mode as i32 == hw_mode
                            && p.primary == primary
                            && p.secondary == secondary
                    } else {
                        m.value == hw_mode
                    }
                }) {
                    self.state.active_mode = idx;
                }
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl RgbController for KlipschLuminaController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.modes[self.state.active_mode].value != KLIPSCH_DIRECT_MODE {
            return Ok(());
        }
        self.unlock_lamparray()?;
        let mut payload = [0u8; 36];
        for (i, c) in self.state.colors.iter().take(12).enumerate() {
            payload[i * 3] = c.r();
            payload[i * 3 + 1] = c.g();
            payload[i * 3 + 2] = c.b();
        }
        self.send_command(KLIPSCH_CMD_DIRECT_LEDS, &payload)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        if mode.value == KLIPSCH_DIRECT_MODE {
            self.unlock_lamparray()?;
            self.send_command(KLIPSCH_CMD_MODE, &[KLIPSCH_DIRECT_MODE as u8])?;
            self.send_command(KLIPSCH_CMD_BRIGHTNESS, &[0x01, mode.brightness.min(100) as u8])?;
            return self.device_update_leds();
        }

        if mode.value >= KLIPSCH_PRESET_BASE {
            let preset = &PRESETS[(mode.value - KLIPSCH_PRESET_BASE) as usize];
            self.send_command(KLIPSCH_CMD_MODE, &[preset.hw_mode])?;
            let color_data = [
                preset.primary.r(),
                preset.primary.g(),
                preset.primary.b(),
                preset.secondary.r(),
                preset.secondary.g(),
                preset.secondary.b(),
            ];
            self.send_command(KLIPSCH_CMD_COLOR, &color_data)?;
            self.send_command(KLIPSCH_CMD_BRIGHTNESS, &[0x01, mode.brightness.min(100) as u8])?;
            return Ok(());
        }

        self.send_command(KLIPSCH_CMD_MODE, &[mode.value as u8])?;
        if mode.color_mode == ModeColorMode::ModeSpecific
            && let Some(c) = mode.colors.first()
        {
            self.send_command(KLIPSCH_CMD_COLOR, &[c.r(), c.g(), c.b(), c.r(), c.g(), c.b()])?;
        }
        if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
            self.send_command(KLIPSCH_CMD_BRIGHTNESS, &[0x01, mode.brightness.min(100) as u8])?;
        }
        Ok(())
    }
}

pub fn detect_klipsch_lumina(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = HashSet::new();

    let lamparray_info = devices.iter().find(|d| KLIPSCH_LAMPARRAY_SPEC.matches(d));

    for info in devices {
        if !KLIPSCH_LUMINA_SPECS[0].matches(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => {
                let la_dev = lamparray_info.and_then(|la| {
                    NativeHidDevice::open_path(api, &la.path)
                        .ok()
                        .map(|d| Box::new(d) as Box<dyn HidTransport>)
                });
                match KlipschLuminaController::open(
                    Box::new(dev),
                    la_dev,
                    format!("HID: {}", info.path_str),
                ) {
                    Ok(ctrl) => found.push(Box::new(ctrl)),
                    Err(e) => warn!("Failed to init Klipsch ProMedia Lumina: {e}"),
                }
            }
            Err(e) => warn!("Failed to open Klipsch ProMedia Lumina: {e}"),
        }
    }
    found
}
