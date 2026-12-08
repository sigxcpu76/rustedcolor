use anyhow::Result;
use byteorder::{ByteOrder, LittleEndian};
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
    read_dmi_board_name,
};
use tracing::{debug, info, warn};

pub const IT8297_VID: u16 = 0x048D;
pub const IT5711_PID: u16 = 0x5711;
pub const IT8295_MON_PID: u16 = 0x8295;
pub const IT8297_PID: u16 = 0x8297;
pub const IT5702_PID: u16 = 0x5702;
pub const IT8950_PID: u16 = 0x8950;
pub const GC_USB_VID: u16 = 0x0414;
pub const GC_0001_PID: u16 = 0x0001;
pub const GC_A100_PID: u16 = 0xA100;

pub const GIGABYTE_FUSION2_USB_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(IT8297_VID), Some(IT8295_MON_PID)),
    (Some(IT8297_VID), Some(IT8297_PID)),
    (Some(IT8297_VID), Some(IT8950_PID)),
    (Some(IT8297_VID), Some(IT5702_PID)),
    (Some(IT8297_VID), Some(IT5711_PID)),
    (Some(GC_USB_VID), Some(GC_0001_PID)),
    (Some(GC_USB_VID), Some(GC_A100_PID)),
];

const REPORT_ID: u8 = 0xCC;
const PKT_LEN: usize = 64;

const HDR_D_LED1_ARGB: u8 = 0x58;
const HDR_D_LED2_ARGB: u8 = 0x59;
const HDR_D_LED3_ARGB: u8 = 0x62;
const HDR_D_LED4_ARGB: u8 = 0x63;
const ONBOARD1_ARGB: u8 = 0x64;
const ONBOARD2_ARGB: u8 = 0x65;

const MODE_DIRECT: i32 = 0xFFFF;
const EFFECT_STATIC: i32 = 1;
const EFFECT_BREATHING: i32 = 2;
const EFFECT_FLASHING: i32 = 3;
const EFFECT_COLORCYCLE: i32 = 4;
const EFFECT_RANDOM: i32 = 8;
const EFFECT_WAVE1: i32 = 9;
const EFFECT_WAVE2: i32 = 10;
const EFFECT_WAVE3: i32 = 11;
const EFFECT_WAVE4: i32 = 12;
const EFFECT_DOUBLEFLASH: i32 = 15;

#[derive(Clone, Debug)]
struct ZoneMeta {
    led_idx: u8,
    argb_header: Option<u8>,
    effect_disable_bit: u8,
}

pub struct GigabyteFusion2UsbController {
    dev: Box<dyn HidTransport>,
    pid: u16,
    dled_cal: [u32; 6],
    zone_meta: Vec<ZoneMeta>,
    state: ControllerState,
}

impl GigabyteFusion2UsbController {
    pub fn open(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let is_monitor = pid == IT8295_MON_PID;
        let board_name = if is_monitor {
            String::new()
        } else {
            read_dmi_board_name()
        };
        let display_name = if is_monitor {
            "Gigabyte AORUS Monitor".to_string()
        } else if board_name.is_empty() {
            format!("Gigabyte RGB Fusion 2 USB (0x{:04X})", pid)
        } else {
            board_name.clone()
        };

        // Query device report (0x60 = IT8297Report)
        let mut fw_version = String::new();
        let mut fw_id: u8 = 0;
        let mut support_cmd_flag: u8 = 0;
        let mut dled_cal = [0x0001_0002u32; 6]; // default GRB fallback
        if let Ok(rep) = send_cc_and_read(&*dev, 0x60, 0x00, 0x00) {
            let maj = rep[4];
            let min = rep[5];
            let pat = rep[6];
            let rev = rep[7];
            fw_version = format!("{}.{}.{}.{}", maj, min, pat, rev);
            fw_id = rev;
            support_cmd_flag = rep[11];
            dled_cal[0] = LittleEndian::read_u32(&rep[44..48]);
            dled_cal[1] = LittleEndian::read_u32(&rep[48..52]);
            debug!(
                "IT5711/IT8297 report: fw={}, fw_id=0x{:02X}, support_cmd=0x{:02X}, cal0=0x{:08X}, cal1=0x{:08X}",
                fw_version, fw_id, support_cmd_flag, dled_cal[0], dled_cal[1]
            );
        }

        // Query IT5711 extended calibration (0x61 = IT5711Calibration)
        if pid == IT5711_PID
            && let Ok(cal_rep) = send_cc_and_read(&*dev, 0x61, 0x00, 0x00)
        {
            dled_cal[2] = LittleEndian::read_u32(&cal_rep[4..8]);
            dled_cal[3] = LittleEndian::read_u32(&cal_rep[8..12]);
            dled_cal[4] = LittleEndian::read_u32(&cal_rep[12..16]);
            dled_cal[5] = LittleEndian::read_u32(&cal_rep[16..20]);
            debug!(
                "IT5711 calibration: cal2=0x{:08X}, cal3=0x{:08X}, cal4=0x{:08X}, cal5=0x{:08X}",
                dled_cal[2], dled_cal[3], dled_cal[4], dled_cal[5]
            );
        }

        // Disable LampArray if supported, and disable beat mode
        if (support_cmd_flag & 0x02) != 0 {
            let _ = send_cc(&*dev, 0x48, 0x00, 0x00);
        }
        let _ = send_cc(&*dev, 0x31, 0x00, 0x00);

        // X870E AORUS MASTER / IT5711 13-channel layout
        let io_cover_leds = if matches!(fw_id, 0x05 | 0x0C | 0x0D) {
            16
        } else {
            1
        };
        let chipset_leds = if matches!(fw_id, 0x05 | 0x0C | 0x0D) {
            4
        } else {
            1
        };

        let (zone_meta, zones) = if is_monitor {
            (
                vec![ZoneMeta { led_idx: 0, argb_header: None, effect_disable_bit: 0x00 }],
                vec![Zone {
                    name: "Monitor".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 0,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                }],
            )
        } else {
            (
                vec![
                    ZoneMeta { led_idx: 5, argb_header: Some(HDR_D_LED1_ARGB), effect_disable_bit: 0x01 },
                    ZoneMeta { led_idx: 6, argb_header: Some(HDR_D_LED2_ARGB), effect_disable_bit: 0x02 },
                    ZoneMeta { led_idx: 7, argb_header: Some(HDR_D_LED3_ARGB), effect_disable_bit: 0x08 },
                    ZoneMeta { led_idx: 8, argb_header: Some(HDR_D_LED4_ARGB), effect_disable_bit: 0x10 },
                    ZoneMeta { led_idx: 4, argb_header: None, effect_disable_bit: 0x00 },
                    ZoneMeta { led_idx: 9, argb_header: Some(ONBOARD1_ARGB), effect_disable_bit: 0x20 },
                    ZoneMeta { led_idx: 10, argb_header: Some(ONBOARD2_ARGB), effect_disable_bit: 0x40 },
                ],
                vec![
                    Zone {
                        name: "ARGB_V2_1".into(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_count: 0,
                        leds_min: 0,
                        leds_max: 256,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                    Zone {
                        name: "ARGB_V2_2".into(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_count: 0,
                        leds_min: 0,
                        leds_max: 256,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                    Zone {
                        name: "ARGB_V2_3".into(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_count: 0,
                        leds_min: 0,
                        leds_max: 256,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                    Zone {
                        name: "ARGB_V2_4".into(),
                        zone_type: ZoneType::Linear,
                        start_idx: 0,
                        leds_count: 0,
                        leds_min: 0,
                        leds_max: 256,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                    Zone {
                        name: "LED_C".into(),
                        zone_type: ZoneType::Single,
                        start_idx: 0,
                        leds_count: 1,
                        leds_min: 1,
                        leds_max: 1,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                    Zone {
                        name: "I/O Cover".into(),
                        zone_type: if io_cover_leds > 1 { ZoneType::Linear } else { ZoneType::Single },
                        start_idx: 0,
                        leds_count: io_cover_leds,
                        leds_min: io_cover_leds,
                        leds_max: io_cover_leds,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                    Zone {
                        name: "Chipset Accent".into(),
                        zone_type: if chipset_leds > 1 { ZoneType::Linear } else { ZoneType::Single },
                        start_idx: 0,
                        leds_count: chipset_leds,
                        leds_min: chipset_leds,
                        leds_max: chipset_leds,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    },
                ],
            )
        };

        let mut state = ControllerState {
            name: display_name,
            vendor: "Gigabyte".into(),
            description: format!("IT5711/IT8297 RGB Fusion 2 USB (0x{:04X})", pid),
            version: fw_version,
            serial: String::new(),
            location,
            device_type: if is_monitor {
                DeviceType::Monitor
            } else {
                DeviceType::Motherboard
            },
            flags: ControllerFlags::LOCAL,
            modes: build_fusion2_modes(),
            active_mode: 0,
            zones,
            leds: Vec::new(),
            colors: Vec::new(),
        };
        rebuild_named_leds(&mut state);

        let ctrl = Self {
            dev,
            pid,
            dled_cal,
            zone_meta,
            state,
        };
        info!(
            "Initialized Gigabyte RGB Fusion 2 USB '{}' (FW: {}, {} LEDs)",
            ctrl.state.name,
            ctrl.state.version,
            ctrl.state.colors.len()
        );
        Ok(ctrl)
    }

    fn set_builtin_effect_disable_mask(&self, mask: u8) -> Result<()> {
        send_cc(&*self.dev, 0x32, mask, 0x00)
    }

    fn update_strip_led_counts(&self) -> Result<()> {
        let count_code = |n: u32| -> u8 {
            if n <= 32 {
                0
            } else if n <= 64 {
                1
            } else if n <= 256 {
                2
            } else if n <= 512 {
                3
            } else {
                4
            }
        };
        let c0 = count_code(self.state.zones.first().map(|z| z.leds_count).unwrap_or(0));
        let c1 = count_code(self.state.zones.get(1).map(|z| z.leds_count).unwrap_or(0));
        let c2 = count_code(self.state.zones.get(2).map(|z| z.leds_count).unwrap_or(0));
        let c3 = count_code(self.state.zones.get(3).map(|z| z.leds_count).unwrap_or(0));
        let c4 = count_code(self.state.zones.get(5).map(|z| z.leds_count).unwrap_or(0));
        let c5 = count_code(self.state.zones.get(6).map(|z| z.leds_count).unwrap_or(0));

        let mut pkt = [0u8; PKT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = 0x34;
        pkt[2] = (c1 << 4) | c0;
        pkt[3] = (c3 << 4) | c2;
        pkt[4] = (c5 << 4) | c4;
        self.dev.send_feature_report(&pkt)
    }

    fn byteorder_for_header(&self, header: u8) -> (usize, usize, usize) {
        let raw = match header {
            HDR_D_LED2_ARGB => self.dled_cal[1],
            HDR_D_LED3_ARGB => self.dled_cal[2],
            HDR_D_LED4_ARGB => self.dled_cal[3],
            ONBOARD1_ARGB => self.dled_cal[4],
            ONBOARD2_ARGB => self.dled_cal[5],
            _ => self.dled_cal[0],
        };
        let bo_r = ((raw >> 16) & 0xFF) as usize;
        let bo_g = ((raw >> 8) & 0xFF) as usize;
        let bo_b = (raw & 0xFF) as usize;
        if bo_r < 3 && bo_g < 3 && bo_b < 3 && bo_r != bo_g && bo_r != bo_b && bo_g != bo_b {
            (bo_r, bo_g, bo_b)
        } else {
            // Safe RGB fallback
            (0, 1, 2)
        }
    }

    fn send_argb_direct(&self, header: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        let (bo_r, bo_g, bo_b) = self.byteorder_for_header(header);
        // Max 19 LEDs (57 bytes) per 64-byte HID feature report
        const MAX_LEDS_PER_PKT: usize = 19;
        let mut offset_leds = 0usize;
        while offset_leds < colors.len() {
            let chunk = &colors[offset_leds..(offset_leds + MAX_LEDS_PER_PKT).min(colors.len())];
            let mut pkt = [0u8; PKT_LEN];
            pkt[0] = REPORT_ID;
            pkt[1] = header;
            LittleEndian::write_u16(&mut pkt[2..4], (offset_leds * 3) as u16);
            pkt[4] = (chunk.len() * 3) as u8;
            for (i, c) in chunk.iter().enumerate() {
                let base = 5 + i * 3;
                pkt[base + bo_r] = c.r();
                pkt[base + bo_g] = c.g();
                pkt[base + bo_b] = c.b();
            }
            self.dev.send_feature_report(&pkt)?;
            offset_leds += chunk.len();
        }
        Ok(())
    }

    fn send_led_effect(
        &self,
        led_idx: u8,
        effect_type: u8,
        color: RgbColor,
        brightness: u8,
        speed: u32,
    ) -> Result<()> {
        let mut pkt = [0u8; PKT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = if led_idx < 8 {
            0x20 + led_idx
        } else {
            0x90 + (led_idx - 8)
        };
        let zone_mask: u32 = 1u32 << led_idx;
        LittleEndian::write_u32(&mut pkt[2..6], zone_mask);
        pkt[11] = effect_type;
        pkt[12] = brightness;
        pkt[13] = 0; // min brightness
        // Color0 in BGR (0x00RRGGBB in little endian = B, G, R, 0)
        pkt[14] = color.b();
        pkt[15] = color.g();
        pkt[16] = color.r();
        pkt[17] = 0x00;

        let period: u16 = match speed {
            0 => 2000,
            1 => 1400,
            2 => 1000,
            3 => 600,
            4 => 350,
            _ => 200,
        };
        LittleEndian::write_u16(&mut pkt[22..24], period);
        LittleEndian::write_u16(&mut pkt[24..26], period);
        LittleEndian::write_u16(&mut pkt[26..28], period / 2);

        self.dev.send_feature_report(&pkt)
    }

    fn apply_effects(&self) -> Result<()> {
        if self.pid == IT5711_PID {
            send_cc(&*self.dev, 0x28, 0xFF, 0x07)
        } else {
            send_cc(&*self.dev, 0x28, 0xFF, 0x00)
        }
    }
}

impl RgbController for GigabyteFusion2UsbController {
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
            .unwrap_or(MODE_DIRECT);

        if mode_val == MODE_DIRECT {
            let mut disable_mask: u8 = 0;
            for (z_idx, meta) in self.zone_meta.iter().enumerate() {
                if let Some(zone) = self.state.zones.get(z_idx)
                    && zone.leds_count > 0
                {
                    disable_mask |= meta.effect_disable_bit;
                }
            }
            self.set_builtin_effect_disable_mask(disable_mask)?;

            let mut need_apply = false;
            for (z_idx, meta) in self.zone_meta.iter().enumerate() {
                let Some(colors) = self.state.zone_colors(z_idx) else {
                    continue;
                };
                if colors.is_empty() {
                    continue;
                }
                if let Some(hdr) = meta.argb_header {
                    self.send_argb_direct(hdr, colors)?;
                } else {
                    self.send_led_effect(meta.led_idx, EFFECT_STATIC as u8, colors[0], 100, 2)?;
                    need_apply = true;
                }
            }
            if need_apply {
                self.apply_effects()?;
            }
        } else {
            self.device_update_mode()?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        let mode_val = self
            .state
            .modes
            .get(self.state.active_mode)
            .map(|m| m.value)
            .unwrap_or(MODE_DIRECT);
        if mode_val != MODE_DIRECT {
            return self.device_update_mode();
        }
        let Some(meta) = self.zone_meta.get(zone_idx) else {
            return Ok(());
        };
        let Some(colors) = self.state.zone_colors(zone_idx) else {
            return Ok(());
        };
        if colors.is_empty() {
            return Ok(());
        }
        if let Some(hdr) = meta.argb_header {
            self.send_argb_direct(hdr, colors)?;
        } else {
            self.send_led_effect(meta.led_idx, EFFECT_STATIC as u8, colors[0], 100, 2)?;
            self.apply_effects()?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if mode.value == MODE_DIRECT {
            return self.device_update_leds();
        }
        // Enable builtin effects for all channels
        self.set_builtin_effect_disable_mask(0x00)?;
        let brightness = mode.brightness.min(100) as u8;
        let speed = mode.speed;
        for (z_idx, meta) in self.zone_meta.iter().enumerate() {
            let color = self
                .state
                .zone_colors(z_idx)
                .and_then(|c| c.first().copied())
                .unwrap_or(RgbColor::WHITE);
            self.send_led_effect(meta.led_idx, mode.value as u8, color, brightness, speed)?;
        }
        self.apply_effects()?;
        Ok(())
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        let Some(zone) = self.state.zones.get_mut(zone_idx) else {
            anyhow::bail!("zone index {} out of range", zone_idx);
        };
        if new_size < zone.leds_min || new_size > zone.leds_max {
            anyhow::bail!(
                "zone '{}' size {} out of [{}..={}]",
                zone.name,
                new_size,
                zone.leds_min,
                zone.leds_max
            );
        }
        zone.leds_count = new_size;
        rebuild_named_leds(&mut self.state);
        self.update_strip_led_counts()?;
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        send_cc(&*self.dev, 0x5E, 0x00, 0x00)
    }
}

fn send_cc(dev: &dyn HidTransport, a: u8, b: u8, c: u8) -> Result<()> {
    let mut pkt = [0u8; PKT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = a;
    pkt[2] = b;
    pkt[3] = c;
    dev.send_feature_report(&pkt)
}

fn send_cc_and_read(dev: &dyn HidTransport, a: u8, b: u8, c: u8) -> Result<[u8; PKT_LEN]> {
    send_cc(dev, a, b, c)?;
    let mut resp = [0u8; PKT_LEN];
    resp[0] = REPORT_ID;
    let _ = dev.get_feature_report(&mut resp)?;
    Ok(resp)
}

fn rebuild_named_leds(state: &mut ControllerState) {
    let mut idx = 0usize;
    let mut leds = Vec::new();
    for zone in &mut state.zones {
        zone.start_idx = idx;
        for i in 0..zone.leds_count {
            leds.push(Led {
                name: if zone.leds_count == 1 {
                    zone.name.clone()
                } else {
                    format!("{} LED {}", zone.name, i + 1)
                },
                value: idx as u32,
            });
            idx += 1;
        }
    }
    state.leds = leds;
    state.colors.resize(idx, RgbColor::BLACK);
}

fn build_fusion2_modes() -> Vec<Mode> {
    let mk = |name: &str, value: i32, flags: ModeFlags, color_mode: ModeColorMode| Mode {
        name: name.into(),
        value,
        flags,
        speed_min: 0,
        speed_max: 5,
        speed: 2,
        brightness_min: 0,
        brightness_max: 100,
        brightness: 100,
        color_mode,
        ..Default::default()
    };

    vec![
        mk("Direct", MODE_DIRECT, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk(
            "Static",
            EFFECT_STATIC,
            ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
        ),
        mk(
            "Breathing",
            EFFECT_BREATHING,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
        ),
        mk(
            "Flashing",
            EFFECT_FLASHING,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
        ),
        mk(
            "Color Cycle",
            EFFECT_COLORCYCLE,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::None,
        ),
        mk(
            "Random",
            EFFECT_RANDOM,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::None,
        ),
        mk(
            "Wave 1",
            EFFECT_WAVE1,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::None,
        ),
        mk(
            "Wave 2",
            EFFECT_WAVE2,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::None,
        ),
        mk(
            "Wave 3",
            EFFECT_WAVE3,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::None,
        ),
        mk(
            "Wave 4",
            EFFECT_WAVE4,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::None,
        ),
        mk(
            "Double Flash",
            EFFECT_DOUBLEFLASH,
            ModeFlags::HAS_SPEED | ModeFlags::HAS_PER_LED_COLOR | ModeFlags::HAS_BRIGHTNESS | ModeFlags::MANUAL_SAVE,
            ModeColorMode::PerLed,
        ),
    ]
}

/// Returns `true` if `info` matches a supported Gigabyte RGB Fusion 2 USB HID interface.
pub fn matches_gigabyte_fusion2_usb(info: &HidDeviceInfo) -> bool {
    let vid_pid_match = (info.vendor_id == IT8297_VID
        && matches!(
            info.product_id,
            IT5711_PID | IT8295_MON_PID | IT8297_PID | IT5702_PID | IT8950_PID
        ))
        || (info.vendor_id == GC_USB_VID && matches!(info.product_id, GC_0001_PID | GC_A100_PID));
    if !vid_pid_match {
        return false;
    }
    info.usage_page == 0 || (info.usage_page == 0xFF89 && info.usage == 0xCC)
}

/// HID detector for Gigabyte RGB Fusion 2 USB (`048D:5711`, `048D:8297`, `048D:8950`, `048D:5702`, `0414:A100`).
pub fn detect_gigabyte_fusion2_usb(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for info in devices {
        if !matches_gigabyte_fusion2_usb(info) {
            continue;
        }
        if !seen_paths.insert(info.path_str.clone()) {
            continue;
        }
        debug!(
            "Opening Gigabyte RGB Fusion 2 USB (0x{:04X}:0x{:04X}) at {}",
            info.vendor_id, info.product_id, info.path_str
        );
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match GigabyteFusion2UsbController::open(
                Box::new(dev),
                info.product_id,
                format!("HID: {}", info.path_str),
            ) {
                Ok(ctrl) => found.push(Box::new(ctrl)),
                Err(e) => warn!("Failed to init Gigabyte Fusion 2 USB: {e}"),
            },
            Err(e) => warn!("Failed to open Gigabyte Fusion 2 USB at {}: {e}", info.path_str),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::MockHidTransport;
    use std::ffi::CString;

    fn make_hid_info(vid: u16, pid: u16, usage_page: u16, usage: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: CString::new("/dev/hidraw0").unwrap(),
            path_str: "/dev/hidraw0".into(),
            vendor_id: vid,
            product_id: pid,
            serial_number: String::new(),
            manufacturer: "Gigabyte".into(),
            product_string: "IT5711".into(),
            interface_number: 0,
            usage_page,
            usage,
        }
    }

    #[test]
    fn detector_matches_all_5_pids() {
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x5711, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x8295, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x8297, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x5702, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x8950, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x0414, 0x0001, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x0414, 0xA100, 0xFF89, 0xCC)));
        assert!(matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x8950, 0, 0)));
        assert!(!matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x8950, 0x0001, 0x06)));
        assert!(!matches_gigabyte_fusion2_usb(&make_hid_info(0x048D, 0x1234, 0xFF89, 0xCC)));
    }

    #[test]
    fn it5711_reads_0x60_0x61_calibration_and_frames_argb_packets() {
        let mock = MockHidTransport::new();
        let mut rep60 = [0u8; 64];
        rep60[0] = REPORT_ID;
        rep60[4..8].copy_from_slice(&[1, 2, 3, 0x05]); // fw_id=0x05 -> 16+4 onboard LEDs
        rep60[11] = 0x02; // LampArray disable flag
        LittleEndian::write_u32(&mut rep60[44..48], 0x0001_0002); // D_LED1: GRB (R->1, G->0, B->2)
        LittleEndian::write_u32(&mut rep60[48..52], 0x0002_0100); // D_LED2: BGR (R->2, G->1, B->0)

        let mut rep61 = [0u8; 64];
        rep61[0] = REPORT_ID;
        LittleEndian::write_u32(&mut rep61[4..8], 0x0000_0102); // D_LED3: RGB (R->0, G->1, B->2)
        LittleEndian::write_u32(&mut rep61[8..12], 0x0001_0002);
        LittleEndian::write_u32(&mut rep61[12..16], 0x0001_0002);
        LittleEndian::write_u32(&mut rep61[16..20], 0x0001_0002);

        mock.push_feature_response(rep60);
        mock.push_feature_response(rep61);

        let mut ctrl = GigabyteFusion2UsbController::open(
            Box::new(mock.clone()),
            IT5711_PID,
            "HID: /dev/hidraw0".into(),
        )
        .unwrap();

        assert_eq!(ctrl.dled_cal[0], 0x0001_0002);
        assert_eq!(ctrl.dled_cal[1], 0x0002_0100);
        assert_eq!(ctrl.dled_cal[2], 0x0000_0102);
        assert_eq!(ctrl.state().zones[5].leds_count, 16);
        assert_eq!(ctrl.state().zones[6].leds_count, 4);

        let init_reports = mock.feature_reports_sent();
        assert_eq!(init_reports[0][1], 0x60);
        assert_eq!(init_reports[1][1], 0x61);
        assert_eq!(init_reports[2][1], 0x48);
        assert_eq!(init_reports[3][1], 0x31);
        mock.clear();

        ctrl.resize_zone(0, 2).unwrap();
        ctrl.resize_zone(1, 1).unwrap();
        ctrl.state_mut()
            .set_zone_colors(0, &[RgbColor::from_rgb(0x11, 0x22, 0x33), RgbColor::from_rgb(0x44, 0x55, 0x66)])
            .unwrap();
        ctrl.state_mut()
            .set_zone_colors(1, &[RgbColor::from_rgb(0xAA, 0xBB, 0xCC)])
            .unwrap();
        mock.clear();

        ctrl.device_update_leds().unwrap();
        let pkts = mock.feature_reports_sent();
        assert_eq!(pkts[0][1], 0x32); // disable mask
        assert_eq!(pkts[1][1], HDR_D_LED1_ARGB);
        assert_eq!(pkts[1][4], 6); // 2 LEDs * 3 bytes
        assert_eq!(&pkts[1][5..11], &[0x22, 0x11, 0x33, 0x55, 0x44, 0x66]); // GRB
        assert_eq!(pkts[2][1], HDR_D_LED2_ARGB);
        assert_eq!(&pkts[2][5..8], &[0xCC, 0xBB, 0xAA]); // BGR
        let apply = pkts.last().unwrap();
        assert_eq!(&apply[0..4], &[0xCC, 0x28, 0xFF, 0x07]);
    }

    #[test]
    fn it8297_skips_0x61_and_uses_0x28_apply() {
        let mock = MockHidTransport::new();
        let mut rep60 = [0u8; 64];
        rep60[0] = REPORT_ID;
        LittleEndian::write_u32(&mut rep60[44..48], 0x0001_0002);
        LittleEndian::write_u32(&mut rep60[48..52], 0x0001_0002);
        mock.push_feature_response(rep60);

        let mut ctrl = GigabyteFusion2UsbController::open(
            Box::new(mock.clone()),
            IT8297_PID,
            "HID: /dev/hidraw0".into(),
        )
        .unwrap();
        let init_cmds: Vec<u8> = mock.feature_reports_sent().iter().map(|p| p[1]).collect();
        assert_eq!(init_cmds, vec![0x60, 0x31]);
        mock.clear();

        ctrl.device_update_leds().unwrap();
        let apply = mock.feature_reports_sent().last().unwrap().clone();
        assert_eq!(&apply[0..4], &[0xCC, 0x28, 0xFF, 0x00]);
    }
}
