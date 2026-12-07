use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const HP_OMEN_30L_VID: u16 = 0x103C;
const HP_OMEN_30L_PID: u16 = 0x84FD;

const MODE_STATIC: i32 = 0x01;
const MODE_DIRECT: i32 = 0x04;
const MODE_OFF: i32 = 0x05;
const MODE_BREATHING: i32 = 0x06;
const MODE_COLOR_CYCLE: i32 = 0x07;
const MODE_BLINKING: i32 = 0x08;

const ZONE_IDS: [(&str, u32); 7] = [
    ("Logo", 0x01),
    ("Interior", 0x02),
    ("Front", 0x03),
    ("CPU Cooler", 0x04),
    ("Bottom Fan", 0x05),
    ("Middle Fan", 0x06),
    ("Top Fan", 0x07),
];

pub struct HpOmen30lController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HpOmen30lController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "HP Omen 30L".to_string(),
            "HP".to_string(),
            DeviceType::Case,
        );
        state.description = "HP Omen 30L Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                ..Default::default()
            },
            Mode {
                name: "Static".to_string(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::PerLed,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                ..Default::default()
            },
            Mode {
                name: "Off".to_string(),
                value: MODE_OFF,
                flags: ModeFlags::AUTOMATIC_SAVE,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x01,
                speed_max: 0x04,
                speed: 0x02,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                colors_min: 1,
                colors_max: 4,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Color Cycle".to_string(),
                value: MODE_COLOR_CYCLE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x01,
                speed_max: 0x04,
                speed: 0x02,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                colors_min: 1,
                colors_max: 4,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Blinking".to_string(),
                value: MODE_BLINKING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::AUTOMATIC_SAVE,
                speed_min: 0x01,
                speed_max: 0x04,
                speed: 0x02,
                brightness_min: 0,
                brightness_max: 0x64,
                brightness: 0x64,
                colors_min: 1,
                colors_max: 4,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
        ];

        for (i, &(zname, val)) in ZONE_IDS.iter().enumerate() {
            state.zones.push(Zone {
                name: zname.to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: i,
                ..Default::default()
            });
            state.leds.push(Led {
                name: format!("{zname} LED"),
                value: val,
            });
        }
        state.setup_colors();

        Self { dev, state }
    }

    fn set_zone_packet(&self, zone_id: u8, mode_val: i32, speed: u8, brightness: u8, _theme: u8, colors: &[RgbColor]) {
        let mut buf = [0u8; 58];
        buf[0x02] = 0x12;
        buf[0x36] = zone_id;
        buf[0x37] = 0x01; // HP_OMEN_30L_POWER_ON
        buf[0x03] = mode_val as u8;

        if mode_val == MODE_OFF {
            let _ = self.dev.write(&buf);
            return;
        }

        buf[0x30] = brightness;
        let index = (zone_id as usize).saturating_sub(1);

        if mode_val == MODE_DIRECT {
            buf[0x31] = MODE_DIRECT as u8;
            buf[0x04] = 0x01;
            buf[0x05] = 0x01;
            let c = colors.first().copied().unwrap_or_default();
            let off = 0x08 + index * 4;
            if off + 3 < buf.len() {
                buf[off] = 0x64;
                buf[off + 1] = c.r();
                buf[off + 2] = c.g();
                buf[off + 3] = c.b();
            }
            let _ = self.dev.write(&buf);
        } else if mode_val == MODE_STATIC {
            buf[0x31] = 0x02;
            buf[0x04] = 0x01;
            buf[0x05] = 0x01;
            let c = colors.first().copied().unwrap_or_default();
            let off = 0x08 + index * 3;
            if off + 2 < buf.len() {
                buf[off] = c.r();
                buf[off + 1] = c.g();
                buf[off + 2] = c.b();
            }
            let _ = self.dev.write(&buf);
        } else {
            buf[0x31] = 0x0A;
            buf[0x39] = speed;
            buf[0x38] = 0x00; // HP_OMEN_30L_THEME_CUSTOM
            let count = colors.len().min(6);
            buf[0x04] = count as u8;
            let off = 0x08 + index * 3;
            for (i, c) in colors.iter().take(6).enumerate() {
                buf[0x05] = (i + 1) as u8;
                if off + 2 < buf.len() {
                    buf[off] = c.r();
                    buf[off + 1] = c.g();
                    buf[off + 2] = c.b();
                }
                let _ = self.dev.write(&buf);
            }
        }
    }

    fn apply(&self) {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else {
            return;
        };
        let theme = if mode.color_mode == ModeColorMode::Random { 0x05 } else { 0x00 };
        for (i, &c) in self.state.colors.iter().enumerate() {
            let zone_id = ZONE_IDS[i].1 as u8;
            let cols = if mode.color_mode == ModeColorMode::PerLed {
                vec![c]
            } else {
                mode.colors.clone()
            };
            self.set_zone_packet(zone_id, mode.value, mode.speed as u8, mode.brightness as u8, theme, &cols);
        }
    }
}

impl RgbController for HpOmen30lController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }
    fn device_update_leds(&mut self) -> Result<()> { self.apply(); Ok(()) }
    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode) else { return Ok(()); };
        let Some(&(_, zid)) = ZONE_IDS.get(zone_idx) else { return Ok(()); };
        let theme = if mode.color_mode == ModeColorMode::Random { 0x05 } else { 0x00 };
        let cols: Vec<RgbColor> = if mode.color_mode == ModeColorMode::PerLed {
            vec![self.state.colors[zone_idx]]
        } else {
            mode.colors.clone()
        };
        self.set_zone_packet(zid as u8, mode.value, mode.speed as u8, mode.brightness as u8, theme, &cols);
        Ok(())
    }
    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> { self.device_update_zone_leds(led_idx) }
    fn device_update_mode(&mut self) -> Result<()> { self.apply(); Ok(()) }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "HP Omen 30L",
        HardwareHidMatch::new(
            Some(HP_OMEN_30L_VID),
            Some(HP_OMEN_30L_PID),
            None,
            None,
            None,
        ),
        |dev, info| Some(Box::new(HpOmen30lController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn hp_omen_30l_zones_and_direct_packet() {
        let mock = MockHidTransport::new();
        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: HP_OMEN_30L_VID,
            product_id: HP_OMEN_30L_PID,
            serial_number: String::new(),
            manufacturer: "HP".to_string(),
            product_string: "Omen 30L".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };
        let mut ctrl = HpOmen30lController::open(Box::new(mock.clone()), &info);
        assert_eq!(ctrl.state().zones.len(), 7);
        assert_eq!(ctrl.state().modes.len(), 6);
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.device_update_zone_leds(0).unwrap();

        let w = mock.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].len(), 58);
        assert_eq!(&w[0][0x08..0x0C], &[0x64, 0x11, 0x22, 0x33]);
        assert_eq!(w[0][0x31], MODE_DIRECT as u8);
        assert_eq!(w[0][0x36], 0x01);
        assert_eq!(w[0][0x37], 0x01);

        // Regression: zone 3 uses offset 0x08 + (zone_id - 1) * 4 in Direct, * 3 in Static/Effect, per-color packets
        mock.clear();
        ctrl.state_mut().colors[2] = RgbColor::from_rgb(0x44, 0x55, 0x66);
        ctrl.device_update_zone_leds(2).unwrap();
        assert_eq!(&mock.writes()[0][0x10..0x14], &[0x64, 0x44, 0x55, 0x66]);

        mock.clear();
        ctrl.state_mut().active_mode = 3; // Breathing
        ctrl.state_mut().modes[3].colors = vec![
            RgbColor::from_rgb(1, 2, 3),
            RgbColor::from_rgb(4, 5, 6),
        ];
        ctrl.device_update_zone_leds(2).unwrap();
        let bw = mock.writes();
        assert_eq!(bw.len(), 2);
        assert_eq!(bw[0][0x31], 0x0A);
        assert_eq!(bw[0][0x39], 0x02);
        assert_eq!(bw[0][0x04], 2);
        assert_eq!(bw[0][0x05], 1);
        assert_eq!(&bw[0][0x0E..0x11], &[1, 2, 3]);
        assert_eq!(bw[1][0x05], 2);
        assert_eq!(&bw[1][0x0E..0x11], &[4, 5, 6]);
    }
}
