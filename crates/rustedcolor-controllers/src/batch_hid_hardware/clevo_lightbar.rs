use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const CLEVO_LIGHTBAR_VID: u16 = 0x048D;
const CLEVO_LIGHTBAR_PID: u16 = 0x7001;

const MODE_STATIC: i32 = 0x01;
const MODE_BREATH: i32 = 0x02;
const MODE_WAVE: i32 = 0x03;
const MODE_OFF: i32 = 0xFF;

const BRIGHTNESS_MIN: u32 = 0x00;
const BRIGHTNESS_MAX: u32 = 0x32;
const SPEED_MIN: u32 = 0x01;
const SPEED_MAX: u32 = 0x0A;
const SPEED_DEFAULT: u32 = 0x05;

pub struct ClevoLightbarController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl ClevoLightbarController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "CLEVO Lightbar".to_string(),
            "CLEVO Computers".to_string(),
            DeviceType::LedStrip,
        );
        state.description = "CLEVO Laptop Lightbar".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_BREATH,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: MODE_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                speed_min: SPEED_MIN,
                speed_max: SPEED_MAX,
                speed: SPEED_DEFAULT,
                brightness_min: BRIGHTNESS_MIN,
                brightness_max: BRIGHTNESS_MAX,
                brightness: BRIGHTNESS_MAX,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: MODE_OFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        state.zones.push(Zone {
            name: "Lightbar".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led {
            name: "Lightbar".to_string(),
            value: 0,
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn write_control(&self, data: [u8; 8]) {
        let _ = self.dev.send_feature_report(&data);
    }

    fn turn_off(&self) {
        self.write_control([0x12, 0x00, 0x03, 0, 0, 0, 0, 0]);
        self.write_control([0x08, 0x05, 0, 0, 0, 0, 0, 0]);
        self.write_control([0x08, 0x01, 0, 0, 0, 0, 0, 0]);
        self.write_control([0x1A, 0, 0, 0, 0, 0, 0, 0x01]);
    }

    fn set_color(&self, c: RgbColor) {
        self.write_control([0x14, 0x00, 0x01, c.r(), c.g(), c.b(), 0, 0]);
    }

    fn set_brightness(&self, b: u8) {
        self.write_control([0x08, 0x22, 0x01, 0x01, b, 0x01, 0, 0]);
    }

    fn set_mode(&self, mode: u8, brightness: u8, speed: u8) {
        let inv_speed = (SPEED_MAX + SPEED_MIN).saturating_sub(speed as u32) as u8;
        self.write_control([0x08, 0x22, mode, inv_speed, brightness, 0x01, 0, 0]);
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        if mode.value == MODE_OFF {
            self.turn_off();
            return;
        }
        let b = mode.brightness as u8;
        match mode.value {
            MODE_STATIC => {
                self.set_color(self.state.colors[0]);
                self.set_brightness(b);
            }
            MODE_BREATH => {
                self.set_color(self.state.colors[0]);
                self.set_mode(MODE_BREATH as u8, b, mode.speed as u8);
            }
            MODE_WAVE => {
                self.set_mode(MODE_WAVE as u8, b, mode.speed as u8);
            }
            _ => {}
        }
    }
}

impl RgbController for ClevoLightbarController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.apply();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.apply();
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.apply();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.apply();
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "CLEVO Lightbar",
        HardwareHidMatch::new(
            Some(CLEVO_LIGHTBAR_VID),
            Some(CLEVO_LIGHTBAR_PID),
            None,
            Some(0xFF03),
            Some(0x0002),
        ),
        |dev, info| Some(Box::new(ClevoLightbarController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn clevo_lightbar_packets() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: CLEVO_LIGHTBAR_VID,
            product_id: CLEVO_LIGHTBAR_PID,
            serial_number: String::new(),
            manufacturer: "CLEVO".to_string(),
            product_string: "Lightbar".to_string(),
            interface_number: 1,
            usage_page: 0xFF03,
            usage: 0x02,
        };
        let mut lb = ClevoLightbarController::open(Box::new(mock.clone()), &info);
        assert_eq!(lb.state().zones.len(), 1);
        lb.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        lb.device_update_leds().unwrap();
        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 2);
        assert_eq!(reps[0], vec![0x14, 0x00, 0x01, 0xAA, 0xBB, 0xCC, 0, 0]);
        assert_eq!(reps[1], vec![0x08, 0x22, 0x01, 0x01, 0x32, 0x01, 0, 0]);
    }
}
