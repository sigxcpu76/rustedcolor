use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, NativeSerialPort, NativeUsbDevice,
    RgbColor, RgbController, SerialPortInfo, SerialTransport, UsbDeviceInfo, UsbTransport, Zone,
    ZoneType, enumerate_usb_serial_ports, read_dmi_board_name, read_dmi_board_vendor,
};
use tracing::warn;

// ============================================================================
// 22. JGINYUEInternalUSBV2Controller (HID + CDC Serial 1A86:E30B)
// ============================================================================

pub const JGINYUE_VID: u16 = 0x1A86;
pub const JGINYUE_V2_PID: u16 = 0xE30B;

const JGINYUE_HID_GENERAL_CMD: u8 = 0x01;
const JGINYUE_HID_DOWNLOAD_ARGB: u8 = 0x01;
const JGINYUE_HID_REQUEST_MCU_STATUS_EX: u8 = 0x0F;
const JGINYUE_HID_REQUEST_ARGB_SETTING: u8 = 0x11;
const JGINYUE_CDC_CMD_HEADER: u8 = 0x10;
const JGINYUE_CDC_FUNC_ARGB: u8 = 0x01;

pub const JGINYUE_MODE_OFF: i32 = 0x10;
pub const JGINYUE_MODE_STATIC: i32 = 0x11;
pub const JGINYUE_MODE_BREATHING: i32 = 0x12;
pub const JGINYUE_MODE_CYCLING: i32 = 0x14;
pub const JGINYUE_MODE_RANDOM: i32 = 0x15;
pub const JGINYUE_MODE_WAVE: i32 = 0x17;
pub const JGINYUE_MODE_WATER: i32 = 0x19;
pub const JGINYUE_MODE_RAINBOW: i32 = 0x1A;
pub const JGINYUE_MODE_MULTICOLOR_CYCLING: i32 = 0x1C;
pub const JGINYUE_MODE_SUNRISE: i32 = 0x1D;
pub const JGINYUE_MODE_ROTATE_STAR: i32 = 0x1E;
pub const JGINYUE_MODE_METEOR: i32 = 0x1F;
pub const JGINYUE_MODE_DIRECT: i32 = 0x20;
pub const JGINYUE_MODE_CYCLING_BREATHING: i32 = 0x21;
pub const JGINYUE_MODE_RAINING: i32 = 0x22;
pub const JGINYUE_MODE_MULTICOLOR_WATER2: i32 = 0x23;
pub const JGINYUE_MODE_MULTICOLOR_WATER1: i32 = 0x24;

#[derive(Clone, Debug, Default)]
struct JginyueZoneConfig {
    area_id: u8,
    max_led_numbers: u8,
    mode_active: u8,
    user_led_numbers: u8,
    color_num: u8,
    direction: u8,
    speed: u8,
    brightness: u8,
    color_array: [[u8; 3]; 8],
}

pub struct JGINYUEInternalUSBV2Controller {
    hid: Box<dyn HidTransport>,
    serial: Option<Box<dyn SerialTransport>>,
    zone_configs: Vec<JginyueZoneConfig>,
    state: ControllerState,
}

impl JGINYUEInternalUSBV2Controller {
    pub fn with_transports(
        hid: Box<dyn HidTransport>,
        serial: Option<Box<dyn SerialTransport>>,
        path: &str,
        board_name: &str,
    ) -> Self {
        let mut zone_configs = Vec::new();
        let mut init_buf = [0u8; 64];
        init_buf[0] = JGINYUE_HID_GENERAL_CMD;
        init_buf[1] = JGINYUE_HID_REQUEST_MCU_STATUS_EX;

        if hid.write(&init_buf).is_ok() {
            let mut resp = [0u8; 64];
            if let Ok(n) = hid.read_timeout(&mut resp, 1000)
                && n > 0
                && resp[1] == JGINYUE_HID_REQUEST_MCU_STATUS_EX
            {
                let zone_info = resp[4];
                for i in 0..8u8 {
                    if (zone_info & (1 << i)) != 0 {
                        let area_id = 1u8 << i;
                        let max_leds = resp[5 + i as usize];
                        let mut cfg = JginyueZoneConfig {
                            area_id,
                            max_led_numbers: max_leds,
                            ..Default::default()
                        };
                        Self::init_zone(&*hid, &mut cfg);
                        zone_configs.push(cfg);
                    }
                }
            }
        }

        let mut zones = Vec::with_capacity(zone_configs.len());
        let mut leds = Vec::new();
        let mut global_idx = 0u32;

        for cfg in &zone_configs {
            let zname = match cfg.area_id {
                0x01 => "ARGB Strip Header 1".to_string(),
                0x02 => "ARGB Strip Header 2".to_string(),
                0x04 => "ARGB Fan Header 1".to_string(),
                0x08 => "ARGB Fan Header 2".to_string(),
                0x10 => "ARGB Fan Header 3".to_string(),
                0x20 => "ARGB Fan Header 4".to_string(),
                0x40 => "ARGB Fan Header 5".to_string(),
                other => format!("ARGB Zone 0x{other:02X}"),
            };
            let count = cfg.user_led_numbers.min(cfg.max_led_numbers) as u32;
            for l in 0..count {
                leds.push(Led {
                    name: format!("{zname} LED {l}"),
                    value: global_idx,
                });
                global_idx += 1;
            }
            zones.push(Zone {
                name: zname,
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: count,
                leds_min: 0,
                leds_max: cfg.max_led_numbers as u32,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
        }

        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: JGINYUE_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Off".into(),
                value: JGINYUE_MODE_OFF,
                ..Default::default()
            },
            Mode {
                name: "Static".into(),
                value: JGINYUE_MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: JGINYUE_MODE_BREATHING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Cycling".into(),
                value: JGINYUE_MODE_CYCLING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Random".into(),
                value: JGINYUE_MODE_RANDOM,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: JGINYUE_MODE_WAVE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Water".into(),
                value: JGINYUE_MODE_WATER,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: JGINYUE_MODE_RAINBOW,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Multicolor CYCLING".into(),
                value: JGINYUE_MODE_MULTICOLOR_CYCLING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Sunrise".into(),
                value: JGINYUE_MODE_SUNRISE,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Rotate Star".into(),
                value: JGINYUE_MODE_ROTATE_STAR,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Meteor".into(),
                value: JGINYUE_MODE_METEOR,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Cycling Breathing".into(),
                value: JGINYUE_MODE_CYCLING_BREATHING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_BRIGHTNESS,
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                ..Default::default()
            },
            Mode {
                name: "Raining".into(),
                value: JGINYUE_MODE_RAINING,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 8,
                colors: vec![RgbColor::BLACK; 8],
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Multicolor Water 1".into(),
                value: JGINYUE_MODE_MULTICOLOR_WATER1,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
            Mode {
                name: "Multicolor Water 2".into(),
                value: JGINYUE_MODE_MULTICOLOR_WATER2,
                flags: ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_DIRECTION_LR,
                speed_min: 0,
                speed_max: 0xFF,
                speed: 0x80,
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                direction: ModeDirection::Left,
                ..Default::default()
            },
        ];

        let name = if board_name.is_empty() {
            "JGINYUE Internal USB Controller V2".to_string()
        } else {
            format!("JGINYUE {board_name} Internal USB Controller V2")
        };

        let mut state = ControllerState {
            name,
            vendor: "JGINYUE".into(),
            description: "JGINYUE Internal USB Controller V2".into(),
            version: String::new(),
            serial: String::new(),
            location: format!("HID: {path}"),
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        Self {
            hid,
            serial,
            zone_configs,
            state,
        }
    }

    fn init_zone(hid: &dyn HidTransport, cfg: &mut JginyueZoneConfig) {
        let mut req = [0u8; 64];
        req[0] = JGINYUE_HID_GENERAL_CMD;
        req[1] = JGINYUE_HID_REQUEST_ARGB_SETTING;
        req[2] = cfg.area_id;
        if hid.write(&req).is_err() {
            return;
        }
        let mut resp = [0u8; 64];
        let Ok(n) = hid.read_timeout(&mut resp, 1000) else {
            return;
        };
        if n < 8 || resp[1] != JGINYUE_HID_REQUEST_ARGB_SETTING || resp[2] != cfg.area_id {
            return;
        }
        cfg.mode_active = resp[3];
        cfg.user_led_numbers = resp[4];
        cfg.color_num = (resp[5] & 0x0F).min(8);
        cfg.direction = (resp[5] & 0x10) >> 4;
        cfg.speed = resp[6];
        cfg.brightness = resp[7];
        for i in 0..(cfg.color_num as usize) {
            let base = 8 + i * 3;
            if base + 2 < resp.len() {
                cfg.color_array[i] = [resp[base], resp[base + 1], resp[base + 2]];
            }
        }
    }

    fn write_zone_mode(
        &self,
        area: u8,
        mode: u8,
        num_led: u8,
        colors: &[RgbColor],
        speed: u8,
        brightness: u8,
        direction: u8,
    ) -> Result<()> {
        let num_color = colors.len().min(8);
        let mut buf = [0u8; 64];
        buf[0] = JGINYUE_HID_GENERAL_CMD;
        buf[1] = JGINYUE_HID_DOWNLOAD_ARGB;
        buf[2] = area;
        buf[3] = mode;
        buf[4] = num_led;
        buf[5] = ((num_color as u8) & 0x0F) | ((direction & 0x01) << 4);
        buf[6] = speed;
        buf[7] = brightness;
        for (i, &c) in colors.iter().take(num_color).enumerate() {
            buf[8 + i * 3] = c.r();
            buf[9 + i * 3] = c.g();
            buf[10 + i * 3] = c.b();
        }
        self.hid.write(&buf)?;
        Ok(())
    }

    fn direct_led_control(&mut self, colors: &[RgbColor], num_leds: u8, area: u8) -> Result<()> {
        let Some(serial) = self.serial.as_mut() else {
            warn!("[JGINYUEInternalUSBV2Controller] Direct mode requires CDC serial port");
            return Ok(());
        };
        let n = num_leds.min(colors.len() as u8) as usize;
        let mut tx_len = 10 + n * 3;
        if tx_len % 64 == 0 {
            tx_len += 2;
        }
        let mut cdc_buf = vec![0u8; tx_len.max(10)];
        cdc_buf[0] = JGINYUE_CDC_CMD_HEADER;
        cdc_buf[1] = JGINYUE_CDC_FUNC_ARGB;
        cdc_buf[2] = area;
        cdc_buf[3] = 0x20;
        cdc_buf[4] = n as u8;
        for (i, &c) in colors.iter().take(n).enumerate() {
            cdc_buf[8 + i * 3] = c.r();
            cdc_buf[9 + i * 3] = c.g();
            cdc_buf[10 + i * 3] = c.b();
        }
        serial.write(&cdc_buf[..tx_len])?;
        Ok(())
    }
}

impl RgbController for JGINYUEInternalUSBV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        if mode_val != JGINYUE_MODE_DIRECT {
            return Ok(());
        }
        let zones_info: Vec<(usize, u32)> = self
            .state
            .zones
            .iter()
            .map(|z| (z.start_idx, z.leds_count))
            .collect();
        let all_colors = self.state.colors.clone();
        let areas: Vec<u8> = self.zone_configs.iter().map(|c| c.area_id).collect();
        for (idx, (start, count)) in zones_info.into_iter().enumerate() {
            if let Some(&area) = areas.get(idx)
                && count > 0
            {
                let start_usize = start;
                let end_usize = (start_usize + count as usize).min(all_colors.len());
                let slice = &all_colors[start_usize..end_usize];
                self.direct_led_control(slice, count as u8, area)?;
            }
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        let mode_val = self.state.modes[self.state.active_mode].value;
        if mode_val != JGINYUE_MODE_DIRECT {
            return Ok(());
        }
        let Some(z) = self.state.zones.get(zone) else {
            return Ok(());
        };
        let Some(cfg) = self.zone_configs.get(zone) else {
            return Ok(());
        };
        if z.leds_count == 0 {
            return Ok(());
        }
        let start = z.start_idx;
        let end = (start + z.leds_count as usize).min(self.state.colors.len());
        let colors = self.state.colors[start..end].to_vec();
        let count = z.leds_count as u8;
        let area = cfg.area_id;
        self.direct_led_control(&colors, count, area)
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.device_update_leds()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        let mode_val = mode.value as u8;
        let speed = mode.speed as u8;
        let brightness = mode.brightness as u8;
        let direction = if mode.direction == ModeDirection::Right {
            1
        } else {
            0
        };
        let colors = mode.colors.clone();
        for idx in 0..self.zone_configs.len() {
            let area = self.zone_configs[idx].area_id;
            let count = self
                .state
                .zones
                .get(idx)
                .map(|z| z.leds_count as u8)
                .unwrap_or(0);
            self.write_zone_mode(area, mode_val, count, &colors, speed, brightness, direction)?;
        }
        Ok(())
    }

    fn resize_zone(&mut self, zone: usize, new_size: u32) -> Result<()> {
        if let Some(z) = self.state.zones.get(zone) {
            let clamped = new_size.min(z.leds_max);
            self.state.zones[zone].leds_count = clamped;
            self.state.setup_colors();
            if let Some(cfg) = self.zone_configs.get_mut(zone) {
                cfg.user_led_numbers = clamped as u8;
            }
            let _ = self.device_update_mode();
        }
        Ok(())
    }
}

pub fn detect_jginyue_internal_usb_v2(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let vendor = read_dmi_board_vendor();
    if !vendor.to_ascii_uppercase().contains("JGINYUE") {
        return Vec::new();
    }
    let serial_ports: Vec<SerialPortInfo> = enumerate_usb_serial_ports()
        .into_iter()
        .filter(|p| p.vendor_id == Some(JGINYUE_VID) && p.product_id == Some(JGINYUE_V2_PID))
        .collect();
    let board_name = read_dmi_board_name();
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in devices {
        if info.vendor_id == JGINYUE_VID
            && info.product_id == JGINYUE_V2_PID
            && info.interface_number == 0
            && info.usage_page == 0xFF00
            && info.usage == 1
        {
            let Ok(hid) = NativeHidDevice::open_path(api, &info.path) else {
                continue;
            };
            let serial: Option<Box<dyn SerialTransport>> = serial_ports
                .first()
                .and_then(|sp| NativeSerialPort::open_baud(&sp.port_path, 115_200).ok())
                .map(|s| Box::new(s) as Box<dyn SerialTransport>);
            let path = &info.path_str;
            let ctrl = JGINYUEInternalUSBV2Controller::with_transports(
                Box::new(hid),
                serial,
                path,
                &board_name,
            );
            if !ctrl.zone_configs.is_empty() {
                out.push(Box::new(ctrl));
            }
        }
    }
    out
}

// ============================================================================
// 23. HYTEMousematController (HYTE CNVS - LibUSB or Serial 3402:0B00 / 0B01)
// ============================================================================

pub const HYTE_MOUSEMAT_VID: u16 = 0x3402;
pub const HYTE_CNVS_HW_VER_1_PID: u16 = 0x0B00;
pub const HYTE_CNVS_HW_VER_2_PID: u16 = 0x0B01;

const HYTE_CNVS_EP_OUT: u8 = 0x01;
const HYTE_CNVS_LED_COUNT: usize = 50;
const HYTE_CNVS_BAUD: u32 = 2_000_000;

enum HyteMousematTransport {
    Usb(Box<dyn UsbTransport>),
    Serial(Box<dyn SerialTransport>),
}

pub struct HYTEMousematController {
    transport: HyteMousematTransport,
    state: ControllerState,
}

impl HYTEMousematController {
    pub fn with_usb(mut usb: Box<dyn UsbTransport>, location: &str) -> Self {
        let _ = usb.set_auto_detach_kernel_driver(true);
        let _ = usb.claim_interface(0);
        Self::new_inner(HyteMousematTransport::Usb(usb), location)
    }

    pub fn with_serial(serial: Box<dyn SerialTransport>, location: &str) -> Self {
        Self::new_inner(HyteMousematTransport::Serial(serial), location)
    }

    fn new_inner(transport: HyteMousematTransport, location: &str) -> Self {
        let mut leds = Vec::with_capacity(HYTE_CNVS_LED_COUNT);
        for i in 0..HYTE_CNVS_LED_COUNT {
            leds.push(Led {
                name: format!("Mousemat LED {i}"),
                value: i as u32,
            });
        }
        let zones = vec![Zone {
            name: "Mousemat".into(),
            zone_type: ZoneType::Linear,
            start_idx: 0,
            leds_count: HYTE_CNVS_LED_COUNT as u32,
            leds_min: HYTE_CNVS_LED_COUNT as u32,
            leds_max: HYTE_CNVS_LED_COUNT as u32,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        let modes = vec![Mode {
            name: "Direct".into(),
            value: 0x00,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: "HYTE CNVS".into(),
            vendor: "HYTE".into(),
            description: "HYTE CNVS".into(),
            version: String::new(),
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::Mousemat,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        let mut ctrl = Self { transport, state };
        let _ = ctrl.send_firmware_animation_control(false);
        ctrl
    }

    fn write_packet(&mut self, data: &[u8]) -> Result<()> {
        match &mut self.transport {
            HyteMousematTransport::Usb(usb) => {
                usb.bulk_write(HYTE_CNVS_EP_OUT, data, 100)?;
            }
            HyteMousematTransport::Serial(serial) => {
                serial.write(data)?;
            }
        }
        Ok(())
    }

    pub fn send_firmware_animation_control(&mut self, enabled: bool) -> Result<()> {
        let pkt = [0xFF, 0xDC, 0x05, if enabled { 0x01 } else { 0x00 }];
        self.write_packet(&pkt)
    }

    fn send_streaming(&mut self, colors: &[RgbColor]) -> Result<()> {
        let mut buf = [0u8; 157];
        buf[0] = 0xFF;
        buf[1] = 0xEE;
        buf[2] = 0x02;
        buf[3] = 0x01;
        buf[4] = 0x00;
        buf[5] = HYTE_CNVS_LED_COUNT as u8;
        buf[6] = 0x00;
        for i in 0..HYTE_CNVS_LED_COUNT {
            let c = colors.get(i).copied().unwrap_or(RgbColor::BLACK);
            let base = 7 + i * 3;
            buf[base] = ((72u16 * c.g() as u16) / 100) as u8;
            buf[base + 1] = ((72u16 * c.r() as u16) / 100) as u8;
            buf[base + 2] = ((72u16 * c.b() as u16) / 100) as u8;
        }
        self.write_packet(&buf)
    }
}

impl Drop for HYTEMousematController {
    fn drop(&mut self) {
        let _ = self.send_firmware_animation_control(true);
    }
}

impl RgbController for HYTEMousematController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let colors = self.state.colors.clone();
        self.send_streaming(&colors)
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

#[allow(dead_code)]
pub fn detect_hyte_mousemat_usb(usb_devices: &[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in usb_devices {
        if info.vendor_id == HYTE_MOUSEMAT_VID
            && (info.product_id == HYTE_CNVS_HW_VER_1_PID
                || info.product_id == HYTE_CNVS_HW_VER_2_PID)
        {
            if let Ok(dev) = NativeUsbDevice::open_info(info) {
                let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
                out.push(Box::new(HYTEMousematController::with_usb(
                    Box::new(dev),
                    &loc,
                )));
            }
        }
    }
    out
}

#[allow(dead_code)]
pub fn detect_hyte_mousemat_serial(serial_ports: &[SerialPortInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for port in serial_ports {
        if port.vendor_id == Some(HYTE_MOUSEMAT_VID)
            && (port.product_id == Some(HYTE_CNVS_HW_VER_1_PID)
                || port.product_id == Some(HYTE_CNVS_HW_VER_2_PID))
        {
            if let Ok(serial) = NativeSerialPort::open_baud(&port.port_path, HYTE_CNVS_BAUD) {
                let loc = format!("Serial: {}", port.port_path);
                out.push(Box::new(HYTEMousematController::with_serial(
                    Box::new(serial),
                    &loc,
                )));
            }
        }
    }
    out
}
