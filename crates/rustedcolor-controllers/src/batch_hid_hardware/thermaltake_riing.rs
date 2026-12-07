use anyhow::Result;
use std::sync::{Arc, Mutex};
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, zone_colors, zone_for_led, HardwareHidMatch, KeepaliveLoop};

const THERMALTAKE_VID: u16 = 0x264A;

const RIING_PIDS: &[u16] = &[
    0x1FA5, 0x1FA6, 0x1FA7, 0x1FA8, 0x1FA9, 0x1FAA, 0x1FAB, 0x1FAC,
    0x1FAD, 0x1FAE, 0x1FAF, 0x1FB0, 0x1FB1, 0x1FB2, 0x1FB3, 0x1FB4,
    0x1FB5,
];

const QUAD_PIDS: &[u16] = &[
    0x2260, 0x2261, 0x2262, 0x2263, 0x2264, 0x2265, 0x2266, 0x2267,
    0x2268, 0x2269, 0x226A, 0x226B, 0x226C, 0x226D, 0x226E, 0x226F,
    0x2270, 0x232B,
];

const TRIO_PIDS: &[u16] = &[
    0x2135, 0x2136, 0x2137, 0x2138, 0x2139, 0x213A, 0x213B, 0x213C,
    0x213D, 0x213E, 0x213F, 0x2141, 0x2142, 0x2143, 0x2144, 0x2145,
];

const NUM_CHANNELS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ThermaltakeVariant {
    Riing,
    RiingQuad,
    RiingTrio,
}

struct SharedState {
    dev: Box<dyn HidTransport>,
    quad_buffers: [[u8; 193]; NUM_CHANNELS],
}

pub struct ThermaltakeRiingController {
    variant: ThermaltakeVariant,
    shared: Arc<Mutex<SharedState>>,
    state: ControllerState,
    _keepalive: KeepaliveLoop,
}

impl ThermaltakeRiingController {
    pub fn open_with_keepalive(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        variant: ThermaltakeVariant,
        spawn_keepalive: bool,
    ) -> Self {
        let mut init_pkt = vec![0u8; if variant == ThermaltakeVariant::RiingQuad { 193 } else { 65 }];
        init_pkt[1] = 0xFE;
        init_pkt[2] = 0x33;
        let _ = dev.write(&init_pkt);
        let mut rbuf = vec![0u8; init_pkt.len()];
        let _ = dev.read_timeout(&mut rbuf, 100);

        let (name, desc, max_leds) = match variant {
            ThermaltakeVariant::Riing => ("Thermaltake Riing".to_string(), "Thermaltake Riing Device", 20u32),
            ThermaltakeVariant::RiingQuad => {
                let n = format!("{} {}", info.manufacturer, info.product_string).trim().to_string();
                (
                    if n.is_empty() { "Thermaltake Riing Quad".to_string() } else { n },
                    "Thermaltake Riing Quad Device",
                    60u32,
                )
            }
            ThermaltakeVariant::RiingTrio => ("Thermaltake Trio".to_string(), "Thermaltake Riing Trio Device", 54u32),
        };

        let mut state = new_state(name, "Thermaltake".to_string(), DeviceType::Cooler);
        state.description = desc.to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        if variant == ThermaltakeVariant::Riing {
            state.modes = vec![
                Mode { name: "Direct".to_string(), value: 0x18, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Static".to_string(), value: 0x19, flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR, colors_min: 1, colors_max: 1, colors: vec![RgbColor::default()], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
                Mode { name: "Flow".to_string(), value: 0x00, flags: ModeFlags::HAS_SPEED, speed_min: 3, speed_max: 0, speed: 2, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Spectrum".to_string(), value: 0x04, flags: ModeFlags::HAS_SPEED, speed_min: 3, speed_max: 0, speed: 2, color_mode: ModeColorMode::None, ..Default::default() },
                Mode { name: "Ripple".to_string(), value: 0x08, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, speed_min: 3, speed_max: 0, speed: 2, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Blink".to_string(), value: 0x0C, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, speed_min: 3, speed_max: 0, speed: 2, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Pulse".to_string(), value: 0x10, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, speed_min: 3, speed_max: 0, speed: 2, color_mode: ModeColorMode::PerLed, ..Default::default() },
                Mode { name: "Wave".to_string(), value: 0x14, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR, speed_min: 3, speed_max: 0, speed: 2, color_mode: ModeColorMode::PerLed, ..Default::default() },
            ];
        } else {
            state.modes = vec![Mode {
                name: "Direct".to_string(),
                value: 0x24,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }];
        }

        for z in 0..NUM_CHANNELS {
            state.zones.push(Zone {
                name: format!("Thermaltake Fan Header {}", z + 1),
                zone_type: ZoneType::Linear,
                leds_min: 0,
                leds_max: max_leds,
                leds_count: 0,
                flags: 0,
                start_idx: 0,
                ..Default::default()
            });
        }
        state.setup_colors();

        let mut quad_buffers = [[0u8; 193]; NUM_CHANNELS];
        for buf in &mut quad_buffers {
            buf[1] = 0x32;
            buf[2] = 0x52;
        }
        let shared = Arc::new(Mutex::new(SharedState { dev, quad_buffers }));

        let keepalive = if variant == ThermaltakeVariant::RiingQuad && spawn_keepalive {
            let sc = shared.clone();
            KeepaliveLoop::spawn(1000, move || {
                if let Ok(guard) = sc.lock() {
                    for ch in 0..NUM_CHANNELS {
                        let _ = guard.dev.write(&guard.quad_buffers[ch]);
                    }
                }
            })
        } else {
            KeepaliveLoop::disabled()
        };

        Self {
            variant,
            shared,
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
        if channel >= NUM_CHANNELS {
            return;
        }
        let cols = zone_colors(&self.state, channel);
        let mode = &self.state.modes[self.state.active_mode];
        let mut guard = self.shared.lock().unwrap();

        match self.variant {
            ThermaltakeVariant::Riing => {
                let mut usb_buf = [0u8; 65];
                usb_buf[1] = 0x32;
                usb_buf[2] = 0x52;
                usb_buf[3] = (channel + 1) as u8;
                usb_buf[4] = (mode.value as u8).wrapping_add((mode.speed as u8) & 0x03);
                if mode.color_mode == ModeColorMode::ModeSpecific {
                    let c = mode.colors.first().copied().unwrap_or_default();
                    usb_buf[5] = c.g();
                    usb_buf[6] = c.r();
                    usb_buf[7] = c.b();
                } else {
                    for (i, c) in cols.iter().take(20).enumerate() {
                        usb_buf[5 + i * 3] = c.g();
                        usb_buf[6 + i * 3] = c.r();
                        usb_buf[7 + i * 3] = c.b();
                    }
                }
                let _ = guard.dev.write(&usb_buf);
                let mut rbuf = [0u8; 65];
                let _ = guard.dev.read_timeout(&mut rbuf, 100);
            }
            ThermaltakeVariant::RiingQuad => {
                let pkt = {
                    let buf = &mut guard.quad_buffers[channel];
                    buf[3] = (channel + 1) as u8;
                    buf[4] = (mode.value as u8).wrapping_add((mode.speed as u8) & 0x03);
                    for (i, c) in cols.iter().take(60).enumerate() {
                        buf[5 + i * 3] = c.g();
                        buf[6 + i * 3] = c.r();
                        buf[7 + i * 3] = c.b();
                    }
                    *buf
                };
                let _ = guard.dev.write(&pkt);
            }
            ThermaltakeVariant::RiingTrio => {
                if cols.is_empty() {
                    return;
                }
                let chunks = cols.len().div_ceil(19).max(2);
                for i in 0..chunks {
                    let mut usb_buf = [0u8; 65];
                    usb_buf[1] = 0x32;
                    usb_buf[2] = 0x52;
                    usb_buf[3] = (channel + 1) as u8;
                    usb_buf[4] = 0x24;
                    usb_buf[5] = 0x03;
                    usb_buf[6] = (i + 1) as u8;
                    let start = i * 19;
                    if start < cols.len() {
                        for (j, c) in cols[start..].iter().take(19).enumerate() {
                            usb_buf[8 + j * 3] = c.g();
                            usb_buf[9 + j * 3] = c.r();
                            usb_buf[10 + j * 3] = c.b();
                        }
                    }
                    let _ = guard.dev.write(&usb_buf);
                }
            }
        }
    }
}

impl RgbController for ThermaltakeRiingController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for ch in 0..NUM_CHANNELS {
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

pub fn register(rm: &ResourceManager) {
    for &pid in RIING_PIDS {
        let name: &'static str = Box::leak(format!("Thermaltake Riing (PID 0x{pid:04X})").into_boxed_str());
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(Some(THERMALTAKE_VID), Some(pid), None, None, None),
            |dev, info| {
                Some(Box::new(ThermaltakeRiingController::open_with_keepalive(
                    dev,
                    info,
                    ThermaltakeVariant::Riing,
                    true,
                )))
            },
        );
    }
    for &pid in QUAD_PIDS {
        let name: &'static str = Box::leak(format!("Thermaltake Riing Quad (PID 0x{pid:04X})").into_boxed_str());
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(Some(THERMALTAKE_VID), Some(pid), None, None, None),
            |dev, info| {
                Some(Box::new(ThermaltakeRiingController::open_with_keepalive(
                    dev,
                    info,
                    ThermaltakeVariant::RiingQuad,
                    true,
                )))
            },
        );
    }
    for &pid in TRIO_PIDS {
        let name: &'static str = Box::leak(format!("Thermaltake Riing Trio (PID 0x{pid:04X})").into_boxed_str());
        register_hid_entry(
            rm,
            name,
            HardwareHidMatch::new(Some(THERMALTAKE_VID), Some(pid), None, None, None),
            |dev, info| {
                Some(Box::new(ThermaltakeRiingController::open_with_keepalive(
                    dev,
                    info,
                    ThermaltakeVariant::RiingTrio,
                    true,
                )))
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mk_info(pid: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: THERMALTAKE_VID,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "Thermaltake".to_string(),
            product_string: "Riing".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        }
    }

    #[test]
    fn thermaltake_51_pids_and_riing_quad_trio_packets() {
        assert_eq!(RIING_PIDS.len() + QUAD_PIDS.len() + TRIO_PIDS.len(), 51);

        let mr = MockHidTransport::new();
        let mut riing = ThermaltakeRiingController::open_with_keepalive(Box::new(mr.clone()), &mk_info(0x1FA5), ThermaltakeVariant::Riing, false);
        assert_eq!(mr.writes()[0][1..3], [0xFE, 0x33]);
        mr.clear();
        riing.resize_zone(0, 1).unwrap();
        riing.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        riing.device_update_zone_leds(0).unwrap();
        assert_eq!(&mr.writes()[0][1..8], &[0x32, 0x52, 1, 0x18, 0x22, 0x11, 0x33]);

        let mq = MockHidTransport::new();
        let mut quad = ThermaltakeRiingController::open_with_keepalive(Box::new(mq.clone()), &mk_info(0x2260), ThermaltakeVariant::RiingQuad, false);
        mq.clear();
        quad.resize_zone(2, 1).unwrap();
        quad.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        quad.device_update_zone_leds(2).unwrap();
        assert_eq!(mq.writes()[0].len(), 193);
        assert_eq!(&mq.writes()[0][1..8], &[0x32, 0x52, 3, 0x24, 0xBB, 0xAA, 0xCC]);

        let mt = MockHidTransport::new();
        let mut trio = ThermaltakeRiingController::open_with_keepalive(Box::new(mt.clone()), &mk_info(0x2135), ThermaltakeVariant::RiingTrio, false);
        mt.clear();
        trio.resize_zone(0, 2).unwrap();
        trio.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
        trio.device_update_zone_leds(0).unwrap();
        assert_eq!(mt.writes().len(), 2); // min 2 chunks
        assert_eq!(&mt.writes()[0][1..11], &[0x32, 0x52, 1, 0x24, 0x03, 1, 0x00, 2, 1, 3]);
    }
}
