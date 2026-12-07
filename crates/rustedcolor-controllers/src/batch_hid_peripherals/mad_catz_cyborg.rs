use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const MAD_CATZ_VID: u16 = 0x06A3;
pub const MAD_CATZ_CYBORG_PID: u16 = 0x0DC5;

pub const MAD_CATZ_CYBORG_SPECS: &[HidMatchSpec] = &[HidMatchSpec::vid_pid(
    "MadCatz Cyborg Gaming Light",
    MAD_CATZ_VID,
    MAD_CATZ_CYBORG_PID,
)];

pub struct MadCatzCyborgController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl MadCatzCyborgController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        dev.send_feature_report(&[0xA1, 0x00])?;

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "MadCatz".to_string(),
                description: "MadCatz Cyborg Gaming Light".to_string(),
                serial,
                location,
                device_type: DeviceType::Accessory,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    color_mode: ModeColorMode::PerLed,
                    brightness_min: 0,
                    brightness_max: 100,
                    brightness: 100,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Cyborg".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "LED".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_color_and_intensity(&self) -> Result<()> {
        let c = self.state.colors[0];
        let intensity = self.state.modes[self.state.active_mode]
            .brightness
            .min(100) as u8;
        self.dev
            .send_feature_report(&[0xA2, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00, 0x00, 0x00])?;
        self.dev.send_feature_report(&[0xA6, 0x00, intensity])?;
        Ok(())
    }
}

impl RgbController for MadCatzCyborgController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_color_and_intensity()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_color_and_intensity()
    }
}

pub fn detect_mad_catz_cyborg(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, MAD_CATZ_CYBORG_SPECS, |dev, info, spec| {
        match MadCatzCyborgController::open(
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
