use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const PATRIOT_VIPER_VID: u16 = 0x0C45;
pub const PATRIOT_VIPER_V550_PID: u16 = 0x7E18;

pub const PATRIOT_VIPER_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Patriot Viper V550",
    PATRIOT_VIPER_VID,
    PATRIOT_VIPER_V550_PID,
    2,
    0xFF18,
    0x01,
)];

pub struct PatriotViperMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl PatriotViperMouseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        #[rustfmt::skip]
        let init_buf: [u8; 64] = [
            0x01, 0x00, 0x12, 0x12, 0x00, 0x00, 0x00, 0x00,
            0x70, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0x50, 0xDE, 0x8D, 0x77,
            0x09, 0xDF, 0x8D, 0x77, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x30, 0x58, 0x7C, 0x77,
            0x78, 0x81, 0x43, 0x00, 0x30, 0x58, 0x7C, 0x77,
            0x8C, 0x5D, 0x9B, 0x77, 0x00, 0x00, 0x3D, 0x00,
            0x98, 0xF5, 0x19, 0x08, 0x00, 0x00, 0x00, 0xEE,
        ];
        dev.send_feature_report(&init_buf)?;

        let leds: Vec<Led> = (1..=7)
            .map(|i| Led {
                name: format!("LED {i}"),
                value: i - 1,
            })
            .collect();

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Patriot".to_string(),
                description: "Patriot Viper Mouse Device".to_string(),
                serial,
                location,
                device_type: DeviceType::Mouse,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 1,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![
                    Zone {
                        name: "Left".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_min: 3,
                        leds_max: 3,
                        leds_count: 3,
                        ..Default::default()
                    },
                    Zone {
                        name: "Right".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 3,
                        leds_min: 3,
                        leds_max: 3,
                        leds_count: 3,
                        ..Default::default()
                    },
                    Zone {
                        name: "Mousewheel".to_string(),
                        zone_type: ZoneType::Single,
                        start_idx: 6,
                        leds_min: 1,
                        leds_max: 1,
                        leds_count: 1,
                        ..Default::default()
                    },
                ],
                leds,
                colors: vec![RgbColor::BLACK; 7],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_led(&self, led_index: usize, c: RgbColor) -> Result<()> {
        let mut buf = [0u8; 64];
        buf[0] = 0x01;
        buf[1] = 0x13;
        buf[2] = led_index as u8;
        buf[3] = 0xFF;
        buf[4] = c.r();
        buf[5] = c.g();
        buf[6] = c.b();
        let xor_val = buf[..63].iter().fold(0u8, |acc, &b| acc ^ b);
        buf[63] = if xor_val % 2 == 0 {
            xor_val.wrapping_add(1)
        } else {
            xor_val.wrapping_sub(1)
        };
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for PatriotViperMouseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for (idx, &c) in self.state.colors.iter().enumerate() {
            self.send_led(idx, c)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(&c) = self.state.colors.get(led_idx) {
            self.send_led(led_idx, c)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_patriot_viper_mouse(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, PATRIOT_VIPER_SPECS, |dev, info, spec| {
        match PatriotViperMouseController::open(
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
