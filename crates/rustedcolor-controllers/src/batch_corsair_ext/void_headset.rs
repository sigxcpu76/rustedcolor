use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use std::time::Instant;
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;

const LIGHTING_REPORT_ID: u8 = 0xC8;
const LIGHTING_REPORT_SIZE: usize = 3;
const LIGHTING_FIRMWARE: u8 = 0x00;
const LIGHTING_HOST: u8 = 0x01;
const LIGHTING_REFRESH_MS: u128 = 1000;

const REGISTER_REPORT_ID: u8 = 0xCB;
const REGISTER_REPORT_SIZE: usize = 20;

const REG_LEFT_GREEN: u8 = 0x16;
const REG_LEFT_BLUE: u8 = 0x17;
const REG_RIGHT_GREEN: u8 = 0x18;
const REG_RIGHT_BLUE: u8 = 0x19;
const REG_LEFT_RED: u8 = 0x1C;
const REG_RIGHT_RED: u8 = 0x1D;

const USAGE_PAGE: u16 = 0xFFC5;
const USAGE: u16 = 0x01;

#[derive(Clone, Copy)]
pub struct VoidSpec {
    pub pid: u16,
    pub name: &'static str,
}

pub const VOID_SPECS: &[VoidSpec] = &[
    VoidSpec { pid: 0x0A14, name: "Corsair Void Pro Wireless" },
    VoidSpec { pid: 0x0A1A, name: "Corsair Void Pro Wireless" },
    VoidSpec { pid: 0x0A17, name: "Corsair Void Pro USB" },
    VoidSpec { pid: 0x0A1D, name: "Corsair Void Pro USB" },
];

pub struct CorsairVoidController {
    dev: Box<dyn HidTransport>,
    host_control: bool,
    last_host_request: Option<Instant>,
    state: ControllerState,
}

impl CorsairVoidController {
    pub fn open_with_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let spec = VOID_SPECS
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported Corsair Void PID 0x{:04X}", pid))?;

        let mut state = ControllerState {
            name: spec.name.into(),
            vendor: "Corsair".into(),
            description: "Corsair Void Pro Headset Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Headset,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0x00,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![
                Zone {
                    name: "Left Earcup".into(),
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
                    name: "Right Earcup".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 1,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                },
            ],
            leds: vec![
                Led { name: "Left Earcup".into(), value: 0 },
                Led { name: "Right Earcup".into(), value: 1 },
            ],
            colors: Vec::new(),
        };
        state.setup_colors();

        info!("Initialized {}", state.name);
        Ok(Self {
            dev,
            host_control: false,
            last_host_request: None,
            state,
        })
    }

    fn set_lighting_control(&self, owner: u8) -> Result<()> {
        let usb_buf = [LIGHTING_REPORT_ID, owner, 0x00];
        let _ = LIGHTING_REPORT_SIZE;
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn send_colors(&mut self, left: RgbColor, right: RgbColor) -> Result<()> {
        let should_request = match self.last_host_request {
            None => true,
            Some(prev) => !self.host_control || prev.elapsed().as_millis() >= LIGHTING_REFRESH_MS,
        };
        if should_request {
            self.set_lighting_control(LIGHTING_HOST)?;
            self.host_control = true;
            self.last_host_request = Some(Instant::now());
        }

        let mut usb_buf = [0u8; REGISTER_REPORT_SIZE];
        usb_buf[0x00] = REGISTER_REPORT_ID;
        usb_buf[0x01] = 0x06;
        usb_buf[0x02] = REG_LEFT_RED;
        usb_buf[0x03] = left.r();
        usb_buf[0x04] = REG_LEFT_GREEN;
        usb_buf[0x05] = left.g();
        usb_buf[0x06] = REG_LEFT_BLUE;
        usb_buf[0x07] = left.b();
        usb_buf[0x08] = REG_RIGHT_RED;
        usb_buf[0x09] = right.r();
        usb_buf[0x0A] = REG_RIGHT_GREEN;
        usb_buf[0x0B] = right.g();
        usb_buf[0x0C] = REG_RIGHT_BLUE;
        usb_buf[0x0D] = right.b();
        self.dev.write(&usb_buf)?;
        Ok(())
    }
}

impl Drop for CorsairVoidController {
    fn drop(&mut self) {
        if self.host_control {
            let _ = self.set_lighting_control(LIGHTING_FIRMWARE);
        }
    }
}

impl RgbController for CorsairVoidController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let left = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let right = self.state.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        self.send_colors(left, right)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn detect_corsair_void(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        let Some(spec) = VOID_SPECS.iter().find(|s| s.pid == info.product_id) else {
            continue;
        };
        if info.usage_page != 0 && (info.usage_page != USAGE_PAGE || info.usage != USAGE) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairVoidController::open_with_pid(
                Box::new(dev),
                spec.pid,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
