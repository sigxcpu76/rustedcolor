use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, zone_colors, zone_for_led, HardwareHidMatch};

const REALTEK_ARGB_VID: u16 = 0x0BDA;
const REALTEK_ARGB_PID: u16 = 0x9209;
const NUM_ARGB_GRP: usize = 5;
const CTL_HDR_SIZE: usize = 80;
const CTL_DATA_SIZE: usize = 96;

const HID_SET_PACKET: [u8; 31] = [
    0x56, 0x53, 0x42, 0x43, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0xE3,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const HID_GET_PACKET: [u8; 31] = [
    0x56, 0x53, 0x42, 0x43, 0x78, 0x56, 0x34, 0x12, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x10, 0xE2,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const HID_END_PACKET: [u8; 13] = [0x58, 0x53, 0x42, 0x53, 0, 0, 0, 0, 0, 0, 0, 0, 0];

pub struct RealtekArgbController {
    dev: Box<dyn HidTransport>,
    hdr: [u8; CTL_HDR_SIZE],
    custled: [u8; 64],
    data: [[u8; CTL_DATA_SIZE]; NUM_ARGB_GRP],
    appctl: [u8; NUM_ARGB_GRP],
    state: ControllerState,
}

impl RealtekArgbController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Option<Self> {
        let mut ctrl = Self {
            dev,
            hdr: [0u8; CTL_HDR_SIZE],
            custled: [0u8; 64],
            data: [[0u8; CTL_DATA_SIZE]; NUM_ARGB_GRP],
            appctl: [0u8; NUM_ARGB_GRP],
            state: new_state(
                if info.product_string.is_empty() {
                    "RTL9209".to_string()
                } else {
                    info.product_string.clone()
                },
                if info.manufacturer.is_empty() {
                    "Realtek".to_string()
                } else {
                    info.manufacturer.clone()
                },
                DeviceType::LedStrip,
            ),
        };

        if ctrl.get_support_openrgb() == 0 {
            return None;
        }
        ctrl.device_init();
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

    fn usb_hid_ioctl(&self, cmd: &mut [u8], payload: &mut [u8], offset: usize, is_in: bool) -> bool {
        let data_len = payload.len();
        let (id, buf_len) = Self::report_id_and_len(data_len);
        if !is_in && !payload.is_empty() {
            cmd[0x04] = payload[0];
        }
        let dl_bytes = (data_len as u32).to_le_bytes();
        cmd[0x08..0x0C].copy_from_slice(&dl_bytes);
        cmd[0x1B..0x1F].copy_from_slice(&dl_bytes);
        let _ = self.dev.send_feature_report(&cmd[..31]);

        let mut xfer = vec![0u8; buf_len];
        if !is_in {
            let n = data_len.min(buf_len);
            xfer[..n].copy_from_slice(&payload[..n]);
        }
        xfer[0] = id;
        if is_in {
            if self.dev.get_feature_report(&mut xfer).unwrap_or(0) > 0 {
                let start = offset.min(xfer.len());
                let end = (start + data_len).min(xfer.len());
                let copy_len = end - start;
                payload[..copy_len].copy_from_slice(&xfer[start..end]);
            }
        } else {
            let _ = self.dev.send_feature_report(&xfer);
        }

        let mut end_pkt = HID_END_PACKET;
        self.dev.get_feature_report(&mut end_pkt).unwrap_or(0) > 0
    }

    fn get_support_openrgb(&self) -> u8 {
        let mut cmd = HID_GET_PACKET;
        cmd[0x13] = 0xCC;
        cmd[0x14] = 0x04;
        cmd[0x15] = 0x06;
        let mut sup = [0u8; 1];
        if self.usb_hid_ioctl(&mut cmd, &mut sup, 0, true) {
            sup[0]
        } else {
            0
        }
    }

    fn get_fw_ver(&self) -> String {
        let mut cmd = HID_GET_PACKET;
        cmd[0x13] = 0xA5;
        let mut buf = [0u8; 8];
        if self.usb_hid_ioctl(&mut cmd, &mut buf, 0, true) {
            format!("{}.{}.{}.{}", buf[0], buf[1], buf[2], buf[3])
        } else {
            String::new()
        }
    }

    fn device_init(&mut self) {
        // write unlock
        let mut ucmd = HID_SET_PACKET;
        ucmd[0x13] = 0xBB;
        let mut unlock = [1u8];
        self.usb_hid_ioctl(&mut ucmd, &mut unlock, 0, false);

        // read argbctl_hdr
        let mut hcmd = HID_GET_PACKET;
        hcmd[0x13] = 0xCC;
        hcmd[0x14] = 0x02;
        let mut hdr = self.hdr;
        self.usb_hid_ioctl(&mut hcmd, &mut hdr, 0, true);
        self.hdr = hdr;

        // read custled (4096B 0x57 with offset=0x800)
        let mut ccmd = HID_GET_PACKET;
        ccmd[0x13] = 0x92;
        ccmd[0x17..0x1B].copy_from_slice(&0xAC00_4000u32.to_le_bytes());
        let mut cbuf = vec![0u8; 4096];
        if self.usb_hid_ioctl(&mut ccmd, &mut cbuf, 0x800, true) {
            self.custled.copy_from_slice(&cbuf[70..134]);
        }

        // FW mode for each group
        for grp in 0..NUM_ARGB_GRP {
            let mut acmd = HID_SET_PACKET;
            acmd[0x13] = 0x4C;
            acmd[0x14] = 0x01;
            acmd[0x15] = 0x00;
            acmd[0x16] = grp as u8;
            let mut v = [0u8];
            self.usb_hid_ioctl(&mut acmd, &mut v, 0, false);
        }

        self.state.description = "Realtek USB ARGB Controller".to_string();
        self.state.version = self.get_fw_ver();

        let bright = u16::from_le_bytes([self.hdr[42], self.hdr[43]]) >> 8;
        self.state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 255,
                brightness: bright as u32,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 255,
                brightness: bright as u32,
                ..Default::default()
            },
            Mode {
                name: "Blink".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 255,
                brightness: bright as u32,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                colors_min: 1,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 0,
                brightness_max: 255,
                brightness: bright as u32,
                ..Default::default()
            },
            Mode {
                name: "Spectrum".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 255,
                brightness: bright as u32,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Scroll".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_SPEED,
                speed_min: 1,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                brightness_min: 0,
                brightness_max: 255,
                brightness: bright as u32,
                ..Default::default()
            },
        ];

        for grp in 0..NUM_ARGB_GRP {
            let enabled = (self.custled[5] & (1 << grp)) != 0;
            if !enabled {
                continue;
            }
            let count = u16::from_le_bytes([self.hdr[32 + grp * 2], self.hdr[33 + grp * 2]]) as u32;
            let count = if count == 0 { 1 } else { count.min(400) };
            let start = self.state.leds.len();
            let zname = format!("ARGB Header {}", grp + 1);
            for i in 0..count {
                self.state.leds.push(Led {
                    name: format!("{zname} LED {}", i + 1),
                    value: grp as u32,
                });
            }
            self.state.zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                leds_min: 0,
                leds_max: 400,
                leds_count: count,
                start_idx: start,
                ..Default::default()
            });
        }
        self.state.setup_colors();
    }

    fn set_appctl(&mut self, grp: usize, ctl_sts: u8) {
        let mut acmd = HID_SET_PACKET;
        acmd[0x13] = 0x4C;
        acmd[0x14] = 0x01;
        acmd[0x15] = ctl_sts;
        acmd[0x16] = grp as u8;
        let mut v = [ctl_sts];
        if self.usb_hid_ioctl(&mut acmd, &mut v, 0, false) {
            self.appctl[grp] = ctl_sts;
        }
    }

    fn write_direct_group(&mut self, zone_idx: usize) {
        let Some(zone) = self.state.zones.get(zone_idx) else {
            return;
        };
        let grp = self
            .state
            .leds
            .get(zone.start_idx)
            .map(|l| l.value as usize)
            .unwrap_or(zone_idx);
        if grp >= NUM_ARGB_GRP {
            return;
        }
        if self.appctl[grp] != 1 {
            self.set_appctl(grp, 1);
        }
        let cols = zone_colors(&self.state, zone_idx);
        let color_num = cols.len() as u32;
        let mut payload = vec![0u8; cols.len() * 3];
        for (i, c) in cols.iter().enumerate() {
            payload[i * 3] = c.r();
            payload[i * 3 + 1] = c.g();
            payload[i * 3 + 2] = c.b();
        }
        let mut cmd = HID_SET_PACKET;
        cmd[0x13] = 0x4C;
        cmd[0x14] = 0x03;
        cmd[0x15] = 0x06;
        cmd[0x16] = grp as u8;
        cmd[0x17..0x1B].copy_from_slice(&color_num.to_le_bytes());
        self.usb_hid_ioctl(&mut cmd, &mut payload, 0, false);
    }
}

impl RgbController for RealtekArgbController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..self.state.zones.len() {
            self.write_direct_group(z);
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        self.write_direct_group(zone_idx);
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(z) = zone_for_led(&self.state, led_idx) {
            self.write_direct_group(z);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == 0 {
            return self.device_update_leds();
        }
        let c0 = mode.colors.first().copied().unwrap_or_default();
        let c1 = mode.colors.get(1).copied().unwrap_or_default();
        let p_color = u32::from_le_bytes([c0.r(), c0.g(), c0.b(), 0]);
        let s_color = u32::from_le_bytes([c1.r(), c1.g(), c1.b(), 0]);
        for grp in 0..NUM_ARGB_GRP {
            self.data[grp][0..2].copy_from_slice(&(mode.value as u16).to_le_bytes());
            self.data[grp][8..12].copy_from_slice(&p_color.to_le_bytes());
            self.data[grp][12..16].copy_from_slice(&s_color.to_le_bytes());
            let offset = (CTL_HDR_SIZE + CTL_DATA_SIZE * grp) as u32;
            let mut cmd = HID_SET_PACKET;
            cmd[0x13] = 0x4C;
            cmd[0x14] = 0x02;
            cmd[0x17..0x1B].copy_from_slice(&offset.to_le_bytes());
            let mut d = self.data[grp];
            self.usb_hid_ioctl(&mut cmd, &mut d, 0, false);
            if self.appctl[grp] != 0 {
                self.set_appctl(grp, 0);
            }
        }
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "RTL9209",
        HardwareHidMatch::new(
            Some(REALTEK_ARGB_VID),
            Some(REALTEK_ARGB_PID),
            None,
            Some(0xFF00),
            Some(0x0001),
        ),
        |dev, info| RealtekArgbController::open(dev, info).map(|c| Box::new(c) as Box<dyn RgbController>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn realtek_argb_ioctl_handshake_and_direct_write() {
        let mock = MockHidTransport::new();
        // 1: get_support_openrgb (get_feature + end_pkt)
        mock.push_feature_response(vec![1; 64]);
        mock.push_feature_response(vec![0; 13]);
        // 2: unlock (end_pkt)
        mock.push_feature_response(vec![0; 13]);
        // 3: get_hdr (hdr + end_pkt)
        let mut hdr = vec![0u8; 512];
        hdr[32] = 4; // 4 LEDs on group 0
        mock.push_feature_response(hdr);
        mock.push_feature_response(vec![0; 13]);
        // 4: custled (4096B data with offset=0x800 + end_pkt)
        let mut cust = vec![0u8; 4096];
        cust[0x800 + 75] = 0x01; // group 0 enabled
        mock.push_feature_response(cust);
        mock.push_feature_response(vec![0; 13]);
        // 5..9: 5 x set_appctl end_pkt
        for _ in 0..5 {
            mock.push_feature_response(vec![0; 13]);
        }
        // 10: get_fw_ver
        mock.push_feature_response(vec![1, 2, 3, 4, 0, 0, 0, 0]);
        mock.push_feature_response(vec![0; 13]);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: REALTEK_ARGB_VID,
            product_id: REALTEK_ARGB_PID,
            serial_number: String::new(),
            manufacturer: "Realtek".to_string(),
            product_string: "RTL9209".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 0x0001,
        };
        let mut ctrl = RealtekArgbController::open(Box::new(mock.clone()), &info).unwrap();
        assert_eq!(ctrl.state().version, "1.2.3.4");
        assert_eq!(ctrl.state().zones.len(), 1);
        assert_eq!(ctrl.state().leds.len(), 4);

        mock.clear();
        // set_appctl(0, 1) end_pkt + set_direct end_pkt
        mock.push_feature_response(vec![0; 13]);
        mock.push_feature_response(vec![0; 13]);
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_zone_leds(0).unwrap();
        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 4);
        // set_appctl(grp=0, 1)
        assert_eq!(&reps[0][0x13..=0x16], &[0x4C, 0x01, 0x01, 0x00]);
        // set_direct: 0x4C, 0x03, 0x06, grp=0, color_num=4 LE
        assert_eq!(&reps[2][0..4], b"VSBC");
        assert_eq!(&reps[2][0x13..=0x1A], &[0x4C, 0x03, 0x06, 0x00, 4, 0, 0, 0]);
        assert_eq!(reps[3][0], 0x59);
    }
}
