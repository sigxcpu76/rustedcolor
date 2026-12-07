pub mod asus_aura_core;
pub mod asus_legacy_usb;
pub mod asus_monitor;
pub mod hyperx_microphone;
pub mod hyperx_microphone_v2;
pub mod hyperx_mousemat;
pub mod msi_3zone;
pub mod msi_clutch;
pub mod msi_keyboard;
pub mod msi_laptop;
pub mod msi_monitor;
pub mod msi_optix;
pub mod msi_vigor;
pub mod nzxt_hue1;
pub mod nzxt_kraken;
pub mod nzxt_mouse;

use rustedcolor_core::ResourceManager;

pub fn register_detectors(rm: &ResourceManager) {
    // Register HID detectors for all 16 sibling controllers
    rm.register_hid_detector("ASUS Aura Core", Box::new(asus_aura_core::detect_asus_aura_core));
    rm.register_hid_detector("ASUS Legacy USB", Box::new(asus_legacy_usb::detect_asus_legacy_usb));
    rm.register_hid_detector("ASUS Monitor", Box::new(asus_monitor::detect_asus_monitor));
    rm.register_hid_detector("MSI 3-Zone Laptop", Box::new(msi_3zone::detect_msi_3zone));
    rm.register_hid_detector("MSI Clutch GM11", Box::new(msi_clutch::detect_msi_clutch));
    rm.register_hid_detector("MSI Keyboard", Box::new(msi_keyboard::detect_msi_keyboard));
    rm.register_hid_detector("MSI Laptop", Box::new(msi_laptop::detect_msi_laptop));
    rm.register_hid_detector("MSI Monitor", Box::new(msi_monitor::detect_msi_monitor));
    rm.register_hid_detector("MSI Optix", Box::new(msi_optix::detect_msi_optix));
    rm.register_hid_detector("MSI Vigor GK30", Box::new(msi_vigor::detect_msi_vigor));
    rm.register_hid_detector("HyperX Microphone", Box::new(hyperx_microphone::detect_hyperx_microphone));
    rm.register_hid_detector("HyperX Microphone V2", Box::new(hyperx_microphone_v2::detect_hyperx_microphone_v2));
    rm.register_hid_detector("HyperX Mousemat", Box::new(hyperx_mousemat::detect_hyperx_mousemat));
    rm.register_hid_detector("NZXT Hue 1", Box::new(nzxt_hue1::detect_nzxt_hue1));
    rm.register_hid_detector("NZXT Kraken", Box::new(nzxt_kraken::detect_nzxt_kraken));
    rm.register_hid_detector("NZXT Mouse", Box::new(nzxt_mouse::detect_nzxt_mouse));

    // Register USB HID udev IDs for ALL 24 M3 controller families
    // 1. AsusAuraUSBController
    let aura_usb_ids = crate::asus_aura_usb::asus_aura_usb_udev_ids();
    rm.register_usb_hid_udev_ids("ASUS Aura USB", &aura_usb_ids);
    // 2. AsusAuraCoreController
    rm.register_usb_hid_udev_ids("ASUS Aura Core", asus_aura_core::ASUS_AURA_CORE_UDEV_IDS);
    // 3. AsusLegacyUSBController
    rm.register_usb_hid_udev_ids("ASUS Legacy USB", asus_legacy_usb::ASUS_LEGACY_USB_UDEV_IDS);
    // 4. AsusMonitorController
    rm.register_usb_hid_udev_ids("ASUS Monitor", asus_monitor::ASUS_MONITOR_UDEV_IDS);
    // 5. GigabyteRGBFusion2USBController
    rm.register_usb_hid_udev_ids(
        "Gigabyte RGB Fusion 2 USB",
        crate::gigabyte_fusion2_usb::GIGABYTE_FUSION2_USB_UDEV_IDS,
    );
    // 6. MSIMotherboardController
    let msi_mb_ids = crate::msi_mystic_light::msi_motherboard_udev_ids();
    rm.register_usb_hid_udev_ids("MSI Mystic Light", &msi_mb_ids);
    // 7. MSI3ZoneController
    rm.register_usb_hid_udev_ids("MSI 3-Zone Laptop", msi_3zone::MSI_3ZONE_UDEV_IDS);
    // 8. MSIClutchController
    rm.register_usb_hid_udev_ids("MSI Clutch GM11", msi_clutch::MSI_CLUTCH_UDEV_IDS);
    // 9. MSIKeyboardController
    rm.register_usb_hid_udev_ids("MSI Keyboard", msi_keyboard::MSI_KEYBOARD_UDEV_IDS);
    // 10. MSILaptopController
    rm.register_usb_hid_udev_ids("MSI Laptop", msi_laptop::MSI_LAPTOP_UDEV_IDS);
    // 11. MSIMonitorController
    rm.register_usb_hid_udev_ids("MSI Monitor", msi_monitor::MSI_MONITOR_UDEV_IDS);
    // 12. MSIOptixController
    rm.register_usb_hid_udev_ids("MSI Optix", msi_optix::MSI_OPTIX_UDEV_IDS);
    // 13. MSIVigorController
    rm.register_usb_hid_udev_ids("MSI Vigor GK30", msi_vigor::MSI_VIGOR_UDEV_IDS);
    // 14. SteelSeriesController
    rm.register_usb_hid_udev_ids("SteelSeries", crate::steelseries::STEELSERIES_UDEV_IDS);
    // 15. HyperXKeyboardController
    rm.register_usb_hid_udev_ids("HyperX Keyboard", crate::hyperx::HYPERX_KEYBOARD_UDEV_IDS);
    // 16. HyperXMouseController
    rm.register_usb_hid_udev_ids("HyperX Mouse", crate::hyperx::HYPERX_MOUSE_UDEV_IDS);
    // 17. HyperXMicrophoneController
    rm.register_usb_hid_udev_ids("HyperX Microphone", hyperx_microphone::HYPERX_MICROPHONE_UDEV_IDS);
    // 18. HyperXMicrophoneV2Controller
    rm.register_usb_hid_udev_ids("HyperX Microphone V2", hyperx_microphone_v2::HYPERX_MICROPHONE_V2_UDEV_IDS);
    // 19. HyperXMousematController
    rm.register_usb_hid_udev_ids("HyperX Mousemat", hyperx_mousemat::HYPERX_MOUSEMAT_UDEV_IDS);
    // 20. NZXTHue2Controller
    rm.register_usb_hid_udev_ids("NZXT Hue 2", crate::nzxt_hue2::NZXT_HUE2_UDEV_IDS);
    // 21. NZXTHue1Controller
    rm.register_usb_hid_udev_ids("NZXT Hue 1", nzxt_hue1::NZXT_HUE1_UDEV_IDS);
    // 22. NZXTKrakenController
    rm.register_usb_hid_udev_ids("NZXT Kraken", nzxt_kraken::NZXT_KRAKEN_UDEV_IDS);
    // 23. NZXTMouseController
    rm.register_usb_hid_udev_ids("NZXT Mouse", nzxt_mouse::NZXT_MOUSE_UDEV_IDS);
    // 24. WootingKeyboardController
    rm.register_usb_hid_udev_ids("Wooting", crate::qmk_wooting::WOOTING_UDEV_IDS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use rustedcolor_core::{HidDeviceInfo, RgbColor, RgbController};
    use std::ffi::CString;

    fn mk_info(vid: u16, pid: u16, iface: i32, up: u16, u: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: String::new(),
            product_string: String::new(),
            interface_number: iface,
            usage_page: up,
            usage: u,
        }
    }

    #[test]
    fn udev_rules_cover_all_24_m3_families() {
        let rm = ResourceManager::new(None);
        register_detectors(&rm);
        let rules = rm.generate_udev_rules();
        for expected in [
            "048d", "5711", "8950", "0414", "a100", // Gigabyte
            "0b05", "19af", "1854", "1ba3",         // ASUS
            "1462", "7d25", "1770", "0db0", "0d11", // MSI
            "1038", "1838", "1610",                 // SteelSeries / MSI Laptop
            "0951", "1711", "03f0", "02b5", "1705", // HyperX
            "1e71", "2001", "1714", "170e", "2100", // NZXT
            "31e3", "03eb", "ff01", "1400",         // Wooting
        ] {
            assert!(rules.contains(expected), "missing udev token {expected}");
        }
    }

    #[test]
    fn asus_siblings_framing_and_detection() {
        // Aura Core Keyboard
        let m1 = MockHidTransport::new();
        m1.push_feature_response(vec![0x5D; 64]);
        let mut core = asus_aura_core::AsusAuraCoreController::open_core(Box::new(m1.clone()), 0x1854, "HID: 0".into()).unwrap();
        assert_eq!(core.state().colors.len(), 4);
        m1.clear();
        core.state_mut().set_led(0, RgbColor::RED).unwrap();
        core.device_update_leds().unwrap();
        assert_eq!(m1.feature_reports_sent().len(), 5);
        assert_eq!(&m1.feature_reports_sent()[0][..3], &[0x5D, 0xB3, 0x01]);

        // Legacy Cerberus
        assert_eq!(asus_legacy_usb::match_asus_legacy_usb(&mk_info(0x195D, 0x2047, 1, 0xFF01, 1)), Some(asus_legacy_usb::AsusLegacyKind::CerberusMech));
        let m2 = MockHidTransport::new();
        let mut leg = asus_legacy_usb::AsusLegacyUsbController::open(Box::new(m2.clone()), asus_legacy_usb::AsusLegacyKind::StrixClaw, "HID: 1".into()).unwrap();
        assert_eq!(leg.state().zones.len(), 2);
        leg.device_update_leds().unwrap();
        assert_eq!(&m2.feature_reports_sent()[0][..3], &[0x07, 0x07, 0x01]);

        // ASUS Monitor
        assert_eq!(asus_monitor::match_asus_monitor(&mk_info(0x0B05, 0x1BA3, 1, 0xFF72, 0x00A1)), Some("Asus ROG STRIX XG27AQDMG"));
        let m3 = MockHidTransport::new();
        let mut mon = asus_monitor::AsusMonitorController::open(Box::new(m3.clone()), "Asus ROG STRIX XG27AQDMG", "HID: 2".into()).unwrap();
        m3.clear();
        mon.state_mut().set_led(0, RgbColor::GREEN).unwrap();
        mon.device_update_leds().unwrap();
        assert_eq!(&m3.writes()[0][..8], &[0xEC, 0x40, 0x84, 0x00, 12, 0x00, 0xFF, 0x00]);
    }

    #[test]
    fn msi_siblings_framing_and_detection() {
        // 3-Zone
        let m1 = MockHidTransport::new();
        let mut z3 = msi_3zone::Msi3ZoneController::open(Box::new(m1.clone()), "HID: 0".into()).unwrap();
        z3.state_mut().set_led(0, RgbColor::BLUE).unwrap();
        z3.device_update_leds().unwrap();
        assert_eq!(m1.feature_reports_sent().len(), 7);
        assert_eq!(m1.feature_reports_sent()[0], vec![0x01, 0x02, 0x40, 1, 0, 0, 255, 0xEC]);

        // Clutch GM11
        assert!(msi_clutch::matches_msi_clutch(&mk_info(0x0DB0, 0x0D11, 2, 0xFF00, 0xFF00)));
        let m2 = MockHidTransport::new();
        let mut gm = msi_clutch::MsiClutchController::open(Box::new(m2.clone()), "HID: 1".into()).unwrap();
        gm.device_update_leds().unwrap();
        assert_eq!(m2.feature_reports_sent().len(), 5);
        assert_eq!(m2.writes()[0].len(), 33);
        assert_eq!(m2.writes()[0][32], 0xD0);

        // MSI Keyboard MS-1565 & ML64
        assert_eq!(msi_keyboard::match_msi_keyboard(&mk_info(0x1462, 0x1601, 0, 0x00FF, 0x01)), Some(msi_keyboard::MsiKeyboardKind::Kb1565));
        let m3 = MockHidTransport::new();
        let mut kb = msi_keyboard::MsiKeyboardController::open(Box::new(m3.clone()), 0x1562, msi_keyboard::MsiKeyboardKind::MysticLight64, "HID: 2".into()).unwrap();
        kb.device_update_leds().unwrap();
        assert_eq!(m3.feature_reports_sent()[0][0], 0x02);

        // MSI Laptop
        let m4 = MockHidTransport::new();
        let mut lap = msi_laptop::MsiLaptopController::open(Box::new(m4.clone()), "MSI GE68HX Lightbar", msi_laptop::MsiLaptopKind::KlcLightbar, "HID: 3".into()).unwrap();
        assert_eq!(lap.state().colors.len(), 53);
        lap.device_update_leds().unwrap();
        assert_eq!(m4.feature_reports_sent().len(), 2);
        assert_eq!(m4.writes()[0][1], 0x0D);

        // MSI Monitor + Optix + Vigor
        assert!(msi_monitor::matches_msi_monitor(&mk_info(0x1462, 0x3FA4, 0, 0x01, 0)));
        assert!(msi_optix::matches_msi_optix(&mk_info(0x1462, 0x3FA4, 0, 0xFF00, 1)));
        assert!(msi_vigor::matches_msi_vigor(&mk_info(0x0DB0, 0x0B30, 1, 0xFF01, 1)));
        let m5 = MockHidTransport::new();
        let mut mon = msi_monitor::MsiMonitorController::open(Box::new(m5.clone()), "HID: 4".into()).unwrap();
        m5.clear();
        mon.device_update_leds().unwrap();
        assert_eq!(m5.feature_reports_sent()[0][0], 0x71);
        let m6 = MockHidTransport::new();
        let mut opt = msi_optix::MsiOptixController::open(Box::new(m6.clone()), "HID: 5".into()).unwrap();
        opt.device_update_leds().unwrap();
        assert_eq!(m6.feature_reports_sent()[0].len(), 168);
        let m7 = MockHidTransport::new();
        let mut vig = msi_vigor::MsiVigorController::open(Box::new(m7.clone()), "HID: 6".into()).unwrap();
        vig.state_mut().set_led(0, RgbColor::GREEN).unwrap(); // index 2
        vig.device_update_leds().unwrap();
        assert_eq!(m7.feature_reports_sent()[0][3], 0x20);
    }

    #[test]
    fn hyperx_and_nzxt_siblings_framing_and_detection() {
        // HyperX Mic V1 & V2
        assert_eq!(hyperx_microphone::match_hyperx_microphone(&mk_info(0x0951, 0x171F, 0, 0, 0)), Some("HyperX Quadcast S"));
        let hm1 = MockHidTransport::new();
        let mut mic1 = hyperx_microphone::HyperXMicrophoneController::open(Box::new(hm1.clone()), "HyperX Quadcast S", "HID: 0".into()).unwrap();
        mic1.state_mut().set_led(0, RgbColor::RED).unwrap();
        mic1.device_update_leds().unwrap();
        assert_eq!(&hm1.feature_reports_sent()[0][1..5], &[0x81, 255, 0, 0]);
        assert_eq!(&hm1.feature_reports_sent()[1][1..3], &[0x04, 0xF2]);

        assert!(hyperx_microphone_v2::matches_hyperx_microphone_v2(&mk_info(0x03F0, 0x02B5, 1, 0xFF13, 0xFF00)));
        let hm2 = MockHidTransport::new();
        let mut mic2 = hyperx_microphone_v2::HyperXMicrophoneV2Controller::open(Box::new(hm2.clone()), "HID: 1".into()).unwrap();
        assert_eq!(mic2.state().colors.len(), 108);
        mic2.device_update_leds().unwrap();
        assert_eq!(hm2.writes().len(), 7);
        assert_eq!(&hm2.writes()[0][..3], &[0x44, 0x01, 0x06]);

        // HyperX Mousemat
        assert_eq!(hyperx_mousemat::match_hyperx_mousemat(&mk_info(0x0951, 0x1705, 0, 0, 0)), Some("HyperX Fury Ultra"));
        let hm3 = MockHidTransport::new();
        let mut mat = hyperx_mousemat::HyperXMousematController::open(Box::new(hm3.clone()), 0x1705, "HyperX Fury Ultra", "HID: 2".into()).unwrap();
        assert_eq!(mat.state().colors.len(), 20);
        mat.device_update_leds().unwrap();
        assert_eq!(hm3.feature_reports_sent().len(), 3);

        // NZXT Hue 1
        let nh1 = MockHidTransport::new();
        let mut resp = vec![0u8; 21];
        resp[0x0B] = 2; resp[0x0E] = 1; resp[0x10] = 0; resp[0x11] = 2; // 2x10 = 20 LEDs
        nh1.push_read_response(resp);
        let mut hue1 = nzxt_hue1::NzxtHue1Controller::open(Box::new(nh1.clone()), "HID: 3".into()).unwrap();
        assert_eq!(hue1.state().colors.len(), 20);
        nh1.clear();
        hue1.state_mut().set_led(0, RgbColor::from_rgb(0x11, 0x22, 0x33)).unwrap();
        hue1.device_update_leds().unwrap();
        assert_eq!(&nh1.writes()[0][..8], &[0x02, 0x4B, 0x00, 0x00, 0x00, 0x22, 0x11, 0x33]);

        // NZXT Kraken X2/M2
        let nk = MockHidTransport::new();
        let mut krk = nzxt_kraken::NzxtKrakenController::open(Box::new(nk.clone()), "NZXT Kraken X2", "HID: 4".into()).unwrap();
        assert_eq!(krk.state().colors.len(), 9);
        krk.state_mut().set_led(0, RgbColor::from_rgb(0x10, 0x20, 0x30)).unwrap();
        krk.device_update_leds().unwrap();
        assert_eq!(&nk.writes()[0][..8], &[0x02, 0x4C, 0x00, 0x00, 0x00, 0x20, 0x10, 0x30]); // logo G/R swap

        // NZXT Mouse Lift
        assert!(nzxt_mouse::matches_nzxt_mouse(&mk_info(0x1E71, 0x2100, 0, 0xFFCA, 1)));
        let nm = MockHidTransport::new();
        let mut lift = nzxt_mouse::NzxtMouseController::open(Box::new(nm.clone()), "HID: 5".into()).unwrap();
        assert_eq!(lift.state().colors.len(), 6);
        nm.clear();
        lift.state_mut().set_led(0, RgbColor::RED).unwrap();
        lift.device_update_leds().unwrap();
        assert_eq!(&nm.writes()[0][33..36], &[255, 0, 0]);
    }
}
