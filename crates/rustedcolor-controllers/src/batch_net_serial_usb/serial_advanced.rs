use anyhow::{Result, bail};
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, MatrixMap, Mode, ModeColorMode,
    ModeDirection, ModeFlags, NativeSerialPort, RgbColor, RgbController, Segment, SerialPortInfo,
    SerialTransport, Zone, ZoneType,
};
use tracing::warn;

// ============================================================================
// 19. HYTENexusController (USB Serial 3402:0400 / 3402:0901)
// ============================================================================

pub const HYTE_VID: u16 = 0x3402;
pub const HYTE_THICC_Q60_PID: u16 = 0x0400;
pub const HYTE_NEXUS_PORTAL_NP50_PID: u16 = 0x0901;

const NA: u32 = u32::MAX;

#[rustfmt::skip]
const THICC_Q60_MATRIX_MAP: [u32; 9 * 5] = [
    33, 32, NA, 17, 0,
    34, 31, NA, 16, 1,
    35, 30, NA, 15, 2,
    36, 29, 18, 14, 3,
    37, 28, 19, 13, 4,
    38, 27, 20, 12, 5,
    39, 26, 21, 11, 6,
    40, 25, 22, 10, 7,
    41, 24, 23,  9, 8,
];

#[derive(Clone, Copy, Debug, Default)]
struct HyteChannelDevice {
    device_type: u8,
    led_count: u8,
}

#[derive(Clone, Debug, Default)]
struct HyteChannel {
    is_nexus_channel: bool,
    has_4_led_logo: bool,
    has_6_led_logo: bool,
    has_lcd_leds: bool,
    devices: Vec<HyteChannelDevice>,
}

pub struct HYTENexusController {
    pid: u16,
    num_channels: usize,
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl HYTENexusController {
    pub fn with_serial(pid: u16, name: &str, mut serial: Box<dyn SerialTransport>) -> Self {
        let mut channels = vec![HyteChannel::default(); 4];
        let num_channels = match pid {
            HYTE_NEXUS_PORTAL_NP50_PID => {
                channels[0].is_nexus_channel = true;
                channels[0].has_6_led_logo = true;
                channels[1].is_nexus_channel = true;
                channels[2].is_nexus_channel = true;
                3
            }
            HYTE_THICC_Q60_PID => {
                channels[0].is_nexus_channel = true;
                channels[1].is_nexus_channel = true;
                channels[2].has_lcd_leds = true;
                channels[3].has_4_led_logo = true;
                4
            }
            _ => 0,
        };

        // Read device info & firmware version
        let _ = serial.write(&[0xFF, 0xCC, 0x01, 0x00]);
        let mut dev_buf = [0u8; 14];
        let _ = serial.read(&mut dev_buf, 50);
        let _ = serial.flush_rx();

        let _ = serial.write(&[0xFF, 0xDD, 0x02, 0x00]);
        let mut fw_buf = [0u8; 7];
        let fw_n = serial.read(&mut fw_buf, 50).unwrap_or(0);
        let _ = serial.flush_rx();
        let firmware_version = if fw_n >= 7 {
            format!(
                "FW: {}.{}.{}, HW: {}",
                fw_buf[3], fw_buf[4], fw_buf[5], fw_buf[6]
            )
        } else {
            "FW: 0.0.0, HW: 0".into()
        };

        for (ch_idx, ch) in channels.iter_mut().take(num_channels).enumerate() {
            if ch.is_nexus_channel {
                let _ = serial.write(&[0xFF, 0xCC, 0x01, (ch_idx + 1) as u8]);
                let mut rx = [0u8; 240];
                let n = serial.read(&mut rx, 50).unwrap_or(0);
                let _ = serial.flush_rx();
                for dev_i in 0..19 {
                    let off = 12 * dev_i;
                    if off + 5 < n && rx[off + 2] > 0 {
                        ch.devices.push(HyteChannelDevice {
                            device_type: rx[off + 3],
                            led_count: rx[off + 5],
                        });
                    }
                }
            }
        }

        let mut zones = Vec::with_capacity(num_channels);
        let mut leds = Vec::new();
        for (ch_idx, ch) in channels.iter().take(num_channels).enumerate() {
            let mut ch_leds: u32 = ch.devices.iter().map(|d| d.led_count as u32).sum();
            let logo_leds = if ch.has_4_led_logo {
                4
            } else if ch.has_6_led_logo {
                6
            } else {
                0
            };
            ch_leds += logo_leds;
            if ch.has_lcd_leds {
                ch_leds += 42;
            }

            for l in 0..ch_leds {
                leds.push(Led {
                    name: format!("Channel {ch_idx} LED {l}"),
                    value: ch_idx as u32,
                });
            }

            let mut segments = Vec::new();
            let mut start_idx = 0u32;
            if logo_leds > 0 {
                segments.push(Segment {
                    name: "Logo".into(),
                    zone_type: ZoneType::Single,
                    start_idx,
                    leds_count: logo_leds,
                    flags: 0,
                });
                start_idx += logo_leds;
            }

            let mut zone_type = ZoneType::Linear;
            let mut matrix_map = None;
            if ch.has_lcd_leds {
                zone_type = ZoneType::Matrix;
                matrix_map = Some(MatrixMap {
                    height: 9,
                    width: 5,
                    map: THICC_Q60_MATRIX_MAP.to_vec(),
                });
                start_idx += 42;
            }

            for dev in &ch.devices {
                if dev.led_count > 0 {
                    segments.push(Segment {
                        name: Self::device_name(dev.device_type).into(),
                        zone_type: ZoneType::Linear,
                        start_idx,
                        leds_count: dev.led_count as u32,
                        flags: 0,
                    });
                    start_idx += dev.led_count as u32;
                }
            }

            zones.push(Zone {
                name: format!("Channel {ch_idx}"),
                zone_type,
                start_idx: 0,
                leds_count: ch_leds,
                leds_min: ch_leds,
                leds_max: ch_leds,
                matrix_map,
                segments,
                flags: 0,
            });
        }

        let location = serial.port_name().to_string();
        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "HYTE".into(),
            description: "HYTE Nexus Device".into(),
            version: firmware_version,
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            pid,
            num_channels,
            serial,
            state,
        }
    }

    pub fn device_name(device_type: u8) -> &'static str {
        match device_type {
            1 => "LS10",
            2 => "LS30",
            3 => "FP12",
            4 => "FP12 Duo",
            5 => "FP12 Trio",
            6 => "LN4060",
            7 => "LN70",
            _ => "",
        }
    }

    pub fn build_streaming_packet(pid: u16, channel: u8, colors: &[RgbColor]) -> Vec<u8> {
        let led_count = colors.len().min(247) as u16;
        let mut len = (led_count as usize) * 3 + 7;
        if pid == HYTE_THICC_Q60_PID && channel == 3 && len < 90 {
            len = 90;
        }
        if pid == HYTE_NEXUS_PORTAL_NP50_PID && channel == 2 && len < 750 {
            len = 750;
        }
        let mut buf = vec![0u8; len];
        buf[0] = 0xFF;
        buf[1] = 0xEE;
        buf[2] = 0x01;
        buf[3] = channel + 1;
        buf[4] = (led_count >> 8) as u8;
        buf[5] = (led_count & 0xFF) as u8;
        for (i, &c) in colors.iter().take(led_count as usize).enumerate() {
            let off = 7 + i * 3;
            buf[off] = c.g();
            buf[off + 1] = c.r();
            buf[off + 2] = c.b();
        }
        buf
    }
}

impl RgbController for HYTENexusController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for ch in 0..self.num_channels {
            self.device_update_zone_leds(ch)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if let Some(cols) = self.state.zone_colors(zone_idx) {
            let pkt = Self::build_streaming_packet(self.pid, zone_idx as u8, cols);
            self.serial.write(&pkt)?;
            let _ = self.serial.flush_rx();
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(led) = self.state.leds.get(led_idx) {
            let zone_idx = led.value as usize;
            return self.device_update_zone_leds(zone_idx);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_hyte_nexus(ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for p in ports {
        if p.vendor_id != Some(HYTE_VID) {
            continue;
        }
        let name = match p.product_id {
            Some(HYTE_THICC_Q60_PID) => "HYTE THICC Q60",
            Some(HYTE_NEXUS_PORTAL_NP50_PID) => "HYTE Nexus Portal NP50",
            _ => continue,
        };
        let pid = p.product_id.unwrap();
        match NativeSerialPort::open_baud(&p.port_path, 2_000_000) {
            Ok(sp) => out.push(Box::new(HYTENexusController::with_serial(
                pid,
                name,
                Box::new(sp),
            ))),
            Err(e) => warn!("HYTE Nexus failed to open {}: {e}", p.port_path),
        }
    }
    out
}

// ============================================================================
// 20. NZXTHuePlusController (USB Serial 04D8:00DF, 256000 baud)
// ============================================================================

pub const NZXT_HUE_PLUS_VID: u16 = 0x04D8;
pub const NZXT_HUE_PLUS_PID: u16 = 0x00DF;
pub const HUE_PLUS_BAUD: u32 = 256_000;
pub const HUE_PLUS_PACKET_SIZE: usize = 125;

pub const HUE_PLUS_MODE_FIXED: i32 = 0x00;
pub const HUE_PLUS_MODE_FADING: i32 = 0x01;
pub const HUE_PLUS_MODE_SPECTRUM: i32 = 0x02;
pub const HUE_PLUS_MODE_MARQUEE: i32 = 0x03;
pub const HUE_PLUS_MODE_COVER_MARQUEE: i32 = 0x04;
pub const HUE_PLUS_MODE_ALTERNATING: i32 = 0x05;
pub const HUE_PLUS_MODE_PULSING: i32 = 0x06;
pub const HUE_PLUS_MODE_BREATHING: i32 = 0x07;
pub const HUE_PLUS_MODE_ALERT: i32 = 0x08;
pub const HUE_PLUS_MODE_CANDLELIGHT: i32 = 0x09;
pub const HUE_PLUS_MODE_WINGS: i32 = 0x0C;
pub const HUE_PLUS_MODE_WAVE: i32 = 0x0D;
pub const HUE_PLUS_MODE_DIRECT: i32 = 0x0E;

pub struct NZXTHuePlusController {
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl NZXTHuePlusController {
    pub fn with_serial(mut serial: Box<dyn SerialTransport>) -> Self {
        let mut channel_leds = [0u32; 2];
        for (i, ch_id) in [1u8, 2u8].iter().enumerate() {
            let _ = serial.flush_rx();
            let _ = serial.write(&[0x8D, *ch_id]);
            let mut buf = [0u8; 5];
            if serial.read(&mut buf, 50).unwrap_or(0) == 5 {
                if buf[3] == 0x01 {
                    channel_leds[i] = (buf[4] as u32) * 8;
                } else {
                    channel_leds[i] = (buf[4] as u32) * 10;
                }
            }
            channel_leds[i] = channel_leds[i].min(40);
        }

        let mut zones = Vec::with_capacity(2);
        let mut leds = Vec::new();
        for (z_idx, &count) in channel_leds.iter().enumerate() {
            let zname = format!("NZXT Hue+ RGB Header {}", z_idx + 1);
            for l in 0..count {
                leds.push(Led {
                    name: format!("{zname}, LED {}", l + 1),
                    value: z_idx as u32,
                });
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: count,
                leds_min: 0,
                leds_max: 40,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: HUE_PLUS_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::REQUIRES_ENTIRE_DEVICE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Fading".into(),
                value: HUE_PLUS_MODE_FADING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 1,
                colors_max: 8,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Rainbow Wave".into(),
                value: HUE_PLUS_MODE_SPECTRUM,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                direction: ModeDirection::Right,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Marquee".into(),
                value: HUE_PLUS_MODE_MARQUEE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Cover Marquee".into(),
                value: HUE_PLUS_MODE_COVER_MARQUEE,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 8,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Alternating".into(),
                value: HUE_PLUS_MODE_ALTERNATING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_DIRECTION_LR
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                direction: ModeDirection::Right,
                colors_min: 1,
                colors_max: 2,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Pulsing".into(),
                value: HUE_PLUS_MODE_PULSING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 1,
                colors_max: 8,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: HUE_PLUS_MODE_BREATHING,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 1,
                colors_max: 8,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Alert".into(),
                value: HUE_PLUS_MODE_ALERT,
                flags: ModeFlags::empty(),
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Candlelight".into(),
                value: HUE_PLUS_MODE_CANDLELIGHT,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Wings".into(),
                value: HUE_PLUS_MODE_WINGS,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                colors_min: 1,
                colors_max: 1,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 1],
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: HUE_PLUS_MODE_WAVE,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR,
                speed_min: 0,
                speed_max: 4,
                speed: 2,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
        ];

        let location = format!("COM: {}", serial.port_name());
        let mut state = ControllerState {
            name: "NZXT Hue+".into(),
            vendor: "NZXT".into(),
            description: "NZXT Hue+ Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self { serial, state }
    }

    pub fn build_packet(
        channel: u8,
        mode: u8,
        direction_left: bool,
        color_idx: u8,
        speed: u8,
        grb_bytes: &[u8],
    ) -> [u8; HUE_PLUS_PACKET_SIZE] {
        let mut pkt = [0u8; HUE_PLUS_PACKET_SIZE];
        pkt[0] = 0x4B;
        pkt[1] = channel + 1;
        pkt[2] = mode;
        pkt[3] = if direction_left { 1 << 4 } else { 0 };
        pkt[4] = (color_idx << 5) | (speed & 0x1F);
        let copy_len = grb_bytes.len().min(120);
        pkt[5..5 + copy_len].copy_from_slice(&grb_bytes[..copy_len]);
        pkt
    }

    fn send_channel_direct(&mut self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        let count = colors.len().min(40);
        let mut grb = Vec::with_capacity(count * 3);
        for &c in &colors[..count] {
            grb.push(c.g());
            grb.push(c.r());
            grb.push(c.b());
        }
        let pkt = Self::build_packet(channel, HUE_PLUS_MODE_DIRECT as u8, false, 0, 0, &grb);
        self.serial.write(&pkt)?;
        Ok(())
    }

    fn send_channel_effect(
        &mut self,
        channel: u8,
        mode: u8,
        speed: u8,
        direction_left: bool,
        colors: &[RgbColor],
    ) -> Result<()> {
        if colors.is_empty() {
            let pkt = Self::build_packet(channel, mode, direction_left, 0, speed, &[]);
            self.serial.write(&pkt)?;
        } else if colors.len() <= 8 {
            for (c_idx, &c) in colors.iter().enumerate() {
                let mut grb = Vec::with_capacity(120);
                for _ in 0..40 {
                    grb.push(c.g());
                    grb.push(c.r());
                    grb.push(c.b());
                }
                let pkt = Self::build_packet(
                    channel,
                    mode,
                    direction_left,
                    c_idx as u8,
                    speed,
                    &grb,
                );
                self.serial.write(&pkt)?;
            }
        } else {
            let count = colors.len().min(40);
            let mut grb = Vec::with_capacity(count * 3);
            for &c in &colors[..count] {
                grb.push(c.g());
                grb.push(c.r());
                grb.push(c.b());
            }
            let pkt = Self::build_packet(channel, mode, direction_left, 0, speed, &grb);
            self.serial.write(&pkt)?;
        }
        Ok(())
    }
}

impl RgbController for NZXTHuePlusController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        for z_idx in 0..self.state.zones.len() {
            self.device_update_zone_leds(z_idx)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        if self.state.modes[self.state.active_mode].value == HUE_PLUS_MODE_DIRECT
            && let Some(cols) = self.state.zone_colors(zone_idx)
        {
            let cols = cols.to_vec();
            self.send_channel_direct(zone_idx as u8, &cols)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        if let Some(led) = self.state.leds.get(led_idx) {
            let z = led.value as usize;
            return self.device_update_zone_leds(z);
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        if mode_val == HUE_PLUS_MODE_DIRECT {
            return self.device_update_leds();
        }
        let speed = self.state.modes[self.state.active_mode].speed as u8;
        let dir_left =
            self.state.modes[self.state.active_mode].direction == ModeDirection::Left;
        let colors = self.state.modes[self.state.active_mode].colors.clone();
        for ch in 0..self.state.zones.len() {
            self.send_channel_effect(ch as u8, mode_val as u8, speed, dir_left, &colors)?;
        }
        Ok(())
    }
}

pub fn detect_nzxt_hue_plus(ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for p in ports {
        if p.vendor_id == Some(NZXT_HUE_PLUS_VID) && p.product_id == Some(NZXT_HUE_PLUS_PID) {
            match NativeSerialPort::open_baud(&p.port_path, HUE_PLUS_BAUD) {
                Ok(sp) => out.push(Box::new(NZXTHuePlusController::with_serial(Box::new(sp)))),
                Err(e) => warn!("NZXT Hue+ failed to open {}: {e}", p.port_path),
            }
        }
    }
    out
}

// ============================================================================
// 21. SkydimoSerialController (USB Serial 1A86:7523, 115200 baud)
// ============================================================================

pub const SKYDIMO_SERIAL_VID: u16 = 0x1A86;
pub const SKYDIMO_SERIAL_PID: u16 = 0x7523;
pub const SKYDIMO_SERIAL_BAUD: u32 = 115_200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkydimoLayoutKind {
    None,
    Strip1,
    Perimeter3,
    Perimeter4,
    Sides2,
}

struct SkydimoModelEntry {
    model: &'static str,
    layout: SkydimoLayoutKind,
    zone_leds: [u32; 4],
    total_leds: u32,
    max_leds: u32,
}

const SKYDIMO_MODEL_TABLE: &[SkydimoModelEntry] = &[
    SkydimoModelEntry { model: "SK0121", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [13, 25, 13, 0], total_leds: 51, max_leds: 0 },
    SkydimoModelEntry { model: "SK0124", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [14, 26, 14, 0], total_leds: 54, max_leds: 0 },
    SkydimoModelEntry { model: "SK0127", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [17, 31, 17, 0], total_leds: 65, max_leds: 0 },
    SkydimoModelEntry { model: "SK0132", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [20, 37, 20, 0], total_leds: 77, max_leds: 0 },
    SkydimoModelEntry { model: "SK0134", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [15, 41, 15, 0], total_leds: 71, max_leds: 0 },
    SkydimoModelEntry { model: "SK0149", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [19, 69, 19, 0], total_leds: 107, max_leds: 0 },
    SkydimoModelEntry { model: "SK0201", layout: SkydimoLayoutKind::Sides2, zone_leds: [20, 20, 0, 0], total_leds: 40, max_leds: 0 },
    SkydimoModelEntry { model: "SK0202", layout: SkydimoLayoutKind::Sides2, zone_leds: [30, 30, 0, 0], total_leds: 60, max_leds: 0 },
    SkydimoModelEntry { model: "SK0204", layout: SkydimoLayoutKind::Sides2, zone_leds: [25, 25, 0, 0], total_leds: 50, max_leds: 0 },
    SkydimoModelEntry { model: "SK0402", layout: SkydimoLayoutKind::Strip1, zone_leds: [72, 0, 0, 0], total_leds: 72, max_leds: 0 },
    SkydimoModelEntry { model: "SK0403", layout: SkydimoLayoutKind::Strip1, zone_leds: [96, 0, 0, 0], total_leds: 96, max_leds: 0 },
    SkydimoModelEntry { model: "SK0404", layout: SkydimoLayoutKind::Strip1, zone_leds: [144, 0, 0, 0], total_leds: 144, max_leds: 0 },
    SkydimoModelEntry { model: "SK0410", layout: SkydimoLayoutKind::None, zone_leds: [0, 0, 0, 0], total_leds: 0, max_leds: 300 },
    SkydimoModelEntry { model: "SK0801", layout: SkydimoLayoutKind::Strip1, zone_leds: [2, 0, 0, 0], total_leds: 2, max_leds: 0 },
    SkydimoModelEntry { model: "SK0802", layout: SkydimoLayoutKind::Strip1, zone_leds: [18, 0, 0, 0], total_leds: 18, max_leds: 0 },
    SkydimoModelEntry { model: "SK0803", layout: SkydimoLayoutKind::Strip1, zone_leds: [10, 0, 0, 0], total_leds: 10, max_leds: 0 },
    SkydimoModelEntry { model: "SK0901", layout: SkydimoLayoutKind::Strip1, zone_leds: [14, 0, 0, 0], total_leds: 14, max_leds: 0 },
    SkydimoModelEntry { model: "SK0E01", layout: SkydimoLayoutKind::Strip1, zone_leds: [16, 0, 0, 0], total_leds: 16, max_leds: 0 },
    SkydimoModelEntry { model: "SK0F01", layout: SkydimoLayoutKind::Sides2, zone_leds: [29, 29, 0, 0], total_leds: 58, max_leds: 0 },
    SkydimoModelEntry { model: "SK0F02", layout: SkydimoLayoutKind::Sides2, zone_leds: [25, 25, 0, 0], total_leds: 50, max_leds: 0 },
    SkydimoModelEntry { model: "SK0H01", layout: SkydimoLayoutKind::Strip1, zone_leds: [2, 0, 0, 0], total_leds: 2, max_leds: 0 },
    SkydimoModelEntry { model: "SK0H02", layout: SkydimoLayoutKind::Strip1, zone_leds: [4, 0, 0, 0], total_leds: 4, max_leds: 0 },
    SkydimoModelEntry { model: "SK0K01", layout: SkydimoLayoutKind::Strip1, zone_leds: [120, 0, 0, 0], total_leds: 120, max_leds: 0 },
    SkydimoModelEntry { model: "SK0K02", layout: SkydimoLayoutKind::Strip1, zone_leds: [15, 0, 0, 0], total_leds: 15, max_leds: 0 },
    SkydimoModelEntry { model: "SK0L21", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [13, 25, 13, 25], total_leds: 76, max_leds: 0 },
    SkydimoModelEntry { model: "SK0L24", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [14, 26, 14, 26], total_leds: 80, max_leds: 0 },
    SkydimoModelEntry { model: "SK0L27", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [17, 31, 17, 31], total_leds: 96, max_leds: 0 },
    SkydimoModelEntry { model: "SK0L32", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [20, 37, 20, 37], total_leds: 114, max_leds: 0 },
    SkydimoModelEntry { model: "SK0L34", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [15, 41, 15, 41], total_leds: 112, max_leds: 0 },
    SkydimoModelEntry { model: "SK0M01", layout: SkydimoLayoutKind::Strip1, zone_leds: [24, 0, 0, 0], total_leds: 24, max_leds: 0 },
    SkydimoModelEntry { model: "SK0N01", layout: SkydimoLayoutKind::Strip1, zone_leds: [256, 0, 0, 0], total_leds: 256, max_leds: 0 },
    SkydimoModelEntry { model: "SK0N02", layout: SkydimoLayoutKind::Strip1, zone_leds: [1024, 0, 0, 0], total_leds: 1024, max_leds: 0 },
    SkydimoModelEntry { model: "SK0N03", layout: SkydimoLayoutKind::Strip1, zone_leds: [253, 0, 0, 0], total_leds: 253, max_leds: 0 },
    SkydimoModelEntry { model: "SK0S01", layout: SkydimoLayoutKind::Strip1, zone_leds: [32, 0, 0, 0], total_leds: 32, max_leds: 0 },
    SkydimoModelEntry { model: "SKA124", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [18, 34, 18, 0], total_leds: 70, max_leds: 0 },
    SkydimoModelEntry { model: "SKA127", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [20, 41, 20, 0], total_leds: 81, max_leds: 0 },
    SkydimoModelEntry { model: "SKA132", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [25, 45, 25, 0], total_leds: 95, max_leds: 0 },
    SkydimoModelEntry { model: "SKA134", layout: SkydimoLayoutKind::Perimeter3, zone_leds: [21, 51, 21, 0], total_leds: 93, max_leds: 0 },
    SkydimoModelEntry { model: "SKB124", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [18, 34, 18, 34], total_leds: 104, max_leds: 0 },
    SkydimoModelEntry { model: "SKB127", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [20, 41, 20, 41], total_leds: 122, max_leds: 0 },
    SkydimoModelEntry { model: "SKB132", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [25, 44, 25, 44], total_leds: 138, max_leds: 0 },
    SkydimoModelEntry { model: "SKB134", layout: SkydimoLayoutKind::Perimeter4, zone_leds: [21, 50, 21, 50], total_leds: 142, max_leds: 0 },
];

pub struct SkydimoSerialController {
    serial: Box<dyn SerialTransport>,
    state: ControllerState,
}

impl SkydimoSerialController {
    pub fn with_serial(mut serial: Box<dyn SerialTransport>) -> Result<Self> {
        serial.flush_rx()?;
        serial.write(b"Moni-A")?;

        let mut response = Vec::new();
        for _ in 0..3 {
            let mut buf = [0u8; 64];
            let n = serial.read(&mut buf, 50)?;
            if n > 0 {
                response.extend_from_slice(&buf[..n]);
            }
            if response.len() >= 63 {
                break;
            }
            if response.last().is_some_and(|&b| b == b'\r' || b == b'\n') {
                break;
            }
        }
        while response
            .last()
            .is_some_and(|&b| b == b'\r' || b == b'\n')
        {
            response.pop();
        }
        if response.len() < 6 {
            bail!("Skydimo: no identification response");
        }
        if response[0].to_ascii_uppercase() != b'S' || response[1].to_ascii_uppercase() != b'K' {
            bail!("Skydimo: non-Skydimo device");
        }
        let model_id = String::from_utf8_lossy(&response[..6]).to_ascii_uppercase();
        let mut serial_id = "000000".to_string();
        if let Some(comma) = response.iter().position(|&b| b == b',') {
            if comma < 6 {
                bail!("Skydimo: invalid identification response");
            }
            if comma + 1 < response.len() {
                serial_id = response[comma + 1..]
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect();
            }
        }

        let entry = SKYDIMO_MODEL_TABLE.iter().find(|e| e.model == model_id);
        let (leds_count, leds_min, leds_max, zone_type, matrix_map) = match entry {
            Some(e) if e.layout != SkydimoLayoutKind::None => {
                let mm = if e.layout == SkydimoLayoutKind::Strip1 {
                    None
                } else {
                    Some(Self::build_matrix_map(e))
                };
                let zt = if mm.is_some() {
                    ZoneType::Matrix
                } else {
                    ZoneType::Linear
                };
                (e.total_leds, e.total_leds, e.total_leds, zt, mm)
            }
            Some(e) => (
                0,
                0,
                if e.max_leds != 0 { e.max_leds } else { 150 },
                ZoneType::Linear,
                None,
            ),
            None => (0, 0, 150, ZoneType::Linear, None),
        };

        let leds = (0..leds_count)
            .map(|i| Led {
                name: format!("Output 1, LED {}", i + 1),
                value: i,
            })
            .collect();

        let location = format!("Serial: {}", serial.port_name());
        let mut state = ControllerState {
            name: format!("Skydimo {model_id}"),
            vendor: "Skydimo".into(),
            description: "Skydimo Serial Device".into(),
            version: String::new(),
            serial: serial_id,
            location,
            device_type: DeviceType::LedStrip,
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
                name: "Output 1".into(),
                zone_type,
                start_idx: 0,
                leds_count,
                leds_min,
                leds_max,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Ok(Self { serial, state })
    }

    fn build_matrix_map(entry: &SkydimoModelEntry) -> MatrixMap {
        let z1 = entry.zone_leds[0];
        let z2 = entry.zone_leds[1];
        let z3 = entry.zone_leds[2];
        let z4 = entry.zone_leds[3];

        let (height, width) = match entry.layout {
            SkydimoLayoutKind::Perimeter4 => (z1.max(z3) + 2, z2.max(z4) + 2),
            SkydimoLayoutKind::Perimeter3 => (z1.max(z3) + 1, z2 + 2),
            SkydimoLayoutKind::Sides2 => {
                let h = z1.max(z2) + 2;
                let w = ((16 * h) + 4) / 9;
                (h, w.max(3))
            }
            _ => (0, 0),
        };

        let mut map = vec![u32::MAX; (width * height) as usize];
        let mut led_idx = 0u32;
        let mut set_cell = |y: u32, x: u32| {
            if y < height && x < width {
                map[(y * width + x) as usize] = led_idx;
                led_idx += 1;
            }
        };

        if entry.layout == SkydimoLayoutKind::Sides2 {
            let mut placed = 0;
            let mut y = height as i32 - 2;
            while placed < z1 && y >= 1 {
                set_cell(y as u32, 0);
                placed += 1;
                y -= 1;
            }
        } else {
            let mut placed = 0;
            let mut y = if entry.layout == SkydimoLayoutKind::Perimeter3 {
                height as i32 - 1
            } else {
                height as i32 - 2
            };
            while placed < z1 && y >= 1 {
                set_cell(y as u32, width - 1);
                placed += 1;
                y -= 1;
            }
        }

        if matches!(
            entry.layout,
            SkydimoLayoutKind::Perimeter3 | SkydimoLayoutKind::Perimeter4
        ) {
            let mut placed = 0;
            let mut x = width as i32 - 2;
            while placed < z2 && x >= 1 {
                set_cell(0, x as u32);
                placed += 1;
                x -= 1;
            }
        } else if entry.layout == SkydimoLayoutKind::Sides2 {
            let mut placed = 0;
            let mut y = 1;
            while placed < z2 && y <= height - 2 {
                set_cell(y, width - 1);
                placed += 1;
                y += 1;
            }
        }

        let end_y = if entry.layout == SkydimoLayoutKind::Perimeter3 {
            height - 1
        } else {
            height - 2
        };
        let mut placed = 0;
        let mut y = 1;
        while placed < z3 && y <= end_y {
            set_cell(y, 0);
            placed += 1;
            y += 1;
        }

        if entry.layout == SkydimoLayoutKind::Perimeter4 {
            let mut placed = 0;
            let mut x = 1;
            while placed < z4 && x <= width - 2 {
                set_cell(height - 1, x);
                placed += 1;
                x += 1;
            }
        }

        MatrixMap { height, width, map }
    }

    pub fn build_frame(colors: &[RgbColor]) -> Vec<u8> {
        let count = colors.len();
        let frame_length = if count > 0 { count - 1 } else { 0 };
        let mut pkt = Vec::with_capacity(6 + count * 3);
        pkt.extend_from_slice(&[0x41, 0x64, 0x61, 0x00]);
        pkt.push(((frame_length >> 8) & 0xFF) as u8);
        pkt.push((frame_length & 0xFF) as u8);
        for &c in colors {
            pkt.push(c.r());
            pkt.push(c.g());
            pkt.push(c.b());
        }
        pkt
    }
}

impl RgbController for SkydimoSerialController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let pkt = Self::build_frame(&self.state.colors);
        self.serial.write(&pkt)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_skydimo_serial(ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for p in ports {
        if p.vendor_id == Some(SKYDIMO_SERIAL_VID) && p.product_id == Some(SKYDIMO_SERIAL_PID) {
            if let Ok(sp) = NativeSerialPort::open_baud(&p.port_path, SKYDIMO_SERIAL_BAUD)
                && let Ok(ctrl) = SkydimoSerialController::with_serial(Box::new(sp))
            {
                out.push(Box::new(ctrl));
            }
        }
    }
    out
}
