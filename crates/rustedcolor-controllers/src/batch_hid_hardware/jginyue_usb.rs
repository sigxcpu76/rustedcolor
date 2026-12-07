use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, sleep_ms, zone_colors, zone_for_led, HardwareHidMatch};

const JGINYUE_VID: u16 = 0x0416;
const JGINYUE_PID: u16 = 0xA125;

const CMD_GENERAL: u8 = 0x01;
const CMD_GET_FW: u8 = 0xA0;
const CMD_GET_FW_REPLY: u8 = 0x5A;
const CMD_PER_LED: u8 = 0x04;
const CMD_LED_STRIPE_SET: u8 = 0x05;
const CMD_MODE_SET: u8 = 0x06;

const MODE_OFF: i32 = 0x00;
const MODE_STATIC: i32 = 0x01;
const MODE_BREATHING: i32 = 0x02;
const MODE_STROBE: i32 = 0x03;
const MODE_CYCLING: i32 = 0x04;
const MODE_RANDOM: i32 = 0x05;
const MODE_WAVE: i32 = 0x06;
const MODE_DIRECT: i32 = 0xFE;

const MAX_ZONES: usize = 2;
const ADDRESSABLE_MAX_LEDS: u32 = 100;

#[derive(Clone, Copy)]
struct ZoneCfg {
    mode: u8,
    led_count: u8,
    rg_swap: u8,
    direction: u8,
    direct_ctl: u8,
}

pub struct JginyueInternalUsbController {
    dev: Box<dyn HidTransport>,
    zone_cfg: [ZoneCfg; MAX_ZONES],
    state: ControllerState,
}

impl JginyueInternalUsbController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let version = Self::query_fw(&*dev);
        let board = Self::read_mainboard();
        let name = if board.is_empty() {
            "JGINYUE".to_string()
        } else {
            format!("JGINYUE {board}")
        };

        let mut state = new_state(name, "JGINYUE".to_string(), DeviceType::Motherboard);
        state.description = "JGINYUE USB ARGB Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.version = version;

        state.modes = vec![
            Mode {
                name: "Off".to_string(),
                value: MODE_OFF,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0,
                speed_max: 255,
                speed: 127,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Strobe".to_string(),
                value: MODE_STROBE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0,
                speed_max: 255,
                speed: 127,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Cycling".to_string(),
                value: MODE_CYCLING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0,
                speed_max: 255,
                speed: 127,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Random".to_string(),
                value: MODE_RANDOM,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0,
                speed_max: 255,
                speed: 127,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Wave".to_string(),
                value: MODE_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_DIRECTION_LR,
                brightness_min: 0,
                brightness_max: 255,
                brightness: 255,
                speed_min: 0,
                speed_max: 255,
                speed: 127,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        for z in 0..MAX_ZONES {
            state.zones.push(Zone {
                name: format!("Addressable RGB Header {}", z + 1),
                zone_type: ZoneType::Linear,
                leds_min: 0,
                leds_max: ADDRESSABLE_MAX_LEDS,
                leds_count: 0,
                start_idx: 0,
                ..Default::default()
            });
        }
        state.setup_colors();

        let zone_cfg = [
            ZoneCfg {
                mode: MODE_STATIC as u8,
                led_count: 0,
                rg_swap: 1,
                direction: 0,
                direct_ctl: 0,
            },
            ZoneCfg {
                mode: MODE_STATIC as u8,
                led_count: 0,
                rg_swap: 1,
                direction: 0,
                direct_ctl: 0,
            },
        ];

        Self {
            dev,
            zone_cfg,
            state,
        }
    }

    fn read_mainboard() -> String {
        #[cfg(target_os = "linux")]
        {
            if let Ok(s) = std::fs::read_to_string("/sys/class/dmi/id/board_name") {
                return s.trim().to_string();
            }
        }
        String::new()
    }

    fn query_fw(dev: &dyn HidTransport) -> String {
        let mut buf = [0u8; 16];
        buf[0] = CMD_GENERAL;
        buf[1] = CMD_GET_FW;
        let _ = dev.write(&buf);
        let mut resp = [0u8; 16];
        if dev.read(&mut resp).unwrap_or(0) >= 4
            && resp[0] == CMD_GENERAL
            && resp[1] == CMD_GET_FW_REPLY
        {
            format!("{}.{}", resp[2], resp[3])
        } else {
            String::new()
        }
    }

    fn rebuild_leds(&mut self) {
        self.state.leds.clear();
        for z in 0..MAX_ZONES {
            let start = self.state.leds.len();
            let count = self.state.zones[z].leds_count;
            let zname = self.state.zones[z].name.clone();
            self.state.zones[z].start_idx = start;
            for i in 0..count {
                self.state.leds.push(Led {
                    name: format!("{zname} LED {}", i + 1),
                    value: (z + 1) as u32,
                });
            }
        }
        self.state.setup_colors();
    }

    fn send_stripe_cfg(&self, zone_idx: usize) {
        let cfg = self.zone_cfg[zone_idx];
        let mut buf = [0u8; 16];
        buf[0] = CMD_LED_STRIPE_SET;
        buf[1] = (zone_idx + 1) as u8;
        buf[2] = cfg.led_count;
        buf[3] = cfg.rg_swap;
        buf[4] = cfg.direction;
        buf[5] = cfg.direct_ctl;
        let _ = self.dev.write(&buf);
    }

    fn send_direct_zone(&mut self, zone_idx: usize) {
        if zone_idx >= MAX_ZONES {
            return;
        }
        if self.zone_cfg[zone_idx].mode != MODE_DIRECT as u8 {
            self.zone_cfg[zone_idx].mode = MODE_DIRECT as u8;
            self.zone_cfg[zone_idx].direct_ctl = 0x01;
            self.send_stripe_cfg(zone_idx);
        }
        let mut usb_buf = [0u8; 302];
        usb_buf[0] = CMD_PER_LED;
        usb_buf[1] = (zone_idx + 1) as u8;
        for (i, c) in zone_colors(&self.state, zone_idx)
            .iter()
            .take(ADDRESSABLE_MAX_LEDS as usize)
            .enumerate()
        {
            usb_buf[i * 3 + 2] = c.r();
            usb_buf[i * 3 + 3] = c.g();
            usb_buf[i * 3 + 4] = c.b();
        }
        let _ = self.dev.send_feature_report(&usb_buf);
    }

    fn send_mode_zone(&mut self, zone_idx: usize) {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return;
        };
        if mode.value == MODE_DIRECT {
            self.send_direct_zone(zone_idx);
            return;
        }
        self.zone_cfg[zone_idx].mode = mode.value as u8;
        self.zone_cfg[zone_idx].direction = u8::from(mode.direction == ModeDirection::Left);
        self.zone_cfg[zone_idx].direct_ctl = 0x00;
        self.send_stripe_cfg(zone_idx);
        sleep_ms(20);

        let c = mode.colors.first().copied().unwrap_or_default();
        let mut buf = [0u8; 16];
        buf[0] = CMD_MODE_SET;
        buf[1] = (zone_idx + 1) as u8;
        buf[2] = mode.value as u8;
        buf[3] = c.r();
        buf[4] = c.g();
        buf[5] = c.b();
        buf[6] = mode.brightness as u8;
        buf[7] = mode.speed as u8;
        let _ = self.dev.write(&buf);
    }
}

impl RgbController for JginyueInternalUsbController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..MAX_ZONES {
            self.send_direct_zone(z);
        }
        Ok(())
    }
    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        self.send_direct_zone(zone_idx);
        Ok(())
    }
    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(z) = zone_for_led(&self.state, led_idx) {
            self.send_direct_zone(z);
        }
        Ok(())
    }
    fn device_update_mode(&mut self) -> Result<()> {
        for z in 0..MAX_ZONES {
            self.send_mode_zone(z);
        }
        Ok(())
    }
    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if let Some(z) = self.state.zones.get_mut(zone_idx)
            && new_size <= ADDRESSABLE_MAX_LEDS
        {
            z.leds_count = new_size;
            self.zone_cfg[zone_idx].led_count = new_size as u8;
            let cfg = self.zone_cfg[zone_idx];
            let mut buf = [0u8; 65];
            buf[0] = CMD_LED_STRIPE_SET;
            buf[1] = (zone_idx + 1) as u8;
            buf[2] = cfg.led_count;
            buf[3] = cfg.rg_swap;
            buf[4] = cfg.direction;
            buf[5] = cfg.direct_ctl;
            let _ = self.dev.write(&buf);
            self.rebuild_leds();
            return Ok(());
        }
        anyhow::bail!("invalid zone {zone_idx} or size {new_size}")
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "JGINYUE Internal USB Controller",
        HardwareHidMatch::new(Some(JGINYUE_VID), Some(JGINYUE_PID), None, None, None),
        |dev, info| Some(Box::new(JginyueInternalUsbController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn jginyue_fw_resize_and_direct_302_report() {
        let mock = MockHidTransport::new();
        let mut fw = vec![0u8; 16];
        fw[0..4].copy_from_slice(&[CMD_GENERAL, CMD_GET_FW_REPLY, 1, 5]);
        mock.push_read_response(fw);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: JGINYUE_VID,
            product_id: JGINYUE_PID,
            serial_number: String::new(),
            manufacturer: "JGINYUE".to_string(),
            product_string: "ARGB".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };
        let mut ctrl = JginyueInternalUsbController::open(Box::new(mock.clone()), &info);
        assert_eq!(ctrl.state().version, "1.5");
        assert_eq!(ctrl.state().zones.len(), 2);

        ctrl.resize_zone(0, 3).unwrap();
        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_zone_leds(0).unwrap();

        let reps = mock.feature_reports_sent();
        assert_eq!(reps.len(), 1);
        assert_eq!(reps[0].len(), 302);
        assert_eq!(&reps[0][0..5], &[CMD_PER_LED, 1, 0x11, 0x22, 0x33]);
    }
}
