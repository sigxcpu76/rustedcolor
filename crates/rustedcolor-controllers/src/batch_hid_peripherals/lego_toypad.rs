use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const LEGO_TOYPAD_VID: u16 = 0x0E6F;
pub const LEGO_TOYPAD_PID: u16 = 0x0241;

pub const LEGO_TOYPAD_SPECS: &[HidMatchSpec] = &[HidMatchSpec::vid_pid(
    "Lego Dimensions Toypad Base",
    LEGO_TOYPAD_VID,
    LEGO_TOYPAD_PID,
)];

const TOYPAD_MODE_DIRECT: i32 = 0x00;
const TOYPAD_MODE_FADE: i32 = 0xC2;
const TOYPAD_MODE_FLASH: i32 = 0xC3;

pub struct LegoToypadController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LegoToypadController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut activate = [0u8; 32];
        let magic: [u8; 18] = [
            0x55, 0x0F, 0xB0, 0x01, 0x28, 0x63, 0x29, 0x20, 0x4C, 0x45, 0x47, 0x4F, 0x20, 0x32,
            0x30, 0x31, 0x34, 0xF7,
        ];
        activate[1..19].copy_from_slice(&magic);
        dev.write(&activate)?;

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Logic3".to_string(),
                description: "Lego Dimensions Toypad Base".to_string(),
                serial,
                location,
                device_type: DeviceType::LedStrip,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: TOYPAD_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Mode {
                        name: "Flash".to_string(),
                        value: TOYPAD_MODE_FLASH,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 0,
                        speed_max: 255,
                        speed: 127,
                        ..Default::default()
                    },
                    Mode {
                        name: "Fade".to_string(),
                        value: TOYPAD_MODE_FADE,
                        flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                        color_mode: ModeColorMode::PerLed,
                        speed_min: 0,
                        speed_max: 255,
                        speed: 127,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![
                    Zone {
                        name: "Center".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_min: 1,
                        leds_max: 1,
                        leds_count: 1,
                        ..Default::default()
                    },
                    Zone {
                        name: "Left".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 1,
                        leds_min: 1,
                        leds_max: 1,
                        leds_count: 1,
                        ..Default::default()
                    },
                    Zone {
                        name: "Right".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 2,
                        leds_min: 1,
                        leds_max: 1,
                        leds_count: 1,
                        ..Default::default()
                    },
                ],
                leds: vec![
                    Led {
                        name: "Center LED".to_string(),
                        value: 0,
                    },
                    Led {
                        name: "Left LED".to_string(),
                        value: 1,
                    },
                    Led {
                        name: "Right LED".to_string(),
                        value: 2,
                    },
                ],
                colors: vec![RgbColor::BLACK; 3],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_zone(&self, zone_idx: usize) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let color = self.state.colors[zone_idx];
        let zone_id = (zone_idx + 1) as u8;
        let speed = mode.speed.min(255) as u8;
        let mut buf = [0u8; 32];

        match mode.value {
            TOYPAD_MODE_DIRECT => {
                buf[1..9].copy_from_slice(&[
                    0x55,
                    0x06,
                    0xC0,
                    0x02,
                    zone_id,
                    color.r(),
                    color.g(),
                    color.b(),
                ]);
                buf[9] = buf[1..9].iter().fold(0u8, |a, &b| a.wrapping_add(b));
            }
            TOYPAD_MODE_FADE => {
                buf[1..11].copy_from_slice(&[
                    0x55,
                    0x08,
                    0xC2,
                    0x0F,
                    zone_id,
                    speed,
                    10,
                    color.r(),
                    color.g(),
                    color.b(),
                ]);
                buf[11] = buf[1..11].iter().fold(0u8, |a, &b| a.wrapping_add(b));
            }
            _ => {
                buf[1..12].copy_from_slice(&[
                    0x55,
                    0x09,
                    0xC3,
                    0x1F,
                    zone_id,
                    speed,
                    speed,
                    10,
                    color.r(),
                    color.g(),
                    color.b(),
                ]);
                buf[12] = buf[1..12].iter().fold(0u8, |a, &b| a.wrapping_add(b));
            }
        }
        self.dev.write(&buf)?;
        Ok(())
    }
}

impl RgbController for LegoToypadController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..3 {
            self.send_zone(z)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if zone_idx < 3 {
            self.send_zone(zone_idx)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_lego_toypad(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, LEGO_TOYPAD_SPECS, |dev, info, spec| {
        match LegoToypadController::open(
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
