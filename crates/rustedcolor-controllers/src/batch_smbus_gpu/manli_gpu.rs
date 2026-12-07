use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, I2cBusInfo, I2cTransport, Led, Mode,
    ModeColorMode, ModeFlags, RgbColor, RgbController, SettingsManager, Zone, ZoneType,
};

use super::common::{PciGpuEntry, detect_i2c_pci_entries, format_i2c_location};
use super::pci_tables::MANLI_GPU_PCI_ENTRIES;

const MANLI_GPU_REG_RGB: u8 = 0xA0;

const MANLI_GPU_MODE_STATIC: i32 = 0x00;
const MANLI_GPU_MODE_BREATHING: i32 = 0x01;
const MANLI_GPU_MODE_WAVE: i32 = 0x02;
const MANLI_GPU_MODE_STROBING: i32 = 0x03;
const MANLI_GPU_MODE_RAINBOW: i32 = 0x08;
const MANLI_GPU_MODE_COLOR_CYCLE: i32 = 0x10;

pub struct ManliGpuController {
    bus: Box<dyn I2cTransport>,
    addr: u8,
    state: ControllerState,
}

impl ManliGpuController {
    pub fn probe(
        mut bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
    ) -> Option<Self> {
        let pkt = [MANLI_GPU_REG_RGB, 0xF1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        bus.i2c_write_raw(addr, &pkt).ok()?;
        let mut rdata = [0u8; 32];
        let n = bus.i2c_read_raw(addr, &mut rdata).ok()?;
        let version = parse_cstr(&rdata[..n]);
        let num_zones = lookup_zones(&version);
        if num_zones == 0 {
            return None;
        }
        Some(Self::with_version(bus, addr, name, version, num_zones))
    }

    pub fn from_transport(mut bus: Box<dyn I2cTransport>, addr: u8, name: &str) -> Self {
        let pkt = [MANLI_GPU_REG_RGB, 0xF1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let version = if bus.i2c_write_raw(addr, &pkt).is_ok() {
            let mut rdata = [0u8; 32];
            bus.i2c_read_raw(addr, &mut rdata)
                .ok()
                .map(|n| parse_cstr(&rdata[..n]))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let num_zones = lookup_zones(&version);
        Self::with_version(bus, addr, name, version, num_zones)
    }

    fn with_version(
        bus: Box<dyn I2cTransport>,
        addr: u8,
        name: &str,
        version: String,
        num_zones: usize,
    ) -> Self {
        let default_blue = RgbColor::BLUE;
        let modes = vec![
            Mode {
                name: "Static".into(),
                value: MANLI_GPU_MODE_STATIC,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![default_blue],
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: MANLI_GPU_MODE_BREATHING,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![default_blue],
                ..Default::default()
            },
            Mode {
                name: "Wave".into(),
                value: MANLI_GPU_MODE_WAVE,
                flags: ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_SPEED,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Strobing".into(),
                value: MANLI_GPU_MODE_STROBING,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED
                    | ModeFlags::HAS_MODE_SPECIFIC_COLOR,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::ModeSpecific,
                colors_min: 1,
                colors_max: 1,
                colors: vec![default_blue],
                ..Default::default()
            },
            Mode {
                name: "Rainbow".into(),
                value: MANLI_GPU_MODE_RAINBOW,
                flags: ModeFlags::AUTOMATIC_SAVE | ModeFlags::HAS_SPEED,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
            Mode {
                name: "Color Cycle".into(),
                value: MANLI_GPU_MODE_COLOR_CYCLE,
                flags: ModeFlags::AUTOMATIC_SAVE
                    | ModeFlags::HAS_BRIGHTNESS
                    | ModeFlags::HAS_SPEED,
                brightness_min: 0,
                brightness_max: 100,
                brightness: 100,
                speed_min: 0,
                speed_max: 100,
                speed: 50,
                color_mode: ModeColorMode::None,
                ..Default::default()
            },
        ];

        let mut state = ControllerState {
            name: name.to_string(),
            vendor: "MANLI".into(),
            description: format!("MANLI RGB GPU Device ({})", version),
            version: format!("{} zones", num_zones),
            location: format_i2c_location(bus.as_ref(), addr),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "GPU Zone".into(),
                zone_type: ZoneType::Single,
                start_idx: 0,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                ..Default::default()
            }],
            leds: vec![Led {
                name: "GPU LED".into(),
                value: 0,
            }],
            colors: Vec::new(),
            ..Default::default()
        };
        state.setup_colors();

        Self { bus, addr, state }
    }
}

fn parse_cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn lookup_zones(version: &str) -> usize {
    match version {
        "N675M-1018" => 1,
        _ => 0,
    }
}

impl RgbController for ManliGpuController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        self.device_update_mode()
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        let color1 = mode.colors.first().copied().unwrap_or(RgbColor::BLACK);
        let mut data_pkt = [0u8; 30];
        data_pkt[0] = 0x01;
        if mode.value == MANLI_GPU_MODE_COLOR_CYCLE {
            data_pkt[6] = 0x01;
            data_pkt[10] = mode.speed as u8;
            data_pkt[11] = mode.brightness as u8;
            data_pkt[13] = 0x07;
        } else {
            data_pkt[6] = mode.value as u8;
            data_pkt[7] = color1.r();
            data_pkt[8] = color1.g();
            data_pkt[9] = color1.b();
            data_pkt[10] = mode.speed as u8;
            data_pkt[11] = mode.brightness as u8;
        }
        self.bus
            .write_block_data(self.addr, MANLI_GPU_REG_RGB, &data_pkt)
    }
}

pub fn probe_entry(
    _bus_info: &I2cBusInfo,
    entry: &PciGpuEntry,
    bus: Box<dyn I2cTransport>,
) -> Vec<Box<dyn RgbController>> {
    ManliGpuController::probe(bus, entry.i2c_addr, entry.name)
        .map(|c| vec![Box::new(c) as Box<dyn RgbController>])
        .unwrap_or_default()
}

pub fn detect_manli_gpu(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    detect_i2c_pci_entries(buses, settings, MANLI_GPU_PCI_ENTRIES, probe_entry)
}
