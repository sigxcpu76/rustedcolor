use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const VIEWSONIC_VID_1: u16 = 0x0416;
const VIEWSONIC_PID_XG270QG: u16 = 0x5020;

const VIEWSONIC_VID_2: u16 = 0x0543;
const VIEWSONIC_PID_XG271QG: u16 = 0xA004;
const VIEWSONIC_PID_XG270QC: u16 = 0xA002;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewSonicModel {
    Xg270Qg,
    Xg270Qc,
}

pub struct ViewSonicController {
    dev: Box<dyn HidTransport>,
    model: ViewSonicModel,
    state: ControllerState,
}

impl ViewSonicController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo, model: ViewSonicModel, reg_name: &str) -> Self {
        let mut state = new_state(
            reg_name.to_string(),
            "ViewSonic".to_string(),
            DeviceType::Monitor,
        );
        state.description = "ViewSonic Monitor Device".to_string();
        state.location = info.path_str.clone();
        state.serial = info.serial_number.clone();

        state.modes = match model {
            ViewSonicModel::Xg270Qg => vec![
                Mode {
                    name: "Off".to_string(),
                    value: 0x00,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Custom".to_string(),
                    value: 0x01,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Rainbow Wave".to_string(),
                    value: 0x07,
                    flags: ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".to_string(),
                    value: 0x02,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Waterfall".to_string(),
                    value: 0x12,
                    flags: ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Elite".to_string(),
                    value: 0x0A,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
            ViewSonicModel::Xg270Qc => vec![
                Mode {
                    name: "Off".to_string(),
                    value: 0x00,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Static".to_string(),
                    value: 0x01,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".to_string(),
                    value: 0x02,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Rainbow".to_string(),
                    value: 0x07,
                    flags: ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Warp Speed".to_string(),
                    value: 0x06,
                    flags: ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Stack".to_string(),
                    value: 0x09,
                    flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::AUTOMATIC_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
        };

        state.zones = vec![
            Zone {
                name: "Base".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 0,
                ..Default::default()
            },
            Zone {
                name: "Rear".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 1,
                ..Default::default()
            },
        ];
        state.leds = vec![
            Led { name: "Base".to_string(), value: 0 },
            Led { name: "Rear".to_string(), value: 1 },
        ];
        state.setup_colors();

        Self { dev, model, state }
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        let (c1, c2) = if mode.flags.contains(ModeFlags::HAS_PER_LED_COLOR) {
            (self.state.colors[0], self.state.colors[1])
        } else {
            (RgbColor::default(), RgbColor::default())
        };
        let m1 = mode.value as u8;
        let m2 = m1;

        match self.model {
            ViewSonicModel::Xg270Qg => {
                let mut data = [0u8; 32];
                data[0x00] = 0x02;
                data[0x01] = m1;
                data[0x02] = c1.r();
                data[0x03] = c1.g();
                data[0x04] = c1.b();
                data[0x06] = 0x0A;
                data[0x08] = m2;
                data[0x09] = c2.r();
                data[0x0A] = c2.g();
                data[0x0B] = c2.b();
                data[0x0D] = 0x0A;
                data[0x0F] = 0x01;
                let _ = self.dev.send_feature_report(&data);
            }
            ViewSonicModel::Xg270Qc => {
                let mut data = [0u8; 167];
                data[0x00] = 0x02;
                data[0x01] = m1;
                data[0x02] = c1.r();
                data[0x03] = c1.g();
                data[0x04] = c1.b();
                data[0x06] = 0x0A;
                data[0x08] = m2;
                data[0x09] = c2.r();
                data[0x0A] = c2.g();
                data[0x0B] = c2.b();
                data[0x0D] = 0x0A;
                data[0x0F] = 0x01;
                let _ = self.dev.send_feature_report(&data);
            }
        }
    }
}

impl RgbController for ViewSonicController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "ViewSonic Monitor XG270QG",
        HardwareHidMatch::new(
            Some(VIEWSONIC_VID_1),
            Some(VIEWSONIC_PID_XG270QG),
            Some(0),
            Some(0xFF00),
            Some(1),
        ),
        |dev, info| {
            Some(Box::new(ViewSonicController::open(
                dev,
                info,
                ViewSonicModel::Xg270Qg,
                "ViewSonic Monitor XG270QG",
            )))
        },
    );
    register_hid_entry(
        rm,
        "ViewSonic Monitor XG271QG",
        HardwareHidMatch::new(
            Some(VIEWSONIC_VID_2),
            Some(VIEWSONIC_PID_XG271QG),
            Some(0),
            Some(0x0001),
            None,
        ),
        |dev, info| {
            Some(Box::new(ViewSonicController::open(
                dev,
                info,
                ViewSonicModel::Xg270Qg,
                "ViewSonic Monitor XG271QG",
            )))
        },
    );
    register_hid_entry(
        rm,
        "ViewSonic Monitor XG270QC",
        HardwareHidMatch::new(
            Some(VIEWSONIC_VID_2),
            Some(VIEWSONIC_PID_XG270QC),
            Some(0),
            Some(0x0001),
            Some(0),
        ),
        |dev, info| {
            Some(Box::new(ViewSonicController::open(
                dev,
                info,
                ViewSonicModel::Xg270Qc,
                "ViewSonic Monitor XG270QC",
            )))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn mk_info(vid: u16, pid: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "ViewSonic".to_string(),
            product_string: "Monitor".to_string(),
            interface_number: 0,
            usage_page: 0x0001,
            usage: 0,
        }
    }

    #[test]
    fn viewsonic_xg270qg_and_xg270qc_reports() {
        let m1 = MockHidTransport::new();
        let mut qg = ViewSonicController::open(Box::new(m1.clone()), &mk_info(VIEWSONIC_VID_1, VIEWSONIC_PID_XG270QG), ViewSonicModel::Xg270Qg, "XG270QG");
        qg.state_mut().active_mode = 1; // Custom
        qg.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        qg.state_mut().colors[1] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        qg.device_update_leds().unwrap();
        let r1 = m1.feature_reports_sent();
        assert_eq!(r1[0].len(), 32);
        assert_eq!(&r1[0][0..5], &[0x02, 0x01, 0xAA, 0xBB, 0xCC]);
        assert_eq!(&r1[0][8..12], &[0x01, 0x11, 0x22, 0x33]);

        let m2 = MockHidTransport::new();
        let mut qc = ViewSonicController::open(Box::new(m2.clone()), &mk_info(VIEWSONIC_VID_2, VIEWSONIC_PID_XG270QC), ViewSonicModel::Xg270Qc, "XG270QC");
        qc.state_mut().active_mode = 1; // Static
        qc.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
        qc.device_update_leds().unwrap();
        let r2 = m2.feature_reports_sent();
        assert_eq!(r2[0].len(), 167);
        assert_eq!(&r2[0][0..5], &[0x02, 0x01, 1, 2, 3]);
    }
}
