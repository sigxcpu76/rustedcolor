use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, detect_matching_hid};

pub const CREATIVE_VID: u16 = 0x041E;
pub const CREATIVE_SOUNDBLASTERX_G6_PID: u16 = 0x3256;

pub const CREATIVE_XG6_SPECS: &[HidMatchSpec] = &[HidMatchSpec::iface(
    "Creative SoundBlasterX G6",
    CREATIVE_VID,
    CREATIVE_SOUNDBLASTERX_G6_PID,
    4,
)];

pub struct CreativeSoundBlasterXG6Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CreativeSoundBlasterXG6Controller {
    pub fn open(dev: Box<dyn HidTransport>, name: &str, location: String) -> Result<Self> {
        let state = ControllerState {
            name: name.into(),
            vendor: "Creative".into(),
            description: "Creative SoundBlasterX G6 Device".into(),
            location,
            device_type: DeviceType::Headset,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Logo".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "Logo".into(),
                value: 0,
            }],
            colors: vec![RgbColor::BLACK; 1],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for CreativeSoundBlasterXG6Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors[0];
        let brightness = self.state.modes[self.state.active_mode].brightness as u8;

        let mut pkt1 = [0u8; 64];
        pkt1[1..6].copy_from_slice(&[0x5A, 0x3A, 0x02, 0x06, 0x01]);
        self.dev.write(&pkt1)?;

        let mut pkt2 = [0u8; 64];
        pkt2[1..5].copy_from_slice(&[0x5A, 0x3A, 0x06, 0x04]);
        pkt2[6] = 0x03;
        pkt2[7] = 0x01;
        pkt2[9] = 0x01;
        self.dev.write(&pkt2)?;

        let mut pkt3 = [0u8; 64];
        pkt3[1..5].copy_from_slice(&[0x5A, 0x3A, 0x09, 0x0A]);
        pkt3[6] = 0x03;
        pkt3[7] = 0x01;
        pkt3[8] = 0x01;
        pkt3[9] = brightness;
        pkt3[10] = c.b();
        pkt3[11] = c.g();
        pkt3[12] = c.r();
        self.dev.write(&pkt3)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_creative_xg6(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, CREATIVE_XG6_SPECS, |dev, info, spec| {
        match CreativeSoundBlasterXG6Controller::open(dev, spec.name, format!("HID: {}", info.path_str)) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}

/// Windows-only HDAudio definition for Creative SoundBlaster AE-5 / AE-5 Plus
/// (`PCI\VEN_1102&DEV_0012`, IOCTL `0x77772400` over `\\?\...\gpdhda`).
#[cfg(target_os = "windows")]
pub mod creative_ae5_windows {
    pub const AE5_VENDOR_ID: u16 = 0x1102;
    pub const AE5_DEVICE_ID: u16 = 0x0012;
    pub const AE5_SUBSYS_STANDARD: u32 = 0x0051_1102;
    pub const AE5_SUBSYS_PLUS: u32 = 0x0191_1102;
    pub const AE5_INTERNAL_LED_COUNT: usize = 5;
    pub const AE5_EXTERNAL_LED_COUNT_MAX: usize = 100;
    pub const AE5_IOCTL_CODE: u32 = 0x7777_2400;
    pub const AE5_CMD_INTERNAL: u8 = 0x03;
    pub const AE5_CMD_EXTERNAL: u8 = 0x02;

    #[repr(C, packed)]
    pub struct Ae5LedCommand {
        pub command: u8,
        pub padding1: [u8; 11],
        pub packet_led_count: u8,
        pub padding2: [u8; 3],
        pub data_length_low: u8,
        pub data_length_high: u8,
        pub padding3: [u8; 2],
        pub led_data: [u8; 400],
        pub padding4: [u8; 624],
    }

    impl Default for Ae5LedCommand {
        fn default() -> Self {
            Self {
                command: 0,
                padding1: [0; 11],
                packet_led_count: 0,
                padding2: [0; 3],
                data_length_low: 0,
                data_length_high: 0,
                padding3: [0; 2],
                led_data: [0; 400],
                padding4: [0; 624],
            }
        }
    }
}
