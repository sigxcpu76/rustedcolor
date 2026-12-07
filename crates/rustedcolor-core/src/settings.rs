use anyhow::Result;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tracing::warn;

/// Manages OpenRGB JSON settings (`~/.config/OpenRGB/OpenRGB.json`),
/// preserving unknown keys from the C++ OpenRGB config.
#[derive(Clone, Debug)]
pub struct SettingsManager {
    config_dir: PathBuf,
    settings_path: PathBuf,
    data: Map<String, Value>,
}

impl SettingsManager {
    pub fn default_config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OpenRGB")
    }

    pub fn load(config_dir: Option<PathBuf>) -> Self {
        let dir = config_dir.unwrap_or_else(Self::default_config_dir);
        let path = dir.join("OpenRGB.json");
        let data = if path.exists() {
            match std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            {
                Some(Value::Object(map)) => map,
                _ => {
                    warn!("Failed to parse {}, using empty settings", path.display());
                    Map::new()
                }
            }
        } else {
            Map::new()
        };
        Self {
            config_dir: dir,
            settings_path: path,
            data,
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn plugins_settings_dir(&self) -> PathBuf {
        self.config_dir.join("plugins").join("settings")
    }

    pub fn get_section(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    pub fn set_section(&mut self, key: impl Into<String>, value: Value) {
        self.data.insert(key.into(), value);
    }

    /// Check whether a detector is enabled under `"Detectors" -> "detectors" -> <name>`
    /// in `OpenRGB.json`. Defaults to `true` when absent.
    pub fn is_detector_enabled(&self, name: &str) -> bool {
        self.data
            .get("Detectors")
            .and_then(|d| d.get("detectors"))
            .and_then(|m| m.get(name))
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.settings_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&Value::Object(self.data.clone()))?;
        std::fs::write(&self.settings_path, json)?;
        Ok(())
    }

    pub fn zone_sizes_path(&self) -> PathBuf {
        self.config_dir.join("rust_zone_sizes.json")
    }

    /// Load saved zone LED counts (`controller_name -> (zone_name -> leds_count)`).
    /// Falls back to importing from C++ OpenRGB's `Configuration.json` if `rust_zone_sizes.json` does not exist yet.
    pub fn load_zone_sizes(&self) -> HashMap<String, HashMap<String, u32>> {
        let rust_path = self.zone_sizes_path();
        if rust_path.exists()
            && let Ok(raw) = std::fs::read_to_string(&rust_path)
            && let Ok(map) = serde_json::from_str::<HashMap<String, HashMap<String, u32>>>(&raw)
        {
            return map;
        }

        // Import from C++ OpenRGB Configuration.json if present
        let mut imported: HashMap<String, HashMap<String, u32>> = HashMap::new();
        let legacy_path = self.config_dir.join("Configuration.json");
        if let Ok(raw) = std::fs::read_to_string(&legacy_path)
            && let Ok(val) = serde_json::from_str::<Value>(&raw)
            && let Some(controllers) = val.get("controllers").and_then(|v| v.as_array())
        {
            for ctrl in controllers {
                let Some(cname) = ctrl.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Some(zones) = ctrl.get("zones").and_then(|v| v.as_array()) else {
                    continue;
                };
                let entry = imported.entry(cname.to_string()).or_default();
                for z in zones {
                    if let (Some(zname), Some(cnt)) = (
                        z.get("name").and_then(|v| v.as_str()),
                        z.get("leds_count").and_then(|v| v.as_u64()),
                    ) {
                        entry.insert(zname.to_string(), cnt as u32);
                    }
                }
            }
        }
        imported
    }

    pub fn save_zone_sizes(&self, sizes: &HashMap<String, HashMap<String, u32>>) -> Result<()> {
        let path = self.zone_sizes_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, serde_json::to_string_pretty(sizes)?)?;
        Ok(())
    }
}
