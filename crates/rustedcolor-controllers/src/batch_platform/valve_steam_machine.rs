use anyhow::Result;
#[cfg(target_os = "linux")]
use rustedcolor_core::NativeSysfsTransport;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, SysfsTransport, Zone, ZoneType,
};
use std::path::{Path, PathBuf};

pub const SYSFS_LEDS_PATH: &str = "/sys/class/leds";
pub const STEAM_MACHINE_WINDOWS_PAWNIO_MODULE: &str = "LedsValve.bin";
pub const STEAM_MACHINE_WINDOWS_EFFECTS: [&str; 8] = [
    "patrol", "breath", "factory", "normal", "off", "rainbow", "demo", "manual",
];

/// Extract bracket index from e.g. `valve-leds[10]` -> `10`.
fn get_valve_led_number(path: &Path) -> u32 {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if let (Some(start), Some(end)) = (name.rfind('['), name.rfind(']'))
        && end > start
        && let Ok(num) = name[start + 1..end].parse::<u32>()
    {
        return num;
    }
    0
}

pub fn is_steam_machine_dmi(manufacturer: &str, product_name: &str) -> bool {
    (manufacturer == "OEM" && product_name == "F7F")
        || (manufacturer == "Valve" && product_name == "Fremont")
}

pub struct ValveSteamMachineLinuxController {
    sysfs: Box<dyn SysfsTransport>,
    led_paths: Vec<PathBuf>,
    effects: Vec<String>,
    state: ControllerState,
}

impl ValveSteamMachineLinuxController {
    pub fn open(
        sysfs: Box<dyn SysfsTransport>,
        dev_name: impl Into<String>,
        led_paths: Vec<PathBuf>,
    ) -> Self {
        let mut effects = Vec::new();
        if let Some(first) = led_paths.first()
            && let Ok(raw) = sysfs.read_to_string(&first.join("effect_index"))
        {
            for tok in raw.split_whitespace() {
                if !effects.iter().any(|e| e == tok) {
                    effects.push(tok.to_string());
                }
            }
        }

        let first = led_paths.first();
        let active_effect = first
            .and_then(|p| sysfs.read_to_string(&p.join("effect")).ok())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let brightness = first
            .and_then(|p| sysfs.read_to_string(&p.join("brightness_scale")).ok())
            .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
            .unwrap_or(255);
        let delay = first
            .and_then(|p| sysfs.read_to_string(&p.join("delay")).ok())
            .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
            .unwrap_or(0);
        let enabled = first
            .and_then(|p| sysfs.read_to_string(&p.join("enabled")).ok())
            .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
            .is_some_and(|v| v != 0);

        let mut modes = vec![Mode {
            name: "Disabled".into(),
            value: 0,
            flags: ModeFlags::empty(),
            color_mode: ModeColorMode::None,
            ..Default::default()
        }];
        let mut active_mode = 0usize;

        for (idx, effect_raw) in effects.iter().enumerate() {
            if effect_raw == &active_effect {
                active_mode = idx + 1;
            }
            let (mut flags, color_mode) = if effect_raw == "off" {
                (ModeFlags::empty(), ModeColorMode::None)
            } else if effect_raw == "rainbow" || effect_raw == "demo" {
                (
                    ModeFlags::HAS_RANDOM_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    ModeColorMode::Random,
                )
            } else {
                (
                    ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                    ModeColorMode::PerLed,
                )
            };

            if matches!(effect_raw.as_str(), "breath" | "patrol" | "rainbow" | "demo") {
                flags |= ModeFlags::HAS_SPEED;
            }

            let display_name = if effect_raw == "manual" {
                "Direct".to_string()
            } else {
                let mut chars = effect_raw.chars();
                match chars.next() {
                    Some(first_ch) => {
                        format!("{}{}", first_ch.to_ascii_uppercase(), chars.as_str())
                    }
                    None => String::new(),
                }
            };

            modes.push(Mode {
                name: display_name,
                value: idx as i32,
                flags,
                color_mode,
                speed_min: 20,
                speed_max: 0,
                speed: delay,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness,
                ..Default::default()
            });
        }

        if !enabled {
            active_mode = 0;
        }

        let led_count = led_paths.len() as u32;
        let leds = (0..led_count)
            .map(|i| Led {
                name: format!("Steam Machine LED {i}"),
                value: i,
            })
            .collect();
        let location = led_paths
            .first()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        let mut state = ControllerState {
            name: dev_name.into(),
            vendor: "Valve".into(),
            description: "Valve Steam Machine Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode,
            zones: vec![Zone {
                name: "Steam Machine LEDs".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: led_count,
                leds_min: led_count,
                leds_max: led_count,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: vec![RgbColor::BLACK; led_count as usize],
        };
        state.setup_colors();

        Self {
            sysfs,
            led_paths,
            effects,
            state,
        }
    }

    fn write_led_color(&self, idx: usize) -> Result<()> {
        let Some(path) = self.led_paths.get(idx) else {
            return Ok(());
        };
        let c = self.state.colors.get(idx).copied().unwrap_or(RgbColor::BLACK);
        self.sysfs.write_str(
            &path.join("multi_intensity"),
            &format!("{} {} {}", c.r(), c.g(), c.b()),
        )
    }

    fn is_enabled_sysfs(&self) -> bool {
        self.led_paths
            .first()
            .and_then(|p| self.sysfs.read_to_string(&p.join("enabled")).ok())
            .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
            .is_some_and(|v| v != 0)
    }
}

impl RgbController for ValveSteamMachineLinuxController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for idx in 0..self.led_paths.len() {
            self.write_led_color(idx)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.write_led_color(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(first) = self.led_paths.first() else {
            return Ok(());
        };
        if self.state.active_mode == 0 {
            self.sysfs.write_str(&first.join("enabled"), "0")?;
            return Ok(());
        }
        if !self.is_enabled_sysfs() {
            self.sysfs.write_str(&first.join("enabled"), "1")?;
        }
        let effect_idx = self.state.active_mode - 1;
        if let Some(effect) = self.effects.get(effect_idx) {
            self.sysfs.write_str(&first.join("effect"), effect)?;
            let active = &self.state.modes[self.state.active_mode];
            self.sysfs
                .write_str(&first.join("brightness_scale"), &active.brightness.to_string())?;
            self.sysfs
                .write_str(&first.join("delay"), &active.speed.to_string())?;
        }
        Ok(())
    }
}

pub fn detect_valve_steam_machine_with_sysfs(
    sysfs: &dyn SysfsTransport,
    make_transport: impl FnOnce() -> Box<dyn SysfsTransport>,
) -> Vec<Box<dyn RgbController>> {
    let Ok(entries) = sysfs.list_dir(Path::new(SYSFS_LEDS_PATH)) else {
        return Vec::new();
    };
    let mut led_paths: Vec<PathBuf> = entries
        .into_iter()
        .filter(|dir| {
            let s = dir.to_string_lossy();
            s.contains("valve-leds") || s.contains("steam")
        })
        .collect();
    if led_paths.is_empty() {
        return Vec::new();
    }
    // Sort descending by bracket index ([16] .. [0]) matching CompareLEDPaths.
    led_paths.sort_by(|a, b| get_valve_led_number(b).cmp(&get_valve_led_number(a)));

    vec![Box::new(ValveSteamMachineLinuxController::open(
        make_transport(),
        "Valve Steam Machine",
        led_paths,
    ))]
}

#[cfg(target_os = "linux")]
pub fn detect_valve_steam_machine() -> Vec<Box<dyn RgbController>> {
    let sysfs = NativeSysfsTransport;
    detect_valve_steam_machine_with_sysfs(&sysfs, || Box::new(NativeSysfsTransport))
}

#[cfg(not(target_os = "linux"))]
pub fn detect_valve_steam_machine() -> Vec<Box<dyn RgbController>> {
    // Windows uses PawnIO LedsValve.bin gated behind is_steam_machine_dmi()
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockSysfsTransport;

    #[test]
    fn valve_steam_machine_sorting_and_sysfs_effects() {
        let sysfs = MockSysfsTransport::new();
        for idx in [0, 2, 10] {
            let dir = Path::new(SYSFS_LEDS_PATH).join(format!("valve-leds[{idx}]"));
            sysfs.set_file(dir.join("multi_intensity"), "0 0 0");
            if idx == 10 {
                sysfs.set_file(dir.join("effect_index"), "patrol breath rainbow manual");
                sysfs.set_file(dir.join("effect"), "manual");
                sysfs.set_file(dir.join("brightness_scale"), "ff");
                sysfs.set_file(dir.join("delay"), "5");
                sysfs.set_file(dir.join("enabled"), "1");
            }
        }

        let mut ctrls =
            detect_valve_steam_machine_with_sysfs(&sysfs, || Box::new(sysfs.clone()));
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        // Highest index [10] sorted first
        assert_eq!(
            ctrl.state().location,
            "/sys/class/leds/valve-leds[10]"
        );
        assert_eq!(ctrl.state().modes[4].name, "Direct");
        assert_eq!(ctrl.state().active_mode, 4);

        ctrl.state_mut().set_led(0, RgbColor::from_rgb(100, 150, 200)).unwrap();
        ctrl.device_update_single_led(0).unwrap();

        ctrl.state_mut().active_mode = 0; // Disabled
        ctrl.device_update_mode().unwrap();

        let writes = sysfs.writes();
        assert_eq!(
            writes[0],
            (
                Path::new("/sys/class/leds/valve-leds[10]/multi_intensity").to_path_buf(),
                "100 150 200".into()
            )
        );
        assert_eq!(
            writes[1],
            (
                Path::new("/sys/class/leds/valve-leds[10]/enabled").to_path_buf(),
                "0".into()
            )
        );
        assert!(is_steam_machine_dmi("Valve", "Fremont"));
        assert!(!is_steam_machine_dmi("ASUS", "X670"));
    }
}
