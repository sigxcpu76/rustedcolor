use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AppTheme {
    GitHubDark,
    Light,
}

impl AppTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GitHubDark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("light") {
            Self::Light
        } else {
            Self::GitHubDark
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::GitHubDark => Palette {
                canvas: Color32::from_rgb(13, 17, 23),         // #0D1117
                sidebar: Color32::from_rgb(22, 27, 34),        // #161B22
                card: Color32::from_rgb(22, 27, 34),           // #161B22
                elevated: Color32::from_rgb(33, 38, 45),       // #21262D
                border: Color32::from_rgb(48, 54, 61),         // #30363D
                text: Color32::from_rgb(230, 237, 243),        // #E6EDF3
                text_muted: Color32::from_rgb(139, 148, 158),  // #8B949E
                accent: Color32::from_rgb(88, 166, 255),       // #58A6FF
                accent_bg: Color32::from_rgb(31, 111, 235),    // #1F6FEB
                success: Color32::from_rgb(63, 185, 80),       // #3FB950
                success_bg: Color32::from_rgb(35, 134, 54),    // #238636
                danger_bg: Color32::from_rgb(218, 54, 51),     // #DA3633
                pill_bg: Color32::from_rgb(33, 38, 45),
            },
            Self::Light => Palette {
                canvas: Color32::from_rgb(246, 248, 250),      // #F6F8FA
                sidebar: Color32::from_rgb(255, 255, 255),     // #FFFFFF
                card: Color32::from_rgb(255, 255, 255),        // #FFFFFF
                elevated: Color32::from_rgb(243, 244, 246),    // #F3F4F6
                border: Color32::from_rgb(208, 215, 222),      // #D0D7DE
                text: Color32::from_rgb(31, 35, 40),           // #1F2328
                text_muted: Color32::from_rgb(101, 109, 118),  // #656D76
                accent: Color32::from_rgb(9, 105, 218),        // #0969DA
                accent_bg: Color32::from_rgb(9, 105, 218),     // #0969DA
                success: Color32::from_rgb(26, 127, 55),       // #1A7F37
                success_bg: Color32::from_rgb(31, 136, 61),    // #1F883D
                danger_bg: Color32::from_rgb(207, 34, 46),     // #CF222E
                pill_bg: Color32::from_rgb(234, 238, 242),
            },
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub canvas: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub elevated: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_bg: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub danger_bg: Color32,
    pub pill_bg: Color32,
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let p = theme.palette();
    let mut visuals = match theme {
        AppTheme::GitHubDark => egui::Visuals::dark(),
        AppTheme::Light => egui::Visuals::light(),
    };

    visuals.panel_fill = p.canvas;
    visuals.window_fill = p.card;
    visuals.faint_bg_color = p.elevated;
    visuals.extreme_bg_color = p.canvas;
    visuals.override_text_color = Some(p.text);

    visuals.selection.bg_fill = p.accent_bg.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = p.elevated;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, p.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = p.accent_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::proportional(20.0)),
        (egui::TextStyle::Body, egui::FontId::proportional(15.0)),
        (egui::TextStyle::Button, egui::FontId::proportional(14.5)),
        (egui::TextStyle::Monospace, egui::FontId::monospace(13.5)),
        (egui::TextStyle::Small, egui::FontId::proportional(12.5)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.slider_width = 220.0;
    style.spacing.text_edit_width = 240.0;
    style.spacing.interact_size = Vec2::new(44.0, 34.0);
    ctx.set_style(style);
}

pub fn card_frame(p: Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

pub fn primary_btn(ui: &mut egui::Ui, p: Palette, icon: &str, label: &str) -> egui::Response {
    let text = RichText::new(format!("{}  {}", icon, label))
        .size(14.0)
        .strong()
        .color(Color32::WHITE);
    ui.add(
        egui::Button::new(text)
            .fill(p.accent_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn success_btn(ui: &mut egui::Ui, p: Palette, icon: &str, label: &str) -> egui::Response {
    let text = RichText::new(format!("{}  {}", icon, label))
        .size(14.0)
        .strong()
        .color(Color32::WHITE);
    ui.add(
        egui::Button::new(text)
            .fill(p.success_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn danger_btn(ui: &mut egui::Ui, p: Palette, icon: &str, label: &str) -> egui::Response {
    let text = RichText::new(format!("{}  {}", icon, label))
        .size(14.0)
        .strong()
        .color(Color32::WHITE);
    ui.add(
        egui::Button::new(text)
            .fill(p.danger_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn secondary_btn(ui: &mut egui::Ui, p: Palette, icon: &str, label: &str) -> egui::Response {
    let text = RichText::new(format!("{}  {}", icon, label))
        .size(13.5)
        .color(p.text);
    ui.add(
        egui::Button::new(text)
            .fill(p.elevated)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn pill_badge(ui: &mut egui::Ui, bg: Color32, fg: Color32, text: &str) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}
