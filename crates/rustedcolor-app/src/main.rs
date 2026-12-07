mod autostart;
mod cli;
mod gui;
mod icons;
mod theme;
mod tray;

use anyhow::Result;
use clap::Parser;
use rustedcolor_controllers::{VirtualController, register_all_detectors};
use rustedcolor_core::ResourceManager;
use rustedcolor_effects::EffectsEngine;
use rustedcolor_hardware_sync::HardwareSyncEngine;
use rustedcolor_sdk::SdkServer;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::cli::{CliArgs, run_cli_actions};
use crate::gui::RustedColorGui;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = CliArgs::parse();
    let rm = ResourceManager::new(args.config.clone());
    register_all_detectors(&rm);

    if !args.nodetect {
        match rm.detect_devices() {
            Ok(count) => info!("Detected {} RGB controller(s)", count),
            Err(e) => warn!("Hardware detection error: {e}"),
        }
    }

    if args.virtual_device {
        rm.add_controller(Box::new(VirtualController::new("Virtual Strip", 20)));
    }

    if args.autostart_check {
        println!(
            "Autostart: {}",
            if autostart::is_autostart_enabled() { "enabled" } else { "disabled" }
        );
    }
    if let Some(ref extra) = args.autostart_enable {
        let path = autostart::enable_autostart(extra)?;
        println!("Autostart enabled: {}", path.display());
    }
    if args.autostart_disable {
        autostart::disable_autostart()?;
        println!("Autostart disabled.");
    }

    if args.has_cli_actions() {
        run_cli_actions(&args, &rm)?;
        if !args.gui && !args.server {
            return Ok(());
        }
    }

    let mut sdk = SdkServer::new(rm.clone(), args.server_host.clone(), args.server_port);
    if args.server {
        sdk.start()?;
        if !args.gui && !args.has_cli_actions() {
            info!("Running in headless SDK server mode (Ctrl+C to stop)...");
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }

    let effects = EffectsEngine::new(rm.clone());
    let hw_sync = HardwareSyncEngine::new(rm.clone());

    let start_minimized = args.startminimized;
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([880.0, 560.0])
        .with_title("RustedColor");
    if let Some(icon) = tray::load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let tray_handle = tray::TrayHandle::spawn();

    eframe::run_native(
        "RustedColor",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(RustedColorGui::new(
                cc,
                rm,
                effects,
                hw_sync,
                sdk,
                tray_handle,
                start_minimized,
            )))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))?;

    Ok(())
}
