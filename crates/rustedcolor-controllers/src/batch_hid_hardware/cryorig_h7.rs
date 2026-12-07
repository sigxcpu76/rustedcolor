use anyhow::Result;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode, ModeColorMode,
    ModeDirection, ModeFlags, ResourceManager, RgbColor, RgbController, Zone, ZoneType,
};

use super::common::{new_state, register_hid_entry, zone_colors, zone_for_led, HardwareHidMatch};

const CRYORIG_VID: u16 = 0x1E71;
const CRYORIG_H7_QUAD_LUMI_PID: u16 = 0x1712;

const MODE_FIXED: i32 = 0x00;
const MODE_FADING: i32 = 0x01;
const MODE_SPECTRUM_CYCLE: i32 = 0x02;
const MODE_MARQUEE: i32 = 0x03;
const MODE_COVERING_MARQUEE: i32 = 0x04;
const MODE_ALTERNATING: i32 = 0x05;
const MODE_PULSE: i32 = 0x06;
const MODE_BREATHING: i32 = 0x07;

const SPEED_SLOWEST: u32 = 0x00;
const SPEED_NORMAL: u32 = 0x02;
const SPEED_FASTEST: u32 = 0x04;

pub struct CryorigH7QuadLumiController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl CryorigH7QuadLumiController {
    pub fn open(dev: Box<dyn HidTransport>, info: &HidDeviceInfo) -> Self {
        let mut state = new_state(
            "CRYORIG H7 Quad Lumi".to_string(),
            "NZXT".to_string(),
            DeviceType::Cooler,
        );
        state.description = "CRYORIG H7 Quad Lumi Device".to_string();
        state.location = format!("HID: {}", info.path_str);
        state.serial = info.serial_number.clone();

        state.version = Self::read_firmware(&*dev);

        state.modes = vec![
            Mode {
                name: "Direct".to_string(),
                value: MODE_FIXED,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Fading".to_string(),
                value: MODE_FADING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".to_string(),
                value: MODE_SPECTRUM_CYCLE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Marquee".to_string(),
                value: MODE_MARQUEE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Covering Marquee".to_string(),
                value: MODE_COVERING_MARQUEE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Alternating".to_string(),
                value: MODE_ALTERNATING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                direction: ModeDirection::Right,
                colors_min: 2,
                colors_max: 2,
                colors: vec![RgbColor::default(); 2],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Pulse".to_string(),
                value: MODE_PULSE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
            Mode {
                name: "Breathing".to_string(),
                value: MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: SPEED_SLOWEST,
                speed_max: SPEED_FASTEST,
                speed: SPEED_NORMAL,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::default()],
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            },
        ];

        for (z_idx, zname) in ["Logo", "Underglow"].iter().enumerate() {
            let start_idx = state.leds.len();
            state.zones.push(Zone {
                name: (*zname).to_string(),
                zone_type: ZoneType::Linear,
                leds_min: 5,
                leds_max: 5,
                leds_count: 5,
                start_idx,
                ..Default::default()
            });
            for i in 0..5 {
                state.leds.push(Led {
                    name: format!("{zname} LED {}", i + 1),
                    value: z_idx as u32,
                });
            }
        }
        state.setup_colors();

        Self { dev, state }
    }

    fn read_firmware(dev: &dyn HidTransport) -> String {
        let mut req = [0u8; 65];
        req[0] = 0x02;
        req[1] = 0x5C;
        let _ = dev.write(&req);
        let mut resp = [0u8; 17];
        if dev.read_timeout(&mut resp, 100).unwrap_or(0) >= 15 {
            format!("{}.{}", resp[0x0D], resp[0x0E])
        } else {
            String::new()
        }
    }

    fn send_packet(
        &self,
        channel: usize,
        mode: u8,
        direction: bool,
        color_idx: u8,
        speed: u8,
        color_data: &[u8],
    ) {
        let mut usb_buf = [0u8; 65];
        usb_buf[0] = 0x02;
        usb_buf[1] = 0x4C;
        usb_buf[2] = ((channel as u8) + 1) | if direction { 1 << 4 } else { 0 };
        usb_buf[3] = mode;
        usb_buf[4] = (color_idx << 5) | speed;
        let off = 5 + channel * 15;
        let n = color_data.len().min(65 - off);
        usb_buf[off..off + n].copy_from_slice(&color_data[..n]);
        let _ = self.dev.write(&usb_buf);
    }

    fn send_channel_leds(&self, zone_idx: usize) {
        let cols = zone_colors(&self.state, zone_idx);
        let mut color_data = Vec::with_capacity(cols.len() * 3);
        for c in cols {
            color_data.push(c.g());
            color_data.push(c.r());
            color_data.push(c.b());
        }
        self.send_packet(zone_idx, MODE_FIXED as u8, false, 0, 0, &color_data);
    }

    fn send_channel_effect(&self, zone_idx: usize, mode: &Mode) {
        let dir = mode.direction == ModeDirection::Left;
        match mode.color_mode {
            ModeColorMode::None => {
                self.send_packet(zone_idx, mode.value as u8, dir, 0, mode.speed as u8, &[]);
            }
            ModeColorMode::ModeSpecific => {
                for (cidx, c) in mode.colors.iter().take(8).enumerate() {
                    let mut color_data = Vec::with_capacity(15);
                    for _ in 0..5 {
                        color_data.push(c.g());
                        color_data.push(c.r());
                        color_data.push(c.b());
                    }
                    self.send_packet(
                        zone_idx,
                        mode.value as u8,
                        dir,
                        cidx as u8,
                        mode.speed as u8,
                        &color_data,
                    );
                }
            }
            ModeColorMode::PerLed | ModeColorMode::Random => {
                let cols = zone_colors(&self.state, zone_idx);
                let mut color_data = Vec::with_capacity(cols.len() * 3);
                for c in cols {
                    color_data.push(c.g());
                    color_data.push(c.r());
                    color_data.push(c.b());
                }
                self.send_packet(
                    zone_idx,
                    mode.value as u8,
                    dir,
                    0,
                    mode.speed as u8,
                    &color_data,
                );
            }
        }
    }
}

impl RgbController for CryorigH7QuadLumiController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for z in 0..self.state.zones.len() {
            self.send_channel_leds(z);
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        self.send_channel_leds(zone_idx);
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(z) = zone_for_led(&self.state, led_idx) {
            self.send_channel_leds(z);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        for z in 0..self.state.zones.len() {
            self.send_channel_effect(z, &mode);
        }
        Ok(())
    }
}

pub fn register(rm: &ResourceManager) {
    register_hid_entry(
        rm,
        "CRYORIG H7 Quad Lumi",
        HardwareHidMatch::new(
            Some(CRYORIG_VID),
            Some(CRYORIG_H7_QUAD_LUMI_PID),
            None,
            None,
            None,
        ),
        |dev, info| Some(Box::new(CryorigH7QuadLumiController::open(dev, info))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    #[test]
    fn cryorig_h7_zones_and_grb_offsets() {
        let mock = MockHidTransport::new();
        let mut fw = vec![0u8; 17];
        fw[0x0D] = 2;
        fw[0x0E] = 5;
        mock.push_read_response(fw);

        let info = HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".to_string(),
            vendor_id: CRYORIG_VID,
            product_id: CRYORIG_H7_QUAD_LUMI_PID,
            serial_number: String::new(),
            manufacturer: "NZXT".to_string(),
            product_string: "H7 Quad Lumi".to_string(),
            interface_number: 0,
            usage_page: 0xFF00,
            usage: 1,
        };
        let mut ctrl = CryorigH7QuadLumiController::open(Box::new(mock.clone()), &info);
        assert_eq!(ctrl.state().version, "2.5");
        assert_eq!(ctrl.state().zones.len(), 2);
        assert_eq!(ctrl.state().leds.len(), 10);

        mock.clear();
        ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        ctrl.state_mut().colors[5] = RgbColor::from_rgb(0x44, 0x55, 0x66);
        ctrl.device_update_leds().unwrap();

        let writes = mock.writes();
        assert_eq!(writes.len(), 2);
        // Zone 0 at offset 5 in GRB
        assert_eq!(&writes[0][0..8], &[0x02, 0x4C, 0x01, 0x00, 0x00, 0x22, 0x11, 0x33]);
        // Zone 1 at offset 5 + 15 = 20 in GRB
        assert_eq!(&writes[1][0..5], &[0x02, 0x4C, 0x02, 0x00, 0x00]);
        assert_eq!(&writes[1][20..23], &[0x55, 0x44, 0x66]);
    }
}
