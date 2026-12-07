use anyhow::Result;
#[cfg(target_os = "linux")]
use rustedcolor_core::NativeSysfsTransport;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, SettingsManager, SysfsTransport, Zone, ZoneType,
};
use std::path::PathBuf;

pub struct LinuxLedController {
    sysfs: Box<dyn SysfsTransport>,
    red_path: PathBuf,
    green_path: PathBuf,
    blue_path: PathBuf,
    rgb_path: PathBuf,
    state: ControllerState,
}

impl LinuxLedController {
    pub fn new(
        sysfs: Box<dyn SysfsTransport>,
        name: impl Into<String>,
        red_path: impl Into<PathBuf>,
        green_path: impl Into<PathBuf>,
        blue_path: impl Into<PathBuf>,
        rgb_path: impl Into<PathBuf>,
    ) -> Self {
        let name = name.into();
        let red_path = red_path.into();
        let green_path = green_path.into();
        let blue_path = blue_path.into();
        let rgb_path = rgb_path.into();

        let location = if rgb_path.as_os_str().is_empty() {
            format!(
                "R: {}\r\nG: {}\r\nB: {}",
                red_path.display(),
                green_path.display(),
                blue_path.display()
            )
        } else {
            rgb_path.display().to_string()
        };

        let mut state = ControllerState {
            name,
            vendor: String::new(),
            description: "Linux Sysfs LED Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "RGB Light".into(),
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
                name: "RGB Light".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK],
        };
        state.setup_colors();

        Self {
            sysfs,
            red_path,
            green_path,
            blue_path,
            rgb_path,
            state,
        }
    }

    pub fn set_rgb(&self, mut red: u8, mut green: u8, mut blue: u8) -> Result<()> {
        if self.rgb_path.as_os_str().is_empty() {
            // Match upstream LinuxLEDController_Linux.cpp: prevent 0 from shutting down single-channel LEDs.
            if red == 0 {
                red = 1;
            }
            if green == 0 {
                green = 1;
            }
            if blue == 0 {
                blue = 1;
            }
            if !self.red_path.as_os_str().is_empty() {
                self.sysfs
                    .write_str(&self.red_path.join("brightness"), &red.to_string())?;
            }
            if !self.green_path.as_os_str().is_empty() {
                self.sysfs
                    .write_str(&self.green_path.join("brightness"), &green.to_string())?;
            }
            if !self.blue_path.as_os_str().is_empty() {
                self.sysfs
                    .write_str(&self.blue_path.join("brightness"), &blue.to_string())?;
            }
        } else {
            self.sysfs
                .write_str(&self.rgb_path.join("brightness"), "255")?;
            self.sysfs.write_str(
                &self.rgb_path.join("multi_intensity"),
                &format!("{red} {green} {blue}"),
            )?;
        }
        Ok(())
    }
}

impl RgbController for LinuxLedController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.set_rgb(c.r(), c.g(), c.b())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_linux_led_with_sysfs(
    settings: &SettingsManager,
    make_transport: impl Fn() -> Box<dyn SysfsTransport>,
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(section) = settings.get_section("LinuxLEDDevices") else {
        return found;
    };
    let Some(devices) = section.get("devices").and_then(|v| v.as_array()) else {
        return found;
    };
    for dev in devices {
        let name = dev.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let red_path = dev.get("red_path").and_then(|v| v.as_str()).unwrap_or("");
        let green_path = dev.get("green_path").and_then(|v| v.as_str()).unwrap_or("");
        let blue_path = dev.get("blue_path").and_then(|v| v.as_str()).unwrap_or("");
        let rgb_path = dev.get("rgb_path").and_then(|v| v.as_str()).unwrap_or("");
        found.push(Box::new(LinuxLedController::new(
            make_transport(),
            name,
            red_path,
            green_path,
            blue_path,
            rgb_path,
        )));
    }
    found
}

#[cfg(target_os = "linux")]
pub fn detect_linux_led(settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
    detect_linux_led_with_sysfs(settings, || Box::new(NativeSysfsTransport))
}

#[cfg(not(target_os = "linux"))]
pub fn detect_linux_led(_settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockSysfsTransport;
    use std::path::Path;

    #[test]
    fn linux_led_rgb_and_separate_channels() {
        let dir = std::env::temp_dir().join(format!(
            "rustedcolor_linux_led_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("OpenRGB.json"),
            r#"{
                "LinuxLEDDevices": {
                    "devices": [
                        {
                            "name": "Separate LED",
                            "red_path": "/sys/class/leds/red/",
                            "green_path": "/sys/class/leds/green/",
                            "blue_path": "/sys/class/leds/blue/"
                        },
                        {
                            "name": "Multicolor LED",
                            "rgb_path": "/sys/class/leds/rgb:status/"
                        }
                    ]
                }
            }"#,
        )
        .unwrap();
        let sm = SettingsManager::load(Some(dir.clone()));

        let sysfs = MockSysfsTransport::new();
        let mut ctrls = detect_linux_led_with_sysfs(&sm, || Box::new(sysfs.clone()));
        assert_eq!(ctrls.len(), 2);

        ctrls[0]
            .state_mut()
            .set_led(0, RgbColor::from_rgb(0, 128, 255))
            .unwrap();
        ctrls[0].device_update_leds().unwrap();

        ctrls[1]
            .state_mut()
            .set_led(0, RgbColor::from_rgb(10, 20, 30))
            .unwrap();
        ctrls[1].device_update_leds().unwrap();

        let writes = sysfs.writes();
        assert_eq!(
            writes[0],
            (Path::new("/sys/class/leds/red/brightness").to_path_buf(), "1".into())
        );
        assert_eq!(
            writes[1],
            (Path::new("/sys/class/leds/green/brightness").to_path_buf(), "128".into())
        );
        assert_eq!(
            writes[2],
            (Path::new("/sys/class/leds/blue/brightness").to_path_buf(), "255".into())
        );
        assert_eq!(
            writes[3],
            (Path::new("/sys/class/leds/rgb:status/brightness").to_path_buf(), "255".into())
        );
        assert_eq!(
            writes[4],
            (
                Path::new("/sys/class/leds/rgb:status/multi_intensity").to_path_buf(),
                "10 20 30".into()
            )
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
