use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const INSTANT_MICROELECTRONICS_VID: u16 = 0x30FA;
pub const ADVANCED_GTA_250_PID: u16 = 0x1030;
pub const ANKO_KM43243952_PID: u16 = 0x1440;
pub const ANKO_KM43277483_PID: u16 = 0x1540;
pub const ANTESPORTS_GM600_PID: u16 = 0x1040;

pub const INSTANT_MOUSE_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::ipu(
        "Advanced GTA 250 USB Gaming Mouse",
        INSTANT_MICROELECTRONICS_VID,
        ADVANCED_GTA_250_PID,
        1,
        0xFF01,
        0x01,
    ),
    HidMatchSpec::ipu(
        "Anko KM43243952 USB Gaming Mouse",
        INSTANT_MICROELECTRONICS_VID,
        ANKO_KM43243952_PID,
        1,
        0xFF01,
        0x01,
    ),
    HidMatchSpec::ipu(
        "Anko KM43277483 USB Gaming Mouse",
        INSTANT_MICROELECTRONICS_VID,
        ANKO_KM43277483_PID,
        1,
        0xFF01,
        0x01,
    ),
    HidMatchSpec::ipu(
        "AntEsports GM600 USB Gaming Mouse",
        INSTANT_MICROELECTRONICS_VID,
        ANTESPORTS_GM600_PID,
        1,
        0xFF01,
        0x01,
    ),
];

pub struct InstantMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl InstantMouseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        pid: u16,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x0A,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness: 7,
                brightness_min: 0,
                brightness_max: 7,
                ..Default::default()
            },
            Mode {
                name: "Rainbow wave".into(),
                value: 0x07,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Spectrum cycle".into(),
                value: 0x06,
                flags: ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: if pid == ANTESPORTS_GM600_PID { 0x09 } else { 0x08 },
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK],
                colors_min: 1,
                colors_max: 1,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                ..Default::default()
            },
            Mode {
                name: "Fill".into(),
                value: 0x03,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                brightness: 7,
                brightness_min: 0,
                brightness_max: 7,
                ..Default::default()
            },
            Mode {
                name: "Loop".into(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                brightness: 7,
                brightness_min: 0,
                brightness_max: 7,
                ..Default::default()
            },
        ];

        if pid == ANTESPORTS_GM600_PID {
            modes.push(Mode {
                name: "Enrpatured".into(),
                value: 0xBB,
                flags: ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                ..Default::default()
            });
            modes.push(Mode {
                name: "Flicker".into(),
                value: 0xB8,
                flags: ModeFlags::HAS_SPEED,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                ..Default::default()
            });
            modes.push(Mode {
                name: "Ripple".into(),
                value: 0xBA,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 5,
                speed: 2,
                ..Default::default()
            });
            modes.push(Mode {
                name: "Star treck".into(),
                value: 0xB9,
                ..Default::default()
            });
        }

        modes.push(Mode {
            name: "Off".into(),
            value: 0xFF,
            ..Default::default()
        });

        let state = ControllerState {
            name: name.into(),
            vendor: name.into(),
            description: "Instant USB Gaming Mouse".into(),
            location,
            serial,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Mouse".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Mouse".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_color(&self, color: RgbColor) -> Result<()> {
        let red = 0xF - (color.r() / 16);
        let grn = 0xF - (color.g() / 16);
        let blu = 0xF - (color.b() / 16);
        let mut pkt = [0u8; 8];
        pkt[0] = 0x07;
        pkt[1] = 0x14;
        pkt[3] = (red << 4) | (blu & 0xF);
        for i in (0..=0xA).step_by(2) {
            pkt[2] = ((i as u8) << 4) | (grn & 0xF);
            self.dev.send_feature_report(&pkt)?;
        }
        Ok(())
    }

    fn set_mode(&self, mode_value: u8, speed: u8, brightness: u8, direction: u8) -> Result<()> {
        let led_mask = 0xB;
        let pkt = [
            0x07,
            0x13,
            0xFF,
            (mode_value << 4) | (speed & 0xF),
            (direction << 4) | led_mask,
            0xF - (brightness & 0xF),
            mode_value & 0xF0,
            0x00,
        ];
        self.dev.send_feature_report(&pkt)
    }
}

impl RgbController for InstantMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_color(self.state.colors[0])
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        if m.value == 0xFF {
            self.set_mode(0x0A, 0, 0, 0)?;
            self.send_color(RgbColor::BLACK)
        } else {
            self.set_mode(
                m.value as u8,
                m.speed as u8,
                m.brightness as u8,
                m.direction as u8,
            )?;
            if m.colors.len() == 1 {
                self.send_color(m.colors[0])?;
            }
            Ok(())
        }
    }
}

pub fn detect_instant_mouse(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, INSTANT_MOUSE_SPECS, |dev, info, spec| {
        match InstantMouseController::open(
            dev,
            info.product_id,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
