use std::ffi::CString;
use std::sync::Arc;

use rustedcolor_core::mock_transport::MockHidTransport;
use rustedcolor_core::{
    HidDeviceInfo, ModeColorMode, ModeDirection, ResourceManager, RgbColor, RgbController,
    ZoneType,
};

use super::*;

fn evision_v2_ack(cmd: u8, offset: u16, req_size: u8, req_data: &[u8], resp_payload: &[u8]) -> Vec<u8> {
    let mut req = [0u8; 64];
    req[0] = 4;
    req[3] = cmd;
    req[4] = req_size;
    req[5] = (offset & 0xFF) as u8;
    req[6] = ((offset >> 8) & 0xFF) as u8;
    let rn = req_data.len().min(56);
    req[8..8 + rn].copy_from_slice(&req_data[..rn]);
    let chk: u16 = req[3..64].iter().map(|&b| b as u16).sum();

    let mut resp = vec![0u8; 64];
    resp[0] = 4;
    resp[1] = (chk & 0xFF) as u8;
    resp[2] = ((chk >> 8) & 0xFF) as u8;
    resp[3] = cmd;
    resp[4] = if resp_payload.is_empty() { req_size } else { resp_payload.len() as u8 };
    resp[5] = (offset & 0xFF) as u8;
    resp[6] = ((offset >> 8) & 0xFF) as u8;
    resp[7] = 0; // status OK
    let pn = resp_payload.len().min(56);
    resp[8..8 + pn].copy_from_slice(&resp_payload[..pn]);
    resp
}

fn dummy_info(vid: u16, pid: u16, interface: i32, usage_page: u16, usage: u16) -> HidDeviceInfo {
    HidDeviceInfo {
        path: CString::new("/dev/hidraw-mock").unwrap(),
        path_str: "/dev/hidraw-mock".to_string(),
        vendor_id: vid,
        product_id: pid,
        serial_number: "MOCK-SERIAL".to_string(),
        manufacturer: "MockVendor".to_string(),
        product_string: "MockDevice".to_string(),
        interface_number: interface,
        usage_page,
        usage,
    }
}

fn info_from_match(m: &crate::batch_hid_keyboards::common::HidMatch) -> HidDeviceInfo {
    dummy_info(
        m.vid,
        m.pid.unwrap_or(0),
        m.interface.unwrap_or(0),
        m.usage_page.unwrap_or(0),
        m.usage.unwrap_or(0),
    )
}

#[test]
fn register_detectors_covers_all_25_families_and_udev_rules() {
    let tmp = std::env::temp_dir().join("rustedcolor_m6_udev_test");
    let _ = std::fs::remove_dir_all(&tmp);
    let rm = ResourceManager::new(Some(tmp.clone()));
    register_detectors(&rm);

    let rules = rm.generate_udev_rules();
    // Wildcard vendor rules (HID_PID_ANY)
    assert!(rules.contains("ATTRS{idVendor}==\"24f0\""), "Das Keyboard wildcard missing");
    assert!(rules.contains("ATTRS{idVendor}==\"258a\""), "EVision / Sinowealth wildcard missing");
    // Spot-check all 25 families in udev rules output
    let expected_substrings = [
        "QMK",
        "CoolerMaster",
        "Roccat",
        "Lenovo",
        "Sinowealth",
        "EVision",
        "Mountain",
        "Royuan",
        "Cherry",
        "Keychron",
        "Ducky",
        "Das",
        "Fnatic",
        "AnnePro2",
        "DarkProject",
        "GaiZhongGai",
        "Mintaka",
        "MNT",
        "RedSquare",
        "Skyloong",
        "Valkyrie",
        "Winbond",
        "Witmod",
        "XPG",
        "ZET",
    ];
    for needle in expected_substrings {
        assert!(
            rules.to_ascii_lowercase().contains(&needle.to_ascii_lowercase()),
            "udev rules missing family marker '{}'",
            needle
        );
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn family_01_qmk_openrgb_and_vialrgb_packet_framing() {
    // QMK OpenRGB RevC (0x0C) with 2 LEDs
    let mock = MockHidTransport::new();
    // 1. GetProtocolVersion -> 0x0C
    let mut proto = vec![0u8; 65];
    proto[1] = 0x0C;
    mock.push_read_response(proto);
    // 2. GetQMKVersion
    let mut qmk_ver = vec![0u8; 65];
    qmk_ver[1..5].copy_from_slice(b"0.22");
    mock.push_read_response(qmk_ver);
    // 3. GetDeviceInfo: total=2, with_empty=2, name="TestQMK", vendor="QMK"
    let mut dev_info = vec![0u8; 65];
    dev_info[1] = 2;
    dev_info[2] = 2;
    dev_info[3..10].copy_from_slice(b"TestQMK");
    dev_info[11..14].copy_from_slice(b"QMK");
    mock.push_read_response(dev_info);
    // 4. GetModeInfo: mode=1, speed=128, H/S/V=0,255,255
    let mut mode_info = vec![0u8; 65];
    mode_info[1] = 1;
    mode_info[2] = 128;
    mode_info[4] = 255;
    mode_info[5] = 255;
    mock.push_read_response(mode_info);
    // 5. GetEnabledModes (RevC single read): modes 1 (Direct), 2 (Static)
    let mut enabled = vec![0u8; 65];
    enabled[1] = 1;
    enabled[2] = 2;
    mock.push_read_response(enabled);
    // 6. GetLedInfo batch (2 LEDs in 7-byte slots)
    let mut led_info = vec![0u8; 65];
    // LED 0 at (10, 10), flag=1 (key), white, keycode=0x29 (Esc)
    led_info[1] = 10;
    led_info[2] = 10;
    led_info[3] = 1;
    led_info[4] = 255;
    led_info[7] = 0x29;
    // LED 1 at (20, 10), flag=1 (key), blue, keycode=0x04 (A)
    led_info[8] = 20;
    led_info[9] = 10;
    led_info[10] = 1;
    led_info[13] = 255;
    led_info[14] = 0x04;
    mock.push_read_response(led_info);

    let mut ctrl = qmk::QmkOpenRgbController::open(
        Box::new(mock.clone()),
        "mock://qmk".into(),
        None,
        0,
    )
    .expect("open QMK OpenRGB RevC");
    assert_eq!(ctrl.state().leds.len(), 2);
    assert_eq!(ctrl.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(ctrl.state().modes.iter().any(|m| m.name == "Direct"));

    mock.clear();
    ctrl.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    ctrl.device_update_leds().unwrap();
    let writes = mock.writes();
    assert!(!writes.is_empty());
    // Packet[1] == QMK_OPENRGB_DIRECT_MODE_SET_LEDS (9), Packet[2] == start idx, Packet[3] == count
    assert_eq!(writes[0][1], 9);
    assert_eq!(writes[0][3], 2);

    // VialRGB open + direct fastset
    let vmock = MockHidTransport::new();
    // VIA proto = 11
    let mut via_p = vec![0u8; 33];
    via_p[2..4].copy_from_slice(&11u16.to_le_bytes());
    vmock.push_read_response(via_p);
    // VIAL_GET_KEYBOARD_ID: vial_proto=6, flag=1
    let mut vk_id = vec![0u8; 33];
    vk_id[0..4].copy_from_slice(&6u32.to_le_bytes());
    vk_id[12] = 1;
    vmock.push_read_response(vk_id);
    // VIALRGB_GET_INFO: proto=1
    let mut vr_info = vec![0u8; 33];
    vr_info[2] = 1;
    vmock.push_read_response(vr_info);
    // VIALRGB_GET_SUPPORTED: [1, 2, 0xFFFF]
    let mut vr_sup = vec![0u8; 33];
    vr_sup[2..4].copy_from_slice(&1u16.to_le_bytes());
    vr_sup[4..6].copy_from_slice(&2u16.to_le_bytes());
    vr_sup[6..8].copy_from_slice(&0xFFFFu16.to_le_bytes());
    vmock.push_read_response(vr_sup);
    // VIALRGB_GET_NUMBER_LEDS = 1
    let mut vr_n = vec![0u8; 33];
    vr_n[2..4].copy_from_slice(&1u16.to_le_bytes());
    vmock.push_read_response(vr_n);
    // VIALRGB_GET_LED_INFO idx 0: row=0, col=0
    let vr_li = vec![0u8; 33];
    vmock.push_read_response(vr_li);
    // DYNAMIC_KEYMAP_GET_KEYCODE -> Esc (0x29)
    let mut kc = vec![0u8; 33];
    kc[5] = 0x29;
    vmock.push_read_response(kc);
    // VIALRGB_GET_MODE -> mode=1
    let mut gm = vec![0u8; 33];
    gm[2] = 1;
    vmock.push_read_response(gm);

    let mut vctrl = qmk::QmkVialRgbController::open(
        Box::new(vmock.clone()),
        "VialBoard".into(),
        "QMK".into(),
        "123".into(),
        "mock://vial".into(),
    )
    .expect("open VialRGB");
    assert_eq!(vctrl.state().leds.len(), 1);
    vmock.clear();
    vctrl.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x00);
    vctrl.device_update_leds().unwrap();
    let vwrites = vmock.writes();
    assert!(!vwrites.is_empty());
    // Byte 2 == VIALRGB_DIRECT_FASTSET (0x42)
    assert_eq!(vwrites[0][2], 0x42);
}

#[test]
fn family_02_cooler_master_v1_and_small_argb() {
    let mock = MockHidTransport::new();
    // Firmware version response for cm_kb_send_command(&[0x01, 0x02])
    let mut ver = vec![0u8; 65];
    ver[4..9].copy_from_slice(b"1.0.0");
    mock.push_read_response(ver);
    let info = dummy_info(0x2516, cooler_master::COOLERMASTER_KEYBOARD_PRO_L_PID, 1, 0xFF00, 1);
    let mut kb = cooler_master::CmKeyboardV1Controller::open(
        Box::new(mock.clone()),
        &info,
        "Cooler Master MasterKeys Pro L",
    )
    .expect("open CM V1");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(kb.state().leds.len() >= 104);

    mock.clear();
    kb.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
    kb.device_update_leds().unwrap();
    let writes = mock.writes();
    assert_eq!(writes.len(), 9);
    assert_eq!(writes[0][1], 0x41);
    assert_eq!(writes[1][1], 0xC0);

    // Small ARGB
    let sm_mock = MockHidTransport::new();
    let sm_info = dummy_info(0x2516, cooler_master::COOLERMASTER_SMALL_ARGB_PID, 0, 0xFF00, 1);
    let mut small = cooler_master::CmSmallArgbController::open(Box::new(sm_mock.clone()), &sm_info)
        .expect("open Small ARGB");
    assert_eq!(small.state().zones.len(), 1);
    sm_mock.clear();
    small.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    small.device_update_leds().unwrap();
    assert!(!sm_mock.writes().is_empty());
}

#[test]
fn family_03_roccat_kone_aimo_and_vulcan() {
    let kone_mock = MockHidTransport::new();
    kone_mock.push_feature_response(vec![0u8; 3]);
    let kone_info = dummy_info(0x1E7D, 0x2E27, 0, 0xFF01, 1);
    let mut kone =
        roccat::RoccatKoneAimoController::open(Box::new(kone_mock.clone()), &kone_info, "Kone Aimo")
            .expect("open Kone Aimo");
    assert_eq!(kone.state().zones.len(), 5);
    assert_eq!(kone.state().leds.len(), 11);

    kone_mock.clear();
    kone.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0x55, 0x11);
    kone.device_update_leds().unwrap();
    let feats = kone_mock.feature_reports_sent();
    assert_eq!(feats.len(), 1);
    assert_eq!(feats[0][0], 0x0D);
    assert_eq!(feats[0].len(), 46);

    // Vulcan 120 keyboard
    let ctrl_mock = MockHidTransport::new();
    let led_mock = MockHidTransport::new();
    // Wait-ready feature responses during open
    for _ in 0..8 {
        ctrl_mock.push_feature_response(vec![0x04, 0x01, 0x00]);
    }
    let v_info = dummy_info(0x1E7D, 0x3098, 3, 0x0001, 0);
    let mut vulcan = roccat::RoccatVulcanKeyboardController::open(
        Box::new(ctrl_mock),
        Box::new(led_mock.clone()),
        &v_info,
        "Roccat Vulcan 120 Aimo",
    )
    .expect("open Vulcan");
    assert_eq!(vulcan.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(vulcan.state().leds.len() >= 100);
    led_mock.clear();
    vulcan.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x80);
    vulcan.device_update_leds().unwrap();
    assert!(!led_mock.writes().is_empty());
}

#[test]
fn family_04_lenovo_controllers_framing_and_layouts() {
    // 4-Zone
    let m4 = MockHidTransport::new();
    let i4 = dummy_info(0x048D, 0xC965, 0, 0xFF89, 0xCC);
    let mut c4 = lenovo::Lenovo4ZoneUsbController::new(Box::new(m4.clone()), &i4, "Legion 5 2021");
    assert_eq!(c4.state().leds.len(), 4);
    c4.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    c4.device_update_leds().unwrap();
    let f4 = m4.feature_reports_sent();
    assert_eq!(f4[0][0], 0xCC);
    assert_eq!(f4[0][1], 0x16);
    assert_eq!(&f4[0][5..8], &[10, 20, 30]);

    // K500
    let mk500 = MockHidTransport::new();
    let ik500 = dummy_info(0x17EF, 0x60D5, 3, 0x0001, 0);
    let mut ck500 = lenovo::LenovoK500Controller::new(Box::new(mk500.clone()), &ik500);
    assert_eq!(ck500.state().leds.len(), 104);
    assert_eq!(ck500.state().zones[0].matrix_map.as_ref().unwrap().height, 6);
    ck500.device_update_leds().unwrap();
    assert!(!mk500.writes().is_empty());

    // M300 checksum
    let mm300 = MockHidTransport::new();
    let im300 = dummy_info(0x17EF, 0x60E4, 0, 0xFF01, 0x01);
    let mut cm300 = lenovo::LenovoM300Controller::new(Box::new(mm300.clone()), &im300, "M300");
    assert_eq!(cm300.state().leds.len(), 1);
    cm300.device_update_leds().unwrap();
    let w300 = mm300.writes();
    assert_eq!(w300[0].len(), 0x41);
    assert_eq!(w300[0][0x01], 0x25);
}

#[test]
fn family_05_sinowealth_controllers() {
    // Glorious Mouse
    let gm_mock = MockHidTransport::new();
    gm_mock.push_feature_response(vec![0u8; 167]);
    let mut gm = sinowealth::SinowealthMouseController::new(
        Box::new(gm_mock.clone()),
        None,
        "/dev/hidraw0",
        "Glorious Model O",
    );
    assert_eq!(gm.state().leds.len(), 1);
    gm.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    gm.device_update_leds().unwrap();
    let feats = gm_mock.feature_reports_sent();
    assert_eq!(feats[0][0], 0x05);
    assert_eq!(feats[1][0x03], 0x7B);

    // ZET Fury Pro (1007)
    let zmock = MockHidTransport::new();
    zmock.push_feature_response(vec![0u8; 59]);
    let mut zctrl =
        sinowealth::Sinowealth1007Controller::new(Box::new(zmock.clone()), "/dev/hidraw1", "Fury");
    assert_eq!(zctrl.state().leds.len(), 7);
    zctrl.device_update_leds().unwrap();
    assert_eq!(zmock.feature_reports_sent()[0].len(), 59);

    // Genesis Thor 300 keyboard
    let tmock = MockHidTransport::new();
    let tinfo = dummy_info(0x258A, 0x0090, 1, 0xFF00, 1);
    let mut tctrl =
        sinowealth::SinowealthKeyboard90Controller::new(Box::new(tmock.clone()), &tinfo, "Thor 300");
    assert_eq!(tctrl.state().leds.len(), 104);
    assert_eq!(tctrl.state().zones[0].matrix_map.as_ref().unwrap().width, 23);
    tctrl.device_update_leds().unwrap();
    assert!(!tmock.feature_reports_sent().is_empty());

    // 010C keyboard (model_id 0xA3 -> LEOBOG Hi75C Pro)
    let c10_mock = MockHidTransport::new();
    let mut c10 = sinowealth::SinowealthKeyboard10cController::new(
        Box::new(c10_mock.clone()),
        "/dev/hidraw2",
        0xA3,
    )
    .expect("model 0xA3 valid");
    assert!(!c10.state().leds.is_empty());
    c10.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x80, 0x40);
    c10.device_update_leds().unwrap();
    let f10 = c10_mock.feature_reports_sent();
    assert_eq!(f10[0][0], 0x06);
    assert_eq!(f10[0][1], 0x08);
    assert_eq!(&f10[0][8..11], &[0xFF, 0x80, 0x40]);
}

#[test]
fn family_06_evision_v1_and_v2() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x0C45, 0x5004, 1, 0xFF1C, 0x92);
    let mut ev1 = evision::EVisionKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "Redragon K552",
    );
    assert_eq!(ev1.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!ev1.state().leds.is_empty());
    ev1.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    ev1.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());

    let mock2 = MockHidTransport::new();
    // 1. EVisionV2Shared::new -> READ_CAPABILITIES (0x03, off=0, sz=7)
    mock2.push_read_response(evision_v2_ack(0x03, 0, 7, &[], &[0xAA, 0x55, 0, 0, 0, 79, 0]));
    // 2. EVisionV2KeyboardController::load_config -> READ_CONFIG profile (off=0, sz=1) & mode (off=1, sz=18)
    mock2.push_read_response(evision_v2_ack(0x05, 0, 1, &[], &[0]));
    let mut mode_cfg = vec![0u8; 18];
    mode_cfg[0] = 0x06; // Static
    mode_cfg[1] = 4;
    mock2.push_read_response(evision_v2_ack(0x05, 1, 18, &[], &mode_cfg));

    let v2_info = dummy_info(0x320F, 0x5055, 1, 0xFF1C, 0x92);
    let shared = evision::EVisionV2Shared::new(
        Box::new(mock2.clone()),
        &v2_info,
        evision::EVisionV2KeyboardLayout::Layout75,
        "Endorfy Thock 75",
    )
    .expect("EVision V2 capabilities ACK must succeed");
    let mut ev2 = evision::EVisionV2KeyboardController::new(
        Arc::clone(&shared),
        evision::EVisionV2KeyboardPart::Keyboard,
    );
    assert_eq!(ev2.state().leds.len(), 79);

    // 3. device_update_leds -> 5 chunks of 56,56,56,56,13 bytes (3 * 79 = 237)
    mock2.clear();
    let mut direct_payload = vec![0u8; 3 * 79];
    direct_payload[0..3].copy_from_slice(&[0x12, 0x34, 0x56]);
    ev2.state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
    for (idx, chunk) in direct_payload.chunks(56).enumerate() {
        let off = (idx * 56) as u16;
        mock2.push_read_response(evision_v2_ack(0x12, off, chunk.len() as u8, chunk, &[]));
    }
    ev2.device_update_leds().unwrap();
    let d_writes = mock2.writes();
    assert_eq!(d_writes.len(), 5, "all 5 direct chunks must be transmitted");
    assert_eq!(d_writes[0][3], 0x12);

    // 4. Switch out of Direct mode -> must emit END_DYNAMIC_COLORS (0x13) before set_mode
    mock2.clear();
    let non_direct_idx = ev2
        .state()
        .modes
        .iter()
        .position(|m| m.value != 0xFF && m.value != 0x14)
        .unwrap_or(1);
    ev2.state_mut().active_mode = non_direct_idx;
    let m_val = ev2.state().modes[non_direct_idx].value;
    mock2.push_read_response(evision_v2_ack(0x13, 0, 0, &[], &[])); // END_DYNAMIC_COLORS
    mock2.push_read_response(evision_v2_ack(0x01, 0, 0, &[], &[])); // BEGIN_CONFIGURE
    mock2.push_read_response(evision_v2_ack(0x05, 0, 1, &[], &[0])); // READ_CONFIG profile=0
    let mut wr_buf = [0u8; 18];
    wr_buf[0] = (m_val & 0xFF) as u8;
    wr_buf[1] = ev2.state().modes[non_direct_idx].brightness as u8;
    wr_buf[2] = ev2.state().modes[non_direct_idx].speed as u8;
    // Direct -> dir_raw=0 -> 1-(0)=1 unless direction Left/Up -> verify from writes cleanly:
    let dir_raw = match ev2.state().modes[non_direct_idx].direction {
        ModeDirection::Left | ModeDirection::Up | ModeDirection::Horizontal => 0u8,
        _ => 1u8,
    };
    wr_buf[3] = 1 - (dir_raw & 1);
    wr_buf[4] = if ev2.state().modes[non_direct_idx].color_mode == ModeColorMode::Random {
        255
    } else {
        0
    };
    let mc = ev2.state().modes[non_direct_idx]
        .colors
        .first()
        .copied()
        .unwrap_or(RgbColor::BLACK);
    wr_buf[5] = mc.r();
    wr_buf[6] = mc.g();
    wr_buf[7] = mc.b();
    mock2.push_read_response(evision_v2_ack(0x06, 1, 18, &wr_buf, &[])); // WRITE_CONFIG
    mock2.push_read_response(evision_v2_ack(0x02, 0, 0, &[], &[])); // END_CONFIGURE
    ev2.device_update_mode().unwrap();
    let m_writes = mock2.writes();
    assert_eq!(m_writes[0][3], 0x13, "leaving Direct must emit EVISION_V2_CMD_END_DYNAMIC_COLORS");

    // 5. Missing ACK propagates Err instead of silently succeeding
    mock2.clear();
    assert!(ev2.device_update_leds().is_err());
}

#[test]
fn family_07_mountain_keyboard() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x3282, 0x0001, 3, 0xFF00, 1);
    let mut kb = mountain::MountainKeyboardController::new(Box::new(mock.clone()), &info, "Everest");
    assert_eq!(kb.state().zones.len(), 5);
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    kb.state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());

    let mock60 = MockHidTransport::new();
    let info60 = dummy_info(0x3282, 0x0005, 3, 0xFF00, 1);
    let mut kb60 =
        mountain::Mountain60KeyboardController::new(Box::new(mock60.clone()), &info60, "Everest 60");
    assert!(!kb60.state().leds.is_empty());
    kb60.device_update_leds().unwrap();
    assert!(!mock60.feature_reports_sent().is_empty());
}

#[test]
fn family_08_royuan_keyboard() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x3151, 0x4010, 2, 0xFF00, 1);
    let core = royuan::RoyuanCore::new(
        Box::new(mock.clone()),
        &info,
        royuan::RoyuanProfile::epomaker_legacy(),
    );
    let mut epo = royuan::EpomakerController::new(core);
    assert_eq!(epo.state().zones[0].zone_type, ZoneType::Single);
    assert!(!epo.state().leds.is_empty());
    epo.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    epo.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());

    let gm_mock = MockHidTransport::new();
    let gm_info = dummy_info(0x3151, 0x5029, 2, 0xFF00, 1);
    let gm_core = royuan::RoyuanCore::new(
        Box::new(gm_mock.clone()),
        &gm_info,
        royuan::RoyuanProfile::gk68he_pro(),
    );
    let mut gk = royuan::SkyloongGk68HeProController::new(gm_core);
    assert_eq!(gk.state().zones[0].zone_type, ZoneType::Matrix);
    gk.device_update_leds().unwrap();
    assert!(!gm_mock.feature_reports_sent().is_empty() || !gm_mock.writes().is_empty());
}

#[test]
fn family_09_cherry_keyboard() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x046A, 0x00DD, 1, 0xFF00, 1);
    let mut kb =
        cherry::CherryKeyboardController::new(Box::new(mock.clone()), &info, "Cherry MX 3.0S");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.state_mut().colors[0] = RgbColor::from_rgb(200, 100, 50);
    kb.device_update_leds().unwrap();
    let writes = mock.writes();
    assert!(!writes.is_empty());
    assert_eq!(writes[0][0], 0x04);
}

#[test]
fn family_10_keychron_keyboard() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x05AC, 0x024F, 1, 0xFF00, 1);
    let mut kb =
        keychron::KeychronKeyboardController::new(Box::new(mock.clone()), &info, "Keychron K3");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());
}

#[test]
fn family_11_ducky_keyboard() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x04D9, 0x0348, 1, 0xFF00, 1);
    let mut kb =
        ducky::DuckyKeyboardController::new(Box::new(mock.clone()), &info, "Ducky Shine 7");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    mock.clear();
    kb.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    kb.device_update_leds().unwrap();
    let writes = mock.writes();
    assert_eq!(writes.len(), 10);
    assert_eq!(writes[0][1], 0x56);
    assert_eq!(writes[1][1], 0x56);
    assert_eq!(writes[9][1], 0x51);
}

#[test]
fn family_12_das_keyboard() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x24F0, 0x2037, 1, 0x0001, 0);
    let mut kb = das::DasKeyboardController::new(Box::new(mock.clone()), &info, "Das 5QS");
    assert_eq!(kb.state().leds.len(), 131);
    kb.state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x00);
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty());
}

#[test]
fn family_13_fnatic_streak() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&fnatic::DETECTOR_MATCHES[1]);
    let mut kb = fnatic::FnaticStreakController::new(
        Box::new(mock.clone()),
        &info,
        "Fnatic MiniStreak",
        fnatic::FnaticStreakType::Mini,
    );
    assert_eq!(kb.state().leds.len(), 106);
    assert_eq!(kb.state().zones[0].matrix_map.as_ref().unwrap().width, 18);
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_14_anne_pro2() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x04D9, 0x8008, 1, 0xFF00, 1);
    let mut kb = anne_pro2::AnnePro2Controller::new(Box::new(mock.clone()), &info);
    assert_eq!(kb.state().leds.len(), 61);
    assert_eq!(kb.state().zones[0].matrix_map.as_ref().unwrap().height, 5);
    kb.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_15_dark_project() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&dark_project::DETECTOR_MATCHES[0]);
    let mut kb = dark_project::DarkProjectKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "Dark Project KD3B V2",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_16_gaizonggai() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x3061, 0x4700, 3, 0xFF10, 0x01);
    let mut kb = gaizonggai::GaiZhongGaiKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "GaiZhongGai 68+17",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_17_mintaka() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&mintaka::DETECTOR_MATCHES[0]);
    let mut kb =
        mintaka::MintakaKeyboardController::new(Box::new(mock.clone()), &info, "Mintaka");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());
}

#[test]
fn family_18_mnt_reform_and_pocket() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x03EB, 0x2042, 0, 0xFF00, 1);
    let mut kb = mnt::MntKeyboardController::new(Box::new(mock.clone()), &info, false);
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0x55, 0x01);
    kb.device_update_leds().unwrap();
    let writes = mock.writes();
    assert!(!writes.is_empty());
    assert_eq!(&writes[0][1..5], b"XRGB");

    let pmock = MockHidTransport::new();
    let pkb = mnt::MntKeyboardController::new(Box::new(pmock), &info, true);
    assert!(pkb.state().leds.len() < kb.state().leds.len());
}

#[test]
fn family_19_red_square_keyrox() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x1A2C, 0x1511, 1, 0xFF00, 1);
    let mut kb = red_square::RedSquareKeyroxController::new(
        Box::new(mock.clone()),
        &info,
        "Red Square Keyrox TKL",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());
}

#[test]
fn family_20_skyloong() {
    let mock = MockHidTransport::new();
    let info = dummy_info(0x1EA7, 0x0907, 1, 0xFF00, 1);
    let mut kb = skyloong::SkyloongGK104ProController::new(
        Box::new(mock.clone()),
        &info,
        "Skyloong GK104 Pro",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert_eq!(kb.state().leds.len(), 106);
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_21_valkyrie() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&valkyrie::DETECTOR_MATCHES[1]);
    let mut kb = valkyrie::ValkyrieKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "Valkyrie VK99",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());
}

#[test]
fn family_22_winbond() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&winbond::DETECTOR_MATCHES[0]);
    let mut kb = winbond::WinbondGamingKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "Winbond Gaming Keyboard",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());
}

#[test]
fn family_23_witmod() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&witmod::DETECTOR_MATCHES[0]);
    let mut kb =
        witmod::WitmodKeyboardController::new(Box::new(mock.clone()), &info, "Witmod Keyboard");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_24_xpg_summoner() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&xpg_summoner::DETECTOR_MATCHES[0]);
    let mut kb = xpg_summoner::XPGSummonerController::new(
        Box::new(mock.clone()),
        &info,
        "XPG Summoner",
    );
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.writes().is_empty());
}

#[test]
fn family_25_zet_blade_optical() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&zet::DETECTOR_MATCHES[0]);
    let mut kb =
        zet::ZETBladeOpticalController::new(Box::new(mock.clone()), &info, "ZET Blade Optical");
    assert_eq!(kb.state().zones[0].zone_type, ZoneType::Matrix);
    assert!(!kb.state().leds.is_empty());
    kb.device_update_leds().unwrap();
    assert!(!mock.feature_reports_sent().is_empty() || !mock.writes().is_empty());
}

#[test]
fn part_b_hid_match_specs_validate_interfaces_pages_and_usages() {
    let all_specs: &[&[crate::batch_hid_keyboards::common::HidMatch]] = &[
        royuan::DETECTOR_MATCHES,
        fnatic::DETECTOR_MATCHES,
        dark_project::DETECTOR_MATCHES,
        mintaka::DETECTOR_MATCHES,
        valkyrie::DETECTOR_MATCHES,
        winbond::DETECTOR_MATCHES,
        witmod::DETECTOR_MATCHES,
        xpg_summoner::DETECTOR_MATCHES,
        zet::DETECTOR_MATCHES,
    ];
    for group in all_specs {
        for spec in *group {
            let good = info_from_match(spec);
            assert!(spec.matches(&good));
            let mut wrong_iface = good.clone();
            wrong_iface.interface_number += 1;
            if spec.interface.is_some() {
                assert!(!spec.matches(&wrong_iface));
            }
            let mut wrong_page = good.clone();
            wrong_page.usage_page ^= 1;
            if spec.usage_page.is_some() {
                assert!(!spec.matches(&wrong_page));
            }
            let mut wrong_usage = good.clone();
            wrong_usage.usage ^= 1;
            if spec.usage.is_some() {
                assert!(!spec.matches(&wrong_usage));
            }
        }
    }
}

#[test]
fn regression_qmk_revc_active_mode_direct_vs_effect() {
    let push_revc_handshake = |mock: &MockHidTransport, cur_mode: u8| {
        let mut proto = vec![0u8; 65];
        proto[1] = 0x0C;
        mock.push_read_response(proto);
        mock.push_read_response(vec![0u8; 65]); // qmk ver
        let mut dev_info = vec![0u8; 65];
        dev_info[1] = 1;
        dev_info[2] = 1;
        mock.push_read_response(dev_info);
        let mut mode_info = vec![0u8; 65];
        mode_info[1] = cur_mode;
        mock.push_read_response(mode_info);
        let mut enabled = vec![0u8; 65];
        enabled[1] = 1; // Direct
        enabled[2] = 2; // Solid Color (assigned value=1)
        mock.push_read_response(enabled);
        let mut led_info = vec![0u8; 65];
        led_info[3] = 1;
        led_info[7] = 0x29;
        mock.push_read_response(led_info);
    };

    // Case 1: cur_mode = 1 (Solid Color value=1) -> active_mode must be 1, NOT 0 (Direct value=2)
    let m1 = MockHidTransport::new();
    push_revc_handshake(&m1, 1);
    let c1 = qmk::QmkOpenRgbController::open(Box::new(m1), "mock".into(), None, 0).unwrap();
    assert_eq!(c1.state().modes[0].name, "Direct");
    assert_eq!(c1.state().modes[1].name, "Static");
    assert_eq!(c1.state().active_mode, 1);

    // Case 2: cur_mode = 2 (Direct value=2) -> active_mode must be 0
    let m2 = MockHidTransport::new();
    push_revc_handshake(&m2, 2);
    let c2 = qmk::QmkOpenRgbController::open(Box::new(m2), "mock".into(), None, 0).unwrap();
    assert_eq!(c2.state().active_mode, 0);
}

#[test]
fn regression_qmk_keychron_supported_features_little_endian() {
    let mock = MockHidTransport::new();
    // 1. KC_WIRELESS_DEVICE_INFO (0xB2)
    mock.push_read_response(vec![0xB2, 0x00]);
    // 2. VIA proto (0x01)
    mock.push_read_response(vec![0x01, 0x00, 0x0C]);
    // 3. KC_GET_PROTOCOL_VERSION (0xA0)
    mock.push_read_response(vec![0xA0, 0x01]);
    // 4. KC_GET_FIRMWARE_VERSION (0xA1)
    mock.push_read_response(vec![0xA1, b'1', b'.', b'0', 0]);
    // 5. KC_GET_SUPPORT_FEATURE (0xA2): r[0]=0, r[1]=0x80, r[2]=0x00 => LE 0x0080 (KC_FEATURE_KEYCHRON_RGB)
    mock.push_read_response(vec![0xA2, 0x00, 0x80, 0x00]);
    // 6. KC_KEYCHRON_RGB + PROTOCOL_VER = 0 (relies solely on KC_FEATURE_KEYCHRON_RGB!)
    mock.push_read_response(vec![0xA8, 0x01, 0x00, 0x00]);
    // 7. LED_COUNT = 1
    mock.push_read_response(vec![0xA8, 0x05, 0x00, 0x01]);
    // 8. LED_IDX rows 0..32
    mock.push_read_response(vec![0xA8, 0x06, 0x00, 0x00]); // row 0, col 0 -> led 0
    for _ in 1..32 {
        mock.push_read_response(vec![0xA8, 0x06, 0xFF, 0xFF]);
    }
    // 9. GET_KEYCODE (0x04)
    mock.push_read_response(vec![0x04, 0, 0, 0, 0x00, 0x29]);

    let ctrl = qmk::QmkKeychronController::open(
        Box::new(mock),
        0x0000,
        "Keychron".into(),
        "Keychron".into(),
        String::new(),
        "mock://kc".into(),
    )
    .expect("LE KC_FEATURE_KEYCHRON_RGB 0x0080 must decode properly");
    assert_eq!(ctrl.state().leds.len(), 1);
    assert_eq!(ctrl.state().zones[0].zone_type, ZoneType::Matrix);
}

#[test]
fn subcontrollers_cooler_master_v2_v3_argb_gen2_a1_mini_and_resize() {
    // CM V2 (MK750 PID 0x0067)
    let mv2 = MockHidTransport::new();
    let mut ver2 = vec![0u8; 65];
    ver2[4..9].copy_from_slice(b"1.0.0");
    mv2.push_read_response(ver2);
    let iv2 = dummy_info(0x2516, cooler_master::COOLERMASTER_KEYBOARD_MK750_PID, 1, 0xFF00, 1);
    let mut v2 =
        cooler_master::CmKeyboardV2Controller::open(Box::new(mv2.clone()), &iv2, "MK750").unwrap();
    assert!(!v2.state().leds.is_empty());
    mv2.clear();
    v2.device_update_leds().unwrap();
    assert!(!mv2.writes().is_empty());

    // CM V3 (SK622 wired PID 0x0149)
    let mv3 = MockHidTransport::new();
    let iv3 = dummy_info(0x2516, cooler_master::COOLERMASTER_KEYBOARD_SK622B_PID, 3, 0xFF00, 1);
    let mut v3 =
        cooler_master::CmKeyboardV3Controller::open(Box::new(mv3.clone()), &iv3, "SK622").unwrap();
    assert!(!v3.state().leds.is_empty());
    mv3.clear();
    v3.device_update_leds().unwrap();
    assert!(!mv3.writes().is_empty());

    // CM ARGB (Gen1)
    let ma1 = MockHidTransport::new();
    let ia1 = dummy_info(0x2516, cooler_master::COOLERMASTER_ARGB_PID, 0, 0xFF00, 1);
    let mut a1 = cooler_master::CmArgbController::open(Box::new(ma1.clone()), &ia1).unwrap();
    assert_eq!(a1.state().zones.len(), 5);
    a1.resize_zone(0, 12).unwrap();
    assert_eq!(a1.state().zones[0].leds_count, 12);

    // CM ARGB Gen2 A1 Mini (0x01CB) -> 1 port + CMD_GEN1_GEOMETRY (0x06) on resize_zone
    let mmini = MockHidTransport::new();
    let imini = dummy_info(
        0x2516,
        cooler_master::COOLERMASTER_ARGB_GEN2_A1_MINI_PID,
        1,
        0xFF01,
        1,
    );
    let mut mini =
        cooler_master::CmArgbGen2A1Controller::open(Box::new(mmini.clone()), &imini, "A1 Mini")
            .unwrap();
    assert_eq!(mini.state().zones.len(), 1, "A1 Mini only exposes 1 zone");
    mmini.clear();
    mini.resize_zone(0, 15).unwrap();
    assert_eq!(mini.state().zones[0].leds_count, 15);
    let rw = mmini.writes();
    assert_eq!(rw.len(), 1);
    assert_eq!(rw[0][1], 0x80);
    assert_eq!(rw[0][2], 0x06, "resize_zone must emit CMD_GEN1_GEOMETRY (0x06)");
    assert_eq!(rw[0][3], 0x02);
    assert_eq!(&rw[0][4..7], &[0x01, 1, 15]);
}

#[test]
fn regression_roccat_kone_xp_and_burst_none_clearing() {
    // Kone XP preserves profile/DPI bytes buf[2..=29] and LED byte_0/byte_5 metadata
    let kxp_mock = MockHidTransport::new();
    kxp_mock.push_feature_response(vec![0x09, 0x09, 100]); // version 1.00
    let kxp_info = dummy_info(0x1E7D, 0x2C8B, 3, 0xFF01, 1);
    let mut kxp =
        roccat::RoccatKoneXpController::open(Box::new(kxp_mock.clone()), &kxp_info, "Kone XP")
            .unwrap();
    kxp.state_mut().active_mode = 2; // Static (non-Direct)

    let mut feat6 = vec![0u8; 0xAE];
    feat6[0] = 0x06;
    feat6[2] = 0x02;
    feat6[3] = 0x77; // device byte_3
    feat6[4] = 0x88; // device byte_4
    feat6[5] = 0x0F; // dpi_flag
    feat6[0x07] = 0x22;
    feat6[0x1D] = 0x03; // polling rate
    feat6[0x24] = 0x5A; // LED 0 byte_0
    feat6[0x29] = 0xA5; // LED 0 byte_5
    kxp_mock.clear();
    kxp_mock.push_feature_response(feat6);
    kxp_mock.push_feature_response(vec![0x04, 0x01, 0x00]); // wait_ready 1
    kxp_mock.push_feature_response(vec![0x04, 0x01, 0x00]); // wait_ready 2
    kxp.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    kxp.device_update_mode().unwrap();
    let sent = kxp_mock.feature_reports_sent();
    assert_eq!(sent[0][3], 0x77, "must preserve byte_3 from 0x06 report");
    assert_eq!(sent[0][4], 0x88, "must preserve byte_4 from 0x06 report");
    assert_eq!(sent[0][5], 0x0F, "must preserve dpi_flag from 0x06 report");
    assert_eq!(sent[0][0x1D], 0x03, "must preserve polling_rate");
    assert_eq!(sent[0][0x24], 0x5A, "must preserve LED 0 byte_0");
    assert_eq!(sent[0][0x29], 0xA5, "must preserve LED 0 byte_5");
    assert_eq!(&sent[0][0x26..=0x28], &[0x11, 0x22, 0x33]);

    // Roccat Burst Core (flash_len == 63) writes 0xF4, 0x00, 0x00 for ModeColorMode::None
    let bm = MockHidTransport::new();
    let bi = dummy_info(0x1E7D, 0x2DE6, 3, 0xFF01, 1);
    let mut burst = roccat::RoccatBurstController::open_burst(
        Box::new(bm.clone()),
        &bi,
        "Roccat Burst Core",
        1,
    )
    .unwrap();
    let none_idx = burst
        .state()
        .modes
        .iter()
        .position(|m| m.color_mode == ModeColorMode::None)
        .unwrap();
    burst.state_mut().active_mode = none_idx;
    bm.clear();
    let mut stale = vec![0x99u8; 63];
    stale[0] = 0x06;
    bm.push_feature_response(stale);
    burst.device_update_leds().unwrap();
    let bsent = bm.feature_reports_sent();
    assert_eq!(&bsent[0][38..=40], &[0xF4, 0x00, 0x00]);
}

#[test]
fn subcontrollers_lenovo_usb_gen7_and_k510_direction_and_error_prop() {
    // LenovoUsbController (Legion Y740)
    let mu = MockHidTransport::new();
    let mut r1 = vec![0u8; 192];
    r1[4] = 80; // 15"
    mu.push_feature_response(r1);
    let r4 = vec![0u8; 192];
    mu.push_feature_response(r4);
    let iu = dummy_info(0x048D, 0xC935, 0, 0xFF89, 0x07);
    let mut lu = lenovo::LenovoUsbController::new(Box::new(mu.clone()), &iu, "Legion Y740");
    assert!(!lu.state().leds.is_empty());
    mu.clear();
    lu.device_update_leds().unwrap();
    assert!(!mu.feature_reports_sent().is_empty());

    // LenovoGen7And8UsbController (Legion 7 Gen 7 0xC975)
    let mg = MockHidTransport::new();
    mg.push_feature_response(vec![0u8; 960]); // brightness
    mg.push_feature_response(vec![0u8; 960]); // profile_id
    mg.push_feature_response(vec![0u8; 960]); // profile settings
    let ig = dummy_info(0x048D, 0xC975, 0, 0xFF89, 0x07);
    let mut lg =
        lenovo::LenovoGen7And8UsbController::new(Box::new(mg.clone()), &ig, "Legion 7 Gen 7");
    assert!(!lg.state().zones.is_empty());
    mg.clear();
    lg.device_update_leds().unwrap();
    assert!(!mg.feature_reports_sent().is_empty());

    // LenovoK510Controller direction restore from res_buf[0x0C]
    let mk510 = MockHidTransport::new();
    let mut resp = vec![0u8; 64];
    resp[0x09] = 0x01; // Corrugated (HAS_DIRECTION_LR)
    resp[0x0A] = 0x02;
    resp[0x0B] = 0x03;
    resp[0x0C] = 0x01; // Left
    resp[0x0D] = 0x00; // ModeSpecific
    resp[0x0E] = 0xAA;
    resp[0x0F] = 0xBB;
    resp[0x10] = 0xCC;
    mk510.push_read_response(resp);
    let ik510 = dummy_info(0x17EF, 0x619A, 0x01, 0xFF1C, 0x0092);
    let mut k510 =
        lenovo::LenovoK510Controller::new(Box::new(mk510.clone()), &ik510, "K510 Mini Pro");
    let active = k510.state().active_mode;
    assert_eq!(k510.state().modes[active].direction, ModeDirection::Left);
    assert_eq!(
        k510.state().modes[active].colors[0],
        RgbColor::from_rgb(0xAA, 0xBB, 0xCC)
    );
    mk510.clear();
    k510.device_update_mode().unwrap();
    assert_eq!(mk510.writes()[0][0x0C], 0x01);

    // SinowealthMouseController returns Err if profile read fails
    let bad_sw = MockHidTransport::new();
    let mut sw = sinowealth::SinowealthMouseController::new(
        Box::new(bad_sw),
        None,
        "/dev/hidraw-fail",
        "Glorious Model O",
    );
    assert!(sw.device_update_leds().is_err());
}

#[test]
fn regression_sinowealth_short_167_feature_report_accepted() {
    assert!(sinowealth::feature_report_len_matches(0x04, 520, 167));
    assert!(sinowealth::feature_report_len_matches(0x04, 520, 131));
    assert!(!sinowealth::feature_report_len_matches(0x04, 520, 64));
}

#[test]
fn regression_mountain_wheel_config_report_id_and_rgb_offsets() {
    let mock = MockHidTransport::new();
    let mut wheel_resp = vec![0u8; 64]; // hidapi unprefixed read
    wheel_resp[0] = 0x11;
    wheel_resp[1] = 0x14;
    wheel_resp[7] = 0xDE; // R at out[8]
    wheel_resp[8] = 0xAD; // G at out[9]
    wheel_resp[9] = 0xBE; // B at out[10]
    mock.push_read_response(wheel_resp.clone());

    let info = dummy_info(0x3282, 0x0001, 3, 0xFF00, 0x01);
    let mut kb = mountain::MountainKeyboardController::new(Box::new(mock.clone()), &info, "Everest");
    let init_writes = mock.writes();
    assert_eq!(&init_writes[0][0..3], &[0x00, 0x11, 0x14], "get_wheel_config must write 0x00 Report ID");

    // Set Wheel Selector LED (last zone) and trigger send_wheel_color_change
    mock.clear();
    mock.push_read_response(wheel_resp);
    let wheel_idx = kb.state().zones[4].start_idx;
    kb.state_mut().colors[wheel_idx] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    kb.device_update_leds().unwrap();
    kb.device_save_mode().unwrap();
    let w = mock.writes();
    let wheel_write = w
        .iter()
        .find(|pkt| pkt[0] == 0x00 && pkt[1] == 0x11 && pkt[2] == 0x14 && pkt[4] == 0x01)
        .expect("send_wheel_color_change must write 0x00 report ID + fixed bytes");
    assert_eq!(&wheel_write[8..=10], &[0x11, 0x22, 0x33]);
}

#[test]
fn regression_royuan_akko_b_series_paced_writes_coalesces() {
    let mock = MockHidTransport::new();
    // Initial GET_LED_PARAMS response during RoyuanCore::new
    let mut get_resp = vec![0u8; 65];
    get_resp[1] = 0x87;
    get_resp[2] = 0x01;
    mock.push_feature_response(get_resp);
    let info = dummy_info(0x3151, 0x4003, 0, 0x01, 6);
    let core = royuan::RoyuanCore::new(
        Box::new(mock.clone()),
        &info,
        royuan::RoyuanProfile::akko_b_series(),
    );
    let mut akko = royuan::AkkoKeyboardController::new(core);
    mock.clear();

    // Two immediate updates back-to-back must coalesce into <= 1 feature report after pre-set delay
    akko.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    akko.device_update_mode().unwrap();
    akko.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    akko.device_update_leds().unwrap();
    // Immediately after call, paced worker hasn't sent yet
    assert!(mock.feature_reports_sent().is_empty());

    std::thread::sleep(std::time::Duration::from_millis(650));
    let sent = mock.feature_reports_sent();
    assert_eq!(sent.len(), 1, "burst updates must coalesce into 1 paced write");
    assert_eq!(sent[0][1], 0x07);
    assert_eq!(&sent[0][6..9], &[0x11, 0x22, 0x33]);
}

#[test]
fn regression_dark_project_single_led_preserves_other_keys() {
    let mock = MockHidTransport::new();
    let info = info_from_match(&dark_project::DETECTOR_MATCHES[0]);
    let mut kb = dark_project::DarkProjectKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "Dark Project KD3B V2",
    );
    kb.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0x00, 0x00);
    kb.state_mut().colors[5] = RgbColor::from_rgb(0x00, 0xBB, 0xCC);
    mock.clear();
    kb.device_update_single_led(5).unwrap();
    let w = mock.writes();
    assert_eq!(w.len(), 2);
    // Key 0 must NOT be overwritten by key 5's color (and key 5 must be present in frame!)
    let has_aa = w[0].iter().any(|&b| b == 0xAA);
    let has_bb = w[0].iter().any(|&b| b == 0xBB);
    assert!(has_aa && has_bb, "key 0 R=0xAA and key 5 G=0xBB must both remain in RG frame");
}

#[test]
fn regression_das_and_winbond_non_ascii_version_no_panic() {
    let mock = MockHidTransport::new();
    let mut bad_ver = vec![0xFFu8; 25];
    bad_ver[0] = 0xEA;
    bad_ver[1] = 0x00;
    bad_ver[24] = 0x00;
    mock.push_feature_response(bad_ver);
    let info = dummy_info(0x24F0, 0x2037, 1, 0x0001, 0);
    let _kb = das::DasKeyboardController::new(Box::new(mock), &info, "Das 5QS");

    // Winbond non-ASCII before "CVRGB"
    let wmock = MockHidTransport::new();
    let mut w_ver = vec![0u8; 65];
    w_ver[0..4].copy_from_slice(&[0xFF, 0xFE, b'V', b'1']);
    w_ver[4..9].copy_from_slice(b"CVRGB");
    wmock.push_read_response(w_ver);
    let winfo = info_from_match(&winbond::DETECTOR_MATCHES[0]);
    let _wkb = winbond::WinbondGamingKeyboardController::new(Box::new(wmock), &winfo, "Winbond");
}

#[test]
fn regression_gaizonggai_rgb_hub_resize_zone_sends_set_channel_len() {
    let mock = MockHidTransport::new();
    mock.push_read_response(vec![0u8; 65]); // initial 0x87 flash read
    let info = dummy_info(0x3061, 0x4711, 3, 0xFF10, 0x01); // RGB Hub Green
    let mut hub = gaizonggai::GaiZhongGaiKeyboardController::new(
        Box::new(mock.clone()),
        &info,
        "GaiZhongGai Hub",
    );
    mock.clear();
    let mut updated_flash = vec![0u8; 65];
    updated_flash[2] = 0x00;
    updated_flash[3] = 24;
    mock.push_read_response(updated_flash);
    hub.resize_zone(0, 24).unwrap();
    assert_eq!(hub.state().zones[0].leds_count, 24);
    let w = mock.writes();
    assert_eq!(w[0][1], 0x86, "SetChannelLen must send 0x86 write command");
    assert_eq!(w[0][3], 0x00);
    assert_eq!(w[0][4], 24);
    assert_eq!(w[1][1], 0x87, "SetChannelLen must follow with 0x87 read command");
}
