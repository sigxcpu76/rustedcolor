use rustedcolor_core::mock_transport::{
    MockHidTransport, MockHttpTransport, MockI2cTransport, MockSerialTransport, MockTcpTransport,
    MockUdpTransport, MockUsbTransport,
};
use rustedcolor_core::{
    DeviceType, HttpResponse, HttpTransport, ResourceManager, RgbColor, RgbController,
    SettingsManager, ZoneType,
};

use super::ddp::{DDP_DEFAULT_PORT, DdpController, DdpDevice};
use super::e131::{E131Controller, E131Device};
use super::elgato::{ElgatoKeyLightController, ElgatoLightStripController};
use super::espurna_yeelight::{EspurnaController, YeelightController};
use super::govee::GoveeController;
use super::kasa_lifx_wiz::{KasaSmartController, LifxController, PhilipsWizController};
use super::led_strip::{LedProtocol, LedStripBackend, LedStripController};
use super::lian_li::{
    LianLiGAIITrinityController, LianLiStrimerLConnectController, LianLiUniHubAl10Controller,
    LianLiUniHubAlController, LianLiUniHubController, LianLiUniHubSlController,
    LianLiUniHubSlV2Controller, LianLiUniversalScreenController, SlV2Kind,
};
use super::multi_serial_hid_usb::{HYTEMousematController, JGINYUEInternalUSBV2Controller};
use super::nanoleaf_hue::{
    NanoleafController, PhilipsHueController, PhilipsHueEntertainmentController,
    detect_philips_hue_with_http,
};
use super::register_detectors;
use super::serial_advanced::{
    HYTE_THICC_Q60_PID, HYTENexusController, NZXTHuePlusController, SkydimoSerialController,
};
use super::serial_simple::{
    ArcticController, BlinkyTapeController, DmxController, DmxDevice, DygmaRaiseController,
    FanBusController,
};
use super::usb_direct::{
    AMBXController, CorsairHydro2Controller, CorsairHydroController, ThrustmasterSolController,
};

fn ok_json_response(body: &str) -> HttpResponse {
    HttpResponse {
        status: 200,
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: body.to_string(),
    }
}

// ============================================================================
// 1. DDPController
// ============================================================================

#[test]
fn ddp_packet_framing_and_chunking() {
    let mock = MockUdpTransport::new();
    let devices = vec![DdpDevice {
        name: "Wall".into(),
        ip: "127.0.0.1".into(),
        port: DDP_DEFAULT_PORT,
        num_leds: 500, // 1500 bytes -> 2 DDP packets (1440 + 60)
    }];
    let mut ctrl = DdpController::with_transports(devices, vec![Box::new(mock.clone())]);
    assert_eq!(ctrl.state().device_type, DeviceType::LedStrip);
    assert_eq!(ctrl.state().zones[0].leds_count, 500);

    ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    ctrl.state_mut().colors[499] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    ctrl.device_update_leds().unwrap();

    let pkts = mock.sent_payloads();
    assert_eq!(pkts.len(), 2);
    assert_eq!(pkts[0].0.as_deref(), Some("127.0.0.1:4048"));
    assert_eq!(pkts[0].1.len(), 10 + 1440);
    assert_eq!(pkts[0].1[0], 0x41);
    assert_eq!(pkts[0].1[1], 0);
    assert_eq!(&pkts[0].1[10..13], &[0x11, 0x22, 0x33]);

    assert_eq!(pkts[1].1.len(), 10 + 60);
    assert_eq!(&pkts[1].1[4..8], &1440u32.to_be_bytes());
    assert_eq!(&pkts[1].1[10 + 57..10 + 60], &[0xAA, 0xBB, 0xCC]);
}

// ============================================================================
// 2. E131Controller
// ============================================================================

#[test]
fn e131_sacn_packet_framing() {
    let mock = MockUdpTransport::new();
    let devices = vec![E131Device {
        name: "Tree".into(),
        ip: "127.0.0.1".into(),
        start_universe: 1,
        start_channel: 1,
        universe_size: 510,
        num_leds: 3,
        keepalive_time: 0,
    }];
    let mut ctrl = E131Controller::with_transport(devices, Box::new(mock.clone()));
    ctrl.state_mut().colors[0] = RgbColor::from_rgb(255, 10, 20);
    ctrl.state_mut().colors[1] = RgbColor::from_rgb(30, 40, 50);
    ctrl.device_update_leds().unwrap();

    let pkts = mock.sent_payloads();
    assert_eq!(pkts.len(), 1);
    let raw = &pkts[0].1;
    assert_eq!(&raw[0..2], &0x0010u16.to_be_bytes());
    assert_eq!(&raw[4..13], b"ASC-E1.17");
    assert_eq!(u16::from_be_bytes([raw[113], raw[114]]), 1);
    assert_eq!(raw[125], 0x00);
    assert_eq!(&raw[126..132], &[255, 10, 20, 30, 40, 50]);
}

// ============================================================================
// 3 & 4. ElgatoKeyLightController & ElgatoLightStripController
// ============================================================================

#[test]
fn elgato_key_light_and_light_strip_tcp_http() {
    let tcp_kl = MockTcpTransport::new();
    let mut kl = ElgatoKeyLightController::with_transport("192.168.1.50", Box::new(tcp_kl.clone()));
    assert_eq!(kl.state().device_type, DeviceType::Light);
    kl.state_mut().colors[0] = RgbColor::from_rgb(255, 180, 120);
    kl.device_update_leds().unwrap();
    let writes_kl = tcp_kl.writes();
    let text_kl = String::from_utf8_lossy(&writes_kl[0]);
    assert!(text_kl.starts_with("PUT /elgato/lights HTTP/1.1"));
    assert!(text_kl.contains("\"brightness\""));
    assert!(text_kl.contains("\"temperature\""));

    let tcp_ls = MockTcpTransport::new();
    tcp_ls.push_read_chunk(
        b"HTTP/1.1 200 OK\r\n\r\n{\"displayName\":\"Elgato Strip\",\"firmwareVersion\":\"1.0.4\",\"serialNumber\":\"ES123\"}",
    );
    let mut ls =
        ElgatoLightStripController::with_transport("192.168.1.51", Box::new(tcp_ls.clone()));
    assert_eq!(ls.state().device_type, DeviceType::LedStrip);
    assert_eq!(ls.state().name, "Elgato Strip");
    ls.state_mut().colors[0] = RgbColor::from_rgb(0, 255, 0);
    ls.device_update_leds().unwrap();
    let writes_ls = tcp_ls.writes();
    let combined: String = writes_ls
        .iter()
        .map(|w| String::from_utf8_lossy(w).into_owned())
        .collect();
    assert!(combined.contains("PUT /elgato/lights HTTP/1.1"));
    assert!(combined.contains("\"hue\""));
    assert!(combined.contains("\"saturation\""));
}

// ============================================================================
// 5 & 12. EspurnaController & YeelightController
// ============================================================================

#[test]
fn espurna_http_get_and_yeelight_tcp_json() {
    let tcp_esp = MockTcpTransport::new();
    let mut esp = EspurnaController::with_transport(
        "10.0.0.10",
        "80",
        "secret",
        Box::new(tcp_esp.clone()),
    );
    esp.state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
    esp.device_update_leds().unwrap();
    let esp_writes = tcp_esp.writes();
    let req_str = String::from_utf8_lossy(&esp_writes[0]);
    assert!(req_str.starts_with("GET /api/rgb?apikey=secret&value=%23123456"));

    let tcp_yee = MockTcpTransport::new();
    let mut yee = YeelightController::with_transport(
        "10.0.0.11",
        "127.0.0.1",
        false,
        Box::new(tcp_yee.clone()),
        None,
        true,
    );
    yee.state_mut().colors[0] = RgbColor::from_rgb(255, 0, 128);
    yee.device_update_leds().unwrap();
    let yee_text: String = tcp_yee
        .writes()
        .iter()
        .map(|w| String::from_utf8_lossy(w).into_owned())
        .collect();
    assert!(yee_text.contains("\"set_power\""));
    assert!(yee_text.contains("\"start_cf\""));
    assert!(yee_text.ends_with("\r\n"));
}

// ============================================================================
// 6. GoveeController
// ============================================================================

#[test]
fn govee_static_and_razer_udp() {
    let udp = MockUdpTransport::new();
    udp.push_recv(
        br#"{"msg":{"cmd":"scan","data":{"sku":"H6069","device":"AA:BB","bleVersionHard":"1","bleVersionSoft":"2","wifiVersionHard":"3","wifiVersionSoft":"4"}}}"#
            .to_vec(),
        "192.168.1.99:4002",
    );
    udp.push_recv(
        br#"{"msg":{"cmd":"devStatus","data":{"onOff":1,"brightness":80,"color":{"r":10,"g":20,"b":30}}}}"#
            .to_vec(),
        "192.168.1.99:4003",
    );
    let mut ctrl = GoveeController::with_transport("192.168.1.99", Box::new(udp.clone()), true);
    assert_eq!(ctrl.state().device_type, DeviceType::Light);
    assert_eq!(ctrl.state().zones[0].leds_count, 20);

    // Direct mode (index 1) -> Razer base64 UDP command
    ctrl.state_mut().active_mode = 1;
    ctrl.state_mut().colors[0] = RgbColor::from_rgb(200, 100, 50);
    ctrl.device_update_leds().unwrap();

    // Static mode (index 0) -> colorwc UDP command
    ctrl.state_mut().active_mode = 0;
    ctrl.state_mut().modes[0].colors[0] = RgbColor::from_rgb(10, 200, 30);
    ctrl.device_update_leds().unwrap();

    let pkts = udp.sent_payloads();
    assert!(pkts.iter().any(|(_, d)| {
        let s = String::from_utf8_lossy(d);
        s.contains("\"razer\"") && s.contains("\"pt\"")
    }));
    assert!(pkts.iter().any(|(_, d)| {
        let s = String::from_utf8_lossy(d);
        s.contains("\"colorwc\"")
    }));
}

// ============================================================================
// 7, 8, 11. KasaSmartController, LifxController, PhilipsWizController
// ============================================================================

#[test]
fn kasa_lifx_and_wiz_protocols() {
    // 7. Kasa Smart (TCP XOR obfuscated)
    let sysinfo =
        r#"{"system":{"get_sysinfo":{"alias":"Kasa Bulb","model":"KL130","type":"IOT.SMARTBULB","is_color":1}}}"#;
    let encrypted = KasaSmartController::encrypt(sysinfo);
    let tcp = MockTcpTransport::new();
    tcp.push_read_chunk(encrypted);
    let mut kasa =
        KasaSmartController::with_transport("192.168.1.60", "KL130", Box::new(tcp.clone()))
            .unwrap();
    kasa.state_mut().colors[0] = RgbColor::from_rgb(0, 128, 255);
    kasa.device_update_leds().unwrap();
    let writes = tcp.writes();
    assert!(writes.len() >= 2);
    let last_cmd = &writes.last().unwrap();
    let decrypted = KasaSmartController::decrypt(&last_cmd[4..]);
    assert!(decrypted.contains("transition_light_state"));

    // 8. LIFX (UDP binary 56700)
    let udp_lifx = MockUdpTransport::new();
    let mut state_zone = vec![0u8; 46];
    state_zone[2] = 0x00;
    state_zone[3] = 0x14; // proto = 1024
    state_zone[32..34].copy_from_slice(&503u16.to_le_bytes()); // LIFX_PKT_STATE_ZONE
    state_zone[36] = 4; // 4 zones
    udp_lifx.push_recv(state_zone, "192.168.1.61:56700");
    let mut lifx = LifxController::with_transport(
        "192.168.1.61",
        "Strip",
        true,
        true,
        Box::new(udp_lifx.clone()),
        true,
    );
    assert_eq!(lifx.state().zones[0].leds_count, 4);
    lifx.state_mut().colors[0] = RgbColor::from_rgb(255, 0, 0);
    lifx.device_update_leds().unwrap();
    let lifx_pkts = udp_lifx.sent_payloads();
    assert!(lifx_pkts.len() >= 2);
    assert_eq!(
        u16::from_le_bytes([lifx_pkts[1].1[32], lifx_pkts[1].1[33]]),
        510
    );

    // 11. Philips Wiz (UDP JSON 38899)
    let udp_wiz = MockUdpTransport::new();
    let mut wiz = PhilipsWizController::with_transport(
        "192.168.1.62",
        true,
        false,
        "luminance",
        Box::new(udp_wiz.clone()),
        false,
    );
    wiz.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    wiz.device_update_leds().unwrap();
    let wiz_pkts = udp_wiz.sent_payloads();
    assert_eq!(wiz_pkts.len(), 1);
    let msg = String::from_utf8_lossy(&wiz_pkts[0].1);
    assert!(msg.contains("\"setPilot\""));
    assert!(msg.contains("\"r\":10"));
}

// ============================================================================
// 9 & 10. NanoleafController & PhilipsHueController
// ============================================================================

#[test]
fn nanoleaf_and_philips_hue_protocols() {
    // 9. Nanoleaf
    let layout_json = r#"{"name":"Shapes","manufacturer":"Nanoleaf","model":"NL42","firmwareVersion":"5.0.0","panelLayout":{"layout":{"numPanels":2,"sideLength":150,"positionData":[{"panelId":10,"x":0,"y":0,"o":0,"shapeType":7},{"panelId":20,"x":150,"y":0,"o":0,"shapeType":7}]}}}"#;
    let http_nl = MockHttpTransport::new();
    http_nl.push_response(ok_json_response(layout_json));
    http_nl.push_response(ok_json_response("{}"));
    let udp_nl = MockUdpTransport::new();
    let mut nl = NanoleafController::with_transports(
        "192.168.1.70",
        16021,
        "tok123",
        Box::new(http_nl.clone()),
        Box::new(udp_nl.clone()),
    )
    .unwrap();
    assert_eq!(nl.state().leds.len(), 2);
    nl.device_update_mode().unwrap();
    nl.state_mut().colors[0] = RgbColor::from_rgb(255, 10, 0);
    nl.state_mut().colors[1] = RgbColor::from_rgb(0, 10, 255);
    nl.device_update_leds().unwrap();
    assert!(
        http_nl
            .requests()
            .iter()
            .any(|r| r.path.contains("/api/v1/tok123/effects"))
    );
    let nl_pkts = udp_nl.sent_payloads();
    assert_eq!(nl_pkts.len(), 1);
    assert_eq!(nl_pkts[0].0.as_deref(), Some("192.168.1.70:60222"));
    assert_eq!(&nl_pkts[0].1[0..2], &2u16.to_be_bytes());

    // 10. Philips Hue HTTP + Entertainment
    let http_hue = MockHttpTransport::new();
    http_hue.push_response(ok_json_response("{}"));
    let mut hue = PhilipsHueController::with_transport(
        "192.168.1.71",
        "hueuser",
        "1",
        "LCT015",
        "Philips",
        "1.50",
        "00:11:22",
        Box::new(http_hue.clone()),
    );
    hue.state_mut().colors[0] = RgbColor::from_rgb(255, 255, 0);
    hue.device_update_leds().unwrap();
    assert!(
        http_hue
            .requests()
            .iter()
            .any(|r| r.method == "PUT" && r.path == "/api/hueuser/lights/1/state")
    );

    let http_ent = MockHttpTransport::new();
    http_ent.push_response(ok_json_response("{}"));
    let udp_ent = MockUdpTransport::new();
    let mut ent = PhilipsHueEntertainmentController::with_transports(
        "192.168.1.71",
        "hueuser",
        "group1",
        "Desk",
        vec![1, 2],
        Box::new(http_ent),
        Box::new(udp_ent.clone()),
    );
    ent.state_mut().active_mode = 0; // Direct
    ent.device_update_mode().unwrap();
    ent.state_mut().colors[0] = RgbColor::from_rgb(255, 0, 255);
    ent.device_update_leds().unwrap();
    let ent_pkts = udp_ent.sent_payloads();
    assert_eq!(ent_pkts.len(), 1);
    assert_eq!(&ent_pkts[0].1[0..9], b"HueStream");

    // Verify detect_philips_hue_with_http via SettingsManager without hitting real LAN sockets
    let tmp_dir = std::env::temp_dir().join("rustedcolor_m9_hue_test");
    let _ = std::fs::create_dir_all(&tmp_dir);
    std::fs::write(
        tmp_dir.join("OpenRGB.json"),
        r#"{"PhilipsHueDevices":{"bridges":[{"ip":"192.168.1.71","username":"hueuser","entertainment":false}]}}"#,
    )
    .unwrap();
    let settings = SettingsManager::load(Some(tmp_dir.clone()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let http_factory = || -> Box<dyn HttpTransport> {
        let m = MockHttpTransport::new();
        m.push_response(ok_json_response(
            r#"{"1":{"name":"Lamp 1","modelid":"LCT015","manufacturername":"Philips","swversion":"1.5","uniqueid":"aa:bb","state":{"on":true,"bri":254,"xy":[0.3,0.3]}}}"#,
        ));
        Box::new(m)
    };
    let found = detect_philips_hue_with_http(&settings, &http_factory, &|| None);
    assert_eq!(found.len(), 1);
}

// ============================================================================
// 13. LEDStripController (Multi: Serial, UDP, I2C)
// ============================================================================

#[test]
fn led_strip_multi_transport_protocols() {
    // Adalight Serial
    let serial = MockSerialTransport::new("/dev/ttyUSB0");
    let mut ctrl = LedStripController::with_backend(
        "Adalight Strip",
        4,
        LedProtocol::Adalight,
        LedStripBackend::Serial(Box::new(serial.clone())),
    );
    ctrl.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    ctrl.device_update_leds().unwrap();
    let bytes = &serial.writes()[0];
    assert_eq!(&bytes[0..3], b"Ada");
    assert_eq!(bytes[3], 0);
    assert_eq!(bytes[4], 4);
    assert_eq!(bytes[5], 4 ^ 0x55);
    assert_eq!(&bytes[6..9], &[10, 20, 30]);

    // UDP KeyboardVisualizer
    let udp = MockUdpTransport::new();
    let mut ctrl_udp = LedStripController::with_backend(
        "UDP Strip",
        2,
        LedProtocol::KeyboardVisualizer,
        LedStripBackend::Udp {
            transport: Box::new(udp.clone()),
            client: "192.168.1.80".into(),
            port: "21324".into(),
        },
    );
    ctrl_udp.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    ctrl_udp.device_update_leds().unwrap();
    let udp_pkts = udp.sent_payloads();
    assert_eq!(udp_pkts.len(), 1);
    assert_eq!(udp_pkts[0].1[0], 0xAA);

    // Basic I2C
    let i2c = MockI2cTransport::new("i2c-0", "/dev/i2c-0");
    let mut ctrl_i2c = LedStripController::with_backend(
        "I2C Strip",
        2,
        LedProtocol::BasicI2c,
        LedStripBackend::I2c {
            transport: Box::new(i2c.clone()),
            addr: 0x33,
        },
    );
    ctrl_i2c.state_mut().colors[0] = RgbColor::from_rgb(4, 5, 6);
    ctrl_i2c.device_update_leds().unwrap();
    assert!(!i2c.block_writes().is_empty());
    assert_eq!(i2c.byte_only_writes(), vec![(0x33, 0xFF)]);
}

// ============================================================================
// 14–18. Serial Simple (Arctic, BlinkyTape, DMX, DygmaRaise, FanBus)
// ============================================================================

#[test]
fn serial_simple_controllers() {
    // 14. Arctic
    let s_arctic = MockSerialTransport::new("/dev/ttyUSB1");
    let mut identify_resp = [0u8; 15];
    identify_resp[0] = 0x5C;
    identify_resp[1..5].copy_from_slice(&[1, 2, 3, 4]);
    identify_resp[13] = identify_resp[1..13].iter().fold(0u8, |a, &b| a ^ b);
    identify_resp[14] = identify_resp[1..13]
        .iter()
        .fold(0u8, |a, &b| a.wrapping_add(b));
    s_arctic.push_read_chunk(identify_resp.to_vec());

    let mut arctic = ArcticController::with_serial(Box::new(s_arctic.clone())).unwrap();
    assert_eq!(arctic.state().zones.len(), 4);
    arctic.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    arctic.device_update_leds().unwrap();
    assert!(s_arctic.writes().len() >= 2);

    // 15. BlinkyTape
    let s_bt = MockSerialTransport::new("/dev/ttyACM0");
    let mut bt = BlinkyTapeController::with_serial(Box::new(s_bt.clone()));
    bt.resize_zone(0, 2).unwrap();
    bt.state_mut().colors[0] = RgbColor::from_rgb(255, 100, 0);
    bt.device_update_leds().unwrap();
    let bt_bytes = &s_bt.writes()[0];
    assert_eq!(&bt_bytes[0..3], &[254, 100, 0]);
    assert_eq!(*bt_bytes.last().unwrap(), 0xFF);

    // 16. DMX
    let s_dmx = MockSerialTransport::new("/dev/ttyUSB2");
    let mut dmx = DmxController::with_serial(
        vec![DmxDevice {
            name: "DMX Fixture".into(),
            port: "/dev/ttyUSB2".into(),
            red_channel: 1,
            green_channel: 2,
            blue_channel: 3,
            brightness_channel: 0,
            keepalive_time: 0,
        }],
        Box::new(s_dmx.clone()),
    );
    dmx.state_mut().colors[0] = RgbColor::from_rgb(11, 22, 33);
    dmx.device_update_leds().unwrap();
    assert_eq!(s_dmx.breaks(), vec![1]);
    let dmx_bytes = &s_dmx.writes()[0];
    assert_eq!(dmx_bytes.len(), 513);
    assert_eq!(dmx_bytes[0], 0x00);
    assert_eq!(&dmx_bytes[1..4], &[11, 22, 33]);

    // 17. DygmaRaise
    let s_dygma = MockSerialTransport::new("/dev/ttyACM1");
    let mut dygma = DygmaRaiseController::with_serial(Box::new(s_dygma.clone()));
    assert_eq!(dygma.state().zones[0].zone_type, ZoneType::Matrix);
    dygma.state_mut().colors[0] = RgbColor::from_rgb(255, 0, 128);
    dygma.device_update_leds().unwrap();
    let cmd_str = String::from_utf8_lossy(&s_dygma.writes()[0]).into_owned();
    assert!(cmd_str.starts_with("led.theme 255 0 128"));

    // 18. FanBus
    let s_fb = MockSerialTransport::new("/dev/ttyUSB3");
    let mut fb = FanBusController::with_serial(Box::new(s_fb.clone()), 0x10);
    assert_eq!(fb.state().leds.len(), 4);
    fb.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    fb.device_update_leds().unwrap();
    assert!(!s_fb.writes().is_empty());
}

// ============================================================================
// 19–21. Serial Advanced (HYTE Nexus, NZXT Hue+, Skydimo Serial)
// ============================================================================

#[test]
fn serial_advanced_controllers() {
    // 19. HYTE Nexus THICC Q60
    let s_hyte = MockSerialTransport::new("/dev/ttyACM2");
    s_hyte.push_read_chunk(vec![0xFF, 0x02, 0x01, 0x00]);
    let mut hyte = HYTENexusController::with_serial(
        HYTE_THICC_Q60_PID,
        "HYTE THICC Q60",
        Box::new(s_hyte.clone()),
    );
    assert_eq!(hyte.state().device_type, DeviceType::LedStrip);
    hyte.state_mut().colors[0] = RgbColor::from_rgb(200, 100, 50);
    hyte.device_update_leds().unwrap();
    assert!(!s_hyte.writes().is_empty());

    // 20. NZXT Hue+
    let s_hue = MockSerialTransport::new("/dev/ttyACM3");
    s_hue.push_read_chunk(vec![0x00, 0x00, 0x00, 0x00, 0x02]);
    s_hue.push_read_chunk(vec![0x00, 0x00, 0x00, 0x00, 0x01]);
    let mut hue_plus = NZXTHuePlusController::with_serial(Box::new(s_hue.clone()));
    assert_eq!(hue_plus.state().zones[0].leds_count, 20);
    assert_eq!(hue_plus.state().zones[1].leds_count, 10);
    hue_plus.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    hue_plus.device_update_leds().unwrap();
    let hue_writes = s_hue.writes();
    assert!(hue_writes.iter().any(|w| w.len() >= 2 && w[0] == 0x4B && w[1] == 0x01));

    // 21. Skydimo Serial
    let s_sky = MockSerialTransport::new("/dev/ttyUSB4");
    s_sky.push_read_chunk(b"SKA134\r\n".to_vec());
    let mut sky = SkydimoSerialController::with_serial(Box::new(s_sky.clone())).unwrap();
    assert_eq!(sky.state().leds.len(), 93);
    assert_eq!(sky.state().zones[0].zone_type, ZoneType::Matrix);
    sky.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    sky.device_update_leds().unwrap();
    let sky_writes = s_sky.writes();
    assert!(sky_writes.iter().any(|w| w.starts_with(b"Ada\x00")));
}

// ============================================================================
// 22 & 23. Multi-Transport Serial/HID/USB (JGINYUE V2 & HYTE Mousemat)
// ============================================================================

#[test]
fn jginyue_v2_and_hyte_mousemat() {
    // 22. JGINYUE Internal USB V2
    let hid = MockHidTransport::new();
    let mut init_resp = [0u8; 64];
    init_resp[1] = 0x0F;
    init_resp[4] = 0b0000_0011;
    init_resp[5] = 12;
    init_resp[6] = 8;
    hid.push_read_response(init_resp.to_vec());

    let mut z0_resp = [0u8; 64];
    z0_resp[1] = 0x11;
    z0_resp[2] = 0x01;
    z0_resp[3] = 0x20;
    z0_resp[4] = 4;
    hid.push_read_response(z0_resp.to_vec());

    let mut z1_resp = [0u8; 64];
    z1_resp[1] = 0x11;
    z1_resp[2] = 0x02;
    z1_resp[3] = 0x11;
    z1_resp[4] = 2;
    hid.push_read_response(z1_resp.to_vec());

    let cdc = MockSerialTransport::new("/dev/ttyACM9");
    let mut jy = JGINYUEInternalUSBV2Controller::with_transports(
        Box::new(hid.clone()),
        Some(Box::new(cdc.clone())),
        "/dev/hidraw0",
        "B650M",
    );
    assert_eq!(jy.state().zones.len(), 2);
    assert_eq!(jy.state().zones[0].name, "ARGB Strip Header 1");
    assert_eq!(jy.state().zones[0].leds_count, 4);
    assert_eq!(jy.state().zones[1].leds_count, 2);

    jy.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    jy.device_update_leds().unwrap();
    let cdc_pkts = cdc.writes();
    assert_eq!(cdc_pkts.len(), 2);
    assert_eq!(cdc_pkts[0][0], 0x10);
    assert_eq!(cdc_pkts[0][1], 0x01);
    assert_eq!(cdc_pkts[0][2], 0x01);
    assert_eq!(cdc_pkts[0][3], 0x20);
    assert_eq!(cdc_pkts[0][4], 4);
    assert_eq!(&cdc_pkts[0][8..11], &[0xAA, 0xBB, 0xCC]);

    jy.state_mut().active_mode = 2;
    jy.device_update_mode().unwrap();
    assert!(hid.writes().len() >= 5);

    // 23. HYTE CNVS Mousemat (USB & Serial)
    let usb = MockUsbTransport::new();
    let mut cnvs_usb = HYTEMousematController::with_usb(Box::new(usb.clone()), "USB: 3402:0B00");
    assert_eq!(cnvs_usb.state().leds.len(), 50);
    cnvs_usb.state_mut().colors[0] = RgbColor::from_rgb(100, 200, 50);
    cnvs_usb.device_update_leds().unwrap();
    let bulks = usb.bulk_writes();
    assert_eq!(bulks[0], (0x01, vec![0xFF, 0xDC, 0x05, 0x00]));
    assert_eq!(bulks[1].0, 0x01);
    assert_eq!(bulks[1].1.len(), 157);
    assert_eq!(&bulks[1].1[0..7], &[0xFF, 0xEE, 0x02, 0x01, 0x00, 50, 0x00]);
    assert_eq!(bulks[1].1[7], 144);
    assert_eq!(bulks[1].1[8], 72);
    assert_eq!(bulks[1].1[9], 36);

    let serial_cnvs = MockSerialTransport::new("/dev/ttyACM4");
    let mut cnvs_ser =
        HYTEMousematController::with_serial(Box::new(serial_cnvs.clone()), "Serial");
    cnvs_ser.device_update_leds().unwrap();
    let ser_writes = serial_cnvs.writes();
    assert_eq!(ser_writes.len(), 2);
    assert_eq!(ser_writes[1].len(), 157);
}

// ============================================================================
// 24–27. Direct LibUSB (AMBX, CorsairHydro2, CorsairHydro, ThrustmasterSol)
// ============================================================================

#[test]
fn usb_direct_controllers() {
    // 24. Philips amBX
    let u_ambx = MockUsbTransport::new();
    let mut ambx = AMBXController::with_usb(Box::new(u_ambx.clone()), "USB: 0471:083F");
    assert_eq!(ambx.state().zones.len(), 2);
    assert_eq!(ambx.state().leds.len(), 5);
    ambx.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    ambx.device_update_single_led(0).unwrap();
    assert_eq!(
        u_ambx.interrupt_writes()[0],
        (0x02, vec![0xA1, 0x0B, 0x03, 10, 20, 30])
    );

    // 25. Corsair Hydro 2 (H100i v2)
    let u_h2 = MockUsbTransport::new();
    u_h2.push_bulk_response(vec![0u8; 32]);
    let mut h2 = CorsairHydro2Controller::with_usb(
        Box::new(u_h2.clone()),
        "Corsair H100i v2",
        "USB: 1B1C:0C09",
    );
    h2.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    h2.device_update_leds().unwrap();
    let h2_pkts = u_h2.bulk_writes();
    assert_eq!(h2_pkts[0].0, 0x02);
    assert_eq!(h2_pkts[0].1.len(), 19);
    assert_eq!(&h2_pkts[0].1[0..4], &[0x10, 1, 2, 3]);
    assert_eq!(h2_pkts[0].1[13], 0x01);

    // 26. Corsair Hydro PRO
    let u_hp = MockUsbTransport::new();
    u_hp.push_bulk_response(vec![0, 0, 0, 1, 0, 4, 0]);
    u_hp.push_bulk_response(vec![0u8; 3]);
    u_hp.push_bulk_response(vec![0u8; 3]);
    let mut hp = CorsairHydroController::with_usb(
        Box::new(u_hp.clone()),
        "Corsair H100i PRO RGB",
        "USB: 1B1C:0C15",
    );
    assert_eq!(hp.state().version, "1.0.4.0");
    hp.state_mut().colors[0] = RgbColor::from_rgb(255, 0, 100);
    hp.device_update_leds().unwrap();
    let hp_pkts = u_hp.bulk_writes();
    assert_eq!(hp_pkts[0], (0x01, vec![0xAA]));
    assert_eq!(hp_pkts[1], (0x01, vec![0x56, 2, 255, 0, 100, 255, 0, 100]));
    assert_eq!(hp_pkts[2], (0x01, vec![0x55, 0x01]));

    // 27. Thrustmaster Sol
    let u_tm = MockUsbTransport::new();
    let mut tm = ThrustmasterSolController::with_usb(
        Box::new(u_tm.clone()),
        "Thrustmaster Sol-R Right",
        "USB: 044F:0422",
    );
    assert_eq!(tm.state().zones.len(), 5);
    assert_eq!(tm.state().leds.len(), 21);
    tm.state_mut().colors[0] = RgbColor::from_rgb(255, 10, 20);
    tm.device_save_mode().unwrap();
    assert!(u_tm.bulk_writes().is_empty());
    let tm_pkts = u_tm.interrupt_writes();
    let last = &tm_pkts.last().unwrap().1;
    assert_eq!(last[0], 0x01);
    assert_eq!(last[1], 0x88);
    assert_eq!(last[2], 0x81);
    assert_eq!(&last[4..8], &[0x00, 255, 10, 20]);
}

// ============================================================================
// 28. LianLiController (all 9 sub-controllers)
// ============================================================================

#[test]
fn lian_li_all_nine_sub_controllers() {
    // 1. UniHub
    let u_hub = MockUsbTransport::new();
    u_hub.push_control_response(vec![1, 2, 3, 4, 5]);
    let mut hub = LianLiUniHubController::with_usb(Box::new(u_hub.clone()), "USB: 0CF2:7750");
    assert_eq!(hub.state().version, "1.2.3.4.5");
    hub.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    hub.device_update_leds().unwrap();
    assert!(!u_hub.control_writes().is_empty());

    // 2. UniHub AL10
    let u_al10 = MockUsbTransport::new();
    let mut al10 =
        LianLiUniHubAl10Controller::with_usb(Box::new(u_al10.clone()), "USB: 0CF2:A101");
    al10.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    al10.device_update_leds().unwrap();
    assert!(!u_al10.control_writes().is_empty());

    // 3. Universal Screen
    let u_scr = MockUsbTransport::new();
    let mut scr =
        LianLiUniversalScreenController::with_usb(Box::new(u_scr.clone()), "USB: 0416:8050");
    assert_eq!(scr.state().leds.len(), 60);
    scr.state_mut().colors[0] = RgbColor::from_rgb(11, 22, 33);
    scr.device_update_leds().unwrap();
    let scr_pkts = u_scr.bulk_writes();
    assert_eq!(scr_pkts.len(), 3);
    assert_eq!(&scr_pkts[0].1[0..7], &[0x11, 0, 0, 0, 11, 22, 33]);

    // 4. UniHub SL
    let h_sl = MockHidTransport::new();
    let mut sl = LianLiUniHubSlController::with_hid(Box::new(h_sl.clone()), "/dev/hidraw1", "SL");
    sl.state_mut().colors[0] = RgbColor::from_rgb(1, 2, 3);
    sl.device_update_leds().unwrap();
    assert!(h_sl.writes().iter().any(|p| p[0] == 0xE0 && p[1] == 0x30));

    // 5. UniHub AL
    let h_al = MockHidTransport::new();
    let mut al = LianLiUniHubAlController::with_hid(Box::new(h_al.clone()), "/dev/hidraw2", "AL");
    al.device_update_leds().unwrap();
    assert!(h_al.writes().iter().any(|p| p[0] == 0xE0 && p[1] == 0x10));

    // 6 & 7. UniHub SL V2 & SL Infinity
    let h_v2 = MockHidTransport::new();
    let mut slv2 = LianLiUniHubSlV2Controller::with_hid(
        Box::new(h_v2.clone()),
        SlV2Kind::SlV2,
        "/dev/hidraw3",
        "V2",
    );
    slv2.state_mut().colors[0] = RgbColor::from_rgb(255, 255, 255);
    slv2.device_update_leds().unwrap();
    assert_eq!(h_v2.writes()[0].len(), 353);

    let h_inf = MockHidTransport::new();
    let mut slinf = LianLiUniHubSlV2Controller::with_hid(
        Box::new(h_inf.clone()),
        SlV2Kind::SlInfinity,
        "/dev/hidraw4",
        "INF",
    );
    slinf.device_update_leds().unwrap();
    assert_eq!(h_inf.writes()[0].len(), 65);

    // 8. Strimer L Connect
    let h_str = MockHidTransport::new();
    let mut strimer = LianLiStrimerLConnectController::with_hid(
        Box::new(h_str.clone()),
        "/dev/hidraw5",
        "Strimer",
    );
    assert_eq!(strimer.state().zones.len(), 12);
    strimer.device_update_leds().unwrap();
    assert!(
        h_str
            .writes()
            .iter()
            .any(|p| p.len() == 255 && p[1] == 0x2C)
    );

    // 9. GA II Trinity
    let h_ga = MockHidTransport::new();
    let mut r1 = [0u8; 64];
    r1[6..10].copy_from_slice(b"v1.2");
    let mut r2 = [0u8; 64];
    r2[6..10].copy_from_slice(b"MCU1");
    h_ga.push_read_response(r1.to_vec());
    h_ga.push_read_response(r2.to_vec());
    let mut ga =
        LianLiGAIITrinityController::with_hid(Box::new(h_ga.clone()), "/dev/hidraw6", "GA II");
    assert!(ga.state().version.contains("v1.2"));
    ga.state_mut().colors[0] = RgbColor::from_rgb(10, 20, 30);
    ga.device_update_leds().unwrap();
    let pkts_ga = h_ga.writes();
    assert_eq!(pkts_ga.last().unwrap()[1], 0x83);
    assert_eq!(&pkts_ga.last().unwrap()[0x0A..0x0D], &[10, 20, 30]);
}

// ============================================================================
// Registration & udev rule smoke test
// ============================================================================

#[test]
fn register_detectors_populates_all_transports_and_udev_rules() {
    let tmp = std::env::temp_dir().join("rustedcolor_m9_rm_test");
    let _ = std::fs::create_dir_all(&tmp);
    let rm = ResourceManager::new(Some(tmp.clone()));
    register_detectors(&rm);
    let rules = rm.generate_udev_rules();
    let _ = std::fs::remove_dir_all(&tmp);

    assert!(rules.contains("1a86"));
    assert!(rules.contains("1209"));
    assert!(rules.contains("0cf2"));
    assert!(rules.contains("0416"));
    assert!(rules.contains("044f"));
    assert!(rules.contains("1b1c"));
    assert!(rules.contains("3402"));
    assert!(rules.contains("0471"));
    assert!(rules.contains("04d8"));
    assert!(rules.contains("1d50"));
    assert!(rules.contains("0400"));
    assert!(rules.contains("0901"));
    assert!(!rules.contains("0200"));
    assert!(!rules.contains("0201"));
}

#[test]
fn thrustmaster_sol_uses_interrupt_transfers_and_masks_read_count() {
    let u_tm = MockUsbTransport::new();
    // Base page 0 response: report 0x02, count with high flag bit (0x80 | 1) = 1 entry
    let mut page0 = vec![0u8; 64];
    page0[0] = 0x02;
    page0[2] = 0x81;
    page0[4..8].copy_from_slice(&[0x00, 10, 20, 30]);
    u_tm.push_interrupt_response(page0);
    // Grip response
    let mut grip = vec![0u8; 64];
    grip[0] = 0x02;
    grip[1] = 0x80;
    grip[4..8].copy_from_slice(&[0x00, 40, 50, 60]);
    u_tm.push_interrupt_response(grip);

    let mut tm = ThrustmasterSolController::with_usb(
        Box::new(u_tm.clone()),
        "Thrustmaster Sol-R Right",
        "USB: 044F:0422",
    );
    assert!(u_tm.bulk_writes().is_empty(), "must not use bulk transfers");
    assert!(!u_tm.interrupt_writes().is_empty());
    assert_eq!(tm.state().colors[0], RgbColor::from_rgb(40, 50, 60));

    tm.device_update_leds().unwrap();
    assert!(u_tm.bulk_writes().is_empty());
    assert!(u_tm.interrupt_writes().len() > 2);
}

#[test]
fn lian_li_unihub_commits_per_channel_and_uses_sl_speed_table() {
    let u_hub = MockUsbTransport::new();
    u_hub.push_control_response(vec![1, 2, 3, 4, 5]);
    let mut hub = LianLiUniHubController::with_usb(Box::new(u_hub.clone()), "USB: 0CF2:7750");
    hub.state_mut().active_mode = 1; // Rainbow (speed_max = 4)
    hub.state_mut().modes[1].speed = 4; // fastest => 0x00 (not 0xFE)
    hub.device_update_leds().unwrap();

    let writes = u_hub.control_writes();
    assert!(writes.iter().any(|w| w.3 == 0xE022 && w.4 == vec![0x00]));
    for commit_addr in [0xE02Fu16, 0xE03F, 0xE04F, 0xE05F] {
        assert!(
            writes.iter().any(|w| w.3 == commit_addr && w.4 == vec![0x01]),
            "missing commit for 0x{commit_addr:04X}"
        );
    }
}

#[test]
fn lian_li_unihub_al10_uses_al10_packets_and_per_fan_offsets() {
    let u_al10 = MockUsbTransport::new();
    let mut al10 =
        LianLiUniHubAl10Controller::with_usb(Box::new(u_al10.clone()), "USB: 0CF2:A101");
    al10.state_mut().colors[0] = RgbColor::from_rgb(255, 255, 255);
    al10.device_update_leds().unwrap();

    let writes = u_al10.control_writes();
    assert!(
        writes
            .iter()
            .any(|w| w.3 == 0xE020 && w.4.len() == 16 && w.4[1] == 0x40)
    );
    assert!(
        writes
            .iter()
            .any(|w| w.3 == 0xE500 && w.4.len() == 24 && w.4[0..3] == [153, 153, 153])
    );
    assert!(writes.iter().any(|w| w.3 == 0xE518 && w.4.len() == 36));
    assert!(
        writes
            .iter()
            .any(|w| w.3 == 0xE020 && w.4.len() == 16 && w.4[15] == 0x01)
    );
    assert!(
        writes
            .iter()
            .any(|w| w.3 == 0xE030 && w.4.len() == 16 && w.4[15] == 0x01)
    );
}

#[test]
fn network_detectors_reject_empty_ip_and_multi_bridge_hue_and_govee_ip_filter() {
    let tmp = std::env::temp_dir().join("rustedcolor_m9_empty_ip_test");
    let _ = std::fs::create_dir_all(&tmp);
    std::fs::write(
        tmp.join("OpenRGB.json"),
        r#"{
            "ElgatoKeyLightDevices":{"devices":[{"ip":""}]},
            "ElgatoLightStripDevices":{"devices":[{"ip":""}]},
            "GoveeDevices":{"devices":[{"ip":""}]},
            "KasaSmartDevices":{"devices":[{"ip":""}]},
            "LIFXDevices":{"devices":[{"ip":""}]},
            "PhilipsWizDevices":{"devices":[{"ip":""}]},
            "NanoleafDevices":{"devices":[
                {"ip":"","port":16021,"auth_token":"abc"},
                {"ip":"127.0.0.1","port":0,"auth_token":"abc"},
                {"ip":"127.0.0.1","port":16021,"auth_token":""}
            ]},
            "PhilipsHueDevices":{"bridges":[
                {"ip":"192.168.1.71","username":"user1","entertainment":false},
                {"ip":"192.168.1.72","username":"user2","entertainment":false}
            ]}
        }"#,
    )
    .unwrap();
    let sm = SettingsManager::load(Some(tmp.clone()));
    let _ = std::fs::remove_dir_all(&tmp);

    assert!(super::elgato::detect_elgato_keylight(&sm, &[]).is_empty());
    assert!(super::elgato::detect_elgato_lightstrip(&sm, &[]).is_empty());
    assert!(super::govee::detect_govee(&sm, &[]).is_empty());
    assert!(super::kasa_lifx_wiz::detect_kasa_smart(&sm, &[]).is_empty());
    assert!(super::kasa_lifx_wiz::detect_lifx(&sm, &[]).is_empty());
    assert!(super::kasa_lifx_wiz::detect_philips_wiz(&sm, &[]).is_empty());
    assert!(super::nanoleaf_hue::detect_nanoleaf(&sm, &[]).is_empty());

    // Multi-bridge Philips Hue discovery returns lights from BOTH bridges
    let http_factory = || -> Box<dyn HttpTransport> {
        let m = MockHttpTransport::new();
        m.push_response(ok_json_response(
            r#"{"1":{"name":"Lamp","modelid":"LCT015","manufacturername":"Philips","swversion":"1.5","uniqueid":"aa:bb","state":{"on":true,"bri":254,"xy":[0.3,0.3]}}}"#,
        ));
        Box::new(m)
    };
    let hue_found = detect_philips_hue_with_http(&sm, &http_factory, &|| None);
    assert_eq!(hue_found.len(), 2);

    // Govee ignores spoofed scan responses from another IP and records multicast join
    let udp = MockUdpTransport::new();
    udp.push_recv(
        br#"{"msg":{"cmd":"scan","data":{"sku":"H6069","ip":"192.168.1.200"}}}"#.to_vec(),
        "192.168.1.200:4002",
    );
    let ctrl = GoveeController::with_transport("192.168.1.99", Box::new(udp.clone()), true);
    assert_eq!(ctrl.sku(), "");
    assert_eq!(
        udp.multicast_joins(),
        vec![("239.255.255.250".into(), "0.0.0.0".into())]
    );
}

#[test]
fn yeelight_music_mode_listener_falls_back_cleanly_when_offline() {
    let tcp = MockTcpTransport::new();
    let ctrl = YeelightController::with_transport(
        "10.0.0.11",
        "127.0.0.1",
        true,
        Box::new(tcp.clone()),
        None,
        true,
    );
    // Bulb did not connect back within timeout -> music_mode gracefully disabled without panic
    assert!(!ctrl.music_mode_enabled());
    let written: String = tcp
        .writes()
        .iter()
        .map(|w| String::from_utf8_lossy(w).into_owned())
        .collect();
    assert!(written.contains("\"set_music\""));
    assert!(ctrl.music_mode_port() >= 55444);
}
