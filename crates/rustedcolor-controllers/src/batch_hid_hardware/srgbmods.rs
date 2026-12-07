use anyhow::Result;
use std::sync::{Arc, Mutex};
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, sleep_ms, zone_colors, zone_for_led, HardwareHidMatch, KeepaliveLoop};

const SRGBMODS_VID: u16 = 0x16D0;
const SRGBMODS_PICO_PID: u16 = 0x1123;
const SRGBMODS_V1_PID: u16 = 0x1205;

// ---------------------------------------------------------------------------
// 1. SRGBmods Pico LED Controller (0x16D0:0x1123)
// ---------------------------------------------------------------------------

pub struct SrgbmodsPicoController {
    dev: Arc<Mutex<Box<dyn HidTransport>>>,
    state: ControllerState,
    _keepalive: KeepaliveLoop,
}

impl SrgbmodsPicoController {
    pub fn open_with_keepalive(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        spawn_keepalive: bool,
    ) -> Option<Self> {
        if info.product_string != "SRGBmods Pico LED Controller"
            && info.product_string != "Pico LED Controller"
        {
            return None;
        }
        Some(Self::open_unfiltered(dev, info, spawn_keepalive))
    }

    pub fn open_unfiltered(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        spawn_keepalive: bool,
    ) -> Self {
        let mut state = new_state(
            if info.product_string.is_empty() {
                "SRGBmods Pico LED Controller".to_string()
            } else {
                info.product_string.clone()
            },
            "SRGBmods".to_string(),
            DeviceType::LedStrip,
        );
        state.description = "SRGBmods Pico LED Controller Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        for ch in 0..2 {
            state.zones.push(Zone {
                name: format!("Channel {}", ch + 1),
                zone_type: ZoneType::Linear,
                leds_min: 0,
                leds_max: 512,
                leds_count: 0,
                flags: 0,
                start_idx: 0,
                ..Default::default()
            });
        }
        state.setup_colors();

        let dev = Arc::new(Mutex::new(dev));
        let keepalive = if spawn_keepalive {
            let dc = dev.clone();
            KeepaliveLoop::spawn(5000, move || {
                let buf = [0u8; 65];
                if let Ok(guard) = dc.lock() {
                    let _ = guard.write(&buf);
                }
            })
        } else {
            KeepaliveLoop::disabled()
        };

        Self {
            dev,
            state,
            _keepalive: keepalive,
        }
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

    fn send_channel(&self, channel: usize) {
        let cols = zone_colors(&self.state, channel);
        let num_packets = cols.len().div_ceil(20);
        let guard = self.dev.lock().unwrap();
        for (pkt_idx, chunk) in cols.chunks(20).enumerate() {
            let mut usb_buf = [0u8; 65];
            usb_buf[1] = (pkt_idx + 1) as u8;
            usb_buf[2] = 0; // reset=false
            usb_buf[3] = num_packets as u8;
            usb_buf[4] = (channel + 1) as u8;
            for (i, c) in chunk.iter().enumerate() {
                usb_buf[5 + i * 3] = c.r();
                usb_buf[6 + i * 3] = c.g();
                usb_buf[7 + i * 3] = c.b();
            }
            let _ = guard.write(&usb_buf);
        }
    }
}

impl RgbController for SrgbmodsPicoController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for ch in 0..self.state.zones.len() {
            self.send_channel(ch);
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> { self.send_channel(zone_idx); Ok(()) }
    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(z) = zone_for_led(&self.state, led_idx) {
            self.send_channel(z);
        }
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> { self.device_update_leds() }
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

// ---------------------------------------------------------------------------
// 2. SRGBmods LED Controller v1 (0x16D0:0x1205)
// ---------------------------------------------------------------------------

pub struct SrgbmodsLedControllerV1 {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SrgbmodsLedControllerV1 {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Option<Self> {
        if info.product_string != "LED Controller v1" {
            return None;
        }
        Some(Self::open_unfiltered(dev, info))
    }

    pub fn open_unfiltered(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "SRGBmods LED Controller v1".to_string(),
            "SRGBmods".to_string(),
            DeviceType::LedStrip,
        );
        state.description = "SRGBmods LED Controller v1".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 255,
                speed: 128,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Color Wheel".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 1,
                speed_max: 255,
                speed: 128,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        state.zones.push(Zone {
            name: "Channel 1".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: 0,
            leds_max: 800,
            leds_count: 0,
            flags: 0,
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        Self { dev, state }
    }

    fn send_configuration(&self, hw_enable: u8, mode: u8, speed: u8, bright: u8, color: RgbColor) {
        let mut usb_buf = [0u8; 65];
        usb_buf[4] = 0xBB;
        usb_buf[5] = hw_enable;
        usb_buf[8] = mode;
        usb_buf[9] = speed;
        usb_buf[10] = bright;
        usb_buf[11] = color.r();
        usb_buf[12] = color.g();
        usb_buf[13] = color.b();
        let _ = self.dev.write(&usb_buf);
        sleep_ms(200);
    }

    fn send_direct(&self) {
        let num_packets = self.state.colors.len().div_ceil(20);
        for (pkt_idx, chunk) in self.state.colors.chunks(20).enumerate() {
            let mut usb_buf = [0u8; 65];
            usb_buf[1] = (pkt_idx + 1) as u8;
            usb_buf[2] = num_packets as u8;
            usb_buf[4] = 0xAA;
            for (i, c) in chunk.iter().enumerate() {
                usb_buf[5 + i * 3] = c.r();
                usb_buf[6 + i * 3] = c.g();
                usb_buf[7 + i * 3] = c.b();
            }
            let _ = self.dev.write(&usb_buf);
        }
    }
}

impl RgbController for SrgbmodsLedControllerV1 {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> { self.send_direct(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.send_direct(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.send_direct(); Ok(()) }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return Ok(());
        };
        if mode.value == 0xFFFF {
            self.send_configuration(0, 0, 0, 0, RgbColor::default());
        } else {
            let c = mode.colors.first().copied().unwrap_or_default();
            self.send_configuration(1, mode.value as u8, mode.speed as u8, mode.brightness as u8, c);
        }
        Ok(())
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if let Some(z) = self.state.zones.get_mut(zone_idx)
            && new_size <= z.leds_max
        {
            z.leds_count = new_size;
            self.state.leds.clear();
            for i in 0..new_size {
                self.state.leds.push(Led {
                    name: format!("Channel 1, LED {}", i + 1),
                    value: 0,
                });
            }
            self.state.setup_colors();
            return Ok(());
        }
        anyhow::bail!("invalid zone {zone_idx} or size {new_size}")
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "SRGBmods Pico LED Controller",
        HardwareHidMatch::new(Some(SRGBMODS_VID), Some(SRGBMODS_PICO_PID), None, None, None),
        |dev, info| {
            SrgbmodsPicoController::open_with_keepalive(dev, info, true)
                .map(|c| Box::new(c) as Box<dyn RgbController>)
        },
    );
    register_hid_entry(
        rm,
        "SRGBmods LED Controller v1",
        HardwareHidMatch::new(Some(SRGBMODS_VID), Some(SRGBMODS_V1_PID), None, None, None),
        |dev, info| {
            SrgbmodsLedControllerV1::open(dev, info).map(|c| Box::new(c) as Box<dyn RgbController>)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mk_info(pid: u16, prod: &str) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: SRGBMODS_VID,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "SRGBmods".to_string(),
            product_string: prod.to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        }
    }

    #[test]
    fn srgbmods_pico_and_v1_packets_and_product_filter() {
        let bad = mk_info(SRGBMODS_PICO_PID, "Something Else");
        assert!(SrgbmodsPicoController::open_with_keepalive(Box::new(MockHidTransport::new()), &bad, false).is_none());

        let m_pico = MockHidTransport::new();
        let mut pico = SrgbmodsPicoController::open_with_keepalive(
            Box::new(m_pico.clone()),
            &mk_info(SRGBMODS_PICO_PID, "SRGBmods Pico LED Controller"),
            false,
        )
        .unwrap();
        pico.resize_zone(1, 2).unwrap();
        pico.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        pico.device_update_zone_leds(1).unwrap();
        let wp = m_pico.writes();
        assert_eq!(wp.len(), 1);
        assert_eq!(&wp[0][1..8], &[1, 0, 1, 2, 0x11, 0x22, 0x33]);

        let m_v1 = MockHidTransport::new();
        let mut v1 = SrgbmodsLedControllerV1::open(
            Box::new(m_v1.clone()),
            &mk_info(SRGBMODS_V1_PID, "LED Controller v1"),
        )
        .unwrap();
        v1.resize_zone(0, 1).unwrap();
        v1.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        v1.device_update_leds().unwrap();
        assert_eq!(&m_v1.writes()[0][1..8], &[1, 1, 0, 0xAA, 0xAA, 0xBB, 0xCC]);

        m_v1.clear();
        v1.resize_zone(0, 25).unwrap();
        v1.device_update_leds().unwrap();
        let w2 = m_v1.writes();
        assert_eq!(w2.len(), 2);
        assert_eq!(&w2[0][1..4], &[1, 2, 0]);
        assert_eq!(&w2[1][1..4], &[2, 2, 0]);
    }
}
