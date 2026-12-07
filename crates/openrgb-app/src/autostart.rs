use anyhow::Result;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AutostartConfig {
    pub enabled: bool,
    pub start_minimized: bool,
    pub start_server: bool,
    pub server_port: u16,
    pub profile: String,
    pub extra_args: String,
    pub current_exec: Option<String>,
}

impl Default for AutostartConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            start_minimized: true,
            start_server: false,
            server_port: 6742,
            profile: String::new(),
            extra_args: String::new(),
            current_exec: None,
        }
    }
}

impl AutostartConfig {
    pub fn build_args(&self) -> String {
        let mut parts = Vec::new();
        if self.start_minimized {
            parts.push("--startminimized".to_string());
        }
        if self.start_server {
            parts.push("--server".to_string());
            if self.server_port != 6742 {
                parts.push(format!("--server-port {}", self.server_port));
            }
        }
        if !self.profile.trim().is_empty() {
            parts.push(format!("--profile \"{}\"", self.profile.trim()));
        }
        if !self.extra_args.trim().is_empty() {
            parts.push(self.extra_args.trim().to_string());
        }
        parts.join(" ")
    }

    pub fn preview_exec(&self) -> String {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "rustedcolor".to_string());
        let args = self.build_args();
        if args.is_empty() {
            exe
        } else {
            format!("{} {}", exe, args)
        }
    }
}

pub fn autostart_desktop_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("rustedcolor.desktop")
}

pub fn is_autostart_enabled() -> bool {
    autostart_desktop_path().exists()
}

pub fn read_autostart_config() -> AutostartConfig {
    let path = autostart_desktop_path();
    let mut cfg = AutostartConfig::default();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return cfg;
    };
    cfg.enabled = true;
    if let Some(exec_line) = raw.lines().find_map(|l| l.strip_prefix("Exec=")) {
        cfg.current_exec = Some(exec_line.to_string());
        cfg.start_minimized = exec_line.contains("--startminimized");
        cfg.start_server = exec_line.contains("--server");
        if let Some(after) = exec_line.split("--profile ").nth(1) {
            let token = if let Some(rest) = after.strip_prefix('"') {
                rest.split('"').next().unwrap_or("")
            } else {
                after.split_whitespace().next().unwrap_or("")
            };
            cfg.profile = token.to_string();
        }
    }
    cfg
}

pub fn apply_autostart_config(cfg: &AutostartConfig) -> Result<Option<PathBuf>> {
    if !cfg.enabled {
        disable_autostart()?;
        return Ok(None);
    }
    let args = cfg.build_args();
    let path = enable_autostart(&args)?;
    Ok(Some(path))
}

pub fn enable_autostart(extra_args: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let path = autostart_desktop_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exec_line = if extra_args.trim().is_empty() {
        exe.display().to_string()
    } else {
        format!("{} {}", exe.display(), extra_args.trim())
    };
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=RustedColor\n\
         Comment=OpenRGB RGB lighting control in Rust\n\
         Exec={}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         X-GNOME-Autostart-enabled=true\n",
        exec_line
    );
    std::fs::write(&path, content)?;
    Ok(path)
}

pub fn disable_autostart() -> Result<()> {
    let path = autostart_desktop_path();
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}
