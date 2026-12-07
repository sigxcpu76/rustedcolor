use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, HardwareHidMatch};

const AMD_WRAITH_PRISM_VID: u16 = 0x2516;
const AMD_WRAITH_PRISM_PID: u16 = 0x0051;

const RING_LEDS: [u8; 15] = [
    0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x10, 0x0F, 0x0E, 0x0D, 0x0C, 0x0B, 0x0A, 0x09,
];

const MODE_DIRECT: i32 = 0xFF;
const MODE_BREATHING: i32 = 0x01;
const MODE_CYCLE: i32 = 0x02;
const MODE_RAINBOW: i32 = 0x07;
const MODE_BOUNCE: i32 = 0x08;
const MODE_CHASE: i32 = 0x09;
const MODE_SWIRL: i32 = 0x0A;

const SPEED_SLOWEST: u32 = 0xFF;
const SPEED_NORMAL: u32 = 0x77;
const SPEED_FASTEST: u32 = 0x25;

pub struct AmdWraithPrismController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AmdWraithPrismController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "AMD Wraith Prism".to_string(),
            "Cooler Master".to_string(),
            DeviceType::Cooler,
        );
        state.description = "AMD Wraith Prism Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        let version = Self::read_firmware(&*dev);
        state.version = version;

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: MODE_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                brightness_min: 0,
                brightness_max: 0x99,
                brightness: 0x99,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".to_string(),
                value: MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                brightness_min: 0,
                brightness_max: 0x99,
                brightness: 0x99,
                direction: ModeDirection::Left,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Bounce".to_string(),
                value: MODE_BOUNCE,
                flags: ModeFlags::HAS_SPEED,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Chase".to_string(),
                value: MODE_CHASE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Swirl".to_string(),
                value: MODE_SWIRL,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_RANDOM_COLOR
                    | ModeFlags::HAS_BRIGHTNESS,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
        ];

        // Zones: Logo (1), Fan (1), Ring (15)
        state.zones = vec![
            Zone {
                name: "Logo".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 0,
                ..Default::default()
            },
            Zone {
                name: "Fan".to_string(),
                zone_type: ZoneType::Single,
                leds_min: 1,
                leds_max: 1,
                leds_count: 1,
                start_idx: 1,
                ..Default::default()
            },
            Zone {
                name: "Ring".to_string(),
                zone_type: ZoneType::Linear,
                leds_min: 15,
                leds_max: 15,
                leds_count: 15,
                start_idx: 2,
                ..Default::default()
            },
        ];
        state.leds.push(Led {
            name: "Logo LED".to_string(),
            value: 0x00,
        });
        state.leds.push(Led {
            name: "Fan LED".to_string(),
            value: 0x01,
        });
        for (i, &val) in RING_LEDS.iter().enumerate() {
            state.leds.push(Led {
                name: format!("Ring LED {}", i + 1),
                value: val as u32,
            });
        }
        state.setup_colors();

        let ctrl = Self { dev, state };
        ctrl.send_enable(true);
        ctrl.send_ring_effect_channel();
        ctrl
    }

    fn read_firmware(dev: &dyn HidTransport) -> String {
        let mut buf = [0u8; 65];
        buf[1] = 0x12;
        buf[2] = 0x20;
        let _ = dev.write(&buf);
        let mut rbuf = [0u8; 64];
        if dev.read(&mut rbuf).unwrap_or(0) >= 24 {
            let units: Vec<u16> = (0..8)
                .map(|i| u16::from_le_bytes([rbuf[8 + i * 2], rbuf[8 + i * 2 + 1]]))
                .take_while(|&u| u != 0)
                .collect();
            String::from_utf16_lossy(&units)
        } else {
            String::new()
        }
    }

    fn send_enable(&self, direct: bool) {
        let mut buf = [0u8; 65];
        buf[1] = 0x41;
        buf[2] = if direct { 0x03 } else { 0x80 };
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn send_apply(&self) {
        let mut buf = [0u8; 65];
        buf[1] = 0x51;
        buf[2] = 0x28;
        buf[5] = 0xE0;
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn send_ring_effect_channel(&self) {
        let mut buf = [0u8; 65];
        buf[1] = 0x51;
        buf[2] = 0xA0;
        buf[3] = 0x01;
        buf[7] = 0x03;
        buf[10] = 0x05;
        buf[11] = 0x05;
        buf[12] = 0x05;
        buf[14..31].fill(0xFF);
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn send_direct_packet(&self, led_ids: &[u8], colors: &[RgbColor]) {
        let size = led_ids.len().min(colors.len()).min(15);
        let mut buf = [0u8; 65];
        buf[1] = 0xC0;
        buf[2] = 0x01;
        buf[3] = size as u8;
        for i in 0..size {
            let off = 5 + i * 4;
            buf[off] = led_ids[i];
            buf[off + 1] = colors[i].r();
            buf[off + 2] = colors[i].g();
            buf[off + 3] = colors[i].b();
        }
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn send_effect_update(
        &self,
        channel: u8,
        speed: u8,
        direction: bool,
        random_color: bool,
        mode: u8,
        brightness: u8,
        color: RgbColor,
    ) {
        let mut buf = [
            0x00, 0x51, 0x2C, 0x01, 0x00, 0x05, 0xFF, 0x00, 0x01, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        ];
        buf[5] = channel;
        buf[6] = speed;
        buf[7] = if channel == 0x06 && !direction { 0x60 } else { 0x00 };
        buf[8] = mode;
        buf[9] = if random_color { 0x80 } else { 0x20 };
        buf[10] = 0xFF;
        buf[11] = brightness;
        buf[12] = color.r();
        buf[13] = color.g();
        buf[14] = color.b();
        let _ = self.dev.write(&buf);
        let mut rbuf = [0u8; 64];
        let _ = self.dev.read(&mut rbuf);
    }

    fn push_all_direct(&self) {
        let logo_ring_ids: Vec<u8> = std::iter::once(0x00u8)
            .chain(RING_LEDS.iter().copied())
            .take(15)
            .collect();
        let mut logo_ring_colors = Vec::with_capacity(15);
        logo_ring_colors.push(self.state.colors[0]);
        logo_ring_colors.extend_from_slice(&self.state.colors[2..16]);

        self.send_direct_packet(&logo_ring_ids, &logo_ring_colors);
        let tail_ids = [0x01u8, RING_LEDS[14]];
        let tail_colors = [self.state.colors[1], self.state.colors[16]];
        self.send_direct_packet(&tail_ids, &tail_colors);
    }
}

impl RgbController for AmdWraithPrismController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.push_all_direct();
        Ok(())
    }

    fn device_update_zone_leds(&mut self, _zone_idx: usize) -> Result<()> {
        self.push_all_direct();
        Ok(())
    }

    fn device_update_single_led(&mut self, _led_idx: usize) -> Result<()> {
        self.push_all_direct();
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == MODE_DIRECT {
            self.send_enable(true);
            return Ok(());
        }
        self.send_enable(false);
        self.send_ring_effect_channel();
        let random = mode.color_mode == ModeColorMode::Random;
        let color = mode.colors.first().copied().unwrap_or_default();
        let dir = mode.direction == ModeDirection::Left;
        self.send_effect_update(
            0x06,
            mode.speed as u8,
            dir,
            random,
            mode.value as u8,
            mode.brightness as u8,
            color,
        );
        self.send_apply();
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "AMD Wraith Prism",
        HardwareHidMatch::new(
            Some(AMD_WRAITH_PRISM_VID),
            Some(AMD_WRAITH_PRISM_PID),
            Some(1),
            Some(0xFF00),
            None,
        ),
        |dev, info| Some(Box::new(AmdWraithPrismController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn wraith_prism_layout_and_direct_packets() {
        let mock = MockHidTransport::new();
        let mut fw = vec![0u8; 64];
        for (i, &b) in b"1.0.2".iter().enumerate() {
            fw[8 + i * 2] = b;
        }
        mock.push_read_response(fw);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: AMD_WRAITH_PRISM_VID,
            product_id: AMD_WRAITH_PRISM_PID,
            serial_number: String::new(),
            manufacturer: "Cooler Master".to_string(),
            product_string: "Wraith Prism".to_string(),
            interface_number: 1,
            usage_page: 0xFF00,
            usage: 1,
        };

        let mut ctrl = AmdWraithPrismController::open(Box::new(mock.clone()), &info);
        assert_eq!(ctrl.state().version, "1.0.2");
        assert_eq!(ctrl.state().zones.len(), 3);
        assert_eq!(ctrl.state().leds.len(), 17);
        assert_eq!(ctrl.state().modes.len(), 7);

        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x44, 0x55, 0x66);
        ctrl.device_update_leds().unwrap();

        let writes = mock.writes();
        assert_eq!(writes.len(), 2);
        assert_eq!(writes[0][1..4], [0xC0, 0x01, 15]);
        assert_eq!(&writes[0][5..9], &[0x00, 0x11, 0x22, 0x33]);
        assert_eq!(writes[1][1..4], [0xC0, 0x01, 2]);
        assert_eq!(&writes[1][5..9], &[0x01, 0x44, 0x55, 0x66]);
    }
}
