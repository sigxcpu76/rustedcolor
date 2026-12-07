use anyhow::Result;
use std::sync::{Arc, Mutex};
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone,
    ZoneType,
};

use super::common::{new_state, register_hid_entry, zone_colors, zone_for_led, HardwareHidMatch, KeepaliveLoop};

const ZALMAN_VID: u16 = 0x1C57;
const ZALMAN_Z_SYNC_PID: u16 = 0x7ED0;

const PKT_FIRMWARE: u8 = 0x02;
const PKT_DIRECT: u8 = 0x32;
const PKT_COMMIT: u8 = 0x33;
const PKT_BEGIN: u8 = 0x34;
const PKT_EFFECT_CONFIG: u8 = 0x35;
const PKT_RESET: u8 = 0x37;
const PKT_PORT_STATE: u8 = 0x38;

const PORT_HARDWARE: u8 = 0x01;
const PORT_SOFTWARE: u8 = 0x02;

const NUM_CHANNELS: usize = 8;

pub struct ZalmanZSyncController {
    dev: Arc<Mutex<Box<dyn HidTransport>>>,
    state: ControllerState,
    _keepalive: KeepaliveLoop,
}

impl ZalmanZSyncController {
    pub fn open_with_keepalive(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        spawn_keepalive: bool,
    ) -> Self {
        let fw = Self::query_fw(&*dev);

        let mut state = new_state(
            "Zalman Z Sync".to_string(),
            "Zalman".to_string(),
            DeviceType::LedStrip,
        );
        state.description = "Zalman Z Sync Device".to_string();
        state.version = fw;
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
                name: "Rainbow Wave".to_string(),
                value: 0x00,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Color Shift".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Color Pulse".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Color Wave".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Temperature".to_string(),
                value: 0x05,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                colors_min: 3,
                colors_max: 3,
                colors: vec![RgbColor::default(); 3],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Visor".to_string(),
                value: 0x06,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Marquee".to_string(),
                value: 0x07,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Blink".to_string(),
                value: 0x08,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Sequential".to_string(),
                value: 0x09,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_RANDOM_COLOR,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".to_string(),
                value: 0x0A,
                flags: ModeFlags::HAS_SPEED,
                speed_min: 2,
                speed_max: 0,
                speed: 1,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        for ch in 0..NUM_CHANNELS {
            state.zones.push(Zone {
                name: format!("Addressable RGB Header {}", ch + 1),
                zone_type: ZoneType::Linear,
                leds_min: 0,
                leds_max: 40,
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
            KeepaliveLoop::spawn(1000, move || {
                if let Ok(guard) = dc.lock() {
                    Self::send_commit(&**guard);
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

    fn query_fw(dev: &dyn HidTransport) -> String {
        let mut buf = [0u8; 65];
        buf[1] = PKT_FIRMWARE;
        let _ = dev.write(&buf);
        let mut r = [0u8; 17];
        if dev.read(&mut r).unwrap_or(0) > 3 {
            if r[3] < 112 {
                "0.7.1".to_string()
            } else {
                format!("{}.{}.{}", r[2], r[3] >> 4, r[3] & 0x0F)
            }
        } else {
            String::new()
        }
    }

    fn send_and_read(dev: &dyn HidTransport, pkt: &[u8; 65]) {
        let _ = dev.write(pkt);
        let mut r = [0u8; 17];
        let _ = dev.read(&mut r);
    }

    fn send_commit(dev: &dyn HidTransport) {
        let mut buf = [0u8; 65];
        buf[1] = PKT_COMMIT;
        buf[2] = 0xFF;
        Self::send_and_read(dev, &buf);
    }

    fn send_port_state(dev: &dyn HidTransport, ch: u8, state: u8) {
        let mut buf = [0u8; 65];
        buf[1] = PKT_PORT_STATE;
        buf[2] = ch;
        buf[3] = state;
        Self::send_and_read(dev, &buf);
    }

    fn send_direct_plane(dev: &dyn HidTransport, ch: u8, start: u8, plane: u8, data: &[u8]) {
        let mut buf = [0u8; 65];
        buf[1] = PKT_DIRECT;
        buf[2] = ch;
        buf[3] = start;
        buf[4] = data.len() as u8;
        buf[5] = plane;
        buf[6..6 + data.len()].copy_from_slice(data);
        Self::send_and_read(dev, &buf);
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

    fn send_channel_direct(&self, zone_idx: usize) {
        let cols = zone_colors(&self.state, zone_idx);
        let guard = self.dev.lock().unwrap();
        Self::send_port_state(&**guard, zone_idx as u8, PORT_SOFTWARE);

        let mut offset = 0usize;
        for chunk in cols.chunks(50) {
            let r: Vec<u8> = chunk.iter().map(|c| c.r()).collect();
            let g: Vec<u8> = chunk.iter().map(|c| c.g()).collect();
            let b: Vec<u8> = chunk.iter().map(|c| c.b()).collect();
            Self::send_direct_plane(&**guard, zone_idx as u8, offset as u8, 0x00, &r);
            Self::send_direct_plane(&**guard, zone_idx as u8, offset as u8, 0x01, &g);
            Self::send_direct_plane(&**guard, zone_idx as u8, offset as u8, 0x02, &b);
            offset += chunk.len();
        }
        Self::send_commit(&**guard);
    }

    fn send_channel_effect(&self, zone_idx: usize, mode: &Mode) {
        let num_leds = self.state.zones[zone_idx].leds_count as u8;
        let dir = u8::from(mode.direction == ModeDirection::Right);
        let random = u8::from(mode.color_mode == ModeColorMode::Random);
        let guard = self.dev.lock().unwrap();

        let mut reset_buf = [0u8; 65];
        reset_buf[1] = PKT_RESET;
        reset_buf[2] = zone_idx as u8;
        Self::send_and_read(&**guard, &reset_buf);

        let mut begin_buf = [0u8; 65];
        begin_buf[1] = PKT_BEGIN;
        begin_buf[2] = zone_idx as u8;
        Self::send_and_read(&**guard, &begin_buf);

        Self::send_port_state(&**guard, zone_idx as u8, PORT_HARDWARE);

        let mut cfg = [0u8; 65];
        cfg[1] = PKT_EFFECT_CONFIG;
        cfg[2] = zone_idx as u8;
        cfg[3] = 0;
        cfg[4] = num_leds;
        cfg[5] = mode.value as u8;
        cfg[6] = mode.speed as u8;
        cfg[7] = dir;
        cfg[8] = random;
        for i in 0..3 {
            let c = mode.colors.get(i).copied().unwrap_or_default();
            cfg[10 + i * 3] = c.r();
            cfg[11 + i * 3] = c.g();
            cfg[12 + i * 3] = c.b();
        }
        Self::send_and_read(&**guard, &cfg);
        Self::send_commit(&**guard);
    }
}

impl RgbController for ZalmanZSyncController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..NUM_CHANNELS {
            self.device_update_zone_leds(z)?;
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if self.state.modes.get(self.state.active_mode).is_some_and(|m| m.value == 0xFFFF) {
            self.send_channel_direct(zone_idx);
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
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == 0xFFFF {
            self.device_update_leds()
        } else {
            for z in 0..NUM_CHANNELS {
                self.send_channel_effect(z, &mode);
            }
            Ok(())
        }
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
    register_hid_entry(
        rm,
        "Zalman Z Sync",
        HardwareHidMatch::new(Some(ZALMAN_VID), Some(ZALMAN_Z_SYNC_PID), None, None, None),
        |dev, info| {
            Some(Box::new(ZalmanZSyncController::open_with_keepalive(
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
    fn zalman_z_sync_fw_direct_planar_rgb_and_commit() {
        let mock = MockHidTransport::new();
        mock.push_read_response(vec![0, 0, 1, 0x72]); // version 1.7.2
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: ZALMAN_VID,
            product_id: ZALMAN_Z_SYNC_PID,
            serial_number: String::new(),
            manufacturer: "Zalman".to_string(),
            product_string: "Z Sync".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };
        let mut ctrl = ZalmanZSyncController::open_with_keepalive(Box::new(mock.clone()), &info, false);
        assert_eq!(ctrl.state().version, "1.7.2");
        assert_eq!(ctrl.state().zones.len(), 8);
        assert_eq!(ctrl.state().modes.len(), 12);

        mock.clear();
        ctrl.resize_zone(0, 2).unwrap();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x44, 0x55, 0x66);
        ctrl.device_update_zone_leds(0).unwrap();

        let w = mock.writes();
        assert_eq!(w.len(), 5); // port_state + R + G + B + commit
        assert_eq!(&w[0][1..4], &[PKT_PORT_STATE, 0, PORT_SOFTWARE]);
        assert_eq!(&w[1][1..8], &[PKT_DIRECT, 0, 0, 2, 0, 0x11, 0x44]);
        assert_eq!(&w[2][1..8], &[PKT_DIRECT, 0, 0, 2, 1, 0x22, 0x55]);
        assert_eq!(&w[3][1..8], &[PKT_DIRECT, 0, 0, 2, 2, 0x33, 0x66]);
        assert_eq!(&w[4][1..3], &[PKT_COMMIT, 0xFF]);
    }
}
