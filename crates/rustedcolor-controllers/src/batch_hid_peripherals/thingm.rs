use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const THINGM_VID: u16 = 0x27B8;
pub const THINGM_BLINK1_PID: u16 = 0x01ED;

pub const THINGM_SPECS: &[HidMatchSpec] = &[HidMatchSpec::page_usage(
    "ThingM blink(1) mk2",
    THINGM_VID,
    THINGM_BLINK1_PID,
    0xFF00,
    0x0001,
)];

const THINGM_MODE_OFF: i32 = 0;
const THINGM_MODE_DIRECT: i32 = 1;
const THINGM_MODE_FADE: i32 = 2;

pub struct BlinkController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl BlinkController {
    pub fn open(dev: Box<dyn HidTransport>, location: String, serial: String) -> Result<Self> {
        let ctrl = Self {
            dev,
            state: ControllerState {
                name: "Blink".to_string(),
                vendor: "ThingM".to_string(),
                description: "ThingM blink(1) mk2".to_string(),
                serial,
                location,
                device_type: DeviceType::LedStrip,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Off".to_string(),
                        value: THINGM_MODE_OFF,
                        color_mode: ModeColorMode::None,
                        ..Default::default()
                    },
                    Mode {
                        name: "Direct".to_string(),
                        value: THINGM_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Mode {
                        name: "Fade".to_string(),
                        value: THINGM_MODE_FADE,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_SPEED,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 0x0000,
                        speed_max: 0xFFFF,
                        speed: 0x0000,
                        ..Default::default()
                    },
                ],
                active_mode: 1,
                zones: vec![Zone {
                    name: "blink(1) mk2".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 2,
                    leds_max: 2,
                    leds_count: 2,
                    ..Default::default()
                }],
                leds: vec![
                    Led {
                        name: "LED A".to_string(),
                        value: 1,
                    },
                    Led {
                        name: "LED B".to_string(),
                        value: 2,
                    },
                ],
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_led(&self, led_idx: usize) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let (r, g, b, spd) = if mode.value == THINGM_MODE_OFF {
            (0u8, 0u8, 0u8, 0u16)
        } else {
            let c = self.state.colors[led_idx];
            let s = if mode.value == THINGM_MODE_FADE {
                mode.speed.min(0xFFFF) as u16
            } else {
                0u16
            };
            (c.r(), c.g(), c.b(), s)
        };
        let led_val = self.state.leds[led_idx].value as u8;
        let buf: [u8; 9] = [
            0x01,
            0x63,
            r,
            g,
            b,
            if spd > 0 { (spd >> 8) as u8 } else { 0 },
            if spd > 0 { (spd & 0xFF) as u8 } else { 0 },
            led_val,
            0x00,
        ];
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for BlinkController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for i in 0..self.state.leds.len() {
            self.send_led(i)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if led_idx < self.state.leds.len() {
            self.send_led(led_idx)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_thingm(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, THINGM_SPECS, |dev, info, _spec| {
        match BlinkController::open(
            dev,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
