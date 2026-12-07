use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, NativeUsbDevice, RgbColor,
    RgbController, UsbDeviceInfo, UsbTransport, Zone, ZoneType,
};

pub const LIAN_LI_ENE_VID: u16 = 0x0CF2;
pub const LIAN_LI_NUVOTON_VID: u16 = 0x0416;

pub const LIAN_LI_UNI_HUB_PID: u16 = 0x7750;
pub const LIAN_LI_UNI_HUB_SL_PID: u16 = 0xA100;
pub const LIAN_LI_UNI_HUB_AL_PID: u16 = 0xA101;
pub const LIAN_LI_UNI_HUB_SLINF_PID: u16 = 0xA102;
pub const LIAN_LI_UNI_HUB_SLV2_PID: u16 = 0xA103;
pub const LIAN_LI_UNI_HUB_ALV2_PID: u16 = 0xA104;
pub const LIAN_LI_UNI_HUB_SLV2_V05_PID: u16 = 0xA105;
pub const LIAN_LI_STRIMER_L_CONNECT_PID: u16 = 0xA200;
pub const LIAN_LI_GAII_TRINITY_PID: u16 = 0x7373;
pub const LIAN_LI_GAII_TRINITY_PERF_PID: u16 = 0x7371;
pub const LIAN_LI_UNIVERSAL_SCREEN_PID: u16 = 0x8050;

// ============================================================================
// 28a. LianLiUniHubController (LibUSB 0CF2:7750)
// ============================================================================

const UNIHUB_ACTION_ADDR: u16 = 0xE021;
const UNIHUB_COMMIT_ADDR: u16 = 0xE02F;

#[derive(Clone, Copy)]
struct UniHubChannelCfg {
    fan_count_offset: u8,
    led_action: u16,
    led_commit: u16,
    led_mode: u16,
    led_speed: u16,
    led_direction: u16,
    led_brightness: u16,
}

const UNIHUB_CHANNELS: [UniHubChannelCfg; 4] = [
    UniHubChannelCfg {
        fan_count_offset: 0x00,
        led_action: 0xE300,
        led_commit: 0xE02F,
        led_mode: 0xE021,
        led_speed: 0xE022,
        led_direction: 0xE023,
        led_brightness: 0xE029,
    },
    UniHubChannelCfg {
        fan_count_offset: 0x10,
        led_action: 0xE3C0,
        led_commit: 0xE03F,
        led_mode: 0xE031,
        led_speed: 0xE032,
        led_direction: 0xE033,
        led_brightness: 0xE039,
    },
    UniHubChannelCfg {
        fan_count_offset: 0x20,
        led_action: 0xE480,
        led_commit: 0xE04F,
        led_mode: 0xE041,
        led_speed: 0xE042,
        led_direction: 0xE043,
        led_brightness: 0xE049,
    },
    UniHubChannelCfg {
        fan_count_offset: 0x30,
        led_action: 0xE540,
        led_commit: 0xE05F,
        led_mode: 0xE051,
        led_speed: 0xE052,
        led_direction: 0xE053,
        led_brightness: 0xE059,
    },
];

pub struct LianLiUniHubController {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl LianLiUniHubController {
    pub fn with_usb(usb: Box<dyn UsbTransport>, location: &str) -> Self {
        let mut ver_buf = [0u8; 5];
        let version = if usb
            .control_read(0xC0, 0x81, 0, 0xB500, &mut ver_buf, 1000)
            .unwrap_or(0)
            == 5
        {
            format!(
                "{:x}.{:x}.{:x}.{:x}.{:x}",
                ver_buf[0], ver_buf[1], ver_buf[2], ver_buf[3], ver_buf[4]
            )
        } else {
            String::new()
        };

        let mut zones = Vec::with_capacity(4);
        let mut leds = Vec::new();
        for ch in 0..4 {
            let zname = format!("Channel {}", ch + 1);
            for l in 0..16 {
                leds.push(Led {
                    name: format!("{zname} LED {}", l + 1),
                    value: l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: ch * 16,
                leds_count: 16,
                leds_min: 0,
                leds_max: 64,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: 0x05,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 4,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Color Cycle".into(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Runway".into(),
                value: 0x1C,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Meteor".into(),
                value: 0x07,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: "Lian Li Uni Hub".into(),
            vendor: "Lian Li".into(),
            description: "Lian Li Uni Hub Device".into(),
            version,
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { usb, state }
    }

    fn send_config(&mut self, w_index: u16, data: &[u8]) -> Result<()> {
        self.usb
            .control_write(0x40, 0x80, 0x00, w_index, data, 1000)?;
        Ok(())
    }

    fn send_commit(&mut self, w_index: u16) -> Result<()> {
        self.send_config(w_index, &[0x01])
    }

    fn speed_byte(speed: u32) -> u8 {
        match speed {
            0 => 0x04,
            1 => 0x03,
            2 => 0x02,
            3 => 0x01,
            _ => 0x00,
        }
    }

    fn al_speed_byte(speed: u32) -> u8 {
        match speed {
            0 => 0x02,
            1 => 0x01,
            2 => 0x00,
            3 => 0xFF,
            _ => 0xFE,
        }
    }

    fn brightness_byte(bri: u32) -> u8 {
        match bri {
            0 => 0x08,
            1 => 0x03,
            2 => 0x02,
            3 => 0x01,
            _ => 0x00,
        }
    }
}

impl RgbController for LianLiUniHubController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let speed = Self::speed_byte(mode.speed);
        let dir = if mode.direction == ModeDirection::Right {
            0x01
        } else {
            0x00
        };
        let bri = Self::brightness_byte(mode.brightness);

        for (ch, cfg) in UNIHUB_CHANNELS.iter().enumerate() {
            let (start, leds_count) = {
                let z = &self.state.zones[ch];
                (z.start_idx, z.leds_count)
            };
            let fan_count = if leds_count == 0 {
                0xFFu8
            } else {
                ((leds_count.saturating_sub(1)) / 16).min(3) as u8
            };
            if fan_count != 0xFF {
                self.send_config(UNIHUB_ACTION_ADDR, &[0x32, cfg.fan_count_offset | fan_count])?;
                self.send_commit(UNIHUB_COMMIT_ADDR)?;
            }

            let mut buf = [0u8; 192];
            if mode.color_mode == ModeColorMode::PerLed {
                let count = (leds_count as usize).min(64);
                for i in 0..count {
                    if let Some(&c) = self.state.colors.get(start + i) {
                        buf[i * 3] = c.r();
                        buf[i * 3 + 1] = c.b();
                        buf[i * 3 + 2] = c.g();
                    }
                }
            } else if !mode.colors.is_empty() {
                for (i, &c) in mode.colors.iter().take(4).enumerate() {
                    buf[i * 3] = c.r();
                    buf[i * 3 + 1] = c.b();
                    buf[i * 3 + 2] = c.g();
                }
            }
            self.send_config(cfg.led_action, &buf)?;
            let mode_byte = if fan_count == 0xFF {
                0x01
            } else {
                mode.value as u8
            };
            self.send_config(cfg.led_mode, &[mode_byte])?;
            self.send_config(cfg.led_speed, &[speed])?;
            self.send_config(cfg.led_direction, &[dir])?;
            self.send_config(cfg.led_brightness, &[bri])?;
            self.send_commit(cfg.led_commit)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn resize_zone(&mut self, zone: usize, new_size: u32) -> Result<()> {
        if let Some(z) = self.state.zones.get_mut(zone) {
            z.leds_count = new_size.min(z.leds_max);
            self.state.setup_colors();
        }
        Ok(())
    }
}

// ============================================================================
// 28b. LianLiUniHubAl10Controller (LibUSB 0CF2:A101 AL10 fallback)
// ============================================================================

const UNIHUB_AL10_ACTION_ADDR: u16 = 0xE020;

#[derive(Clone, Copy)]
struct UniHubAl10ChannelCfg {
    led_action: u16,
}

const UNIHUB_AL10_CHANNELS: [UniHubAl10ChannelCfg; 4] = [
    UniHubAl10ChannelCfg { led_action: 0xE500 },
    UniHubAl10ChannelCfg { led_action: 0xE5F0 },
    UniHubAl10ChannelCfg { led_action: 0xE6E0 },
    UniHubAl10ChannelCfg { led_action: 0xE7D0 },
];

pub struct LianLiUniHubAl10Controller {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl LianLiUniHubAl10Controller {
    pub fn with_usb(usb: Box<dyn UsbTransport>, location: &str) -> Self {
        let mut zones = Vec::with_capacity(4);
        let mut leds = Vec::new();
        for ch in 0..4 {
            let zname = format!("Channel {}", ch + 1);
            for l in 0..20 {
                leds.push(Led {
                    name: format!("{zname} LED {}", l + 1),
                    value: l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: ch * 20,
                leds_count: 20,
                leds_min: 0,
                leds_max: 80,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: 0x05,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 4,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: "Lian Li Uni Hub - AL10".into(),
            vendor: "Lian Li".into(),
            description: "Lian Li Uni Hub AL10 Device".into(),
            version: String::new(),
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { usb, state }
    }
}

impl RgbController for LianLiUniHubAl10Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes[self.state.active_mode].clone();
        let speed = LianLiUniHubController::al_speed_byte(mode.speed);
        let dir = if mode.direction == ModeDirection::Right {
            0x01
        } else {
            0x00
        };
        let bri = LianLiUniHubController::brightness_byte(mode.brightness);

        for (ch, _cfg) in UNIHUB_AL10_CHANNELS.iter().enumerate() {
            let z = &self.state.zones[ch];
            let fan_count = if z.leds_count == 0 {
                0xFFu8
            } else {
                ((z.leds_count.saturating_sub(1)) / 20).min(3) as u8
            };
            if fan_count != 0xFF {
                let mut config_fan_count = [0u8; 16];
                config_fan_count[0x01] = 0x40;
                config_fan_count[0x02] = (ch as u8) + 1;
                config_fan_count[0x03] = fan_count + 1;
                config_fan_count[0x0F] = 0x01;
                self.usb.control_write(
                    0x40,
                    0x80,
                    0,
                    UNIHUB_AL10_ACTION_ADDR,
                    &config_fan_count,
                    1000,
                )?;
            }
        }

        for (ch, cfg) in UNIHUB_AL10_CHANNELS.iter().enumerate() {
            let z = &self.state.zones[ch];
            let active = z.leds_count > 0;
            let mut buf = [0u8; 240];
            if active {
                let start = z.start_idx;
                let count = (z.leds_count as usize).min(80);
                for i in 0..count {
                    if let Some(&c) = self.state.colors.get(start + i) {
                        let (mut r, mut g, mut b) = (c.r(), c.g(), c.b());
                        if r > 153 && r == g && r == b {
                            r = 153;
                            g = 153;
                            b = 153;
                        }
                        buf[i * 3] = r;
                        buf[i * 3 + 1] = b;
                        buf[i * 3 + 2] = g;
                    }
                }
            }

            for fan_idx in 0..4usize {
                let fan_off = fan_idx * 60;
                self.usb.control_write(
                    0x40,
                    0x80,
                    0,
                    cfg.led_action + (60 * fan_idx as u16),
                    &buf[fan_off..fan_off + 24],
                    1000,
                )?;
            }

            let mut led_config = [0u8; 16];
            led_config[0x01] = if active { mode.value as u8 } else { 0x01 };
            led_config[0x02] = speed;
            led_config[0x03] = dir;
            if active {
                led_config[0x09] = bri;
            }
            led_config[0x0F] = 0x01;
            self.usb.control_write(
                0x40,
                0x80,
                0,
                UNIHUB_AL10_ACTION_ADDR + (ch as u16 * 32),
                &led_config,
                1000,
            )?;

            for fan_idx in 0..4usize {
                let rim_off = fan_idx * 60 + 24;
                self.usb.control_write(
                    0x40,
                    0x80,
                    0,
                    cfg.led_action + 24 + (60 * fan_idx as u16),
                    &buf[rim_off..rim_off + 36],
                    1000,
                )?;
            }

            self.usb.control_write(
                0x40,
                0x80,
                0,
                UNIHUB_AL10_ACTION_ADDR + 16 + (ch as u16 * 32),
                &led_config,
                1000,
            )?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// ============================================================================
// 28c. LianLiUniversalScreenController (LibUSB 0416:8050)
// ============================================================================

const UNIVERSAL_SCREEN_LED_COUNT: usize = 60;

pub struct LianLiUniversalScreenController {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl LianLiUniversalScreenController {
    pub fn with_usb(mut usb: Box<dyn UsbTransport>, location: &str) -> Self {
        let _ = usb.set_auto_detach_kernel_driver(true);
        let _ = usb.claim_interface(0);

        let mut leds = Vec::with_capacity(UNIVERSAL_SCREEN_LED_COUNT);
        for i in 0..UNIVERSAL_SCREEN_LED_COUNT {
            leds.push(Led {
                name: format!("Screen LED {i}"),
                value: i as u32,
            });
        }
        let zones = vec![Zone {
            name: "Screen Lighting".into(),
            zone_type: ZoneType::Linear,
            start_idx: 0,
            leds_count: UNIVERSAL_SCREEN_LED_COUNT as u32,
            leds_min: UNIVERSAL_SCREEN_LED_COUNT as u32,
            leds_max: UNIVERSAL_SCREEN_LED_COUNT as u32,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        let modes = vec![Mode {
            name: "Direct".into(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: "Lian Li Universal Screen".into(),
            vendor: "Lian Li".into(),
            description: "Lian Li 8.8\" Universal Screen LEDs".into(),
            version: String::new(),
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::Monitor,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { usb, state }
    }
}

impl RgbController for LianLiUniversalScreenController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let count = self.state.colors.len();
        let mut offset = 0usize;
        while offset < count {
            let chunk_len = (count - offset).min(20);
            let mut buf = [0u8; 64];
            buf[0] = 0x11;
            buf[1] = offset as u8;
            for i in 0..chunk_len {
                let c = self.state.colors[offset + i];
                buf[4 + i * 3] = c.r();
                buf[5 + i * 3] = c.g();
                buf[6 + i * 3] = c.b();
            }
            self.usb.bulk_write(0x01, &buf, 25)?;
            offset += chunk_len;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

// ============================================================================
// 28d. LianLiUniHubSlController (HID 0CF2:A100, v1.8)
// ============================================================================

const UNIHUB_SL_REPORT_ID: u8 = 0xE0;

pub struct LianLiUniHubSlController {
    hid: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LianLiUniHubSlController {
    pub fn with_hid(hid: Box<dyn HidTransport>, location: &str, name: &str) -> Self {
        let mut zones = Vec::with_capacity(4);
        let mut leds = Vec::new();
        for ch in 0..4 {
            let zname = format!("Channel {}", ch + 1);
            for l in 0..16 {
                leds.push(Led {
                    name: format!("{zname} LED {}", l + 1),
                    value: l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: ch * 16,
                leds_count: 16,
                leds_min: 0,
                leds_max: 64,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Static".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 0x05,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 1,
                colors_max: 4,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Runway Merged".into(),
                value: 0x1C,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Lian Li".into(),
            description: "Lian Li Uni Hub - SL Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("HID: {location}"),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { hid, state }
    }

    fn send_activate(&self, ch: usize, fans: u8) -> Result<()> {
        let mut buf = [0u8; 11];
        buf[0] = UNIHUB_SL_REPORT_ID;
        buf[1] = 0x10;
        buf[2] = 0x32;
        buf[3] = 0x10 * (ch as u8) + fans;
        self.hid.write(&buf)?;
        Ok(())
    }

    fn send_merge(&self, merged: bool) -> Result<()> {
        let mut buf = [0u8; 11];
        buf[0] = UNIHUB_SL_REPORT_ID;
        buf[1] = 0x10;
        if merged {
            buf[2] = 0x33;
            buf[3] = 0x00;
            buf[4] = 0x01;
            buf[5] = 0x02;
            buf[6] = 0x03;
            buf[7] = 0x08;
        } else {
            buf[2] = 0x34;
        }
        self.hid.write(&buf)?;
        Ok(())
    }

    fn send_zone(&self, ch: usize) -> Result<()> {
        let z = &self.state.zones[ch];
        let mode = &self.state.modes[self.state.active_mode];
        let bri_scale = mode.brightness as f32 / mode.brightness_max.max(1) as f32;

        let mut pkt = vec![0u8; 2 + 64 * 3];
        pkt[0] = UNIHUB_SL_REPORT_ID;
        pkt[1] = 0x30 + ch as u8;
        if mode.color_mode == ModeColorMode::PerLed {
            let start = z.start_idx as usize;
            let count = (z.leds_count as usize).min(64);
            for i in 0..count {
                if let Some(&c) = self.state.colors.get(start + i) {
                    pkt[2 + i * 3] = (c.r() as f32 * bri_scale) as u8;
                    pkt[2 + i * 3 + 1] = (c.b() as f32 * bri_scale) as u8;
                    pkt[2 + i * 3 + 2] = (c.g() as f32 * bri_scale) as u8;
                }
            }
        } else {
            for (fan, &c) in mode.colors.iter().take(4).enumerate() {
                for l in 0..16 {
                    let off = 2 + (fan * 16 + l) * 3;
                    pkt[off] = (c.r() as f32 * bri_scale) as u8;
                    pkt[off + 1] = (c.b() as f32 * bri_scale) as u8;
                    pkt[off + 2] = (c.g() as f32 * bri_scale) as u8;
                }
            }
        }
        self.hid.write(&pkt)?;

        let mut mbuf = [0u8; 11];
        mbuf[0] = UNIHUB_SL_REPORT_ID;
        mbuf[1] = 0x10 + ch as u8;
        mbuf[2] = mode.value as u8;
        mbuf[3] = LianLiUniHubController::al_speed_byte(mode.speed);
        mbuf[4] = if mode.direction == ModeDirection::Right {
            1
        } else {
            0
        };
        mbuf[5] = LianLiUniHubController::brightness_byte(mode.brightness);
        self.hid.write(&mbuf)?;
        Ok(())
    }
}

impl RgbController for LianLiUniHubSlController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let merged = self.state.modes[self.state.active_mode]
            .name
            .contains("Merged");
        for ch in 0..4 {
            let fans = ((self.state.zones[ch].leds_count + 15) / 16).min(4) as u8;
            self.send_activate(ch, fans)?;
        }
        self.send_merge(merged)?;
        for ch in 0..4 {
            if merged && ch > 0 {
                break;
            }
            self.send_zone(ch)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        if zone < 4 {
            self.send_zone(zone)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// ============================================================================
// 28e. LianLiUniHubAlController (HID 0CF2:A101, v1.7)
// ============================================================================

pub struct LianLiUniHubAlController {
    hid: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LianLiUniHubAlController {
    pub fn with_hid(hid: Box<dyn HidTransport>, location: &str, name: &str) -> Self {
        let mut zones = Vec::with_capacity(4);
        let mut leds = Vec::new();
        for ch in 0..4 {
            let zname = format!("Channel {}", ch + 1);
            for l in 0..20 {
                leds.push(Led {
                    name: format!("{zname} LED {}", l + 1),
                    value: l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: ch * 20,
                leds_count: 20,
                leds_min: 0,
                leds_max: 80,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Static Color".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 0x28,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Lian Li".into(),
            description: "Lian Li Uni Hub - AL Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("HID: {location}"),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { hid, state }
    }

    fn send_channel(&self, ch: usize) -> Result<()> {
        let z = &self.state.zones[ch];
        if z.leds_count == 0 {
            return Ok(());
        }
        let num_fans = ((z.leds_count.saturating_sub(1)) / 20).min(3) + 1;
        let mode = &self.state.modes[self.state.active_mode];
        let bri_scale = mode.brightness as f32 / 4.0;

        let mut start_pkt = [0u8; 65];
        start_pkt[0] = 0xE0;
        start_pkt[1] = 0x10;
        start_pkt[2] = 0x40;
        start_pkt[3] = (ch as u8) + 1;
        start_pkt[4] = num_fans as u8;
        self.hid.write(&start_pkt)?;

        let mut fan_buf = [0u8; 146];
        fan_buf[0] = 0xE0;
        fan_buf[1] = 0x30 + (ch as u8) * 2;
        let mut edge_buf = [0u8; 146];
        edge_buf[0] = 0xE0;
        edge_buf[1] = 0x31 + (ch as u8) * 2;

        let start = z.start_idx as usize;
        for led_idx in 0..(z.leds_count as usize).min(80) {
            let fan_idx = led_idx / 20;
            let mod_idx = led_idx % 20;
            let c = self
                .state
                .colors
                .get(start + led_idx)
                .copied()
                .unwrap_or(RgbColor::BLACK);
            let r = (c.r() as f32 * bri_scale) as u8;
            let g = (c.g() as f32 * bri_scale) as u8;
            let b = (c.b() as f32 * bri_scale) as u8;
            if mod_idx < 8 {
                let off = 2 + (fan_idx * 8 + mod_idx) * 3;
                fan_buf[off] = r;
                fan_buf[off + 1] = b;
                fan_buf[off + 2] = g;
            } else {
                let off = 2 + (fan_idx * 12 + (mod_idx - 8)) * 3;
                edge_buf[off] = r;
                edge_buf[off + 1] = b;
                edge_buf[off + 2] = g;
            }
        }
        self.hid.write(&fan_buf)?;
        self.hid.write(&edge_buf)?;

        for fan_or_edge in 0..=1u8 {
            let mut commit = [0u8; 65];
            commit[0] = 0xE0;
            commit[1] = 0x10 + fan_or_edge + (ch as u8) * 2;
            commit[2] = mode.value as u8;
            commit[3] = LianLiUniHubController::al_speed_byte(mode.speed);
            commit[4] = if mode.direction == ModeDirection::Right {
                1
            } else {
                0
            };
            commit[5] = LianLiUniHubController::brightness_byte(mode.brightness);
            self.hid.write(&commit)?;
        }
        Ok(())
    }
}

impl RgbController for LianLiUniHubAlController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for ch in 0..4 {
            self.send_channel(ch)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        if zone < 4 {
            self.send_channel(zone)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// ============================================================================
// 28f. LianLiUniHubSlV2Controller (HID 0CF2:A103/A104/A105)
// 28g. LianLiUniHubSlInfinityController (HID 0CF2:A102)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SlV2Kind {
    SlV2,
    SlInfinity,
}

pub struct LianLiUniHubSlV2Controller {
    hid: Box<dyn HidTransport>,
    kind: SlV2Kind,
    state: ControllerState,
}

impl LianLiUniHubSlV2Controller {
    pub fn with_hid(
        hid: Box<dyn HidTransport>,
        kind: SlV2Kind,
        location: &str,
        name: &str,
    ) -> Self {
        let mut zones = Vec::with_capacity(4);
        let mut leds = Vec::new();
        for ch in 0..4 {
            let zname = format!("Channel {}", ch + 1);
            for l in 0..16 {
                leds.push(Led {
                    name: format!("{zname} LED {}", l + 1),
                    value: l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: ch * 16,
                leds_count: 16,
                leds_min: 0,
                leds_max: 96,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 0x05,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        let desc = if kind == SlV2Kind::SlInfinity {
            "Lian Li Uni Hub - SL Infinity"
        } else {
            "Lian Li Uni Hub - SL V2"
        };
        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Lian Li".into(),
            description: desc.into(),
            version: String::new(),
            serial: String::new(),
            location: format!("HID: {location}"),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { hid, kind, state }
    }

    fn brightness_limit(c: RgbColor) -> f32 {
        let sum = c.r() as u32 + c.g() as u32 + c.b() as u32;
        if sum > 460 {
            460.0 / sum as f32
        } else {
            1.0
        }
    }

    fn send_channel(&self, ch: usize) -> Result<()> {
        let z = &self.state.zones[ch];
        if z.leds_count == 0 {
            return Ok(());
        }
        let num_fans = ((z.leds_count.saturating_sub(1)) / 16).min(5) + 1;
        let mode = &self.state.modes[self.state.active_mode];
        let bri = mode.brightness as f32 / 4.0;

        let pkt_len = if self.kind == SlV2Kind::SlV2 { 353 } else { 65 };
        let mut start_pkt = vec![0u8; pkt_len];
        start_pkt[0] = 0xE0;
        start_pkt[1] = 0x10;
        start_pkt[2] = 0x60;
        if self.kind == SlV2Kind::SlV2 {
            start_pkt[3] = ((ch as u8) << 4) + (num_fans as u8);
        } else {
            start_pkt[3] = 1 + (ch as u8) / 2;
            start_pkt[4] = 0x04;
        }
        self.hid.write(&start_pkt)?;

        let mut color_pkt = [0u8; 353];
        color_pkt[0] = 0xE0;
        color_pkt[1] = 0x30 + ch as u8;
        let start = z.start_idx as usize;
        for i in 0..(z.leds_count as usize).min(96) {
            let c = self
                .state
                .colors
                .get(start + i)
                .copied()
                .unwrap_or(RgbColor::BLACK);
            let scale = bri * Self::brightness_limit(c);
            color_pkt[2 + i * 3] = (c.r() as f32 * scale) as u8;
            color_pkt[2 + i * 3 + 1] = (c.b() as f32 * scale) as u8;
            color_pkt[2 + i * 3 + 2] = (c.g() as f32 * scale) as u8;
        }
        self.hid.write(&color_pkt)?;

        let mut commit_pkt = vec![0u8; pkt_len];
        commit_pkt[0] = 0xE0;
        commit_pkt[1] = 0x10 + ch as u8;
        commit_pkt[2] = mode.value as u8;
        commit_pkt[3] = LianLiUniHubController::al_speed_byte(mode.speed);
        commit_pkt[4] = if mode.direction == ModeDirection::Right {
            1
        } else {
            0
        };
        commit_pkt[5] = LianLiUniHubController::brightness_byte(mode.brightness);
        self.hid.write(&commit_pkt)?;
        Ok(())
    }
}

impl RgbController for LianLiUniHubSlV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for ch in 0..4 {
            self.send_channel(ch)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        if zone < 4 {
            self.send_channel(zone)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// ============================================================================
// 28h. LianLiStrimerLConnectController (HID 0CF2:A200)
// ============================================================================

const STRIMER_REPORT_ID: u8 = 0xE0;
const STRIMER_PACKET_SIZE: usize = 255;

pub struct LianLiStrimerLConnectController {
    hid: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LianLiStrimerLConnectController {
    pub fn with_hid(hid: Box<dyn HidTransport>, location: &str, name: &str) -> Self {
        let mut zones = Vec::with_capacity(12);
        let mut leds = Vec::new();
        let mut start = 0u32;

        for i in 0..6 {
            let zname = format!("24 Pin ATX Strip {i}");
            for l in 0..20 {
                leds.push(Led {
                    name: format!("{zname} LED {l}"),
                    value: start + l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: start as usize,
                leds_count: 20,
                leds_min: 20,
                leds_max: 20,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            start += 20;
        }
        for i in 0..6 {
            let zname = format!("8 Pin GPU Strip {i}");
            for l in 0..27 {
                leds.push(Led {
                    name: format!("{zname} LED {l}"),
                    value: start + l,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: start as usize,
                leds_count: 27,
                leds_min: 27,
                leds_max: 27,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            start += 27;
        }

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: 0x01,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 0x05,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Lian Li".into(),
            description: "Lian Li Strimer L Connect Device".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("HID: {location}"),
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { hid, state }
    }

    fn send_apply(&self) -> Result<()> {
        let mut buf = [0u8; STRIMER_PACKET_SIZE];
        buf[0] = STRIMER_REPORT_ID;
        buf[1] = 0x2C;
        buf[2] = 0x0F;
        buf[3] = 0xFF;
        self.hid.write(&buf)?;
        Ok(())
    }

    fn send_zone(&self, zone_idx: usize) -> Result<()> {
        let z = &self.state.zones[zone_idx];
        let mut buf = [0u8; STRIMER_PACKET_SIZE];
        buf[0] = STRIMER_REPORT_ID;
        buf[1] = 0x30 | (zone_idx as u8);
        let start = z.start_idx as usize;
        for i in 0..(z.leds_count as usize) {
            if let Some(&c) = self.state.colors.get(start + i) {
                let off = 2 + i * 3;
                buf[off] = c.r();
                buf[off + 1] = c.b();
                buf[off + 2] = c.g();
            }
        }
        self.hid.write(&buf)?;
        Ok(())
    }
}

impl RgbController for LianLiStrimerLConnectController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        if mode.color_mode == ModeColorMode::PerLed {
            for z in 0..self.state.zones.len() {
                self.send_zone(z)?;
            }
        }
        self.device_update_mode()?;
        self.send_apply()
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        if zone < self.state.zones.len() {
            self.send_zone(zone)?;
            self.send_apply()?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let speed_table = [0x02u8, 0x01, 0x00, 0xFE, 0xFF];
        let bri_table = [0x08u8, 0x03, 0x02, 0x01, 0x00];
        let sp = speed_table[(mode.speed as usize).min(4)];
        let br = bri_table[(mode.brightness as usize).min(4)];
        let dir = if mode.direction == ModeDirection::Left {
            1
        } else {
            0
        };
        for z in 0..self.state.zones.len() {
            let mut buf = [0u8; STRIMER_PACKET_SIZE];
            buf[0] = STRIMER_REPORT_ID;
            buf[1] = 0x10 | (z as u8);
            buf[2] = mode.value as u8;
            buf[3] = sp;
            buf[4] = dir;
            buf[5] = br;
            self.hid.write(&buf)?;
        }
        self.send_apply()
    }
}

// ============================================================================
// 28i. LianLiGAIITrinityController (HID 0416:7373 / 7371)
// ============================================================================

pub struct LianLiGAIITrinityController {
    hid: Box<dyn HidTransport>,
    state: ControllerState,
}

impl LianLiGAIITrinityController {
    pub fn with_hid(hid: Box<dyn HidTransport>, location: &str, name: &str) -> Self {
        let mut fw_req = [0u8; 64];
        fw_req[0] = 0x01;
        fw_req[1] = 0x86;
        let _ = hid.write(&fw_req);
        let mut r1 = [0u8; 64];
        let mut r2 = [0u8; 64];
        let n1 = hid.read_timeout(&mut r1, 200).unwrap_or(0);
        let n2 = hid.read_timeout(&mut r2, 200).unwrap_or(0);
        let version = if n1 > 6 && n2 > 6 {
            let s1 = std::str::from_utf8(&r1[6..n1])
                .unwrap_or("")
                .trim_end_matches('\0');
            let s2 = std::str::from_utf8(&r2[6..n2])
                .unwrap_or("")
                .trim_end_matches('\0');
            format!("{s1} ({s2})").replace(',', " ")
        } else {
            String::new()
        };

        let leds = vec![
            Led {
                name: "Inner Ring LEDs".into(),
                value: 0,
            },
            Led {
                name: "Outer Ring LEDs".into(),
                value: 1,
            },
        ];
        let zones = vec![Zone {
            name: "GAII Trinity".into(),
            zone_type: ZoneType::Linear,
            start_idx: 0,
            leds_count: 2,
            leds_min: 2,
            leds_max: 2,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        let modes = vec![
            Mode {
                name: "Static Color".into(),
                value: 0x03,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: 0x01,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Right,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Morph".into(),
                value: 0x02,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: 0x04,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 2,
                colors_max: 2,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                ..Default::default()
            },
            Mode {
                name: "Meteor".into(),
                value: 0x06,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 4,
                colors_max: 4,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 4],
                brightness_min: 0,
                brightness_max: 4,
                brightness: 4,
                direction: ModeDirection::Right,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Lian Li".into(),
            description: "Lian Li GAII Trinity".into(),
            version,
            serial: String::new(),
            location: format!("HID: {location}"),
            device_type: DeviceType::Cooler,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { hid, state }
    }
}

impl RgbController for LianLiGAIITrinityController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mut buf = [0u8; 64];
        buf[0x00] = 0x01;
        buf[0x01] = 0x83;
        buf[0x05] = 0x13;
        buf[0x06] = 0x02; // R_BOTH
        buf[0x07] = mode.value as u8;
        buf[0x08] = mode.brightness as u8;
        buf[0x09] = mode.speed as u8;
        buf[0x16] = if mode.direction == ModeDirection::Left {
            1
        } else {
            0
        };

        let colors: &[RgbColor] = if mode.color_mode == ModeColorMode::PerLed {
            &self.state.colors
        } else {
            &mode.colors
        };
        for (i, &c) in colors.iter().take(4).enumerate() {
            let off = 0x0A + i * 3;
            buf[off] = c.r();
            buf[off + 1] = c.g();
            buf[off + 2] = c.b();
        }
        self.hid.write(&buf)?;
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

// ============================================================================
// Detectors
// ============================================================================

pub fn detect_lian_li_usb(usb_devices: &[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in usb_devices {
        if info.vendor_id == LIAN_LI_ENE_VID && info.product_id == LIAN_LI_UNI_HUB_PID {
            if let Ok(dev) = NativeUsbDevice::open_info(info) {
                let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
                out.push(Box::new(LianLiUniHubController::with_usb(
                    Box::new(dev),
                    &loc,
                )));
            }
        } else if info.vendor_id == LIAN_LI_NUVOTON_VID
            && info.product_id == LIAN_LI_UNIVERSAL_SCREEN_PID
        {
            if let Ok(dev) = NativeUsbDevice::open_info(info) {
                let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
                out.push(Box::new(LianLiUniversalScreenController::with_usb(
                    Box::new(dev),
                    &loc,
                )));
            }
        }
    }
    out
}

pub fn detect_lian_li_hid(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in devices {
        let vid = info.vendor_id;
        let pid = info.product_id;
        let loc = &info.path_str;

        if vid == LIAN_LI_ENE_VID
            && info.interface_number == 1
            && info.usage_page == 0xFF72
            && info.usage == 0xA1
        {
            match pid {
                LIAN_LI_UNI_HUB_SL_PID => {
                    if info.product_string.trim_end().ends_with("v1.8") {
                        if let Ok(hid) = NativeHidDevice::open_path(api, &info.path) {
                            out.push(Box::new(LianLiUniHubSlController::with_hid(
                                Box::new(hid),
                                loc,
                                "Lian Li Uni Hub - SL",
                            )));
                        }
                    }
                }
                LIAN_LI_UNI_HUB_AL_PID => {
                    if info.product_string.contains("v1.7") {
                        if let Ok(hid) = NativeHidDevice::open_path(api, &info.path) {
                            out.push(Box::new(LianLiUniHubAlController::with_hid(
                                Box::new(hid),
                                loc,
                                "Lian Li Uni Hub - AL",
                            )));
                        }
                    } else if info.product_string.contains("v1.0") {
                        let usb_list = rustedcolor_core::enumerate_usb_devices();
                        if let Some(uinfo) = usb_list.iter().find(|u| {
                            u.vendor_id == LIAN_LI_ENE_VID
                                && u.product_id == LIAN_LI_UNI_HUB_AL_PID
                        }) && let Ok(udev) = NativeUsbDevice::open_info(uinfo)
                        {
                            out.push(Box::new(LianLiUniHubAl10Controller::with_usb(
                                Box::new(udev),
                                &format!("USB: {:04X}:{:04X}", uinfo.vendor_id, uinfo.product_id),
                            )));
                        }
                    }
                }
                LIAN_LI_UNI_HUB_SLV2_PID
                | LIAN_LI_UNI_HUB_ALV2_PID
                | LIAN_LI_UNI_HUB_SLV2_V05_PID => {
                    let name = match pid {
                        LIAN_LI_UNI_HUB_ALV2_PID => "Lian Li Uni Hub - AL V2",
                        LIAN_LI_UNI_HUB_SLV2_V05_PID => "Lian Li Uni Hub - SL V2 v0.5",
                        _ => "Lian Li Uni Hub - SL V2",
                    };
                    if let Ok(hid) = NativeHidDevice::open_path(api, &info.path) {
                        out.push(Box::new(LianLiUniHubSlV2Controller::with_hid(
                            Box::new(hid),
                            SlV2Kind::SlV2,
                            loc,
                            name,
                        )));
                    }
                }
                LIAN_LI_UNI_HUB_SLINF_PID => {
                    if let Ok(hid) = NativeHidDevice::open_path(api, &info.path) {
                        out.push(Box::new(LianLiUniHubSlV2Controller::with_hid(
                            Box::new(hid),
                            SlV2Kind::SlInfinity,
                            loc,
                            "Lian Li Uni Hub - SL Infinity",
                        )));
                    }
                }
                LIAN_LI_STRIMER_L_CONNECT_PID => {
                    if let Ok(hid) = NativeHidDevice::open_path(api, &info.path) {
                        out.push(Box::new(LianLiStrimerLConnectController::with_hid(
                            Box::new(hid),
                            loc,
                            "Lian Li Strimer L Connect",
                        )));
                    }
                }
                _ => {}
            }
        } else if vid == LIAN_LI_NUVOTON_VID
            && info.interface_number == 2
            && (pid == LIAN_LI_GAII_TRINITY_PID || pid == LIAN_LI_GAII_TRINITY_PERF_PID)
        {
            let name = if pid == LIAN_LI_GAII_TRINITY_PERF_PID {
                "Lian Li GA II Trinity Performance"
            } else {
                "Lian Li GA II Trinity"
            };
            if let Ok(hid) = NativeHidDevice::open_path(api, &info.path) {
                out.push(Box::new(LianLiGAIITrinityController::with_hid(
                    Box::new(hid),
                    loc,
                    name,
                )));
            }
        }
    }
    out
}
