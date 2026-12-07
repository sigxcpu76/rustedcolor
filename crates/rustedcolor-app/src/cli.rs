use anyhow::Result;
use clap::Parser;
use rustedcolor_core::{ResourceManager, RgbColor};
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(name = "rustedcolor", version, about = "RustedColor — OpenRGB rewritten in Rust with embedded Effects & Hardware Sync")]
pub struct CliArgs {
    /// Launch GUI even when CLI flags are supplied
    #[arg(long)]
    pub gui: bool,

    /// Show and focus the existing RustedColor window if already running
    #[arg(long)]
    pub window: bool,

    /// Start GUI window minimized
    #[arg(long)]
    pub startminimized: bool,

    /// Check if XDG autostart entry is enabled
    #[arg(long = "autostart-check")]
    pub autostart_check: bool,

    /// Enable XDG autostart with optional extra arguments
    #[arg(long = "autostart-enable", num_args = 0..=1, default_missing_value = "--startminimized")]
    pub autostart_enable: Option<String>,

    /// Disable XDG autostart
    #[arg(long = "autostart-disable")]
    pub autostart_disable: bool,

    /// Start OpenRGB Network SDK server
    #[arg(long)]
    pub server: bool,

    /// SDK server bind host
    #[arg(long, default_value = "127.0.0.1")]
    pub server_host: String,

    /// SDK server bind port
    #[arg(long, default_value_t = 6742)]
    pub server_port: u16,

    /// Custom config directory (defaults to ~/.config/OpenRGB)
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Skip physical hardware detection
    #[arg(long)]
    pub nodetect: bool,

    /// Add a virtual 20-LED strip controller for testing
    #[arg(long)]
    pub virtual_device: bool,

    /// List detected RGB devices
    #[arg(short = 'l', long = "list-devices")]
    pub list_devices: bool,

    /// List detected RGB devices with full zone/mode details
    #[arg(long = "list-detailed")]
    pub list_detailed: bool,

    /// List saved profiles
    #[arg(long = "list-profiles")]
    pub list_profiles: bool,

    /// Target device index or name substring
    #[arg(short = 'd', long = "device")]
    pub device: Option<String>,

    /// Target zone index
    #[arg(short = 'z', long = "zone")]
    pub zone: Option<usize>,

    /// Set color (hex RRGGBB, #RRGGBB, or CSS name)
    #[arg(short = 'c', long = "color")]
    pub color: Option<String>,

    /// Set mode by name
    #[arg(short = 'm', long = "mode")]
    pub mode: Option<String>,

    /// Set mode brightness
    #[arg(short = 'b', long = "brightness")]
    pub brightness: Option<u32>,

    /// Set mode speed
    #[arg(short = 's', long = "speed")]
    pub speed: Option<u32>,

    /// Resize selected zone to N LEDs
    #[arg(long = "size")]
    pub size: Option<u32>,

    /// Load a saved profile by name
    #[arg(short = 'p', long = "profile")]
    pub profile: Option<String>,

    /// Save current state to a profile by name
    #[arg(long = "save-profile")]
    pub save_profile: Option<String>,

    /// Print Linux udev rules (60-openrgb.rules) to stdout and exit
    #[arg(long = "print-udev-rules")]
    pub print_udev_rules: bool,

    /// Write Linux udev rules (60-openrgb.rules) to a file and exit
    #[arg(long = "generate-udev-rules", value_name = "FILEPATH")]
    pub generate_udev_rules: Option<PathBuf>,
}

impl CliArgs {
    pub fn has_cli_actions(&self) -> bool {
        self.list_devices
            || self.list_detailed
            || self.list_profiles
            || self.color.is_some()
            || self.mode.is_some()
            || self.size.is_some()
            || self.profile.is_some()
            || self.save_profile.is_some()
            || self.autostart_check
            || self.autostart_enable.is_some()
            || self.autostart_disable
            || self.print_udev_rules
            || self.generate_udev_rules.is_some()
    }
}

pub fn write_udev_rules_file(rm: &ResourceManager, path: &std::path::Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, rm.generate_udev_rules())?;
    Ok(())
}

pub fn handle_udev_rules_cli(args: &CliArgs, rm: &ResourceManager) -> Result<bool> {
    if !args.print_udev_rules && args.generate_udev_rules.is_none() {
        return Ok(false);
    }
    if args.print_udev_rules {
        print!("{}", rm.generate_udev_rules());
    }
    if let Some(ref path) = args.generate_udev_rules {
        write_udev_rules_file(rm, path)?;
    }
    Ok(true)
}

pub fn run_cli_actions(args: &CliArgs, rm: &ResourceManager) -> Result<()> {
    let controllers = rm.controllers();

    if args.list_profiles {
        let profiles = rm.profiles.read().list_profiles();
        if profiles.is_empty() {
            println!("No profiles found.");
        } else {
            for p in profiles {
                println!("{}", p);
            }
        }
    }

    if args.list_devices || args.list_detailed {
        if controllers.is_empty() {
            println!("No RGB devices detected.");
        } else {
            for (idx, ctrl_arc) in controllers.iter().enumerate() {
                let ctrl = ctrl_arc.lock();
                let st = ctrl.state();
                println!("{}: {} ({}) [{}]", idx, st.name, st.device_type, st.location);
                if args.list_detailed {
                    println!("  Vendor: {}  Version: {}  Serial: {}", st.vendor, st.version, st.serial);
                    println!("  Modes ({}):", st.modes.len());
                    for (m_idx, m) in st.modes.iter().enumerate() {
                        let mark = if m_idx == st.active_mode { "*" } else { " " };
                        println!("   {} [{}] {}", mark, m_idx, m.name);
                    }
                    println!("  Zones ({}):", st.zones.len());
                    for (z_idx, z) in st.zones.iter().enumerate() {
                        println!(
                            "    [{}] {} ({:?}, {} LEDs, range {}..={})",
                            z_idx, z.name, z.zone_type, z.leds_count, z.leds_min, z.leds_max
                        );
                    }
                }
            }
        }
    }

    if let Some(ref profile_name) = args.profile {
        rm.profiles.write().load_profile(profile_name, &controllers)?;
        println!("Loaded profile '{}'", profile_name);
    }

    if args.color.is_some() || args.mode.is_some() || args.size.is_some() {
        let targets: Vec<usize> = match &args.device {
            Some(sel) => {
                if let Ok(idx) = sel.parse::<usize>() {
                    if idx < controllers.len() { vec![idx] } else { vec![] }
                } else {
                    let needle = sel.to_ascii_lowercase();
                    controllers
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| c.lock().state().name.to_ascii_lowercase().contains(&needle))
                        .map(|(i, _)| i)
                        .collect()
                }
            }
            None => (0..controllers.len()).collect(),
        };

        for idx in targets {
            let mut ctrl = controllers[idx].lock();

            if let (Some(z_idx), Some(sz)) = (args.zone, args.size) {
                ctrl.resize_zone(z_idx, sz)?;
                drop(ctrl);
                let _ = rm.save_zone_sizes();
                ctrl = controllers[idx].lock();
            }

            if let Some(ref mode_name) = args.mode {
                if let Some(m_idx) = ctrl.state().find_mode_index(mode_name) {
                    ctrl.state_mut().active_mode = m_idx;
                    if let Some(b) = args.brightness {
                        ctrl.state_mut().modes[m_idx].brightness = b;
                    }
                    if let Some(s) = args.speed {
                        ctrl.state_mut().modes[m_idx].speed = s;
                    }
                    ctrl.device_update_mode()?;
                } else {
                    eprintln!("Mode '{}' not found on '{}'", mode_name, ctrl.state().name);
                }
            }

            if let Some(ref color_str) = args.color {
                let Some(color) = RgbColor::parse(color_str) else {
                    anyhow::bail!("invalid color '{}'", color_str);
                };
                if let Some(z_idx) = args.zone {
                    ctrl.state_mut().set_zone_leds(z_idx, color)?;
                    ctrl.device_update_zone_leds(z_idx)?;
                } else {
                    ctrl.state_mut().set_all_leds(color);
                    ctrl.device_update_leds()?;
                }
            }
        }
    }

    if let Some(ref save_name) = args.save_profile {
        let path = rm.profiles.write().save_profile(save_name, &controllers)?;
        println!("Saved profile '{}' to {}", save_name, path.display());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn udev_flags_parse_and_trigger_has_cli_actions() {
        let print_args = CliArgs::try_parse_from(["rustedcolor", "--print-udev-rules"]).unwrap();
        assert!(print_args.print_udev_rules);
        assert!(print_args.generate_udev_rules.is_none());
        assert!(print_args.has_cli_actions());

        let gen_args = CliArgs::try_parse_from([
            "rustedcolor",
            "--generate-udev-rules",
            "/tmp/60-openrgb.rules",
        ])
        .unwrap();
        assert!(!gen_args.print_udev_rules);
        assert_eq!(
            gen_args.generate_udev_rules,
            Some(PathBuf::from("/tmp/60-openrgb.rules"))
        );
        assert!(gen_args.has_cli_actions());

        let plain_args = CliArgs::try_parse_from(["rustedcolor"]).unwrap();
        assert!(!plain_args.has_cli_actions());
    }

    #[test]
    fn generate_udev_rules_writes_registered_devices_without_detection() {
        let dir = std::env::temp_dir().join(format!(
            "rustedcolor_cli_udev_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let out_path = dir.join("nested").join("60-openrgb.rules");

        let args = CliArgs::try_parse_from([
            "rustedcolor",
            "--generate-udev-rules",
            out_path.to_str().unwrap(),
        ])
        .unwrap();

        let rm = ResourceManager::new(Some(dir.clone()));
        rustedcolor_controllers::register_all_detectors(&rm);

        let handled = handle_udev_rules_cli(&args, &rm).unwrap();
        assert!(handled);
        assert_eq!(rm.controller_count(), 0);

        let rules = std::fs::read_to_string(&out_path).unwrap();
        assert!(rules.contains("KERNEL==\"i2c-[0-99]*\", TAG+=\"uaccess\""));
        assert!(rules.contains("ATTRS{idVendor}==\"1532\", ATTRS{idProduct}==\"00a3\""));
        assert!(rules.contains("ATTRS{idVendor}==\"048d\", ATTRS{idProduct}==\"5711\""));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
