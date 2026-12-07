use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const LUXAFOR_VID: u16 = 0x04D8;
pub const LUXAFOR_FLAG_PID: u16 = 0xF372;

pub const LUXAFOR_SPECS: &[HidMatchSpec] = &[HidMatchSpec::vid_pid(
    "Luxafor Flag",
    LUXAFOR_VID,
    LUXAFOR_FLAG_PID,
)];

const LUXAFOR_MODE_DIRECT: i32 = 1;

pub struct LuxaforController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LuxaforController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut leds = Vec::with_capacity(6);
        for i in 1..=3 {
            leds.push(Led {
                name: format!("Flag LED {i}"),
                value: i,
            });
        }
        for i in 4..=6 {
            leds.push(Led {
                name: format!("Rear LED {}", i - 3),
                value: i,
            });
        }

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Luxafor".to_string(),
                description: "Luxafor Flag Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Accessory,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: LUXAFOR_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Self::pattern_mode("Traffic Lights", 0x0106),
                    Self::pattern_mode("Pattern 2", 0x0206),
                    Self::pattern_mode("Pattern 3", 0x0306),
                    Self::pattern_mode("Pattern 4", 0x0406),
                    Self::pattern_mode("Police", 0x0506),
                    Self::pattern_mode("Pattern 6", 0x0606),
                    Self::pattern_mode("Pattern 7", 0x0706),
                    Self::pattern_mode("Pattern 8", 0x0806),
                ],
                active_mode: 0,
                zones: vec![
                    Zone {
                        name: "Flag".to_string(),
                        zone_type: ZoneType::Single,
                        start_idx: 0,
                        leds_min: 3,
                        leds_max: 3,
                        leds_count: 3,
                        ..Default::default()
                    },
                    Zone {
                        name: "Rear".to_string(),
                        zone_type: ZoneType::Single,
                        start_idx: 3,
                        leds_min: 3,
                        leds_max: 3,
                        leds_count: 3,
                        ..Default::default()
                    },
                ],
                leds,
                colors: vec![RgbColor::BLACK; 6],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn pattern_mode(name: &str, value: i32) -> Mode {
        Mode {
            name: name.to_string(),
            value,
            color_mode: ModeColorMode::None,
            ..Default::default()
        }
    }

    fn send_led(&self, led_idx: usize) -> Result<()> {
        let c = self.state.colors[led_idx];
        let led_val = self.state.leds[led_idx].value as u8;
        let buf = [0x00, 0x01, led_val, c.r(), c.g(), c.b(), 100, 0x00, 0x00];
        self.dev.write(&buf)?;
        Ok(())
    }
}

impl RgbController for LuxaforController {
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
        let mode = &self.state.modes[self.state.active_mode];
        if mode.value == LUXAFOR_MODE_DIRECT {
            return self.device_update_leds();
        }
        let pattern = ((mode.value >> 8) & 0xFF) as u8;
        let buf = [0x00, 0x06, pattern, 255, 0x00, 0x00, 0x00, 0x00, 0x00];
        self.dev.write(&buf)?;
        Ok(())
    }
}

pub fn detect_luxafor(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, LUXAFOR_SPECS, |dev, info, spec| {
        match LuxaforController::open(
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
