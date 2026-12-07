use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, sleep_ms, HardwareHidMatch};

const ALIENWARE_VID: u16 = 0x187C;
const ALIENWARE_G_SERIES_PID_1: u16 = 0x0550;
const ALIENWARE_G_SERIES_PID_2: u16 = 0x0551;

const REPORT_SIZE: usize = 34;
const MAX_ZONES_PER_PACKET: usize = 25;

const CMD_USER_ANIM: u8 = 0x21;
const CMD_SPI_FLASH: u8 = 0x22;
const CMD_SELECT_ZONES: u8 = 0x23;
const CMD_ADD_ACTION: u8 = 0x24;
const CMD_SET_COLOR: u8 = 0x25;
const CMD_DIM: u8 = 0x26;
const CMD_REPORT: u8 = 0x20;

const SUBCMD_FW_VERSION: u8 = 0x00;
const SUBCMD_CONFIG: u8 = 0x02;

const USER_ANIM_BOOT: u16 = 0x0001;
const USER_ANIM_START_SAVE: u16 = 0x0001;
const USER_ANIM_FINISH_SAVE: u16 = 0x0002;
const USER_ANIM_START_PLAY: u16 = 0x0003;
const USER_ANIM_SET_DEFAULT: u16 = 0x0004;

const ALIENWARE_MODE_OFF: i32 = 0;
const ALIENWARE_MODE_STATIC: i32 = 1;
const ALIENWARE_MODE_PULSE: i32 = 2;
const ALIENWARE_MODE_MORPH: i32 = 3;
const ALIENWARE_MODE_SPECTRUM: i32 = 4;
const ALIENWARE_MODE_RAINBOW: i32 = 5;
const ALIENWARE_MODE_BREATHING: i32 = 6;

const ACTION_COLOR: u8 = 0x00;
const ACTION_PULSE: u8 = 0x01;
const ACTION_MORPH: u8 = 0x02;

const TEMPO_DEFAULT: u16 = 0x0FA0;
const TEMPO_MIN: u16 = 0x251C;
const TEMPO_MAX: u16 = 0x01F4;

#[derive(Clone, Copy)]
struct ZoneQuirk {
    platform_id: u16,
    zone_count: usize,
}

const ZONE_QUIRKS_TABLE: &[ZoneQuirk] = &[
    ZoneQuirk { platform_id: 0x0104, zone_count: 12 },
    ZoneQuirk { platform_id: 0x0C01, zone_count: 4 },
    ZoneQuirk { platform_id: 0x0E03, zone_count: 4 },
    ZoneQuirk { platform_id: 0x0E07, zone_count: 4 },
    ZoneQuirk { platform_id: 0x0E0A, zone_count: 4 },
    ZoneQuirk { platform_id: 0x0A01, zone_count: 16 },
];

fn zone_ids_for_platform(platform_id: u16, zone_count: usize) -> Vec<u8> {
    match platform_id {
        0x0104 => vec![0x00, 0x01, 0x02, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C],
        0x0C01 | 0x0E03 => vec![0x00, 0x01, 0x02, 0x03],
        0x0E07 | 0x0E0A => vec![0x10, 0x11, 0x12, 0x13],
        _ => (0..zone_count as u8).collect(),
    }
}

pub struct AlienwareController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
    platform_id: u16,
    zones_index: Vec<u8>,
}

impl AlienwareController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut ctrl = Self {
            dev,
            state: new_state(
                "Alienware HID".to_string(),
                "Alienware".to_string(),
                DeviceType::Laptop,
            ),
            platform_id: 0,
            zones_index: Vec::new(),
        };

        let fw_resp = ctrl.report(SUBCMD_FW_VERSION);
        let version = format!("{}.{}.{}", fw_resp[4], fw_resp[5], fw_resp[6]);

        let cfg_resp = ctrl.report(SUBCMD_CONFIG);
        ctrl.platform_id = u16::from_be_bytes([cfg_resp[4], cfg_resp[5]]);
        let mut zone_count = cfg_resp[6] as usize;
        if let Some(q) = ZONE_QUIRKS_TABLE
            .iter()
            .find(|q| q.platform_id == ctrl.platform_id)
        {
            zone_count = q.zone_count;
        }
        if zone_count == 0 {
            zone_count = 4;
        }
        ctrl.zones_index = zone_ids_for_platform(ctrl.platform_id, zone_count);

        let state = &mut ctrl.state;
        state.description = format!("Alienware Platform 0x{:04X}", ctrl.platform_id);
        state.version = version;
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Off".to_string(),
                value: ALIENWARE_MODE_OFF,
                flags: ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: ALIENWARE_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Flashing".to_string(),
                value: ALIENWARE_MODE_PULSE,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                speed_min: TEMPO_MIN as u32,
                speed_max: TEMPO_MAX as u32,
                speed: TEMPO_DEFAULT as u32,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Morph".to_string(),
                value: ALIENWARE_MODE_MORPH,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                speed_min: TEMPO_MIN as u32,
                speed_max: TEMPO_MAX as u32,
                speed: TEMPO_DEFAULT as u32,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: ALIENWARE_MODE_SPECTRUM,
                flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                speed_min: TEMPO_MIN as u32,
                speed_max: TEMPO_MAX as u32,
                speed: TEMPO_DEFAULT as u32,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: ALIENWARE_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED | ModeFlags::MANUAL_SAVE | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::None,
                speed_min: TEMPO_MIN as u32,
                speed_max: TEMPO_MAX as u32,
                speed: TEMPO_DEFAULT as u32,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: ALIENWARE_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::MANUAL_SAVE
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                speed_min: TEMPO_MIN as u32,
                speed_max: TEMPO_MAX as u32,
                speed: TEMPO_DEFAULT as u32,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                ..Default::default()
            },
        ];

        for i in 0..zone_count {
            let zname = format!("Zone {}", i + 1);
            state.zones.push(Zone {
                name: zname.clone(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: i,
                ..Default::default()
            });
            state.leds.push(Led {
                name: zname,
                value: ctrl.zones_index.get(i).copied().unwrap_or(i as u8) as u32,
            });
        }
        state.setup_colors();
        ctrl
    }

    fn send_and_read(&self, mut buf: [u8; REPORT_SIZE]) -> [u8; REPORT_SIZE] {
        buf[0] = 0x00;
        buf[1] = 0x03;
        let _ = self.dev.send_feature_report(&buf);
        let mut resp = [0u8; REPORT_SIZE];
        let _ = self.dev.get_feature_report(&mut resp);
        resp
    }

    fn report(&self, subcommand: u8) -> [u8; REPORT_SIZE] {
        let mut buf = [0u8; REPORT_SIZE];
        buf[2] = CMD_REPORT;
        buf[3] = subcommand;
        self.send_and_read(buf)
    }

    fn dim(&self, zones: &[u8], percent: u8) {
        if zones.is_empty() {
            return;
        }
        let dim_val = 100u8.saturating_sub(percent.min(100));
        for chunk in zones.chunks(MAX_ZONES_PER_PACKET) {
            let mut buf = [0u8; REPORT_SIZE];
            buf[2] = CMD_DIM;
            buf[3] = dim_val;
            buf[4] = (chunk.len() >> 8) as u8;
            buf[5] = (chunk.len() & 0xFF) as u8;
            buf[6..6 + chunk.len()].copy_from_slice(chunk);
            let _ = self.send_and_read(buf);
        }
    }

    fn user_animation(&self, subcommand: u16, animation: u16, duration: u16) {
        let mut buf = [0u8; REPORT_SIZE];
        buf[2] = CMD_USER_ANIM;
        buf[3] = (subcommand >> 8) as u8;
        buf[4] = subcommand as u8;
        buf[5] = (animation >> 8) as u8;
        buf[6] = animation as u8;
        buf[7] = (duration >> 8) as u8;
        buf[8] = duration as u8;
        let _ = self.send_and_read(buf);
    }

    fn select_zones(&self, zones: &[u8]) {
        for chunk in zones.chunks(MAX_ZONES_PER_PACKET) {
            let mut buf = [0u8; REPORT_SIZE];
            buf[2] = CMD_SELECT_ZONES;
            buf[3] = 1;
            buf[4] = (chunk.len() >> 8) as u8;
            buf[5] = (chunk.len() & 0xFF) as u8;
            buf[6..6 + chunk.len()].copy_from_slice(chunk);
            let _ = self.send_and_read(buf);
        }
    }

    fn add_actions(&self, actions: &[(u8, u16, u16, RgbColor)]) {
        for chunk in actions.chunks(3) {
            let mut buf = [0u8; REPORT_SIZE];
            buf[2] = CMD_ADD_ACTION;
            for (i, &(mode, duration, tempo, color)) in chunk.iter().enumerate() {
                let off = 3 + i * 8;
                buf[off] = mode;
                buf[off + 1] = (duration >> 8) as u8;
                buf[off + 2] = duration as u8;
                buf[off + 3] = (tempo >> 8) as u8;
                buf[off + 4] = tempo as u8;
                buf[off + 5] = color.r();
                buf[off + 6] = color.g();
                buf[off + 7] = color.b();
            }
            let _ = self.send_and_read(buf);
        }
    }

    fn set_color_direct(&self, color: RgbColor, zones: &[u8]) {
        for chunk in zones.chunks(MAX_ZONES_PER_PACKET) {
            let mut buf = [0u8; REPORT_SIZE];
            buf[2] = CMD_SET_COLOR;
            buf[3] = color.r();
            buf[4] = color.g();
            buf[5] = color.b();
            buf[6] = (chunk.len() >> 8) as u8;
            buf[7] = (chunk.len() & 0xFF) as u8;
            buf[8..8 + chunk.len()].copy_from_slice(chunk);
            let _ = self.send_and_read(buf);
        }
    }

    fn apply_current_mode(&self, save: bool) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };

        if mode.value == ALIENWARE_MODE_STATIC && !save {
            for (idx, &color) in self.state.colors.iter().enumerate() {
                if let Some(&z) = self.zones_index.get(idx) {
                    self.set_color_direct(color, &[z]);
                }
            }
            self.dim(&self.zones_index, mode.brightness as u8);
            return;
        }

        let anim_cmd = if save { USER_ANIM_START_SAVE } else { USER_ANIM_START_PLAY };
        self.user_animation(anim_cmd, USER_ANIM_BOOT, 0xFFFF);

        let tempo = mode.speed as u16;
        match mode.value {
            ALIENWARE_MODE_OFF => {
                self.select_zones(&self.zones_index);
                self.add_actions(&[(ACTION_COLOR, 1000, 1000, RgbColor::from_rgb(0, 0, 0))]);
            }
            ALIENWARE_MODE_STATIC => {
                for (idx, &color) in self.state.colors.iter().enumerate() {
                    if let Some(&z) = self.zones_index.get(idx) {
                        self.select_zones(&[z]);
                        self.add_actions(&[(ACTION_COLOR, 1000, 1000, color)]);
                    }
                }
            }
            ALIENWARE_MODE_PULSE => {
                for (idx, &color) in self.state.colors.iter().enumerate() {
                    if let Some(&z) = self.zones_index.get(idx) {
                        self.select_zones(&[z]);
                        self.add_actions(&[
                            (ACTION_PULSE, tempo, tempo, color),
                            (ACTION_PULSE, tempo, tempo, RgbColor::from_rgb(0, 0, 0)),
                        ]);
                    }
                }
            }
            ALIENWARE_MODE_MORPH => {
                for (idx, &color) in self.state.colors.iter().enumerate() {
                    if let Some(&z) = self.zones_index.get(idx) {
                        self.select_zones(&[z]);
                        self.add_actions(&[(ACTION_MORPH, tempo, tempo, color)]);
                    }
                }
            }
            ALIENWARE_MODE_SPECTRUM | ALIENWARE_MODE_RAINBOW => {
                let colors = [
                    RgbColor::from_rgb(255, 0, 0),
                    RgbColor::from_rgb(255, 255, 0),
                    RgbColor::from_rgb(0, 255, 0),
                    RgbColor::from_rgb(0, 255, 255),
                    RgbColor::from_rgb(0, 0, 255),
                    RgbColor::from_rgb(255, 0, 255),
                ];
                let actions: Vec<_> = colors
                    .iter()
                    .map(|&c| (ACTION_MORPH, tempo, tempo, c))
                    .collect();
                self.select_zones(&self.zones_index);
                self.add_actions(&actions);
            }
            ALIENWARE_MODE_BREATHING => {
                for (idx, &color) in self.state.colors.iter().enumerate() {
                    if let Some(&z) = self.zones_index.get(idx) {
                        self.select_zones(&[z]);
                        self.add_actions(&[
                            (ACTION_MORPH, tempo, tempo, color),
                            (ACTION_MORPH, tempo, tempo, RgbColor::from_rgb(0, 0, 0)),
                        ]);
                    }
                }
            }
            _ => {}
        }

        let finish = if save { USER_ANIM_FINISH_SAVE } else { USER_ANIM_SET_DEFAULT };
        self.user_animation(finish, USER_ANIM_BOOT, 0xFFFF);
        self.dim(&self.zones_index, mode.brightness as u8);
        if save {
            let mut buf = [0u8; REPORT_SIZE];
            buf[2] = CMD_SPI_FLASH;
            let _ = self.send_and_read(buf);
            sleep_ms(100);
        }
    }
}

impl RgbController for AlienwareController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.apply_current_mode(false);
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.apply_current_mode(false);
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.apply_current_mode(false);
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.apply_current_mode(false);
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.apply_current_mode(true);
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    for pid in [ALIENWARE_G_SERIES_PID_1, ALIENWARE_G_SERIES_PID_2] {
        register_hid_entry(
            rm,
            "Dell G Series LED Controller",
            HardwareHidMatch::new(Some(ALIENWARE_VID), Some(pid), None, None, None),
            |dev, info| Some(Box::new(AlienwareController::open(dev, info))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn alienware_queries_quirk_zones_and_sets_color() {
        let mock = MockHidTransport::new();
        let mut fw = vec![0u8; REPORT_SIZE];
        fw[1] = 0x03;
        fw[4..7].copy_from_slice(&[1, 2, 3]);
        mock.push_feature_response(fw);

        let mut cfg = vec![0u8; REPORT_SIZE];
        cfg[1] = 0x03;
        cfg[4..6].copy_from_slice(&0x0C01u16.to_be_bytes());
        cfg[6] = 8; // Overridden by quirk to 4
        mock.push_feature_response(cfg);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw1").unwrap(),
            path_str: "/dev/hidraw1".to_string(),
            vendor_id: ALIENWARE_VID,
            product_id: ALIENWARE_G_SERIES_PID_1,
            serial_number: "AW01".to_string(),
            manufacturer: "Alienware".to_string(),
            product_string: "G Series".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };

        let mut ctrl = AlienwareController::open(Box::new(mock.clone()), &info);
        assert_eq!(ctrl.state().version, "1.2.3");
        assert_eq!(ctrl.state().zones.len(), 4);
        assert_eq!(ctrl.state().modes.len(), 7);

        mock.clear();
        ctrl.state_mut().active_mode = 1; // Static
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x10, 0x20);
        ctrl.device_update_leds().unwrap();

        let reports = mock.feature_reports_sent();
        assert!(!reports.is_empty());
        assert_eq!(reports[0][0..6], [0x00, 0x03, CMD_SET_COLOR, 0xFF, 0x10, 0x20]);
        assert!(reports.iter().any(|r| r[2] == CMD_DIM));

        // Platform 0x0E07 uses hardware zone IDs 0x10..=0x13 instead of 0..4
        let m2 = MockHidTransport::new();
        let mut fw2 = vec![0u8; REPORT_SIZE];
        fw2[4..7].copy_from_slice(&[2, 3, 4]);
        m2.push_feature_response(fw2);
        let mut cfg2 = vec![0u8; REPORT_SIZE];
        cfg2[4..6].copy_from_slice(&0x0E07u16.to_be_bytes());
        m2.push_feature_response(cfg2);
        let mut c2 = AlienwareController::open(Box::new(m2.clone()), &info);
        assert_eq!(c2.state().version, "2.3.4");
        m2.clear();
        c2.state_mut().active_mode = 1;
        c2.device_update_leds().unwrap();
        let r2 = m2.feature_reports_sent();
        assert_eq!(r2[0][8], 0x10);
        assert_eq!(r2[1][8], 0x11);
        assert_eq!(r2[2][8], 0x12);
        assert_eq!(r2[3][8], 0x13);
    }
}
