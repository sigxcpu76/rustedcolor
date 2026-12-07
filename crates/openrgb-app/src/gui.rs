use eframe::egui;
use openrgb_controllers::VirtualController;
use openrgb_core::{ModeFlags, ResourceManager, RgbColor};
use openrgb_effects::{EffectsEngine, ZoneTarget, available_effects};
use openrgb_hardware_sync::{ColorStop, HardwareSyncEngine, SyncZoneTarget};
use openrgb_sdk::SdkServer;
use std::sync::Arc;
use std::time::Duration;

#[derive(Copy, Clone, Eq, PartialEq)]
enum Tab {
    Devices,
    Effects,
    HardwareSync,
    Profiles,
    SdkServer,
    Settings,
}

pub struct OpenRgbGui {
    rm: Arc<ResourceManager>,
    effects: EffectsEngine,
    hw_sync: HardwareSyncEngine,
    sdk: SdkServer,
    active_tab: Tab,

    // Devices tab state
    selected_device: usize,
    selected_zone: Option<usize>,
    picker_rgb: [u8; 3],
    status_msg: String,

    // Effects tab state
    selected_effect_id: Option<u64>,
    add_effect_class: String,

    // Hardware Sync tab state
    selected_measure_id: Option<u64>,
    new_measure_name: String,

    // Profiles tab state
    new_profile_name: String,

    pending_minimize: bool,
}

impl OpenRgbGui {
    pub fn new(
        rm: Arc<ResourceManager>,
        mut effects: EffectsEngine,
        mut hw_sync: HardwareSyncEngine,
        sdk: SdkServer,
        start_minimized: bool,
    ) -> Self {
        effects.start_worker();
        hw_sync.start_worker();

        let first_effect = effects.with_instances(|v| v.first().map(|e| e.id));
        let first_measure = hw_sync.with_measures(|v| v.first().map(|m| m.id));

        Self {
            rm,
            effects,
            hw_sync,
            sdk,
            active_tab: Tab::Devices,
            selected_device: 0,
            selected_zone: None,
            picker_rgb: [255, 0, 128],
            status_msg: String::new(),
            selected_effect_id: first_effect,
            add_effect_class: "RainbowWave".into(),
            selected_measure_id: first_measure,
            new_measure_name: "CPU Temp".into(),
            new_profile_name: "default".into(),
            pending_minimize: start_minimized,
        }
    }

    fn rgb_to_egui(c: RgbColor) -> egui::Color32 {
        egui::Color32::from_rgb(c.r(), c.g(), c.b())
    }

    fn draw_color_bar(ui: &mut egui::Ui, colors: &[RgbColor], height: f32) {
        let desired = egui::vec2(ui.available_width().max(120.0), height);
        let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
        let painter = ui.painter();
        if colors.is_empty() {
            painter.rect_filled(rect, 4.0, egui::Color32::from_gray(30));
            return;
        }
        let step = rect.width() / colors.len() as f32;
        for (i, &c) in colors.iter().enumerate() {
            let x0 = rect.left() + i as f32 * step;
            let x1 = (x0 + step + 0.5).min(rect.right());
            let r = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1, rect.bottom()));
            painter.rect_filled(r, 0.0, Self::rgb_to_egui(c));
        }
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(80)),
            egui::StrokeKind::Inside,
        );
    }

    fn ui_devices(&mut self, ui: &mut egui::Ui) {
        let controllers = self.rm.controllers();

        egui::SidePanel::left("devices_list")
            .resizable(true)
            .default_width(240.0)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Devices");
                    if ui.button("Rescan").clicked() {
                        match self.rm.detect_devices() {
                            Ok(n) => self.status_msg = format!("Detected {} device(s)", n),
                            Err(e) => self.status_msg = format!("Detection error: {e}"),
                        }
                    }
                });
                ui.separator();

                if controllers.is_empty() {
                    ui.label("No devices detected.");
                    if ui.button("+ Add Virtual Strip").clicked() {
                        self.rm.add_controller(Box::new(VirtualController::new("Virtual Strip", 20)));
                    }
                } else {
                    for (idx, ctrl_arc) in controllers.iter().enumerate() {
                        let st = ctrl_arc.lock().state().clone();
                        let label = format!("{} ({} LEDs)", st.name, st.colors.len());
                        if ui.selectable_label(self.selected_device == idx, label).clicked() {
                            self.selected_device = idx;
                            self.selected_zone = None;
                        }
                    }
                }
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(ctrl_arc) = controllers.get(self.selected_device) else {
                ui.label("Select a device.");
                return;
            };

            let snapshot = ctrl_arc.lock().state().clone();
            ui.heading(&snapshot.name);
            ui.label(format!(
                "{} | {} | FW: {} | {}",
                snapshot.vendor, snapshot.device_type, snapshot.version, snapshot.location
            ));
            ui.separator();

            // Live LED preview bar
            ui.label("Live LED Preview:");
            Self::draw_color_bar(ui, &snapshot.colors, 24.0);
            ui.add_space(8.0);

            // Mode selector
            ui.horizontal(|ui| {
                ui.label("Mode:");
                let mut active = snapshot.active_mode;
                let active_name = snapshot
                    .modes
                    .get(active)
                    .map(|m| m.name.as_str())
                    .unwrap_or("None");
                egui::ComboBox::from_id_salt("mode_combo")
                    .selected_text(active_name)
                    .show_ui(ui, |ui| {
                        for (m_idx, m) in snapshot.modes.iter().enumerate() {
                            if ui.selectable_value(&mut active, m_idx, &m.name).changed() {
                                let mut ctrl = ctrl_arc.lock();
                                ctrl.state_mut().active_mode = active;
                                let _ = ctrl.device_update_mode();
                            }
                        }
                    });

                if ui.button("Direct Mode").clicked() {
                    let _ = ctrl_arc.lock().set_custom_mode();
                }
                if ui.button("Save to Flash").clicked() {
                    match ctrl_arc.lock().device_save_mode() {
                        Ok(()) => self.status_msg = "Saved mode to device flash".into(),
                        Err(e) => self.status_msg = format!("Save failed: {e}"),
                    }
                }
            });

            // Mode speed & brightness sliders
            if let Some(mode) = snapshot.modes.get(snapshot.active_mode) {
                if mode.flags.contains(ModeFlags::HAS_BRIGHTNESS) {
                    let mut br = mode.brightness;
                    let min = mode.brightness_min.min(mode.brightness_max);
                    let max = mode.brightness_min.max(mode.brightness_max);
                    if ui.add(egui::Slider::new(&mut br, min..=max).text("Brightness")).changed() {
                        let mut ctrl = ctrl_arc.lock();
                        ctrl.state_mut().modes[snapshot.active_mode].brightness = br;
                        let _ = ctrl.device_update_mode();
                    }
                }
                if mode.flags.contains(ModeFlags::HAS_SPEED) {
                    let mut sp = mode.speed;
                    let min = mode.speed_min.min(mode.speed_max);
                    let max = mode.speed_min.max(mode.speed_max);
                    if ui.add(egui::Slider::new(&mut sp, min..=max).text("Speed")).changed() {
                        let mut ctrl = ctrl_arc.lock();
                        ctrl.state_mut().modes[snapshot.active_mode].speed = sp;
                        let _ = ctrl.device_update_mode();
                    }
                }
            }

            ui.separator();

            // Color picker & apply actions
            ui.horizontal(|ui| {
                ui.label("Color:");
                ui.color_edit_button_srgb(&mut self.picker_rgb);
                let col = RgbColor::from_rgb(self.picker_rgb[0], self.picker_rgb[1], self.picker_rgb[2]);
                if ui.button("Apply to All LEDs").clicked() {
                    self.effects.stop_all();
                    self.hw_sync.stop_all();
                    let mut ctrl = ctrl_arc.lock();
                    ctrl.state_mut().set_all_leds(col);
                    if let Err(e) = ctrl.device_update_leds() {
                        self.status_msg = format!("Update failed: {e}");
                    }
                }
                if let Some(z_idx) = self.selected_zone
                    && ui.button("Apply to Selected Zone").clicked()
                {
                    let mut ctrl = ctrl_arc.lock();
                    if ctrl.state_mut().set_zone_leds(z_idx, col).is_ok() {
                        let _ = ctrl.device_update_zone_leds(z_idx);
                    }
                }
                if ui.button("All Off").clicked() {
                    self.effects.stop_all();
                    self.hw_sync.stop_all();
                    let mut ctrl = ctrl_arc.lock();
                    ctrl.state_mut().set_all_leds(RgbColor::BLACK);
                    let _ = ctrl.device_update_leds();
                }
            });

            ui.separator();

            // Zones & resizing
            ui.heading("Zones");
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (z_idx, zone) in snapshot.zones.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let selected = self.selected_zone == Some(z_idx);
                        if ui
                            .selectable_label(selected, format!("{} ({} LEDs)", zone.name, zone.leds_count))
                            .clicked()
                        {
                            self.selected_zone = Some(z_idx);
                        }
                        if zone.is_resizable() {
                            let mut sz = zone.leds_count;
                            if ui
                                .add(egui::Slider::new(&mut sz, zone.leds_min..=zone.leds_max).text("LEDs"))
                                .changed()
                            {
                                if ctrl_arc.lock().resize_zone(z_idx, sz).is_ok() {
                                    let _ = self.rm.save_zone_sizes();
                                }
                            }
                        }
                    });
                }
            });
        });
    }

    fn ui_effects(&mut self, ui: &mut egui::Ui) {
        let controllers = self.rm.controllers();

        egui::SidePanel::left("effects_list")
            .resizable(true)
            .default_width(250.0)
            .show_inside(ui, |ui| {
                ui.heading("Effects");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("add_effect_combo")
                        .selected_text(&self.add_effect_class)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for desc in available_effects() {
                                ui.selectable_value(
                                    &mut self.add_effect_class,
                                    desc.class_name.to_string(),
                                    format!("[{}] {}", desc.category.label(), desc.display_name),
                                );
                            }
                        });
                    if ui.button("+ Add").clicked()
                        && let Some(id) = self.effects.add_effect(&self.add_effect_class)
                    {
                        self.selected_effect_id = Some(id);
                    }
                });

                ui.horizontal(|ui| {
                    if ui.button("Stop All").clicked() {
                        self.effects.stop_all();
                    }
                    if ui.button("Save").clicked() {
                        match self.effects.save_settings() {
                            Ok(()) => self.status_msg = "Saved Effects settings".into(),
                            Err(e) => self.status_msg = format!("Save failed: {e}"),
                        }
                    }
                });
                ui.separator();

                let list: Vec<(u64, String, bool)> = self.effects.with_instances(|v| {
                    v.iter()
                        .map(|e| (e.id, e.custom_name.clone(), e.running))
                        .collect()
                });
                for (id, name, running) in list {
                    let prefix = if running { "▶ " } else { "■ " };
                    if ui
                        .selectable_label(self.selected_effect_id == Some(id), format!("{}{}", prefix, name))
                        .clicked()
                    {
                        self.selected_effect_id = Some(id);
                    }
                }
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(sel_id) = self.selected_effect_id else {
                ui.label("Add or select an effect on the left.");
                return;
            };

            let mut delete_me = false;
            let mut toggle_run: Option<bool> = None;

            self.effects.with_instances(|instances| {
                let Some(inst) = instances.iter_mut().find(|e| e.id == sel_id) else {
                    return;
                };

                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut inst.custom_name);
                    if inst.running {
                        if ui.button("■ Stop").clicked() {
                            toggle_run = Some(false);
                        }
                    } else if ui.button("▶ Start").clicked() {
                        toggle_run = Some(true);
                    }
                    if ui.button("Delete").clicked() {
                        delete_me = true;
                    }
                });
                ui.label(format!("Effect Class: {}", inst.class_name));
                Self::draw_color_bar(ui, &inst.preview, 28.0);
                ui.separator();

                ui.add(egui::Slider::new(&mut inst.params.fps, 1..=120).text("FPS"));
                ui.add(egui::Slider::new(&mut inst.params.speed, 1..=200).text("Speed"));
                if let Some(lbl) = inst.slider2_label() {
                    ui.add(egui::Slider::new(&mut inst.params.slider2_val, 1..=100).text(lbl));
                }
                ui.add(egui::Slider::new(&mut inst.params.brightness, 0..=100).text("Brightness %"));
                ui.add(egui::Slider::new(&mut inst.params.temperature, -100..=100).text("Temperature"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut inst.params.random_colors, "Random Colors");
                    ui.checkbox(&mut inst.params.auto_start, "Auto Start");
                });

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Palette:");
                    for c in &mut inst.params.user_colors {
                        let mut rgb = [c.r(), c.g(), c.b()];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            *c = RgbColor::from_rgb(rgb[0], rgb[1], rgb[2]);
                        }
                    }
                    if ui.button("+").clicked() {
                        inst.params.user_colors.push(RgbColor::WHITE);
                    }
                    if inst.params.user_colors.len() > 1 && ui.button("-").clicked() {
                        inst.params.user_colors.pop();
                    }
                });

                ui.separator();
                ui.heading("Target Zones");
                ui.checkbox(&mut inst.select_all, "Apply to All Controller Zones");
                if !inst.select_all {
                    for ctrl_arc in &controllers {
                        let st = ctrl_arc.lock().state().clone();
                        for (z_idx, zone) in st.zones.iter().enumerate() {
                            let existing = inst
                                .targets
                                .iter()
                                .position(|t| t.controller_name == st.name && t.zone_idx == z_idx);
                            let mut checked = existing.is_some();
                            ui.horizontal(|ui| {
                                if ui
                                    .checkbox(&mut checked, format!("{} :: {}", st.name, zone.name))
                                    .changed()
                                {
                                    if checked {
                                        inst.targets.push(ZoneTarget {
                                            controller_name: st.name.clone(),
                                            zone_idx: z_idx,
                                            reverse: false,
                                        });
                                    } else if let Some(pos) = existing {
                                        inst.targets.remove(pos);
                                    }
                                }
                                if let Some(pos) = existing {
                                    ui.checkbox(&mut inst.targets[pos].reverse, "Reverse");
                                }
                            });
                        }
                    }
                }
            });

            if let Some(run) = toggle_run {
                if run {
                    self.hw_sync.stop_all();
                }
                self.effects.set_running(sel_id, run);
            }
            if delete_me {
                self.effects.remove_effect(sel_id);
                self.selected_effect_id = None;
            }
        });
    }

    fn ui_hardware_sync(&mut self, ui: &mut egui::Ui) {
        let controllers = self.rm.controllers();
        let hw_devices = self.hw_sync.devices().to_vec();

        egui::SidePanel::left("hwsync_list")
            .resizable(true)
            .default_width(240.0)
            .show_inside(ui, |ui| {
                ui.heading("Hardware Sync");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_measure_name).desired_width(130.0));
                    if ui.button("+ Add").clicked() {
                        let id = self.hw_sync.add_measure(self.new_measure_name.clone());
                        self.selected_measure_id = Some(id);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Stop All").clicked() {
                        self.hw_sync.stop_all();
                    }
                    if ui.button("Save").clicked() {
                        match self.hw_sync.save_settings() {
                            Ok(()) => self.status_msg = "Saved MeasureSettings.json".into(),
                            Err(e) => self.status_msg = format!("Save failed: {e}"),
                        }
                    }
                });
                ui.separator();

                let list: Vec<(u64, String, bool, f64)> = self.hw_sync.with_measures(|v| {
                    v.iter()
                        .map(|m| (m.id, m.name.clone(), m.running, m.current_value))
                        .collect()
                });
                for (id, name, running, val) in list {
                    let prefix = if running { "▶ " } else { "■ " };
                    let lbl = format!("{}{} ({:.1})", prefix, name, val);
                    if ui.selectable_label(self.selected_measure_id == Some(id), lbl).clicked() {
                        self.selected_measure_id = Some(id);
                    }
                }
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(sel_id) = self.selected_measure_id else {
                ui.label("Add or select a hardware measure on the left.");
                return;
            };

            let mut delete_me = false;
            let mut toggle_run: Option<bool> = None;

            self.hw_sync.with_measures(|measures| {
                let Some(m) = measures.iter_mut().find(|m| m.id == sel_id) else {
                    return;
                };

                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut m.name);
                    if m.running {
                        if ui.button("■ Stop").clicked() {
                            toggle_run = Some(false);
                        }
                    } else if ui.button("▶ Start").clicked() {
                        toggle_run = Some(true);
                    }
                    if ui.button("Delete").clicked() {
                        delete_me = true;
                    }
                });

                let unit = hw_devices
                    .get(m.hardware_idx)
                    .and_then(|d| d.features.get(m.feature_idx))
                    .map(|f| f.unit.as_str())
                    .unwrap_or("");
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "Live: {:.2} {}  (Smoothed: {:.2} {})",
                        m.current_value, unit, m.smoothed_value, unit
                    ));
                    let preview = vec![m.current_color; 16];
                    Self::draw_color_bar(ui, &preview, 18.0);
                });
                ui.separator();

                // Sensor selection
                ui.horizontal(|ui| {
                    ui.label("Hardware:");
                    let hw_name = hw_devices
                        .get(m.hardware_idx)
                        .map(|d| d.name.as_str())
                        .unwrap_or("None");
                    egui::ComboBox::from_id_salt("hw_dev_combo")
                        .selected_text(hw_name)
                        .show_ui(ui, |ui| {
                            for (i, d) in hw_devices.iter().enumerate() {
                                if ui.selectable_value(&mut m.hardware_idx, i, &d.name).changed() {
                                    m.feature_idx = 0;
                                }
                            }
                        });

                    ui.label("Sensor:");
                    let feat_name = hw_devices
                        .get(m.hardware_idx)
                        .and_then(|d| d.features.get(m.feature_idx))
                        .map(|f| f.name.as_str())
                        .unwrap_or("None");
                    egui::ComboBox::from_id_salt("hw_feat_combo")
                        .selected_text(feat_name)
                        .show_ui(ui, |ui| {
                            if let Some(dev) = hw_devices.get(m.hardware_idx) {
                                for (fi, f) in dev.features.iter().enumerate() {
                                    ui.selectable_value(&mut m.feature_idx, fi, &f.name);
                                }
                            }
                        });
                });

                ui.add(egui::Slider::new(&mut m.refresh_interval_ms, 50..=5000).text("Poll Interval (ms)"));
                ui.add(egui::Slider::new(&mut m.fps, 1..=60).text("FPS"));
                ui.add(egui::Slider::new(&mut m.brightness, 0..=100).text("Brightness %"));
                ui.checkbox(&mut m.auto_start, "Auto Start");

                ui.separator();
                ui.heading("Color Gradient Stops");
                let min_v = m.measure_color.min_value();
                let max_v = m.measure_color.max_value();
                let grad_preview: Vec<RgbColor> = (0..32)
                    .map(|i| {
                        let t = i as f64 / 31.0;
                        m.measure_color.sample(min_v + (max_v - min_v) * t)
                    })
                    .collect();
                Self::draw_color_bar(ui, &grad_preview, 18.0);

                let stops_len = m.measure_color.stops.len();
                let mut remove_stop = None;
                for (si, stop) in m.measure_color.stops.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut stop.value).speed(0.5).prefix("Val: "));
                        let mut rgb = [stop.color.r(), stop.color.g(), stop.color.b()];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            stop.color = RgbColor::from_rgb(rgb[0], rgb[1], rgb[2]);
                        }
                        if stops_len > 2 && ui.button("✕").clicked() {
                            remove_stop = Some(si);
                        }
                    });
                }
                if let Some(si) = remove_stop {
                    m.measure_color.stops.remove(si);
                }
                if ui.button("+ Add Stop").clicked() {
                    let next_val = m.measure_color.max_value() + 10.0;
                    m.measure_color.stops.push(ColorStop {
                        value: if next_val.is_finite() { next_val } else { 100.0 },
                        color: RgbColor::RED,
                    });
                }

                ui.separator();
                ui.heading("Target Zones");
                ui.checkbox(&mut m.select_all, "Apply to All Controller Zones");
                if !m.select_all {
                    for ctrl_arc in &controllers {
                        let st = ctrl_arc.lock().state().clone();
                        for (z_idx, zone) in st.zones.iter().enumerate() {
                            let existing = m
                                .targets
                                .iter()
                                .position(|t| t.controller_name == st.name && t.zone_idx == z_idx);
                            let mut checked = existing.is_some();
                            ui.horizontal(|ui| {
                                if ui
                                    .checkbox(&mut checked, format!("{} :: {}", st.name, zone.name))
                                    .changed()
                                {
                                    if checked {
                                        m.targets.push(SyncZoneTarget {
                                            controller_name: st.name.clone(),
                                            zone_idx: z_idx,
                                            is_percentage_fill: false,
                                            brightness: 100,
                                            reverse: false,
                                        });
                                    } else if let Some(pos) = existing {
                                        m.targets.remove(pos);
                                    }
                                }
                                if let Some(pos) = existing {
                                    ui.checkbox(&mut m.targets[pos].is_percentage_fill, "% Fill");
                                    ui.checkbox(&mut m.targets[pos].reverse, "Reverse");
                                }
                            });
                        }
                    }
                }
            });

            if let Some(run) = toggle_run {
                if run {
                    self.effects.stop_all();
                }
                self.hw_sync.set_running(sel_id, run);
            }
            if delete_me {
                self.hw_sync.remove_measure(sel_id);
                self.selected_measure_id = None;
            }
        });
    }

    fn ui_profiles(&mut self, ui: &mut egui::Ui) {
        ui.heading("Profiles");
        ui.horizontal(|ui| {
            ui.label("Profile Name:");
            ui.text_edit_singleline(&mut self.new_profile_name);
            if ui.button("Save Current").clicked() {
                let ctrls = self.rm.controllers();
                match self.rm.profiles.write().save_profile(&self.new_profile_name, &ctrls) {
                    Ok(p) => self.status_msg = format!("Saved profile to {}", p.display()),
                    Err(e) => self.status_msg = format!("Save failed: {e}"),
                }
            }
        });
        ui.separator();

        let profiles = self.rm.profiles.read().list_profiles();
        for name in profiles {
            ui.horizontal(|ui| {
                ui.label(&name);
                if ui.button("Load").clicked() {
                    let ctrls = self.rm.controllers();
                    match self.rm.profiles.write().load_profile(&name, &ctrls) {
                        Ok(()) => self.status_msg = format!("Loaded profile '{}'", name),
                        Err(e) => self.status_msg = format!("Load failed: {e}"),
                    }
                }
                if ui.button("Delete").clicked() {
                    let _ = self.rm.profiles.write().delete_profile(&name);
                }
            });
        }
    }

    fn ui_sdk_server(&mut self, ui: &mut egui::Ui) {
        ui.heading("OpenRGB Network SDK Server");
        ui.label(format!(
            "Endpoint: {}:{} (Protocol v{})",
            self.sdk.host(),
            self.sdk.port(),
            openrgb_sdk::OPENRGB_SDK_PROTOCOL_VERSION
        ));
        ui.horizontal(|ui| {
            if self.sdk.is_running() {
                ui.colored_label(egui::Color32::GREEN, "● Running");
                if ui.button("Stop Server").clicked() {
                    self.sdk.stop();
                }
            } else {
                ui.colored_label(egui::Color32::GRAY, "○ Stopped");
                if ui.button("Start Server").clicked()
                    && let Err(e) = self.sdk.start()
                {
                    self.status_msg = format!("SDK start error: {e}");
                }
            }
        });
        ui.separator();
        ui.heading("Connected Clients");
        let clients = self.sdk.clients();
        if clients.is_empty() {
            ui.label("No clients connected.");
        } else {
            for c in clients {
                ui.label(format!("{} ({}) — Protocol v{}", c.name, c.addr, c.protocol_version));
            }
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Settings & Diagnostics");
        let cfg_dir = self.rm.settings.read().config_dir().display().to_string();
        ui.label(format!("Config Directory: {}", cfg_dir));
        ui.label(format!("Detected Controllers: {}", self.rm.controller_count()));
        ui.label(format!("Telemetry Devices: {}", self.hw_sync.devices().len()));
        ui.separator();

        let mut autostart = crate::autostart::is_autostart_enabled();
        if ui.checkbox(&mut autostart, "Launch automatically on login (XDG Autostart)").changed() {
            if autostart {
                match crate::autostart::enable_autostart("--startminimized") {
                    Ok(p) => self.status_msg = format!("Autostart enabled: {}", p.display()),
                    Err(e) => self.status_msg = format!("Autostart error: {e}"),
                }
            } else {
                match crate::autostart::disable_autostart() {
                    Ok(()) => self.status_msg = "Autostart disabled".into(),
                    Err(e) => self.status_msg = format!("Autostart error: {e}"),
                }
            }
        }
        ui.separator();
        if ui.button("Add Virtual 20-LED Strip (Testing)").clicked() {
            self.rm.add_controller(Box::new(VirtualController::new("Virtual Strip", 20)));
            self.status_msg = "Added Virtual 20-LED Strip".into();
        }
    }
}

impl eframe::App for OpenRgbGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.pending_minimize {
            self.pending_minimize = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        ctx.request_repaint_after(Duration::from_millis(33));

        egui::TopBottomPanel::top("nav_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active_tab, Tab::Devices, "Devices");
                ui.selectable_value(&mut self.active_tab, Tab::Effects, "Effects");
                ui.selectable_value(&mut self.active_tab, Tab::HardwareSync, "Hardware Sync");
                ui.selectable_value(&mut self.active_tab, Tab::Profiles, "Profiles");
                ui.selectable_value(&mut self.active_tab, Tab::SdkServer, "SDK Server");
                ui.selectable_value(&mut self.active_tab, Tab::Settings, "Settings");
            });
        });

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Controllers: {}", self.rm.controller_count()));
                ui.separator();
                ui.label(&self.status_msg);
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.active_tab {
            Tab::Devices => self.ui_devices(ui),
            Tab::Effects => self.ui_effects(ui),
            Tab::HardwareSync => self.ui_hardware_sync(ui),
            Tab::Profiles => self.ui_profiles(ui),
            Tab::SdkServer => self.ui_sdk_server(ui),
            Tab::Settings => self.ui_settings(ui),
        });
    }
}
