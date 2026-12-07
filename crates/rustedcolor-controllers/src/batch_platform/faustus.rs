use anyhow::Result;
#[cfg(target_os = "linux")]
use rustedcolor_core::NativeSysfsTransport;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, SysfsTransport, Zone, ZoneType,
};
use std::path::{Path, PathBuf};

pub const FAUSTUS_BASE_PATH: &str = "/sys/devices/platform/faustus/kbbl";

pub const FAUSTUS_MODE_STATIC: i32 = 0;
pub const FAUSTUS_MODE_BREATHING: i32 = 1;
pub const FAUSTUS_MODE_COLOR_CYCLE: i32 = 2;
pub const FAUSTUS_MODE_STROBE: i32 = 3;

pub const FAUSTUS_SPEED_SLOWEST: u32 = 0;
pub const FAUSTUS_SPEED_NORMAL: u32 = 1;
pub const FAUSTUS_SPEED_FASTEST: u32 = 2;

const FAUSTUS_REQUIRED_FILES: [&str; 6] = [
    "kbbl_red",
    "kbbl_green",
    "kbbl_blue",
    "kbbl_mode",
    "kbbl_flags",
    "kbbl_set",
];

pub struct FaustusController {
    sysfs: Box<dyn SysfsTransport>,
    base_path: PathBuf,
    state: ControllerState,
}

impl FaustusController {
    pub fn new(sysfs: Box<dyn SysfsTransport>, base_path: impl Into<PathBuf>) -> Self {
        let base_path = base_path.into();
        let modes = vec![
            Mode {
                name: "Static".into(),
                value: FAUSTUS_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: FAUSTUS_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: FAUSTUS_SPEED_SLOWEST,
                speed_max: FAUSTUS_SPEED_FASTEST,
                speed: FAUSTUS_SPEED_NORMAL,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Color Cycle".into(),
                value: FAUSTUS_MODE_COLOR_CYCLE,
                flags: ModeFlags::HAS_SPEED,
                speed_min: FAUSTUS_SPEED_SLOWEST,
                speed_max: FAUSTUS_SPEED_FASTEST,
                speed: FAUSTUS_SPEED_NORMAL,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Strobe".into(),
                value: FAUSTUS_MODE_STROBE,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: "ASUS TUF Laptop Keyboard".into(),
            vendor: "ASUS".into(),
            description: "Faustus Device".into(),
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

    fn write_hex_state(&self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mode_val = self.state.modes[self.state.active_mode].value;
        self.sysfs
            .write_str(&self.base_path.join("kbbl_red"), &format!("{:x}", c.r()))?;
        self.sysfs
            .write_str(&self.base_path.join("kbbl_green"), &format!("{:x}", c.g()))?;
        self.sysfs
            .write_str(&self.base_path.join("kbbl_blue"), &format!("{:x}", c.b()))?;
        self.sysfs
            .write_str(&self.base_path.join("kbbl_mode"), &format!("{:x}", mode_val))?;
        self.sysfs
            .write_str(&self.base_path.join("kbbl_flags"), &format!("{:x}", 0x2Au8))?;
        self.sysfs
            .write_str(&self.base_path.join("kbbl_set"), &format!("{:x}", 2u8))?;
        Ok(())
    }
}

impl RgbController for FaustusController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.write_hex_state()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.write_hex_state()
    }
}

pub fn detect_faustus_with_sysfs(
    sysfs: &dyn SysfsTransport,
    base_path: &Path,
    make_transport: impl FnOnce() -> Box<dyn SysfsTransport>,
) -> Vec<Box<dyn RgbController>> {
    let Ok(entries) = sysfs.list_dir(base_path) else {
        return Vec::new();
    };
    let found_count = FAUSTUS_REQUIRED_FILES
        .iter()
        .filter(|req| {
            entries
                .iter()
                .any(|p| p.file_name().and_then(|n| n.to_str()) == Some(req))
        })
        .count();
    if found_count == FAUSTUS_REQUIRED_FILES.len() {
        vec![Box::new(FaustusController::new(
            make_transport(),
            base_path.to_path_buf(),
        ))]
    } else {
        Vec::new()
    }
}

#[cfg(target_os = "linux")]
pub fn detect_faustus() -> Vec<Box<dyn RgbController>> {
    let sysfs = NativeSysfsTransport;
    detect_faustus_with_sysfs(&sysfs, Path::new(FAUSTUS_BASE_PATH), || {
        Box::new(NativeSysfsTransport)
    })
}

#[cfg(not(target_os = "linux"))]
pub fn detect_faustus() -> Vec<Box<dyn RgbController>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockSysfsTransport;

    #[test]
    fn faustus_sysfs_hex_writes() {
        let sysfs = MockSysfsTransport::new();
        let base = Path::new(FAUSTUS_BASE_PATH);
        for f in FAUSTUS_REQUIRED_FILES {
            sysfs.set_file(base.join(f), "0");
        }

        let mut ctrls = detect_faustus_with_sysfs(&sysfs, base, || Box::new(sysfs.clone()));
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        ctrl.state_mut().active_mode = 1; // Breathing
        ctrl.state_mut().set_led(0, RgbColor::from_rgb(0xFF, 0x0A, 0x10)).unwrap();
        ctrl.device_update_leds().unwrap();

        let writes = sysfs.writes();
        assert_eq!(writes[0], (base.join("kbbl_red"), "ff".into()));
        assert_eq!(writes[1], (base.join("kbbl_green"), "a".into()));
        assert_eq!(writes[2], (base.join("kbbl_blue"), "10".into()));
        assert_eq!(writes[3], (base.join("kbbl_mode"), "1".into()));
        assert_eq!(writes[4], (base.join("kbbl_flags"), "2a".into()));
        assert_eq!(writes[5], (base.join("kbbl_set"), "2".into()));
    }
}
