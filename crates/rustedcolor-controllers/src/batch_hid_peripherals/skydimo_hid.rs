use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};

pub const SKYDIMO_VID: u16 = 0x1A86;
pub const SKYDIMO_SK0902_PID: u16 = 0xE316;

pub const SKYDIMO_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Skydimo SK0902",
    SKYDIMO_VID,
    SKYDIMO_SK0902_PID,
    0,
    0xFF00,
    0x01,
)];

const SKYDIMO_LED_COUNT: usize = 49;
const SKYDIMO_MATRIX_SIZE: usize = 7;
const SKYDIMO_PACKET_SIZE: usize = 64;
const SKYDIMO_DATA_SIZE: usize = 60;

#[rustfmt::skip]
const SKYDIMO_LED_POSITIONS: [[usize; 2]; SKYDIMO_LED_COUNT] = [
    [0, 6], [0, 5], [0, 4], [0, 3], [0, 2], [0, 1], [0, 0],
    [1, 0], [1, 1], [1, 2], [1, 3], [1, 4], [1, 5], [1, 6],
    [2, 6], [2, 5], [2, 4], [2, 3], [2, 2], [2, 1], [2, 0],
    [3, 0], [3, 1], [3, 2], [3, 3], [3, 4], [3, 5], [3, 6],
    [4, 6], [4, 5], [4, 4], [4, 3], [4, 2], [4, 1], [4, 0],
    [5, 0], [5, 1], [5, 2], [5, 3], [5, 4], [5, 5], [5, 6],
    [6, 6], [6, 5], [6, 4], [6, 3], [6, 2], [6, 1], [6, 0],
];

pub fn calculate_crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub struct SkydimoHidController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SkydimoHidController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut map = vec![u32::MAX; SKYDIMO_MATRIX_SIZE * SKYDIMO_MATRIX_SIZE];
        let mut leds = Vec::with_capacity(SKYDIMO_LED_COUNT);
        for (idx, &[col, row]) in SKYDIMO_LED_POSITIONS.iter().enumerate() {
            map[row * SKYDIMO_MATRIX_SIZE + col] = idx as u32;
            leds.push(Led {
                name: format!("LED {}", idx + 1),
                value: idx as u32,
            });
        }

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Skydimo".to_string(),
                description: "Skydimo HID Device".to_string(),
                serial,
                location,
                device_type: DeviceType::HeadsetStand,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Matrix".to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: SKYDIMO_LED_COUNT as u32,
                    leds_max: SKYDIMO_LED_COUNT as u32,
                    leds_count: SKYDIMO_LED_COUNT as u32,
                    matrix_map: Some(make_matrix_map(
                        SKYDIMO_MATRIX_SIZE as u32,
                        SKYDIMO_MATRIX_SIZE as u32,
                        &map,
                    )),
                    ..Default::default()
                }],
                leds,
                colors: vec![RgbColor::BLACK; SKYDIMO_LED_COUNT],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }
}

impl RgbController for SkydimoHidController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut frame = [0u8; SKYDIMO_LED_COUNT * 3];
        for (i, c) in self.state.colors.iter().take(SKYDIMO_LED_COUNT).enumerate() {
            frame[i * 3] = c.g();
            frame[i * 3 + 1] = c.r();
            frame[i * 3 + 2] = c.b();
        }

        for offset in (0..frame.len()).step_by(SKYDIMO_DATA_SIZE) {
            let chunk_len = (frame.len() - offset).min(SKYDIMO_DATA_SIZE);
            let mut pkt = [0u8; SKYDIMO_PACKET_SIZE];
            pkt[0] = 0x01;
            pkt[1] = (offset / 3) as u8;
            pkt[2] = 0x00;
            pkt[3..3 + chunk_len].copy_from_slice(&frame[offset..offset + chunk_len]);
            pkt[SKYDIMO_PACKET_SIZE - 1] = calculate_crc8(&pkt[..SKYDIMO_PACKET_SIZE - 1]);
            self.dev.write(&pkt)?;
        }

        let mut end_pkt = [0u8; SKYDIMO_PACKET_SIZE];
        end_pkt[0] = 0x01;
        end_pkt[1] = 0xFF;
        end_pkt[2] = 0xFF;
        end_pkt[3] = SKYDIMO_LED_COUNT as u8;
        end_pkt[60] = 0x1E;
        self.dev.write(&end_pkt)?;
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_skydimo_hid(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, SKYDIMO_SPECS, |dev, info, spec| {
        let dev_name = if !info.manufacturer.is_empty() && !info.product_string.is_empty() {
            format!("{} {}", info.manufacturer, info.product_string)
        } else {
            spec.name.to_string()
        };
        match SkydimoHidController::open(
            dev,
            &dev_name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
