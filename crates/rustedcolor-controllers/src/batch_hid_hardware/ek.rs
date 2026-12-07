use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const EK_VID: u16 = 0x0483;
const EK_LOOP_CONNECT_PID: u16 = 0x5750;
const EK_PACKET_LENGTH: usize = 0x3F;

const EK_COLOUR_MODE_DATA: [[u8; 16]; 9] = [
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x01, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x02, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x03, 0xFF, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x04, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x05, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x06, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x07, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x08, 0x00, 0xFF, 0x64],
    [0x10, 0x12, 0x29, 0xAA, 0x01, 0x10, 0xA2, 0x60, 0x00, 0x10, 0x20, 0x01, 0x09, 0x00, 0xFF, 0x64],
];

const EK_SPEED_MODE_DATA: [[u8; 9]; 9] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
    [0x00, 0x0C, 0x19, 0x25, 0x32, 0x3E, 0x4B, 0x57, 0x64],
];

pub struct EkController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl EkController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let name = format!("{} {}", info.manufacturer, info.product_string).trim().to_string();
        let mut state = new_state(
            if name.is_empty() {
                "EK Loop Connect".to_string()
            } else {
                name
            },
            "EK".to_string(),
            DeviceType::Cooler,
        );
        state.description = "EK Loop Connect Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Static".to_string(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 1,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Fading".to_string(),
                value: 2,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Marquee".to_string(),
                value: 3,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Covering Marquee".to_string(),
                value: 4,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Pulse".to_string(),
                value: 5,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Wave".to_string(),
                value: 6,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Alternating".to_string(),
                value: 7,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Candle".to_string(),
                value: 8,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 8,
                speed: 4,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        state.zones.push(Zone {
            name: "Loop Connect".to_string(),
            zone_type: ZoneType::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            start_idx: 0,
            ..Default::default()
        });
        state.leds.push(Led {
            name: "Loop Connect LED".to_string(),
            value: 0,
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn send_update(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        let mode_idx = (mode.value as usize).min(EK_COLOUR_MODE_DATA.len() - 1);
        let speed_idx = (mode.speed as usize).min(8);
        let color: RgbColor = self.state.colors.first().copied().unwrap_or_default();

        let mut buffer = [0u8; EK_PACKET_LENGTH];
        buffer[..16].copy_from_slice(&EK_COLOUR_MODE_DATA[mode_idx]);
        buffer[14] = EK_SPEED_MODE_DATA[mode_idx][speed_idx];
        buffer[16] = color.r();
        buffer[17] = color.g();
        buffer[18] = color.b();
        buffer[10] = 0x10;
        buffer[47] = 0xFF;
        buffer[48] = 0x00;
        let _ = self.dev.write(&buffer);
    }
}

impl RgbController for EkController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_update();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.send_update();
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.send_update();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_update();
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "EK Loop Connect",
        HardwareHidMatch::new(
            Some(EK_VID),
            Some(EK_LOOP_CONNECT_PID),
            Some(0),
            Some(0xFFA0),
            Some(1),
        ),
        |dev, info| Some(Box::new(EkController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn ek_loop_connect_packet_framing() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: EK_VID,
            product_id: EK_LOOP_CONNECT_PID,
            serial_number: String::new(),
            manufacturer: "EK".to_string(),
            product_string: "Loop Connect".to_string(),
            interface_number: 0,
            usage_page: 0xFFA0,
            usage: 1,
        };
        let mut ek = EkController::open(Box::new(mock.clone()), &info);
        assert_eq!(ek.state().modes.len(), 9);
        ek.state_mut().active_mode = 1; // Breathing
        ek.state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
        ek.device_update_leds().unwrap();

        let writes = mock.writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].len(), EK_PACKET_LENGTH);
        assert_eq!(writes[0][10], 0x10);
        assert_eq!(writes[0][12], 0x02);
        assert_eq!(writes[0][14], 0x32);
        assert_eq!(&writes[0][16..19], &[0x12, 0x34, 0x56]);
        assert_eq!(writes[0][47], 0xFF);
    }
}
