use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags,
    NativeSysfsTransport, RgbColor, RgbController, SysfsTransport, Zone, ZoneType,
};
use std::path::{Path, PathBuf};

pub const ASUS_KBD_BACKLIGHT_BASE_PATH: &str =
    "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight";
pub const ASUS_KBD_BACKLIGHT_MODE_FILE: &str = "kbd_rgb_mode";
pub const ASUS_KBD_BACKLIGHT_BRIGHTNESS_FILE: &str = "brightness";

pub const ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN: u32 = 0;
pub const ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX: u32 = 3;
pub const ASUS_KBD_BACKLIGHT_BRIGHTNESS_DEFAULT: u32 = 3;

pub const ASUS_KBD_BACKLIGHT_SPEED_MIN: u32 = 0;
pub const ASUS_KBD_BACKLIGHT_SPEED_MAX: u32 = 2;
pub const ASUS_KBD_BACKLIGHT_SPEED_DEFAULT: u32 = 1;

// Windows WMI protocol constants (from AsusTUFLaptopController_Windows.h)
pub const ASUS_WMI_DEVID_KBD_BACKLIGHT: u32 = 0x0005_0021;
pub const ASUS_WMI_DEVID_TUF_RGB_MODE: u32 = 0x0010_0056;
pub const ASUS_WMI_DEVID_TUF_RGB_STATE: u32 = 0x0010_0057;
pub const ASUS_WMI_DEVID_FAN_BOOST_MODE: u32 = 0x0011_0018;
pub const ASUS_WMI_DEVID_THROTTLE_THERMAL_POLICY: u32 = 0x0012_0075;

pub const ASUS_WMI_KEYBOARD_SPEED_SLOW: u8 = 0xE1;
pub const ASUS_WMI_KEYBOARD_SPEED_NORMAL: u8 = 0xEB;
pub const ASUS_WMI_KEYBOARD_SPEED_FAST: u8 = 0xF5;

pub const ASUS_WMI_KEYBOARD_MODE_STATIC: u8 = 0x00;
pub const ASUS_WMI_KEYBOARD_MODE_BREATHING: u8 = 0x01;
pub const ASUS_WMI_KEYBOARD_MODE_COLORCYCLE: u8 = 0x02;
pub const ASUS_WMI_KEYBOARD_MODE_STROBING: u8 = 0x0A;

pub const ASUS_WMI_KEYBOARD_MAGIC_USE: u8 = 0xB3;
pub const ASUS_WMI_KEYBOARD_MAGIC_SAVE: u8 = 0xB4;

pub const ASUS_WMI_KEYBOARD_POWER_BOOT: u32 = 0x03 << 16;
pub const ASUS_WMI_KEYBOARD_POWER_AWAKE: u32 = 0x0C << 16;
pub const ASUS_WMI_KEYBOARD_POWER_SLEEP: u32 = 0x30 << 16;
pub const ASUS_WMI_KEYBOARD_POWER_SHUTDOWN: u32 = 0xC0 << 16;
pub const ASUS_WMI_KEYBOARD_POWER_SAVE: u32 = 0x01 << 8;

/// Encode `(high, low)` arguments for `ASUS_WMI_DEVID_TUF_RGB_MODE`.
pub fn encode_wmi_tuf_rgb_mode(
    red: u8,
    green: u8,
    blue: u8,
    mode: u8,
    speed: u8,
    save: bool,
) -> (u32, u32) {
    let speed_val = match speed {
        1 => ASUS_WMI_KEYBOARD_SPEED_SLOW,
        3 => ASUS_WMI_KEYBOARD_SPEED_FAST,
        _ => ASUS_WMI_KEYBOARD_SPEED_NORMAL,
    };
    let save_val = if save {
        ASUS_WMI_KEYBOARD_MAGIC_SAVE
    } else {
        ASUS_WMI_KEYBOARD_MAGIC_USE
    };
    let high = (save_val as u32)
        | ((mode as u32) << 8)
        | ((red as u32) << 16)
        | ((green as u32) << 24);
    let low = (blue as u32) | ((speed_val as u32) << 8);
    (high, low)
}

/// Encode `ASUS_WMI_DEVID_TUF_RGB_STATE` payload.
pub fn encode_wmi_tuf_power_state(
    boot: bool,
    awake: bool,
    sleep: bool,
    shutdown: bool,
    save: bool,
) -> u32 {
    let mut state = 0x00BDu32;
    if boot {
        state |= ASUS_WMI_KEYBOARD_POWER_BOOT;
    }
    if awake {
        state |= ASUS_WMI_KEYBOARD_POWER_AWAKE;
    }
    if sleep {
        state |= ASUS_WMI_KEYBOARD_POWER_SLEEP;
    }
    if shutdown {
        state |= ASUS_WMI_KEYBOARD_POWER_SHUTDOWN;
    }
    if save {
        state |= ASUS_WMI_KEYBOARD_POWER_SAVE;
    }
    state
}

pub struct AsusTufLaptopLinuxController {
    sysfs: Box<dyn SysfsTransport>,
    base_path: PathBuf,
    state: ControllerState,
}

impl AsusTufLaptopLinuxController {
    pub fn new(sysfs: Box<dyn SysfsTransport>, base_path: impl Into<PathBuf>) -> Self {
        let base_path = base_path.into();
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 4,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                brightness: ASUS_KBD_BACKLIGHT_BRIGHTNESS_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                brightness: ASUS_KBD_BACKLIGHT_BRIGHTNESS_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 1,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: ASUS_KBD_BACKLIGHT_SPEED_MIN,
                speed_max: ASUS_KBD_BACKLIGHT_SPEED_MAX,
                speed: ASUS_KBD_BACKLIGHT_SPEED_DEFAULT,
                brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                brightness: ASUS_KBD_BACKLIGHT_BRIGHTNESS_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: 2,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: ASUS_KBD_BACKLIGHT_SPEED_MIN,
                speed_max: ASUS_KBD_BACKLIGHT_SPEED_MAX,
                speed: ASUS_KBD_BACKLIGHT_SPEED_DEFAULT,
                brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                brightness: ASUS_KBD_BACKLIGHT_BRIGHTNESS_DEFAULT,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: 0x0A,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                brightness: ASUS_KBD_BACKLIGHT_BRIGHTNESS_DEFAULT,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: "ASUS TUF Laptop Keyboard".into(),
            vendor: "ASUS".into(),
            description: "Asus TUF Device".into(),
            version: String::new(),
            serial: String::new(),
            location: base_path.display().to_string(),
            device_type: DeviceType::Laptop,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Keyboard Backlight zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds: vec![Led {
                name: "Keyboard Backlight LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
        };
        state.setup_colors();

        Self {
            sysfs,
            base_path,
            state,
        }
    }

    fn apply_state(&self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let active = &self.state.modes[self.state.active_mode];
        let mut mode = active.value as u8;
        let mut save = 1u8;
        if mode == 4 {
            mode = 0;
            save = 0;
        }
        let speed = if mode == 1 || mode == 2 {
            active.speed as u8
        } else {
            0
        };
        let mode_payload = format!("{} {} {} {} {} {}", save, mode, c.r(), c.g(), c.b(), speed);
        self.sysfs
            .write_str(&self.base_path.join(ASUS_KBD_BACKLIGHT_MODE_FILE), &mode_payload)?;
        self.sysfs.write_str(
            &self.base_path.join(ASUS_KBD_BACKLIGHT_BRIGHTNESS_FILE),
            &active.brightness.to_string(),
        )?;
        Ok(())
    }
}

impl RgbController for AsusTufLaptopLinuxController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.apply_state()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.apply_state()
    }
}

pub fn detect_asus_tuf_laptop_with_sysfs(
    sysfs: &dyn SysfsTransport,
    base_path: &Path,
    make_transport: impl FnOnce() -> Box<dyn SysfsTransport>,
) -> Vec<Box<dyn RgbController>> {
    if sysfs.exists(&base_path.join(ASUS_KBD_BACKLIGHT_MODE_FILE)) {
        vec![Box::new(AsusTufLaptopLinuxController::new(
            make_transport(),
            base_path.to_path_buf(),
        ))]
    } else {
        Vec::new()
    }
}

#[cfg(target_os = "linux")]
pub fn detect_asus_tuf_laptop() -> Vec<Box<dyn RgbController>> {
    let sysfs = NativeSysfsTransport;
    detect_asus_tuf_laptop_with_sysfs(&sysfs, Path::new(ASUS_KBD_BACKLIGHT_BASE_PATH), || {
        Box::new(NativeSysfsTransport)
    })
}

#[cfg(target_os = "windows")]
pub mod windows_wmi {
    use super::*;

    pub const ASUS_ACPI_DEVICE_PATH: &str = "\\\\.\\ATKACPI";
    pub const ASUS_WMI_IOCTL_CODE: u32 = 0x22240C;

    pub trait AsusWmiTransport: Send {
        fn device_control(&mut self, dev_id: u32, arg1: u32, arg2: u32) -> Result<()>;
        fn get_brightness(&mut self) -> Result<u8>;
        fn set_brightness(&mut self, brightness: u8) -> Result<()>;
    }

    pub struct AsusTufLaptopWmiController {
        transport: Box<dyn AsusWmiTransport>,
        state: ControllerState,
    }

    impl AsusTufLaptopWmiController {
        pub fn new(mut transport: Box<dyn AsusWmiTransport>) -> Self {
            let initial_brightness = transport.get_brightness().unwrap_or(3) as u32;
            let modes = vec![
                Mode {
                    name: "Static".into(),
                    value: ASUS_WMI_KEYBOARD_MODE_STATIC as i32,
                    flags: ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                    brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                    brightness: initial_brightness,
                    ..Default::default()
                },
                Mode {
                    name: "Breathing".into(),
                    value: ASUS_WMI_KEYBOARD_MODE_BREATHING as i32,
                    flags: ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    speed_min: 1,
                    speed_max: 3,
                    speed: 2,
                    brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                    brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                    brightness: initial_brightness,
                    ..Default::default()
                },
                Mode {
                    name: "Color Cycle".into(),
                    value: ASUS_WMI_KEYBOARD_MODE_COLORCYCLE as i32,
                    flags: ModeFlags::HAS_SPEED
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    color_mode: ModeColorMode::None,
                    speed_min: 1,
                    speed_max: 3,
                    speed: 2,
                    brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                    brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                    brightness: initial_brightness,
                    ..Default::default()
                },
                Mode {
                    name: "Strobing".into(),
                    value: ASUS_WMI_KEYBOARD_MODE_STROBING as i32,
                    flags: ModeFlags::HAS_PER_LED_COLOR
                        | ModeFlags::HAS_BRIGHTNESS
                        | ModeFlags::MANUAL_SAVE,
                    color_mode: ModeColorMode::PerLed,
                    brightness_min: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MIN,
                    brightness_max: ASUS_KBD_BACKLIGHT_BRIGHTNESS_MAX,
                    brightness: initial_brightness,
                    ..Default::default()
                },
            ];

            let mut state = ControllerState {
                name: "ASUS TUF Laptop Keyboard".into(),
                vendor: "ASUS".into(),
                description: "WMI Device".into(),
                version: String::new(),
                serial: String::new(),
                location: ASUS_ACPI_DEVICE_PATH.into(),
                device_type: DeviceType::Laptop,
                flags: ControllerFlags::LOCAL,
                modes,
                active_mode: 0,
                zones: vec![Zone {
                    name: "Keyboard Backlight zone".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 0,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                }],
                leds: vec![Led {
                    name: "Keyboard Backlight LED".into(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
            };
            state.setup_colors();

            Self { transport, state }
        }

        fn send_mode(&mut self, save: bool) -> Result<()> {
            let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
            let active = &self.state.modes[self.state.active_mode];
            let speed = if active.flags.contains(ModeFlags::HAS_SPEED) {
                active.speed as u8
            } else {
                2
            };
            let (high, low) =
                encode_wmi_tuf_rgb_mode(c.r(), c.g(), c.b(), active.value as u8, speed, save);
            self.transport
                .device_control(ASUS_WMI_DEVID_TUF_RGB_MODE, high, low)
        }
    }

    impl RgbController for AsusTufLaptopWmiController {
        fn state(&self) -> &ControllerState {
            &self.state
        }

        fn state_mut(&mut self) -> &mut ControllerState {
            &mut self.state
        }

        fn device_update_leds(&mut self) -> Result<()> {
            self.send_mode(false)
        }

        fn device_update_mode(&mut self) -> Result<()> {
            let active = &self.state.modes[self.state.active_mode];
            if active.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                self.transport.set_brightness(active.brightness as u8)?;
            }
            self.send_mode(false)
        }

        fn device_save_mode(&mut self) -> Result<()> {
            self.send_mode(true)
        }
    }

    pub fn detect_asus_tuf_laptop_windows() -> Vec<Box<dyn RgbController>> {
        // Native Windows ACPI/SetupAPI WMI probe requires \\.\ATKACPI handle
        Vec::new()
    }
}

#[cfg(not(target_os = "linux"))]
pub fn detect_asus_tuf_laptop() -> Vec<Box<dyn RgbController>> {
    #[cfg(target_os = "windows")]
    {
        windows_wmi::detect_asus_tuf_laptop_windows()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockSysfsTransport;

    #[test]
    fn asus_tuf_linux_sysfs_protocol() {
        let sysfs = MockSysfsTransport::new();
        let base = Path::new(ASUS_KBD_BACKLIGHT_BASE_PATH);
        sysfs.set_file(base.join("kbd_rgb_mode"), "0 0 0 0 0 0");
        sysfs.set_file(base.join("brightness"), "3");

        let mut ctrls = detect_asus_tuf_laptop_with_sysfs(&sysfs, base, || Box::new(sysfs.clone()));
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().device_type, DeviceType::Laptop);
        assert_eq!(ctrl.state().modes.len(), 5);

        // Direct mode (value 4 -> writes save=0, mode=0)
        ctrl.state_mut().set_led(0, RgbColor::from_rgb(12, 34, 56)).unwrap();
        ctrl.device_update_leds().unwrap();

        // Breathing mode (index 2 -> value 1, save=1, speed=1)
        ctrl.state_mut().active_mode = 2;
        ctrl.state_mut().modes[2].speed = 2;
        ctrl.state_mut().modes[2].brightness = 2;
        ctrl.device_update_mode().unwrap();

        let writes = sysfs.writes();
        assert_eq!(writes[0].1, "0 0 12 34 56 0");
        assert_eq!(writes[1].1, "3");
        assert_eq!(writes[2].1, "1 1 12 34 56 2");
        assert_eq!(writes[3].1, "2");
    }

    #[test]
    fn asus_tuf_wmi_encoding() {
        let (high, low) = encode_wmi_tuf_rgb_mode(0x11, 0x22, 0x33, 0x01, 3, true);
        assert_eq!(high, 0x2211_01B4);
        assert_eq!(low, 0x0000_F533);
        let state = encode_wmi_tuf_power_state(true, true, false, true, true);
        assert_eq!(
            state,
            0x00BD | ASUS_WMI_KEYBOARD_POWER_BOOT | ASUS_WMI_KEYBOARD_POWER_AWAKE | ASUS_WMI_KEYBOARD_POWER_SHUTDOWN | ASUS_WMI_KEYBOARD_POWER_SAVE
        );
    }
}
