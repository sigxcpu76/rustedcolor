use anyhow::{Context, Result, bail};
use rustedcolor_core::RgbColor;
use serde_json::Value;
use std::path::PathBuf;
use tracing::warn;

use crate::effect::{EffectParams, ZoneTarget};
use crate::effects::create_effect;

#[derive(Clone, Debug)]
pub struct LegacyEffectEntry {
    pub custom_name: String,
    pub class_name: String,
    pub params: EffectParams,
    pub targets: Vec<ZoneTarget>,
    pub select_all: bool,
    pub custom_settings: Option<Value>,
}

pub fn normalize_legacy_class_name(raw: &str) -> &str {
    match raw {
        "GIFPlayer" | "GifPlayer" => "GifPlayer",
        other => other,
    }
}

/// Parse an upstream OpenRGB `EffectSettings.json` document into RustedColor effect entries.
///
/// Accepts:
/// - `{ "version": <int>, "Effects": [ ... ] }`
/// - `{ "version": <int>, "EffectTabs": [ ... ] }`
/// - Bare JSON array `[ ... ]`
pub fn parse_legacy_effect_settings(raw: &str) -> Result<Vec<LegacyEffectEntry>> {
    let root: Value = serde_json::from_str(raw).context("Invalid EffectSettings.json")?;
    let items: &[Value] = match &root {
        Value::Array(arr) => arr.as_slice(),
        Value::Object(map) => {
            if let Some(arr) = map.get("Effects").and_then(|v| v.as_array()) {
                arr.as_slice()
            } else if let Some(arr) = map.get("EffectTabs").and_then(|v| v.as_array()) {
                arr.as_slice()
            } else {
                // Valid object (e.g. only `version`) with no saved effects yet.
                return Ok(Vec::new());
            }
        }
        _ => bail!("EffectSettings.json root must be a JSON object or array"),
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else {
            warn!("Skipping non-object entry in EffectSettings.json");
            continue;
        };

        let Some(raw_class) = obj.get("EffectClassName").and_then(|v| v.as_str()) else {
            warn!("Skipping legacy effect entry missing EffectClassName");
            continue;
        };

        if raw_class == "Shaders" {
            warn!(
                "Skipping legacy 'Shaders' effect: arbitrary GLSL/Qt OpenGL fragment shaders are intentionally omitted in rustedcolor-effects"
            );
            continue;
        }

        let class_name = normalize_legacy_class_name(raw_class).to_string();
        let Some(effect_impl) = create_effect(&class_name) else {
            warn!("Skipping unsupported legacy effect class '{raw_class}'");
            continue;
        };

        let mut params = EffectParams::default();
        if let Some(fps) = obj.get("FPS").and_then(|v| v.as_u64()) {
            params.fps = fps.clamp(1, 120) as u32;
        }
        if let Some(speed) = obj.get("Speed").and_then(|v| v.as_u64()) {
            params.speed = u32::try_from(speed).unwrap_or(u32::MAX);
        }
        if let Some(slider2) = obj.get("Slider2Val").and_then(|v| v.as_u64()) {
            params.slider2_val = u32::try_from(slider2).unwrap_or(u32::MAX);
        }
        if let Some(brightness) = obj.get("Brightness").and_then(|v| v.as_u64()) {
            params.brightness = brightness.min(100) as u32;
        }
        if let Some(temp) = obj.get("Temperature").and_then(|v| v.as_i64()) {
            params.temperature = temp.clamp(-100, 100) as i32;
        }
        if let Some(tint) = obj.get("Tint").and_then(|v| v.as_i64()) {
            params.tint = tint.clamp(-100, 100) as i32;
        }
        if let Some(random_colors) = obj.get("RandomColors").and_then(|v| v.as_bool()) {
            params.random_colors = random_colors;
        }
        if let Some(only_first) = obj.get("AllowOnlyFirst").and_then(|v| v.as_bool()) {
            params.only_first_color = only_first;
        }
        if let Some(auto_start) = obj.get("AutoStart").and_then(|v| v.as_bool()) {
            params.auto_start = auto_start;
        }
        if let Some(colors) = obj.get("UserColors").and_then(|v| v.as_array()) {
            params.user_colors = colors
                .iter()
                .filter_map(|c| c.as_u64().map(|raw| RgbColor::from_raw(raw as u32)))
                .collect();
        }

        let custom_settings = obj.get("CustomSettings").cloned();
        if let Some(file_name) = custom_settings
            .as_ref()
            .and_then(|cs| cs.get("fileName"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            params.gif_path = Some(PathBuf::from(file_name));
        }

        let mut targets = Vec::new();
        if let Some(zones) = obj.get("ControllerZones").and_then(|v| v.as_array()) {
            for z in zones {
                let Some(z_obj) = z.as_object() else {
                    continue;
                };
                let controller_name = z_obj
                    .get("name")
                    .or_else(|| z_obj.get("controller_name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let zone_idx = z_obj
                    .get("zone_idx")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as usize;
                let reverse = z_obj
                    .get("reverse")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !controller_name.is_empty() {
                    targets.push(ZoneTarget {
                        controller_name,
                        zone_idx,
                        reverse,
                    });
                }
            }
        }

        let select_all = obj
            .get("SelectAll")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(|| targets.is_empty());

        let custom_name = obj
            .get("CustomName")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| effect_impl.display_name().to_string());

        out.push(LegacyEffectEntry {
            custom_name,
            class_name,
            params,
            targets,
            select_all,
            custom_settings,
        });
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_effects_schema_gif_player_colors_zones_and_skips_shaders() {
        let fixture = r#"{
            "version": 2,
            "Effects": [
                {
                    "EffectClassName": "BreathingCircle",
                    "CustomName": "My Breathing Ring",
                    "FPS": 200,
                    "Speed": 75,
                    "Slider2Val": 33,
                    "Brightness": 80,
                    "Temperature": -25,
                    "Tint": 15,
                    "RandomColors": false,
                    "AllowOnlyFirst": true,
                    "AutoStart": true,
                    "UserColors": [255, 16711680],
                    "ControllerZones": [
                        { "name": "Razer Cobra", "zone_idx": 0, "reverse": true }
                    ]
                },
                {
                    "EffectClassName": "Shaders",
                    "CustomName": "GLSL Plasma",
                    "FPS": 60
                },
                {
                    "EffectClassName": "GIFPlayer",
                    "CustomName": "",
                    "FPS": 30,
                    "Speed": 50,
                    "CustomSettings": {
                        "fileName": "/tmp/nyan.gif",
                        "preserveAspectRatio": true
                    }
                },
                {
                    "EffectClassName": "RandomMarquee",
                    "CustomName": "Chaos Chase",
                    "SelectAll": true
                }
            ]
        }"#;

        let parsed = parse_legacy_effect_settings(fixture).expect("should parse fixture");
        assert_eq!(parsed.len(), 3, "Shaders must be skipped without aborting");

        let e0 = &parsed[0];
        assert_eq!(e0.class_name, "BreathingCircle");
        assert_eq!(e0.custom_name, "My Breathing Ring");
        assert_eq!(e0.params.fps, 120); // clamped
        assert_eq!(e0.params.speed, 75);
        assert_eq!(e0.params.slider2_val, 33);
        assert_eq!(e0.params.brightness, 80);
        assert_eq!(e0.params.temperature, -25);
        assert_eq!(e0.params.tint, 15);
        assert!(!e0.params.random_colors);
        assert!(e0.params.only_first_color);
        assert!(e0.params.auto_start);
        assert_eq!(
            e0.params.user_colors,
            vec![RgbColor::from_raw(255), RgbColor::from_raw(16711680)]
        );
        assert_eq!(e0.targets.len(), 1);
        assert_eq!(e0.targets[0].controller_name, "Razer Cobra");
        assert_eq!(e0.targets[0].zone_idx, 0);
        assert!(e0.targets[0].reverse);
        assert!(!e0.select_all);

        let e1 = &parsed[1];
        assert_eq!(e1.class_name, "GifPlayer");
        assert_eq!(e1.custom_name, "GIF Player");
        assert_eq!(e1.params.gif_path, Some(PathBuf::from("/tmp/nyan.gif")));
        assert_eq!(
            e1.custom_settings
                .as_ref()
                .and_then(|v| v.get("preserveAspectRatio"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(e1.select_all);

        let e2 = &parsed[2];
        assert_eq!(e2.class_name, "RandomMarquee");
        assert!(e2.select_all);
    }

    #[test]
    fn accepts_effect_tabs_and_bare_array() {
        let tabs_json = r#"{
            "version": 1,
            "EffectTabs": [
                { "EffectClassName": "RainbowWave", "CustomName": "Tab Wave" }
            ]
        }"#;
        let parsed_tabs = parse_legacy_effect_settings(tabs_json).unwrap();
        assert_eq!(parsed_tabs.len(), 1);
        assert_eq!(parsed_tabs[0].class_name, "RainbowWave");

        let bare_json = r#"[
            { "EffectClassName": "Breathing", "CustomName": "Bare Breath" }
        ]"#;
        let parsed_bare = parse_legacy_effect_settings(bare_json).unwrap();
        assert_eq!(parsed_bare.len(), 1);
        assert_eq!(parsed_bare[0].class_name, "Breathing");
    }

    #[test]
    fn effect_params_backward_compatible_without_gif_path() {
        let old_json = r#"{
            "fps": 60,
            "speed": 50,
            "slider2_val": 50,
            "brightness": 100,
            "temperature": 0,
            "tint": 0,
            "random_colors": false,
            "only_first_color": false,
            "user_colors": [16711680],
            "auto_start": true
        }"#;
        let params: EffectParams = serde_json::from_str(old_json).expect("backward compat");
        assert_eq!(params.gif_path, None);
        assert!(params.auto_start);
        assert_eq!(params.user_colors, vec![RgbColor::from_raw(16711680)]);
    }

    #[test]
    fn clamps_large_numeric_fields_before_casting() {
        let json = r#"[{
            "EffectClassName": "Breathing",
            "FPS": 4294967296,
            "Speed": 4294967300,
            "Slider2Val": 4294967300,
            "Brightness": 4294967296,
            "Temperature": -4294967296,
            "Tint": 4294967296
        }]"#;
        let parsed = parse_legacy_effect_settings(json).unwrap();
        assert_eq!(parsed.len(), 1);
        let p = &parsed[0].params;
        assert_eq!(p.fps, 120);
        assert_eq!(p.speed, u32::MAX);
        assert_eq!(p.slider2_val, u32::MAX);
        assert_eq!(p.brightness, 100);
        assert_eq!(p.temperature, -100);
        assert_eq!(p.tint, 100);
    }
}

