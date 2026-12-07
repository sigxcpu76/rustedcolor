use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const LENOVO_MB_VID: u16 = 0x17EF;
const LENOVO_MB_PID: u16 = 0xC955;

const REPORT_ID: u8 = 0xCC;
const PACKET_LENGTH: usize = 64;

const CMD_SYNC: u8 = 0x42;
const CMD_APPLY: u8 = 0x2D;
const CMD_SAVE: u8 = 0x20;

const ZONES: [(&str, u8); 7] = [
    ("Logo", 0x13),
    ("Rear IO", 0x11),
    ("Audio", 0x12),
    ("Front", 0x10),
    ("Heatsink", 0x14),
    ("Header 1", 0x17),
    ("Header 2", 0x18),
];

pub struct LenovoMotherboardController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LenovoMotherboardController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let board = Self::read_dmi_board_name();
        let manual_save = matches!(board.as_str(), "3787" | "378B");
        let name = if board.is_empty() {
            "Lenovo".to_string()
        } else {
            format!("Lenovo {board}")
        };
        Self::open_with_manual_save(dev, info, name, manual_save)
    }

    pub fn open_with_manual_save(
        dev: Box<dyn HidTransport>,
        info: &HidDeviceInfo,
        name: String,
        manual_save: bool,
    ) -> Self {
        let mut state = new_state(name, "Lenovo".to_string(), DeviceType::Motherboard);
        state.description = "Lenovo Motherboard Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        let save_flag = if manual_save {
            ModeFlags::MANUAL_SAVE
        } else {
            ModeFlags::AUTOMATIC_SAVE
        };

        state.modes = vec![
            Mode {
                name: "Off".to_string(),
                value: 0x00,
                flags: save_flag,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | save_flag,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 1,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: 0x02,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | save_flag,
                color_mode: ModeColorMode::PerLed,
                speed_min: 1,
                speed_max: 4,
                speed: 2,
                brightness_min: 1,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: 0x03,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | save_flag,
                color_mode: ModeColorMode::None,
                speed_min: 1,
                speed_max: 4,
                speed: 2,
                brightness_min: 1,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | save_flag,
                color_mode: ModeColorMode::None,
                speed_min: 1,
                speed_max: 4,
                speed: 2,
                brightness_min: 1,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
        ];

        for (i, &(zname, val)) in ZONES.iter().enumerate() {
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

        Self { dev, state }
    }

    fn read_dmi_board_name() -> String {
        #[cfg(target_os = "linux")]
        {
            if let Ok(s) = std::fs::read_to_string("/sys/class/dmi/id/board_name") {
                return s.trim().to_string();
            }
        }
        String::new()
    }

    fn send_cmd(&self, cmd: u8, arg1: u8, arg2: u8) {
        let mut buf = [0u8; PACKET_LENGTH];
        buf[0] = REPORT_ID;
        buf[1] = cmd;
        buf[2] = arg1;
        buf[3] = arg2;
        let _ = self.dev.send_feature_report(&buf);
    }

    fn send_zone_mode(&self, zone_id: u8, mode: u8, brightness: u8, speed: u8, color: RgbColor) {
        let mut buf = [0u8; PACKET_LENGTH];
        buf[0] = REPORT_ID;
        buf[1] = zone_id;
        buf[2] = mode;
        buf[3] = speed;
        buf[4] = brightness;
        buf[5] = color.r();
        buf[6] = color.g();
        buf[7] = color.b();
        let _ = self.dev.send_feature_report(&buf);

        buf.fill(0);
        buf[0] = REPORT_ID;
        buf[1] = 0x28;
        buf[2] = 0x06;
        buf[33] = zone_id;
        buf[34] = mode;
        buf[35] = speed;
        buf[36] = brightness;
        buf[37] = color.r();
        buf[38] = color.g();
        buf[39] = color.b();
        let _ = self.dev.send_feature_report(&buf);
    }

    fn apply_all(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        for (i, &(_, zid)) in ZONES.iter().enumerate() {
            self.send_zone_mode(
                zid,
                mode.value as u8,
                mode.brightness as u8,
                mode.speed as u8,
                self.state.colors[i],
            );
        }
        self.send_cmd(CMD_SYNC, 0x00, 0x00);
        self.send_cmd(CMD_APPLY, 0xFF, 0xFF);
    }
}

impl RgbController for LenovoMotherboardController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply_all(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply_all(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply_all(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply_all(); Ok(()) }
    fn device_save_mode(&mut self) -> Result<()> { self.send_cmd(CMD_SAVE, 0x00, 0x00); Ok(()) }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "Lenovo",
        HardwareHidMatch::new(
            Some(LENOVO_MB_VID),
            Some(LENOVO_MB_PID),
            None,
            Some(0xFF89),
            Some(0xCC),
        ),
        |dev, info| Some(Box::new(LenovoMotherboardController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn lenovo_mb_zones_and_save_packets() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: LENOVO_MB_VID,
            product_id: LENOVO_MB_PID,
            serial_number: String::new(),
            manufacturer: "Lenovo".to_string(),
            product_string: "Lenovo MB".to_string(),
            interface_number: 0,
            usage_page: 0xFF89,
            usage: 0xCC,
        };
        let mut ctrl = LenovoMotherboardController::open_with_manual_save(
            Box::new(mock.clone()),
            &info,
            "Lenovo 3787".to_string(),
            true,
        );
        assert_eq!(ctrl.state().zones.len(), 7);
        assert!(ctrl.state().modes[1].flags.contains(ModeFlags::MANUAL_SAVE));

        ctrl.state_mut().active_mode = 1; // Static
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        ctrl.device_update_leds().unwrap();

        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 7 * 2 + 2);
        assert_eq!(&reps[0][0..8], &[0xCC, 0x13, 0x01, 0, 4, 0xAA, 0xBB, 0xCC]);
        assert_eq!(reps[1][1..3], [0x28, 0x06]);
        assert_eq!(&reps[14][0..4], &[0xCC, CMD_SYNC, 0, 0]);
        assert_eq!(&reps[15][0..4], &[0xCC, CMD_APPLY, 0xFF, 0xFF]);
    }
}
