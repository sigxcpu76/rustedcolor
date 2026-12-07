use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const GAMESIR_VID: u16 = 0x3537;
pub const GAMESIR_NOVA_LITE_2_PID: u16 = 0x100F;
pub const GAMESIR_NOVA_LITE_2_WIRELESS_PID: u16 = 0x1098;

pub const GAMESIR_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::ipu("GameSir Nova 2 Lite", GAMESIR_VID, GAMESIR_NOVA_LITE_2_PID, 2, 0xFF7A, 0x0001),
    HidMatchSpec::ipu(
        "GameSir Nova 2 Lite (Wireless)",
        GAMESIR_VID,
        GAMESIR_NOVA_LITE_2_WIRELESS_PID,
        2,
        0xFF7A,
        0x0001,
    ),
];

pub struct GameSirController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl GameSirController {
    pub fn open(dev: Box<dyn HidTransport>, location: String, serial: String) -> Result<Self> {
        let state = ControllerState {
            name: "GameSir Nova 2 Lite".into(),
            vendor: "GameSir".into(),
            description: "GameSir RGB Device".into(),
            location,
            serial,
            device_type: DeviceType::Gamepad,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Static".into(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Controller".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Main LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for GameSirController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        let mut buf = [0u8; 65];
        buf[1] = 0x05;
        buf[2] = 0x08;
        buf[3] = 0x0A;
        buf[4] = 0x01;
        buf[5] = 0x03;
        buf[6] = c.r();
        buf[7] = c.g();
        buf[8] = c.b();
        let checksum: u16 = buf[1..10].iter().map(|&b| b as u16).sum();
        buf[10] = (checksum & 0xFF) as u8;
        self.dev.write(&buf)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_gamesir(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, GAMESIR_SPECS, |dev, info, _spec| {
        match GameSirController::open(
            dev,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
