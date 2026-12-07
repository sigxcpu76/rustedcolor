use eframe::egui;
use ksni::blocking::TrayMethods;
use std::sync::mpsc::{self, Receiver, Sender};
use tracing::{info, warn};

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/rustedcolor.png");

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TrayCommand {
    ToggleWindow,
    ShowWindow,
    AllOff,
    Quit,
}

/// Decode the embedded PNG icon into `egui::IconData` for the window/taskbar icon.
pub fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// Decode the embedded PNG icon into ARGB32 (network byte order) for Linux StatusNotifierItem tray.
fn load_tray_icon_pixmap() -> Vec<ksni::Icon> {
    let Ok(img) = image::load_from_memory(APP_ICON_PNG) else {
        return Vec::new();
    };
    let resized = img
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (w, h) = resized.dimensions();
    let mut argb = Vec::with_capacity((w * h * 4) as usize);
    for px in resized.pixels() {
        argb.push(px[3]); // A
        argb.push(px[0]); // R
        argb.push(px[1]); // G
        argb.push(px[2]); // B
    }
    vec![ksni::Icon {
        width: w as i32,
        height: h as i32,
        data: argb,
    }]
}

struct RustedColorTray {
    tx: Sender<TrayCommand>,
    icon: Vec<ksni::Icon>,
}

impl ksni::Tray for RustedColorTray {
    fn id(&self) -> String {
        "rustedcolor".into()
    }

    fn title(&self) -> String {
        "RustedColor".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::ToggleWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: "Show / Hide RustedColor".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::ToggleWindow);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Show Window".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::ShowWindow);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "All LEDs Off".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::AllOff);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit RustedColor".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub struct TrayHandle {
    pub rx: Receiver<TrayCommand>,
    pub tx: Sender<TrayCommand>,
    _handle: Option<ksni::blocking::Handle<RustedColorTray>>,
}

impl TrayHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let tray = RustedColorTray {
            tx: tx.clone(),
            icon: load_tray_icon_pixmap(),
        };
        let handle = match tray.spawn() {
            Ok(h) => {
                info!("Linux StatusNotifierItem system tray icon active");
                Some(h)
            }
            Err(e) => {
                warn!("System tray unavailable (running without tray icon): {e}");
                None
            }
        };
        Self {
            rx,
            tx,
            _handle: handle,
        }
    }
}
