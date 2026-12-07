use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const ALIENWARE_MON_VID: u16 = 0x187C;
const AW3423DWF_PID: u16 = 0x100E;
const AW3225QF_PID: u16 = 0x1013;

const LED_LOGO: u8 = 0x01;
const LED_NUMBER: u8 = 0x02;
const LED_PWR: u8 = 0x08;
const LED_ALL: u8 = 0x0B;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlienwareMonitorModel {
    Aw3423Dwf,
    Aw3225Qf,
}

pub struct AlienwareMonitorController {
    dev: Box<dyn HidTransport>,
    model: AlienwareMonitorModel,
    state: ControllerState,
}

impl AlienwareMonitorController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, model: AlienwareMonitorModel) -> Self {
        let name = match model {
            AlienwareMonitorModel::Aw3423Dwf => "Alienware AW3423DWF",
            AlienwareMonitorModel::Aw3225Qf => "Alienware AW3225QF",
        };
        let mut state = new_state(
            name.to_string(),
            "Alienware".to_string(),
            DeviceType::Monitor,
        );
        state.description = format!("{name} Monitor");
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let zone_defs = [("Logo", LED_LOGO), ("Number", LED_NUMBER), ("Power Button", LED_PWR)];
        for (i, &(zname, val)) in zone_defs.iter().enumerate() {
            state.zones.push(Zone {
                name: zname.to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: i,
                ..Default::default()
            });
            state.leds.push(Led {
                name: zname.to_string(),
                value: val as u32,
            });
        }
        state.setup_colors();

        let ctrl = Self { dev, model, state };
        if model == AlienwareMonitorModel::Aw3225Qf {
            ctrl.aw3225qf_init();
        }
        ctrl
    }

    fn aw3423dwf_login(&self) {
        let mut pkt = [0u8; 193];
        pkt[0] = 0x00;
        pkt[1] = 0x40;
        pkt[2] = 0xE1;
        pkt[3] = 0x01;
        let _ = self.dev.write(&pkt);

        let mut resp = [0u8; 193];
        let _ = self.dev.read_timeout(&mut resp, 200);
        let key = Self::generate_key(&resp[1..18]);

        pkt.fill(0);
        pkt[0] = 0x00;
        pkt[1] = 0x40;
        pkt[2] = 0xE1;
        pkt[3] = 0x02;
        pkt[65..73].copy_from_slice(&key);
        let _ = self.dev.write(&pkt);
    }

    fn generate_key(response: &[u8]) -> [u8; 8] {
        let mut syn_key = [0u8; 8];
        const OEM_KEY: [u8; 12] = [
            0xF5, 0x3F, 0xC1, 0x39, 0x44, 0x3A, 0x31, 0x79, 0x0D, 0xB1, 0x82, 0x76,
        ];
        let mut sk_idx = 0usize;
        let mut ok_idx = 0usize;
        while ok_idx < OEM_KEY.len() && sk_idx < 8 {
            let ok_sub_len = ((OEM_KEY[ok_idx] & 1) + ((OEM_KEY[ok_idx] & 0x10) >> 4)) as usize;
            for _ in 0..ok_sub_len {
                if sk_idx >= 8 || ok_idx + 1 >= OEM_KEY.len() {
                    break;
                }
                syn_key[sk_idx] = OEM_KEY[ok_idx + 1] ^ OEM_KEY[ok_idx];
                ok_idx += 1;
                sk_idx += 1;
            }
            ok_idx += 1;
        }
        if response.len() < 16 {
            return syn_key;
        }
        let v15 = u16::from(response[15]) | (u16::from(response[0]) << 8);
        let parity_odd = v15.count_ones() % 2 != 0;
        let mut out_buffer = [0u8; 8];
        if parity_odd {
            let end = response.len().min(8);
            out_buffer[..end].copy_from_slice(&response[..end]);
            let idx = (response[14] & 0x07) as usize;
            if idx + 8 < response.len() {
                out_buffer[idx] ^= response[idx + 8];
            }
        } else {
            let start = response.len().min(8);
            let end = response.len().min(start + 8);
            let len = end - start;
            out_buffer[..len].copy_from_slice(&response[start..end]);
            let idx = (response[6] & 0x07) as usize;
            if idx < response.len() {
                out_buffer[idx] ^= response[idx];
            }
        }
        for i in 0..8 {
            syn_key[i] ^= out_buffer[i];
        }
        syn_key
    }

    fn aw3423dwf_send_color(&self, led_id: u8, color: RgbColor) {
        let mut pkt = [0u8; 193];
        pkt[0] = 0x00;
        pkt[1] = 0x40;
        pkt[2] = 0xC6;
        pkt[7] = 0x0A;
        pkt[9] = 0x6E;
        pkt[11] = 0x82;
        pkt[65] = 0x51;
        pkt[66] = 0x87;
        pkt[67] = 0xD0;
        pkt[68] = 0x04;
        pkt[69] = led_id;
        pkt[70] = color.r();
        pkt[71] = color.g();
        pkt[72] = color.b();
        pkt[73] = 0x64;
        pkt[74] = match led_id {
            LED_LOGO => 0xF6,
            LED_NUMBER => 0xF5,
            LED_PWR => 0xFF,
            _ => 0xFC,
        };
        let _ = self.dev.write(&pkt);
    }

    fn aw3225qf_init(&self) {
        let mut pkt1 = [0xFFu8; 65];
        pkt1[0..5].copy_from_slice(&[0x00, 0x95, 0x00, 0x00, 0x00]);
        let _ = self.dev.write(&pkt1);

        let mut pkt2 = [0xFFu8; 65];
        pkt2[0..13].copy_from_slice(&[
            0x00, 0x92, 0x37, 0x08, 0x00, 0x51, 0x85, 0x01, 0xFE, 0x03, 0x00, 0x06, 0x40,
        ]);
        let _ = self.dev.write(&pkt2);

        let mut pkt3 = [0x00u8; 65];
        pkt3[0..4].copy_from_slice(&[0x00, 0x93, 0x37, 0x12]);
        let _ = self.dev.write(&pkt3);
    }

    fn aw3225qf_send_color(&self, led_id: u8, color: RgbColor) {
        let mut pkt = [0xFFu8; 65];
        pkt[0] = 0x00;
        pkt[1] = 0x92;
        pkt[2] = 0x37;
        pkt[3] = 0x0A;
        pkt[4] = 0x00;
        pkt[5] = 0x51;
        pkt[6] = 0x87;
        pkt[7] = 0xD0;
        pkt[8] = 0x04;
        pkt[9] = led_id;
        pkt[10] = color.r();
        pkt[11] = color.g();
        pkt[12] = color.b();
        pkt[13] = 0x64;
        let mut checksum = 110u8;
        for &b in &pkt[5..=13] {
            checksum ^= b;
        }
        pkt[14] = checksum;
        let _ = self.dev.write(&pkt);
    }

    fn update_all(&self) {
        let c0 = self.state.colors[0];
        let c1 = self.state.colors[1];
        let c2 = self.state.colors[2];
        let all_equal = c0 == c1 && c1 == c2;

        match self.model {
            AlienwareMonitorModel::Aw3423Dwf => {
                self.aw3423dwf_login();
                if all_equal {
                    self.aw3423dwf_send_color(LED_ALL, c0);
                } else {
                    self.aw3423dwf_send_color(LED_LOGO, c0);
                    self.aw3423dwf_send_color(LED_NUMBER, c1);
                    self.aw3423dwf_send_color(LED_PWR, c2);
                }
            }
            AlienwareMonitorModel::Aw3225Qf => {
                if all_equal {
                    self.aw3225qf_send_color(LED_ALL, c0);
                } else {
                    self.aw3225qf_send_color(LED_LOGO, c0);
                    self.aw3225qf_send_color(LED_NUMBER, c1);
                    self.aw3225qf_send_color(LED_PWR, c2);
                }
            }
        }
    }
}

impl RgbController for AlienwareMonitorController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.update_all();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.update_all();
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.update_all();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Alienware AW3423DWF",
        HardwareHidMatch::new(Some(ALIENWARE_MON_VID), Some(AW3423DWF_PID), None, None, None),
        |dev, info| {
            Some(Box::new(AlienwareMonitorController::open(
                dev,
                info,
                AlienwareMonitorModel::Aw3423Dwf,
            )))
        },
    );
    register_hid_entry(
        rm,
        "Alienware AW3225QF",
        HardwareHidMatch::new(Some(ALIENWARE_MON_VID), Some(AW3225QF_PID), None, None, None),
        |dev, info| {
            Some(Box::new(AlienwareMonitorController::open(
                dev,
                info,
                AlienwareMonitorModel::Aw3225Qf,
            )))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mock_info(pid: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: ALIENWARE_MON_VID,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "Alienware".to_string(),
            product_string: "Monitor".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        }
    }

    #[test]
    fn aw3423dwf_login_and_aw3225qf_checksum() {
        let mock = MockHidTransport::new();
        mock.push_read_response(vec![0xAA; 193]);
        let mut mon = AlienwareMonitorController::open(
            Box::new(mock.clone()),
            &mock_info(AW3423DWF_PID),
            AlienwareMonitorModel::Aw3423Dwf,
        );
        assert_eq!(mon.state().zones.len(), 3);
        mon.state_mut().colors = vec![RgbColor::from_rgb(1, 2, 3); 3];
        mon.device_update_leds().unwrap();
        let writes = mock.writes();
        assert_eq!(writes.len(), 3);
        assert_eq!(writes[0].len(), 193);
        assert_eq!(&writes[0][0..4], &[0x00, 0x40, 0xE1, 0x01]);
        assert_eq!(&writes[1][0..4], &[0x00, 0x40, 0xE1, 0x02]);
        assert_eq!(
            &writes[1][65..73],
            &AlienwareMonitorController::generate_key(&[0xAA; 17])
        );
        assert_eq!(
            &writes[2][65..75],
            &[0x51, 0x87, 0xD0, 0x04, LED_ALL, 1, 2, 3, 0x64, 0xFC]
        );

        let mock2 = MockHidTransport::new();
        let mut mon2 = AlienwareMonitorController::open(
            Box::new(mock2.clone()),
            &mock_info(AW3225QF_PID),
            AlienwareMonitorModel::Aw3225Qf,
        );
        let init_w = mock2.writes();
        assert_eq!(init_w.len(), 3); // init packets
        assert_eq!(init_w[1][0..13], [0x00, 0x92, 0x37, 0x08, 0x00, 0x51, 0x85, 0x01, 0xFE, 0x03, 0x00, 0x06, 0x40]);
        assert_eq!(init_w[2][0..6], [0x00, 0x93, 0x37, 0x12, 0x00, 0x00]);
        mock2.clear();
        mon2.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        mon2.device_update_leds().unwrap();
        let w2 = mock2.writes();
        assert_eq!(w2.len(), 3);
        let expected_xor = 110u8 ^ 0x51 ^ 0x87 ^ 0xD0 ^ 0x04 ^ LED_LOGO ^ 0x10 ^ 0x20 ^ 0x30 ^ 0x64;
        assert_eq!(w2[0][14], expected_xor);
    }
}
