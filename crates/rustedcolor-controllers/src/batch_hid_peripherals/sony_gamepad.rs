use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

use super::common::{HidMatchSpec, crc32_ieee, detect_matching_hid};

pub const SONY_VID: u16 = 0x054C;

pub const SONY_DS4_V1_PID: u16 = 0x05C4;
pub const SONY_DS4_V2_PID: u16 = 0x09CC;
pub const SONY_DS4_RECEIVER_PID: u16 = 0x0BA0;
pub const SONY_DUALSENSE_PID: u16 = 0x0CE6;
pub const SONY_DUALSENSE_EDGE_PID: u16 = 0x0DF2;

pub const SONY_DS4_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::vid_pid("Sony DualShock 4", SONY_VID, SONY_DS4_V1_PID),
    HidMatchSpec::vid_pid("Sony DualShock 4", SONY_VID, SONY_DS4_V2_PID),
    HidMatchSpec::vid_pid("Sony DualShock 4", SONY_VID, SONY_DS4_RECEIVER_PID),
];

pub const SONY_DUALSENSE_SPECS: &[HidMatchSpec] = &[
    HidMatchSpec::vid_pid("Sony DualSense", SONY_VID, SONY_DUALSENSE_PID),
    HidMatchSpec::vid_pid("Sony DualSense Edge", SONY_VID, SONY_DUALSENSE_EDGE_PID),
];

pub struct SonyDS4Controller {
    dev: Box<dyn HidTransport>,
    is_bluetooth: bool,
    state: ControllerState,
}

impl SonyDS4Controller {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
    ) -> Result<Self> {
        let mut feat = [0u8; 64];
        feat[0] = 0x02;
        let _ = dev.get_feature_report(&mut feat);

        let mut is_bluetooth = false;
        let mut input = [0u8; 64];
        for _ in 0..5 {
            match dev.read_timeout(&mut input, 10) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if input[0] == 17 {
                        is_bluetooth = true;
                        break;
                    }
                }
            }
        }

        let ctrl = Self {
            dev,
            is_bluetooth,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Sony".to_string(),
                description: "Sony DualShock 4 Controller".to_string(),
                serial,
                location,
                device_type: DeviceType::Gamepad,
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
                    name: "Controller Zone".to_string(),
                    zone_type: ZoneType::Single,
                    leds_min: 1,
                    leds_max: 1,
                    leds_count: 1,
                    ..Default::default()
                }],
                leds: vec![Led {
                    name: "Controller LED".to_string(),
                    value: 0,
                }],
                colors: vec![RgbColor::BLACK],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    pub fn is_bluetooth(&self) -> bool {
        self.is_bluetooth
    }

    fn send_colors(&self) -> Result<()> {
        let c = self.state.colors[0];
        if self.is_bluetooth {
            let mut pkt = [0u8; 78];
            pkt[0] = 0x11;
            pkt[1] = 0xC0;
            pkt[3] = 0x07;
            pkt[8] = c.r();
            pkt[9] = c.g();
            pkt[10] = c.b();
            let mut crc_input = [0u8; 75];
            crc_input[0] = 0xA2;
            crc_input[1..75].copy_from_slice(&pkt[..74]);
            let crc = crc32_ieee(&crc_input).to_le_bytes();
            pkt[74..78].copy_from_slice(&crc);
            self.dev.write(&pkt)?;
        } else {
            let pkt: [u8; 11] = [0x05, 0x07, 0x00, 0x00, 0x00, 0x00, c.r(), c.g(), c.b(), 0x00, 0x00];
            self.dev.write(&pkt)?;
        }
        Ok(())
    }
}

impl RgbController for SonyDS4Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_colors()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct SonyDualSenseController {
    dev: Box<dyn HidTransport>,
    is_bluetooth: bool,
    state: ControllerState,
}

impl SonyDualSenseController {
    pub fn open(
        dev: Box<dyn HidTransport>,
        name: &str,
        location: String,
        serial: String,
        is_bluetooth: bool,
    ) -> Result<Self> {
        let mut leds = vec![Led {
            name: "LED 1".to_string(),
            value: 0,
        }];
        for i in 1..=5 {
            leds.push(Led {
                name: format!("Player {i}"),
                value: i,
            });
        }

        let ctrl = Self {
            dev,
            is_bluetooth,
            state: ControllerState {
                name: name.to_string(),
                vendor: "Sony".to_string(),
                description: "Sony DualSense Controller".to_string(),
                serial,
                location,
                device_type: DeviceType::Gamepad,
                flags: ControllerFlags::LOCAL,
                modes: vec![
                    Mode {
                        name: "Direct".to_string(),
                        value: 0x01,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0,
                        brightness_max: 2,
                        brightness: 1,
                        ..Default::default()
                    },
                    Mode {
                        name: "Mic Off".to_string(),
                        value: 0x00,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0,
                        brightness_max: 2,
                        brightness: 1,
                        ..Default::default()
                    },
                    Mode {
                        name: "Mic Pulse".to_string(),
                        value: 0x02,
                        flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                        color_mode: ModeColorMode::PerLed,
                        brightness_min: 0,
                        brightness_max: 2,
                        brightness: 1,
                        ..Default::default()
                    },
                ],
                active_mode: 0,
                zones: vec![
                    Zone {
                        name: "Lightbar".to_string(),
                        zone_type: ZoneType::Single,
                        start_idx: 0,
                        leds_min: 1,
                        leds_max: 1,
                        leds_count: 1,
                        ..Default::default()
                    },
                    Zone {
                        name: "Player LEDs".to_string(),
                        zone_type: ZoneType::Linear,
                        start_idx: 1,
                        leds_min: 5,
                        leds_max: 5,
                        leds_count: 5,
                        ..Default::default()
                    },
                ],
                leds,
                colors: vec![RgbColor::BLACK; 6],
                ..Default::default()
            },
        };
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn send_packet(&self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let lightbar = self.state.colors[0];
        let mut player_mask = 0u8;
        for (bit, &c) in self.state.colors[1..6].iter().enumerate() {
            if c != RgbColor::BLACK {
                player_mask |= 1 << bit;
            }
        }
        let br = 2u8.saturating_sub(mode.brightness.min(2) as u8);

        if self.is_bluetooth {
            let mut pkt = [0u8; 78];
            pkt[0] = 0x31;
            pkt[1] = 0x02;
            pkt[2] = 0x0F;
            pkt[3] = 0x55;
            pkt[10] = mode.value as u8;
            pkt[40] = 0xFF;
            pkt[43] = 0x02;
            pkt[44] = br;
            pkt[45] = 0x20 | player_mask;
            pkt[46] = lightbar.r();
            pkt[47] = lightbar.g();
            pkt[48] = lightbar.b();
            let mut crc_input = [0u8; 75];
            crc_input[0] = 0xA2;
            crc_input[1..75].copy_from_slice(&pkt[..74]);
            let crc = crc32_ieee(&crc_input).to_le_bytes();
            pkt[74..78].copy_from_slice(&crc);
            self.dev.write(&pkt)?;
        } else {
            let mut pkt = [0u8; 48];
            pkt[0] = 0x02;
            pkt[1] = 0x0F;
            pkt[2] = 0x55;
            pkt[9] = mode.value as u8;
            pkt[39] = 0xFF;
            pkt[43] = br;
            pkt[44] = 0x20 | player_mask;
            pkt[45] = lightbar.r();
            pkt[46] = lightbar.g();
            pkt[47] = lightbar.b();
            self.dev.write(&pkt)?;
        }
        Ok(())
    }
}

impl RgbController for SonyDualSenseController {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_packet()
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.send_packet()
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.send_packet()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.send_packet()
    }
}

pub fn detect_sony_ds4(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, SONY_DS4_SPECS, |dev, info, spec| {
        match SonyDS4Controller::open(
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

pub fn detect_sony_dualsense(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    detect_matching_hid(api, devices, SONY_DUALSENSE_SPECS, |dev, info, spec| {
        match SonyDualSenseController::open(
            dev,
            spec.name,
            format!("HID: {}", info.path_str),
            info.serial_number.clone(),
            info.interface_number == -1,
        ) {
            Ok(c) => vec![Box::new(c)],
            Err(_) => Vec::new(),
        }
    })
}
