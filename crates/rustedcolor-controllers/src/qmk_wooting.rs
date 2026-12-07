use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const WOOTING_VID: u16 = 0x31E3;
const WOOTING_PIDS: &[(u16, &str, u32)] = &[
    (0x1310, "Wooting 60HE", 61),
    (0x1312, "Wooting 60HE+", 61),
    (0x1320, "Wooting Two HE", 108),
    (0x1330, "Wooting 80HE", 84),
];

pub struct WootingController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl WootingController {
    fn open(dev: Box<dyn HidTransport>, name: &str, led_count: u32, location: String) -> Result<Self> {
        let mut state = ControllerState {
            name: name.into(),
            vendor: "Wooting".into(),
            description: "Wooting Analog Keyboard".into(),
            location,
            device_type: DeviceType::Keyboard,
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
                name: "Keyboard".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: led_count,
                leds_min: led_count,
                leds_max: led_count,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.setup_colors();
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }

    fn rgb565(c: RgbColor) -> [u8; 2] {
        let r = (c.r() >> 3) as u16;
        let g = (c.g() >> 2) as u16;
        let b = (c.b() >> 3) as u16;
        let v = (r << 11) | (g << 5) | b;
        v.to_le_bytes()
    }
}

impl RgbController for WootingController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        // Wooting RGB raw feature reports (24 keys per 64-byte report)
        for (part, chunk) in self.state.colors.chunks(24).enumerate() {
            let mut pkt = [0u8; 65];
            pkt[0] = 0x00;
            pkt[1] = 0xD0;
            pkt[2] = 0xDA;
            pkt[3] = 0x1E; // Raw colors report
            pkt[4] = part as u8;
            for (i, &c) in chunk.iter().enumerate() {
                let bytes = Self::rgb565(c);
                pkt[5 + i * 2] = bytes[0];
                pkt[6 + i * 2] = bytes[1];
            }
            self.dev.write(&pkt)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_wooting(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != WOOTING_VID {
            continue;
        }
        let Some(&(_, name, leds)) = WOOTING_PIDS.iter().find(|&&(p, _, _)| p == info.product_id) else {
            continue;
        };
        if info.usage_page != 0 && info.usage_page != 0x1337 {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match WootingController::open(Box::new(dev), name, leds, format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", name),
            },
            Err(e) => warn!("Failed to open {}: {e}", name),
        }
    }
    found
}
