use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, sleep_ms, HardwareHidMatch};

const ROBOBLOQ_VID: u16 = 0x1A86;
const ROBOBLOQ_PID: u16 = 0xFE07;

const TUPLE_COUNT: usize = 34;

const CMD_SET_EFFECT: u8 = 0x84;
const CMD_SET_DYNAMIC_SPEED: u8 = 0x87;
const CMD_SET_SYNC_SCREEN: u8 = 0x8C;
const CMD_SET_BRIGHTNESS: u8 = 0x8E;
const CMD_READ_DEVICE_INFO: u8 = 0x82;
const CMD_SET_OPEN_URL: u8 = 0x91;

const MODE_OFF: i32 = 0x00;
const MODE_STATIC: i32 = 0x01;
const MODE_DIRECT: i32 = 0x07;
const MODE_DYNAMIC_RAINBOW: i32 = 0x22;
const MODE_DYNAMIC_BREATHING: i32 = 0x24;
const MODE_DYNAMIC_TWIST: i32 = 0x26;
const MODE_DYNAMIC_BEAT: i32 = 0x27;
const MODE_DYNAMIC_TWIRL: i32 = 0x2B;
const MODE_DYNAMIC_LEMON: i32 = 0x2C;
const MODE_DYNAMIC_ELECTRIC: i32 = 0x2D;

pub struct RobobloqLightStripController {
    dev: Box<dyn HidTransport>,
    packet_index: u8,
    led_count: u8,
    physical_size: u8,
    state: ControllerState,
}

impl RobobloqLightStripController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut ctrl = Self {
            dev,
            packet_index: 0x02,
            led_count: 0,
            physical_size: 0,
            state: new_state(
                "Robobloq Monitor Light Strip".to_string(),
                "Robobloq".to_string(),
                DeviceType::LedStrip,
            ),
        };
        ctrl.request_device_info();
        ctrl.send_packet(&[CMD_SET_OPEN_URL, 0x00], true);

        let state = &mut ctrl.state;
        state.description = format!("Robobloq Monitor Light Strip ({}\")", ctrl.physical_size);
        state.location = info.path_str.clone();

        state.modes = vec![
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 1,
                brightness_max: 255,
                brightness: 255,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                ..Default::default()
            },
            Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 255,
                brightness: 255,
                ..Default::default()
            },
        ];

        for (name, val) in [
            ("Rainbow Wave", MODE_DYNAMIC_RAINBOW),
            ("Breathing", MODE_DYNAMIC_BREATHING),
            ("Twist", MODE_DYNAMIC_TWIST),
            ("Beat", MODE_DYNAMIC_BEAT),
            ("Twirl", MODE_DYNAMIC_TWIRL),
            ("Lemon", MODE_DYNAMIC_LEMON),
            ("Electric", MODE_DYNAMIC_ELECTRIC),
        ] {
            state.modes.push(Mode {
                name: name.to_string(),
                value: val,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                brightness_min: 1,
                brightness_max: 255,
                brightness: 255,
                ..Default::default()
            });
        }

        state.modes.push(Mode {
            name: "Off".to_string(),
            value: MODE_OFF,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });

        let count = ctrl.led_count as u32;
        if count > 0 {
            state.zones.push(Zone {
                name: "Light Strip".to_string(),
                zone_type: ZoneType::Linear,
                leds_min: count,
                leds_max: count,
                leds_count: count,
                start_idx: 0,
                ..Default::default()
            });
            for i in 0..count {
                state.leds.push(Led {
                    name: format!("LED {}", i + 1),
                    value: i,
                });
            }
            state.setup_colors();
        }

        ctrl
    }

    fn write_report(&self, chunk: &[u8]) {
        let mut report = [0u8; 65];
        let n = chunk.len().min(64);
        report[1..1 + n].copy_from_slice(&chunk[..n]);
        let _ = self.dev.write(&report);
    }

    fn send_packet(&mut self, command: &[u8], _flush: bool) {
        let length = (command.len() + 5) as u8;
        let mut packet = Vec::with_capacity(64);
        packet.extend_from_slice(&[0x52, 0x42, length, self.packet_index]);
        packet.extend_from_slice(command);
        let csum: u32 = packet.iter().map(|&b| b as u32).sum();
        packet.push((csum & 0xFF) as u8);
        packet.resize(64, 0x00);
        self.write_report(&packet);
        self.packet_index = self.packet_index.wrapping_add(1);
    }

    fn send_multi_packet(&mut self, command: u8, payload: &[u8]) {
        let len = (payload.len() + 7) as u16;
        let mut data = vec![
            0x53,
            0x43,
            (len >> 8) as u8,
            (len & 0xFF) as u8,
            self.packet_index,
            command,
        ];
        data.extend_from_slice(payload);
        let sum: u32 = data.iter().map(|&b| b as u32).sum();
        data.push((sum & 0xFF) as u8);
        let rem = data.len() % 64;
        if rem > 0 {
            data.resize(data.len() + (64 - rem), 0x00);
        }
        for chunk in data.chunks(64) {
            self.write_report(chunk);
            sleep_ms(1);
        }
        self.packet_index = self.packet_index.wrapping_add(1);
    }

    fn request_device_info(&mut self) -> bool {
        let expected_id = self.packet_index;
        self.send_packet(&[CMD_READ_DEVICE_INFO], false);
        let mut buf = [0u8; 64];
        for _ in 0..3 {
            let n = self.dev.read_timeout(&mut buf, 1000).unwrap_or(0);
            if n >= 24 && buf[3] == expected_id {
                self.physical_size = buf[8];
                self.led_count = buf[11];
                let uuid = (12..20)
                    .map(|i| format!("{:02x}", buf[i]))
                    .collect::<String>();
                self.state.serial = uuid;
                self.state.version = format!("{}.{}.{}", buf[21], buf[22], buf[23]);
                return true;
            }
            if n == 0 {
                break;
            }
        }
        false
    }

    pub fn merge_ranges(colors: &[RgbColor], tuple_count: usize) -> Vec<u8> {
        #[derive(Clone, Copy)]
        struct Range {
            start: u8,
            end: u8,
            n: f64,
            sr: f64,
            sg: f64,
            sb: f64,
            term: f64,
        }
        if tuple_count == 0 || colors.is_empty() {
            return Vec::new();
        }
        let mut ranges: Vec<Range> = colors
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let sr = c.r() as f64;
                let sg = c.g() as f64;
                let sb = c.b() as f64;
                Range {
                    start: (i + 1) as u8,
                    end: (i + 1) as u8,
                    n: 1.0,
                    sr,
                    sg,
                    sb,
                    term: sr * sr + sg * sg + sb * sb,
                }
            })
            .collect();

        while ranges.len() > tuple_count {
            let mut best_delta = f64::MAX;
            let mut best_idx = 0;
            let mut best_merged_term = 0.0;
            for i in 0..ranges.len() - 1 {
                let (r1, r2) = (ranges[i], ranges[i + 1]);
                let sr = r1.sr + r2.sr;
                let sg = r1.sg + r2.sg;
                let sb = r1.sb + r2.sb;
                let n = r1.n + r2.n;
                let merged_term = (sr * sr + sg * sg + sb * sb) / n;
                let delta = (r1.term + r2.term) - merged_term;
                if delta < best_delta {
                    best_delta = delta;
                    best_idx = i;
                    best_merged_term = merged_term;
                }
            }
            let r2 = ranges.remove(best_idx + 1);
            let r1 = &mut ranges[best_idx];
            r1.end = r2.end;
            r1.n += r2.n;
            r1.sr += r2.sr;
            r1.sg += r2.sg;
            r1.sb += r2.sb;
            r1.term = best_merged_term;
        }

        let mut out = Vec::with_capacity(ranges.len() * 5);
        for r in ranges {
            out.push(r.start);
            out.push((r.sr / r.n).round() as u8);
            out.push((r.sg / r.n).round() as u8);
            out.push((r.sb / r.n).round() as u8);
            out.push(r.end);
        }
        out
    }
}

impl RgbController for RobobloqLightStripController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.state.colors.is_empty() {
            return Ok(());
        }
        let payload = Self::merge_ranges(&self.state.colors, TUPLE_COUNT);
        self.send_multi_packet(CMD_SET_SYNC_SCREEN, &payload);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(&c) = self.state.colors.get(led_idx) {
            let lid = (led_idx + 1) as u8;
            self.send_packet(&[0x86, lid, c.r(), c.g(), c.b(), lid], false);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let b = (mode.brightness as u8).max(1);
        match mode.value {
            MODE_OFF => {
                self.send_packet(&[0x86, 0x01, 0, 0, 0, self.led_count], false);
            }
            MODE_STATIC => {
                self.send_packet(&[CMD_SET_BRIGHTNESS, b], true);
                let c = mode.colors.first().copied().unwrap_or_default();
                self.send_packet(
                    &[0x86, 0x01, c.r(), c.g(), c.b(), self.led_count, self.led_count.saturating_add(1), 0, 0, 0, 0xFE],
                    false,
                );
            }
            MODE_DIRECT => {
                self.send_packet(&[CMD_SET_BRIGHTNESS, b], true);
                self.device_update_leds()?;
            }
            _ => {
                self.send_packet(&[CMD_SET_BRIGHTNESS, b], true);
                let inv_speed = 100u8.saturating_sub(mode.speed as u8);
                self.send_packet(&[CMD_SET_DYNAMIC_SPEED, inv_speed], true);
                self.send_packet(&[CMD_SET_EFFECT, 0x02, mode.value as u8], true);
            }
        }
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Robobloq Monitor Light Strip",
        HardwareHidMatch::new(
            Some(ROBOBLOQ_VID),
            Some(ROBOBLOQ_PID),
            None,
            Some(0xFF00),
            Some(0x0001),
        ),
        |dev, info| Some(Box::new(RobobloqLightStripController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn robobloq_info_and_range_merge_multipacket() {
        let mock = MockHidTransport::new();
        let mut resp = vec![0u8; 64];
        resp[3] = 0x02; // matches initial packet_index
        resp[8] = 34; // 34"
        resp[11] = 71; // 71 LEDs
        resp[21..24].copy_from_slice(&[1, 8, 2]);
        mock.push_read_response(resp);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: ROBOBLOQ_VID,
            product_id: ROBOBLOQ_PID,
            serial_number: String::new(),
            manufacturer: "Robobloq".to_string(),
            product_string: "Light Strip".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };
        let mut strip = RobobloqLightStripController::open(Box::new(mock.clone()), &info);
        assert_eq!(strip.state().version, "1.8.2");
        assert_eq!(strip.state().leds.len(), 71);

        mock.clear();
        strip.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x00);
        strip.device_update_leds().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 3); // 34*5 + 7 = 177 bytes -> 3 * 64B HID packets
        assert_eq!(&w[0][1..3], &[0x53, 0x43]);
        assert_eq!(w[0][6], CMD_SET_SYNC_SCREEN);
    }
}
