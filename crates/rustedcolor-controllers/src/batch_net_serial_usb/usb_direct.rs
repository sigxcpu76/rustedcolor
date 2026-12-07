use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, MatrixMap, Mode, ModeColorMode, ModeFlags,
    NativeUsbDevice, RgbColor, RgbController, UsbDeviceInfo, UsbTransport, Zone, ZoneType,
};

// ============================================================================
// 24. AMBXController (Philips amBX - LibUSB 0471:083F)
// ============================================================================

pub const AMBX_VID: u16 = 0x0471;
pub const AMBX_PID: u16 = 0x083F;

const AMBX_EP_OUT: u8 = 0x02;

pub struct AMBXController {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl AMBXController {
    pub fn with_usb(mut usb: Box<dyn UsbTransport>, location: &str) -> Self {
        let _ = usb.set_auto_detach_kernel_driver(true);
        let _ = usb.claim_interface(0);

        let leds = vec![
            Led {
                name: "Left".into(),
                value: 0x0B,
            },
            Led {
                name: "Right".into(),
                value: 0x1B,
            },
            Led {
                name: "Wall Left".into(),
                value: 0x2B,
            },
            Led {
                name: "Wall Center".into(),
                value: 0x3B,
            },
            Led {
                name: "Wall Right".into(),
                value: 0x4B,
            },
        ];
        let zones = vec![
            Zone {
                name: "Side Lights".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 2,
                leds_min: 2,
                leds_max: 2,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Wallwasher".into(),
                zone_type: ZoneType::Linear,
                start_idx: 2,
                leds_count: 3,
                leds_min: 3,
                leds_max: 3,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            },
        ];
        let modes = vec![Mode {
            name: "Direct".into(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: "Philips amBX".into(),
            vendor: "Philips".into(),
            description: "Philips amBX Device".into(),
            version: String::new(),
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::Accessory,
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

    fn set_led_packet(&mut self, led_id: u8, color: RgbColor) -> Result<()> {
        let pkt = [0xA1, led_id, 0x03, color.r(), color.g(), color.b()];
        self.usb.interrupt_write(AMBX_EP_OUT, &pkt, 100)?;
        Ok(())
    }
}

impl RgbController for AMBXController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let pairs: Vec<(u8, RgbColor)> = self
            .state
            .leds
            .iter()
            .zip(self.state.colors.iter())
            .map(|(l, &c)| (l.value as u8, c))
            .collect();
        for (id, color) in pairs {
            self.set_led_packet(id, color)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone: usize) -> Result<()> {
        let Some(z) = self.state.zones.get(zone) else {
            return Ok(());
        };
        let start = z.start_idx;
        let end = (start + z.leds_count as usize).min(self.state.colors.len());
        let pairs: Vec<(u8, RgbColor)> = (start..end)
            .map(|i| (self.state.leds[i].value as u8, self.state.colors[i]))
            .collect();
        for (id, color) in pairs {
            self.set_led_packet(id, color)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led: usize) -> Result<()> {
        if let (Some(l), Some(&c)) = (self.state.leds.get(led), self.state.colors.get(led)) {
            let id = l.value as u8;
            self.set_led_packet(id, c)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_ambx(usb_devices: &[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in usb_devices {
        if info.vendor_id == AMBX_VID && info.product_id == AMBX_PID {
            if let Ok(dev) = NativeUsbDevice::open_info(info) {
                let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
                out.push(Box::new(AMBXController::with_usb(Box::new(dev), &loc)));
            }
        }
    }
    out
}

// ============================================================================
// 25. CorsairHydro2Controller (Corsair H100i v2 - LibUSB 1B1C:0C09)
// ============================================================================

pub const CORSAIR_HYDRO_VID: u16 = 0x1B1C;
pub const CORSAIR_H100I_V2_PID: u16 = 0x0C09;

pub struct CorsairHydro2Controller {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl CorsairHydro2Controller {
    pub fn with_usb(mut usb: Box<dyn UsbTransport>, name: &str, location: &str) -> Self {
        let _ = usb.set_auto_detach_kernel_driver(true);
        let _ = usb.claim_interface(0);
        Self::send_init_on(&mut *usb);

        let leds = vec![Led {
            name: "Pump LED".into(),
            value: 0,
        }];
        let zones = vec![Zone {
            name: "Pump Zone".into(),
            zone_type: ZoneType::Single,
            start_idx: 0,
            leds_count: 1,
            leds_min: 1,
            leds_max: 1,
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
            name: name.to_string(),
            vendor: "Corsair".into(),
            description: "Corsair Hydro 2 Device".into(),
            version: String::new(),
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::Cooler,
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

    fn send_init_on(usb: &mut dyn UsbTransport) {
        let _ = usb.reset_device();
        let _ = usb.control_write(0x40, 0x00, 0xFFFF, 0x0000, &[], 0);
        let _ = usb.control_write(0x40, 0x02, 0x0002, 0x0000, &[], 0);
        let _ = usb.control_write(0x40, 0x01, 0x0002, 0x0000, &[], 0);
        let _ = usb.control_write(0x40, 0x04, 0x0002, 0x0000, &[], 0);
    }

    fn set_led(&mut self, color: RgbColor) -> Result<()> {
        let r = color.r();
        let g = color.g();
        let b = color.b();
        let led_enable = if r == 0 && g == 0 && b == 0 { 0x00 } else { 0x01 };
        let pkt: [u8; 19] = [
            0x10, r, g, b, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x0A, 0x05, led_enable,
            0x00, 0x00, 0x00, 0x00, 0x01,
        ];
        self.usb.bulk_write(0x02, &pkt, 1000)?;
        let mut resp = [0u8; 32];
        let n = self.usb.bulk_read(0x82, &mut resp, 1000).unwrap_or(0);
        if n != 32 {
            Self::send_init_on(&mut *self.usb);
        }
        Ok(())
    }
}

impl RgbController for CorsairHydro2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        self.set_led(c)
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

pub fn detect_corsair_hydro2(usb_devices: &[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in usb_devices {
        if info.vendor_id == CORSAIR_HYDRO_VID && info.product_id == CORSAIR_H100I_V2_PID {
            if let Ok(dev) = NativeUsbDevice::open_info(info) {
                let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
                out.push(Box::new(CorsairHydro2Controller::with_usb(
                    Box::new(dev),
                    "Corsair H100i v2",
                    &loc,
                )));
            }
        }
    }
    out
}

// ============================================================================
// 26. CorsairHydroController (H100i/H115i/H150i PRO RGB - LibUSB)
// ============================================================================

pub const CORSAIR_H150I_PRO_PID: u16 = 0x0C12;
pub const CORSAIR_H115I_PRO_PID: u16 = 0x0C13;
pub const CORSAIR_H100I_PRO_PID: u16 = 0x0C15;

pub const CORSAIR_HYDRO_MODE_DIRECT: i32 = 0;
pub const CORSAIR_HYDRO_MODE_BLINKING: i32 = 1;
pub const CORSAIR_HYDRO_MODE_COLOR_SHIFT: i32 = 2;
pub const CORSAIR_HYDRO_MODE_PULSING: i32 = 3;

const CORSAIR_HYDRO_EP_OUT: u8 = 0x01;
const CORSAIR_HYDRO_EP_IN: u8 = 0x81;

pub struct CorsairHydroController {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl CorsairHydroController {
    pub fn with_usb(mut usb: Box<dyn UsbTransport>, name: &str, location: &str) -> Self {
        let _ = usb.set_auto_detach_kernel_driver(true);
        let _ = usb.claim_interface(0);
        let _ = usb.control_write(0x40, 0x00, 0xFFFF, 0x0000, &[], 0);
        let _ = usb.control_write(0x40, 0x02, 0x0002, 0x0000, &[], 0);

        let version = Self::read_firmware_version(&mut *usb).unwrap_or_default();

        let leds = vec![Led {
            name: "Pump LED".into(),
            value: 0,
        }];
        let zones = vec![Zone {
            name: "Pump Zone".into(),
            zone_type: ZoneType::Single,
            start_idx: 0,
            leds_count: 1,
            leds_min: 1,
            leds_max: 1,
            matrix_map: None,
            segments: Vec::new(),
            flags: 0,
        }];
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: CORSAIR_HYDRO_MODE_DIRECT,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Blinking".into(),
                value: CORSAIR_HYDRO_MODE_BLINKING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0x0F,
                speed_max: 0x05,
                speed: 0x0A,
                colors_min: 2,
                colors_max: 2,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Color Shift".into(),
                value: CORSAIR_HYDRO_MODE_COLOR_SHIFT,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0x46,
                speed_max: 0x0F,
                speed: 0x28,
                colors_min: 2,
                colors_max: 2,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
            Mode {
                name: "Pulsing".into(),
                value: CORSAIR_HYDRO_MODE_PULSING,
                flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                speed_min: 0x50,
                speed_max: 0x1E,
                speed: 0x37,
                colors_min: 2,
                colors_max: 2,
                color_mode: ModeColorMode::ModeSpecific,
                colors: vec![RgbColor::BLACK; 2],
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Corsair".into(),
            description: "Corsair Hydro Device".into(),
            version,
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::Cooler,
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

    fn read_firmware_version(usb: &mut dyn UsbTransport) -> Option<String> {
        usb.bulk_write(CORSAIR_HYDRO_EP_OUT, &[0xAA], 1000).ok()?;
        let mut buf = [0u8; 7];
        let n = usb.bulk_read(CORSAIR_HYDRO_EP_IN, &mut buf, 1000).ok()?;
        if n == 7 {
            Some(format!("{}.{}.{}.{}", buf[3], buf[4], buf[5], buf[6]))
        } else {
            None
        }
    }

    fn send_colors(&mut self, colors: &[RgbColor]) -> Result<()> {
        let mut buf = [0u8; 32];
        buf[0] = 0x56;
        let send_len = if colors.len() <= 1 {
            let c = colors.first().copied().unwrap_or(RgbColor::BLACK);
            buf[1] = 2;
            buf[2] = c.r();
            buf[3] = c.g();
            buf[4] = c.b();
            buf[5] = c.r();
            buf[6] = c.g();
            buf[7] = c.b();
            8
        } else {
            let count = colors.len().min(8);
            buf[1] = count as u8;
            for (i, &c) in colors.iter().take(count).enumerate() {
                buf[2 + i * 3] = c.r();
                buf[3 + i * 3] = c.g();
                buf[4 + i * 3] = c.b();
            }
            2 + count * 3
        };
        self.usb
            .bulk_write(CORSAIR_HYDRO_EP_OUT, &buf[..send_len], 1000)?;
        let mut ack = [0u8; 3];
        let _ = self.usb.bulk_read(CORSAIR_HYDRO_EP_IN, &mut ack, 1000);
        Ok(())
    }

    fn send_speed(&mut self, speed: u8) -> Result<()> {
        self.usb
            .bulk_write(CORSAIR_HYDRO_EP_OUT, &[0x53, speed], 1000)?;
        let mut ack = [0u8; 3];
        let _ = self.usb.bulk_read(CORSAIR_HYDRO_EP_IN, &mut ack, 1000);
        Ok(())
    }

    fn send_apply(&mut self, cmd: u8) -> Result<()> {
        self.usb
            .bulk_write(CORSAIR_HYDRO_EP_OUT, &[cmd, 0x01], 1000)?;
        let mut ack = [0u8; 3];
        let _ = self.usb.bulk_read(CORSAIR_HYDRO_EP_IN, &mut ack, 1000);
        Ok(())
    }
}

impl RgbController for CorsairHydroController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = &self.state.modes[self.state.active_mode];
        match mode.value {
            CORSAIR_HYDRO_MODE_DIRECT => {
                let c = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
                self.send_colors(&[c])?;
                self.send_apply(0x55)?;
            }
            CORSAIR_HYDRO_MODE_BLINKING => {
                let colors = mode.colors.clone();
                let speed = mode.speed as u8;
                self.send_colors(&colors)?;
                self.send_speed(speed)?;
                self.send_apply(0x58)?;
            }
            CORSAIR_HYDRO_MODE_COLOR_SHIFT => {
                let colors = mode.colors.clone();
                let speed = mode.speed as u8;
                self.send_colors(&colors)?;
                self.send_speed(speed)?;
                self.send_apply(0x55)?;
            }
            CORSAIR_HYDRO_MODE_PULSING => {
                let colors = mode.colors.clone();
                let speed = mode.speed as u8;
                self.send_colors(&colors)?;
                self.send_speed(speed)?;
                self.send_apply(0x52)?;
            }
            _ => {}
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

pub fn detect_corsair_hydro(usb_devices: &[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in usb_devices {
        if info.vendor_id != CORSAIR_HYDRO_VID {
            continue;
        }
        let name = match info.product_id {
            CORSAIR_H150I_PRO_PID => "Corsair H150i PRO RGB",
            CORSAIR_H115I_PRO_PID => "Corsair H115i PRO RGB",
            CORSAIR_H100I_PRO_PID => "Corsair H100i PRO RGB",
            _ => continue,
        };
        if let Ok(dev) = NativeUsbDevice::open_info(info) {
            let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
            out.push(Box::new(CorsairHydroController::with_usb(
                Box::new(dev),
                name,
                &loc,
            )));
        }
    }
    out
}

// ============================================================================
// 27. ThrustmasterSolController (LibUSB 044F:0420..042A)
// ============================================================================

pub const THRUSTMASTER_VID: u16 = 0x044F;
pub const TM_F16_RIGHT_PID: u16 = 0x0420;
pub const TM_F18_RIGHT_PID: u16 = 0x0421;
pub const TM_SOL_R_RIGHT_PID: u16 = 0x0422;
pub const TM_F16_LEFT_PID: u16 = 0x0428;
pub const TM_F18_LEFT_PID: u16 = 0x0429;
pub const TM_SOL_R_LEFT_PID: u16 = 0x042A;

const TM_SOL_IFACE: u8 = 1;
const TM_SOL_EP_OUT: u8 = 0x02;
const TM_SOL_EP_IN: u8 = 0x82;
const TM_SOL_PACKET_SIZE: usize = 64;
const TM_SOL_MAX_BASE_ENTRIES: usize = 15;
const NA: u32 = u32::MAX;

pub struct ThrustmasterSolController {
    usb: Box<dyn UsbTransport>,
    state: ControllerState,
}

impl ThrustmasterSolController {
    pub fn with_usb(mut usb: Box<dyn UsbTransport>, name: &str, location: &str) -> Self {
        let _ = usb.set_auto_detach_kernel_driver(true);
        let _ = usb.claim_interface(TM_SOL_IFACE);

        #[rustfmt::skip]
        let base_ring_map: Vec<u32> = vec![
            NA, 7, 0, 1, NA,
             6, NA, NA, NA, 2,
            NA, 5, 4, 3, NA,
        ];

        let zones = vec![
            Zone {
                name: "Thumbstick".into(),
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
                name: "TM Logo".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 1,
                leds_count: 4,
                leds_min: 4,
                leds_max: 4,
                matrix_map: Some(MatrixMap {
                    width: 2,
                    height: 2,
                    map: vec![0, 3, 1, 2],
                }),
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Left Buttons".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 5,
                leds_count: 4,
                leds_min: 4,
                leds_max: 4,
                matrix_map: Some(MatrixMap {
                    width: 2,
                    height: 2,
                    map: vec![0, 1, 2, 3],
                }),
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Base Ring".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 9,
                leds_count: 8,
                leds_min: 8,
                leds_max: 8,
                matrix_map: Some(MatrixMap {
                    width: 5,
                    height: 3,
                    map: base_ring_map,
                }),
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Right Buttons".into(),
                zone_type: ZoneType::Matrix,
                start_idx: 17,
                leds_count: 4,
                leds_min: 4,
                leds_max: 4,
                matrix_map: Some(MatrixMap {
                    width: 2,
                    height: 2,
                    map: vec![0, 1, 2, 3],
                }),
                segments: Vec::new(),
                flags: 0,
            },
        ];

        let led_defs: &[(&str, u32)] = &[
            ("Thumbstick", 0x100),
            ("TM Logo Top Left", 0x01),
            ("TM Logo Bottom Left", 0x02),
            ("TM Logo Bottom Right", 0x03),
            ("TM Logo Top Right", 0x00),
            ("Left Button 1", 0x11),
            ("Left Button 2", 0x10),
            ("Left Button 3", 0x12),
            ("Left Button 4", 0x13),
            ("Base Ring Top", 0x04),
            ("Base Ring Top Right", 0x05),
            ("Base Ring Right", 0x06),
            ("Base Ring Bottom Right", 0x0B),
            ("Base Ring Bottom", 0x0C),
            ("Base Ring Bottom Left", 0x0D),
            ("Base Ring Left", 0x0E),
            ("Base Ring Top Left", 0x0F),
            ("Right Button 1", 0x07),
            ("Right Button 2", 0x08),
            ("Right Button 3", 0x0A),
            ("Right Button 4", 0x09),
        ];

        let leds: Vec<Led> = led_defs
            .iter()
            .map(|(n, v)| Led {
                name: (*n).to_string(),
                value: *v,
            })
            .collect();

        let modes = vec![Mode {
            name: "Direct".into(),
            value: 0,
            flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        }];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "Thrustmaster".into(),
            description: "Thrustmaster Sol-R Device".into(),
            version: String::new(),
            serial: String::new(),
            location: location.to_string(),
            device_type: DeviceType::Gamepad,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones,
            leds,
            colors: Vec::new(),
        };
        state.setup_colors();

        let mut ctrl = Self { usb, state };
        ctrl.read_colors();
        ctrl
    }

    fn read_colors(&mut self) {
        let mut start = 0u8;
        for _page in 0..4 {
            let mut req = [0u8; TM_SOL_PACKET_SIZE];
            req[0] = 0x02;
            req[1] = 0x00;
            req[2] = start;
            if self.usb.interrupt_write(TM_SOL_EP_OUT, &req, 1000).is_err() {
                break;
            }
            let mut resp = [0u8; TM_SOL_PACKET_SIZE];
            let Ok(n) = self.usb.interrupt_read(TM_SOL_EP_IN, &mut resp, 1000) else {
                break;
            };
            if n < 4 || resp[0] != 0x02 {
                break;
            }
            let count = (resp[2] & 0x0F) as usize;
            if count == 0 {
                break;
            }
            let mut last = start;
            for i in 0..count {
                let base = 4 + i * 4;
                if base + 3 >= n {
                    break;
                }
                let zid = resp[base] as u32;
                let color = RgbColor::from_rgb(resp[base + 1], resp[base + 2], resp[base + 3]);
                for (idx, led) in self.state.leds.iter().enumerate() {
                    if led.value == zid {
                        self.state.colors[idx] = color;
                    }
                }
                last = resp[base];
            }
            start = last.wrapping_add(1);
            if count < 14 || start > 0x20 {
                break;
            }
        }

        let mut grip_req = [0u8; TM_SOL_PACKET_SIZE];
        grip_req[0] = 0x02;
        grip_req[1] = 0x80;
        if self
            .usb
            .interrupt_write(TM_SOL_EP_OUT, &grip_req, 1000)
            .is_ok()
        {
            let mut resp = [0u8; TM_SOL_PACKET_SIZE];
            if let Ok(n) = self.usb.interrupt_read(TM_SOL_EP_IN, &mut resp, 1000)
                && n >= 8
                && resp[0] == 0x02
                && resp[1] == 0x80
            {
                let zid = (resp[4] as u32) | 0x100;
                let color = RgbColor::from_rgb(resp[5], resp[6], resp[7]);
                for (idx, led) in self.state.leds.iter().enumerate() {
                    if led.value == zid {
                        self.state.colors[idx] = color;
                    }
                }
            }
        }
    }

    fn send_leds(&mut self, persist: bool) -> Result<()> {
        let persist_flag = if persist { 0x80u8 } else { 0x00u8 };
        let mut base_entries: Vec<(u8, RgbColor)> = Vec::new();
        let mut grip_entries: Vec<(u8, RgbColor)> = Vec::new();

        for (led, &color) in self.state.leds.iter().zip(self.state.colors.iter()) {
            if (led.value & 0x100) != 0 {
                grip_entries.push(((led.value & 0xFF) as u8, color));
            } else {
                base_entries.push(((led.value & 0xFF) as u8, color));
            }
        }

        for chunk in base_entries.chunks(TM_SOL_MAX_BASE_ENTRIES) {
            let mut pkt = [0u8; TM_SOL_PACKET_SIZE];
            pkt[0] = 0x01;
            pkt[1] = 0x08;
            pkt[2] = persist_flag | (chunk.len() as u8);
            pkt[3] = 0xFF;
            for (i, &(zid, c)) in chunk.iter().enumerate() {
                let off = 4 + i * 4;
                pkt[off] = zid;
                pkt[off + 1] = c.r();
                pkt[off + 2] = c.g();
                pkt[off + 3] = c.b();
            }
            self.usb.interrupt_write(TM_SOL_EP_OUT, &pkt, 1000)?;
        }

        for &(zid, c) in &grip_entries {
            let mut pkt = [0u8; TM_SOL_PACKET_SIZE];
            pkt[0] = 0x01;
            pkt[1] = 0x88;
            pkt[2] = persist_flag | 0x01;
            pkt[3] = 0xFF;
            pkt[4] = zid;
            pkt[5] = c.r();
            pkt[6] = c.g();
            pkt[7] = c.b();
            self.usb.interrupt_write(TM_SOL_EP_OUT, &pkt, 1000)?;
        }

        Ok(())
    }
}

impl RgbController for ThrustmasterSolController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.send_leds(false)
    }

    fn device_update_zone_leds(&mut self, _zone: usize) -> Result<()> {
        self.send_leds(false)
    }

    fn device_update_single_led(&mut self, _led: usize) -> Result<()> {
        self.send_leds(false)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.send_leds(true)
    }
}

pub fn detect_thrustmaster_sol(usb_devices: &[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut out: Vec<Box<dyn RgbController>> = Vec::new();
    for info in usb_devices {
        if info.vendor_id != THRUSTMASTER_VID {
            continue;
        }
        let name = match info.product_id {
            TM_F16_RIGHT_PID => "Thrustmaster F16 Right",
            TM_F18_RIGHT_PID => "Thrustmaster F18 Right",
            TM_SOL_R_RIGHT_PID => "Thrustmaster Sol-R Right",
            TM_F16_LEFT_PID => "Thrustmaster F16 Left",
            TM_F18_LEFT_PID => "Thrustmaster F18 Left",
            TM_SOL_R_LEFT_PID => "Thrustmaster Sol-R Left",
            _ => continue,
        };
        if let Ok(dev) = NativeUsbDevice::open_info(info) {
            let loc = format!("USB: {:04X}:{:04X}", info.vendor_id, info.product_id);
            out.push(Box::new(ThrustmasterSolController::with_usb(
                Box::new(dev),
                name,
                &loc,
            )));
        }
    }
    out
}
