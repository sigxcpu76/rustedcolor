use anyhow::{Result, bail};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{info, warn};

use crate::color::RgbColor;
use crate::controller::RgbController;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedProfile {
    pub profile_name: String,
    pub profile_version: u32,
    pub controllers: Vec<SavedController>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedController {
    pub name: String,
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub serial: String,
    pub active_mode: usize,
    #[serde(default)]
    pub zone_sizes: Vec<u32>,
    pub colors: Vec<RgbColor>,
}

/// Manages OpenRGB profiles under `<config_dir>/profiles/*.json`.
#[derive(Clone, Debug)]
pub struct ProfileManager {
    profiles_dir: PathBuf,
    active_profile: Option<String>,
}

impl ProfileManager {
    pub fn new(config_dir: &Path) -> Self {
        let profiles_dir = config_dir.join("profiles");
        Self {
            profiles_dir,
            active_profile: None,
        }
    }

    pub fn active_profile(&self) -> Option<&str> {
        self.active_profile.as_deref()
    }

    pub fn list_profiles(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.profiles_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json")
                    && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    names.push(stem.to_string());
                }
            }
        }
        names.sort();
        names
    }

    pub fn save_profile(
        &mut self,
        name: &str,
        controllers: &[Arc<Mutex<Box<dyn RgbController>>>],
    ) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.profiles_dir)?;
        let saved: Vec<SavedController> = controllers
            .iter()
            .map(|c| {
                let guard = c.lock();
                let st = guard.state();
                SavedController {
                    name: st.name.clone(),
                    vendor: st.vendor.clone(),
                    location: st.location.clone(),
                    serial: st.serial.clone(),
                    active_mode: st.active_mode,
                    zone_sizes: st.zones.iter().map(|z| z.leds_count).collect(),
                    colors: st.colors.clone(),
                }
            })
            .collect();

        let profile = SavedProfile {
            profile_name: name.to_string(),
            profile_version: 6,
            controllers: saved,
        };
        let path = self.profiles_dir.join(format!("{}.json", name));
        let json = serde_json::to_string_pretty(&profile)?;
        std::fs::write(&path, json)?;
        self.active_profile = Some(name.to_string());
        info!("Saved profile '{}' to {}", name, path.display());
        Ok(path)
    }

    pub fn load_profile(
        &mut self,
        name: &str,
        controllers: &[Arc<Mutex<Box<dyn RgbController>>>],
    ) -> Result<()> {
        let path = self.profiles_dir.join(format!("{}.json", name));
        if !path.exists() {
            bail!("profile '{}' not found at {}", name, path.display());
        }
        let raw = std::fs::read_to_string(&path)?;
        let val: serde_json::Value = serde_json::from_str(&raw)?;
        let Some(saved_list) = val.get("controllers").and_then(|v| v.as_array()) else {
            bail!("invalid profile JSON: missing 'controllers'");
        };

        for saved in saved_list {
            let saved_name = saved.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let Some(ctrl_arc) = controllers
                .iter()
                .find(|c| c.lock().state().name == saved_name)
            else {
                continue;
            };
            let mut ctrl = ctrl_arc.lock();
            // Resize zones if specified in our format or C++ OpenRGB format.
            if let Some(sizes) = saved.get("zone_sizes").and_then(|v| v.as_array()) {
                for (z_idx, sz) in sizes.iter().enumerate() {
                    if let Some(n) = sz.as_u64() {
                        let _ = ctrl.resize_zone(z_idx, n as u32);
                    }
                }
            } else if let Some(zones) = saved.get("zones").and_then(|v| v.as_array()) {
                for (z_idx, z) in zones.iter().enumerate() {
                    if let Some(n) = z.get("leds_count").and_then(|v| v.as_u64()) {
                        let _ = ctrl.resize_zone(z_idx, n as u32);
                    }
                }
            }

            if let Some(mode_idx) = saved.get("active_mode").and_then(|v| v.as_u64()) {
                let idx = mode_idx as usize;
                if idx < ctrl.state().modes.len() {
                    ctrl.state_mut().active_mode = idx;
                }
            }

            if let Some(colors_arr) = saved.get("colors").and_then(|v| v.as_array()) {
                let parsed: Vec<RgbColor> = colors_arr
                    .iter()
                    .filter_map(|v| v.as_u64().map(|n| RgbColor::from_raw(n as u32)))
                    .collect();
                let st = ctrl.state_mut();
                let len = parsed.len().min(st.colors.len());
                st.colors[..len].copy_from_slice(&parsed[..len]);
            }

            if let Err(e) = ctrl.device_update_mode() {
                warn!("Failed to update mode for '{}': {e}", saved_name);
            }
            if let Err(e) = ctrl.device_update_leds() {
                warn!("Failed to update LEDs for '{}': {e}", saved_name);
            }
        }

        self.active_profile = Some(name.to_string());
        info!("Loaded profile '{}'", name);
        Ok(())
    }

    pub fn delete_profile(&mut self, name: &str) -> Result<()> {
        let path = self.profiles_dir.join(format!("{}.json", name));
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
        if self.active_profile.as_deref() == Some(name) {
            self.active_profile = None;
        }
        Ok(())
    }
}
