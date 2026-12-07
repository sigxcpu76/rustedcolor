use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::klm::key_names::*;
use super::klm::{
    KeyboardLayout, KeyboardLayoutManager, KeyboardLed, KeyboardMapFillType, KeyboardOpcode,
    KeyboardSize, LayoutValues,
};

use super::common::{new_state, register_hid_entry, zone_colors, HardwareHidMatch};

const HYTE_VID: u16 = 0x3402;
const HYTE_KEEB_TKL_PID: u16 = 0x0300;

fn hyte_tkl_values() -> Vec<u32> {
    vec![
        0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
        21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
        42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58,
        63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76,
        84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 97, 99,
        105, 106, 107, 111, 115, 116, 117, 118, 119, 120, 121,
    ]
}

const HYTE_EDITS: &[KeyboardLed] = &[
    KeyboardLed::new(0, 5, 4, 109, KEY_EN_SPACE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 5, 110, KEY_EN_SPACE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 7, 112, KEY_EN_SPACE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 5, 8, 113, KEY_EN_SPACE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 0, 77, KEY_EN_MEDIA_STOP, KEY_EN_UNUSED, KeyboardOpcode::InsertRow),
    KeyboardLed::new(0, 0, 1, 78, KEY_EN_MEDIA_PREVIOUS, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 2, 79, KEY_EN_MEDIA_PLAY_PAUSE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 3, 98, KEY_EN_MEDIA_NEXT, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
    KeyboardLed::new(0, 0, 4, 100, KEY_EN_MEDIA_MUTE, KEY_EN_UNUSED, KeyboardOpcode::SwapOnly),
];

pub struct HyteKeyboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HyteKeyboardController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "HYTE Keeb TKL".to_string(),
            "HYTE".to_string(),
            DeviceType::Keyboard,
        );
        state.description = "HYTE Keyboard Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![Mode {
            name: "Direct".to_string(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut vals = LayoutValues::default();
        vals.default_values = hyte_tkl_values();
        let mut klm = KeyboardLayoutManager::with_values(KeyboardLayout::Default, KeyboardSize::Tkl, vals);
        klm.change_keys(HYTE_EDITS);

        let key_count = klm.get_key_count();
        for i in 0..key_count {
            state.leds.push(Led {
                name: klm.get_key_name_at(i).to_string(),
                value: klm.get_key_value_at(i),
            });
        }
        state.zones.push(Zone {
            name: "Keyboard".to_string(),
            zone_type: ZoneType::Matrix,
            leds_min: key_count as u32,
            leds_max: key_count as u32,
            leds_count: key_count as u32,
            matrix_map: Some(klm.get_key_map(KeyboardMapFillType::Count)),
            start_idx: 0,
            ..Default::default()
        });

        let ug_start = state.leds.len();
        for i in 0..63u32 {
            state.leds.push(Led {
                name: format!("Underglow LED {i}"),
                value: i,
            });
        }
        state.zones.push(Zone {
            name: "Underglow".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: 63,
            leds_max: 63,
            leds_count: 63,
            start_idx: ug_start,
            ..Default::default()
        });

        state.setup_colors();
        Self { dev, state }
    }

    fn stream_pages(&self, cmd: u8, pages: usize, colors: &[RgbColor]) {
        let feat = [0x00, 0x04, cmd, 0, 0, 0, 0, 0, 0];
        let _ = self.dev.send_feature_report(&feat);

        let mut pkts = vec![[0u8; 65]; pages];
        let mut color_idx = 0usize;
        let mut ch_idx = 0usize;
        for pkt in &mut pkts {
            for b in 0..64 {
                let c = colors.get(color_idx).copied().unwrap_or_default();
                pkt[1 + b] = match ch_idx {
                    0 => c.r(),
                    1 => c.g(),
                    _ => {
                        color_idx += 1;
                        c.b()
                    }
                };
                ch_idx = (ch_idx + 1) % 3;
            }
        }
        for pkt in &pkts {
            let _ = self.dev.write(pkt);
        }
    }

    fn update_all(&self) {
        let mut kb_buf = vec![RgbColor::default(); 127];
        let kb_len = self.state.zones[0].leds_count as usize;
        for i in 0..kb_len {
            let val = self.state.leds[i].value as usize;
            if val < kb_buf.len() {
                kb_buf[val] = self.state.colors[i];
            }
        }
        self.stream_pages(0xF0, 6, &kb_buf);

        let ug_colors = zone_colors(&self.state, 1);
        let mut ug_buf = vec![RgbColor::default(); 64];
        for (i, &c) in ug_colors.iter().take(63).enumerate() {
            ug_buf[i] = c;
        }
        self.stream_pages(0xF1, 3, &ug_buf);
    }
}

impl RgbController for HyteKeyboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.update_all(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.update_all(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.update_all(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { Ok(()) }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "HYTE Keeb TKL",
        HardwareHidMatch::new(
            Some(HYTE_VID),
            Some(HYTE_KEEB_TKL_PID),
            None,
            Some(0xFF11),
            Some(0xF0),
        ),
        |dev, info| Some(Box::new(HyteKeyboardController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn hyte_keeb_tkl_zones_and_streaming() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: HYTE_VID,
            product_id: HYTE_KEEB_TKL_PID,
            serial_number: String::new(),
            manufacturer: "HYTE".to_string(),
            product_string: "HYTE Keeb TKL".to_string(),
            interface_number: 0,
            usage_page: 0xFF11,
            usage: 0xF0,
        };
        let mut kb = HyteKeyboardController::open(Box::new(mock.clone()), &info);
        assert_eq!(kb.state().zones.len(), 2);
        assert_eq!(kb.state().zones[1].leds_count, 63);
        kb.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        kb.device_update_leds().unwrap();

        let feats = mock.feature_reports_sent();
        assert_eq!(feats.len(), 2);
        assert_eq!(feats[0][2], 0xF0);
        assert_eq!(feats[1][2], 0xF1);
        assert_eq!(mock.writes().len(), 9);
    }
}
