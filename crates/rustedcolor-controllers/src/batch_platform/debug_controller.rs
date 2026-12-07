use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, MatrixMap, Mode, ModeColorMode, ModeFlags,
    RgbController, SettingsManager, Zone, ZoneType,
};

const NA: u32 = u32::MAX;

const DEBUG_KEYBOARD_UNDERGLOW_MAP: [u32; 30] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, //
    10, 11, 12, 13, 14, 15, 16, 17, 18, 19, //
    20, 21, 22, 23, 24, 25, 26, 27, 28, 29, //
];

#[derive(Clone, Debug)]
pub struct DebugPresetConfig {
    pub device_type: String,
    pub name: String,
    pub single: bool,
    pub linear: bool,
    pub resizable: bool,
    pub keyboard: bool,
    pub underglow: bool,
}

#[derive(Clone, Debug)]
pub struct DebugCustomZoneConfig {
    pub name: String,
    pub zone_type: ZoneType,
    pub leds_min: u32,
    pub leds_max: u32,
    pub leds_count: u32,
    pub matrix_map: Option<MatrixMap>,
    pub custom_labels: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub struct DebugCustomConfig {
    pub name: String,
    pub device_type: DeviceType,
    pub description: String,
    pub location: String,
    pub version: String,
    pub serial: String,
    pub zones: Vec<DebugCustomZoneConfig>,
}

/// Standard 6x21 ANSI full-size keyboard matrix (104 keys) for `zone_keyboard`.
fn build_default_keyboard_zone() -> (Zone, Vec<Led>) {
    const ROWS: u32 = 6;
    const COLS: u32 = 21;
    let key_names: &[&str] = &[
        "Key: Escape", "Key: F1", "Key: F2", "Key: F3", "Key: F4", "Key: F5", "Key: F6", "Key: F7",
        "Key: F8", "Key: F9", "Key: F10", "Key: F11", "Key: F12", "Key: Print Screen", "Key: Scroll Lock",
        "Key: Pause/Break",
        "Key: `", "Key: 1", "Key: 2", "Key: 3", "Key: 4", "Key: 5", "Key: 6", "Key: 7", "Key: 8",
        "Key: 9", "Key: 0", "Key: -", "Key: =", "Key: Backspace", "Key: Insert", "Key: Home",
        "Key: Page Up", "Key: Num Lock", "Key: Number Pad /", "Key: Number Pad *", "Key: Number Pad -",
        "Key: Tab", "Key: Q", "Key: W", "Key: E", "Key: R", "Key: T", "Key: Y", "Key: U", "Key: I",
        "Key: O", "Key: P", "Key: [", "Key: ]", "Key: \\ (ANSI)", "Key: Delete", "Key: End",
        "Key: Page Down", "Key: Number Pad 7", "Key: Number Pad 8", "Key: Number Pad 9",
        "Key: Number Pad +",
        "Key: Caps Lock", "Key: A", "Key: S", "Key: D", "Key: F", "Key: G", "Key: H", "Key: J",
        "Key: K", "Key: L", "Key: ;", "Key: '", "Key: Enter", "Key: Number Pad 4",
        "Key: Number Pad 5", "Key: Number Pad 6",
        "Key: Left Shift", "Key: Z", "Key: X", "Key: C", "Key: V", "Key: B", "Key: N", "Key: M",
        "Key: ,", "Key: .", "Key: /", "Key: Right Shift", "Key: Up Arrow", "Key: Number Pad 1",
        "Key: Number Pad 2", "Key: Number Pad 3", "Key: Number Pad Enter",
        "Key: Left Control", "Key: Left Windows", "Key: Left Alt", "Key: Space", "Key: Right Alt",
        "Key: Right Fn", "Key: Menu", "Key: Right Control", "Key: Left Arrow", "Key: Down Arrow",
        "Key: Right Arrow", "Key: Number Pad 0", "Key: Number Pad .",
    ];

    let mut map = vec![NA; (ROWS * COLS) as usize];
    #[rustfmt::skip]
    let positions: &[(u32, u32)] = &[
        (0,0),(0,2),(0,3),(0,4),(0,5),(0,6),(0,7),(0,8),(0,9),(0,10),(0,11),(0,12),(0,13),(0,14),(0,15),(0,16),
        (1,0),(1,1),(1,2),(1,3),(1,4),(1,5),(1,6),(1,7),(1,8),(1,9),(1,10),(1,11),(1,12),(1,13),(1,14),(1,15),(1,16),(1,17),(1,18),(1,19),(1,20),
        (2,0),(2,1),(2,2),(2,3),(2,4),(2,5),(2,6),(2,7),(2,8),(2,9),(2,10),(2,11),(2,12),(2,13),(2,14),(2,15),(2,16),(2,17),(2,18),(2,19),(2,20),
        (3,0),(3,1),(3,2),(3,3),(3,4),(3,5),(3,6),(3,7),(3,8),(3,9),(3,10),(3,11),(3,13),(3,17),(3,18),(3,19),
        (4,0),(4,2),(4,3),(4,4),(4,5),(4,6),(4,7),(4,8),(4,9),(4,10),(4,11),(4,13),(4,15),(4,17),(4,18),(4,19),(4,20),
        (5,0),(5,1),(5,2),(5,6),(5,10),(5,11),(5,12),(5,13),(5,14),(5,15),(5,16),(5,18),(5,19),
    ];

    let mut leds = Vec::with_capacity(positions.len());
    for (idx, &(r, c)) in positions.iter().enumerate() {
        map[(r * COLS + c) as usize] = idx as u32;
        leds.push(Led {
            name: key_names[idx].to_string(),
            value: idx as u32,
        });
    }

    let zone = Zone {
        name: "Keyboard Zone".into(),
        zone_type: ZoneType::Matrix,
        start_idx: 0,
        leds_count: leds.len() as u32,
        leds_min: leds.len() as u32,
        leds_max: leds.len() as u32,
        matrix_map: Some(MatrixMap {
            height: ROWS,
            width: COLS,
            map,
        }),
        segments: Vec::new(),
        flags: 0,
    };
    (zone, leds)
}

fn parse_device_type(s: &str) -> DeviceType {
    match s {
        "motherboard" => DeviceType::Motherboard,
        "dram" => DeviceType::Dram,
        "gpu" => DeviceType::Gpu,
        "cooler" => DeviceType::Cooler,
        "led_strip" | "argb" => DeviceType::LedStrip,
        "keyboard" => DeviceType::Keyboard,
        "mouse" => DeviceType::Mouse,
        "mousemat" => DeviceType::Mousemat,
        "headset" => DeviceType::Headset,
        "headset_stand" => DeviceType::HeadsetStand,
        "gamepad" => DeviceType::Gamepad,
        "light" => DeviceType::Light,
        "speaker" => DeviceType::Speaker,
        _ => DeviceType::Unknown,
    }
}

pub struct DebugController {
    state: ControllerState,
}

impl DebugController {
    pub fn from_preset(cfg: &DebugPresetConfig) -> Self {
        let (default_name, device_type) = match cfg.device_type.as_str() {
            "motherboard" => ("Debug Motherboard", DeviceType::Motherboard),
            "dram" => ("Debug DRAM", DeviceType::Dram),
            "gpu" => ("Debug GPU", DeviceType::Gpu),
            "keyboard" => ("Debug Keyboard", DeviceType::Keyboard),
            "mouse" => ("Debug Mouse", DeviceType::Mouse),
            "argb" => ("Debug ARGB Controller", DeviceType::LedStrip),
            _ => ("Debug Device", DeviceType::Keyboard),
        };

        let name = if cfg.name.is_empty() {
            default_name.to_string()
        } else {
            cfg.name.clone()
        };

        let mut zones = Vec::new();
        let mut leds = Vec::new();

        if cfg.single {
            zones.push(Zone {
                name: "Single Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            leds.push(Led {
                name: "Single LED".into(),
                value: 0,
            });
        }

        if cfg.linear {
            zones.push(Zone {
                name: "Linear Zone".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 10,
                leds_min: 10,
                leds_max: 10,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            for i in 0..10 {
                leds.push(Led {
                    name: format!("Linear LED {i}"),
                    value: i,
                });
            }
        }

        if cfg.keyboard {
            let (kb_zone, kb_leds) = build_default_keyboard_zone();
            zones.push(kb_zone);
            leds.extend(kb_leds);
        }

        if cfg.underglow {
            zones.push(Zone {
                name: "Underglow Zone".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: 30,
                leds_min: 30,
                leds_max: 30,
                matrix_map: Some(MatrixMap {
                    height: 3,
                    width: 10,
                    map: DEBUG_KEYBOARD_UNDERGLOW_MAP.to_vec(),
                }),
                segments: Vec::new(),
                flags: 0,
            });
            for i in 0..30 {
                leds.push(Led {
                    name: format!("Underglow LED {i}"),
                    value: i,
                });
            }
        }

        if cfg.resizable {
            zones.push(Zone {
                name: "Resizable Zone".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 0,
                leds_min: 0,
                leds_max: 100,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let mut state = ControllerState {
            name,
            vendor: format!("{default_name} Vendor String"),
            description: format!("{default_name} Device"),
            version: format!("{default_name} Version String"),
            serial: format!("{default_name} Serial String"),
            location: format!("{default_name} Location String"),
            device_type,
            flags: ControllerFlags::VIRTUAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Self { state }
    }

    pub fn from_custom(cfg: DebugCustomConfig) -> Self {
        let mut zones = Vec::with_capacity(cfg.zones.len());
        let mut leds = Vec::new();

        for (zone_idx, z) in cfg.zones.into_iter().enumerate() {
            let valid_labels = z
                .custom_labels
                .filter(|lbls| lbls.len() == z.leds_count as usize && z.leds_min == z.leds_max);
            for led_id in 0..z.leds_count as usize {
                let led_name = valid_labels
                    .as_ref()
                    .and_then(|lbls| lbls.get(led_id))
                    .cloned()
                    .unwrap_or_else(|| format!("Custom LED. Zone {zone_idx}, LED {led_id}"));
                leds.push(Led {
                    name: led_name,
                    value: led_id as u32,
                });
            }
            zones.push(Zone {
                name: z.name,
                zone_type: z.zone_type,
                start_idx: 0,
                leds_count: z.leds_count,
                leds_min: z.leds_min,
                leds_max: z.leds_max,
                matrix_map: z.matrix_map,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let mut state = ControllerState {
            name: cfg.name,
            vendor: String::new(),
            description: cfg.description,
            version: cfg.version,
            serial: cfg.serial,
            location: cfg.location,
            device_type: cfg.device_type,
            flags: ControllerFlags::VIRTUAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();
        Self { state }
    }
}

impl RgbController for DebugController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_debug_controllers(settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let Some(debug_settings) = settings.get_section("DebugDevices") else {
        return found;
    };

    if let Some(devices) = debug_settings.get("devices").and_then(|v| v.as_array()) {
        for dev in devices {
            let cfg = DebugPresetConfig {
                device_type: dev
                    .get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("keyboard")
                    .to_string(),
                name: dev
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                single: dev.get("single").and_then(|v| v.as_bool()).unwrap_or(true),
                linear: dev.get("linear").and_then(|v| v.as_bool()).unwrap_or(true),
                resizable: dev
                    .get("resizable")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                keyboard: dev
                    .get("keyboard")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                underglow: dev
                    .get("underglow")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            };
            found.push(Box::new(DebugController::from_preset(&cfg)));
        }
    }

    if let Some(customs) = debug_settings.get("CustomDevices").and_then(|v| v.as_array()) {
        for custom in customs {
            let required = [
                "DeviceName",
                "DeviceType",
                "DeviceDescription",
                "DeviceLocation",
                "DeviceVersion",
                "DeviceSerial",
                "DeviceZones",
            ];
            if required.iter().any(|k| custom.get(*k).is_none()) {
                continue;
            }
            let Some(zone_arr) = custom.get("DeviceZones").and_then(|v| v.as_array()) else {
                continue;
            };

            let mut parsed_zones = Vec::new();
            for zj in zone_arr {
                let (Some(zname), Some(ztype_str), Some(leds_min), Some(leds_max), Some(leds_count)) = (
                    zj.get("name").and_then(|v| v.as_str()),
                    zj.get("type").and_then(|v| v.as_str()),
                    zj.get("leds_min").and_then(|v| v.as_u64()),
                    zj.get("leds_max").and_then(|v| v.as_u64()),
                    zj.get("leds_count").and_then(|v| v.as_u64()),
                ) else {
                    continue;
                };

                let zone_type = match ztype_str {
                    "linear" => ZoneType::Linear,
                    "matrix" => ZoneType::Matrix,
                    "single" => ZoneType::Single,
                    _ => continue,
                };

                let matrix_map = if zone_type == ZoneType::Matrix {
                    let (Some(mh), Some(mw), Some(rows)) = (
                        zj.get("matrix_height").and_then(|v| v.as_u64()),
                        zj.get("matrix_width").and_then(|v| v.as_u64()),
                        zj.get("matrix_map").and_then(|v| v.as_array()),
                    ) else {
                        continue;
                    };

                    let (height, width) = if rows.len() == mh as usize
                        && rows
                            .first()
                            .and_then(|r| r.as_array())
                            .is_some_and(|r| r.len() == mw as usize)
                    {
                        (mh as u32, mw as u32)
                    } else if rows.len() == mw as usize
                        && rows
                            .first()
                            .and_then(|r| r.as_array())
                            .is_some_and(|r| r.len() == mh as usize)
                    {
                        (mw as u32, mh as u32)
                    } else {
                        continue;
                    };

                    let mut flat = Vec::with_capacity((height * width) as usize);
                    let mut valid = true;
                    for row in rows {
                        let Some(cols) = row.as_array() else {
                            valid = false;
                            break;
                        };
                        if cols.len() != width as usize {
                            valid = false;
                            break;
                        }
                        for cell in cols {
                            let Some(val) = cell.as_i64() else {
                                valid = false;
                                break;
                            };
                            flat.push(if val < 0 { NA } else { val as u32 });
                        }
                    }
                    if !valid {
                        continue;
                    }
                    Some(MatrixMap {
                        height,
                        width,
                        map: flat,
                    })
                } else {
                    None
                };

                let custom_labels = zj
                    .get("custom_labels")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    });

                parsed_zones.push(DebugCustomZoneConfig {
                    name: zname.to_string(),
                    zone_type,
                    leds_min: leds_min as u32,
                    leds_max: leds_max as u32,
                    leds_count: leds_count as u32,
                    matrix_map,
                    custom_labels,
                });
            }

            let cfg = DebugCustomConfig {
                name: custom
                    .get("DeviceName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Custom Device")
                    .to_string(),
                device_type: custom
                    .get("DeviceType")
                    .and_then(|v| v.as_str())
                    .map(parse_device_type)
                    .unwrap_or(DeviceType::Keyboard),
                description: custom
                    .get("DeviceDescription")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                location: custom
                    .get("DeviceLocation")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                version: custom
                    .get("DeviceVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                serial: custom
                    .get("DeviceSerial")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                zones: parsed_zones,
            };
            found.push(Box::new(DebugController::from_custom(cfg)));
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_controller_presets_and_custom_devices() {
        let dir = std::env::temp_dir().join(format!(
            "rustedcolor_debug_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("OpenRGB.json"),
            r#"{
                "DebugDevices": {
                    "devices": [
                        {
                            "type": "keyboard",
                            "name": "My Debug KB",
                            "single": true,
                            "linear": true,
                            "keyboard": true,
                            "underglow": true,
                            "resizable": true
                        }
                    ],
                    "CustomDevices": [
                        {
                            "DeviceName": "MissingFieldsShouldBeSkipped"
                        },
                        {
                            "DeviceName": "Custom Matrix",
                            "DeviceType": "led_strip",
                            "DeviceDescription": "Desc",
                            "DeviceLocation": "Loc",
                            "DeviceVersion": "1.0",
                            "DeviceSerial": "SER123",
                            "DeviceZones": [
                                {
                                    "name": "Grid",
                                    "type": "matrix",
                                    "leds_min": 4,
                                    "leds_max": 4,
                                    "leds_count": 4,
                                    "matrix_height": 2,
                                    "matrix_width": 2,
                                    "matrix_map": [[0, 1], [2, 3]],
                                    "custom_labels": ["A", "B", "C", "D"]
                                }
                            ]
                        }
                    ]
                }
            }"#,
        )
        .unwrap();
        let sm = SettingsManager::load(Some(dir.clone()));

        let ctrls = detect_debug_controllers(&sm);
        assert_eq!(ctrls.len(), 2);

        let kb = &ctrls[0];
        assert_eq!(kb.state().name, "My Debug KB");
        assert_eq!(kb.state().device_type, DeviceType::Keyboard);
        assert_eq!(kb.state().zones.len(), 5);
        assert_eq!(kb.state().leds.len(), 1 + 10 + 104 + 30);

        let custom = &ctrls[1];
        assert_eq!(custom.state().name, "Custom Matrix");
        assert_eq!(custom.state().device_type, DeviceType::LedStrip);
        assert_eq!(custom.state().leds[0].name, "A");
        assert_eq!(custom.state().leds[3].name, "D");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
