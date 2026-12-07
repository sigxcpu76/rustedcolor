use anyhow::Result;
#[cfg(target_os = "linux")]
use rustedcolor_core::NativeSysfsTransport;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, SysfsTransport, Zone, ZoneType,
};
use std::path::{Path, PathBuf};

pub const DEVICETREE_MODEL_PATH: &str = "/sys/firmware/devicetree/base/model";
pub const SYSFS_LEDS_PATH: &str = "/sys/class/leds";

#[derive(Copy, Clone, Debug)]
struct ChannelOrder {
    r: usize,
    g: usize,
    b: usize,
}

impl Default for ChannelOrder {
    fn default() -> Self {
        Self { r: 0, g: 1, b: 2 }
    }
}

pub struct RetroidAynController {
    sysfs: Box<dyn SysfsTransport>,
    led_paths: Vec<PathBuf>,
    channel_orders: Vec<ChannelOrder>,
    state: ControllerState,
}

impl RetroidAynController {
    pub fn open(
        sysfs: Box<dyn SysfsTransport>,
        dev_name: impl Into<String>,
        led_paths: Vec<PathBuf>,
    ) -> Self {
        let mut channel_orders = Vec::with_capacity(led_paths.len());
        for p in &led_paths {
            channel_orders.push(read_channel_order(&*sysfs, p));
        }

        let max_brightness = led_paths
            .first()
            .and_then(|p| sysfs.read_to_string(&p.join("max_brightness")).ok())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(255);
        let cur_brightness = led_paths
            .first()
            .and_then(|p| sysfs.read_to_string(&p.join("brightness")).ok())
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(max_brightness);

        let led_count = led_paths.len() as u32;
        let left_count = led_count / 2;
        let right_count = led_count - left_count;

        let leds: Vec<Led> = (0..led_count)
            .map(|i| Led {
                name: format!("LED {}", i + 1),
                value: i,
            })
            .collect();

        let location = led_paths
            .first()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        let mut state = ControllerState {
            name: dev_name.into(),
            vendor: "Retroid/AYN".into(),
            description: "Retroid/AYN RGB LED Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Gamepad,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: max_brightness,
                brightness: cur_brightness,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![
                Zone {
                    name: "Left Stick".into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: left_count,
                    leds_min: left_count,
                    leds_max: left_count,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                },
                Zone {
                    name: "Right Stick".into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: right_count,
                    leds_min: right_count,
                    leds_max: right_count,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                },
            ],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        for (idx, path) in led_paths.iter().enumerate() {
            if let Some(c) = read_led_color(&*sysfs, path, channel_orders[idx]) {
                state.colors[idx] = c;
            }
        }

        Self {
            sysfs,
            led_paths,
            channel_orders,
            state,
        }
    }

    fn write_led_color(&self, idx: usize) -> Result<()> {
        let Some(path) = self.led_paths.get(idx) else {
            return Ok(());
        };
        let c = self.state.colors.get(idx).copied().unwrap_or(RgbColor::BLACK);
        let order = self.channel_orders[idx];
        let mut ordered = [0u8; 3];
        ordered[order.r] = c.r();
        ordered[order.g] = c.g();
        ordered[order.b] = c.b();
        let payload = format!("{} {} {}", ordered[0], ordered[1], ordered[2]);
        self.sysfs.write_str(&path.join("multi_intensity"), &payload)
    }
}

fn read_channel_order(sysfs: &dyn SysfsTransport, led_path: &Path) -> ChannelOrder {
    let mut order = ChannelOrder::default();
    let Ok(raw) = sysfs.read_to_string(&led_path.join("multi_index")) else {
        return order;
    };
    for (idx, tok) in raw.split_whitespace().enumerate().take(3) {
        match tok {
            "red" => order.r = idx,
            "green" => order.g = idx,
            "blue" => order.b = idx,
            _ => {}
        }
    }
    order
}

fn read_led_color(
    sysfs: &dyn SysfsTransport,
    led_path: &Path,
    order: ChannelOrder,
) -> Option<RgbColor> {
    let raw = sysfs.read_to_string(&led_path.join("multi_intensity")).ok()?;
    let vals: Vec<u8> = raw
        .split_whitespace()
        .filter_map(|t| t.parse::<u8>().ok())
        .collect();
    if vals.len() >= 3 {
        Some(RgbColor::from_rgb(
            vals[order.r],
            vals[order.g],
            vals[order.b],
        ))
    } else {
        None
    }
}

impl RgbController for RetroidAynController {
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

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let Some(z) = self.state.zones.get(zone_idx).cloned() else {
            return Ok(());
        };
        for idx in z.start_idx..z.start_idx + z.leds_count as usize {
            self.write_led_color(idx)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.write_led_color(led_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let brightness = self.state.modes[self.state.active_mode]
            .brightness
            .to_string();
        for path in &self.led_paths {
            self.sysfs
                .write_str(&path.join("brightness"), &brightness)?;
        }
        Ok(())
    }
}

pub fn is_retroid_or_ayn_model(model: &str) -> bool {
    let cleaned = model.trim_matches('\0').to_ascii_lowercase();
    !cleaned.is_empty() && (cleaned.contains("retroid") || cleaned.contains("ayn"))
}

pub fn detect_retroid_ayn_with_sysfs(
    sysfs: &dyn SysfsTransport,
    make_transport: impl FnOnce() -> Box<dyn SysfsTransport>,
) -> Vec<Box<dyn RgbController>> {
    let Ok(raw_model) = sysfs.read_to_string(Path::new(DEVICETREE_MODEL_PATH)) else {
        return Vec::new();
    };
    let model = raw_model.trim_matches('\0').trim().to_string();
    if !is_retroid_or_ayn_model(&model) {
        return Vec::new();
    }

    let Ok(entries) = sysfs.list_dir(Path::new(SYSFS_LEDS_PATH)) else {
        return Vec::new();
    };

    let mut led_paths: Vec<PathBuf> = entries
        .into_iter()
        .filter(|dir| {
            let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
            (name.starts_with("rgb:") || name.starts_with("l:") || name.starts_with("r:"))
                && sysfs.exists(&dir.join("multi_intensity"))
        })
        .collect();
    led_paths.sort();

    if led_paths.is_empty() {
        return Vec::new();
    }

    vec![Box::new(RetroidAynController::open(
        make_transport(),
        model,
        led_paths,
    ))]
}

#[cfg(target_os = "linux")]
pub fn detect_retroid_ayn() -> Vec<Box<dyn RgbController>> {
    let sysfs = NativeSysfsTransport;
    detect_retroid_ayn_with_sysfs(&sysfs, || Box::new(NativeSysfsTransport))
}

#[cfg(not(target_os = "linux"))]
pub fn detect_retroid_ayn() -> Vec<Box<dyn RgbController>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockSysfsTransport;

    #[test]
    fn retroid_ayn_sysfs_channel_order_and_zones() {
        let sysfs = MockSysfsTransport::new();
        sysfs.set_file(DEVICETREE_MODEL_PATH, "AYN Odin2\0");
        for name in ["rgb:l1", "rgb:l2", "rgb:r1", "rgb:r2"] {
            let dir = Path::new(SYSFS_LEDS_PATH).join(name);
            sysfs.set_file(dir.join("multi_intensity"), "0 0 0");
            sysfs.set_file(dir.join("multi_index"), "blue green red");
            sysfs.set_file(dir.join("brightness"), "128");
            sysfs.set_file(dir.join("max_brightness"), "255");
        }

        let mut ctrls = detect_retroid_ayn_with_sysfs(&sysfs, || Box::new(sysfs.clone()));
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().name, "AYN Odin2");
        assert_eq!(ctrl.state().zones.len(), 2);
        assert_eq!(ctrl.state().zones[0].leds_count, 2);
        assert_eq!(ctrl.state().zones[1].leds_count, 2);

        ctrl.state_mut().set_led(0, RgbColor::from_rgb(10, 20, 30)).unwrap();
        ctrl.device_update_single_led(0).unwrap();

        let writes = sysfs.writes();
        // multi_index = "blue green red", so (10,20,30) is written as "30 20 10"
        assert_eq!(
            writes[0],
            (
                Path::new("/sys/class/leds/rgb:l1/multi_intensity").to_path_buf(),
                "30 20 10".into()
            )
        );
    }
}
