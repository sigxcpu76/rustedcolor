use eframe::egui;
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

#[cfg(target_os = "linux")]
mod platform_tray {
    use super::*;
    use ksni::blocking::TrayMethods;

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
            argb.push(px[3]);
            argb.push(px[0]);
            argb.push(px[1]);
            argb.push(px[2]);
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
}

#[cfg(target_os = "windows")]
mod platform_tray {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    pub struct TrayHandle {
        pub rx: Receiver<TrayCommand>,
        pub tx: Sender<TrayCommand>,
    }

    impl TrayHandle {
        pub fn spawn() -> Self {
            let (tx, rx) = mpsc::channel();
            let tx_thread = tx.clone();
            let _ = std::thread::Builder::new()
                .name("rustedcolor-win-tray".into())
                .spawn(move || {
                    let menu = Menu::new();
                    let item_toggle = MenuItem::new("Show / Hide RustedColor", true, None);
                    let item_show = MenuItem::new("Show Window", true, None);
                    let item_off = MenuItem::new("All LEDs Off", true, None);
                    let item_quit = MenuItem::new("Quit RustedColor", true, None);
                    let _ = menu.append(&item_toggle);
                    let _ = menu.append(&item_show);
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&item_off);
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&item_quit);

                    let mut builder = TrayIconBuilder::new()
                        .with_tooltip("RustedColor")
                        .with_menu(Box::new(menu));

                    if let Ok(img) = image::load_from_memory(APP_ICON_PNG) {
                        let rgba = img
                            .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
                            .to_rgba8();
                        let (w, h) = rgba.dimensions();
                        if let Ok(icon) = Icon::from_rgba(rgba.into_raw(), w, h) {
                            builder = builder.with_icon(icon);
                        }
                    }

                    let _tray = match builder.build() {
                        Ok(t) => {
                            info!("Windows system tray icon active");
                            t
                        }
                        Err(e) => {
                            warn!("Windows tray icon failed: {e}");
                            return;
                        }
                    };

                    let toggle_id = item_toggle.id().clone();
                    let show_id = item_show.id().clone();
                    let off_id = item_off.id().clone();
                    let quit_id = item_quit.id().clone();

                    let menu_rx = MenuEvent::receiver();
                    let click_rx = TrayIconEvent::receiver();
                    loop {
                        if let Ok(ev) = menu_rx.try_recv() {
                            if ev.id == toggle_id {
                                let _ = tx_thread.send(TrayCommand::ToggleWindow);
                            } else if ev.id == show_id {
                                let _ = tx_thread.send(TrayCommand::ShowWindow);
                            } else if ev.id == off_id {
                                let _ = tx_thread.send(TrayCommand::AllOff);
                            } else if ev.id == quit_id {
                                let _ = tx_thread.send(TrayCommand::Quit);
                                break;
                            }
                        }
                        if let Ok(TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }) = click_rx.try_recv()
                        {
                            let _ = tx_thread.send(TrayCommand::ToggleWindow);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                });
            Self { rx, tx }
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform_tray {
    use super::*;

    pub struct TrayHandle {
        pub rx: Receiver<TrayCommand>,
        pub tx: Sender<TrayCommand>,
    }

    impl TrayHandle {
        pub fn spawn() -> Self {
            let (tx, rx) = mpsc::channel();
            Self { rx, tx }
        }
    }
}

pub use platform_tray::TrayHandle;
