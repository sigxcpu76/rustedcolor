use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::path::Path;
use std::thread;

use crate::mock_transport::{
    MockHidTransport, MockHttpTransport, MockI2cTransport, MockScsiTransport, MockSerialTransport,
    MockSuperIoTransport, MockSysfsTransport, MockTcpTransport, MockUdpTransport, MockUsbTransport,
};
use crate::network::{
    HttpResponse, HttpTransport, NativeHttpClient, NativeTcpTransport, NativeUdpTransport,
    TcpTransport, UdpTransport,
};
use crate::platform::{ScsiTransport, SuperIoTransport, SysfsTransport};
use crate::resource_manager::ResourceManager;
use crate::serial_linux::SerialTransport;
use crate::settings::SettingsManager;
use crate::transport::{HidTransport, I2cTransport};
use crate::udev::{UdevRuleKind, generate_udev_rules, udev_device_name_to_tag};
use crate::usb_linux::UsbTransport;
use crate::{
    I2C_SMBUS_BLOCK_DATA, I2C_SMBUS_BYTE, I2C_SMBUS_BYTE_DATA, I2C_SMBUS_I2C_BLOCK_DATA,
    I2C_SMBUS_QUICK, I2C_SMBUS_READ, I2C_SMBUS_WORD_DATA, I2C_SMBUS_WRITE,
};

#[test]
fn i2c_smbus_constants_match_linux_abi() {
    assert_eq!(I2C_SMBUS_WRITE, 0);
    assert_eq!(I2C_SMBUS_READ, 1);
    assert_eq!(I2C_SMBUS_QUICK, 0);
    assert_eq!(I2C_SMBUS_BYTE, 1);
    assert_eq!(I2C_SMBUS_BYTE_DATA, 2);
    assert_eq!(I2C_SMBUS_WORD_DATA, 3);
    assert_eq!(I2C_SMBUS_BLOCK_DATA, 5);
    assert_eq!(I2C_SMBUS_I2C_BLOCK_DATA, 8);
}

#[test]
fn mock_hid_transport_records_and_replies() {
    let hid = MockHidTransport::new();
    hid.push_read_response(vec![0xAA, 0xBB, 0xCC]);
    hid.push_feature_response(vec![0x01, 0x02, 0x03, 0x04]);

    assert_eq!(hid.write(&[0x10, 0x20]).unwrap(), 2);
    hid.send_feature_report(&[0x00, 0xFF]).unwrap();

    let mut rbuf = [0u8; 8];
    assert_eq!(hid.read(&mut rbuf).unwrap(), 3);
    assert_eq!(&rbuf[..3], &[0xAA, 0xBB, 0xCC]);

    let mut fbuf = [0u8; 8];
    assert_eq!(hid.get_feature_report(&mut fbuf).unwrap(), 4);
    assert_eq!(&fbuf[..4], &[0x01, 0x02, 0x03, 0x04]);
    assert!(hid.get_feature_report(&mut fbuf).is_err());

    assert_eq!(hid.writes(), vec![vec![0x10, 0x20]]);
    assert_eq!(hid.feature_reports_sent(), vec![vec![0x00, 0xFF]]);
}

#[test]
fn mock_i2c_transport_full_surface() {
    let mut i2c = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-3");
    assert_eq!(i2c.bus_name(), "SMBus PIIX4");
    assert_eq!(i2c.dev_path(), "/dev/i2c-3");

    i2c.set_present_addrs(&[0x70, 0x58]);
    assert!(i2c.write_quick(0x70, 0).is_ok());
    assert!(i2c.write_quick(0x71, 0).is_err());

    i2c.write_byte(0x70, 0xAB).unwrap();
    assert_eq!(i2c.read_byte(0x70).unwrap(), 0xAB);

    i2c.write_byte_data(0x70, 0x10, 0x42).unwrap();
    assert_eq!(i2c.read_byte_data(0x70, 0x10).unwrap(), 0x42);

    i2c.write_word_data(0x70, 0x20, 0xBEEF).unwrap();
    assert_eq!(i2c.read_word_data(0x70, 0x20).unwrap(), 0xBEEF);

    let big_payload = vec![0x77; 40];
    i2c.write_block_data(0x58, 0x31, &big_payload).unwrap();
    assert_eq!(i2c.read_i2c_block_data(0x58, 0x31, 40).unwrap().len(), 32);

    i2c.write_smbus_block_data(0x58, 0x40, &[1, 2, 3]).unwrap();
    assert_eq!(i2c.read_block_data(0x58, 0x40).unwrap(), vec![1, 2, 3]);

    i2c.i2c_write_raw(0x58, &[0xDE, 0xAD]).unwrap();
    i2c.push_raw_response(vec![0xCA, 0xFE]);
    let mut raw_buf = [0u8; 4];
    assert_eq!(i2c.i2c_read_raw(0x58, &mut raw_buf).unwrap(), 2);
    assert_eq!(&raw_buf[..2], &[0xCA, 0xFE]);

    assert_eq!(i2c.quick_writes(), vec![(0x70, 0)]);
    assert_eq!(i2c.byte_only_writes(), vec![(0x70, 0xAB)]);
    assert_eq!(i2c.byte_writes(), vec![(0x70, 0x10, 0x42)]);
    assert_eq!(i2c.word_writes(), vec![(0x70, 0x20, 0xBEEF)]);
    assert_eq!(i2c.block_writes().len(), 1);
    assert_eq!(i2c.smbus_block_writes(), vec![(0x58, 0x40, vec![1, 2, 3])]);
    assert_eq!(i2c.raw_writes(), vec![(0x58, vec![0xDE, 0xAD])]);
}

#[test]
fn mock_usb_serial_network_platform_transports() {
    let mut usb = MockUsbTransport::new();
    usb.set_auto_detach_kernel_driver(true).unwrap();
    usb.claim_interface(0).unwrap();
    usb.control_write(0x40, 0x01, 2, 3, &[9, 8], 500).unwrap();
    usb.bulk_write(0x02, &[1, 2], 500).unwrap();
    usb.interrupt_write(0x01, &[3, 4], 500).unwrap();
    usb.push_control_response(vec![0x55]);
    let mut cbuf = [0u8; 4];
    assert_eq!(usb.control_read(0xC0, 1, 0, 0, &mut cbuf, 500).unwrap(), 1);
    assert_eq!(cbuf[0], 0x55);
    usb.release_interface(0).unwrap();
    usb.reset_device().unwrap();
    assert_eq!(usb.auto_detach(), Some(true));
    assert_eq!(usb.claimed_interfaces(), vec![0]);
    assert_eq!(usb.released_interfaces(), vec![0]);
    assert_eq!(usb.reset_count(), 1);
    assert_eq!(usb.control_writes().len(), 1);
    assert_eq!(usb.bulk_writes(), vec![(0x02, vec![1, 2])]);
    assert_eq!(usb.interrupt_writes(), vec![(0x01, vec![3, 4])]);

    let mut serial = MockSerialTransport::new("/dev/ttyUSB0");
    assert_eq!(serial.port_name(), "/dev/ttyUSB0");
    serial.set_dtr(true).unwrap();
    serial.set_rts(false).unwrap();
    serial.send_break(2).unwrap();
    serial.write(&[0x00, 0xFF, 0x00]).unwrap();
    serial.flush_rx().unwrap();
    serial.push_read_chunk(vec![0x4F, 0x4B]);
    let mut sbuf = [0u8; 8];
    assert_eq!(serial.read(&mut sbuf, 100).unwrap(), 2);
    assert_eq!(&sbuf[..2], b"OK");
    assert_eq!(serial.breaks(), vec![2]);
    assert_eq!(serial.dtr_history(), vec![true]);
    assert_eq!(serial.rts_history(), vec![false]);
    assert_eq!(serial.flush_count(), 1);

    let udp = MockUdpTransport::new();
    udp.set_broadcast(true).unwrap();
    udp.join_multicast_v4("239.255.255.250", "0.0.0.0").unwrap();
    udp.send(&[1, 2]).unwrap();
    udp.send_to("127.0.0.1:4048", &[3, 4]).unwrap();
    udp.push_recv(vec![5, 6], "127.0.0.1:4048");
    let mut ubuf = [0u8; 8];
    let (n, src) = udp.recv_timeout(&mut ubuf, 100).unwrap();
    assert_eq!((&ubuf[..n], src.as_str()), (&[5, 6][..], "127.0.0.1:4048"));
    assert!(udp.is_broadcast());
    assert_eq!(udp.sent_payloads().len(), 2);

    let mut tcp = MockTcpTransport::new();
    assert!(tcp.write(b"hi").is_err());
    tcp.connect().unwrap();
    tcp.write(b"ping").unwrap();
    tcp.push_read_chunk(b"pong".to_vec());
    let mut tbuf = [0u8; 8];
    assert_eq!(tcp.read_timeout(&mut tbuf, 100).unwrap(), 4);
    assert_eq!(&tbuf[..4], b"pong");
    tcp.close().unwrap();
    assert!(!tcp.is_connected());

    let http = MockHttpTransport::new();
    http.push_response(HttpResponse {
        status: 200,
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: "{\"ok\":true}".into(),
    });
    let resp = http
        .request("GET", "127.0.0.1", 9123, "/elgato/lights", &[], None)
        .unwrap();
    assert_eq!(resp.status, 200);
    assert_eq!(http.requests().len(), 1);

    let mut sio = MockSuperIoTransport::new();
    sio.set_port(0x2F, 0x87);
    assert_eq!(sio.inb(0x2F).unwrap(), 0x87);
    sio.outb(0x2E, 0x07).unwrap();
    assert_eq!(sio.writes(), vec![(0x2E, 0x07)]);

    let mut scsi = MockScsiTransport::new("/dev/sg0", "Seagate", "FireCuda");
    assert_eq!(scsi.device_path(), "/dev/sg0");
    assert_eq!(scsi.inquiry().unwrap(), ("Seagate".into(), "FireCuda".into()));
    scsi.push_response(vec![0x01, 0x02]);
    let mut ibuf = [0u8; 4];
    assert_eq!(scsi.send_cdb(&[0xEC], None, Some(&mut ibuf)).unwrap(), 2);
    assert_eq!(&ibuf[..2], &[0x01, 0x02]);

    let sysfs = MockSysfsTransport::new();
    sysfs.set_file("/sys/class/leds/test/brightness", "255\n");
    assert!(sysfs.exists(Path::new("/sys/class/leds/test/brightness")));
    assert_eq!(
        sysfs
            .read_to_string(Path::new("/sys/class/leds/test/brightness"))
            .unwrap(),
        "255\n"
    );
    sysfs
        .write_str(Path::new("/sys/class/leds/test/brightness"), "128")
        .unwrap();
    let children = sysfs.list_dir(Path::new("/sys/class/leds/test")).unwrap();
    assert_eq!(children.len(), 1);
}

#[test]
fn native_udp_transport_loopback() {
    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    let server_addr = server.local_addr().unwrap();

    let client = NativeUdpTransport::bind("127.0.0.1:0").unwrap();
    client.set_broadcast(true).unwrap();
    let sent = client
        .send_to(&server_addr.to_string(), b"hello-udp")
        .unwrap();
    assert_eq!(sent, 9);

    let mut buf = [0u8; 64];
    let (n, src) = server.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"hello-udp");

    server.send_to(b"ack-udp", src).unwrap();
    let (rn, rsrc) = client.recv_timeout(&mut buf, 1000).unwrap();
    assert_eq!(&buf[..rn], b"ack-udp");
    assert_eq!(rsrc, server_addr.to_string());
}

#[test]
fn native_tcp_transport_loopback_and_reconnect() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        for _ in 0..2 {
            let (mut conn, _) = listener.accept().unwrap();
            let mut buf = [0u8; 32];
            let n = conn.read(&mut buf).unwrap();
            assert_eq!(&buf[..n], b"cmd");
            conn.write_all(b"resp").unwrap();
        }
    });

    let mut tcp = NativeTcpTransport::new(addr.to_string());
    assert!(tcp.write(b"cmd").is_err());

    for _ in 0..2 {
        tcp.connect().unwrap();
        assert_eq!(tcp.write(b"cmd").unwrap(), 3);
        let mut rbuf = [0u8; 16];
        let n = tcp.read_timeout(&mut rbuf, 1000).unwrap();
        assert_eq!(&rbuf[..n], b"resp");
        tcp.close().unwrap();
    }

    handle.join().unwrap();
}

#[test]
fn native_http_client_content_length_and_chunked() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        // 1. PUT with Content-Length response
        let (mut c1, _) = listener.accept().unwrap();
        let mut req1 = [0u8; 1024];
        let n1 = c1.read(&mut req1).unwrap();
        let req1_str = String::from_utf8_lossy(&req1[..n1]);
        assert!(req1_str.starts_with("PUT /api/test HTTP/1.1\r\n"));
        assert!(req1_str.contains("Content-Length: 11\r\n"));
        assert!(req1_str.ends_with("{\"on\":true}"));
        c1.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\n\r\n{\"status\":1}\n",
        )
        .unwrap();

        // 2. GET with Transfer-Encoding: chunked
        let (mut c2, _) = listener.accept().unwrap();
        let mut req2 = [0u8; 1024];
        let n2 = c2.read(&mut req2).unwrap();
        let req2_str = String::from_utf8_lossy(&req2[..n2]);
        assert!(req2_str.starts_with("GET /chunked HTTP/1.1\r\n"));
        c2.write_all(
            b"HTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n",
        )
        .unwrap();
        // 3. GET with Connection: close and EOF-delimited body (no Content-Length)
        let (mut c3, _) = listener.accept().unwrap();
        let mut req3 = [0u8; 1024];
        let _ = c3.read(&mut req3).unwrap();
        c3.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\neof-body")
            .unwrap();
    });

    let client = NativeHttpClient::new();
    let r1 = client
        .request(
            "PUT",
            "127.0.0.1",
            addr.port(),
            "/api/test",
            &[("Content-Type", "application/json")],
            Some(b"{\"on\":true}"),
        )
        .unwrap();
    assert_eq!(r1.status, 200);
    assert_eq!(r1.header("content-type"), Some("application/json"));
    assert_eq!(r1.body, "{\"status\":1}\n");

    let r2 = client
        .request("GET", "127.0.0.1", addr.port(), "/chunked", &[], None)
        .unwrap();
    assert_eq!(r2.status, 201);
    assert_eq!(r2.body, "hello world");

    let r3 = client
        .request("GET", "127.0.0.1", addr.port(), "/eof", &[], None)
        .unwrap();
    assert_eq!(r3.status, 200);
    assert_eq!(r3.body, "eof-body");

    handle.join().unwrap();
}

#[test]
fn native_http_client_chunk_size_overflow_returns_err_without_panic() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = [0u8; 512];
        let _ = conn.read(&mut req).unwrap();
        conn.write_all(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nhello",
        )
        .unwrap();
    });

    let client = NativeHttpClient::new();
    let res = client.request("GET", "127.0.0.1", addr.port(), "/overflow", &[], None);
    assert!(res.is_err(), "expected Err on overflowing chunk size");

    handle.join().unwrap();
}

#[test]
fn mock_udp_transport_connected_rejects_send_to_with_eisconn() {
    let udp = MockUdpTransport::new_connected();
    let err = udp.send_to("127.0.0.1:4048", &[1, 2, 3]).unwrap_err();
    assert!(err.to_string().contains("EISCONN"), "unexpected error: {err}");
    assert!(udp.send(&[1, 2, 3]).is_ok());
}

#[test]
fn enumerators_and_new_detector_registrations_do_not_panic() {
    let _ = crate::enumerate_i2c_buses();
    let _ = crate::enumerate_usb_devices();
    let _ = crate::enumerate_usb_serial_ports();
    let _ = crate::enumerate_scsi_sg_devices();

    let dir = std::env::temp_dir().join(format!(
        "rustedcolor_core_det_test_{}_{}",
        std::process::id(),
        101
    ));
    let _ = std::fs::create_dir_all(&dir);
    let rm = ResourceManager::new(Some(dir.clone()));
    rm.register_hid_detector_with_settings("H", Box::new(|_, _, _| Vec::new()));
    rm.register_i2c_detector_with_settings("I", Box::new(|_, _| Vec::new()));
    rm.register_usb_detector("U", Box::new(|_| Vec::new()));
    rm.register_serial_detector("S", Box::new(|_| Vec::new()));
    rm.register_settings_detector("Net", Box::new(|_, _| Vec::new()));
    rm.register_platform_detector("Plat", Box::new(|_| Vec::new()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn udev_rules_generation_dedup_wildcards_and_tags() {
    assert_eq!(
        udev_device_name_to_tag("MSI Mystic Light MS_7E12"),
        "MSI_Mystic_Light_MS7E12"
    );
    assert_eq!(udev_device_name_to_tag("ASUS Aura USB"), "ASUS_Aura_USB");

    let entries = vec![
        UdevRuleKind::UsbHid {
            name: "Razer",
            vid: Some(0x1532),
            pid: Some(0x00A3),
        },
        UdevRuleKind::UsbHid {
            name: "Razer",
            vid: Some(0x1532),
            pid: Some(0x00A3), // duplicate should be deduplicated
        },
        UdevRuleKind::UsbHid {
            name: "QMK Keyboard",
            vid: Some(0xFEED),
            pid: None, // PID wildcard
        },
        UdevRuleKind::UsbHid {
            name: "Any Wildcard",
            vid: None,
            pid: None, // skipped per upstream DetectionManager
        },
        UdevRuleKind::Custom {
            name: "Arctic USB",
            rule: "SUBSYSTEMS==\"usb\", ATTRS{idVendor}==\"1a86\", ATTRS{idProduct}==\"7523\", TAG+=\"uaccess\", TAG+=\"Placeholder\"",
        },
    ];

    let rules = generate_udev_rules(&entries);
    assert!(rules.contains("KERNEL==\"i2c-[0-99]*\", TAG+=\"uaccess\""));
    assert!(rules.contains("KERNEL==\"port\", TAG+=\"uaccess\""));
    assert_eq!(
        rules
            .matches("SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"1532\", ATTRS{idProduct}==\"00a3\", TAG+=\"uaccess\", TAG+=\"Razer\"")
            .count(),
        1
    );
    assert!(rules.contains(
        "SUBSYSTEMS==\"usb|hidraw\", ATTRS{idVendor}==\"feed\", TAG+=\"uaccess\", TAG+=\"QMK_Keyboard\""
    ));
    assert!(!rules.contains("Any_Wildcard"));
    assert!(rules.contains(
        "SUBSYSTEMS==\"usb\", ATTRS{idVendor}==\"1a86\", ATTRS{idProduct}==\"7523\", TAG+=\"uaccess\", TAG+=\"Arctic_USB\""
    ));
}

#[test]
fn settings_manager_detector_enablement_and_resource_manager_udev() {
    let dir = std::env::temp_dir().join(format!(
        "rustedcolor_core_test_{}_{}",
        std::process::id(),
        99
    ));
    let _ = std::fs::create_dir_all(&dir);
    let settings_file = dir.join("OpenRGB.json");
    std::fs::write(
        &settings_file,
        r#"{
            "Detectors": {
                "detectors": {
                    "Razer": true,
                    "DisabledVendor": false
                }
            }
        }"#,
    )
    .unwrap();

    let settings = SettingsManager::load(Some(dir.clone()));
    assert!(settings.is_detector_enabled("Razer"));
    assert!(!settings.is_detector_enabled("DisabledVendor"));
    assert!(settings.is_detector_enabled("UnlistedDetector"));

    let rm = ResourceManager::new(Some(dir.clone()));
    rm.register_usb_hid_vid_pids("Razer", &[(0x1532, 0x00A3), (0x1532, 0x00A3)]);
    rm.register_usb_hid_udev_ids("Wildcard", &[(Some(0x048D), None)]);
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "Seagate SCSI",
        rule: "KERNEL==\"sg[0-9]*\", ATTRS{vendor}==\"Seagate*\", TAG+=\"uaccess\", TAG+=\"raw_tag\"",
    });

    let rules = rm.generate_udev_rules();
    assert_eq!(rules.matches("1532").count(), 1);
    assert!(rules.contains("ATTRS{idVendor}==\"048d\", TAG+=\"uaccess\", TAG+=\"Wildcard\""));
    assert!(rules.contains("TAG+=\"Seagate_SCSI\""));

    let _ = std::fs::remove_dir_all(&dir);
}
