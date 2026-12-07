pub mod asus_tuf_laptop;
pub mod corsair_device_guard;
pub mod debug_controller;
pub mod faustus;
pub mod framework_desktop;
pub mod gigabyte_superio;
pub mod hp_omen_laptop;
pub mod linux_led;
pub mod msi_rgb;
pub mod nvidia_illumination;
pub mod retroid_ayn;
pub mod seagate;
pub mod valve_steam_machine;

pub use asus_tuf_laptop::AsusTufLaptopLinuxController;
pub use corsair_device_guard::{CORSAIR_DEVICE_GUARD_MUTEX_NAME, CorsairDeviceGuard, DeviceGuard};
pub use debug_controller::DebugController;
pub use faustus::FaustusController;
pub use framework_desktop::FrameworkDesktopController;
pub use gigabyte_superio::GigabyteSuperIoRgbController;
pub use hp_omen_laptop::HpOmenLaptopController;
pub use linux_led::LinuxLedController;
pub use msi_rgb::MsiRgbController;
pub use nvidia_illumination::NvidiaIlluminationV1Controller;
pub use retroid_ayn::RetroidAynController;
pub use seagate::SeagateController;
pub use valve_steam_machine::ValveSteamMachineLinuxController;

use rustedcolor_core::{ResourceManager, UdevRuleKind};

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_platform_detector(
        "ASUS TUF Laptop",
        Box::new(|_| asus_tuf_laptop::detect_asus_tuf_laptop()),
    );
    rm.register_platform_detector(
        "Debug Controllers",
        Box::new(debug_controller::detect_debug_controllers),
    );
    rm.register_platform_detector("Faustus", Box::new(|_| faustus::detect_faustus()));
    rm.register_platform_detector(
        "Framework Desktop",
        Box::new(|_| framework_desktop::detect_framework_desktop()),
    );
    rm.register_platform_detector(
        "Gigabyte RGB",
        Box::new(|_| gigabyte_superio::detect_gigabyte_superio()),
    );
    rm.register_platform_detector(
        "HP Omen 4-Zone Laptop Keyboard",
        Box::new(|_| hp_omen_laptop::detect_hp_omen_laptop()),
    );
    rm.register_platform_detector("Linux LED", Box::new(linux_led::detect_linux_led));
    rm.register_platform_detector("MSI-RGB", Box::new(|_| msi_rgb::detect_msi_rgb()));
    rm.register_platform_detector(
        "Nvidia NvAPI Illumination",
        Box::new(|_| nvidia_illumination::detect_nvidia_illumination()),
    );
    rm.register_platform_detector(
        "Retroid/AYN RGB",
        Box::new(|_| retroid_ayn::detect_retroid_ayn()),
    );
    rm.register_platform_detector(
        "Seagate Firecuda HDD",
        Box::new(|_| seagate::detect_seagate()),
    );
    rm.register_platform_detector(
        "Valve Steam Machine",
        Box::new(|_| valve_steam_machine::detect_valve_steam_machine()),
    );

    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "ASUS TUF Laptops (asus-wmi)",
        rule: "ACTION==\"add\", SUBSYSTEM==\"leds\", KERNEL==\"asus::kbd_backlight\", RUN+=\"/usr/bin/env chmod a+w /sys%p/kbd_rgb_mode\"\nACTION==\"add\", SUBSYSTEM==\"leds\", KERNEL==\"asus::kbd_backlight\", RUN+=\"/usr/bin/env chmod a+w /sys%p/brightness\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "ASUS TUF Laptops (faustus)",
        rule: "ACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_blue\"\nACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_flags\"\nACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_green\"\nACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_mode\"\nACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_red\"\nACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_set\"\nACTION==\"add\", SUBSYSTEM==\"platform\", KERNEL==\"faustus\", RUN+=\"/usr/bin/env chmod a+w /sys/bus/platform/devices/%k/kbbl/kbbl_speed\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Framework Desktop",
        rule: "SUBSYSTEM==\"misc\", KERNEL==\"cros_ec\", ATTR{[dmi/id]board_vendor}==\"Framework\", ATTR{[dmi/id]product_name}==\"Desktop*\", TAG+=\"uaccess\", TAG+=\"Framework_Desktop\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Retroid/AYN RGB",
        rule: "SUBSYSTEM==\"leds\", KERNEL==\"rgb:*\", TAG+=\"uaccess\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Seagate Firecuda HDD",
        rule: "SUBSYSTEM==\"scsi_generic\", KERNEL==\"sg[0-9]*\", ATTRS{vendor}==\"Seagate*\", ATTRS{model}==\"FireCuda HDD*\", TAG+=\"uaccess\", TAG+=\"Seagate_Firecuda_HDD\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Valve Steam Machine",
        rule: "SUBSYSTEM==\"leds\", KERNEL==\"valve-leds[0-9]*\", TAG+=\"uaccess\"",
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_detectors_and_udev_rules() {
        let dir = std::env::temp_dir().join(format!(
            "rustedcolor_platform_mod_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("OpenRGB.json"),
            r#"{
                "DebugDevices": {
                    "devices": [{ "type": "argb", "name": "Platform Test ARGB" }]
                }
            }"#,
        )
        .unwrap();
        let rm = ResourceManager::new(Some(dir.clone()));
        register_detectors(&rm);

        let rules = rm.generate_udev_rules();
        assert!(rules.contains("KERNEL==\"port\", TAG+=\"uaccess\""));
        assert!(rules.contains("asus::kbd_backlight"));
        assert!(rules.contains("KERNEL==\"faustus\""));
        assert!(rules.contains("KERNEL==\"cros_ec\""));
        assert!(rules.contains("KERNEL==\"rgb:*\""));
        assert!(rules.contains("KERNEL==\"sg[0-9]*\""));
        assert!(rules.contains("KERNEL==\"valve-leds[0-9]*\""));

        // Verify detect_devices runs cleanly on Linux without panicking and picks up DebugDevices.
        let count = rm.detect_devices().unwrap();
        assert!(count >= 1);
        let ctrls = rm.controllers();
        assert!(ctrls.iter().any(|c| c.lock().state().name == "Platform Test ARGB"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
