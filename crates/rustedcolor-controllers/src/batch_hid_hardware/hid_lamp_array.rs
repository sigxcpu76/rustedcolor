use anyhow::Result;
use std::collections::HashMap;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const LAMP_MULTI_UPDATE_LAMP_COUNT: usize = 8;
const LAMP_UPDATE_FLAG_UPDATE_COMPLETE: u8 = 1;

#[derive(Clone, Copy, Default)]
struct LampArrayReportIds {
    lamp_array_attributes: u8,
    lamp_attributes_request: u8,
    lamp_attributes_response: u8,
    lamp_multi_update: u8,
    _lamp_range_update: u8,
    lamp_array_control: u8,
}

#[derive(Clone, Copy, Default)]
struct LampAttributes {
    lamp_key: u8,
}

pub struct HidLampArrayController {
    dev: Box<dyn HidTransport>,
    ids: LampArrayReportIds,
    lamps: Vec<LampAttributes>,
    autonomous: bool,
    state: ControllerState,
}

impl HidLampArrayController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Option<Self> {
        let desc = read_sysfs_report_descriptor(&info.path_str)?;
        Self::from_descriptor(dev, info, &desc)
    }

    pub fn from_descriptor(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        descriptor: &[u8],
    ) -> Option<Self> {
        let ids = parse_lamparray_descriptor(descriptor)?;

        // Get LampArrayAttributesReport (1 + 22 bytes)
        let mut attr_buf = [0u8; 23];
        attr_buf[0] = ids.lamp_array_attributes;
        let _ = dev.get_feature_report(&mut attr_buf);
        let lamp_count = u16::from_le_bytes([attr_buf[1], attr_buf[2]]) as usize;
        let kind = u32::from_le_bytes([attr_buf[15], attr_buf[16], attr_buf[17], attr_buf[18]]);

        if lamp_count == 0 {
            return None;
        }

        // Request LampAttributes starting at LampId 0
        let req = [ids.lamp_attributes_request, 0, 0];
        let _ = dev.send_feature_report(&req);

        let mut lamps = Vec::with_capacity(lamp_count);
        for _ in 0..lamp_count {
            let mut resp = [0u8; 29];
            resp[0] = ids.lamp_attributes_response;
            let _ = dev.get_feature_report(&mut resp);
            lamps.push(LampAttributes {
                lamp_key: resp[28],
            });
        }

        let dev_type = match kind {
            0x01 => DeviceType::Keyboard,
            0x02 => DeviceType::Mouse,
            0x03 => DeviceType::Gamepad,
            0x04..=0x0A => DeviceType::Accessory,
            0x0B => DeviceType::Headset,
            0x0C => DeviceType::Microphone,
            0x0D => DeviceType::Speaker,
            _ => DeviceType::Unknown,
        };

        let name = if info.product_string.is_empty() {
            "HID LampArray Device".to_string()
        } else {
            info.product_string.clone()
        };

        let mut state = new_state(name, info.manufacturer.clone(), dev_type);
        state.description = "HID LampArray Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Autonomous".to_string(),
                value: 1,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        for (idx, lamp) in lamps.iter().enumerate() {
            let l_name = if lamp.lamp_key != 0 {
                format!("HID Key 0x{:02X}", lamp.lamp_key)
            } else {
                format!("Lamp {idx}")
            };
            state.leds.push(Led {
                name: l_name,
                value: idx as u32,
            });
        }
        state.zones.push(Zone {
            name: "LampArray".to_string(),
            zone_type: ZoneType::Linear,
            leds_min: lamps.len() as u32,
            leds_max: lamps.len() as u32,
            leds_count: lamps.len() as u32,
            start_idx: 0,
            ..Default::default()
        });
        state.setup_colors();

        Some(Self {
            dev,
            ids,
            lamps,
            autonomous: true,
            state,
        })
    }

    fn is_direct_mode(&self) -> bool {
        self.state
            .modes
            .get(self.state.active_mode)
            .is_none_or(|m| m.value == 0)
    }

    fn ensure_direct_mode(&mut self) {
        if self.is_direct_mode() && self.autonomous {
            self.set_autonomous(false);
            self.autonomous = false;
        }
    }

    fn set_autonomous(&self, autonomous: bool) {
        let buf = [self.ids.lamp_array_control, u8::from(autonomous)];
        let _ = self.dev.send_feature_report(&buf);
    }

    fn send_all_lamps(&self) {
        let total = self.lamps.len();
        let mut offset = 0usize;
        while offset < total {
            let count = (total - offset).min(LAMP_MULTI_UPDATE_LAMP_COUNT);
            let is_last = offset + count >= total;
            let mut buf = [0u8; 51];
            buf[0] = self.ids.lamp_multi_update;
            buf[1] = count as u8;
            buf[2] = if is_last {
                LAMP_UPDATE_FLAG_UPDATE_COMPLETE
            } else {
                0
            };
            for i in 0..count {
                let id = (offset + i) as u16;
                let id_off = 3 + i * 2;
                buf[id_off..id_off + 2].copy_from_slice(&id.to_le_bytes());

                let c = self.state.colors[offset + i];
                let col_off = 19 + i * 4;
                buf[col_off] = c.r();
                buf[col_off + 1] = c.g();
                buf[col_off + 2] = c.b();
                buf[col_off + 3] = 255;
            }
            let _ = self.dev.send_feature_report(&buf);
            offset += count;
        }
    }
}

impl RgbController for HidLampArrayController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> {
        self.ensure_direct_mode();
        self.send_all_lamps();
        Ok(())
    }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.ensure_direct_mode();
        self.send_all_lamps();
        Ok(())
    }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.ensure_direct_mode();
        self.send_all_lamps();
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        let autonomous = !self.is_direct_mode();
        self.set_autonomous(autonomous);
        self.autonomous = autonomous;
        if !autonomous {
            self.send_all_lamps();
        }
        Ok(())
    }
}

fn read_sysfs_report_descriptor(path: &str) -> Option<Vec<u8>> {
    let fname = std::path::Path::new(path).file_name()?.to_str()?;
    if !fname.starts_with("hidraw") {
        return None;
    }
    let sysfs = format!("/sys/class/hidraw/{fname}/device/report_descriptor");
    std::fs::read(sysfs).ok()
}

fn parse_lamparray_descriptor(desc: &[u8]) -> Option<LampArrayReportIds> {
    let mut pos = 0usize;
    let mut usage_page = 0u32;
    let mut usage = 0u32;
    let mut report_id = 0u8;
    let mut coll_usage = 0u32;
    let mut map: HashMap<u32, u8> = HashMap::new();

    while pos < desc.len() {
        let key = desc[pos];
        let (data_len, key_size) = if (key & 0xF0) == 0xF0 {
            if pos + 1 >= desc.len() {
                break;
            }
            (desc[pos + 1] as usize, 3usize)
        } else {
            let dl = match key & 0x03 {
                3 => 4,
                x => x as usize,
            };
            (dl, 1usize)
        };
        if pos + key_size + data_len > desc.len() {
            break;
        }
        let val = match data_len {
            1 => desc[pos + key_size] as u32,
            2 => u16::from_le_bytes([desc[pos + key_size], desc[pos + key_size + 1]]) as u32,
            4 => u32::from_le_bytes([
                desc[pos + key_size],
                desc[pos + key_size + 1],
                desc[pos + key_size + 2],
                desc[pos + key_size + 3],
            ]),
            _ => 0,
        };

        match key {
            0xA1 => {
                coll_usage = usage;
                if usage_page == 0x59 && report_id != 0 {
                    map.insert(coll_usage, report_id);
                }
            }
            0xC0 => {
                coll_usage = 0;
                report_id = 0;
            }
            _ => match key & 0xFC {
                0x04 => usage_page = val & 0xFF,
                0x08 => {
                    usage = val;
                    if data_len == 4 {
                        let local_up = usage >> 16;
                        usage &= 0xFFFF;
                        if local_up == 0x59 && report_id != 0 {
                            map.insert(usage, report_id);
                        }
                    }
                }
                0x84 => {
                    report_id = val as u8;
                    if usage_page == 0x59 && coll_usage != 0 {
                        map.insert(coll_usage, report_id);
                    }
                }
                _ => {}
            },
        }
        pos += key_size + data_len;
    }

    let ids = LampArrayReportIds {
        lamp_array_attributes: *map.get(&0x02)?,
        lamp_attributes_request: *map.get(&0x20)?,
        lamp_attributes_response: *map.get(&0x22)?,
        lamp_multi_update: *map.get(&0x50)?,
        _lamp_range_update: *map.get(&0x60)?,
        lamp_array_control: *map.get(&0x70)?,
    };
    Some(ids)
}

/// VID/PIDs that expose a LampArray HID collection alongside a dedicated native RGB protocol
/// (e.g. Gigabyte IT8297 `0xCC`, Razer). Probing their LampArray interface re-enables LampArray
/// firmware mode and overrides native Direct writes.
/// Note: IT5711 (`0x048D:0x5711`, e.g. X870E AORUS MASTER) requires LampArray (`0x04` multi-update)
/// because its `0xCC` interface does not override LampArray mode.
fn is_natively_handled_vid_pid(vid: u16, pid: u16) -> bool {
    (vid == 0x048D && matches!(pid, 0x5702 | 0x8295 | 0x8297 | 0x8950))
        || (vid == 0x0414 && matches!(pid, 0x0001 | 0xA100))
        || (vid == crate::razer::RAZER_VID && crate::razer::is_known_razer_pid(pid))
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "HID LampArray Device",
        HardwareHidMatch::new(None, None, None, Some(0x0059), Some(0x0001)),
        |dev, info| {
            if is_natively_handled_vid_pid(info.vendor_id, info.product_id) {
                return None;
            }
            HidLampArrayController::open(dev, info).map(|c| Box::new(c) as Box<dyn RgbController>)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use rustedcolor_core::RgbColor;
    use std::ffi::CString;

    #[test]
    fn hid_lamparray_descriptor_parse_and_multi_update() {
        // Minimal HID LampArray descriptor declaring usages 0x02, 0x20, 0x22, 0x50, 0x60, 0x70
        let desc = vec![
            0x05, 0x59, // Usage Page (Lighting & Illumination)
            0x09, 0x01, // Usage (LampArray)
            0xA1, 0x01, // Collection (Application)
            0x85, 0x01, 0x09, 0x02, 0xA1, 0x02, 0xC0, // Report ID 1 -> 0x02
            0x85, 0x02, 0x09, 0x20, 0xA1, 0x02, 0xC0, // Report ID 2 -> 0x20
            0x85, 0x03, 0x09, 0x22, 0xA1, 0x02, 0xC0, // Report ID 3 -> 0x22
            0x85, 0x04, 0x09, 0x50, 0xA1, 0x02, 0xC0, // Report ID 4 -> 0x50
            0x85, 0x05, 0x09, 0x60, 0xA1, 0x02, 0xC0, // Report ID 5 -> 0x60
            0x85, 0x06, 0x09, 0x70, 0xA1, 0x02, 0xC0, // Report ID 6 -> 0x70
            0xC0,
        ];

        let mock = MockHidTransport::new();
        let mut attr = vec![0u8; 23];
        attr[0] = 0x01;
        attr[1..3].copy_from_slice(&2u16.to_le_bytes()); // LampCount = 2
        attr[15..19].copy_from_slice(&0x07u32.to_le_bytes()); // Chassis -> Accessory
        mock.push_feature_response(attr);
        mock.push_feature_response(vec![0u8; 25]);
        mock.push_feature_response(vec![0u8; 25]);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: 0x1234,
            product_id: 0x5678,
            serial_number: String::new(),
            manufacturer: "Generic".to_string(),
            product_string: "LampArray Chassis".to_string(),
            interface_number: 0,
            usage_page: 0x0059,
            usage: 0x0001,
        };

        let mut ctrl = HidLampArrayController::from_descriptor(Box::new(mock.clone()), &info, &desc)
            .expect("should parse LampArray");
        assert_eq!(ctrl.state().device_type, DeviceType::Accessory);
        assert_eq!(ctrl.state().leds.len(), 2);

        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_leds().unwrap();

        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 2);
        assert_eq!(reps[0], vec![0x06, 0x00]); // Disable AutonomousMode on first Direct update
        assert_eq!(reps[1][0], 0x04);
        assert_eq!(reps[1][1], 2);
        assert_eq!(reps[1][2], LAMP_UPDATE_FLAG_UPDATE_COMPLETE);
        assert_eq!(&reps[1][19..23], &[0xAA, 0xBB, 0xCC, 255]);
        assert_eq!(&reps[1][23..27], &[0x11, 0x22, 0x33, 255]);

        // Subsequent updates should not re-send LampArrayControlReport
        mock.clear();
        ctrl.device_update_leds().unwrap();
        let reps2 = mock.feature_reports_sent();
        assert_eq!(reps2.len(), 1);
        assert_eq!(reps2[0][0], 0x04);
    }

    #[test]
    fn regression_hid_lamparray_reads_lamp_key_from_byte_28() {
        let desc: [u8; 49] = [
            0x05, 0x59, 0x09, 0x01, 0xA1, 0x01,
            0x85, 0x01, 0x09, 0x02, 0xA1, 0x02, 0xC0,
            0x85, 0x02, 0x09, 0x20, 0xA1, 0x02, 0xC0,
            0x85, 0x03, 0x09, 0x22, 0xA1, 0x02, 0xC0,
            0x85, 0x04, 0x09, 0x50, 0xA1, 0x02, 0xC0,
            0x85, 0x05, 0x09, 0x60, 0xA1, 0x02, 0xC0,
            0x85, 0x06, 0x09, 0x70, 0xA1, 0x02, 0xC0,
            0xC0,
        ];

        let mock = MockHidTransport::new();
        let mut attr = vec![0u8; 23];
        attr[0] = 0x01;
        attr[1..3].copy_from_slice(&1u16.to_le_bytes()); // LampCount = 1
        attr[15..19].copy_from_slice(&0x01u32.to_le_bytes()); // Keyboard
        mock.push_feature_response(attr);

        // LampAttributes report is 29 bytes (report_id + 28-byte LampAttributes struct).
        // Byte 24 is BlueLevelCount (noise); byte 28 is LampKey (HID key code 0x1E = '1').
        let mut lamp_attr = vec![0u8; 29];
        lamp_attr[0] = 0x03;
        lamp_attr[24] = 0xFF;
        lamp_attr[28] = 0x1E;
        mock.push_feature_response(lamp_attr);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: 0x1234,
            product_id: 0x5678,
            serial_number: String::new(),
            manufacturer: "Generic".to_string(),
            product_string: "LampArray KB".to_string(),
            interface_number: 0,
            usage_page: 0x0059,
            usage: 0x0001,
        };

        let ctrl = HidLampArrayController::from_descriptor(Box::new(mock), &info, &desc)
            .expect("should parse LampArray");
        assert_eq!(ctrl.lamps.len(), 1);
        assert_eq!(ctrl.lamps[0].lamp_key, 0x1E);
    }

    #[test]
    fn it5711_uses_lamparray_while_it8297_uses_native() {
        assert!(!is_natively_handled_vid_pid(0x048D, 0x5711));
        assert!(is_natively_handled_vid_pid(0x048D, 0x8297));
    }
}
