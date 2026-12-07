use anyhow::Result;
use std::path::PathBuf;

pub fn autostart_desktop_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("openrgb-rs.desktop")
}

pub fn is_autostart_enabled() -> bool {
    autostart_desktop_path().exists()
}

pub fn enable_autostart(extra_args: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let path = autostart_desktop_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exec_line = if extra_args.trim().is_empty() {
        format!("{} --startminimized", exe.display())
    } else {
        format!("{} {}", exe.display(), extra_args.trim())
    };
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=OpenRGB (Rust)\n\
         Comment=OpenRGB RGB lighting control\n\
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
