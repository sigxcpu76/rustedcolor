use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const REDRAGON_MOUSE_VID: u16 = 0x04D9;

pub const REDRAGON_M711_PID: u16 = 0xFC30;
pub const REDRAGON_M715_PID: u16 = 0xFC39;
pub const REDRAGON_M716_PID: u16 = 0xFC3A;
pub const REDRAGON_M908_PID: u16 = 0xFC4D;
pub const REDRAGON_M602_PID: u16 = 0xFC38;
pub const REDRAGON_M808_PID: u16 = 0xFC5F;
pub const REDRAGON_M801_PID: u16 = 0xFC58;
pub const REDRAGON_M810_PID: u16 = 0xFA7E;
pub const REDRAGON_M987_PID: u16 = 0xFC69;
pub const REDRAGON_M921_PID: u16 = 0xFC40;
pub const REDRAGON_M711_FPS_1_PID: u16 = 0xFC62;
pub const REDRAGON_M901_K_2_PID: u16 = 0xFC5E;

pub const REDRAGON_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::iface_usage_page("Redragon M711", REDRAGON_MOUSE_VID, REDRAGON_M711_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M715", REDRAGON_MOUSE_VID, REDRAGON_M715_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M716", REDRAGON_MOUSE_VID, REDRAGON_M716_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M908", REDRAGON_MOUSE_VID, REDRAGON_M908_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M602", REDRAGON_MOUSE_VID, REDRAGON_M602_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M808", REDRAGON_MOUSE_VID, REDRAGON_M808_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M801", REDRAGON_MOUSE_VID, REDRAGON_M801_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M810", REDRAGON_MOUSE_VID, REDRAGON_M810_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M987", REDRAGON_MOUSE_VID, REDRAGON_M987_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M921", REDRAGON_MOUSE_VID, REDRAGON_M921_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M711-FPS-1", REDRAGON_MOUSE_VID, REDRAGON_M711_FPS_1_PID, 2, 0xFFA0),
    HidMatchSpec::iface_usage_page("Redragon M901-K-2", REDRAGON_MOUSE_VID, REDRAGON_M901_K_2_PID, 2, 0xFFA0),
];

const REDRAGON_MOUSE_MODE_WAVE: i32 = 0x00;
const REDRAGON_MOUSE_MODE_RANDOM_BREATHING: i32 = 0x01;
const REDRAGON_MOUSE_MODE_STATIC: i32 = 0x02;
const REDRAGON_MOUSE_MODE_BREATHING: i32 = 0x04;
const REDRAGON_MOUSE_MODE_RAINBOW: i32 = 0x08;
const REDRAGON_MOUSE_MODE_FLASHING: i32 = 0x10;

pub struct RedragonMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl RedragonMouseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        Self::send_write_packet(&*dev, 0x002C, &[0x00])?;
        Self::send_apply(&*dev)?;

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Redragon".to_string(),
                description: "Redragon Mouse Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Static".to_string(),
                        value: REDRAGON_MOUSE_MODE_STATIC,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Mode {
                        name: "Wave".to_string(),
                        value: REDRAGON_MOUSE_MODE_WAVE,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: REDRAGON_MOUSE_MODE_BREATHING,
                        flags: ModeFlags::HAS_PER_LED_COLOR
                            | ModeFlags::HAS_RANDOM_COLOR
                            | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Mode {
                        name: "Rainbow".to_string(),
                        value: REDRAGON_MOUSE_MODE_RAINBOW,
                        flags: ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::None,
                        ..Default::default()
                    },
                    Mode {
                        name: "Flashing".to_string(),
                        value: REDRAGON_MOUSE_MODE_FLASHING,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                        color_mode: ModeColorMode::PerLed,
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
                    name: "Mouse".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_write_packet(dev: &dyn HidTransport, address: u16, data: &[u8]) -> Result<()> {
        let mut buf = [0u8; 16];
        buf[0] = 0x02;
        buf[1] = 0xF3;
        buf[2] = (address & 0xFF) as u8;
        buf[3] = (address >> 8) as u8;
        buf[4] = data.len() as u8;
        let len = data.len().min(8);
        buf[8..8 + len].copy_from_slice(&data[..len]);
        dev.send_feature_report(&buf)
    }

    fn send_apply(dev: &dyn HidTransport) -> Result<()> {
        let mut buf = [0u8; 16];
        buf[0] = 0x02;
        buf[1] = 0xF1;
        buf[2] = 0x02;
        buf[3] = 0x04;
        dev.send_feature_report(&buf)
    }
}

impl RgbController for RedragonMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        Self::send_write_packet(&*self.dev, 0x0449, &[c.r(), c.g(), c.b()])?;
        Self::send_apply(&*self.dev)
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let random = mode.color_mode == ModeColorMode::Random;
        let hw_mode = if mode.value == REDRAGON_MOUSE_MODE_BREATHING && random {
            REDRAGON_MOUSE_MODE_RANDOM_BREATHING as u8
        } else {
            mode.value as u8
        };
        let c = self.state.colors[0];
        Self::send_write_packet(
            &*self.dev,
            0x0449,
            &[c.r(), c.g(), c.b(), 0x01, 0x00, hw_mode],
        )?;
        Self::send_apply(&*self.dev)
    }
}

pub fn detect_redragon_mice(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, REDRAGON_SPECS, |dev, info, spec| {
        match RedragonMouseController::open(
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
