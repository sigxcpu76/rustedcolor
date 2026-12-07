use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, encode_solid_jpeg_72x72, make_matrix_map};

pub const ELGATO_VID: u16 = 0x0FD9;
pub const STREAM_DECK_MK2_PID: u16 = 0x0080;

pub const STREAM_DECK_SPECS: &[HidMatchSpec] = &[HidMatchSpec::iface(
    "Elgato Stream Deck MK.2",
    ELGATO_VID,
    STREAM_DECK_MK2_PID,
    0,
)];

const STREAM_DECK_ROWS: u32 = 3;
const STREAM_DECK_COLS: u32 = 5;
const STREAM_DECK_BUTTONS: usize = 15;
const STREAM_DECK_PACKET_LEN: usize = 1024;

#[rustfmt::skip]
const STREAM_DECK_MATRIX_MAP: [u32; 15] = [
     0,  1,  2,  3,  4,
     5,  6,  7,  8,  9,
    10, 11, 12, 13, 14,
];

pub struct ElgatoStreamDeckController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl ElgatoStreamDeckController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let leds: Vec<Led> = (0..STREAM_DECK_BUTTONS)
            .map(|i| Led {
                name: format!("Button {}", i + 1),
                value: i as u32,
            })
            .collect();

        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Elgato".to_string(),
                description: "Elgato Stream Deck MK.2".to_string(),
                serial,
                location,
                device_type: DeviceType::Accessory,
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
                    name: "Button Matrix".to_string(),
                    zone_type: ZoneType::Matrix,
                    leds_min: STREAM_DECK_BUTTONS as u32,
                    leds_max: STREAM_DECK_BUTTONS as u32,
                    leds_count: STREAM_DECK_BUTTONS as u32,
                    matrix_map: Some(make_matrix_map(
                        STREAM_DECK_ROWS,
                        STREAM_DECK_COLS,
                        &STREAM_DECK_MATRIX_MAP,
                    )),
                    ..Default::default()
                }],
                leds,
                colors: vec![RgbColor::BLACK; STREAM_DECK_BUTTONS],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_button(&self, btn_idx: usize, color: RgbColor) -> Result<()> {
        let jpeg = encode_solid_jpeg_72x72(color);
        let max_payload = STREAM_DECK_PACKET_LEN - 8;
        let len = jpeg.len().min(max_payload);
        let mut pkt = [0u8; STREAM_DECK_PACKET_LEN];
        pkt[0] = 0x02;
        pkt[1] = 0x07;
        pkt[2] = btn_idx as u8;
        pkt[3] = 0x01;
        pkt[4] = (len & 0xFF) as u8;
        pkt[5] = ((len >> 8) & 0xFF) as u8;
        pkt[8..8 + len].copy_from_slice(&jpeg[..len]);
        self.dev.write(&pkt)?;
        Ok(())
    }
}

impl RgbController for ElgatoStreamDeckController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for i in 0..STREAM_DECK_BUTTONS {
            self.send_button(i, self.state.colors[i])?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if led_idx < STREAM_DECK_BUTTONS {
            self.send_button(led_idx, self.state.colors[led_idx])?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_stream_deck(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, STREAM_DECK_SPECS, |dev, info, spec| {
        match ElgatoStreamDeckController::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
