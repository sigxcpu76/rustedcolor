pub mod ddp;
pub mod e131;
pub mod elgato;
pub mod espurna_yeelight;
pub mod govee;
pub mod kasa_lifx_wiz;
pub mod led_strip;
pub mod lian_li;
pub mod multi_serial_hid_usb;
pub mod nanoleaf_hue;
pub mod serial_advanced;
pub mod serial_simple;
pub mod usb_direct;
pub mod util;

#[cfg(test)]
mod tests;

use rustedcolor_core::{ResourceManager, UdevRuleKind};

pub fn register_detectors(rm: &ResourceManager) {
    // ------------------------------------------------------------------------
    // Settings-configured Network / Serial / I2C / DMX / FanBus detectors
    // ------------------------------------------------------------------------
    rm.register_settings_detector("DDP", Box::new(ddp::detect_ddp));
    rm.register_settings_detector("E1.31", Box::new(e131::detect_e131));
    rm.register_settings_detector("Elgato Key Light", Box::new(elgato::detect_elgato_keylight));
    rm.register_settings_detector(
        "Elgato Light Strip",
        Box::new(elgato::detect_elgato_lightstrip),
    );
    rm.register_settings_detector("Espurna", Box::new(espurna_yeelight::detect_espurna));
    rm.register_settings_detector("Yeelight", Box::new(espurna_yeelight::detect_yeelight));
    rm.register_settings_detector("Govee", Box::new(govee::detect_govee));
    rm.register_settings_detector("Kasa Smart", Box::new(kasa_lifx_wiz::detect_kasa_smart));
    rm.register_settings_detector("LIFX", Box::new(kasa_lifx_wiz::detect_lifx));
    rm.register_settings_detector("Philips Wiz", Box::new(kasa_lifx_wiz::detect_philips_wiz));
    rm.register_settings_detector("Nanoleaf", Box::new(nanoleaf_hue::detect_nanoleaf));
    rm.register_settings_detector("Philips Hue", Box::new(nanoleaf_hue::detect_philips_hue));
    rm.register_settings_detector("LED Strip", Box::new(led_strip::detect_led_strip));
    rm.register_settings_detector("DMX", Box::new(serial_simple::detect_dmx));
    rm.register_settings_detector("FanBus", Box::new(serial_simple::detect_fanbus));

    // ------------------------------------------------------------------------
    // USB Serial detectors
    // ------------------------------------------------------------------------
    rm.register_serial_detector("Arctic RGB", Box::new(serial_simple::detect_arctic));
    rm.register_serial_detector("BlinkyTape", Box::new(serial_simple::detect_blinkytape));
    rm.register_serial_detector("Dygma Raise", Box::new(serial_simple::detect_dygma_raise));
    rm.register_serial_detector("HYTE Nexus", Box::new(serial_advanced::detect_hyte_nexus));
    rm.register_serial_detector("NZXT Hue+", Box::new(serial_advanced::detect_nzxt_hue_plus));
    rm.register_serial_detector(
        "Skydimo Serial",
        Box::new(serial_advanced::detect_skydimo_serial),
    );
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    rm.register_serial_detector(
        "HYTE CNVS Mousemat (Serial)",
        Box::new(multi_serial_hid_usb::detect_hyte_mousemat_serial),
    );

    // ------------------------------------------------------------------------
    // HID detectors
    // ------------------------------------------------------------------------
    rm.register_hid_detector(
        "JGINYUE Internal USB V2",
        Box::new(multi_serial_hid_usb::detect_jginyue_internal_usb_v2),
    );
    rm.register_hid_detector("Lian Li HID", Box::new(lian_li::detect_lian_li_hid));

    // ------------------------------------------------------------------------
    // Direct libusb detectors
    // ------------------------------------------------------------------------
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    rm.register_usb_detector(
        "HYTE CNVS Mousemat (USB)",
        Box::new(multi_serial_hid_usb::detect_hyte_mousemat_usb),
    );
    rm.register_usb_detector("Philips amBX", Box::new(usb_direct::detect_ambx));
    rm.register_usb_detector(
        "Corsair H100i v2",
        Box::new(usb_direct::detect_corsair_hydro2),
    );
    rm.register_usb_detector(
        "Corsair Hydro PRO",
        Box::new(usb_direct::detect_corsair_hydro),
    );
    rm.register_usb_detector(
        "Thrustmaster Sol",
        Box::new(usb_direct::detect_thrustmaster_sol),
    );
    rm.register_usb_detector("Lian Li USB", Box::new(lian_li::detect_lian_li_usb));

    // ------------------------------------------------------------------------
    // udev rules & USB/HID/Serial VID/PID registrations
    // ------------------------------------------------------------------------
    rm.register_usb_hid_vid_pids(
        "Arctic RGB",
        &[(serial_simple::ARCTIC_VID, serial_simple::ARCTIC_PID)],
    );
    rm.register_usb_hid_vid_pids(
        "BlinkyTape",
        &[(
            serial_simple::BLINKINLABS_VID,
            serial_simple::BLINKYTAPE_PID,
        )],
    );
    rm.register_usb_hid_vid_pids(
        "Dygma Raise",
        &[(
            serial_simple::DYGMA_RAISE_VID,
            serial_simple::DYGMA_RAISE_PID,
        )],
    );
    rm.register_usb_hid_vid_pids(
        "HYTE Nexus",
        &[
            (serial_advanced::HYTE_VID, serial_advanced::HYTE_THICC_Q60_PID),
            (
                serial_advanced::HYTE_VID,
                serial_advanced::HYTE_NEXUS_PORTAL_NP50_PID,
            ),
        ],
    );
    rm.register_usb_hid_vid_pids(
        "NZXT Hue+",
        &[(
            serial_advanced::NZXT_HUE_PLUS_VID,
            serial_advanced::NZXT_HUE_PLUS_PID,
        )],
    );
    rm.register_usb_hid_vid_pids(
        "Skydimo Serial",
        &[(
            serial_advanced::SKYDIMO_SERIAL_VID,
            serial_advanced::SKYDIMO_SERIAL_PID,
        )],
    );
    rm.register_usb_hid_vid_pids(
        "JGINYUE Internal USB V2",
        &[(
            multi_serial_hid_usb::JGINYUE_VID,
            multi_serial_hid_usb::JGINYUE_V2_PID,
        )],
    );
    rm.register_usb_hid_vid_pids(
        "HYTE CNVS Mousemat",
        &[
            (
                multi_serial_hid_usb::HYTE_MOUSEMAT_VID,
                multi_serial_hid_usb::HYTE_CNVS_HW_VER_1_PID,
            ),
            (
                multi_serial_hid_usb::HYTE_MOUSEMAT_VID,
                multi_serial_hid_usb::HYTE_CNVS_HW_VER_2_PID,
            ),
        ],
    );
    rm.register_usb_hid_vid_pids("Philips amBX", &[(usb_direct::AMBX_VID, usb_direct::AMBX_PID)]);
    rm.register_usb_hid_vid_pids(
        "Corsair H100i v2",
        &[(usb_direct::CORSAIR_HYDRO_VID, usb_direct::CORSAIR_H100I_V2_PID)],
    );
    rm.register_usb_hid_vid_pids(
        "Corsair Hydro PRO",
        &[
            (usb_direct::CORSAIR_HYDRO_VID, usb_direct::CORSAIR_H150I_PRO_PID),
            (usb_direct::CORSAIR_HYDRO_VID, usb_direct::CORSAIR_H115I_PRO_PID),
            (usb_direct::CORSAIR_HYDRO_VID, usb_direct::CORSAIR_H100I_PRO_PID),
        ],
    );
    rm.register_usb_hid_vid_pids(
        "Thrustmaster Sol",
        &[
            (usb_direct::THRUSTMASTER_VID, usb_direct::TM_F16_RIGHT_PID),
            (usb_direct::THRUSTMASTER_VID, usb_direct::TM_F18_RIGHT_PID),
            (usb_direct::THRUSTMASTER_VID, usb_direct::TM_SOL_R_RIGHT_PID),
            (usb_direct::THRUSTMASTER_VID, usb_direct::TM_F16_LEFT_PID),
            (usb_direct::THRUSTMASTER_VID, usb_direct::TM_F18_LEFT_PID),
            (usb_direct::THRUSTMASTER_VID, usb_direct::TM_SOL_R_LEFT_PID),
        ],
    );
    rm.register_usb_hid_vid_pids(
        "Lian Li",
        &[
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_SL_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_AL_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_SLINF_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_SLV2_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_ALV2_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_UNI_HUB_SLV2_V05_PID),
            (lian_li::LIAN_LI_ENE_VID, lian_li::LIAN_LI_STRIMER_L_CONNECT_PID),
            (lian_li::LIAN_LI_NUVOTON_VID, lian_li::LIAN_LI_GAII_TRINITY_PID),
            (
                lian_li::LIAN_LI_NUVOTON_VID,
                lian_li::LIAN_LI_GAII_TRINITY_PERF_PID,
            ),
            (
                lian_li::LIAN_LI_NUVOTON_VID,
                lian_li::LIAN_LI_UNIVERSAL_SCREEN_PID,
            ),
        ],
    );

    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Arctic RGB controller",
        rule: "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"1a86\", ATTRS{idProduct}==\"7523\", TAG+=\"uaccess\", TAG+=\"Arctic_RGB_controller\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Dygma Raise",
        rule: "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"1209\", ATTRS{idProduct}==\"2201\", TAG+=\"uaccess\", TAG+=\"Dygma_Raise\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Lian Li Uni Hub",
        rule: "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"0cf2\", ATTRS{idProduct}==\"7750\", TAG+=\"uaccess\", TAG+=\"Lian_Li_Uni_Hub\"",
    });
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Lian Li Universal Screen",
        rule: "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"0416\", ATTRS{idProduct}==\"8050\", TAG+=\"uaccess\", TAG+=\"Lian_Li_Universal_Screen\"",
    });
}
