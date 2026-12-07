pub mod commander_core;
pub mod hydro_platinum;
pub mod icue_link;
pub mod peripheral;
pub mod peripheral_v2;
pub mod void_headset;

pub use commander_core::CorsairCommanderCoreController;
pub use hydro_platinum::CorsairHydroPlatinumController;
pub use icue_link::CorsairICueLinkController;
pub use peripheral::CorsairPeripheralController;
pub use peripheral_v2::CorsairPeripheralV2Controller;
pub use void_headset::CorsairVoidController;

use rustedcolor_core::{ResourceManager, UdevRuleKind};

pub fn register_detectors(rm: &ResourceManager) {
    // HID detectors for items 4–9 (items 1–3 are registered in lib.rs)
    rm.register_hid_detector(
        "Corsair Commander Core",
        Box::new(|api, devs| commander_core::detect_corsair_commander_core(api, devs)),
    );
    rm.register_hid_detector(
        "Corsair Hydro Platinum",
        Box::new(|api, devs| hydro_platinum::detect_corsair_hydro_platinum(api, devs)),
    );
    rm.register_hid_detector(
        "Corsair iCUE Link",
        Box::new(|api, devs| icue_link::detect_corsair_icue_link(api, devs)),
    );
    rm.register_hid_detector(
        "Corsair Peripheral",
        Box::new(|api, devs| peripheral::detect_corsair_peripheral(api, devs)),
    );
    rm.register_hid_detector(
        "Corsair Peripheral V2",
        Box::new(|api, devs| peripheral_v2::detect_corsair_peripheral_v2(api, devs)),
    );
    rm.register_hid_detector(
        "Corsair Void",
        Box::new(|api, devs| void_headset::detect_corsair_void(api, devs)),
    );

    // udev USB HID IDs & custom rules for ALL 9 M2 families
    // 1. Razer (full VID 0x1532 PID table, incl. 1532:00a3 Razer Cobra)
    rm.register_usb_hid_udev_ids("Razer", crate::razer::RAZER_UDEV_IDS);

    // 2. Logitech (full PID table + custom udev rules)
    rm.register_usb_hid_udev_ids("Logitech", crate::logitech_lightsync::LOGITECH_UDEV_IDS);
    for &(name, rule) in crate::logitech_lightsync::LOGITECH_CUSTOM_UDEV_RULES {
        rm.register_udev_rule(UdevRuleKind::Custom { name, rule });
    }

    // 3. Corsair Lighting Node family (7 PIDs)
    rm.register_usb_hid_udev_ids(
        "Corsair Lighting Node",
        crate::corsair_lighting_node::CORSAIR_LIGHTING_NODE_UDEV_IDS,
    );

    // 4. Corsair Commander Core family (7 PIDs)
    for spec in commander_core::COMMANDER_CORE_SPECS {
        rm.register_usb_hid_udev_ids(
            spec.name,
            &[(Some(commander_core::CORSAIR_VID), Some(spec.pid))],
        );
    }

    // 5. Corsair Hydro Platinum family (13 PIDs)
    for spec in hydro_platinum::HYDRO_PLATINUM_SPECS {
        rm.register_usb_hid_udev_ids(
            spec.name,
            &[(Some(hydro_platinum::CORSAIR_VID), Some(spec.pid))],
        );
    }

    // 6. Corsair iCUE Link System Hub (1 PID)
    rm.register_usb_hid_udev_ids(
        "Corsair iCUE Link System Hub",
        &[(
            Some(icue_link::CORSAIR_VID),
            Some(icue_link::CORSAIR_ICUE_LINK_SYSTEM_HUB_PID),
        )],
    );

    // 7. Corsair Peripheral V1 family (38 PIDs)
    for spec in peripheral::CORSAIR_PERIPHERAL_SPECS {
        rm.register_usb_hid_udev_ids(
            spec.name,
            &[(Some(peripheral::CORSAIR_VID), Some(spec.pid))],
        );
    }

    // 8. Corsair Peripheral V2 family (42 PIDs)
    for &(pid, name) in peripheral_v2::CORSAIR_V2_ALL_DETECTOR_PIDS {
        rm.register_usb_hid_udev_ids(
            name,
            &[(Some(peripheral_v2::CORSAIR_VID), Some(pid))],
        );
    }

    // 9. Corsair Void Headset family (4 PIDs)
    for spec in void_headset::VOID_SPECS {
        rm.register_usb_hid_udev_ids(
            spec.name,
            &[(Some(void_headset::CORSAIR_VID), Some(spec.pid))],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::{mock_transport::MockHidTransport, RgbColor, RgbController};

    #[test]
    fn udev_rules_include_razer_cobra_and_all_9_families() {
        let rm = ResourceManager::new(None);
        register_detectors(&rm);
        let rules = rm.generate_udev_rules();

        // 1. Razer Cobra 1532:00a3 + representative Razer PIDs
        assert!(rules.contains("1532") && rules.contains("00a3"), "missing 1532:00a3");
        assert!(rules.contains("0203"), "missing BlackWidow Chroma 0203");
        assert!(rules.contains("0f1f"), "missing Razer ARGB 0f1f");
        // 2. Logitech
        assert!(rules.contains("046d") && rules.contains("c336"), "missing Logitech G213 c336");
        assert!(rules.contains("0738") && rules.contains("2221"), "missing Logitech X56 2221");
        // 3. Corsair Lighting Node
        assert!(rules.contains("1b1c") && rules.contains("0c0b"), "missing Lighting Node Pro 0c0b");
        // 4. Corsair Commander Core
        assert!(rules.contains("0c1c"), "missing Commander Core 0c1c");
        // 5. Corsair Hydro Platinum
        assert!(rules.contains("0c18"), "missing Hydro Platinum H100i 0c18");
        // 6. Corsair iCUE Link
        assert!(rules.contains("0c3f"), "missing iCUE Link 0c3f");
        // 7. Corsair Peripheral V1
        assert!(rules.contains("1b11"), "missing Corsair K70 RGB 1b11");
        assert!(rules.contains("1ba1"), "missing Corsair K55 RGB PRO XT 1ba1");
        // 8. Corsair Peripheral V2
        assert!(rules.contains("1ba4"), "missing Corsair K55 RGB PRO 1ba4");
        assert!(rules.contains("1b9e"), "missing Corsair M65 RGB Ultra Wireless Receiver 1b9e");
        // 9. Corsair Void
        assert!(rules.contains("0a14"), "missing Corsair Void Pro 0a14");
    }

    #[test]
    fn corsair_commander_core_framing() {
        let mock = MockHidTransport::new();
        let mut ctrl = CorsairCommanderCoreController::open_with_pid(
            Box::new(mock.clone()),
            commander_core::PID_COMMANDER_CORE,
            "HID: cc".into(),
        )
        .unwrap();
        assert_eq!(ctrl.state().zones.len(), 7); // Pump + 6 Fans
        ctrl.resize_zone(1, 8).unwrap();
        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_leds().unwrap();
        let writes = mock.writes();
        assert!(!writes.is_empty());
        assert_eq!(writes[0][1], 0x08);
    }

    #[test]
    fn corsair_hydro_platinum_framing_and_pec() {
        assert_eq!(hydro_platinum::compute_pec(&[0x00, 0x01, 0x02]), 0x1B);
        let mock = MockHidTransport::new();
        let mut ctrl = CorsairHydroPlatinumController::open_with_pid(
            Box::new(mock.clone()),
            0x0C18, // H100i RGB Platinum
            "HID: hydro".into(),
        )
        .unwrap();
        assert_eq!(ctrl.state().zones.len(), 2); // Pump + Fan Header
        assert_eq!(ctrl.state().zones[0].leds_count, 16);
        ctrl.resize_zone(1, 4).unwrap();
        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        ctrl.device_update_leds().unwrap();
        let writes = mock.writes();
        assert!(!writes.is_empty());
        assert_eq!(writes[0].len(), 65);
        assert_eq!(writes[0][0], 0x00);
        // Header magic 0x3F + seq, command 0x14 (chunk 1)
        assert_eq!(writes[0][1] & 0xF8, 0x38);
    }

    #[test]
    fn corsair_icue_link_framing() {
        let mock = MockHidTransport::new();
        let mut ctrl = CorsairICueLinkController::open(
            Box::new(mock.clone()),
            "HID: icuelink".into(),
        )
        .unwrap();
        assert_eq!(ctrl.state().name, "Corsair iCUE Link System Hub");
        mock.clear();
        if !ctrl.state().colors.is_empty() {
            ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        }
        ctrl.device_update_leds().unwrap();
        let writes = mock.writes();
        assert!(!writes.is_empty());
        assert_eq!(writes[0].len(), 513);
    }

    #[test]
    fn corsair_peripheral_v1_and_k55_pro_xt_framing() {
        // K70 RGB (0x1B13)
        let mock = MockHidTransport::new();
        let mut k70 = CorsairPeripheralController::open_with_pid(
            Box::new(mock.clone()),
            0x1B13,
            "HID: k70".into(),
        )
        .unwrap();
        assert_eq!(k70.state().zones[0].name, "Keyboard");
        mock.clear();
        k70.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x80, 0x40);
        k70.device_update_leds().unwrap();
        let writes = mock.writes();
        assert!(!writes.is_empty());
        assert_eq!(writes[0].len(), 65);
        assert_eq!(writes[0][1], 0x7F);

        // K55 RGB PRO XT (0x1BA1)
        let mock_k55 = MockHidTransport::new();
        let mut k55 = CorsairPeripheralController::open_with_pid(
            Box::new(mock_k55.clone()),
            0x1BA1,
            "HID: k55xt".into(),
        )
        .unwrap();
        mock_k55.clear();
        k55.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        k55.device_update_leds().unwrap();
        let kw = mock_k55.writes();
        assert!(!kw.is_empty());
        assert_eq!(kw[0].len(), 65);
        assert_eq!(kw[0][1], 0x08);
    }

    #[test]
    fn corsair_peripheral_v2_framing() {
        let mock = MockHidTransport::new();
        let mut k55_pro = CorsairPeripheralV2Controller::open_with_pid(
            Box::new(mock.clone()),
            0x1BA4, // K55 RGB PRO
            "HID: k55pro".into(),
        )
        .unwrap();
        assert_eq!(k55_pro.state().zones.len(), 1);
        assert_eq!(k55_pro.state().leds.len(), 6);
        mock.clear();
        k55_pro.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        k55_pro.device_update_leds().unwrap();
        let writes = mock.writes();
        assert!(writes.len() >= 2);
        assert_eq!(writes[0].len(), 65);
        assert_eq!(writes[0][1], 0x08);
        assert_eq!(writes[0][2], 0x0D); // open endpoint
        assert_eq!(writes[1][2], 0x06); // block write W1
    }

    #[test]
    fn corsair_void_headset_framing() {
        let mock = MockHidTransport::new();
        let mut void = CorsairVoidController::open_with_pid(
            Box::new(mock.clone()),
            0x0A14, // Corsair Void Pro Wireless
            "HID: void".into(),
        )
        .unwrap();
        assert_eq!(void.state().zones.len(), 2);
        assert_eq!(void.state().leds.len(), 2);
        mock.clear();
        void.state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
        void.state_mut().colors[1] = RgbColor::from_rgb(0x78, 0x9A, 0xBC);
        void.device_update_leds().unwrap();
        let writes = mock.writes();
        assert_eq!(writes.len(), 2);
        assert_eq!(&writes[0][0..3], &[0xC8, 0x01, 0x00]);
        assert_eq!(&writes[1][0..8], &[0xCB, 0x06, 0x1C, 0x12, 0x16, 0x34, 0x17, 0x56]);
        assert_eq!(&writes[1][8..14], &[0x1D, 0x78, 0x18, 0x9A, 0x19, 0xBC]);
    }

    #[test]
    fn k55_pro_xt_and_peripheral_v1_hardware_modes_and_v2_slipstream_retry() {
        // 1. K55 PRO XT hardware mode sends 0x08 0x0D, 0x08 0x09, color+filler, and 0x08 0x05 commit
        let mock_k55 = MockHidTransport::new();
        let mut k55 = CorsairPeripheralController::open_with_pid(
            Box::new(mock_k55.clone()),
            0x1BA1,
            "HID: k55xt".into(),
        )
        .unwrap();
        let static_idx = k55.state().find_mode_index("Static").unwrap();
        k55.state_mut().active_mode = static_idx;
        mock_k55.clear();
        k55.device_update_mode().unwrap();
        let kw = mock_k55.writes();
        assert!(kw.iter().any(|p| p[1] == 0x08 && p[2] == 0x0D));
        assert!(kw.iter().any(|p| p[1] == 0x08 && p[2] == 0x09));
        assert!(kw.iter().any(|p| p[1] == 0x08 && p[2] == 0x07));
        assert!(kw.iter().any(|p| p[1] == 0x08 && p[2] == 0x05));

        // 2. Peripheral V1 (K70 RGB MK.2 0x1B49) hardware mode sends "lght_00.d" and 0x17 0x09 / 0x08
        let mock_k70 = MockHidTransport::new();
        let mut k70 = CorsairPeripheralController::open_with_pid(
            Box::new(mock_k70.clone()),
            0x1B49,
            "HID: k70mk2".into(),
        )
        .unwrap();
        let k70_pulse = k70.state().find_mode_index("ColorPulse").unwrap();
        k70.state_mut().active_mode = k70_pulse;
        mock_k70.clear();
        k70.device_update_mode().unwrap();
        let w70 = mock_k70.writes();
        assert!(w70.iter().any(|p| p[1] == 0x07 && p[2] == 0x17 && p[3] == 0x05 && &p[5..14] == b"lght_00.d"));
        assert!(w70.iter().any(|p| p[1] == 0x07 && p[2] == 0x17 && p[3] == 0x09));
        assert!(w70.iter().any(|p| p[1] == 0x07 && p[2] == 0x17 && p[3] == 0x08));

        // 3. Peripheral V2 Slipstream receiver retries PID 0x12 probe on zero/busy reply
        let mock_slip = MockHidTransport::new();
        mock_slip.push_read_response(vec![0u8; 65]); // attempt 1 returns 0
        let mut pid_resp = vec![0u8; 65];
        pid_resp[3] = 0xA4; // K55 RGB PRO 0x1BA4
        pid_resp[4] = 0x1B;
        mock_slip.push_read_response(pid_resp);
        let slip = CorsairPeripheralV2Controller::open_with_pid(
            Box::new(mock_slip.clone()),
            0x1BA6, // Slipstream Wireless Receiver HW
            "HID: slip".into(),
        )
        .unwrap();
        assert_eq!(slip.state().leds.len(), 6);
    }
}
