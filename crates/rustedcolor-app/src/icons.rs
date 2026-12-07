use eframe::egui;
use rustedcolor_core::DeviceType;

const MDI_FONT_BYTES: &[u8] = include_bytes!("../assets/materialdesignicons-webfont.ttf");

// Navigation & action icons (Material Design Icons v7)
pub const DEVICES: &str = "\u{F0FB0}";
pub const AUTO_FIX: &str = "\u{F0068}";
pub const THERMOMETER: &str = "\u{F050F}";
pub const FOLDER_STAR: &str = "\u{F069D}";
pub const SERVER_NETWORK: &str = "\u{F048D}";
pub const COG: &str = "\u{F0493}";
pub const PLAY: &str = "\u{F040A}";
pub const STOP: &str = "\u{F04DB}";
pub const REFRESH: &str = "\u{F0450}";
pub const PLUS: &str = "\u{F0415}";
pub const DELETE: &str = "\u{F01B4}";
pub const SAVE: &str = "\u{F0193}";
pub const PALETTE: &str = "\u{F03D8}";
pub const POWER: &str = "\u{F0425}";
pub const MOON: &str = "\u{F0594}";
pub const SUN: &str = "\u{F05A8}";
pub const FLASH: &str = "\u{F0241}";
pub const TUNE: &str = "\u{F062E}";
pub const LAYERS: &str = "\u{F0328}";
pub const SINE_WAVE: &str = "\u{F095B}";
pub const SPARKLES: &str = "\u{F0AE2}";

// Hardware device type icons
pub const CHIP: &str = "\u{F061A}";
pub const MEMORY: &str = "\u{F035B}";
pub const GPU: &str = "\u{F08AE}";
pub const FAN: &str = "\u{F0210}";
pub const LED_STRIP: &str = "\u{F1051}";
pub const KEYBOARD: &str = "\u{F030C}";
pub const MOUSE: &str = "\u{F037D}";
pub const MOUSEMAT: &str = "\u{F0570}";
pub const HEADPHONES: &str = "\u{F02CB}";
pub const GAMEPAD: &str = "\u{F0297}";
pub const LIGHTBULB: &str = "\u{F0335}";
pub const SPEAKER: &str = "\u{F04C3}";
pub const STORAGE: &str = "\u{F02CA}";
pub const CASE: &str = "\u{F01C5}";
pub const MICROPHONE: &str = "\u{F036C}";
pub const LAPTOP: &str = "\u{F0322}";
pub const MONITOR: &str = "\u{F0379}";

/// Install the bundled Material Design Icons font into `egui`'s font fallback chain.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "mdi".to_owned(),
        egui::FontData::from_static(MDI_FONT_BYTES).into(),
    );
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.push("mdi".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.push("mdi".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Map an OpenRGB `DeviceType` to its corresponding Material Design Icon glyph.
pub fn device_icon(dt: DeviceType) -> &'static str {
    match dt {
        DeviceType::Motherboard => CHIP,
        DeviceType::Dram => MEMORY,
        DeviceType::Gpu => GPU,
        DeviceType::Cooler => FAN,
        DeviceType::LedStrip => LED_STRIP,
        DeviceType::Keyboard | DeviceType::Keypad => KEYBOARD,
        DeviceType::Mouse => MOUSE,
        DeviceType::Mousemat => MOUSEMAT,
        DeviceType::Headset | DeviceType::HeadsetStand => HEADPHONES,
        DeviceType::Gamepad => GAMEPAD,
        DeviceType::Light => LIGHTBULB,
        DeviceType::Speaker => SPEAKER,
        DeviceType::Virtual => LAYERS,
        DeviceType::Storage => STORAGE,
        DeviceType::Case => CASE,
        DeviceType::Microphone => MICROPHONE,
        DeviceType::Laptop => LAPTOP,
        DeviceType::Monitor => MONITOR,
        DeviceType::Accessory | DeviceType::Unknown => DEVICES,
    }
}
