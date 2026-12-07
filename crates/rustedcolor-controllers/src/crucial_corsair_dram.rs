use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, LinuxI2cBus, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::info;

const CORSAIR_DRAM_ADDRS: &[u8] = &[0x58, 0x59, 0x5A, 0x5B];

/// Corsair Vengeance RGB Pro / Dominator Platinum SMBus DRAM controller.
pub struct CorsairDramController {
    bus: LinuxI2cBus,
    addr: u8,
    led_count: usize,
    state: ControllerState,
}

impl CorsairDramController {
    fn probe(mut bus: LinuxI2cBus, addr: u8) -> Option<Self> {
        let id = bus.read_byte_data(addr, 0x43).ok()?;
        if id != 0x1B && id != 0x1C {
            return None;
        }
        let led_count = 10usize;
        let leds: Vec<Led> = (0..led_count)
            .map(|i| Led {
                name: format!("DRAM LED {}", i + 1),
                value: i as u32,
            })
            .collect();
        let location = format!("I2C: {} (0x{:02X})", bus.info.dev_path.display(), addr);
        let state = ControllerState {
            name: format!("Corsair Vengeance RGB Pro (0x{:02X})", addr),
            vendor: "Corsair".into(),
            description: "Corsair SMBus DRAM".into(),
            location,
            device_type: DeviceType::Dram,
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
                name: "DRAM".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: led_count as u32,
                leds_min: led_count as u32,
                leds_max: led_count as u32,
                ..Default::default()
            }],
            leds,
            colors: vec![RgbColor::BLACK; led_count],
            ..Default::default()
        };
        info!("Detected Corsair SMBus DRAM at {}", state.location);
        Some(Self { bus, addr, led_count, state })
    }
}

impl RgbController for CorsairDramController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut payload = [0u8; 32];
        for (i, c) in self.state.colors.iter().take(self.led_count).enumerate() {
            payload[i * 3] = c.r();
            payload[i * 3 + 1] = c.g();
            payload[i * 3 + 2] = c.b();
        }
        self.bus.write_block_data(self.addr, 0x31, &payload[..30])?;
        self.bus.write_byte_data(self.addr, 0x32, 0x01)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_corsair_dram(buses: &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    for info in buses {
        let lower = info.name.to_ascii_lowercase();
        if !lower.contains("piix4") && !lower.contains("i801") && !lower.contains("smbus") {
            continue;
        }
        for &addr in CORSAIR_DRAM_ADDRS {
            let Ok(bus) = LinuxI2cBus::open(info.clone()) else {
                break;
            };
            if let Some(c) = CorsairDramController::probe(bus, addr) {
                found.push(Box::new(c));
            }
        }
    }
    found
}
