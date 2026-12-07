use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const NZXT_VID: u16 = 0x1E71;
pub const NZXT_KRAKEN_X2_PID: u16 = 0x170E;
pub const NZXT_KRAKEN_M2_PID: u16 = 0x1715;

pub const NZXT_KRAKEN_UDEV_IDS: &[(Option<u16>, Option<u16>)] = &[
    (Some(NZXT_VID), Some(NZXT_KRAKEN_X2_PID)),
    (Some(NZXT_VID), Some(NZXT_KRAKEN_M2_PID)),
];

pub struct NzxtKrakenController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl NzxtKrakenController {
    pub fn open(dev: Box<dyn HidTransport>, name: &str, location: String) -> Result<Self> {
        let mut status = [0u8; 64];
        let fw = match dev.read_timeout(&mut status, 50) {
            Ok(n) if n >= 15 => {
                let maj = status[0x0B];
                let min = ((status[0x0C] as u16) << 8) | status[0x0D] as u16;
                let pat = status[0x0E];
                format!("{maj}.{min}.{pat}")
            }
            _ => String::new(),
        };

        let mut leds = vec![Led { name: "Logo LED".into(), value: 0 }];
        for i in 1..=8 {
            leds.push(Led { name: format!("Ring LED {i}"), value: i });
        }

        let modes = vec![
            Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
            Mode { name: "Fading".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR, speed_max: 4, speed: 2, colors_min: 2, colors_max: 8, colors: vec![RgbColor::WHITE; 2], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Spectrum Cycle".into(), value: 0x02, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, speed_max: 4, speed: 2, color_mode: ModeColorMode::None, ..Default::default() },
            Mode { name: "Marquee".into(), value: 0x03, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR, speed_max: 4, speed: 2, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Breathing".into(), value: 0x06, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_PER_LED_COLOR, speed_max: 4, speed: 2, colors_min: 1, colors_max: 8, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Pulse".into(), value: 0x07, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR, speed_max: 4, speed: 2, colors_min: 1, colors_max: 8, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
        ];

        let state = ControllerState {
            name: name.into(),
            vendor: "NZXT".into(),
            description: "NZXT Kraken X42/X52/X62/X72/M22".into(),
            version: fw,
            location,
            device_type: DeviceType::Cooler,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![
                Zone { name: "Logo".into(), zone_type: ZoneType::Single, start_idx: 0, leds_count: 1, leds_min: 1, leds_max: 1, ..Default::default() },
                Zone { name: "Ring".into(), zone_type: ZoneType::Linear, start_idx: 1, leds_count: 8, leds_min: 8, leds_max: 8, ..Default::default() },
            ],
            leds,
            colors: vec![RgbColor::BLACK; 9],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn send_effect(&self, channel: u8, mode: u8, dir: bool, speed: u8, seq: u8, colors: &[RgbColor]) -> Result<()> {
        let mut pkt = [0u8; 64];
        pkt[0] = 0x02;
        pkt[1] = 0x4C;
        pkt[2] = channel | if dir { 1 << 4 } else { 0 };
        pkt[3] = mode;
        pkt[4] = (speed & 0x07) | ((seq & 0x07) << 5);
        for (i, c) in colors.iter().take(9).enumerate() {
            let col = if channel != 2 && i == 0 {
                // Logo channel swaps R and G
                RgbColor::from_rgb(c.g(), c.r(), c.b())
            } else {
                *c
            };
            pkt[5 + i * 3] = col.r();
            pkt[6 + i * 3] = col.g();
            pkt[7 + i * 3] = col.b();
        }
        self.dev.write(&pkt)?;
        Ok(())
    }
}

impl RgbController for NzxtKrakenController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        let dir = mode.flags.contains(ModeFlags::HAS_DIRECTION_LR)
            && mode.direction == ModeDirection::Left;
        if mode.color_mode == ModeColorMode::PerLed {
            self.send_effect(0x00, mode.value as u8, dir, mode.speed as u8, 0, &self.state.colors)
        } else {
            self.device_update_mode()
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let mode = self.state.modes.get(self.state.active_mode).cloned().unwrap_or_default();
        if mode.color_mode == ModeColorMode::PerLed {
            return self.device_update_leds();
        }
        let dir = mode.flags.contains(ModeFlags::HAS_DIRECTION_LR)
            && mode.direction == ModeDirection::Left;
        if mode.colors.is_empty() {
            return self.send_effect(0x00, mode.value as u8, dir, mode.speed as u8, 0, &[]);
        }
        for (seq, &c) in mode.colors.iter().enumerate() {
            let cols = vec![c; 9];
            self.send_effect(0x00, mode.value as u8, dir, mode.speed as u8, seq as u8, &cols)?;
        }
        Ok(())
    }
}

pub fn detect_nzxt_kraken(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != NZXT_VID {
            continue;
        }
        let name = match info.product_id {
            NZXT_KRAKEN_X2_PID => "NZXT Kraken X2",
            NZXT_KRAKEN_M2_PID => "NZXT Kraken M2",
            _ => continue,
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match NzxtKrakenController::open(Box::new(dev), name, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {name}: {e}"),
            },
            Err(e) => warn!("Failed to open {name}: {e}"),
        }
    }
    found
}
