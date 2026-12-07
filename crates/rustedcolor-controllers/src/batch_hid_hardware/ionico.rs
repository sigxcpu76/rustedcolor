use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const IONICO_VID: u16 = 0x048D;
const IONICO_LIGHTBAR_PID: u16 = 0x6005;
const IONICO_KEYBOARD_PID: u16 = 0xCE00;

const IONICO_REPORT_SIZE: usize = 9;
const IONICO_DIRECT_REPORT_SIZE: usize = 65;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IonicoVariant {
    LightBar,
    Keyboard,
}

pub struct IonicoController {
    dev: Box<dyn HidTransport>,
    variant: IonicoVariant,
    state: ControllerState,
}

impl IonicoController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, variant: IonicoVariant) -> Self {
        let (name, dev_type, led_count, zone_name, desc) = match variant {
            IonicoVariant::LightBar => (
                "Ionico Light Bar",
                DeviceType::LedStrip,
                22u32,
                "Light Bar",
                "Ionico Light Bar Device",
            ),
            IonicoVariant::Keyboard => (
                "Ionico Keyboard",
                DeviceType::Keyboard,
                4u32,
                "Keyboard Zones",
                "Ionico Keyboard Device",
            ),
        };

        let mut state = new_state(name.to_string(), "Ionico".to_string(), dev_type);
        state.description = desc.to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 0x32,
                brightness: 0x32,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                speed_min: 0,
                speed_max: 10,
                speed: 5,
                brightness_min: 0,
                brightness_max: 0x32,
                brightness: 0x32,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: if variant == IonicoVariant::LightBar {
                    0x20
                } else {
                    0x03
                },
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::MANUAL_SAVE,
                speed_min: 0,
                speed_max: 10,
                speed: 5,
                brightness_min: 0,
                brightness_max: 0x32,
                brightness: 0x32,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            if variant == IonicoVariant::LightBar {
                Mode {
                    name: "Raindrops".to_string(),
                    value: 0x0A,
                    flags: ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 5,
                    brightness_min: 0,
                    brightness_max: 0x32,
                    brightness: 0x32,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }
            } else {
                Mode {
                    name: "Flashing".to_string(),
                    value: 0x12,
                    flags: ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    speed_min: 0,
                    speed_max: 10,
                    speed: 5,
                    brightness_min: 0,
                    brightness_max: 0x32,
                    brightness: 0x32,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }
            },
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        for i in 0..led_count {
            state.leds.push(Led {
                name: format!("{zone_name} LED {}", i + 1),
                value: i,
            });
        }
        state.zones.push(Zone {
            name: zone_name.to_string(),
            zone_type: ZoneType::Linear,
            leds_min: led_count,
            leds_max: led_count,
            leds_count: led_count,
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        Self {
            dev,
            variant,
            state,
        }
    }

    fn send_feature9(&self, buf: [u8; IONICO_REPORT_SIZE]) {
        let _ = self.dev.send_feature_report(&buf);
    }

    fn send_colors(&self, is_mode: bool) {
        if self.variant == IonicoVariant::Keyboard || is_mode {
            for (i, c) in self.state.colors.iter().enumerate() {
                self.send_feature9([
                    0x00,
                    0x14,
                    0x00,
                    (i + 1) as u8,
                    c.r(),
                    c.g(),
                    c.b(),
                    0x00,
                    0x00,
                ]);
            }
        } else {
            self.send_feature9([0x00, 0x12, 0, 0, 0, 0, 0, 0, 0]);
            let mut pkt = [0u8; IONICO_DIRECT_REPORT_SIZE];
            for (i, c) in self.state.colors.iter().take(21).enumerate() {
                pkt[1 + 3 * i] = c.r();
                pkt[2 + 3 * i] = c.b();
                pkt[3 + 3 * i] = c.g();
            }
            let _ = self.dev.write(&pkt);
            self.send_feature9([0x00, 0x12, 0x00, 0x01, 0, 0, 0, 0, 0]);
        }
    }

    fn apply_mode(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        if mode.value == 0x00 {
            self.send_feature9([0x00, 0x09, 0x02, 0, 0, 0, 0, 0, 0]);
            return;
        }
        let is_direct = mode.value == 0x01;
        let hw_mode = if is_direct && self.variant == IonicoVariant::LightBar {
            0x33
        } else {
            mode.value as u8
        };
        let speed = if is_direct { 0 } else { mode.speed as u8 };
        self.send_feature9([
            0x00,
            0x08,
            0x02,
            hw_mode,
            speed,
            mode.brightness as u8,
            0x08,
            0x00,
            0x00,
        ]);
        if !is_direct {
            self.send_colors(true);
        }
    }
}

impl RgbController for IonicoController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> {
        let is_mode = self
            .state
            .modes
            .get(self.state.active_mode)
            .is_some_and(|m| m.value != 0x01);
        self.send_colors(is_mode);
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_mode(&mut self) -> Result<()> { self.apply_mode(); Ok(()) }
    fn device_save_mode(&mut self) -> Result<()> {
        self.send_feature9([0x00, 0x1A, 0x00, 0x01, 0x04, 0x00, 0x00, 0x00, 0x01]);
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Ionico Light Bar",
        HardwareHidMatch::new(
            Some(IONICO_VID),
            Some(IONICO_LIGHTBAR_PID),
            None,
            Some(0xFF03),
            Some(0x0001),
        ),
        |dev, info| Some(Box::new(IonicoController::open(dev, info, IonicoVariant::LightBar))),
    );
    register_hid_entry(
        rm,
        "Ionico Keyboard",
        HardwareHidMatch::new(
            Some(IONICO_VID),
            Some(IONICO_KEYBOARD_PID),
            None,
            Some(0xFF12),
            Some(0x0001),
        ),
        |dev, info| Some(Box::new(IonicoController::open(dev, info, IonicoVariant::Keyboard))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use rustedcolor_core::RgbColor;
    use std::ffi::CString;

    #[test]
    fn ionico_lightbar_rbg_order_and_keyboard_feature() {
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: IONICO_VID,
            product_id: IONICO_LIGHTBAR_PID,
            serial_number: String::new(),
            manufacturer: "Ionico".to_string(),
            product_string: "Light Bar".to_string(),
            interface_number: 1,
            usage_page: 0xFF03,
            usage: 1,
        };

        let m_lb = MockHidTransport::new();
        let mut lb = IonicoController::open(Box::new(m_lb.clone()), &info, IonicoVariant::LightBar);
        assert_eq!(lb.state().leds.len(), 22);
        lb.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        lb.device_update_leds().unwrap();
        let w = m_lb.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(&w[0][1..4], &[0x11, 0x33, 0x22]); // RBG order!

        // Verify LightBar Direct hw_mode = 0x33, Wave = 0x20, Raindrops = 0x0A
        m_lb.clear();
        lb.state_mut().active_mode = 0; // Direct
        lb.device_update_mode().unwrap();
        assert_eq!(m_lb.feature_reports_sent()[0][3], 0x33);
        assert_eq!(lb.state().modes[2].name, "Wave");
        assert_eq!(lb.state().modes[2].value, 0x20);
        assert_eq!(lb.state().modes[3].name, "Raindrops");
        assert_eq!(lb.state().modes[3].value, 0x0A);

        let m_kb = MockHidTransport::new();
        let mut kb = IonicoController::open(Box::new(m_kb.clone()), &info, IonicoVariant::Keyboard);
        assert_eq!(kb.state().leds.len(), 4);
        kb.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        kb.device_update_leds().unwrap();
        assert_eq!(m_kb.feature_reports_sent().len(), 4);
        assert_eq!(&m_kb.feature_reports_sent()[0][3..7], &[1, 0xAA, 0xBB, 0xCC]);
    }
}
