use anyhow::Result;
use std::sync::{Arc, Mutex};
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode, ModeFlags,
    ResourceManager, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, zone_colors, HardwareHidMatch, KeepaliveLoop};

const DRGB_V2_VID: u16 = 0x2023;
const DRGB_V3_VID: u16 = 0x2023;
const DRGB_V4_VID: u16 = 0x2486;
const YICO_VID: u16 = 0x1368;

const DRGB_V4_ONE_PACKAGE_SIZE: usize = 316;
const DRGB_V4_PACKAGE_SIZE: usize = 340;
const DRGB_V3_PACKAGE_SIZE: usize = 21;
const DRGB_V2_PACKAGE_SIZE: usize = 20;

#[derive(Clone, Copy)]
struct DrgbDeviceEntry {
    name: &'static str,
    vid: u16,
    pid: u16,
    channels: u8,
    leds_per_channel: u16,
    version: u16,
}

const DRGB_DEVICES: &[DrgbDeviceEntry] = &[
    DrgbDeviceEntry { name: "DeepRGB LED V4", vid: DRGB_V4_VID, pid: 0x3608, channels: 8, leds_per_channel: 512, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB ULTRA V4F", vid: DRGB_V4_VID, pid: 0x3616, channels: 16, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB CORE V4F", vid: DRGB_V4_VID, pid: 0x3628, channels: 32, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB SIG V4F", vid: DRGB_V4_VID, pid: 0x3636, channels: 36, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "Airgoo AG-DRGB04", vid: DRGB_V4_VID, pid: 0x3204, channels: 4, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "Airgoo AG-DRGB16", vid: DRGB_V4_VID, pid: 0x3216, channels: 16, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "Airgoo AG-DRGB08", vid: DRGB_V4_VID, pid: 0x3F08, channels: 8, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "Airgoo AG-F8-DRGB08", vid: DRGB_V4_VID, pid: 0x3F16, channels: 8, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "Airgoo AG-F12-DRGB16", vid: DRGB_V4_VID, pid: 0x3F28, channels: 16, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB L8 V5", vid: DRGB_V4_VID, pid: 0x3208, channels: 8, leds_per_channel: 512, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB U16 V5", vid: DRGB_V4_VID, pid: 0x3215, channels: 16, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB U16 V5F", vid: DRGB_V4_VID, pid: 0x3217, channels: 16, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB C16 V5", vid: DRGB_V4_VID, pid: 0x3228, channels: 32, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB C16 V5F", vid: DRGB_V4_VID, pid: 0x3229, channels: 32, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB S16 V5F", vid: DRGB_V4_VID, pid: 0x3232, channels: 32, leds_per_channel: 256, version: 4 },
    DrgbDeviceEntry { name: "DeepRGB LED", vid: DRGB_V3_VID, pid: 0x1209, channels: 8, leds_per_channel: 256, version: 3 },
    DrgbDeviceEntry { name: "DeepRGB Ultra V3", vid: DRGB_V3_VID, pid: 0x1221, channels: 16, leds_per_channel: 256, version: 3 },
    DrgbDeviceEntry { name: "DeepRGB CORE V3", vid: DRGB_V3_VID, pid: 0x1226, channels: 30, leds_per_channel: 256, version: 3 },
    DrgbDeviceEntry { name: "DeepRGB E8 F", vid: DRGB_V3_VID, pid: 0x1408, channels: 8, leds_per_channel: 132, version: 1 },
    DrgbDeviceEntry { name: "DeepRGB E8", vid: DRGB_V3_VID, pid: 0x1407, channels: 8, leds_per_channel: 132, version: 1 },
    DrgbDeviceEntry { name: "DeepRGB E16", vid: DRGB_V3_VID, pid: 0x1416, channels: 16, leds_per_channel: 132, version: 1 },
    DrgbDeviceEntry { name: "NEEDMAX 10 ELITE", vid: DRGB_V3_VID, pid: 0x1410, channels: 10, leds_per_channel: 132, version: 1 },
    DrgbDeviceEntry { name: "JPU ELITE", vid: DRGB_V3_VID, pid: 0x1412, channels: 12, leds_per_channel: 60, version: 1 },
    DrgbDeviceEntry { name: "DeepRGB LED Controller", vid: DRGB_V2_VID, pid: 0x1208, channels: 8, leds_per_channel: 256, version: 2 },
    DrgbDeviceEntry { name: "DeepRGB ULTRA", vid: DRGB_V2_VID, pid: 0x1220, channels: 16, leds_per_channel: 256, version: 2 },
    DrgbDeviceEntry { name: "DeepRGB SIG AB", vid: DRGB_V2_VID, pid: 0x1210, channels: 16, leds_per_channel: 256, version: 2 },
    DrgbDeviceEntry { name: "DeepRGB SIG CD", vid: DRGB_V2_VID, pid: 0x1211, channels: 6, leds_per_channel: 256, version: 2 },
    DrgbDeviceEntry { name: "DeepRGB Strimer Controller", vid: DRGB_V2_VID, pid: 0x1215, channels: 6, leds_per_channel: 256, version: 2 },
    DrgbDeviceEntry { name: "YICO 8 ELITE", vid: YICO_VID, pid: 0x6077, channels: 8, leds_per_channel: 256, version: 3 },
    DrgbDeviceEntry { name: "YICO 08 ELITE", vid: YICO_VID, pid: 0x6078, channels: 8, leds_per_channel: 256, version: 3 },
    DrgbDeviceEntry { name: "YICO 08 ELITE", vid: YICO_VID, pid: 0x6079, channels: 8, leds_per_channel: 132, version: 3 },
    DrgbDeviceEntry { name: "YICO 14 LCD", vid: DRGB_V3_VID, pid: 0x1614, channels: 14, leds_per_channel: 132, version: 1 },
    DrgbDeviceEntry { name: "YICO 16 ELITE", vid: DRGB_V4_VID, pid: 0x1616, channels: 16, leds_per_channel: 256, version: 4 },
];

pub struct DrgbController {
    dev: Arc<Mutex<Box<dyn HidTransport>>>,
    entry: DrgbDeviceEntry,
    state: ControllerState,
    _keepalive: KeepaliveLoop,
}

impl DrgbController {
    pub fn open_with_keepalive(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        entry_idx: usize,
        spawn_keepalive: bool,
    ) -> Self {
        let entry = DRGB_DEVICES[entry_idx];
        let mut state = new_state(
            entry.name.to_string(),
            "DRGB".to_string(),
            DeviceType::LedStrip,
        );
        state.description = "DRGB Controller Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        for ch in 0..entry.channels {
            state.zones.push(Zone {
                name: Self::channel_name(entry.channels, ch),
                zone_type: ZoneType::Linear,
                leds_min: 0,
                leds_max: entry.leds_per_channel as u32,
                leds_count: 0,
                flags: 0,
                start_idx: 0,
                ..Default::default()
            });
        }
        state.setup_colors();

        let dev = Arc::new(Mutex::new(dev));
        let keepalive = if spawn_keepalive {
            let dev_clone = dev.clone();
            KeepaliveLoop::spawn(300, move || {
                let mut pkt = [0u8; 65];
                pkt[1] = 0x65;
                if let Ok(guard) = dev_clone.lock() {
                    let _ = guard.write(&pkt);
                }
            })
        } else {
            KeepaliveLoop::disabled()
        };

        Self {
            dev,
            entry,
            state,
            _keepalive: keepalive,
        }
    }

    fn channel_name(total: u8, ch: u8) -> String {
        if total == 6 {
            if ch == 0 {
                format!("Strimer ATX{}", ch + 1)
            } else if ch < 3 {
                format!("Channel C{}", ch)
            } else if ch == 3 {
                format!("Strimer GPU{}", ch - 2)
            } else {
                format!("Channel D{}", ch - 3)
            }
        } else if total == 10 || total == 12 {
            format!("Channel {}", ch + 1)
        } else if total == 14 {
            if ch < 4 {
                format!("LCD {}", ch + 1)
            } else if ch < 6 {
                format!("LED {}", ch + 1)
            } else {
                format!("ARGB {}", ch - 5)
            }
        } else if ch < 8 {
            format!("Channel A{}", ch + 1)
        } else if ch < 16 {
            format!("Channel B{}", ch - 7)
        } else if total == 30 {
            if ch < 24 {
                format!("Channel C{}", ch - 15)
            } else {
                format!("Channel D{}", ch - 23)
            }
        } else if ch < 22 {
            format!("Channel C{}", ch - 15)
        } else if ch < 28 {
            format!("Channel D{}", ch - 21)
        } else {
            format!("Channel E{}", ch - 27)
        }
    }

    fn rebuild_leds(&mut self) {
        self.state.leds.clear();
        for z_idx in 0..self.state.zones.len() {
            let start = self.state.leds.len();
            let count = self.state.zones[z_idx].leds_count;
            let zname = self.state.zones[z_idx].name.clone();
            self.state.zones[z_idx].start_idx = start;
            for i in 0..count {
                self.state.leds.push(Led {
                    name: format!("{zname}, LED {}", i + 1),
                    value: z_idx as u32,
                });
            }
        }
        self.state.setup_colors();
    }

    fn send_v4(&self) {
        let mut rgb_data = vec![0u8; 8192 * 3 + 72];
        let mut led_index = 0usize;
        for (z_idx, zone) in self.state.zones.iter().enumerate() {
            let count = (zone.leds_count as u16).min(255);
            rgb_data[z_idx * 2] = (count >> 8) as u8;
            rgb_data[z_idx * 2 + 1] = (count & 0xFF) as u8;
            for c in zone_colors(&self.state, z_idx).iter().take(count as usize) {
                if led_index >= 8192 {
                    break;
                }
                rgb_data[led_index * 3 + 72] = c.r();
                rgb_data[led_index * 3 + 73] = c.g();
                rgb_data[led_index * 3 + 74] = c.b();
                led_index += 1;
            }
        }
        let col_packets = if led_index > DRGB_V4_ONE_PACKAGE_SIZE {
            1 + ((led_index - DRGB_V4_ONE_PACKAGE_SIZE) / DRGB_V4_PACKAGE_SIZE)
                + usize::from(!(led_index - DRGB_V4_ONE_PACKAGE_SIZE).is_multiple_of(DRGB_V4_PACKAGE_SIZE))
        } else {
            1
        };

        let mut led_total = led_index;
        let mut hig = if led_total >= 256 { 1u8 } else { 0u8 };
        let mut low = if led_total >= DRGB_V4_ONE_PACKAGE_SIZE {
            60u8
        } else {
            (led_total % 256) as u8
        };
        led_total = led_total.saturating_sub(DRGB_V4_ONE_PACKAGE_SIZE);

        let guard = self.dev.lock().unwrap();
        for i in 0..col_packets {
            let mut usb_buf = [0u8; 1025];
            usb_buf[1] = (i + 100) as u8;
            usb_buf[2] = (col_packets + 99) as u8;
            usb_buf[3] = hig;
            usb_buf[4] = low;
            let src = &rgb_data[i * 1020..(i * 1020 + 1020).min(rgb_data.len())];
            usb_buf[5..5 + src.len()].copy_from_slice(src);
            let _ = guard.write(&usb_buf);
            if led_total > 0 {
                hig = if led_total >= 256 { 1 } else { 0 };
                low = if led_total >= DRGB_V4_PACKAGE_SIZE {
                    84
                } else {
                    (led_total % 256) as u8
                };
                led_total = led_total.saturating_sub(DRGB_V4_PACKAGE_SIZE);
            }
        }
    }

    fn send_fs_packet(&self, payload: &[u8], buf_packets: usize, array_code: u8) {
        let guard = self.dev.lock().unwrap();
        if array_code == 0x64 || array_code == 0x47 {
            let offset: u8 = if array_code == 0x64 { 100 } else { 92 };
            for i in 0..buf_packets {
                let mut usb_buf = [0u8; 65];
                let is_last = i == buf_packets - 1;
                usb_buf[1] = if is_last {
                    array_code + offset + i as u8
                } else {
                    array_code + i as u8
                };
                let start = i * 63;
                let end = (start + 63).min(payload.len());
                let slice = &payload[start..end];
                usb_buf[2..2 + slice.len()].copy_from_slice(slice);
                let _ = guard.write(&usb_buf);
            }
        } else {
            let mut usb_buf = [0u8; 65];
            let n = payload.len().min(64);
            usb_buf[1..1 + n].copy_from_slice(&payload[..n]);
            let _ = guard.write(&usb_buf);
        }
    }

    fn send_v1_or_v3(&self, hdr_b0: u8, array_code: u8) {
        let mut array_data = [0u8; 64];
        array_data[0] = hdr_b0;
        array_data[1] = 0xBB;
        let mut rgb_data = Vec::new();
        let mut led_index = 0usize;
        for (z_idx, zone) in self.state.zones.iter().enumerate() {
            let count = (zone.leds_count as u16).min(255);
            if z_idx * 2 + 3 < 64 {
                array_data[z_idx * 2 + 2] = (count >> 8) as u8;
                array_data[z_idx * 2 + 3] = (count & 0xFF) as u8;
            }
            for c in zone_colors(&self.state, z_idx).iter().take(count as usize) {
                if led_index >= 1800 {
                    break;
                }
                rgb_data.push(c.r());
                rgb_data.push(c.g());
                rgb_data.push(c.b());
                led_index += 1;
            }
        }
        let col_packets = led_index.div_ceil(DRGB_V3_PACKAGE_SIZE);
        self.send_fs_packet(&array_data, 1, 0);
        if col_packets > 0 {
            self.send_fs_packet(&rgb_data, col_packets, array_code);
        }
    }

    fn send_v2(&self) {
        for (z_idx, zone) in self.state.zones.iter().enumerate() {
            let count = (zone.leds_count as usize).min(256);
            let num_packets = count.div_ceil(DRGB_V2_PACKAGE_SIZE);
            let mut rgb_data = vec![0u8; num_packets * 60];
            for (i, c) in zone_colors(&self.state, z_idx).iter().take(count).enumerate() {
                rgb_data[i * 3] = c.r();
                rgb_data[i * 3 + 1] = c.g();
                rgb_data[i * 3 + 2] = c.b();
            }
            for pkt_idx in 1..=num_packets {
                let mut array_data = [0u8; 64];
                array_data[0] = pkt_idx as u8;
                array_data[1] = num_packets as u8;
                array_data[2] = z_idx as u8;
                array_data[3] = 0xBB;
                let start = (pkt_idx - 1) * 60;
                array_data[4..64].copy_from_slice(&rgb_data[start..start + 60]);
                self.send_fs_packet(&array_data, 1, 0);
            }
        }
    }
}

impl RgbController for DrgbController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        match self.entry.version {
            4 => self.send_v4(),
            3 => self.send_v1_or_v3(0x60, 0x64),
            2 => self.send_v2(),
            1 => self.send_v1_or_v3(0x46, 0x47),
            _ => {}
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if let Some(z) = self.state.zones.get_mut(zone_idx)
            && new_size >= z.leds_min
            && new_size <= z.leds_max
        {
            z.leds_count = new_size;
            self.rebuild_leds();
            return Ok(());
        }
        anyhow::bail!("invalid zone {zone_idx} or size {new_size}")
    }
}

pub fn register(rm: &ResourceManager) {
    for (idx, entry) in DRGB_DEVICES.iter().enumerate() {
        register_hid_entry(
            rm,
            entry.name,
            HardwareHidMatch::new(Some(entry.vid), Some(entry.pid), None, None, None),
            move |dev, info| {
                Some(Box::new(DrgbController::open_with_keepalive(
                    dev, info, idx, true,
                )))
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use rustedcolor_core::RgbColor;
    use std::ffi::CString;

    #[test]
    fn drgb_all_33_devices_and_v1_v2_v3_v4_packets() {
        assert_eq!(DRGB_DEVICES.len(), 33);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: DRGB_V4_VID,
            product_id: 0x3608,
            serial_number: String::new(),
            manufacturer: "DRGB".to_string(),
            product_string: "DeepRGB".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };

        // V4 test
        let m4 = MockHidTransport::new();
        let mut c4 = DrgbController::open_with_keepalive(Box::new(m4.clone()), &info, 0, false);
        assert_eq!(c4.state().zones.len(), 8);
        c4.resize_zone(0, 2).unwrap();
        c4.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        c4.device_update_leds().unwrap();
        let w4 = m4.writes();
        assert_eq!(w4.len(), 1);
        assert_eq!(w4[0].len(), 1025);
        assert_eq!(&w4[0][1..5], &[100, 100, 0, 2]);
        assert_eq!(&w4[0][5..7], &[0x00, 0x02]);
        assert_eq!(&w4[0][77..80], &[0x11, 0x22, 0x33]);

        // V3 test (idx 15 = DeepRGB LED 0x1209)
        let m3 = MockHidTransport::new();
        let mut c3 = DrgbController::open_with_keepalive(Box::new(m3.clone()), &info, 15, false);
        c3.resize_zone(0, 1).unwrap();
        c3.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        c3.device_update_leds().unwrap();
        let w3 = m3.writes();
        assert_eq!(w3.len(), 2);
        assert_eq!(&w3[0][1..5], &[0x60, 0xBB, 0x00, 0x01]);
        assert_eq!(w3[1][1], 0x64 + 100);
        assert_eq!(&w3[1][2..5], &[0xAA, 0xBB, 0xCC]);

        // V2 test (idx 23 = DeepRGB LED Controller 0x1208)
        let m2 = MockHidTransport::new();
        let mut c2 = DrgbController::open_with_keepalive(Box::new(m2.clone()), &info, 23, false);
        c2.resize_zone(0, 1).unwrap();
        c2.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
        c2.device_update_leds().unwrap();
        let w2 = m2.writes();
        assert_eq!(w2.len(), 1);
        assert_eq!(&w2[0][1..8], &[1, 1, 0, 0xBB, 1, 2, 3]);
    }

    #[test]
    fn regression_drgb_v2_256_leds_and_v4_over_8192_leds_no_panic() {
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: DRGB_V4_VID,
            product_id: 0x3636,
            serial_number: String::new(),
            manufacturer: "DRGB".to_string(),
            product_string: "DeepRGB".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };

        // V2 with 256 LEDs requires 13 packets * 60 bytes = 780 bytes (> 256 * 3 = 768)
        let m2 = MockHidTransport::new();
        let mut c2 = DrgbController::open_with_keepalive(Box::new(m2.clone()), &info, 23, false);
        c2.resize_zone(0, 256).unwrap();
        c2.state_mut().colors[255] = RgbColor::from_rgb(0xDE, 0xAD, 0xBE);
        c2.device_update_leds().unwrap();
        let w2 = m2.writes();
        assert_eq!(w2.len(), 13);
        assert_eq!(w2[12][1], 13);
        assert_eq!(w2[12][2], 13);

        // V4 with 36 zones * 255 = 9180 LEDs (> 8192) must clamp at 8192 instead of panicking
        // idx 3 = DeepRGB SIG V4F (0x3636, 36 channels)
        let m4 = MockHidTransport::new();
        let mut c4 = DrgbController::open_with_keepalive(Box::new(m4.clone()), &info, 3, false);
        let zcount = c4.state().zones.len();
        assert_eq!(zcount, 36);
        for z in 0..zcount {
            c4.resize_zone(z, 255).unwrap();
        }
        c4.device_update_leds().unwrap();
        assert!(!m4.writes().is_empty());
    }
}
