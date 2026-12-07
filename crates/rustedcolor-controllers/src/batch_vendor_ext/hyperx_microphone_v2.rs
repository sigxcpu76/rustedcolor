use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const HYPERX_HP_VID: u16 = 0x03F0;
pub const HYPERX_QUADCAST_2S_PID: u16 = 0x02B5;

pub const HYPERX_MICROPHONE_V2_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(HYPERX_HP_VID), Some(HYPERX_QUADCAST_2S_PID))];

const TOTAL_LEDS: usize = 108;

#[rustfmt::skip]
const LED_MAPPING: [u32; TOTAL_LEDS] = [
    26, 27, 44, 45, 62, 63, 80, 81, 98,  99, 8,  9,
    25, 28, 43, 46, 61, 64, 79, 82, 97, 100, 7, 10,
    24, 29, 42, 47, 60, 65, 78, 83, 96, 101, 6, 11,
    23, 30, 41, 48, 59, 66, 77, 84, 95, 102, 5, 12,
    22, 31, 40, 49, 58, 67, 76, 85, 94, 103, 4, 13,
    21, 32, 39, 50, 57, 68, 75, 86, 93, 104, 3, 14,
    20, 33, 38, 51, 56, 69, 74, 87, 92, 105, 2, 15,
    19, 34, 37, 52, 55, 70, 73, 88, 91, 106, 1, 16,
    18, 35, 36, 53, 54, 71, 72, 89, 90, 107, 0, 17,
];

pub struct HyperXMicrophoneV2Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HyperXMicrophoneV2Controller {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let leds = LED_MAPPING
            .iter()
            .enumerate()
            .map(|(i, &v)| Led {
                name: format!("LED {i}"),
                value: v,
            })
            .collect();
        let state = ControllerState {
            name: "HyperX QuadCast 2 S".into(),
            vendor: "HyperX".into(),
            description: "HyperX Microphone Device".into(),
            location,
            device_type: DeviceType::Microphone,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                colors_min: TOTAL_LEDS as u32,
                colors_max: TOTAL_LEDS as u32,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Microphone".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 0,
                leds_count: TOTAL_LEDS as u32,
                leds_min: TOTAL_LEDS as u32,
                leds_max: TOTAL_LEDS as u32,
                matrix_map: Some(MatrixMap {
                    height: 9,
                    width: 12,
                    map: LED_MAPPING.to_vec(),
                }),
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; TOTAL_LEDS],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn write_and_ack(&self, buf: &[u8; 64]) -> Result<()> {
        self.dev.write(buf)?;
        let mut resp = [0u8; 64];
        let _ = self.dev.read_timeout(&mut resp, 30);
        Ok(())
    }

    fn send_color_packets(&self, cmd_byte: u8) -> Result<()> {
        let mut total_sent = 0usize;
        for packet in 0..6u8 {
            let mut buf = [0u8; 64];
            buf[0] = 0x44;
            buf[1] = cmd_byte;
            buf[2] = packet;
            let mut c = 0usize;
            while c < 19 && total_sent < TOTAL_LEDS {
                let col = self.state.colors.get(total_sent).copied().unwrap_or(RgbColor::BLACK);
                buf[4 + 3 * c] = col.r();
                buf[5 + 3 * c] = col.g();
                buf[6 + 3 * c] = col.b();
                c += 1;
                total_sent += 1;
            }
            self.write_and_ack(&buf)?;
        }
        Ok(())
    }
}

impl RgbController for HyperXMicrophoneV2Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut hdr = [0u8; 64];
        hdr[0] = 0x44;
        hdr[1] = 0x01;
        hdr[2] = 0x06;
        self.write_and_ack(&hdr)?;
        self.send_color_packets(0x02)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let mut init = [0u8; 64];
        init[0] = 0x44;
        init[1] = 0x03;
        init[2] = 0x01;
        init[3] = 0x06;
        self.write_and_ack(&init)?;
        self.send_color_packets(0x04)?;
        let mut fps = [0u8; 64];
        fps[0] = 0x42;
        fps[1] = 0x02;
        fps[5] = 0xE8;
        fps[6] = 0x03;
        self.write_and_ack(&fps)?;
        let mut fin = [0u8; 64];
        fin[0] = 0x40;
        fin[1] = 0x01;
        fin[4] = 0xFF;
        self.write_and_ack(&fin)
    }
}

pub fn matches_hyperx_microphone_v2(info: &HidDeviceInfo) -> bool {
    info.vendor_id == HYPERX_HP_VID
        && info.product_id == HYPERX_QUADCAST_2S_PID
        && (info.interface_number == -1 || info.interface_number == 1)
        && (info.usage_page == 0 || (info.usage_page == 0xFF13 && info.usage == 0xFF00))
}

pub fn detect_hyperx_microphone_v2(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_hyperx_microphone_v2(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match HyperXMicrophoneV2Controller::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init HyperX QuadCast 2 S: {e}"),
            },
            Err(e) => warn!("Failed to open HyperX QuadCast 2 S: {e}"),
        }
    }
    found
}
