use anyhow::Result;
use std::sync::{Arc, Mutex};
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch, KeepaliveLoop};

const LG_MONITOR_VID: u16 = 0x043E;
const LG_27GN950B_PID: u16 = 0x9A8A;

const PACKET_SIZE: usize = 65;
const START_1: u8 = 0x53; // 'S'
const START_2: u8 = 0x43; // 'C'
const END_1: u8 = 0x45;   // 'E'
const END_2: u8 = 0x44;   // 'D'

const SET_POWER_STATE: u8 = 0xCF;
const SET_MODE: u8 = 0xCA;
const SET_COLOR: u8 = 0xCE;
const DIRECT_CTL: u8 = 0xC1;

const MODE_DIRECT: i32 = 0x08;
const MODE_STATIC: i32 = 0x01;
const MODE_SPECTRUM: i32 = 0x05;
const MODE_RAINBOW: i32 = 0x06;
const MODE_OFF: i32 = 0xFE;

struct LgMonitorShared {
    dev: Box<dyn HidTransport>,
    direct_mode_enabled: bool,
    last_colors: Vec<RgbColor>,
}

pub struct LgMonitorController {
    shared: Arc<Mutex<LgMonitorShared>>,
    state: ControllerState,
    _keepalive: KeepaliveLoop,
}

impl LgMonitorController {
    pub fn open_with_keepalive(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        spawn_keepalive: bool,
    ) -> Self {
        let mut state = new_state(
            "LG 27GN950-B Monitor".to_string(),
            "LG".to_string(),
            DeviceType::Monitor,
        );
        state.description = "LG Monitor Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                brightness_min: 1,
                brightness_max: 12,
                brightness: 12,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: MODE_SPECTRUM,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 1,
                brightness_max: 12,
                brightness: 12,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".to_string(),
                value: MODE_RAINBOW,
                flags: ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 1,
                brightness_max: 12,
                brightness: 12,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: MODE_OFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        for i in 0..48u32 {
            state.leds.push(Led {
                name: format!("Screen LED {}", i + 1),
                value: i,
            });
        }
        state.zones.push(Zone {
            name: "Screen".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: 48,
            leds_max: 48,
            leds_count: 48,
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        let shared = Arc::new(Mutex::new(LgMonitorShared {
            dev,
            direct_mode_enabled: false,
            last_colors: state.colors.clone(),
        }));

        {
            let guard = shared.lock().unwrap();
            Self::turn_on(&*guard.dev, true);
            Self::enable_mode(&*guard.dev, MODE_DIRECT as u8);
        }
        shared.lock().unwrap().direct_mode_enabled = true;

        let keepalive = if spawn_keepalive {
            let shared_c = shared.clone();
            KeepaliveLoop::spawn(1000, move || {
                if let Ok(guard) = shared_c.lock()
                    && guard.direct_mode_enabled
                {
                    Self::send_direct_colors(&*guard.dev, &guard.last_colors);
                }
            })
        } else {
            KeepaliveLoop::disabled()
        };

        Self {
            shared,
            state,
            _keepalive: keepalive,
        }
    }

    fn crc(data: &[u8]) -> u8 {
        data.iter().fold(0u8, |acc, &b| acc ^ b)
    }

    fn turn_on(dev: &dyn HidTransport, on: bool) {
        let mut buf = [0u8; PACKET_SIZE];
        buf[1] = START_1;
        buf[2] = START_2;
        buf[3] = SET_POWER_STATE;
        buf[4] = 0x02;
        buf[5] = 0x02;
        buf[6] = if on { 0x01 } else { 0x02 };
        buf[8] = Self::crc(&buf[1..8]);
        buf[9] = END_1;
        buf[10] = END_2;
        let _ = dev.write(&buf);
    }

    fn enable_mode(dev: &dyn HidTransport, mode_val: u8) {
        let mut buf = [0u8; PACKET_SIZE];
        buf[1] = START_1;
        buf[2] = START_2;
        buf[3] = SET_MODE;
        buf[4] = 0x02;
        buf[5] = 0x02;
        buf[6] = 0x01;
        buf[7] = mode_val;
        buf[8] = Self::crc(&buf[1..8]);
        buf[9] = END_1;
        buf[10] = END_2;
        let _ = dev.write(&buf);
    }

    fn set_brightness(dev: &dyn HidTransport, brightness: u8) {
        let mut buf = [0u8; PACKET_SIZE];
        buf[1] = START_1;
        buf[2] = START_2;
        buf[3] = SET_POWER_STATE;
        buf[4] = 0x02;
        buf[5] = 0x02;
        buf[6] = 0x0A;
        buf[7] = brightness;
        buf[8] = Self::crc(&buf[1..8]);
        buf[9] = END_1;
        buf[10] = END_2;
        let _ = dev.write(&buf);
    }

    fn set_slot_color(dev: &dyn HidTransport, slot: u8, c: RgbColor) {
        let mut buf = [0u8; PACKET_SIZE];
        buf[1] = START_1;
        buf[2] = START_2;
        buf[3] = SET_COLOR;
        buf[4] = 0x02;
        buf[5] = 0x04;
        buf[6] = slot;
        buf[7] = c.r();
        buf[8] = c.g();
        buf[9] = c.b();
        buf[10] = Self::crc(&buf[1..10]);
        buf[11] = END_1;
        buf[12] = END_2;
        let _ = dev.write(&buf);
    }

    fn send_direct_colors(dev: &dyn HidTransport, colors: &[RgbColor]) {
        let mut data = [0u8; 192];
        let mut off = 0usize;
        data[off] = START_1;
        off += 1;
        data[off] = START_2;
        off += 1;
        data[off] = DIRECT_CTL;
        off += 1;
        data[off] = 0x02;
        off += 1;
        data[off] = 0x91;
        off += 1;
        data[off] = 0x00;
        off += 1;

        for c in colors.iter().take(48) {
            data[off] = c.r();
            data[off + 1] = c.g();
            data[off + 2] = c.b();
            off += 3;
        }
        data[off] = Self::crc(&data[..off]);
        off += 1;
        data[off] = END_1;
        off += 1;
        data[off] = END_2;

        for i in 0..3 {
            let mut pkt = [0u8; PACKET_SIZE];
            pkt[1..65].copy_from_slice(&data[i * 64..(i + 1) * 64]);
            let _ = dev.write(&pkt);
        }
    }
}

impl RgbController for LgMonitorController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut guard = self.shared.lock().unwrap();
        guard.last_colors = self.state.colors.clone();
        Self::send_direct_colors(&*guard.dev, &guard.last_colors);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.device_update_leds() }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.device_update_leds() }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let mut guard = self.shared.lock().unwrap();
        match mode.value {
            MODE_DIRECT => {
                Self::turn_on(&*guard.dev, true);
                Self::enable_mode(&*guard.dev, MODE_DIRECT as u8);
                guard.direct_mode_enabled = true;
            }
            MODE_OFF => {
                Self::turn_on(&*guard.dev, false);
                guard.direct_mode_enabled = false;
            }
            MODE_STATIC => {
                Self::turn_on(&*guard.dev, true);
                Self::enable_mode(&*guard.dev, MODE_STATIC as u8);
                Self::set_brightness(&*guard.dev, mode.brightness as u8);
                let c = mode.colors.first().copied().unwrap_or_default();
                Self::set_slot_color(&*guard.dev, MODE_STATIC as u8, c);
                guard.direct_mode_enabled = false;
            }
            MODE_SPECTRUM | MODE_RAINBOW => {
                Self::turn_on(&*guard.dev, true);
                Self::enable_mode(&*guard.dev, mode.value as u8);
                Self::set_brightness(&*guard.dev, mode.brightness as u8);
                guard.direct_mode_enabled = false;
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "LG 27GN950-B Monitor",
        HardwareHidMatch::new(
            Some(LG_MONITOR_VID),
            Some(LG_27GN950B_PID),
            Some(1),
            Some(0xFF01),
            Some(0x01),
        ),
        |dev, info| {
            Some(Box::new(LgMonitorController::open_with_keepalive(
                dev, info, true,
            )))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn lg_monitor_direct_3_packets_and_crc() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: LG_MONITOR_VID,
            product_id: LG_27GN950B_PID,
            serial_number: String::new(),
            manufacturer: "LG".to_string(),
            product_string: "27GN950-B".to_string(),
            interface_number: 1,
            usage_page: 0xFF01,
            usage: 0x01,
        };
        let mut mon = LgMonitorController::open_with_keepalive(Box::new(mock.clone()), &info, false);
        assert_eq!(mon.state().leds.len(), 48);
        assert_eq!(mock.writes().len(), 2); // turn_on + enable direct
        mock.clear();

        mon.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        mon.device_update_leds().unwrap();

        let w = mock.writes();
        assert_eq!(w.len(), 3);
        assert_eq!(&w[0][1..10], &[0x53, 0x43, 0xC1, 0x02, 0x91, 0x00, 0x11, 0x22, 0x33]);
        assert_eq!(w[2][24], 0x45); // END_1 at index 150 -> pkt 2 offset 22+1 = 23? Let's check:
        // header=6, 48*3=144 -> offset=150 crc, 151=END_1, 152=END_2; in pkt2 (128..192), 151-128 = 23 -> pkt[24] == 0x45!
        assert_eq!(w[2][25], 0x44);
    }
}
