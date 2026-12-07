use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const HYPERX_VID: u16 = 0x0951;
pub const HYPERX_HP_VID: u16 = 0x03F0;

const MIC_SPECS: &[(u16, u16, &str)] = &[
    (HYPERX_VID, 0x171F, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x0F8B, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x068C, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x0294, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x028C, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x048C, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x0D8B, "HyperX Quadcast S"),
    (HYPERX_HP_VID, 0x098C, "HyperX DuoCast"),
];

pub const HYPERX_MICROPHONE_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(HYPERX_VID), Some(0x171F)),
    (Some(HYPERX_HP_VID), Some(0x0F8B)),
    (Some(HYPERX_HP_VID), Some(0x068C)),
    (Some(HYPERX_HP_VID), Some(0x0294)),
    (Some(HYPERX_HP_VID), Some(0x028C)),
    (Some(HYPERX_HP_VID), Some(0x048C)),
    (Some(HYPERX_HP_VID), Some(0x0D8B)),
    (Some(HYPERX_HP_VID), Some(0x098C)),
];

pub struct HyperXMicrophoneController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl HyperXMicrophoneController {
    pub fn open(dev: Box<dyn HidTransport>, name: &str, location: String) -> Result<Self> {
        let state = ControllerState {
            name: name.into(),
            vendor: "HyperX".into(),
            description: "HyperX Microphone Device".into(),
            location,
            device_type: DeviceType::Microphone,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: vec![Zone {
                name: "Microphone".into(),
                zone_type: ZoneType::Single,
                leds_count: 2,
                leds_min: 2,
                leds_max: 2,
                ..Default::default()
            }],
            leds: vec![
                Led { name: "Top".into(), value: 0 },
                Led { name: "Bottom".into(), value: 1 },
            ],
            colors: vec![RgbColor::BLACK; 2],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_reg(&self, reg: u8, param1: u8, param2: u8) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1] = 0x04;
        buf[2] = reg;
        buf[8] = param1;
        buf[9] = param2;
        self.dev.send_feature_report(&buf)
    }
}

impl RgbController for HyperXMicrophoneController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let c1 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = self.state.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        let mut buf = [0u8; 65];
        buf[1] = 0x81;
        buf[2] = c1.r();
        buf[3] = c1.g();
        buf[4] = c1.b();
        buf[5] = 0x81;
        buf[6] = c2.r();
        buf[7] = c2.g();
        buf[8] = c2.b();
        self.dev.send_feature_report(&buf)?;
        self.send_reg(0xF2, 0, 1)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        self.send_reg(0x53, 1, 0)?;
        let c1 = self.state.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let c2 = self.state.colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        let mut color = [0u8; 65];
        color[1] = 0x81;
        color[2] = c1.r();
        color[3] = c1.g();
        color[4] = c1.b();
        color[5] = 0x81;
        color[6] = c2.r();
        color[7] = c2.g();
        color[8] = c2.b();
        self.dev.send_feature_report(&color)?;
        self.send_reg(0x02, 0, 0)?;
        self.send_reg(0x23, 1, 0)?;
        let mut eot = [0u8; 65];
        eot[1] = 0x08;
        eot[0x3C] = 0x28;
        eot[0x3D] = 1;
        eot[0x3F] = 0xAA;
        eot[0x40] = 0x55;
        self.dev.send_feature_report(&eot)?;
        self.send_reg(0x02, 0, 0)?;
        self.device_update_leds()
    }
}

pub fn match_hyperx_microphone(info: &HidDeviceInfo) -> Option<&'static str> {
    if info.interface_number != -1 && info.interface_number != 0 {
        return None;
    }
    MIC_SPECS
        .iter()
        .find(|&&(v, p, _)| v == info.vendor_id && p == info.product_id)
        .map(|&(_, _, n)| n)
}

pub fn detect_hyperx_microphone(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        let Some(name) = match_hyperx_microphone(info) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match HyperXMicrophoneController::open(Box::new(dev), name, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {name}: {e}"),
            },
            Err(e) => warn!("Failed to open {name}: {e}"),
        }
    }
    found
}
