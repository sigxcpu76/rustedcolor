use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const SAYO_VID: u16 = 0x8089;
pub const SAYO_DEVICE_E1_PID: u16 = 0x0007;

pub const SAYO_SPECS: &[HidMatchSpec] = &[HidMatchSpec::page_usage(
    "SayoDevice E1",
    SAYO_VID,
    SAYO_DEVICE_E1_PID,
    0xFF11,
    0x0002,
)];

const SAYO_MODE_DIRECT: i32 = 0xFF;
const SAYO_MODE_BREATHING: i32 = 0x02;
const SAYO_MODE_WAVE: i32 = 0x04;
const SAYO_MODE_SWITCH: i32 = 0x06;
const SAYO_MODE_BLINK: i32 = 0x08;

pub struct SayoDeviceController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl SayoDeviceController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let ctrl = Self {
            dev,
            state: ControllerState {
                name: name.to_string(),
                vendor: "SayoDevice".to_string(),
                description: "SayoDevice E1".to_string(),
                serial,
                location,
                device_type: DeviceType::Keyboard,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: SAYO_MODE_DIRECT,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                        color_mode: ModeColorMode::PerLed,
                        ..Default::default()
                    },
                    Mode {
                        name: "Breathing".to_string(),
                        value: SAYO_MODE_BREATHING,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_RANDOM_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::MANUAL_SAVE,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 0,
                        speed_max: 3,
                        speed: 1,
                        ..Default::default()
                    },
                    Mode {
                        name: "Wave".to_string(),
                        value: SAYO_MODE_WAVE,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_RANDOM_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::MANUAL_SAVE,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 0,
                        speed_max: 3,
                        speed: 1,
                        ..Default::default()
                    },
                    Mode {
                        name: "Switch".to_string(),
                        value: SAYO_MODE_SWITCH,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_RANDOM_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::MANUAL_SAVE,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 0,
                        speed_max: 3,
                        speed: 1,
                        ..Default::default()
                    },
                    Mode {
                        name: "Blink".to_string(),
                        value: SAYO_MODE_BLINK,
                        flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                            | ModeFlags::HAS_RANDOM_COLOR
                            | ModeFlags::HAS_SPEED
                            | ModeFlags::MANUAL_SAVE,
                        color_mode: ModeColorMode::ModeSpecific,
                        colors_min: 1,
                        colors_max: 1,
                        colors: vec![RgbColor::from_rgb(0xFF, 0x00, 0x00)],
                        speed_min: 0,
                        speed_max: 3,
                        speed: 1,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![Zone {
                    name: "Underglow".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "LED 1".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    pub fn build_packet(payload: &[u8]) -> [u8; 64] {
        let mut buf = [0u8; 64];
        buf[0] = 0x21;
        buf[1] = 0x12;
        let len = payload.len().min(60);
        buf[4..4 + len].copy_from_slice(&payload[..len]);

        let mut csum: u16 = u16::from_le_bytes([buf[0], buf[1]]);
        let mut i = 4;
        while i + 1 < 64 {
            csum = csum.wrapping_add(u16::from_le_bytes([buf[i], buf[i + 1]]));
            i += 2;
        }
        let csum_bytes = csum.to_le_bytes();
        buf[2] = csum_bytes[0];
        buf[3] = csum_bytes[1];
        buf
    }

    fn flush_input(&self) {
        let mut dump = [0u8; 64];
        while let Ok(n) = self.dev.read_timeout(&mut dump, 0) {
            if n == 0 {
                break;
            }
        }
    }

    fn send_state(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let hw_mode: u8 = if mode.value == SAYO_MODE_DIRECT {
            0x00
        } else {
            (mode.value & 0x0F) as u8
        };
        let speed = (3u32.saturating_sub(mode.speed.min(3))) as u8;
        let color_mode = if mode.color_mode == ModeColorMode::Random {
            1u8
        } else {
            0u8
        };
        let c = if mode.value == SAYO_MODE_DIRECT {
            self.state.colors[0]
        } else {
            mode.colors.first().copied().unwrap_or(RgbColor::BLACK)
        };
        let mode_byte = ((speed & 0x03) << 6) | ((color_mode & 0x03) << 4) | (hw_mode & 0x0F);

        let payload: [u8; 27] = [
            0x1C, 0x00, 0x11, 0x00, 0x01, 0x00, 0x00, 0x00, 0x15, 0x00, 0x28, 0x00, 0x26, 0x00,
            0x4C, 0x00, 0x26, 0x00, 0x00, 0x00, mode_byte, 0x00, 0x80, 0x80, c.r(), c.g(), c.b(),
        ];
        let pkt = Self::build_packet(&payload);
        self.dev.write(&pkt)?;
        self.flush_input();
        Ok(())
    }
}

impl RgbController for SayoDeviceController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_state()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_state()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.send_state()?;
        let save_pkt = Self::build_packet(&[0x06, 0x00, 0x0D, 0x00, 0x96, 0x72]);
        self.dev.write(&save_pkt)?;
        self.flush_input();
        Ok(())
    }
}

pub fn detect_sayo_device(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, SAYO_SPECS, |dev, info, spec| {
        match SayoDeviceController::open(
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
