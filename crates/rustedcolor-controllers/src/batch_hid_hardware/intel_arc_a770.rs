use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const INTEL_ARC_VID: u16 = 0x2516;
const INTEL_ARC_A770_PID: u16 = 0x01B5;

pub struct IntelArcA770LeController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl IntelArcA770LeController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "Intel Arc A770 Limited Edition".to_string(),
            "Intel".to_string(),
            DeviceType::Gpu,
        );
        state.description = "Intel Arc A770 Limited Edition Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.version = Self::read_firmware(&*dev);

        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0xFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let zone_defs: [(&str, ZoneType, u32, u8); 5] = [
            ("Fan 1", ZoneType::Linear, 16, 0x00),
            ("Fan 2", ZoneType::Linear, 16, 0x10),
            ("Back", ZoneType::Linear, 8, 0x20),
            ("Ring", ZoneType::Linear, 50, 0x64),
            ("Logo", ZoneType::Single, 1, 0x96),
        ];
        for (zname, zt, count, base_id) in zone_defs {
            let start_idx = state.leds.len();
            state.zones.push(Zone {
                name: zname.to_string(),
                zone_type: zt,
                leds_min: count,
                leds_max: count,
                leds_count: count,
                start_idx,
                ..Default::default()
            });
            for i in 0..count {
                state.leds.push(Led {
                    name: if count == 1 {
                        zname.to_string()
                    } else {
                        format!("{zname} LED {}", i + 1)
                    },
                    value: (base_id + i as u8) as u32,
                });
            }
        }
        state.setup_colors();

        let ctrl = Self { dev, state };
        ctrl.send_enable(true);
        ctrl
    }

    fn read_firmware(dev: &dyn HidTransport) -> String {
        let mut buf = [0u8; 65];
        buf[1] = 0x12;
        buf[2] = 0x20;
        let _ = dev.write(&buf);
        let mut rbuf = [0u8; 64];
        if dev.read(&mut rbuf).unwrap_or(0) >= 24 {
            let units: Vec<u16> = (0..8)
                .map(|i| u16::from_le_bytes([rbuf[8 + i * 2], rbuf[8 + i * 2 + 1]]))
                .take_while(|&u| u != 0)
                .collect();
            String::from_utf16_lossy(&units)
        } else {
            String::new()
        }
    }

    fn send_enable(&self, direct: bool) {
        let mut buf = [0u8; 65];
        buf[1] = 0x41;
        buf[2] = if direct { 0x03 } else { 0x80 };
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn send_direct_chunk(&self, leds: &[(u8, RgbColor)]) {
        let mut buf = [0u8; 65];
        buf[1] = 0xC0;
        buf[2] = 0x01;
        buf[3] = leds.len() as u8;
        for (i, &(id, c)) in leds.iter().enumerate() {
            let off = 5 + i * 4;
            buf[off] = id;
            if id == 0x96 {
                buf[off + 1] = c.r().max(c.g()).max(c.b());
                buf[off + 2] = 0;
                buf[off + 3] = 0;
            } else {
                buf[off + 1] = c.r();
                buf[off + 2] = c.g();
                buf[off + 3] = c.b();
            }
        }
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn push_all(&self) {
        let items: Vec<(u8, RgbColor)> = self
            .state
            .leds
            .iter()
            .zip(self.state.colors.iter())
            .map(|(l, &c)| (l.value as u8, c))
            .collect();
        for chunk in items.chunks(15) {
            self.send_direct_chunk(chunk);
        }
    }
}

impl RgbController for IntelArcA770LeController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.push_all(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.push_all(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.push_all(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.send_enable(true); Ok(()) }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Intel Arc A770 Limited Edition",
        HardwareHidMatch::new(
            Some(INTEL_ARC_VID),
            Some(INTEL_ARC_A770_PID),
            Some(1),
            Some(0xFF00),
            None,
        ),
        |dev, info| Some(Box::new(IntelArcA770LeController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn intel_arc_a770_zones_and_logo_brightness() {
        let mock = MockHidTransport::new();
        let mut fw = vec![0u8; 64];
        for (i, &b) in b"1.00".iter().enumerate() {
            fw[8 + i * 2] = b;
        }
        mock.push_read_response(fw);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: INTEL_ARC_VID,
            product_id: INTEL_ARC_A770_PID,
            serial_number: String::new(),
            manufacturer: "Intel".to_string(),
            product_string: "Arc A770".to_string(),
            interface_number: 1,
            usage_page: 0xFF00,
            usage: 1,
        };
        let mut gpu = IntelArcA770LeController::open(Box::new(mock.clone()), &info);
        assert_eq!(gpu.state().zones.len(), 5);
        assert_eq!(gpu.state().leds.len(), 91);

        mock.clear();
        gpu.state_mut().colors[90] = RgbColor::from_rgb(10, 200, 30);
        gpu.device_update_leds().unwrap();

        let writes = mock.writes();
        assert_eq!(writes.len(), 7); // ceil(91 / 15) = 7
        assert_eq!(&writes[6][1..9], &[0xC0, 0x01, 1, 0x00, 0x96, 200, 0, 0]);
    }
}
