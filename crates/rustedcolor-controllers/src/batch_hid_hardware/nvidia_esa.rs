use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const NVIDIA_ESA_VID: u16 = 0x0955;
const DELL_XPS_730X_PID: u16 = 0x000A;

pub struct NvidiaEsaController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl NvidiaEsaController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "Nvidia ESA - Dell XPS 730x".to_string(),
            "NVIDIA".to_string(),
            DeviceType::Case,
        );
        state.description = "NVIDIA ESA Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        for i in 0..5u32 {
            let zname = format!("Zone {}", i + 1);
            state.zones.push(Zone {
                name: zname.clone(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: i as usize,
                ..Default::default()
            });
            state.leds.push(Led {
                name: zname,
                value: i,
            });
        }
        state.setup_colors();

        Self { dev, state }
    }

    fn scale_inverted_4bit(val: u8) -> u8 {
        0x0Fu8.saturating_sub(((0x0F * (val as u16)) / 255) as u8)
    }

    fn send_zone(&self, zone_idx: usize) {
        let Some(&c) = self.state.colors.get(zone_idx) else {
            return;
        };
        let pkt = [
            0x42 + (zone_idx as u8),
            Self::scale_inverted_4bit(c.r()),
            Self::scale_inverted_4bit(c.g()),
            Self::scale_inverted_4bit(c.b()),
        ];
        let _ = self.dev.write(&pkt);
    }
}

impl RgbController for NvidiaEsaController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..self.state.zones.len() {
            self.send_zone(z);
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> { self.send_zone(zone_idx); Ok(()) }
    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> { self.send_zone(led_idx); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { Ok(()) }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Nvidia ESA - Dell XPS 730x",
        HardwareHidMatch::new(
            Some(NVIDIA_ESA_VID),
            Some(DELL_XPS_730X_PID),
            None,
            Some(0xFFDE),
            Some(0x02),
        ),
        |dev, info| Some(Box::new(NvidiaEsaController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use rustedcolor_core::RgbColor;
    use std::ffi::CString;

    #[test]
    fn nvidia_esa_inverted_4bit_channels() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: NVIDIA_ESA_VID,
            product_id: DELL_XPS_730X_PID,
            serial_number: String::new(),
            manufacturer: "NVIDIA".to_string(),
            product_string: "ESA".to_string(),
            interface_number: 0,
            usage_page: 0xFFDE,
            usage: 0x02,
        };
        let mut esa = NvidiaEsaController::open(Box::new(mock.clone()), &info);
        assert_eq!(esa.state().zones.len(), 5);
        esa.state_mut().colors[0] = RgbColor::from_rgb(255, 0, 128);
        esa.device_update_zone_leds(0).unwrap();

        let w = mock.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0], vec![0x42, 0x00, 0x0F, 0x08]);
    }
}
