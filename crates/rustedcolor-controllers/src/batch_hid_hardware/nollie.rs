use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, sleep_ms, zone_colors, zone_for_led, HardwareHidMatch};

const NOLLIE32_VID: u16 = 0x3061;
const NOLLIE16_VID: u16 = 0x3061;
const NOLLIE8_VID: u16 = 0x16D2;
const NOLLIE1_VID: u16 = 0x16D2;
const NOLLIE28_12_VID: u16 = 0x16D2;
const NOLLIERGBOS_2_VID: u16 = 0x16D5;
const NOLLIE8_PLUS_VID: u16 = 0x3A59;

const NOLLIE32_PID: u16 = 0x4714;
const NOLLIE16_PID: u16 = 0x4716;
const NOLLIE8_PID: u16 = 0x1F01;
const NOLLIE1_PID: u16 = 0x1F11;
const NOLLIE28_12_PID: u16 = 0x1616;
const NOLLIE28_L1_PID: u16 = 0x1617;
const NOLLIE28_L2_PID: u16 = 0x1618;
const NOLLIE1_OS2_1_PID: u16 = 0x2A01;
const NOLLIE8_OS2_1_PID: u16 = 0x2A08;
const PRISM8_OS2_1_PID: u16 = 0x2C08;
const NOLLIE16_OS2_1_PID: u16 = 0x2A16;
const NOLLIE32_OS2_1_PID: u16 = 0x2A32;
const NOLLIE8_PLUS_PID: u16 = 0x92A8;

const HS_CH_LED_NUM: u16 = 256;
const FS_CH_LED_NUM: u16 = 525;

const DFLT_MAP: &[u8] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
];
const CH32_MAP: &[u8] = &[
    5, 4, 3, 2, 1, 0, 15, 14, 26, 27, 28, 29, 30, 31, 8, 9,
    19, 18, 17, 16, 7, 6, 25, 24, 23, 22, 21, 20, 13, 12, 11, 10,
];
const CH16_MAP: &[u8] = &[
    19, 18, 17, 16, 24, 25, 26, 27, 20, 21, 22, 23, 31, 30, 29, 28,
];
const N16_MAP: &[u8] = &[3, 2, 1, 0, 8, 9, 10, 11, 4, 5, 6, 7, 15, 14, 13, 12];

#[derive(Clone, Copy)]
struct NollieDeviceEntry {
    name: &'static str,
    vid: u16,
    pid: u16,
    iface: Option<i32>,
    channels: usize,
    leds_per_channel: u16,
    channel_map: &'static [u8],
}

const NOLLIE_DEVICES: &[NollieDeviceEntry] = &[
    NollieDeviceEntry { name: "Nollie 32CH", vid: NOLLIE32_VID, pid: NOLLIE32_PID, iface: None, channels: 32, leds_per_channel: HS_CH_LED_NUM, channel_map: CH32_MAP },
    NollieDeviceEntry { name: "Nollie 16CH", vid: NOLLIE16_VID, pid: NOLLIE16_PID, iface: None, channels: 16, leds_per_channel: HS_CH_LED_NUM, channel_map: CH16_MAP },
    NollieDeviceEntry { name: "Nollie 8CH", vid: NOLLIE8_VID, pid: NOLLIE8_PID, iface: None, channels: 8, leds_per_channel: 126, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 1CH", vid: NOLLIE1_VID, pid: NOLLIE1_PID, iface: None, channels: 1, leds_per_channel: 630, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 28 12", vid: NOLLIE28_12_VID, pid: NOLLIE28_12_PID, iface: None, channels: 1, leds_per_channel: 42, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 28 L1", vid: NOLLIE28_12_VID, pid: NOLLIE28_L1_PID, iface: None, channels: 8, leds_per_channel: FS_CH_LED_NUM, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 28 L2", vid: NOLLIE28_12_VID, pid: NOLLIE28_L2_PID, iface: None, channels: 8, leds_per_channel: FS_CH_LED_NUM, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 32_OS2", vid: NOLLIERGBOS_2_VID, pid: NOLLIE32_PID, iface: None, channels: 32, leds_per_channel: HS_CH_LED_NUM, channel_map: CH32_MAP },
    NollieDeviceEntry { name: "Nollie 16_OS2", vid: NOLLIERGBOS_2_VID, pid: NOLLIE16_PID, iface: None, channels: 16, leds_per_channel: HS_CH_LED_NUM, channel_map: N16_MAP },
    NollieDeviceEntry { name: "Nollie 8_OS2", vid: NOLLIERGBOS_2_VID, pid: NOLLIE8_PID, iface: None, channels: 8, leds_per_channel: 126, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 1_OS2", vid: NOLLIERGBOS_2_VID, pid: NOLLIE1_PID, iface: None, channels: 1, leds_per_channel: 630, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 32_OS2_1", vid: NOLLIERGBOS_2_VID, pid: NOLLIE32_OS2_1_PID, iface: Some(0), channels: 32, leds_per_channel: HS_CH_LED_NUM, channel_map: CH32_MAP },
    NollieDeviceEntry { name: "Nollie 16_OS2_1", vid: NOLLIERGBOS_2_VID, pid: NOLLIE16_OS2_1_PID, iface: Some(0), channels: 16, leds_per_channel: HS_CH_LED_NUM, channel_map: N16_MAP },
    NollieDeviceEntry { name: "Nollie 8_OS2_1", vid: NOLLIERGBOS_2_VID, pid: NOLLIE8_OS2_1_PID, iface: Some(2), channels: 8, leds_per_channel: 126, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Prism8 8_OS2_1", vid: NOLLIERGBOS_2_VID, pid: PRISM8_OS2_1_PID, iface: Some(2), channels: 8, leds_per_channel: 126, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 1_OS2_1", vid: NOLLIERGBOS_2_VID, pid: NOLLIE1_OS2_1_PID, iface: Some(2), channels: 1, leds_per_channel: 630, channel_map: DFLT_MAP },
    NollieDeviceEntry { name: "Nollie 8 Plus", vid: NOLLIE8_PLUS_VID, pid: NOLLIE8_PLUS_PID, iface: Some(2), channels: 8, leds_per_channel: 126, channel_map: DFLT_MAP },
];

pub struct NollieController {
    dev: Box<dyn HidTransport>,
    entry: NollieDeviceEntry,
    state: ControllerState,
}

impl NollieController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, entry_idx: usize) -> Self {
        let entry = NOLLIE_DEVICES[entry_idx];
        let mut state = new_state(
            entry.name.to_string(),
            "Nollie".to_string(),
            DeviceType::LedStrip,
        );
        state.description = "Nollie Controller Device".to_string();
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
                name: Self::channel_name(ch),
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

        let ctrl = Self { dev, entry, state };
        if ctrl.is_hs() {
            ctrl.set_mos(true);
        }
        ctrl
    }

    fn channel_name(ch: usize) -> String {
        if ch > 27 {
            format!("Channel EXT {}", ch + 1 - 28)
        } else if ch > 21 {
            format!("Channel GPU {}", ch + 1 - 22)
        } else if ch > 15 {
            format!("Channel ATX {}", ch + 1 - 16)
        } else {
            format!("Channel {}", ch + 1)
        }
    }

    fn is_hs(&self) -> bool {
        matches!(
            self.entry.pid,
            NOLLIE32_PID | NOLLIE16_PID | NOLLIE32_OS2_1_PID | NOLLIE16_OS2_1_PID
        )
    }

    fn set_mos(&self, mos: bool) {
        let mut buf = [0u8; 65];
        buf[1] = 0x80;
        buf[2] = u8::from(mos);
        let _ = self.dev.write(&buf);
    }

    fn send_update(&self) {
        let mut buf = [0u8; 65];
        buf[1] = 0xFF;
        let _ = self.dev.write(&buf);
    }

    fn rebuild_leds(&mut self) {
        self.state.leds.clear();
        for z in 0..self.state.zones.len() {
            let start = self.state.leds.len();
            let count = self.state.zones[z].leds_count;
            let zname = self.state.zones[z].name.clone();
            self.state.zones[z].start_idx = start;
            for i in 0..count {
                self.state.leds.push(Led {
                    name: format!("{zname}, LED {}", i + 1),
                    value: z as u32,
                });
            }
        }
        self.state.setup_colors();
    }

    fn send_packet_hs(&self, hw_ch: u8, colors: &[RgbColor]) {
        let mut usb_buf = [0u8; 1025];
        usb_buf[1] = hw_ch;
        usb_buf[3] = (colors.len() / 256) as u8;
        usb_buf[4] = (colors.len() % 256) as u8;
        for (i, c) in colors.iter().take(340).enumerate() {
            usb_buf[5 + i * 3] = c.g();
            usb_buf[6 + i * 3] = c.r();
            usb_buf[7 + i * 3] = c.b();
        }
        if hw_ch == 15 {
            usb_buf[2] = 1;
            let _ = self.dev.write(&usb_buf);
            sleep_ms(8);
        } else if hw_ch == 31 {
            usb_buf[2] = 2;
            let _ = self.dev.write(&usb_buf);
            sleep_ms(8);
        } else {
            let _ = self.dev.write(&usb_buf);
        }
    }

    fn send_packet_fs(&self, hw_ch: u8, packet_id: u8, colors: &[RgbColor]) {
        let pid = self.entry.pid;
        let interval = match pid {
            NOLLIE28_12_PID => 2,
            NOLLIE8_PID | NOLLIE8_OS2_1_PID | PRISM8_OS2_1_PID | NOLLIE8_PLUS_PID => 6,
            NOLLIE1_PID | NOLLIE1_OS2_1_PID => 30,
            _ => 25,
        };
        let swap_grb = matches!(
            pid,
            NOLLIE8_PID
                | NOLLIE1_PID
                | NOLLIE8_OS2_1_PID
                | NOLLIE1_OS2_1_PID
                | PRISM8_OS2_1_PID
                | NOLLIE8_PLUS_PID
        );

        let mut usb_buf = [0u8; 65];
        usb_buf[1] = packet_id + hw_ch * interval;
        for (i, c) in colors.iter().take(21).enumerate() {
            if swap_grb {
                usb_buf[2 + i * 3] = c.g();
                usb_buf[3 + i * 3] = c.r();
            } else {
                usb_buf[2 + i * 3] = c.r();
                usb_buf[3 + i * 3] = c.g();
            }
            usb_buf[4 + i * 3] = c.b();
        }
        let _ = self.dev.write(&usb_buf);
    }

    fn send_channel(&self, zone_idx: usize) {
        let hw_ch = self.entry.channel_map.get(zone_idx).copied().unwrap_or(zone_idx as u8);
        let cols = zone_colors(&self.state, zone_idx);
        if self.is_hs() {
            self.send_packet_hs(hw_ch, cols);
        } else {
            for (pkt_idx, chunk) in cols.chunks(21).enumerate() {
                self.send_packet_fs(hw_ch, pkt_idx as u8, chunk);
            }
        }
    }
}

impl RgbController for NollieController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..self.state.zones.len() {
            self.send_channel(z);
        }
        if !self.is_hs() {
            self.send_update();
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        self.send_channel(zone_idx);
        if !self.is_hs() {
            self.send_update();
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(z) = zone_for_led(&self.state, led_idx) {
            self.device_update_zone_leds(z)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if let Some(z) = self.state.zones.get_mut(zone_idx)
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
    for (idx, entry) in NOLLIE_DEVICES.iter().enumerate() {
        register_hid_entry(
            rm,
            entry.name,
            HardwareHidMatch::new(Some(entry.vid), Some(entry.pid), entry.iface, None, None),
            move |dev, info| Some(Box::new(NollieController::open(dev, info, idx))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn nollie_17_devices_hs_and_fs_packets() {
        assert_eq!(NOLLIE_DEVICES.len(), 17);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: NOLLIE32_VID,
            product_id: NOLLIE32_PID,
            serial_number: String::new(),
            manufacturer: "Nollie".to_string(),
            product_string: "Nollie 32".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };

        // Nollie 32CH (HS, idx 0): zone 0 -> hw_ch 5
        let m32 = MockHidTransport::new();
        let mut c32 = NollieController::open(Box::new(m32.clone()), &info, 0);
        assert_eq!(c32.state().zones.len(), 32);
        assert_eq!(m32.writes()[0][1..3], [0x80, 0x01]);
        m32.clear();
        c32.resize_zone(0, 2).unwrap();
        c32.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        c32.device_update_zone_leds(0).unwrap();
        let w = m32.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].len(), 1025);
        assert_eq!(w[0][1], CH32_MAP[0]);
        assert_eq!(&w[0][5..8], &[0x22, 0x11, 0x33]); // GRB

        // Nollie 8CH (FS, idx 2)
        let m8 = MockHidTransport::new();
        let mut c8 = NollieController::open(Box::new(m8.clone()), &info, 2);
        assert_eq!(c8.state().zones.len(), 8);
        c8.resize_zone(1, 1).unwrap();
        c8.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        c8.device_update_zone_leds(1).unwrap();
        let w8 = m8.writes();
        assert_eq!(w8.len(), 2); // 1 LED chunk + SendUpdate 0xFF
        assert_eq!(w8[0][1], 6); // interval 6 * ch 1 + pkt 0
        assert_eq!(&w8[0][2..5], &[0xBB, 0xAA, 0xCC]); // GRB for Nollie 8
        assert_eq!(w8[1][1], 0xFF);
    }
}
