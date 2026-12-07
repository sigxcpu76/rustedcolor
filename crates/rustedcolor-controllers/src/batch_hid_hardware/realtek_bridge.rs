use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const REALTEK_BRIDGE_VID: u16 = 0x0BDA;
const REALTEK_BRIDGE_PIDS: [(&str, u16); 3] = [
    ("RTL9220", 0x9220),
    ("RTL9201", 0x9201),
    ("RTL9210", 0x9210),
];

const HID_SET_PACKET: [u8; 31] = [
    0x56, 0x53, 0x42, 0x43, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0xE3,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const HID_GET_PACKET: [u8; 31] = [
    0x56, 0x53, 0x42, 0x43, 0x78, 0x56, 0x34, 0x12, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x10, 0xE2,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const HID_END_PACKET: [u8; 13] = [0x58, 0x53, 0x42, 0x53, 0, 0, 0, 0, 0, 0, 0, 0, 0];

const CTL_HDR_SIZE: usize = 64;
const CTL_DATA_SIZE: usize = 3220;
const MAX_APPCTL_ROW: usize = 43;

pub struct RealtekBridgeController {
    dev: Box<dyn HidTransport>,
    brctl_data: Vec<u8>,
    state: ControllerState,
}

impl RealtekBridgeController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, reg_name: &str) -> Option<Self> {
        let mut ctrl = Self {
            dev,
            brctl_data: vec![0u8; CTL_DATA_SIZE],
            state: new_state(
                if info.product_string.is_empty() {
                    reg_name.to_string()
                } else {
                    info.product_string.clone()
                },
                if info.manufacturer.is_empty() {
                    "Realtek".to_string()
                } else {
                    info.manufacturer.clone()
                },
                DeviceType::Storage,
            ),
        };

        if ctrl.get_support_openrgb() == 0 {
            return None;
        }
        ctrl.init();
        Some(ctrl)
    }

    fn report_id_and_len(data_len: usize) -> (u8, usize) {
        if data_len <= 64 {
            (0x59, 64)
        } else if data_len <= 512 {
            (0x5A, 512)
        } else if data_len <= 1200 {
            (0x5B, 1200)
        } else if data_len <= 2048 {
            (0x5C, 2048)
        } else {
            (0x57, 4096)
        }
    }

    fn usb_hid_ioctl(&self, cmd: &mut [u8], payload: &mut [u8], is_in: bool) -> bool {
        Self::usb_hid_ioctl_dev(&*self.dev, cmd, payload, is_in)
    }

    fn usb_hid_ioctl_dev(
        dev: &dyn HidTransport,
        cmd: &mut [u8],
        payload: &mut [u8],
        is_in: bool,
    ) -> bool {
        let data_len = payload.len();
        let (id, buf_len) = Self::report_id_and_len(data_len);
        if !is_in && !payload.is_empty() {
            cmd[0x04] = payload[0];
        }
        let dl_bytes = (data_len as u32).to_le_bytes();
        cmd[0x08..0x0C].copy_from_slice(&dl_bytes);
        cmd[0x1B..0x1F].copy_from_slice(&dl_bytes);
        let _ = dev.send_feature_report(&cmd[..31]);

        let mut xfer = vec![0u8; buf_len];
        if !is_in {
            xfer[..data_len.min(buf_len)].copy_from_slice(&payload[..data_len.min(buf_len)]);
        }
        xfer[0] = id;
        if is_in {
            if dev.get_feature_report(&mut xfer).unwrap_or(0) > 0 {
                let copy_len = data_len.min(xfer.len());
                payload[..copy_len].copy_from_slice(&xfer[..copy_len]);
            }
        } else {
            let _ = dev.send_feature_report(&xfer);
        }

        let mut end_pkt = HID_END_PACKET;
        dev.get_feature_report(&mut end_pkt).unwrap_or(0) > 0
    }

    fn get_support_openrgb(&self) -> u8 {
        let mut cmd = HID_GET_PACKET;
        cmd[0x13] = 0xCC;
        cmd[0x14] = 0x04;
        cmd[0x15] = 0x06;
        let mut sup = [0u8; 1];
        if self.usb_hid_ioctl(&mut cmd, &mut sup, true) {
            sup[0]
        } else {
            0
        }
    }

    fn init(&mut self) {
        let mut cmd = HID_GET_PACKET;
        cmd[0x13] = 0xCC;
        cmd[0x14] = 0x02;
        let mut hdr = [0u8; 64];
        self.usb_hid_ioctl(&mut cmd, &mut hdr, true);

        let num_leds = u32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]).clamp(1, 100);
        self.state.description = "Realtek Bridge Enclosure".to_string();
        self.state.location = self.state.location.clone();

        self.state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Blink".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Scroll".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        self.state.zones.push(Zone {
            name: "strip".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: num_leds,
            leds_max: num_leds,
            leds_count: num_leds,
            start_idx: 0,
            ..Default::default()
        });
        for i in 0..num_leds {
            self.state.leds.push(Led {
                name: format!("LED {}", i + 1),
                value: i,
            });
        }
        self.state.setup_colors();
    }

    fn set_appctl(&self, ctl_sts: u8) {
        let mut cmd = HID_SET_PACKET;
        cmd[0x13] = 0x4C;
        cmd[0x14] = 0x01;
        cmd[0x15] = ctl_sts;
        let mut v = [ctl_sts];
        self.usb_hid_ioctl(&mut cmd, &mut v, false);
    }

    fn set_brctl_data(&mut self) {
        let offset = CTL_HDR_SIZE as u32;
        let mut cmd = HID_SET_PACKET;
        cmd[0x13] = 0x4C;
        cmd[0x14] = 0x02;
        cmd[0x17..0x1B].copy_from_slice(&offset.to_le_bytes());
        Self::usb_hid_ioctl_dev(&*self.dev, &mut cmd, &mut self.brctl_data, false);
    }

    fn send_colors(&self) {
        self.set_appctl(1);
        let color_num = self.state.colors.len() as u32;
        let mut payload = vec![0u8; self.state.colors.len() * 3];
        for (i, c) in self.state.colors.iter().enumerate() {
            payload[i * 3] = c.r();
            payload[i * 3 + 1] = c.g();
            payload[i * 3 + 2] = c.b();
        }
        let mut cmd = HID_SET_PACKET;
        cmd[0x13] = 0x4C;
        cmd[0x14] = 0x03;
        cmd[0x15] = 0x06;
        cmd[0x17..0x1B].copy_from_slice(&color_num.to_le_bytes());
        self.usb_hid_ioctl(&mut cmd, &mut payload, false);
    }
}

impl RgbController for RealtekBridgeController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.send_colors(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.send_colors(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.send_colors(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == 0x00 {
            self.send_colors();
            return Ok(());
        }
        let num_leds = self.state.colors.len().min(20);
        let single_size = MAX_APPCTL_ROW * 3 + 32;
        self.brctl_data.fill(0);
        let c0 = mode.colors.first().copied().unwrap_or_default();
        for i in 0..num_leds {
            let base = i * single_size;
            self.brctl_data[base] = mode.value as u8;
            self.brctl_data[base + 1] = 1;
            self.brctl_data[base + 32] = c0.r();
            self.brctl_data[base + 33] = c0.g();
            self.brctl_data[base + 34] = c0.b();
        }
        self.set_brctl_data();
        self.set_appctl(0);
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    for (name, pid) in REALTEK_BRIDGE_PIDS {
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(
                Some(REALTEK_BRIDGE_VID),
                Some(pid),
                None,
                Some(0xFF00),
                Some(0x0001),
            ),
            move |dev, info| {
                RealtekBridgeController::open(dev, info, name)
                    .map(|c| Box::new(c) as Box<dyn RgbController>)
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn realtek_bridge_detect_and_direct_update() {
        let mock = MockHidTransport::new();
        mock.push_feature_response(vec![1; 64]); // support = 1
        mock.push_feature_response(vec![0; 13]);
        let mut hdr = vec![0u8; 64];
        hdr[24..28].copy_from_slice(&6u32.to_le_bytes());
        mock.push_feature_response(hdr);
        mock.push_feature_response(vec![0; 13]);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: REALTEK_BRIDGE_VID,
            product_id: 0x9220,
            serial_number: String::new(),
            manufacturer: "Realtek".to_string(),
            product_string: "RTL9220".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 0x0001,
        };
        let mut ctrl = RealtekBridgeController::open(Box::new(mock.clone()), &info, "RTL9220").unwrap();
        assert_eq!(ctrl.state().device_type, DeviceType::Storage);
        assert_eq!(ctrl.state().leds.len(), 6);

        mock.clear();
        mock.push_feature_response(vec![0; 13]);
        mock.push_feature_response(vec![0; 13]);
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x80);
        ctrl.device_update_leds().unwrap();
        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 4);
        assert_eq!(&reps[0][0x13..=0x15], &[0x4C, 0x01, 0x01]);
        assert_eq!(&reps[2][0..4], b"VSBC");
        assert_eq!(&reps[2][0x13..=0x1A], &[0x4C, 0x03, 0x06, 0x00, 6, 0, 0, 0]);

        mock.clear();
        mock.push_feature_response(vec![0; 13]);
        mock.push_feature_response(vec![0; 13]);
        ctrl.state_mut().active_mode = 1; // Static
        ctrl.device_update_mode().unwrap();
        let mreps = mock.feature_reports_sent();
        assert_eq!(&mreps[0][0x13..=0x14], &[0x4C, 0x02]);
        assert_eq!(&mreps[0][0x17..0x1B], &64u32.to_le_bytes());
        assert_eq!(&mreps[2][0x13..=0x15], &[0x4C, 0x01, 0x00]);
    }
}
