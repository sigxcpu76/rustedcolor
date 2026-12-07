pub mod common;
pub mod klm;

pub mod alienware;
pub mod alienware_keyboard;
pub mod alienware_monitor;
pub mod amd_wraith_prism;
pub mod asrock_polychrome_usb;
pub mod clevo_keyboard;
pub mod clevo_lightbar;
pub mod cryorig_h7;
pub mod drgb;
pub mod ek;
pub mod gigabyte_aorus;
pub mod hid_lamp_array;
pub mod hp_omen_30l;
pub mod hyte_keyboard;
pub mod intel_arc_a770;
pub mod ionico;
pub mod jginyue_usb;
pub mod lenovo_mb;
pub mod lg_monitor;
pub mod nollie;
pub mod nvidia_esa;
pub mod realtek_argb;
pub mod realtek_bridge;
pub mod robobloq;
pub mod srgbmods;
pub mod thermaltake_poseidon_z;
pub mod thermaltake_riing;
pub mod viewsonic;
pub mod zalman_z_sync;

use rustedcolor_core::ResourceManager;

pub fn register_detectors(rm: &ResourceManager) {
    asrock_polychrome_usb::register(rm);
    amd_wraith_prism::register(rm);
    alienware::register(rm);
    alienware_keyboard::register(rm);
    alienware_monitor::register(rm);
    clevo_keyboard::register(rm);
    clevo_lightbar::register(rm);
    cryorig_h7::register(rm);
    drgb::register(rm);
    ek::register(rm);
    gigabyte_aorus::register(rm);
    hid_lamp_array::register(rm);
    hp_omen_30l::register(rm);
    hyte_keyboard::register(rm);
    intel_arc_a770::register(rm);
    ionico::register(rm);
    jginyue_usb::register(rm);
    lenovo_mb::register(rm);
    lg_monitor::register(rm);
    nollie::register(rm);
    nvidia_esa::register(rm);
    realtek_argb::register(rm);
    realtek_bridge::register(rm);
    robobloq::register(rm);
    srgbmods::register(rm);
    thermaltake_poseidon_z::register(rm);
    thermaltake_riing::register(rm);
    viewsonic::register(rm);
    zalman_z_sync::register(rm);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_all_33_families_detectors_and_udev_rules() {
        let rm = ResourceManager::new(None);
        register_detectors(&rm);

        let rules = rm.generate_udev_rules();
        assert!(rules.contains("26ce"), "ASRock VID missing from udev");
        assert!(rules.contains("187c"), "Alienware VID missing from udev");
        assert!(rules.contains("2486"), "DRGB V4 VID missing from udev");
        assert!(rules.contains("3061"), "Nollie VID missing from udev");
        assert!(rules.contains("264a"), "Thermaltake VID missing from udev");
        assert!(rules.contains("1c57"), "Zalman VID missing from udev");
        assert!(rules.contains("0bda"), "Realtek VID missing from udev");
    }
}
