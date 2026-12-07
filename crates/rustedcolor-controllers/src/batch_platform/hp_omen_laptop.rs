use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, Zone, ZoneType,
};

pub const HP_OMEN_WMI_SIGN: [u8; 4] = [83, 69, 67, 85]; // "SECU"
pub const HP_OMEN_WMI_CMD_RGB: i32 = 131081;
pub const HP_OMEN_WMI_CMD_KBD_TYPE: i32 = 131080;
pub const HP_OMEN_WMI_SUBCMD_GET_SUPPORT: i32 = 1;
pub const HP_OMEN_WMI_SUBCMD_GET_COLORS: i32 = 2;
pub const HP_OMEN_WMI_SUBCMD_SET_COLORS: i32 = 3;
pub const HP_OMEN_WMI_SUBCMD_SET_MODE: i32 = 5;
pub const HP_OMEN_WMI_MODE_OFF_BYTE: u8 = 100;
pub const HP_OMEN_WMI_MODE_DIRECT_BYTE: u8 = 228;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum KeyboardType {
    Invalid = 0,
    Normal = 1,
    WithNumpad = 2,
    WithoutNumpad = 3,
    Rgb = 4,
}

impl KeyboardType {
    pub fn from_raw(v: u8) -> Self {
        match v as i32 + 1 {
            1 => Self::Normal,
            2 => Self::WithNumpad,
            3 => Self::WithoutNumpad,
            4 => Self::Rgb,
            _ => Self::Invalid,
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum KeyboardMode {
    Off = 0,
    Direct = 1,
}

/// Patch the 128-byte `hpqBDataOut128` color buffer at offsets `25..37` in reversed zone order (`3 - i`).
pub fn encode_omen_colors_into_buffer(buf: &mut [u8], colors: &[RgbColor]) {
    if buf.len() < 37 || colors.len() < 4 {
        return;
    }
    for i in 0..4 {
        let c = colors[3 - i];
        let base = 25 + i * 3;
        buf[base] = c.r();
        buf[base + 1] = c.g();
        buf[base + 2] = c.b();
    }
}

pub fn encode_omen_mode_payload(mode: KeyboardMode) -> [u8; 4] {
    match mode {
        KeyboardMode::Off => [HP_OMEN_WMI_MODE_OFF_BYTE, 0, 0, 0],
        KeyboardMode::Direct => [HP_OMEN_WMI_MODE_DIRECT_BYTE, 0, 0, 0],
    }
}

pub trait HpOmenWmiTransport: Send {
    fn execute(
        &mut self,
        command: i32,
        command_type: i32,
        input_data: &[u8],
        expect_output: bool,
    ) -> Result<Vec<u8>>;
}

pub struct HpOmenLaptopController {
    wmi: Box<dyn HpOmenWmiTransport>,
    state: ControllerState,
}

impl HpOmenLaptopController {
    pub fn new(wmi: Box<dyn HpOmenWmiTransport>) -> Self {
        let mut state = ControllerState {
            name: "Omen 4-Zone Laptop Keyboard".into(),
            vendor: "HP".into(),
            description: "WMI Device".into(),
            version: String::new(),
            serial: String::new(),
            location: "ROOT\\\\WMI:hpqBIntM".into(),
            device_type: DeviceType::Keyboard,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Direct".into(),
                    value: KeyboardMode::Direct as i32,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
                Mode {
                    name: "Off".into(),
                    value: KeyboardMode::Off as i32,
                    flags: ModeFlags::empty(),
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
            ],
            active_mode: 0,
            zones: vec![Zone {
                name: "Keyboard".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 4,
                leds_min: 0,
                leds_max: 4,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![
                Led { name: "Keyboard WASD".into(), value: 0 },
                Led { name: "Keyboard Left".into(), value: 1 },
                Led { name: "Keyboard Middle".into(), value: 2 },
                Led { name: "Keyboard Right".into(), value: 3 },
            ],
            colors: vec![RgbColor::BLACK; 4],
        };
        state.setup_colors();
        Self { wmi, state }
    }

    pub fn is_lighting_supported(wmi: &mut dyn HpOmenWmiTransport) -> bool {
        wmi.execute(HP_OMEN_WMI_CMD_RGB, HP_OMEN_WMI_SUBCMD_GET_SUPPORT, &[], true)
            .ok()
            .and_then(|d| d.first().copied())
            .is_some_and(|b| (b & 1) == 1)
    }

    pub fn get_keyboard_type(wmi: &mut dyn HpOmenWmiTransport) -> KeyboardType {
        wmi.execute(HP_OMEN_WMI_CMD_KBD_TYPE, 43, &[], true)
            .ok()
            .and_then(|d| d.first().copied())
            .map(KeyboardType::from_raw)
            .unwrap_or(KeyboardType::Invalid)
    }
}

impl RgbController for HpOmenLaptopController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut data = self.wmi.execute(
            HP_OMEN_WMI_CMD_RGB,
            HP_OMEN_WMI_SUBCMD_GET_COLORS,
            &[],
            true,
        )?;
        encode_omen_colors_into_buffer(&mut data, &self.state.colors);
        self.wmi
            .execute(HP_OMEN_WMI_CMD_RGB, HP_OMEN_WMI_SUBCMD_SET_COLORS, &data, false)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = if self.state.modes[self.state.active_mode].value == KeyboardMode::Off as i32 {
            KeyboardMode::Off
        } else {
            KeyboardMode::Direct
        };
        let payload = encode_omen_mode_payload(mode);
        self.wmi.execute(
            HP_OMEN_WMI_CMD_RGB,
            HP_OMEN_WMI_SUBCMD_SET_MODE,
            &payload,
            false,
        )?;
        Ok(())
    }
}

pub fn detect_hp_omen_with(
    mut make_wmi: impl FnMut() -> Result<Box<dyn HpOmenWmiTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let Ok(mut wmi) = make_wmi() else {
        return Vec::new();
    };
    if !HpOmenLaptopController::is_lighting_supported(&mut *wmi)
        || HpOmenLaptopController::get_keyboard_type(&mut *wmi) != KeyboardType::WithoutNumpad
    {
        return Vec::new();
    }
    vec![Box::new(HpOmenLaptopController::new(wmi))]
}

#[cfg(target_os = "windows")]
pub fn detect_hp_omen_laptop() -> Vec<Box<dyn RgbController>> {
    // Windows COM/WMI ROOT\WMI hpqBIntM probe stub
    Vec::new()
}

#[cfg(not(target_os = "windows"))]
pub fn detect_hp_omen_laptop() -> Vec<Box<dyn RgbController>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct MockOmenWmi {
        calls: Arc<Mutex<Vec<(i32, i32, Vec<u8>)>>>,
        responses: Arc<Mutex<VecDeque<Vec<u8>>>>,
    }

    impl HpOmenWmiTransport for MockOmenWmi {
        fn execute(
            &mut self,
            command: i32,
            command_type: i32,
            input_data: &[u8],
            expect_output: bool,
        ) -> Result<Vec<u8>> {
            self.calls
                .lock()
                .unwrap()
                .push((command, command_type, input_data.to_vec()));
            if expect_output {
                Ok(self.responses.lock().unwrap().pop_front().unwrap_or_default())
            } else {
                Ok(Vec::new())
            }
        }
    }

    #[test]
    fn hp_omen_4zone_wmi_protocol() {
        let wmi = MockOmenWmi::default();
        {
            let mut r = wmi.responses.lock().unwrap();
            r.push_back(vec![0x01]); // is_lighting_supported = true
            r.push_back(vec![0x02]); // 2 + 1 = WithoutNumpad
            r.push_back(vec![0u8; 128]); // GET_COLORS buffer
        }
        let wmi_clone = wmi.clone();
        let mut ctrls = detect_hp_omen_with(move || Ok(Box::new(wmi_clone.clone())));
        assert_eq!(ctrls.len(), 1);

        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().leds.len(), 4);
        ctrl.state_mut().set_led(0, RgbColor::from_rgb(1, 2, 3)).unwrap(); // WASD
        ctrl.state_mut().set_led(1, RgbColor::from_rgb(4, 5, 6)).unwrap(); // Left
        ctrl.state_mut().set_led(2, RgbColor::from_rgb(7, 8, 9)).unwrap(); // Mid
        ctrl.state_mut().set_led(3, RgbColor::from_rgb(10, 11, 12)).unwrap(); // Right
        ctrl.device_update_leds().unwrap();

        ctrl.state_mut().active_mode = 1; // Off
        ctrl.device_update_mode().unwrap();

        let calls = wmi.calls.lock().unwrap();
        // calls[3] is SET_COLORS
        assert_eq!(calls[3].0, HP_OMEN_WMI_CMD_RGB);
        assert_eq!(calls[3].1, HP_OMEN_WMI_SUBCMD_SET_COLORS);
        assert_eq!(&calls[3].2[25..37], &[10, 11, 12, 7, 8, 9, 4, 5, 6, 1, 2, 3]);
        // calls[4] is SET_MODE (Off = 100)
        assert_eq!(calls[4].1, HP_OMEN_WMI_SUBCMD_SET_MODE);
        assert_eq!(calls[4].2, vec![100, 0, 0, 0]);
    }
}
