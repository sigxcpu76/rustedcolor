use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use std::sync::{Arc, Mutex};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const EDIFIER_VID: u16 = 0x2D99;
pub const EDIFIER_PIXELBAR_PID: u16 = 0xA106;

pub const EDIFIER_SPECS: &[HidMatchSpec] = &[HidMatchSpec::ipu(
    "Edifier Halo Pixelbar",
    EDIFIER_VID,
    EDIFIER_PIXELBAR_PID,
    4,
    0xFF14,
    0x01,
)];

pub struct EdifierHaloSharedDevice {
    dev: Mutex<Box<dyn HidTransport>>,
    location: String,
    serial: String,
}

impl EdifierHaloSharedDevice {
    pub fn new(dev: Box<dyn HidTransport>, location: String, serial: String) -> Arc<Self> {
        Arc::new(Self {
            dev: Mutex::new(dev),
            location,
            serial,
        })
    }

    fn send_edifier_packet(&self, command_index: u8, payload: &[u8]) -> Result<()> {
        let mut packet = [0u8; 64];
        packet[0] = 0x2E;
        packet[1] = 0xAA;
        packet[2] = 0xEC;
        packet[3] = command_index;
        packet[4] = ((payload.len() >> 8) & 0xFF) as u8;
        packet[5] = (payload.len() & 0xFF) as u8;
        let copy_len = payload.len().min(57);
        packet[6..6 + copy_len].copy_from_slice(&payload[..copy_len]);
        let sum: u32 = packet[1..6 + copy_len].iter().map(|&b| b as u32).sum();
        packet[6 + copy_len] = (sum & 0xFF) as u8;
        self.dev
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .write(&packet)?;
        Ok(())
    }

    pub fn set_ambient_light_power(&self, enabled: bool) -> Result<()> {
        let payload = [0x00, 0x00, 0x00, 0x00, u8::from(enabled), 0xFF, 0xFF];
        self.send_edifier_packet(0x6B, &payload)
    }

    pub fn set_ambient_light(
        &self,
        effect: u8,
        c: RgbColor,
        brightness: u8,
        speed: u8,
    ) -> Result<()> {
        let raw_brightness = match brightness {
            1 => 0x14,
            2 => 0x28,
            _ => 0x3C,
        };
        let speed = speed.clamp(1, 10);
        let payload = [0x13, effect, c.r(), c.g(), c.b(), raw_brightness, speed];
        self.send_edifier_packet(0x6B, &payload)
    }

    pub fn set_pixel_screen_color(&self, c: RgbColor) -> Result<()> {
        let payload = [0x03, c.r(), c.g(), c.b()];
        self.send_edifier_packet(0xEF, &payload)
    }

    pub fn set_screen_ui_model(&self, model_id: u8, c: RgbColor) -> Result<()> {
        let payload = [0x02, c.r(), c.g(), c.b(), 0x00, 0x01, model_id, 0xFF, 0xFF];
        self.send_edifier_packet(0xEF, &payload)
    }

    pub fn set_screen_scene(&self, category: u8, index: u8, c: RgbColor) -> Result<()> {
        let payload = [0x01, c.r(), c.g(), c.b(), 0x00, 0x01, category, index, 0xFF];
        self.send_edifier_packet(0xEF, &payload)
    }
}

pub struct EdifierHaloAmbientController {
    shared: Arc<EdifierHaloSharedDevice>,
    state: ControllerState,
}

impl EdifierHaloAmbientController {
    pub fn open(shared: Arc<EdifierHaloSharedDevice>) -> Self {
        let mk_speed_mode = |name: &str, value: i32, has_color: bool| Mode {
            name: name.into(),
            value,
            flags: if has_color {
                ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE
            } else {
                ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::AUTOMATIC_SAVE
            },
            color_mode: if has_color {
                ModeColorMode::PerLed
            } else {
                ModeColorMode::None
            },
            speed_min: 1,
            speed_max: 10,
            speed: 10,
            brightness_min: 1,
            brightness_max: 3,
            brightness: 3,
            ..Default::default()
        };

        let modes = vec![
            mk_speed_mode("Breathing", 1, true),
            mk_speed_mode("Rainbow", 2, false),
            Mode {
                name: "Static".into(),
                value: 3,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::ModeSpecific,
                brightness_min: 1,
                brightness_max: 3,
                brightness: 3,
                ..Default::default()
            },
            mk_speed_mode("Glittering and colorful", 4, false),
            mk_speed_mode("Light-flow", 5, false),
            mk_speed_mode("Dynamic Shadows", 6, false),
        ];

        let state = ControllerState {
            name: "Edifier Halo Pixelbar - Light Effects".into(),
            vendor: "Edifier".into(),
            description: "Edifier Halo PixelBar Light Effects".into(),
            serial: shared.serial.clone(),
            location: format!("HID: {}", shared.location),
            device_type: DeviceType::Speaker,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 2,
            zones: vec![Zone {
                name: "Light Effects".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Light Effects".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Self { shared, state }
    }
}

impl RgbController for EdifierHaloAmbientController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let m = &self.state.modes[self.state.active_mode];
        self.shared.set_ambient_light_power(true)?;
        self.shared.set_ambient_light(
            m.value as u8,
            self.state.colors[0],
            m.brightness as u8,
            m.speed as u8,
        )
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub struct EdifierHaloScreenController {
    shared: Arc<EdifierHaloSharedDevice>,
    state: ControllerState,
}

impl EdifierHaloScreenController {
    pub fn open(shared: Arc<EdifierHaloSharedDevice>) -> Self {
        let mut modes = Vec::new();
        for i in 0..11u8 {
            modes.push(Mode {
                name: format!("Clock {}", i + 1),
                value: i as i32,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
        }
        for &(cname, cid) in &[
            ("Gaming", 1u8),
            ("Work", 2),
            ("Study", 3),
            ("Cats", 4),
            ("Dogs", 5),
            ("Buzzwords", 6),
            ("Cyberpunk", 7),
            ("Spectrum", 8),
        ] {
            modes.push(Mode {
                name: cname.into(),
                value: (cid as i32) << 8,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            });
        }

        let state = ControllerState {
            name: "Edifier Halo Pixelbar - Pixel Display".into(),
            vendor: "Edifier".into(),
            description: "Edifier Halo PixelBar Pixel Display Color".into(),
            serial: shared.serial.clone(),
            location: format!("HID: {}", shared.location),
            device_type: DeviceType::Speaker,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Screen Color".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Screen Text".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Self { shared, state }
    }
}

impl RgbController for EdifierHaloScreenController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::WHITE);
        self.shared.set_pixel_screen_color(c)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::WHITE);
        let val = self.state.modes[self.state.active_mode].value;
        let category = ((val >> 8) & 0xFF) as u8;
        let index = (val & 0xFF) as u8;
        if category == 0 {
            self.shared.set_screen_scene(0, index, c)
        } else {
            self.shared.set_screen_ui_model(category, c)
        }
    }
}

pub fn detect_edifier_halo(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, EDIFIER_SPECS, |dev, info, _spec| {
        let shared = EdifierHaloSharedDevice::new(
            dev,
            info.path_str.clone(),
            info.serial_number.clone(),
        );
        vec![
            Box::new(EdifierHaloAmbientController::open(Arc::clone(&shared))),
            Box::new(EdifierHaloScreenController::open(shared)),
        ]
    })
}
