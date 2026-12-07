use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const HYPERX_VID: u16 = 0x0951;
pub const HYPERX_VID_2: u16 = 0x03F0;
pub const HYPERX_FURY_ULTRA_PID: u16 = 0x1705;
pub const HYPERX_FURY_A_XL_PID: u16 = 0x1741;
pub const HYPERX_PULSEFIRE_MAT_PID: u16 = 0x0F8D;

pub const HYPERX_MOUSEMAT_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(HYPERX_VID), Some(HYPERX_FURY_ULTRA_PID)),
    (Some(HYPERX_VID_2), Some(HYPERX_PULSEFIRE_MAT_PID)),
    (Some(HYPERX_VID), Some(HYPERX_FURY_A_XL_PID)),
];

pub struct HyperXMousematController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HyperXMousematController {
    pub fn open(dev: Box<dyn HidTransport>, pid: u16, name: &str, location: String) -> Result<Self> {
        let (first, second) = if pid == HYPERX_FURY_A_XL_PID { (2u32, 0u32) } else { (15u32, 5u32) };
        let mut zones = Vec::new();
        if first > 0 {
            zones.push(Zone { name: "Underglow".into(), zone_type: ZoneType::Linear, leds_count: first, leds_min: first, leds_max: first, ..Default::default() });
        }
        if second > 0 {
            zones.push(Zone { name: "LED Strip".into(), zone_type: ZoneType::Linear, leds_count: second, leds_min: second, leds_max: second, ..Default::default() });
        }
        let mut state = ControllerState {
            name: name.into(),
            vendor: "HyperX".into(),
            description: "HyperX Mousemat Device".into(),
            location,
            device_type: DeviceType::Mousemat,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({} LEDs)", state.name, state.colors.len());
        Ok(Self { dev, state })
    }
}

impl RgbController for HyperXMousematController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut setup = [0u8; 65];
        setup[1] = 0x04;
        setup[2] = 0xF2;
        setup[9] = 0x02;
        self.dev.send_feature_report(&setup)?;

        for chunk_idx in 0..2 {
            let mut buf = [0u8; 65];
            for i in 0..16 {
                let c = self.state.colors.get(chunk_idx * 16 + i).copied().unwrap_or(RgbColor::BLACK);
                buf[i * 4 + 1] = 0x81;
                buf[i * 4 + 2] = c.r();
                buf[i * 4 + 3] = c.g();
                buf[i * 4 + 4] = c.b();
            }
            self.dev.send_feature_report(&buf)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn match_hyperx_mousemat(info: &HidDeviceInfo) -> Option<&'static str> {
    match (info.vendor_id, info.product_id) {
        (HYPERX_VID, HYPERX_FURY_ULTRA_PID) if info.interface_number == -1 || info.interface_number == 0 => {
            Some("HyperX Fury Ultra")
        }
        (HYPERX_VID_2, HYPERX_PULSEFIRE_MAT_PID)
            if (info.interface_number == -1 || info.interface_number == 1)
                && (info.usage_page == 0 || (info.usage_page == 0xFF90 && info.usage == 0xFF00)) =>
        {
            Some("HyperX Pulsefire Mat")
        }
        (HYPERX_VID, HYPERX_FURY_A_XL_PID)
            if ((info.interface_number == -1 || info.interface_number == 0)
                && (info.usage_page == 0 || (info.usage_page == 0x0C && info.usage == 0x01)))
                || (info.interface_number == 1 && info.usage_page == 0xFF90 && info.usage == 0xFF00) =>
        {
            Some("HyperX Pulsefire Mat RGB Mouse Pad XL")
        }
        _ => None,
    }
}

pub fn detect_hyperx_mousemat(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some(name) = match_hyperx_mousemat(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match HyperXMousematController::open(Box::new(dev), info.product_id, name, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {name}: {e}"),
            },
            Err(e) => warn!("Failed to open {name}: {e}"),
        }
    }
    found
}
