use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
    read_dmi_board_name,
};
use tracing::{info, warn};

pub const ASUS_VID: u16 = 0x0B05;
const AURA_USB_PIDS: &[u16] = &[0x18F3, 0x1939, 0x19AF, 0x1AA6, 0x18A3];

const AURA_PKT_LEN: usize = 65;
const MODE_DIRECT: i32 = 0xFFFF;
const MODE_OFF: i32 = 0;
const MODE_STATIC: i32 = 1;
const MODE_BREATHING: i32 = 2;
const MODE_FLASHING: i32 = 3;
const MODE_SPECTRUM_CYCLE: i32 = 4;
const MODE_RAINBOW: i32 = 5;

pub struct AsusAuraUsbController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl AsusAuraUsbController {
    pub fn open(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let board = read_dmi_board_name();
        let name = if board.is_empty() {
            format!("ASUS Aura Motherboard (0x{:04X})", pid)
        } else {
            format!("ASUS {}", board)
        };

        let zones = vec![
            Zone {
                name: "Aura Mainboard".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 6,
                leds_min: 1,
                leds_max: 12,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Addressable 1".into(),
                zone_type: ZoneType::Linear,
                start_idx: 6,
                leds_count: 0,
                leds_min: 0,
                leds_max: 120,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            },
            Zone {
                name: "Addressable 2".into(),
                zone_type: ZoneType::Linear,
                start_idx: 6,
                leds_count: 0,
                leds_min: 0,
                leds_max: 120,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            },
        ];

        let mut state = ControllerState {
            name,
            vendor: "ASUS".into(),
            description: format!("ASUS Aura USB Device (0x{:04X})", pid),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes: build_aura_modes(),
            active_mode: 0,
            zones,
            leds: Vec::new(),
            colors: Vec::new(),
        };
        state.setup_colors();
        for (i, led) in state.leds.iter_mut().enumerate() {
            led.name = format!("Aura LED {}", i + 1);
        }

        info!("Initialized ASUS Aura USB '{}'", state.name);
        Ok(Self { dev, state })
    }

    fn send_direct_channel(&self, channel: u8, colors: &[RgbColor]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        const MAX_PER_PKT: usize = 20;
        let mut offset = 0usize;
        while offset < colors.len() {
            let chunk = &colors[offset..(offset + MAX_PER_PKT).min(colors.len())];
            let is_last = offset + chunk.len() >= colors.len();
            let mut pkt = [0u8; AURA_PKT_LEN];
            pkt[0] = 0xEC;
            pkt[1] = 0x40;
            pkt[2] = if is_last { 0x80 | channel } else { channel };
            pkt[3] = offset as u8;
            pkt[4] = chunk.len() as u8;
            for (i, c) in chunk.iter().enumerate() {
                pkt[5 + i * 3] = c.r();
                pkt[6 + i * 3] = c.g();
                pkt[7 + i * 3] = c.b();
            }
            self.dev.write(&pkt)?;
            offset += chunk.len();
        }
        Ok(())
    }

    fn send_effect_mode(&self, channel: u8, mode_val: u8, color: RgbColor) -> Result<()> {
        let mut pkt = [0u8; AURA_PKT_LEN];
        pkt[0] = 0xEC;
        pkt[1] = 0x35;
        pkt[2] = channel;
        pkt[3] = 0x00;
        pkt[4] = 0x00;
        pkt[5] = mode_val;
        self.dev.write(&pkt)?;

        let mut col_pkt = [0u8; AURA_PKT_LEN];
        col_pkt[0] = 0xEC;
        col_pkt[1] = 0x36;
        col_pkt[2] = channel;
        col_pkt[3] = 0x00;
        col_pkt[4] = 0x00;
        col_pkt[5] = color.r();
        col_pkt[6] = color.g();
        col_pkt[7] = color.b();
        self.dev.write(&col_pkt)?;
        Ok(())
    }
}

impl RgbController for AsusAuraUsbController {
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
            for z_idx in 0..self.state.zones.len() {
                if let Some(cols) = self.state.zone_colors(z_idx) {
                    let cols = cols.to_vec();
                    let ch = if z_idx == 0 { 0x04 } else { (z_idx - 1) as u8 };
                    self.send_direct_channel(ch, &cols)?;
                }
            }
        } else {
            self.device_update_mode()?;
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
        let color = self.state.colors.first().copied().unwrap_or(RgbColor::WHITE);
        self.send_effect_mode(0x00, mode.value as u8, color)?;
        Ok(())
    }
}

fn build_aura_modes() -> Vec<Mode> {
    let mk = |name: &str, value: i32, flags: ModeFlags, cm: ModeColorMode| Mode {
        name: name.into(),
        value,
        flags,
        color_mode: cm,
        ..Default::default()
    };
    vec![
        mk("Direct", MODE_DIRECT, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Off", MODE_OFF, ModeFlags::empty(), ModeColorMode::None),
        mk("Static", MODE_STATIC, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Breathing", MODE_BREATHING, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Flashing", MODE_FLASHING, ModeFlags::HAS_PER_LED_COLOR, ModeColorMode::PerLed),
        mk("Spectrum Cycle", MODE_SPECTRUM_CYCLE, ModeFlags::empty(), ModeColorMode::None),
        mk("Rainbow", MODE_RAINBOW, ModeFlags::empty(), ModeColorMode::None),
    ]
}

pub fn detect_asus_aura_usb(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if info.vendor_id != ASUS_VID || !AURA_USB_PIDS.contains(&info.product_id) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match AsusAuraUsbController::open(
                Box::new(dev),
                info.product_id,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init ASUS Aura USB: {e}"),
            },
            Err(e) => warn!("Failed to open ASUS Aura USB: {e}"),
        }
    }
    found
}
