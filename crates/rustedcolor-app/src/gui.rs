use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use rustedcolor_controllers::VirtualController;
use rustedcolor_core::{ModeFlags, ResourceManager, RgbColor};
use rustedcolor_effects::{EffectsEngine, ZoneTarget, available_effects};
use rustedcolor_hardware_sync::{ColorStop, HardwareSyncEngine, SyncZoneTarget};
use rustedcolor_sdk::SdkServer;
use std::sync::Arc;
use std::time::Duration;

use crate::icons;
use crate::theme::{
    AppTheme, Palette, apply_theme, card_frame, danger_btn, pill_badge, primary_btn, secondary_btn,
    success_btn,
};
use crate::tray::{TrayCommand, TrayHandle};

#[derive(Copy, Clone, Eq, PartialEq)]
enum Tab {
    Devices,
    Effects,
    HardwareSync,
    Profiles,
    SdkServer,
    Settings,
}

const PRESET_SWATCHES: &[(&str, [u8; 3])] = &[
    ("Crimson", [255, 36, 66]),
    ("Sunset", [255, 110, 20]),
    ("Amber", [255, 195, 0]),
    ("Emerald", [0, 230, 118]),
    ("Cyan", [0, 215, 255]),
    ("Cobalt", [40, 120, 255]),
    ("Violet", [145, 55, 255]),
    ("Magenta", [255, 0, 140]),
    ("White", [255, 255, 255]),
    ("Off", [0, 0, 0]),
];

pub struct RustedColorGui {
    rm: Arc<ResourceManager>,
    effects: EffectsEngine,
    hw_sync: HardwareSyncEngine,
    sdk: SdkServer,
    active_tab: Tab,
    theme: AppTheme,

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

    // Autostart settings state
    autostart_cfg: crate::autostart::AutostartConfig,

    // System tray & window visibility state
    tray: TrayHandle,
    minimize_to_tray: bool,
    window_visible: bool,
    allow_exit: bool,
    pending_minimize: bool,
}

impl RustedColorGui {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        rm: Arc<ResourceManager>,
        mut effects: EffectsEngine,
        mut hw_sync: HardwareSyncEngine,
        sdk: SdkServer,
        tray: TrayHandle,
        start_minimized: bool,
    ) -> Self {
        icons::install_fonts(&cc.egui_ctx);

        let saved_theme = rm
            .settings
            .read()
            .get_section("RustedColorTheme")
            .and_then(|v| v.as_str())
            .map(AppTheme::from_str)
            .unwrap_or(AppTheme::GitHubDark);
        apply_theme(&cc.egui_ctx, saved_theme);

        effects.start_worker();
        hw_sync.start_worker();

        let first_effect = effects.with_instances(|v| v.first().map(|e| e.id));
        let first_measure = hw_sync.with_measures(|v| v.first().map(|m| m.id));

        let saved_minimize_to_tray = rm
            .settings
            .read()
            .get_section("MinimizeToTray")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        Self {
            rm,
            effects,
            hw_sync,
            sdk,
            active_tab: Tab::Devices,
            theme: saved_theme,
            selected_device: 0,
            selected_zone: None,
            picker_rgb: [88, 166, 255],
            status_msg: "Ready".into(),
            selected_effect_id: first_effect,
            add_effect_class: "RainbowWave".into(),
            selected_measure_id: first_measure,
            new_measure_name: "CPU Temp".into(),
            new_profile_name: "default".into(),
            autostart_cfg: crate::autostart::read_autostart_config(),
            tray,
            minimize_to_tray: saved_minimize_to_tray,
            window_visible: !start_minimized,
            allow_exit: false,
            pending_minimize: start_minimized,
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, theme: AppTheme) {
        self.theme = theme;
        apply_theme(ctx, theme);
        let mut settings = self.rm.settings.write();
        settings.set_section("RustedColorTheme", serde_json::json!(theme.as_str()));
        let _ = settings.save();
    }

    fn rgb_to_egui(c: RgbColor) -> Color32 {
        Color32::from_rgb(c.r(), c.g(), c.b())
    }

    fn draw_led_strip(ui: &mut egui::Ui, p: Palette, colors: &[RgbColor], height: f32) {
        let desired = Vec2::new(ui.available_width().max(140.0), height);
        let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(8), p.canvas);
        if !colors.is_empty() {
            let inner = rect.shrink(3.0);
            let n = colors.len();
            let gap = if n <= 40 { 2.0 } else { 0.0 };
            let step = inner.width() / n as f32;
            for (i, &c) in colors.iter().enumerate() {
                let x0 = inner.left() + i as f32 * step + gap * 0.5;
                let x1 = (inner.left() + (i + 1) as f32 * step - gap * 0.5).max(x0 + 1.0);
                let seg = egui::Rect::from_min_max(
                    egui::pos2(x0, inner.top()),
                    egui::pos2(x1, inner.bottom()),
                );
                let rounding = if n <= 40 { CornerRadius::same(4) } else { CornerRadius::ZERO };
                painter.rect_filled(seg, rounding, Self::rgb_to_egui(c));
            }
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Inside,
        );
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, p: Palette, tab: Tab, icon: &str, label: &str) {
        let active = self.active_tab == tab;
        let bg = if active {
            p.accent_bg.gamma_multiply(0.18)
        } else {
            Color32::TRANSPARENT
        };
        let fg = if active { p.accent } else { p.text };
        let stroke = if active {
            Stroke::new(1.0_f32, p.accent.gamma_multiply(0.45))
        } else {
            Stroke::NONE
        };

        let btn = egui::Button::new(
            RichText::new(format!("{}   {}", icon, label))
                .size(14.5)
                .strong()
                .color(fg),
        )
        .fill(bg)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(ui.available_width(), 38.0));

        if ui.add(btn).clicked() {
            self.active_tab = tab;
        }
    }

    fn ui_devices(&mut self, ui: &mut egui::Ui, p: Palette) {
        let controllers = self.rm.controllers();

        egui::SidePanel::left("devices_list")
            .resizable(true)
            .default_width(270.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.canvas)
                    .inner_margin(Margin::symmetric(8, 8)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Detected Hardware").size(16.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_btn(ui, p, icons::REFRESH, "Rescan").clicked() {
                            match self.rm.detect_devices() {
                                Ok(n) => self.status_msg = format!("Detected {} device(s)", n),
                                Err(e) => self.status_msg = format!("Detection error: {e}"),
                            }
                        }
                    });
                });
                ui.add_space(6.0);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if controllers.is_empty() {
                        card_frame(p).show(ui, |ui| {
                            ui.label(RichText::new("No RGB devices detected.").color(p.text_muted));
                            ui.add_space(6.0);
                            if primary_btn(ui, p, icons::PLUS, "Add Virtual Strip").clicked() {
                                self.rm.add_controller(Box::new(VirtualController::new(
                                    "Virtual Strip",
                                    20,
                                )));
                            }
                        });
                    } else {
                        for (idx, ctrl_arc) in controllers.iter().enumerate() {
                            let st = ctrl_arc.lock().state().clone();
                            let selected = self.selected_device == idx;
                            let dev_icon = icons::device_icon(st.device_type);

                            let frame = egui::Frame::NONE
                                .fill(if selected {
                                    p.accent_bg.gamma_multiply(0.16)
                                } else {
                                    p.card
                                })
                                .stroke(Stroke::new(
                                    if selected { 1.5 } else { 1.0_f32 },
                                    if selected { p.accent } else { p.border },
                                ))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(12));

                            let resp = frame
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(dev_icon)
                                                .size(26.0)
                                                .color(if selected { p.accent } else { p.text_muted }),
                                        );
                                        ui.add_space(6.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&st.name).size(14.0).strong());
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} • {} LEDs",
                                                        st.device_type,
                                                        st.colors.len()
                                                    ))
                                                    .size(12.0)
                                                    .color(p.text_muted),
                                                );
                                            });
                                        });
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());

                            if resp.clicked() {
                                self.selected_device = idx;
                                self.selected_zone = None;
                            }
                            ui.add_space(6.0);
                        }
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.canvas).inner_margin(Margin::same(12)))
            .show_inside(ui, |ui| {
                let Some(ctrl_arc) = controllers.get(self.selected_device) else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Select a device to configure").size(16.0).color(p.text_muted));
                    });
                    return;
                };

                let snapshot = ctrl_arc.lock().state().clone();
                let dev_icon = icons::device_icon(snapshot.device_type);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    // 1. Device Hero Card
                    card_frame(p).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(dev_icon).size(34.0).color(p.accent));
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&snapshot.name).size(20.0).strong());
                                ui.horizontal_wrapped(|ui| {
                                    pill_badge(ui, p.pill_bg, p.text, &snapshot.vendor);
                                    pill_badge(ui, p.pill_bg, p.text_muted, &snapshot.device_type.to_string());
                                    if !snapshot.version.is_empty() {
                                        pill_badge(ui, p.pill_bg, p.text_muted, &format!("FW {}", snapshot.version));
                                    }
                                    pill_badge(ui, p.pill_bg, p.accent, &format!("{} LEDs", snapshot.colors.len()));
                                });
                            });
                        });
                        ui.add_space(10.0);
                        Self::draw_led_strip(ui, p, &snapshot.colors, 28.0);
                    });

                    ui.add_space(10.0);

                    // 2. Color & Quick Actions Card
                    card_frame(p).show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{}  Color Control", icons::PALETTE))
                                .size(15.0)
                                .strong(),
                        );
                        ui.add_space(6.0);

                        // Preset Swatches + Color Picker
                        ui.horizontal_wrapped(|ui| {
                            ui.color_edit_button_srgb(&mut self.picker_rgb);
                            ui.add_space(6.0);
                            for &(name, rgb) in PRESET_SWATCHES {
                                let swatch_col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let selected = self.picker_rgb == rgb;
                                let btn = egui::Button::new("")
                                    .fill(swatch_col)
                                    .stroke(Stroke::new(
                                        if selected { 2.5 } else { 1.0_f32 },
                                        if selected { p.accent } else { p.border },
                                    ))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(26.0, 26.0));
                                if ui.add(btn).on_hover_text(name).clicked() {
                                    self.picker_rgb = rgb;
                                }
                            }
                        });

                        ui.add_space(10.0);
                        let col = RgbColor::from_rgb(
                            self.picker_rgb[0],
                            self.picker_rgb[1],
                            self.picker_rgb[2],
                        );

                        ui.horizontal_wrapped(|ui| {
                            if primary_btn(ui, p, icons::PALETTE, "Apply to All LEDs").clicked() {
                                self.effects.stop_all();
                                self.hw_sync.stop_all();
                                let mut ctrl = ctrl_arc.lock();
                                ctrl.state_mut().set_all_leds(col);
                                if let Err(e) = ctrl.device_update_leds() {
                                    self.status_msg = format!("Update failed: {e}");
                                } else {
                                    self.status_msg = format!("Applied {} to {}", col.to_hex(), snapshot.name);
                                }
                            }
                            if let Some(z_idx) = self.selected_zone
                                && secondary_btn(ui, p, icons::LED_STRIP, "Apply to Selected Zone").clicked()
                            {
                                let mut ctrl = ctrl_arc.lock();
                                if ctrl.state_mut().set_zone_leds(z_idx, col).is_ok() {
                                    let _ = ctrl.device_update_zone_leds(z_idx);
                                }
                            }
                            if secondary_btn(ui, p, icons::FLASH, "Direct Mode").clicked() {
                                let _ = ctrl_arc.lock().set_custom_mode();
                            }
                            if secondary_btn(ui, p, icons::SAVE, "Save to Flash").clicked() {
                                match ctrl_arc.lock().device_save_mode() {
                                    Ok(()) => self.status_msg = "Saved mode to device flash".into(),
                                    Err(e) => self.status_msg = format!("Save failed: {e}"),
                                }
                            }
                            if danger_btn(ui, p, icons::POWER, "All Off").clicked() {
                                self.effects.stop_all();
                                self.hw_sync.stop_all();
                                let mut ctrl = ctrl_arc.lock();
                                ctrl.state_mut().set_all_leds(RgbColor::BLACK);
                                let _ = ctrl.device_update_leds();
                            }
                        });
                    });

                    ui.add_space(10.0);

                    // 3. Hardware Mode Card
                    card_frame(p).show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{}  Hardware Mode", icons::TUNE))
                                .size(15.0)
                                .strong(),
                        );
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label("Active Mode:");
                            let mut active = snapshot.active_mode;
                            let active_name = snapshot
                                .modes
                                .get(active)
                                .map(|m| m.name.as_str())
                                .unwrap_or("None");
                            egui::ComboBox::from_id_salt("mode_combo")
                                .selected_text(active_name)
                                .width(200.0)
                                .show_ui(ui, |ui| {
                                    for (m_idx, m) in snapshot.modes.iter().enumerate() {
                                        if ui.selectable_value(&mut active, m_idx, &m.name).changed() {
                                            let mut ctrl = ctrl_arc.lock();
                                            ctrl.state_mut().active_mode = active;
                                            let _ = ctrl.device_update_mode();
                                        }
                                    }
                                });
                        });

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
                    });

                    ui.add_space(10.0);

                    // 4. Zones Card
                    card_frame(p).show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{}  Zones & LED Counts", icons::LED_STRIP))
                                .size(15.0)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        for (z_idx, zone) in snapshot.zones.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let selected = self.selected_zone == Some(z_idx);
                                if ui
                                    .selectable_label(
                                        selected,
                                        RichText::new(format!("{}  ({})", zone.name, zone.leds_count)).size(13.5),
                                    )
                                    .clicked()
                                {
                                    self.selected_zone = Some(z_idx);
                                }
                                if zone.is_resizable() {
                                    let mut sz = zone.leds_count;
                                    if ui
                                        .add(egui::Slider::new(&mut sz, zone.leds_min..=zone.leds_max).text("LEDs"))
                                        .changed()
                                        && ctrl_arc.lock().resize_zone(z_idx, sz).is_ok()
                                    {
                                        let _ = self.rm.save_zone_sizes();
                                    }
                                }
                            });
                        }
                    });
                });
            });
    }

    fn ui_effects(&mut self, ui: &mut egui::Ui, p: Palette) {
        let controllers = self.rm.controllers();

        egui::SidePanel::left("effects_list")
            .resizable(true)
            .default_width(275.0)
            .frame(egui::Frame::NONE.fill(p.canvas).inner_margin(Margin::same(8)))
            .show_inside(ui, |ui| {
                ui.label(RichText::new(format!("{}  Effects Studio", icons::AUTO_FIX)).size(16.0).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("add_effect_combo")
                        .selected_text(&self.add_effect_class)
                        .width(165.0)
                        .show_ui(ui, |ui| {
                            for desc in available_effects() {
                                ui.selectable_value(
                                    &mut self.add_effect_class,
                                    desc.class_name.to_string(),
                                    format!("[{}] {}", desc.category.label(), desc.display_name),
                                );
                            }
                        });
                    if primary_btn(ui, p, icons::PLUS, "Add").clicked()
                        && let Some(id) = self.effects.add_effect(&self.add_effect_class)
                    {
                        self.selected_effect_id = Some(id);
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if danger_btn(ui, p, icons::STOP, "Stop All").clicked() {
                        self.effects.stop_all();
                    }
                    if secondary_btn(ui, p, icons::SAVE, "Save").clicked() {
                        match self.effects.save_settings() {
                            Ok(()) => self.status_msg = "Saved Effects settings".into(),
                            Err(e) => self.status_msg = format!("Save failed: {e}"),
                        }
                    }
                });
                ui.add_space(8.0);

                let list: Vec<(u64, String, String, bool)> = self.effects.with_instances(|v| {
                    v.iter()
                        .map(|e| (e.id, e.custom_name.clone(), e.class_name.clone(), e.running))
                        .collect()
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (id, name, class_name, running) in list {
                        let sel = self.selected_effect_id == Some(id);
                        let frame = egui::Frame::NONE
                            .fill(if sel { p.accent_bg.gamma_multiply(0.16) } else { p.card })
                            .stroke(Stroke::new(if sel { 1.5 } else { 1.0_f32 }, if sel { p.accent } else { p.border }))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10));
                        let resp = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let dot = if running { icons::PLAY } else { icons::STOP };
                                    let dot_col = if running { p.success } else { p.text_muted };
                                    ui.label(RichText::new(dot).size(16.0).color(dot_col));
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&name).size(13.5).strong());
                                        ui.label(RichText::new(&class_name).size(11.5).color(p.text_muted));
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            self.selected_effect_id = Some(id);
                        }
                        ui.add_space(5.0);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.canvas).inner_margin(Margin::same(12)))
            .show_inside(ui, |ui| {
                let Some(sel_id) = self.selected_effect_id else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Select or add an effect from the 54 built-in effects").size(15.0).color(p.text_muted));
                    });
                    return;
                };

                let mut delete_me = false;
                let mut toggle_run: Option<bool> = None;

                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.effects.with_instances(|instances| {
                        let Some(inst) = instances.iter_mut().find(|e| e.id == sel_id) else {
                            return;
                        };

                        card_frame(p).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(&mut inst.custom_name);
                                pill_badge(ui, p.pill_bg, p.accent, &inst.class_name);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if danger_btn(ui, p, icons::DELETE, "Delete").clicked() {
                                        delete_me = true;
                                    }
                                    if inst.running {
                                        if danger_btn(ui, p, icons::STOP, "Stop").clicked() {
                                            toggle_run = Some(false);
                                        }
                                    } else if success_btn(ui, p, icons::PLAY, "Start").clicked() {
                                        toggle_run = Some(true);
                                    }
                                });
                            });
                            ui.add_space(8.0);
                            Self::draw_led_strip(ui, p, &inst.preview, 32.0);
                        });

                        ui.add_space(10.0);

                        card_frame(p).show(ui, |ui| {
                            ui.label(RichText::new(format!("{}  Parameters", icons::TUNE)).size(15.0).strong());
                            ui.add_space(6.0);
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
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Palette:");
                                for c in &mut inst.params.user_colors {
                                    let mut rgb = [c.r(), c.g(), c.b()];
                                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                                        *c = RgbColor::from_rgb(rgb[0], rgb[1], rgb[2]);
                                    }
                                }
                                if secondary_btn(ui, p, icons::PLUS, "").clicked() {
                                    inst.params.user_colors.push(RgbColor::WHITE);
                                }
                                if inst.params.user_colors.len() > 1 && secondary_btn(ui, p, icons::DELETE, "").clicked() {
                                    inst.params.user_colors.pop();
                                }
                            });
                        });

                        ui.add_space(10.0);

                        card_frame(p).show(ui, |ui| {
                            ui.label(RichText::new(format!("{}  Target Zones", icons::DEVICES)).size(15.0).strong());
                            ui.checkbox(&mut inst.select_all, "Apply to All Controller Zones");
                            if !inst.select_all {
                                for ctrl_arc in &controllers {
                                    let st = ctrl_arc.lock().state().clone();
                                    let icon = icons::device_icon(st.device_type);
                                    for (z_idx, zone) in st.zones.iter().enumerate() {
                                        let existing = inst
                                            .targets
                                            .iter()
                                            .position(|t| t.controller_name == st.name && t.zone_idx == z_idx);
                                        let mut checked = existing.is_some();
                                        ui.horizontal(|ui| {
                                            if ui
                                                .checkbox(&mut checked, format!("{} {} :: {}", icon, st.name, zone.name))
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
                    });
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

    fn ui_hardware_sync(&mut self, ui: &mut egui::Ui, p: Palette) {
        let controllers = self.rm.controllers();
        let hw_devices = self.hw_sync.devices().to_vec();

        egui::SidePanel::left("hwsync_list")
            .resizable(true)
            .default_width(265.0)
            .frame(egui::Frame::NONE.fill(p.canvas).inner_margin(Margin::same(8)))
            .show_inside(ui, |ui| {
                ui.label(RichText::new(format!("{}  Hardware Sync", icons::THERMOMETER)).size(16.0).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_measure_name).desired_width(145.0));
                    if primary_btn(ui, p, icons::PLUS, "Add").clicked() {
                        let id = self.hw_sync.add_measure(self.new_measure_name.clone());
                        self.selected_measure_id = Some(id);
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if danger_btn(ui, p, icons::STOP, "Stop All").clicked() {
                        self.hw_sync.stop_all();
                    }
                    if secondary_btn(ui, p, icons::SAVE, "Save").clicked() {
                        match self.hw_sync.save_settings() {
                            Ok(()) => self.status_msg = "Saved MeasureSettings.json".into(),
                            Err(e) => self.status_msg = format!("Save failed: {e}"),
                        }
                    }
                });
                ui.add_space(8.0);

                let list: Vec<(u64, String, bool, f64, RgbColor)> = self.hw_sync.with_measures(|v| {
                    v.iter()
                        .map(|m| (m.id, m.name.clone(), m.running, m.current_value, m.current_color))
                        .collect()
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (id, name, running, val, col) in list {
                        let sel = self.selected_measure_id == Some(id);
                        let frame = egui::Frame::NONE
                            .fill(if sel { p.accent_bg.gamma_multiply(0.16) } else { p.card })
                            .stroke(Stroke::new(if sel { 1.5 } else { 1.0_f32 }, if sel { p.accent } else { p.border }))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10));
                        let resp = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let dot = if running { icons::PLAY } else { icons::STOP };
                                    ui.label(RichText::new(dot).size(15.0).color(if running { p.success } else { p.text_muted }));
                                    ui.label(RichText::new(&name).size(13.5).strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        pill_badge(ui, p.pill_bg, Self::rgb_to_egui(col), &format!("{:.1}", val));
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            self.selected_measure_id = Some(id);
                        }
                        ui.add_space(5.0);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.canvas).inner_margin(Margin::same(12)))
            .show_inside(ui, |ui| {
                let Some(sel_id) = self.selected_measure_id else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Select or add a hardware telemetry measure").size(15.0).color(p.text_muted));
                    });
                    return;
                };

                let mut delete_me = false;
                let mut toggle_run: Option<bool> = None;

                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.hw_sync.with_measures(|measures| {
                        let Some(m) = measures.iter_mut().find(|m| m.id == sel_id) else {
                            return;
                        };

                        let unit = hw_devices
                            .get(m.hardware_idx)
                            .and_then(|d| d.features.get(m.feature_idx))
                            .map(|f| f.unit.as_str())
                            .unwrap_or("");

                        card_frame(p).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(&mut m.name);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if danger_btn(ui, p, icons::DELETE, "Delete").clicked() {
                                        delete_me = true;
                                    }
                                    if m.running {
                                        if danger_btn(ui, p, icons::STOP, "Stop").clicked() {
                                            toggle_run = Some(false);
                                        }
                                    } else if success_btn(ui, p, icons::PLAY, "Start").clicked() {
                                        toggle_run = Some(true);
                                    }
                                });
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{:.1} {}", m.current_value, unit))
                                        .size(26.0)
                                        .strong()
                                        .color(p.accent),
                                );
                                ui.label(
                                    RichText::new(format!("(smoothed {:.1} {})", m.smoothed_value, unit))
                                        .size(13.0)
                                        .color(p.text_muted),
                                );
                            });
                            ui.add_space(6.0);
                            Self::draw_led_strip(ui, p, &vec![m.current_color; 20], 22.0);
                        });

                        ui.add_space(10.0);

                        card_frame(p).show(ui, |ui| {
                            ui.label(RichText::new(format!("{}  Sensor Source", icons::SINE_WAVE)).size(15.0).strong());
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Hardware:");
                                let hw_name = hw_devices.get(m.hardware_idx).map(|d| d.name.as_str()).unwrap_or("None");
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
                        });

                        ui.add_space(10.0);

                        card_frame(p).show(ui, |ui| {
                            ui.label(RichText::new(format!("{}  Color Gradient Stops", icons::PALETTE)).size(15.0).strong());
                            ui.add_space(6.0);
                            let min_v = m.measure_color.min_value();
                            let max_v = m.measure_color.max_value();
                            let grad_preview: Vec<RgbColor> = (0..32)
                                .map(|i| {
                                    let t = i as f64 / 31.0;
                                    m.measure_color.sample(min_v + (max_v - min_v) * t)
                                })
                                .collect();
                            Self::draw_led_strip(ui, p, &grad_preview, 20.0);
                            ui.add_space(6.0);

                            let stops_len = m.measure_color.stops.len();
                            let mut remove_stop = None;
                            for (si, stop) in m.measure_color.stops.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut stop.value).speed(0.5).prefix("Val: "));
                                    let mut rgb = [stop.color.r(), stop.color.g(), stop.color.b()];
                                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                                        stop.color = RgbColor::from_rgb(rgb[0], rgb[1], rgb[2]);
                                    }
                                    if stops_len > 2 && secondary_btn(ui, p, icons::DELETE, "").clicked() {
                                        remove_stop = Some(si);
                                    }
                                });
                            }
                            if let Some(si) = remove_stop {
                                m.measure_color.stops.remove(si);
                            }
                            if secondary_btn(ui, p, icons::PLUS, "Add Color Stop").clicked() {
                                let next_val = m.measure_color.max_value() + 10.0;
                                m.measure_color.stops.push(ColorStop {
                                    value: if next_val.is_finite() { next_val } else { 100.0 },
                                    color: RgbColor::RED,
                                });
                            }
                        });

                        ui.add_space(10.0);

                        card_frame(p).show(ui, |ui| {
                            ui.label(RichText::new(format!("{}  Target Zones", icons::DEVICES)).size(15.0).strong());
                            ui.checkbox(&mut m.select_all, "Apply to All Controller Zones");
                            if !m.select_all {
                                for ctrl_arc in &controllers {
                                    let st = ctrl_arc.lock().state().clone();
                                    let icon = icons::device_icon(st.device_type);
                                    for (z_idx, zone) in st.zones.iter().enumerate() {
                                        let existing = m
                                            .targets
                                            .iter()
                                            .position(|t| t.controller_name == st.name && t.zone_idx == z_idx);
                                        let mut checked = existing.is_some();
                                        ui.horizontal(|ui| {
                                            if ui
                                                .checkbox(&mut checked, format!("{} {} :: {}", icon, st.name, zone.name))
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
                    });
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

    fn ui_profiles(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            card_frame(p).show(ui, |ui| {
                ui.label(RichText::new(format!("{}  Save Current Profile", icons::FOLDER_STAR)).size(16.0).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.new_profile_name);
                    if primary_btn(ui, p, icons::SAVE, "Save Profile").clicked() {
                        let ctrls = self.rm.controllers();
                        match self.rm.profiles.write().save_profile(&self.new_profile_name, &ctrls) {
                            Ok(path) => self.status_msg = format!("Saved profile to {}", path.display()),
                            Err(e) => self.status_msg = format!("Save failed: {e}"),
                        }
                    }
                });
            });

            ui.add_space(10.0);

            card_frame(p).show(ui, |ui| {
                ui.label(RichText::new("Saved Profiles").size(16.0).strong());
                ui.add_space(6.0);
                let profiles = self.rm.profiles.read().list_profiles();
                if profiles.is_empty() {
                    ui.label(RichText::new("No saved profiles yet.").color(p.text_muted));
                } else {
                    for name in profiles {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{}  {}", icons::FOLDER_STAR, name)).size(14.5).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if danger_btn(ui, p, icons::DELETE, "Delete").clicked() {
                                    let _ = self.rm.profiles.write().delete_profile(&name);
                                }
                                if success_btn(ui, p, icons::PLAY, "Load").clicked() {
                                    let ctrls = self.rm.controllers();
                                    match self.rm.profiles.write().load_profile(&name, &ctrls) {
                                        Ok(()) => self.status_msg = format!("Loaded profile '{}'", name),
                                        Err(e) => self.status_msg = format!("Load failed: {e}"),
                                    }
                                }
                            });
                        });
                        ui.separator();
                    }
                }
            });
        });
    }

    fn ui_sdk_server(&mut self, ui: &mut egui::Ui, p: Palette) {
        card_frame(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::SERVER_NETWORK).size(28.0).color(p.accent));
                ui.vertical(|ui| {
                    ui.label(RichText::new("OpenRGB Network SDK Server").size(18.0).strong());
                    ui.label(
                        RichText::new(format!(
                            "Endpoint {}:{} • Protocol v{}",
                            self.sdk.host(),
                            self.sdk.port(),
                            rustedcolor_sdk::OPENRGB_SDK_PROTOCOL_VERSION
                        ))
                        .color(p.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.sdk.is_running() {
                        if danger_btn(ui, p, icons::STOP, "Stop Server").clicked() {
                            self.sdk.stop();
                        }
                        pill_badge(ui, p.success_bg.gamma_multiply(0.25), p.success, "RUNNING");
                    } else {
                        if success_btn(ui, p, icons::PLAY, "Start Server").clicked()
                            && let Err(e) = self.sdk.start()
                        {
                            self.status_msg = format!("SDK start error: {e}");
                        }
                        pill_badge(ui, p.pill_bg, p.text_muted, "STOPPED");
                    }
                });
            });
        });

        ui.add_space(10.0);

        card_frame(p).show(ui, |ui| {
            ui.label(RichText::new("Connected SDK Clients").size(15.0).strong());
            ui.add_space(6.0);
            let clients = self.sdk.clients();
            if clients.is_empty() {
                ui.label(RichText::new("No external SDK clients connected.").color(p.text_muted));
            } else {
                for c in clients {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&c.name).strong());
                        pill_badge(ui, p.pill_bg, p.text_muted, &c.addr.to_string());
                        pill_badge(ui, p.pill_bg, p.accent, &format!("v{}", c.protocol_version));
                    });
                }
            }
        });
    }

    fn ui_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, p: Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Appearance / Theme card
            card_frame(p).show(ui, |ui| {
                ui.label(RichText::new(format!("{}  Appearance", icons::PALETTE)).size(16.0).strong());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let dark_active = self.theme == AppTheme::GitHubDark;
                    let light_active = self.theme == AppTheme::Light;
                    if (if dark_active {
                        primary_btn(ui, p, icons::MOON, "GitHub Dark (Active)")
                    } else {
                        secondary_btn(ui, p, icons::MOON, "GitHub Dark")
                    })
                    .clicked()
                    {
                        self.set_theme(ctx, AppTheme::GitHubDark);
                    }
                    if (if light_active {
                        primary_btn(ui, p, icons::SUN, "Clean Light (Active)")
                    } else {
                        secondary_btn(ui, p, icons::SUN, "Clean Light")
                    })
                    .clicked()
                    {
                        self.set_theme(ctx, AppTheme::Light);
                    }
                });
            });

            ui.add_space(10.0);

            // System & Autostart card
            card_frame(p).show(ui, |ui| {
                let active_on_disk = crate::autostart::is_autostart_enabled();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}  Autostart & Startup Options", icons::COG))
                            .size(16.0)
                            .strong(),
                    );
                    if active_on_disk {
                        pill_badge(ui, p.success_bg.gamma_multiply(0.25), p.success, "ENABLED");
                    } else {
                        pill_badge(ui, p.pill_bg, p.text_muted, "DISABLED");
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "Desktop entry: {}",
                        crate::autostart::autostart_desktop_path().display()
                    ))
                    .size(12.0)
                    .color(p.text_muted),
                );
                ui.add_space(6.0);

                ui.checkbox(
                    &mut self.autostart_cfg.enabled,
                    "Launch automatically on login (XDG Autostart)",
                );
                if ui
                    .checkbox(
                        &mut self.minimize_to_tray,
                        "Minimize to system tray instead of closing",
                    )
                    .changed()
                {
                    let mut settings = self.rm.settings.write();
                    settings.set_section("MinimizeToTray", serde_json::json!(self.minimize_to_tray));
                    let _ = settings.save();
                }
                ui.add_enabled_ui(self.autostart_cfg.enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.autostart_cfg.start_minimized, "Start Minimized");
                        ui.checkbox(&mut self.autostart_cfg.start_server, "Start SDK Server");
                        if self.autostart_cfg.start_server {
                            ui.add(
                                egui::DragValue::new(&mut self.autostart_cfg.server_port)
                                    .range(1024..=65535)
                                    .prefix("Port: "),
                            );
                        }
                    });

                    let profiles = self.rm.profiles.read().list_profiles();
                    ui.horizontal(|ui| {
                        ui.label("Load Profile:");
                        let sel_text = if self.autostart_cfg.profile.is_empty() {
                            "(None)"
                        } else {
                            self.autostart_cfg.profile.as_str()
                        };
                        egui::ComboBox::from_id_salt("autostart_profile_combo")
                            .selected_text(sel_text)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.autostart_cfg.profile, String::new(), "(None)");
                                for prof in &profiles {
                                    ui.selectable_value(&mut self.autostart_cfg.profile, prof.clone(), prof);
                                }
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.label("Extra Args:");
                        ui.text_edit_singleline(&mut self.autostart_cfg.extra_args);
                    });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Command: {}", self.autostart_cfg.preview_exec()))
                        .size(11.5)
                        .monospace()
                        .color(p.text_muted),
                );
                if let Some(ref cur) = self.autostart_cfg.current_exec {
                    ui.label(
                        RichText::new(format!("Active on disk: {}", cur))
                            .size(11.5)
                            .monospace()
                            .color(p.accent),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_btn(ui, p, icons::SAVE, "Apply Autostart").clicked() {
                        match crate::autostart::apply_autostart_config(&self.autostart_cfg) {
                            Ok(Some(path)) => {
                                self.autostart_cfg = crate::autostart::read_autostart_config();
                                self.status_msg = format!("Autostart saved: {}", path.display());
                            }
                            Ok(None) => {
                                self.autostart_cfg = crate::autostart::read_autostart_config();
                                self.status_msg = "Autostart disabled".into();
                            }
                            Err(e) => self.status_msg = format!("Autostart error: {e}"),
                        }
                    }
                    if secondary_btn(ui, p, icons::REFRESH, "Check Status").clicked() {
                        self.autostart_cfg = crate::autostart::read_autostart_config();
                        self.status_msg = if self.autostart_cfg.enabled {
                            "Autostart is enabled".into()
                        } else {
                            "Autostart is disabled".into()
                        };
                    }
                });
            });

            ui.add_space(10.0);

            // Diagnostics card
            card_frame(p).show(ui, |ui| {
                ui.label(RichText::new(format!("{}  Diagnostics & Testing", icons::CHIP)).size(16.0).strong());
                ui.add_space(6.0);
                let cfg_dir = self.rm.settings.read().config_dir().display().to_string();
                ui.label(format!("Config Directory: {}", cfg_dir));
                ui.label(format!("Detected Controllers: {}", self.rm.controller_count()));
                ui.label(format!("Telemetry Sensors: {}", self.hw_sync.devices().len()));
                ui.add_space(8.0);
                if secondary_btn(ui, p, icons::PLUS, "Add Virtual 20-LED Strip").clicked() {
                    self.rm
                        .add_controller(Box::new(VirtualController::new("Virtual Strip", 20)));
                    self.status_msg = "Added Virtual 20-LED Strip".into();
                }
            });
        });
    }
}

impl eframe::App for RustedColorGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.pending_minimize {
            self.pending_minimize = false;
            self.window_visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Intercept window close button -> hide to system tray instead of taskbar/exit
        if ctx.input(|i| i.viewport().close_requested()) && self.minimize_to_tray && !self.allow_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.window_visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Handle system tray commands
        while let Ok(cmd) = self.tray.rx.try_recv() {
            match cmd {
                TrayCommand::ToggleWindow => {
                    self.window_visible = !self.window_visible;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.window_visible));
                    if self.window_visible {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                TrayCommand::ShowWindow => {
                    self.window_visible = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::AllOff => {
                    self.effects.stop_all();
                    self.hw_sync.stop_all();
                    for ctrl_arc in self.rm.controllers() {
                        let mut ctrl = ctrl_arc.lock();
                        ctrl.state_mut().set_all_leds(RgbColor::BLACK);
                        let _ = ctrl.device_update_leds();
                    }
                    self.status_msg = "All LEDs turned off (tray)".into();
                }
                TrayCommand::Quit => {
                    self.allow_exit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        ctx.request_repaint_after(Duration::from_millis(50));
        let p = self.theme.palette();

        // Left Primary Navigation Rail
        egui::SidePanel::left("primary_nav_rail")
            .resizable(false)
            .exact_width(205.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                // Brand Header
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icons::SPARKLES).size(26.0).color(p.accent));
                    ui.vertical(|ui| {
                        ui.label(RichText::new("RustedColor").size(17.0).strong());
                        ui.label(RichText::new("OpenRGB in Rust").size(11.0).color(p.text_muted));
                    });
                });
                ui.add_space(16.0);

                self.nav_button(ui, p, Tab::Devices, icons::DEVICES, "Devices");
                ui.add_space(4.0);
                self.nav_button(ui, p, Tab::Effects, icons::AUTO_FIX, "Effects");
                ui.add_space(4.0);
                self.nav_button(ui, p, Tab::HardwareSync, icons::THERMOMETER, "Hardware Sync");
                ui.add_space(4.0);
                self.nav_button(ui, p, Tab::Profiles, icons::FOLDER_STAR, "Profiles");
                ui.add_space(4.0);
                self.nav_button(ui, p, Tab::SdkServer, icons::SERVER_NETWORK, "SDK Server");
                ui.add_space(4.0);
                self.nav_button(ui, p, Tab::Settings, icons::COG, "Settings");

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let (icon, label, next) = match self.theme {
                        AppTheme::GitHubDark => (icons::SUN, "Light Theme", AppTheme::Light),
                        AppTheme::Light => (icons::MOON, "GitHub Dark", AppTheme::GitHubDark),
                    };
                    if secondary_btn(ui, p, icon, label).clicked() {
                        self.set_theme(ctx, next);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{} devices active", self.rm.controller_count()))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });

        // Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status_msg).size(12.0).color(p.text_muted));
                });
            });

        // Main Workspace Content
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.canvas).inner_margin(Margin::same(10)))
            .show(ctx, |ui| match self.active_tab {
                Tab::Devices => self.ui_devices(ui, p),
                Tab::Effects => self.ui_effects(ui, p),
                Tab::HardwareSync => self.ui_hardware_sync(ui, p),
                Tab::Profiles => self.ui_profiles(ui, p),
                Tab::SdkServer => self.ui_sdk_server(ui, p),
                Tab::Settings => self.ui_settings(ctx, ui, p),
            });
    }
}
