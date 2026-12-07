use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const NZXT_VID: u16 = 0x1E71;
pub const NZXT_SMART_DEVICE_V1_PID: u16 = 0x1714;

pub const NZXT_HUE1_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(NZXT_VID), Some(NZXT_SMART_DEVICE_V1_PID))];

pub struct NzxtHue1Controller {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl NzxtHue1Controller {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let mut pkt = [0u8; 65];
        pkt[0] = 0x01;
        pkt[1] = 0x5C;
        let _ = dev.write(&pkt);
        pkt[1] = 0x5D;
        let _ = dev.write(&pkt);

        let mut resp = [0u8; 21];
        let (fw, num_leds) = match dev.read_timeout(&mut resp, 50) {
            Ok(n) if n >= 18 => {
                let fw = format!("{}.{}", resp[0x0B], resp[0x0E]);
                let dev_count = resp[0x11] as u32;
                let acc = resp[0x10] >> 3;
                let leds = if acc == 0 { dev_count * 10 } else { dev_count * 8 };
                (fw, leds)
            }
            _ => (String::new(), 0),
        };

        let modes = vec![
            Mode { name: "Direct".into(), value: 0x00, flags: ModeFlags::HAS_PER_LED_COLOR, color_mode: ModeColorMode::PerLed, ..Default::default() },
            Mode { name: "Fading".into(), value: 0x01, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR, speed_max: 4, speed: 2, colors_min: 1, colors_max: 8, colors: vec![RgbColor::WHITE; 2], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Rainbow Wave".into(), value: 0x02, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR, speed_max: 4, speed: 2, color_mode: ModeColorMode::None, ..Default::default() },
            Mode { name: "Marquee".into(), value: 0x03, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_MODE_SPECIFIC_COLOR, speed_max: 4, speed: 2, colors_min: 1, colors_max: 1, colors: vec![RgbColor::WHITE], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
            Mode { name: "Breathing".into(), value: 0x07, flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_PER_LED_COLOR, speed_max: 4, speed: 2, colors_min: 1, colors_max: 8, colors: vec![RgbColor::WHITE; 2], color_mode: ModeColorMode::ModeSpecific, ..Default::default() },
        ];

        let mut state = ControllerState {
            name: "NZXT Smart Device V1".into(),
            vendor: "NZXT".into(),
            description: "NZXT Hue 1 Device".into(),
            version: fw,
            location,
            device_type: DeviceType::LedStrip,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "Hue 1 Channel".into(),
                zone_type: ZoneType::Linear,
                leds_count: num_leds,
                leds_min: 0,
                leds_max: 40,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {} ({num_leds} LEDs)", state.name);
        Ok(Self { dev, state })
    }

    fn send_packet(
        &self,
        mode: u8,
        direction: bool,
        color_idx: u8,
        speed: u8,
        grb_bytes: &[u8],
    ) -> Result<()> {
        let color_count = (grb_bytes.len() / 3).min(40);
        let first = color_count.min(20);
        let mut p1 = [0u8; 65];
        p1[0] = 0x02;
        p1[1] = 0x4B;
        p1[2] = mode;
        p1[3] = if direction { 1 << 4 } else { 0 };
        p1[4] = (color_idx << 5) | (speed & 0x1F);
        if first > 0 {
            p1[5..5 + first * 3].copy_from_slice(&grb_bytes[..first * 3]);
        }
        self.dev.write(&p1)?;

        let mut p2 = [0u8; 65];
        p2[0] = 0x03;
        let rem = color_count - first;
        if rem > 0 {
            p2[1..1 + rem * 3].copy_from_slice(&grb_bytes[first * 3..first * 3 + rem * 3]);
        }
        self.dev.write(&p2)?;
        Ok(())
    }
}

impl RgbController for NzxtHue1Controller {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut grb = Vec::with_capacity(self.state.colors.len().min(40) * 3);
        for c in self.state.colors.iter().take(40) {
            grb.push(c.g());
            grb.push(c.r());
            grb.push(c.b());
        }
        self.send_packet(0x00, false, 0, 0, &grb)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if self.state.active_mode == 0 {
            return self.device_update_leds();
        }
        let dir = mode.flags.contains(ModeFlags::HAS_DIRECTION_LR)
            && mode.direction == ModeDirection::Left;
        if mode.colors.is_empty() {
            return self.send_packet(mode.value as u8, dir, 0, mode.speed as u8, &[]);
        }
        for (idx, c) in mode.colors.iter().take(8).enumerate() {
            let mut grb = Vec::with_capacity(120);
            for _ in 0..40 {
                grb.push(c.g());
                grb.push(c.r());
                grb.push(c.b());
            }
            self.send_packet(mode.value as u8, dir, idx as u8, mode.speed as u8, &grb)?;
        }
        Ok(())
    }
}

pub fn detect_nzxt_hue1(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != NZXT_VID || info.product_id != NZXT_SMART_DEVICE_V1_PID {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match NzxtHue1Controller::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init NZXT Smart Device V1: {e}"),
            },
            Err(e) => warn!("Failed to open NZXT Smart Device V1: {e}"),
        }
    }
    found
}
