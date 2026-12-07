use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const DREAM_CHEEKY_VID: u16 = 0x1D34;
pub const DREAM_CHEEKY_WEBMAIL_NOTIFIER_PID: u16 = 0x0004;

pub const DREAM_CHEEKY_SPECS: &[HidMatchSpec] = &[HidMatchSpec::vid_pid(
    "Dream Cheeky Webmail Notifier",
    DREAM_CHEEKY_VID,
    DREAM_CHEEKY_WEBMAIL_NOTIFIER_PID,
)];

pub struct DreamCheekyController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl DreamCheekyController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let init_packets: [[u8; 9]; 4] = [
            [0x00, 0x1F, 0x02, 0x00, 0x5F, 0x00, 0x00, 0x1F, 0x03],
            [0x00, 0x00, 0x02, 0x00, 0x5F, 0x00, 0x00, 0x1F, 0x04],
            [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F, 0x05],
            [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01],
        ];
        for pkt in &init_packets {
            dev.write(pkt)?;
        }

        let state = ControllerState {
            name: name.into(),
            vendor: "Dream Cheeky".into(),
            description: "Dream Cheeky Device".into(),
            location,
            serial,
            device_type: DeviceType::Accessory,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "LED".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "LED".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for DreamCheekyController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        let scale = |v: u8| -> u8 { (v >> 2) + u8::from(v == 255) };
        let buf = [
            0x00,
            scale(c.r()),
            scale(c.g()),
            scale(c.b()),
            0x00,
            0x00,
            0x00,
            0x1F,
            0x05,
        ];
        self.dev.write(&buf)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_dream_cheeky(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, DREAM_CHEEKY_SPECS, |dev, info, spec| {
        match DreamCheekyController::open(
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
