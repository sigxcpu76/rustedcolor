use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid, make_matrix_map};
use super::key_names::*;

pub const TURTLE_BEACH_VID: u16 = 0x10F5;
pub const TURTLE_BEACH_KP7_PID: u16 = 0x503A;

pub const TURTLE_BEACH_KP7_SPECS: &[HidMatchSpec] = &[HidMatchSpec::iface(
    "Turtle Beach Command Series KP7",
    TURTLE_BEACH_VID,
    TURTLE_BEACH_KP7_PID,
    4,
)];

const KP7_LED_COUNT: usize = 33;
const NA: u32 = u32::MAX;

#[rustfmt::skip]
const KP7_LED_ORDER: [usize; KP7_LED_COUNT] = [
    28, 29, 30,
    21,  0,  7, 14,
     8, 22, 15,  1, 11,
    23,  2,  9,  4, 18,
    10, 24, 16, 25,  5,
    17,  3, 13, 12, 19,
    27,  6, 20,
    26,
    31, 32,
];

#[rustfmt::skip]
const KP7_MATRIX_MAP: [u32; 7 * 5] = [
     0,  1,  2,  3, NA,
     4,  5,  6,  7,  8,
     9, 10, 11, 12, 13,
    14, 15, 16, 17, 18,
    19, 20, 21, 22, 23,
    24, NA, 25, 26, NA,
    NA, NA, NA, 27, NA,
];

const INDICATOR_NAMES: [&str; 3] = [
    "Num Lock Indicator",
    "Shift Mode Indicator",
    "Key: Shift Mode",
];

const KEYPAD_NAMES: [&str; 28] = [
    KEY_EN_F13,
    KEY_EN_F14,
    KEY_EN_F15,
    "Key: Profile Switch",
    KEY_EN_NUMPAD_LOCK,
    KEY_EN_NUMPAD_DIVIDE,
    KEY_EN_NUMPAD_TIMES,
    KEY_EN_NUMPAD_MINUS,
    "Key: Mode 1",
    KEY_EN_NUMPAD_7,
    KEY_EN_NUMPAD_8,
    KEY_EN_NUMPAD_9,
    KEY_EN_NUMPAD_PLUS,
    "Key: Mode 2",
    KEY_EN_NUMPAD_4,
    KEY_EN_NUMPAD_5,
    KEY_EN_NUMPAD_6,
    KEY_EN_NUMPAD_PLUS,
    "Key: Mode 3",
    KEY_EN_NUMPAD_1,
    KEY_EN_NUMPAD_2,
    KEY_EN_NUMPAD_3,
    KEY_EN_NUMPAD_ENTER,
    "Key: Mode 4",
    KEY_EN_NUMPAD_0,
    KEY_EN_NUMPAD_PERIOD,
    KEY_EN_NUMPAD_ENTER,
    KEY_EN_SPACE,
];

const WRIST_NAMES: [&str; 2] = ["Wrist Rest Left", "Wrist Rest Right"];

struct SharedState {
    dev: Box<dyn HidTransport>,
    running: bool,
    last_frame: Option<[u8; KP7_LED_COUNT * 3]>,
}

pub struct TurtleBeachKP7Controller {
    shared: Arc<(Mutex<SharedState>, Condvar)>,
    keepalive_handle: Option<JoinHandle<()>>,
    state: ControllerState,
}

impl TurtleBeachKP7Controller {
    pub fn open(dev: Box<dyn HidTransport>, location: String, serial: String) -> Result<Self> {
        Self::open_with_keepalive(dev, location, serial, true)
    }

    pub fn open_with_keepalive(
        dev: Box<dyn HidTransport>,
        location: String,
        serial: String,
        spawn_keepalive: bool,
    ) -> Result<Self> {
        dev.send_feature_report(&[14, 0x00, 0x01, 0x00, 0x00])?;

        let mut leds = Vec::with_capacity(KP7_LED_COUNT);
        for (i, &n) in INDICATOR_NAMES.iter().enumerate() {
            leds.push(Led {
                name: n.to_string(),
                value: i as u32,
            });
        }
        for (i, &n) in KEYPAD_NAMES.iter().enumerate() {
            leds.push(Led {
                name: n.to_string(),
                value: (3 + i) as u32,
            });
        }
        for (i, &n) in WRIST_NAMES.iter().enumerate() {
            leds.push(Led {
                name: n.to_string(),
                value: (31 + i) as u32,
            });
        }

        let shared = Arc::new((
            Mutex::new(SharedState {
                dev,
                running: spawn_keepalive,
                last_frame: None,
            }),
            Condvar::new(),
        ));

        let keepalive_handle = if spawn_keepalive {
            let shared_bg = Arc::clone(&shared);
            Some(thread::spawn(move || {
                let (lock, cvar) = &*shared_bg;
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                while guard.running {
                    let (new_guard, _) = match cvar.wait_timeout(guard, Duration::from_millis(50)) {
                        Ok(res) => res,
                        Err(e) => e.into_inner(),
                    };
                    guard = new_guard;
                    if !guard.running {
                        break;
                    }
                    if let Some(frame) = guard.last_frame {
                        let _ = Self::write_frame(&*guard.dev, &frame);
                    }
                }
            }))
        } else {
            None
        };

        let ctrl = Self {
            shared,
            keepalive_handle,
            state: ControllerState {
                name: "Turtle Beach Command Series KP7".to_string(),
                vendor: "Turtle Beach".to_string(),
                description: "Turtle Beach Command Series KP7 Keypad".to_string(),
                serial,
                location,
                device_type: DeviceType::Keypad,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".to_string(),
                    value: 0,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: vec![
                    Zone {
                        name: "Indicators".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_min: 3,
                        leds_max: 3,
                        leds_count: 3,
                        ..Default::default()
                    },
                    Zone {
                        name: "Keypad".to_string(),
                        zone_type: ZoneType::Matrix,
                        start_idx: 3,
                        leds_min: 28,
                        leds_max: 28,
                        leds_count: 28,
                        matrix_map: Some(make_matrix_map(7, 5, &KP7_MATRIX_MAP)),
                        ..Default::default()
                    },
                    Zone {
                        name: "Wrist Rest".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 31,
                        leds_min: 2,
                        leds_max: 2,
                        leds_count: 2,
                        ..Default::default()
                    },
                ],
                leds,
                colors: vec![RgbColor::BLACK; KP7_LED_COUNT],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn write_frame(dev: &dyn HidTransport, frame: &[u8; KP7_LED_COUNT * 3]) -> Result<()> {
        let mut pkt0 = [0u8; 64];
        pkt0[0] = 0xEF;
        pkt0[1] = 0x00;
        pkt0[2..64].copy_from_slice(&frame[0..62]);
        dev.write(&pkt0)?;

        let mut pkt1 = [0u8; 64];
        pkt1[0] = 0xEF;
        pkt1[1] = 0x01;
        pkt1[2..39].copy_from_slice(&frame[62..99]);
        dev.write(&pkt1)?;
        Ok(())
    }
}

impl Drop for TurtleBeachKP7Controller {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            guard.running = false;
            cvar.notify_all();
        }
        if let Some(handle) = self.keepalive_handle.take() {
            let _ = handle.join();
        }
    }
}

impl RgbController for TurtleBeachKP7Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut frame = [0u8; KP7_LED_COUNT * 3];
        for (hw_slot, &logical_idx) in KP7_LED_ORDER.iter().enumerate() {
            let c = self.state.colors[logical_idx];
            frame[hw_slot * 3] = c.r();
            frame[hw_slot * 3 + 1] = c.g();
            frame[hw_slot * 3 + 2] = c.b();
        }

        let (lock, _) = &*self.shared;
        let mut guard = match lock.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        Self::write_frame(&*guard.dev, &frame)?;
        guard.last_frame = Some(frame);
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

pub fn detect_turtle_beach_kp7(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, TURTLE_BEACH_KP7_SPECS, |dev, info, _spec| {
        match TurtleBeachKP7Controller::open(
            dev,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
