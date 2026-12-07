use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const LEXIP_VID: u16 = 0x04D8;
pub const LEXIP_NP93_ALPHA_PID: u16 = 0xFD0A;

pub const LEXIP_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Np93 ALPHA - Gaming Mouse",
    LEXIP_VID,
    LEXIP_NP93_ALPHA_PID,
    0,
    0x0001,
    2,
)];

pub struct LexipMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LexipMouseController {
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
                vendor: "Lexip".to_string(),
                description: "Lexip Np93 ALPHA Gaming Mouse".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Mouse".to_string(),
                    zone_type: ZoneType::Linear,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "LED 1".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }
}

impl RgbController for LexipMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        let mut buf = [0u8; 64];
        buf[1] = 0x24;
        buf[2] = 0x01;
        buf[3] = c.r();
        buf[4] = c.g();
        buf[5] = c.b();
        buf[7] = 0x64;
        buf[8] = 0x80;
        self.dev.write(&buf)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_lexip_mouse(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, LEXIP_SPECS, |dev, info, spec| {
        match LexipMouseController::open(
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
