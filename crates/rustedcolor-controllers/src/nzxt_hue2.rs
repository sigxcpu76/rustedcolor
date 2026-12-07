use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Segment,
    Zone, ZoneType,
};
use tracing::{info, warn};

pub const NZXT_VID: u16 = 0x1E71;

const HUE_2_MODE_FIXED: i32 = 0x00;
const HUE_2_MODE_FADING: i32 = 0x01;
const HUE_2_MODE_SPECTRUM: i32 = 0x02;
const HUE_2_MODE_MARQUEE: i32 = 0x03;
const HUE_2_MODE_COVER_MARQUEE: i32 = 0x04;
const HUE_2_MODE_ALTERNATING: i32 = 0x05;
const HUE_2_MODE_PULSING: i32 = 0x06;
const HUE_2_MODE_BREATHING: i32 = 0x07;
const HUE_2_MODE_CANDLE: i32 = 0x08;
const HUE_2_MODE_STARRY_NIGHT: i32 = 0x09;
const HUE_2_MODE_RAINBOW_FLOW: i32 = 0x0B;
const HUE_2_MODE_SUPER_RAINBOW: i32 = 0x0C;
const HUE_2_MODE_RAINBOW_PULSE: i32 = 0x0D;
const HUE_2_MODE_TAI_CHI: i32 = 0x0E;
const HUE_2_MODE_WATER_COOLER: i32 = 0x0F;
const HUE_2_MODE_LOADING: i32 = 0x10;
const HUE_2_MODE_DIRECT: i32 = 0xFFFF;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NzxtHue2Protocol {
    Legacy,
    Proto2023,
    Proto2024Plus,
}

#[derive(Copy, Clone)]
struct ZonePreset {
    name: &'static str,
    led_prefix: &'static str,
    led_numbered: bool,
}

const ZONE_CH1: ZonePreset = ZonePreset { name: "Hue 2 Channel 1", led_prefix: "Hue 2 Channel 1, LED ", led_numbered: true };
const ZONE_CH2: ZonePreset = ZonePreset { name: "Hue 2 Channel 2", led_prefix: "Hue 2 Channel 2, LED ", led_numbered: true };
const ZONE_CH3: ZonePreset = ZonePreset { name: "Hue 2 Channel 3", led_prefix: "Hue 2 Channel 3, LED ", led_numbered: true };
const ZONE_CH4: ZonePreset = ZonePreset { name: "Hue 2 Channel 4", led_prefix: "Hue 2 Channel 4, LED ", led_numbered: true };
const ZONE_CH5: ZonePreset = ZonePreset { name: "Hue 2 Channel 5", led_prefix: "Hue 2 Channel 5, LED ", led_numbered: true };
const ZONE_CH6: ZonePreset = ZonePreset { name: "Hue 2 Channel 6", led_prefix: "Hue 2 Channel 6, LED ", led_numbered: true };
const ZONE_X3_HDR: ZonePreset = ZonePreset { name: "RGB Header", led_prefix: "RGB Header - LED ", led_numbered: true };
const ZONE_X3_RING: ZonePreset = ZonePreset { name: "Ring", led_prefix: "Ring LED ", led_numbered: true };
const ZONE_X3_LOGO: ZonePreset = ZonePreset { name: "Logo", led_prefix: "Logo LED", led_numbered: false };
const ZONE_2024_FANS: ZonePreset = ZonePreset { name: "Fans", led_prefix: "Fan LED ", led_numbered: true };

const ZONES_6CH: &[ZonePreset] = &[ZONE_CH1, ZONE_CH2, ZONE_CH3, ZONE_CH4, ZONE_CH5, ZONE_CH6];
const ZONES_4CH: &[ZonePreset] = &[ZONE_CH1, ZONE_CH2, ZONE_CH3, ZONE_CH4];
const ZONES_3CH: &[ZonePreset] = &[ZONE_CH1, ZONE_CH2, ZONE_CH3];
const ZONES_2CH: &[ZonePreset] = &[ZONE_CH1, ZONE_CH2];
const ZONES_X3: &[ZonePreset] = &[ZONE_X3_HDR, ZONE_X3_RING, ZONE_X3_LOGO];
const ZONES_2024_PLUS: &[ZonePreset] = &[ZONE_2024_FANS];

struct NzxtHue2Spec {
    pid: u16,
    name: &'static str,
    packet_size: usize,
    protocol: NzxtHue2Protocol,
    zones: &'static [ZonePreset],
}

const NZXT_DEVICES: &[NzxtHue2Spec] = &[
    NzxtHue2Spec { pid: 0x2001, name: "NZXT Hue 2", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_4CH },
    NzxtHue2Spec { pid: 0x2002, name: "NZXT Hue 2 Ambient", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x2005, name: "NZXT Hue 2 Motherboard", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x200B, name: "NZXT Hue 2 Motherboard", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x2006, name: "NZXT Smart Device V2", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x200D, name: "NZXT Smart Device V2", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x200F, name: "NZXT Smart Device V2", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x2007, name: "NZXT Kraken X3 Series", packet_size: 64, protocol: NzxtHue2Protocol::Proto2023, zones: ZONES_X3 },
    NzxtHue2Spec { pid: 0x2014, name: "NZXT Kraken X3 Series RGB", packet_size: 64, protocol: NzxtHue2Protocol::Proto2023, zones: ZONES_X3 },
    NzxtHue2Spec { pid: 0x3012, name: "NZXT Kraken 2024 ELITE Series RGB", packet_size: 64, protocol: NzxtHue2Protocol::Proto2023, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x3014, name: "NZXT Kraken 2024 Plus", packet_size: 512, protocol: NzxtHue2Protocol::Proto2024Plus, zones: ZONES_2024_PLUS },
    NzxtHue2Spec { pid: 0x2009, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x2010, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x200E, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_2CH },
    NzxtHue2Spec { pid: 0x2011, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_6CH },
    NzxtHue2Spec { pid: 0x2019, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_6CH },
    NzxtHue2Spec { pid: 0x2020, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_6CH },
    NzxtHue2Spec { pid: 0x201F, name: "NZXT RGB & Fan Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_6CH },
    NzxtHue2Spec { pid: 0x2022, name: "NZXT RGB & Fan Controller 2024", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_6CH },
    NzxtHue2Spec { pid: 0x201B, name: "NZXT B650E Motherboard", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_6CH },
    NzxtHue2Spec { pid: 0x2012, name: "NZXT RGB Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_3CH },
    NzxtHue2Spec { pid: 0x2021, name: "NZXT RGB Controller", packet_size: 64, protocol: NzxtHue2Protocol::Legacy, zones: ZONES_3CH },
];

pub const NZXT_HUE2_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(NZXT_VID), Some(0x2009)),
    (Some(NZXT_VID), Some(0x2010)),
    (Some(NZXT_VID), Some(0x200E)),
    (Some(NZXT_VID), Some(0x2011)),
    (Some(NZXT_VID), Some(0x2019)),
    (Some(NZXT_VID), Some(0x2020)),
    (Some(NZXT_VID), Some(0x201F)),
    (Some(NZXT_VID), Some(0x2022)),
    (Some(NZXT_VID), Some(0x201B)),
    (Some(NZXT_VID), Some(0x2001)),
    (Some(NZXT_VID), Some(0x2002)),
    (Some(NZXT_VID), Some(0x2005)),
    (Some(NZXT_VID), Some(0x200B)),
    (Some(NZXT_VID), Some(0x2007)),
    (Some(NZXT_VID), Some(0x2014)),
    (Some(NZXT_VID), Some(0x3012)),
    (Some(NZXT_VID), Some(0x3014)),
    (Some(NZXT_VID), Some(0x2012)),
    (Some(NZXT_VID), Some(0x2021)),
    (Some(NZXT_VID), Some(0x2006)),
    (Some(NZXT_VID), Some(0x200D)),
    (Some(NZXT_VID), Some(0x200F)),
];

pub struct NzxtHue2Controller {
    dev: Box<dyn HidTransport>,
    packet_size: usize,
    protocol: NzxtHue2Protocol,
    state: ControllerState,
}

fn accessory_led_info(id: u8) -> (u32, &'static str) {
    match id {
        0x01 => (10, "Hue 1 strip"),
        0x02 => (8, "Aer 1 fan"),
        0x04 => (10, "Hue 2 strip (10 LEDs)"),
        0x05 => (8, "Hue 2 strip (8 LEDs)"),
        0x06 => (6, "Hue 2 strip (6 LEDs)"),
        0x08 => (14, "Hue 2 Cable Comb (14 LEDs)"),
        0x09 => (15, "Hue 2 Underglow (300mm) (15 LEDs)"),
        0x0A => (10, "Hue 2 Underglow (200mm) (10 LEDs)"),
        0x0B => (8, "Aer 2 fan (120mm)"),
        0x0C => (8, "Aer 2 fan (140mm)"),
        0x10 => (8, "Kraken X3 ring"),
        0x11 => (1, "Kraken X3 logo"),
        0x13 => (18, "F120 fan (120mm)"),
        0x14 => (18, "F140 fan (140mm)"),
        0x15 => (20, "F120 Duo fan (120mm)"),
        0x16 => (20, "F140 Duo fan (140mm)"),
        0x17 => (8, "F120 Core fan (120mm)"),
        0x18 => (8, "F140 Core fan (140mm)"),
        0x19 => (8, "F120 Core fan case version (120mm)"),
        0x1C => (16, "F280 Core fan case version (280mm)"),
        0x1D => (24, "F360 Core fan case version (360mm)"),
        0x1E => (24, "Kraken Elite Ring"),
        0x1F => (24, "F420 Core fan case version"),
        0x2A => (24, "Kraken 2024 Plus fans (3x8)"),
        _ => (0, ""),
    }
}

impl NzxtHue2Controller {
    pub fn open_for_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let spec = NZXT_DEVICES
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported NZXT Hue 2 PID 0x{pid:04X}"))?;
        Self::open(dev, spec, location)
    }

    fn open(dev: Box<dyn HidTransport>, spec: &NzxtHue2Spec, location: String) -> Result<Self> {
        let mut fw_version = String::new();
        let mut req = vec![0u8; spec.packet_size];
        req[0] = 0x10;
        req[1] = 0x01;
        let _ = dev.write(&req);
        let mut resp = vec![0u8; spec.packet_size];
        for _ in 0..5 {
            match dev.read_timeout(&mut resp, 50) {
                Ok(n) if n >= 20 && resp[0] == 0x11 && resp[1] == 0x01 => {
                    fw_version = format!("{}.{}.{}", resp[0x11], resp[0x12], resp[0x13]);
                    break;
                }
                Ok(0) | Err(_) => break,
                _ => {}
            }
        }

        // Request attached accessories (0x20 0x03)
        let mut dev_req = vec![0u8; spec.packet_size];
        dev_req[0] = 0x20;
        dev_req[1] = 0x03;
        let _ = dev.write(&dev_req);
        let mut dev_resp = vec![0u8; spec.packet_size];
        let mut got_list = false;
        for _ in 0..5 {
            match dev.read_timeout(&mut dev_resp, 50) {
                Ok(n) if n >= 0x0F + 6 * spec.zones.len() && dev_resp[0] == 0x21 && dev_resp[1] == 0x03 => {
                    got_list = true;
                    break;
                }
                Ok(0) | Err(_) => break,
                _ => {}
            }
        }
        if !got_list {
            dev_resp.fill(0);
        }

        let mut zones = Vec::with_capacity(spec.zones.len());
        let mut leds = Vec::new();
        let mut global_idx = 0usize;

        for (ch, zp) in spec.zones.iter().enumerate() {
            let start = 0x0F + 6 * ch;
            let mut ch_leds = 0u32;
            let mut segments = Vec::new();
            let mut seg_start = 0u32;

            for d in 0..6 {
                let id = dev_resp.get(start + d).copied().unwrap_or(0);
                let (cnt, sname) = accessory_led_info(id);
                if id == 0x2A {
                    for fan in 1..=3 {
                        segments.push(Segment {
                            name: format!("Fan {fan}"),
                            zone_type: ZoneType::Linear,
                            start_idx: seg_start,
                            leds_count: 8,
                            flags: 0,
                        });
                        seg_start += 8;
                    }
                    ch_leds += 24;
                } else if cnt > 0 {
                    segments.push(Segment {
                        name: sname.into(),
                        zone_type: ZoneType::Linear,
                        start_idx: seg_start,
                        leds_count: cnt,
                        flags: 0,
                    });
                    seg_start += cnt;
                    ch_leds += cnt;
                }
            }
            if spec.protocol == NzxtHue2Protocol::Proto2024Plus && ch_leds == 0 {
                for fan in 1..=3 {
                    segments.push(Segment {
                        name: format!("Fan {fan}"),
                        zone_type: ZoneType::Linear,
                        start_idx: seg_start,
                        leds_count: 8,
                        flags: 0,
                    });
                    seg_start += 8;
                }
                ch_leds = 24;
            }

            let zone_start = global_idx;
            for i in 0..ch_leds {
                let lname = if zp.led_numbered {
                    format!("{}{}", zp.led_prefix, i + 1)
                } else {
                    zp.led_prefix.into()
                };
                leds.push(Led {
                    name: lname,
                    value: ch as u32,
                });
                global_idx += 1;
            }

            zones.push(Zone {
                name: zp.name.into(),
                zone_type: ZoneType::Linear,
                start_idx: zone_start,
                leds_count: ch_leds,
                leds_min: 0,
                leds_max: 40,
                matrix_map: None,
                segments,
                flags: 0,
            });
        }

        let state = ControllerState {
            name: spec.name.into(),
            vendor: "NZXT".into(),
            description: "NZXT Hue 2 Device".into(),
            version: fw_version,
            serial: String::new(),
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes: build_modes(spec.protocol),
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; global_idx],
        };
        info!("Initialized {} ({:?})", state.name, spec.protocol);
        Ok(Self {
            dev,
            packet_size: spec.packet_size,
            protocol: spec.protocol,
            state,
        })
    }

    fn send_packet(&self, buf: &[u8]) -> Result<()> {
        self.dev.write(buf)?;
        if self.packet_size == 512 {
            let cmd = buf[0];
            let subcmd = buf[1];
            let mut resp = vec![0u8; 512];
            for _ in 0..5 {
                let n = self.dev.read_timeout(&mut resp, 100).unwrap_or(0);
                if n == 0 {
                    break;
                }
                if n > 0x0F && resp[0] == 0xFF && resp[1] == 0x01 && resp[0x0E] == cmd && resp[0x0F] == subcmd {
                    break;
                }
            }
        }
        Ok(())
    }

    fn send_channel_direct(&self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        let colors = &colors[..colors.len().min(40)];
        if self.protocol == NzxtHue2Protocol::Proto2024Plus {
            let mut pkt = vec![0u8; self.packet_size];
            pkt[0] = 0x26;
            pkt[1] = 0x14;
            pkt[2] = 1u8 << channel;
            pkt[3] = 1u8 << channel;
            for (i, c) in colors.iter().enumerate() {
                pkt[4 + i * 3] = c.g();
                pkt[5 + i * 3] = c.r();
                pkt[6 + i * 3] = c.b();
            }
            return self.send_packet(&pkt);
        }

        for (pkt_idx, chunk) in colors.chunks(20).enumerate() {
            let mut pkt = vec![0u8; self.packet_size];
            pkt[0] = 0x22;
            pkt[1] = 0x10 | (pkt_idx as u8);
            pkt[2] = 1u8 << channel;
            for (i, c) in chunk.iter().enumerate() {
                pkt[4 + i * 3] = c.g();
                pkt[5 + i * 3] = c.r();
                pkt[6 + i * 3] = c.b();
            }
            self.send_packet(&pkt)?;
        }

        let mut apply = vec![0u8; self.packet_size];
        apply[0] = 0x22;
        apply[1] = 0xA0;
        apply[2] = 1u8 << channel;
        apply[4] = 0x01;
        apply[7] = 0x28;
        apply[10] = 0x80;
        apply[12] = 0x32;
        apply[15] = 0x01;
        self.send_packet(&apply)
    }

    fn send_channel_effect(&self, channel: u8, mode: &Mode, ch_leds: usize) -> Result<()> {
        let dir = mode.flags.contains(ModeFlags::HAS_DIRECTION_LR)
            && mode.direction == ModeDirection::Left;
        let speed = mode.speed.min(4) as usize;
        let mut color_data = [0u8; 48];
        let num_colors = mode.colors.len().min(16);
        for (i, c) in mode.colors.iter().take(num_colors).enumerate() {
            color_data[i * 3] = c.g();
            color_data[i * 3 + 1] = c.r();
            color_data[i * 3 + 2] = c.b();
        }

        match self.protocol {
            NzxtHue2Protocol::Legacy => {
                let mut pkt = vec![0u8; self.packet_size];
                pkt[0] = 0x28;
                pkt[1] = 0x03;
                pkt[2] = 1u8 << channel;
                pkt[3] = 0x28;
                pkt[4] = mode.value as u8;
                pkt[5] = speed as u8;
                pkt[6] = 0x01;
                pkt[7] = if dir { 0x01 } else { 0x00 };
                pkt[8] = num_colors as u8;
                pkt[10..10 + num_colors * 3].copy_from_slice(&color_data[..num_colors * 3]);
                self.send_packet(&pkt)
            }
            NzxtHue2Protocol::Proto2024Plus if mode.value == HUE_2_MODE_FIXED || mode.value == HUE_2_MODE_MARQUEE => {
                let is_marquee = mode.value == HUE_2_MODE_MARQUEE;
                let led_count = if is_marquee { 4 } else { ch_leds.min(40) };
                let anim = if is_marquee { 0x02 } else { 0x01 };
                let anim_speed = if is_marquee { 0x33 } else { 0x00 };

                let mut buf_pkt = vec![0u8; self.packet_size];
                buf_pkt[0] = 0x26;
                buf_pkt[1] = 0x04;
                buf_pkt[2] = 1u8 << channel;
                for i in 0..led_count {
                    buf_pkt[4 + i * 3..4 + i * 3 + 3].copy_from_slice(&color_data[..3]);
                }
                self.send_packet(&buf_pkt)?;

                let mut apply = vec![0u8; self.packet_size];
                apply[0] = 0x26;
                apply[1] = 0x06;
                apply[2] = 1u8 << channel;
                apply[4] = anim;
                apply[5] = anim_speed;
                apply[7] = ch_leds as u8;
                apply[8] = if dir { 0x01 } else { 0x00 };
                apply[10] = 0x80;
                apply[12] = 0x32;
                apply[15] = 0x01;
                self.send_packet(&apply)
            }
            NzxtHue2Protocol::Proto2023 | NzxtHue2Protocol::Proto2024Plus => {
                let mut pkt = vec![0u8; self.packet_size];
                pkt[0] = 0x2A;
                pkt[1] = 0x04;
                pkt[2] = 1u8 << channel;
                pkt[3] = pkt[2];
                pkt[4] = mode.value as u8;
                let (sp, mode_mod, mode_size, dir_b) = effect2023_params(
                    self.protocol,
                    mode.value,
                    speed,
                    dir,
                );
                pkt[5] = sp[0];
                pkt[6] = sp[1];
                pkt[7..7 + num_colors * 3].copy_from_slice(&color_data[..num_colors * 3]);
                pkt[0x37] = dir_b;
                pkt[0x38] = num_colors as u8;
                pkt[0x39] = mode_mod;
                pkt[0x3A] = if self.protocol == NzxtHue2Protocol::Proto2024Plus { ch_leds as u8 } else { 0x08 };
                pkt[0x3B] = mode_size;
                self.send_packet(&pkt)
            }
        }
    }
}

fn effect2023_params(
    proto: NzxtHue2Protocol,
    mode: i32,
    speed: usize,
    dir: bool,
) -> ([u8; 2], u8, u8, u8) {
    let mut sp = [0x32u8, 0x00];
    let mut mod_b = 0x00u8;
    let mut sz = 0x03u8;
    let mut d = if dir { 0x02u8 } else { 0x00 };
    let is_2024 = proto == NzxtHue2Protocol::Proto2024Plus;

    match mode {
        HUE_2_MODE_FADING => {
            sp = [[0x50, 0x00], [0x3C, 0x00], [0x28, 0x00], [0x14, 0x00], [0x0A, 0x00]][speed];
            mod_b = 0x08;
            if is_2024 { d = 0x00; }
        }
        HUE_2_MODE_SPECTRUM | HUE_2_MODE_RAINBOW_FLOW | HUE_2_MODE_RAINBOW_PULSE => {
            sp = [[0x5E, 0x01], [0x2C, 0x01], [0xFA, 0x00], [0x96, 0x00], [0x50, 0x00]][speed];
        }
        HUE_2_MODE_COVER_MARQUEE | HUE_2_MODE_SUPER_RAINBOW => {
            if is_2024 {
                sp = [[0xD2, 0x00], [0xB4, 0x00], [0x96, 0x00], [0x5A, 0x00], [0x30, 0x00]][speed];
            } else if mode == HUE_2_MODE_SUPER_RAINBOW {
                sp = [[0x5E, 0x01], [0x2C, 0x01], [0xFA, 0x00], [0x96, 0x00], [0x50, 0x00]][speed];
            }
        }
        HUE_2_MODE_ALTERNATING => {
            if is_2024 {
                sp = [[0xBC, 0x02], [0x58, 0x02], [0xF4, 0x01], [0x2C, 0x01], [0xA0, 0x00]][speed];
                sz = 0x04;
                d = 0x01;
            } else {
                sp = [[0x40, 0x06], [0x14, 0x05], [0xE8, 0x03], [0x20, 0x03], [0x58, 0x02]][speed];
            }
        }
        HUE_2_MODE_PULSING | HUE_2_MODE_STARRY_NIGHT => {
            sp = [[0x19, 0x00], [0x14, 0x00], [0x0F, 0x00], [0x07, 0x00], [0x04, 0x00]][speed];
            mod_b = if mode == HUE_2_MODE_PULSING { 0x08 } else { 0x00 };
            if is_2024 {
                d = if mode == HUE_2_MODE_STARRY_NIGHT { 0x01 } else { 0x00 };
            }
        }
        HUE_2_MODE_BREATHING => {
            sp = [[0x28, 0x00], [0x1E, 0x00], [0x14, 0x00], [0x0A, 0x00], [0x04, 0x00]][speed];
            mod_b = 0x08;
            if is_2024 { d = 0x00; }
        }
        HUE_2_MODE_CANDLE if is_2024 => {
            sp = [[0x46, 0x00], [0x3C, 0x00], [0x32, 0x00], [0x1E, 0x00], [0x10, 0x00]][speed];
            d = 0x00;
        }
        HUE_2_MODE_TAI_CHI | HUE_2_MODE_WATER_COOLER => {
            sp = [[0x2A, 0x00], [0x24, 0x00], [0x1E, 0x00], [0x12, 0x00], [0x0A, 0x00]][speed];
            mod_b = 0x05;
            d = 0x00;
        }
        HUE_2_MODE_LOADING => {
            sp = [[0x0E, 0x00], [0x0C, 0x00], [0x0A, 0x00], [0x06, 0x00], [0x03, 0x00]][speed];
            mod_b = 0x04;
            d = 0x00;
        }
        _ => {}
    }
    (sp, mod_b, sz, d)
}

fn build_modes(proto: NzxtHue2Protocol) -> Vec<Mode> {
    let save_flag = if proto == NzxtHue2Protocol::Proto2024Plus {
        ModeFlags::AUTOMATIC_SAVE
    } else {
        ModeFlags::empty()
    };
    let mk = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode, cmin: u32, cmax: u32| Mode {
        name: name.into(),
        value,
        flags,
        speed_min: 0,
        speed_max: 4,
        speed: 2,
        colors_min: cmin,
        colors_max: cmax,
        color_mode: cm,
        colors: vec![RgbColor::BLACK; cmin as usize],
        direction: ModeDirection::Right,
        ..Default::default()
    };

    let mut modes = vec![
        mk("Direct", HUE_2_MODE_DIRECT, ModeFlags::HAS_PER_LED_COLOR | ModeFlags::REQUIRES_ENTIRE_DEVICE, ModeColorMode::PerLed, 0, 0),
        mk("Static", HUE_2_MODE_FIXED, ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 1),
        mk("Fading", HUE_2_MODE_FADING, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 8),
        mk("Rainbow Wave", HUE_2_MODE_SPECTRUM, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | save_flag, ModeColorMode::None, 0, 0),
        mk("Marquee", HUE_2_MODE_MARQUEE, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 1),
        mk("Cover Marquee", HUE_2_MODE_COVER_MARQUEE, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 8),
        mk("Alternating", HUE_2_MODE_ALTERNATING, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 2),
        mk("Pulsing", HUE_2_MODE_PULSING, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 8),
        mk("Breathing", HUE_2_MODE_BREATHING, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_PER_LED_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 8),
        mk("Candle", HUE_2_MODE_CANDLE, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 8),
        mk("Starry Night", HUE_2_MODE_STARRY_NIGHT, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 1),
        mk("Super Rainbow", HUE_2_MODE_SUPER_RAINBOW, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | save_flag, ModeColorMode::None, 0, 0),
        mk("Rainbow Pulse", HUE_2_MODE_RAINBOW_PULSE, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | save_flag, ModeColorMode::None, 0, 0),
        mk("Rainbow Flow", HUE_2_MODE_RAINBOW_FLOW, ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | save_flag, ModeColorMode::None, 0, 0),
    ];

    if proto == NzxtHue2Protocol::Proto2024Plus {
        modes.push(mk("Tai Chi", HUE_2_MODE_TAI_CHI, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 2, 2));
        modes.push(mk("Water Cooler", HUE_2_MODE_WATER_COOLER, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 2, 2));
        modes.push(mk("Loading", HUE_2_MODE_LOADING, ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | save_flag, ModeColorMode::ModeSpecific, 1, 1));
    }
    modes
}

impl RgbController for NzxtHue2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(HUE_2_MODE_DIRECT);
        if mode_val != HUE_2_MODE_DIRECT {
            return Ok(());
        }
        for z_idx in 0..self.state.zones.len() {
            if let Some(cols) = self.state.zone_colors(z_idx) {
                let cols = cols.to_vec();
                self.send_channel_direct(z_idx as u8, &cols)?;
            }
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(HUE_2_MODE_DIRECT);
        if mode_val == HUE_2_MODE_DIRECT
            && let Some(cols) = self.state.zone_colors(zone_idx)
        {
            let cols = cols.to_vec();
            self.send_channel_direct(zone_idx as u8, &cols)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == HUE_2_MODE_DIRECT {
            return self.device_update_leds();
        }
        for z_idx in 0..self.state.zones.len() {
            let ch_leds = self.state.zones[z_idx].leds_count as usize;
            self.send_channel_effect(z_idx as u8, &mode, ch_leds)?;
        }
        Ok(())
    }
}

pub fn match_nzxt_hue2(info: &HidDeviceInfo) -> Option<&'static str> {
    if info.vendor_id != NZXT_VID {
        return None;
    }
    NZXT_DEVICES
        .iter()
        .find(|s| s.pid == info.product_id)
        .map(|s| s.name)
}

pub fn detect_nzxt_hue2(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != NZXT_VID {
            continue;
        }
        let Some(spec) = NZXT_DEVICES.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match NzxtHue2Controller::open(Box::new(dev), spec, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;

    #[test]
    fn hue2_all_22_pids_and_direct_grb_apply() {
        assert_eq!(NZXT_DEVICES.len(), 22);
        let mock = MockHidTransport::new();
        let mut fw = vec![0u8; 64];
        fw[0] = 0x11;
        fw[1] = 0x01;
        fw[0x11] = 2;
        fw[0x12] = 4;
        fw[0x13] = 1;
        mock.push_read_response(fw);

        let mut list = vec![0u8; 64];
        list[0] = 0x21;
        list[1] = 0x03;
        list[0x0F] = 0x04; // Ch1: Hue 2 strip (10 LEDs)
        list[0x0F + 6] = 0x0B; // Ch2: Aer 2 fan (8 LEDs)
        mock.push_read_response(list);

        let mut ctrl = NzxtHue2Controller::open_for_pid(
            Box::new(mock.clone()),
            0x2001,
            "HID: /dev/hidraw0".into(),
        )
        .unwrap();
        assert_eq!(ctrl.state().version, "2.4.1");
        assert_eq!(ctrl.state().zones.len(), 4);
        assert_eq!(ctrl.state().zones[0].leds_count, 10);
        assert_eq!(ctrl.state().zones[1].leds_count, 8);
        mock.clear();

        ctrl.state_mut().set_led(0, RgbColor::from_rgb(0x11, 0x22, 0x33)).unwrap();
        ctrl.device_update_zone_leds(0).unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 2);
        assert_eq!(&w[0][..7], &[0x22, 0x10, 0x01, 0x00, 0x22, 0x11, 0x33]); // GRB
        assert_eq!(&w[1][..4], &[0x22, 0xA0, 0x01, 0x00]);
        assert_eq!(w[1][15], 0x01);
    }

    #[test]
    fn kraken_2024_plus_uses_512_byte_packets() {
        let mock = MockHidTransport::new();
        let mut ctrl = NzxtHue2Controller::open_for_pid(
            Box::new(mock.clone()),
            0x3014,
            "HID: /dev/hidraw1".into(),
        )
        .unwrap();
        assert_eq!(ctrl.state().zones.len(), 1);
        assert_eq!(ctrl.state().zones[0].leds_count, 24);
        mock.clear();

        ctrl.state_mut().set_led(0, RgbColor::from_rgb(0xAA, 0xBB, 0xCC)).unwrap();
        ctrl.device_update_leds().unwrap();
        let w = mock.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].len(), 512);
        assert_eq!(&w[0][..7], &[0x26, 0x14, 0x01, 0x01, 0xBB, 0xAA, 0xCC]);
    }
}
