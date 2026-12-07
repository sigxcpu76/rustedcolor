use anyhow::{Result, bail};
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const TRUST_VID: u16 = 0x145F;
pub const TRUST_GXT_114_PID: u16 = 0x026D;
pub const TRUST_GXT_180_PID: u16 = 0x0248;

pub const TRUST_GXT_114_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Trust GXT 114",
    TRUST_VID,
    TRUST_GXT_114_PID,
    1,
    0xFF00,
    1,
)];

pub const TRUST_GXT_180_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Trust GXT 180",
    TRUST_VID,
    TRUST_GXT_180_PID,
    1,
    0xFFA0,
    1,
)];

const GXT114_MODE_STATIC: i32 = 0x28;
const GXT114_MODE_BREATHING: i32 = 0x22;
const GXT114_MODE_BLINK: i32 = 0x42;

const GXT114_FF_INDICES: [usize; 21] = [
    101, 108, 109, 113, 114, 115, 117, 118, 119, 124, 127, 128, 131, 134, 135, 138, 139, 141, 142,
    143, 144,
];

pub struct TrustGXT114Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl TrustGXT114Controller {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut test_buf = [0x04u8; 154];
        let n = dev.get_feature_report(&mut test_buf)?;
        if n == 0 {
            bail!("Trust GXT 114 feature report probe returned 0 bytes");
        }

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Trust".to_string(),
                description: "Trust GXT 114 Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Static".to_string(),
                        value: GXT114_MODE_STATIC,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0x12,
                        brightness_max: 0xA2,
                        brightness: 0xA2,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: GXT114_MODE_BREATHING,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 0x12,
                        speed_max: 0x62,
                        speed: 0x32,
                        ..Default::default()
                    },
                    Mode {
                        name: "Blink".to_string(),
                        value: GXT114_MODE_BLINK,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 0x12,
                        speed_max: 0x62,
                        speed: 0x32,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Mouse".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "Logo".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_packet(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let c = self.state.colors[0];
        let mut buf = [0u8; 154];
        buf[0] = 0x04;
        buf[8] = 0x4C;
        buf[71] = 0x11;
        buf[72] = 0xB0;
        buf[74] = 0x89;
        buf[75] = 0x0E;
        buf[76] = 0x9D;
        buf[77] = 0xA7;
        buf[78] = 0xB7;
        for b in &mut buf[79..=89] {
            *b = 0x80;
        }
        buf[93] = mode.value as u8;
        buf[96] = if mode.value == GXT114_MODE_STATIC {
            mode.brightness.clamp(0x12, 0xA2) as u8
        } else {
            mode.speed.clamp(0x12, 0x62) as u8
        };
        for &idx in &GXT114_FF_INDICES {
            buf[idx] = 0xFF;
        }
        buf[103] = c.r();
        buf[104] = c.g();
        buf[105] = c.b();
        buf[148..154].copy_from_slice(b"X01010");
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for TrustGXT114Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_packet()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_packet()
    }
}

const GXT180_MODE_STATIC: i32 = 1;
const GXT180_MODE_BREATHING: i32 = 2;
const GXT180_MODE_COLOR_SHIFT: i32 = 3;
const GXT180_MODE_OFF: i32 = 4;

pub struct TrustGXT180Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl TrustGXT180Controller {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Trust".to_string(),
                description: "Trust GXT 180 Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Static".to_string(),
                        value: GXT180_MODE_STATIC,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0,
                        brightness_max: 5,
                        brightness: 5,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: GXT180_MODE_BREATHING,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 10,
                        speed_max: 0,
                        speed: 5,
                        brightness_min: 0,
                        brightness_max: 5,
                        brightness: 5,
                        ..Default::default()
                    },
                    Mode {
                        name: "Color Shift".to_string(),
                        value: GXT180_MODE_COLOR_SHIFT,
                        flags: ModeFlags::HAS_SPEED
                            | ModeFlags::HAS_BRIGHTNESS
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        speed_min: 10,
                        speed_max: 0,
                        speed: 5,
                        brightness_min: 0,
                        brightness_max: 5,
                        brightness: 5,
                        ..Default::default()
                    },
                    Mode {
                        name: "Off".to_string(),
                        value: GXT180_MODE_OFF,
                        flags: ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Mouse".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "Logo".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_packet(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mut buf = [0u8; 64];
        buf[0..7].copy_from_slice(&[0x03, 0x06, 0xBB, 0xAA, 0x2A, 0x00, 0x0A]);
        if mode.value != GXT180_MODE_OFF {
            let c = self.state.colors[0];
            buf[8] = c.r();
            buf[9] = c.g();
            buf[10] = c.b();
        }
        buf[11] = mode.value as u8;
        buf[13] = mode.brightness.min(5) as u8;
        buf[14] = mode.speed.min(10) as u8;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for TrustGXT180Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_packet()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_packet()
    }
}

pub fn detect_trust_gxt_114(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, TRUST_GXT_114_SPECS, |dev, info, spec| {
        match TrustGXT114Controller::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}

pub fn detect_trust_gxt_180(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, TRUST_GXT_180_SPECS, |dev, info, spec| {
        match TrustGXT180Controller::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
