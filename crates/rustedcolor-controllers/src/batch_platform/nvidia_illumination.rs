use anyhow::Result;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, Zone, ZoneType,
};

pub const NVAPI_ILLUM_ZONE_CONTROL_VERSION: u32 = 72012;
pub const NVAPI_ZONE_GET_CONTROL: u8 = 0;
pub const NVAPI_ZONE_SET_CONTROL: u8 = 1;

pub const NVIDIA_ILLUMINATION_OFF: i32 = 0;
pub const NVIDIA_ILLUMINATION_DIRECT: i32 = 1;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NvIllumZoneType {
    Invalid = 0,
    Rgb = 1,
    ColorFixed = 2,
    Rgbw = 3,
    SingleColor = 4,
}

impl NvIllumZoneType {
    pub fn display_suffix(self) -> &'static str {
        match self {
            Self::Rgb => "RGB",
            Self::Rgbw => "RGBW",
            Self::ColorFixed => "FIXED COLOR",
            Self::SingleColor => "SINGLE COLOR",
            Self::Invalid => "INVALID",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NvIllumCtrlMode {
    ManualRgb = 0,
    PiecewiseLinearRgb = 1,
    Invalid = 0xFF,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NvIllumZoneState {
    pub zone_type: NvIllumZoneType,
    pub ctrl_mode: NvIllumCtrlMode,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub w: u8,
    pub brightness_pct: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NvIllumZoneControlParams {
    pub version: u32,
    pub b_default: bool,
    pub zones: Vec<NvIllumZoneState>,
}

impl Default for NvIllumZoneControlParams {
    fn default() -> Self {
        Self {
            version: NVAPI_ILLUM_ZONE_CONTROL_VERSION,
            b_default: false,
            zones: Vec::new(),
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct NvGpuPciDevice {
    pub pci_vendor: u16,
    pub pci_device: u16,
    pub pci_subsystem_vendor: u16,
    pub pci_subsystem_device: u16,
    pub treats_rgbw_as_rgb: bool,
    pub name: &'static str,
}

/// Complete 39-entry PCI ID table from `NVIDIAIlluminationControllerDetect_Windows_Linux.cpp`.
pub const NVIDIA_ILLUM_PCI_DEVICES: [NvGpuPciDevice; 39] = [
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1E89, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1E89, treats_rgbw_as_rgb: false, name: "Palit GeForce RTX 2060" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1F08, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x12FB, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2060 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1F06, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x13A2, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2060 SUPER FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1F07, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x12AD, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2070 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1EC7, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x13AA, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2070 SUPER FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1E87, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x12A6, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2080 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1E81, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x13A0, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2080 SUPER FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1E07, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x12A4, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2080 Ti FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1E07, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1435, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 2080 Ti Cyberpunk 2077" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x1E02, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x12A3, treats_rgbw_as_rgb: false, name: "NVIDIA TITAN RTX" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2507, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2507, treats_rgbw_as_rgb: true,  name: "Gainward GeForce RTX 3050 LHR" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2544, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2544, treats_rgbw_as_rgb: true,  name: "Gainward GeForce RTX 3060 Pegasus" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2504, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2504, treats_rgbw_as_rgb: true,  name: "Palit GeForce RTX 3060 LHR" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2504, pci_subsystem_vendor: 0x196E, pci_subsystem_device: 0x138E, treats_rgbw_as_rgb: true,  name: "PNY GeForce RTX 3060 XLR8 REVEL EPIC-X" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2504, pci_subsystem_vendor: 0x196E, pci_subsystem_device: 0x138F, treats_rgbw_as_rgb: true,  name: "PNY GeForce RTX 3060 XLR8 REVEL EPIC-X LHR" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2487, pci_subsystem_vendor: 0x196E, pci_subsystem_device: 0x138E, treats_rgbw_as_rgb: true,  name: "PNY GeForce RTX 3060 XLR8 REVEL EPIC-X" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2487, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2487, treats_rgbw_as_rgb: true,  name: "Palit GeForce RTX 3060 LHR" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x196E, pci_subsystem_device: 0x1389, treats_rgbw_as_rgb: true,  name: "PNY GeForce RTX 3060 Ti XLR8 REVEL EPIC-X" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1389, treats_rgbw_as_rgb: true,  name: "PNY GeForce RTX 3060 Ti XLR8 REVEL EPIC-X" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2414, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2414, treats_rgbw_as_rgb: true,  name: "NVIDIA GeForce RTX 3060 Ti V1 LHR" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2489, treats_rgbw_as_rgb: true,  name: "NVIDIA GeForce RTX 3060 Ti LHR" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2482, pci_subsystem_vendor: 0x196E, pci_subsystem_device: 0x138D, treats_rgbw_as_rgb: false, name: "PNY GeForce RTX 3070 Ti XLR8 Uprising EPIC-X" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1467, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 3080 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2208, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1535, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 3080 Ti FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2208, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x2612, treats_rgbw_as_rgb: true,  name: "MANLI GeForce RTX 3080 Ti GALLARDO" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x147D, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 3090 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2203, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1618, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 3090 Ti FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2882, pci_subsystem_vendor: 0x1569, pci_subsystem_device: 0xF311, treats_rgbw_as_rgb: true,  name: "Palit GeForce RTX 4060 Dual" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x1569, pci_subsystem_device: 0xF302, treats_rgbw_as_rgb: true,  name: "Palit GeForce RTX 4070" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2783, pci_subsystem_vendor: 0x1569, pci_subsystem_device: 0xF302, treats_rgbw_as_rgb: true,  name: "Palit GeForce RTX 4070 SUPER Dual" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x10B0, pci_subsystem_device: 0xF303, treats_rgbw_as_rgb: false, name: "Gainward GeForce RTX 4070 Ghost" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2783, pci_subsystem_vendor: 0x10B0, pci_subsystem_device: 0xF303, treats_rgbw_as_rgb: false, name: "Gainward GeForce RTX 4070 SUPER Ghost" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1624, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 4080 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1813, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 4080 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x18DF, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 4080 SUPER FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x165F, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 4090 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x1810, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 4090 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2C02, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x19C6, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 5080 FE" },
    NvGpuPciDevice { pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x10DE, pci_subsystem_device: 0x19C5, treats_rgbw_as_rgb: false, name: "NVIDIA GeForce RTX 5090 FE" },
];

pub fn lookup_nvidia_illum_pci(
    pci_vendor: u16,
    pci_device: u16,
    pci_subsystem_vendor: u16,
    pci_subsystem_device: u16,
) -> Option<&'static NvGpuPciDevice> {
    NVIDIA_ILLUM_PCI_DEVICES.iter().find(|d| {
        d.pci_vendor == pci_vendor
            && d.pci_device == pci_device
            && d.pci_subsystem_vendor == pci_subsystem_vendor
            && d.pci_subsystem_device == pci_subsystem_device
    })
}

pub trait NvApiAccessor: Send {
    fn zone_get_control(&mut self, params: &mut NvIllumZoneControlParams) -> Result<()>;
    fn zone_set_control(&mut self, params: &NvIllumZoneControlParams) -> Result<()>;
}

pub struct NvidiaIlluminationV1Controller {
    nvapi: Box<dyn NvApiAccessor>,
    treats_rgbw_as_rgb: bool,
    zone_params: NvIllumZoneControlParams,
    state: ControllerState,
}

impl NvidiaIlluminationV1Controller {
    pub fn open(
        mut nvapi: Box<dyn NvApiAccessor>,
        treats_rgbw_as_rgb: bool,
        dev_name: impl Into<String>,
    ) -> Result<Self> {
        let mut zone_params = NvIllumZoneControlParams::default();
        nvapi.zone_get_control(&mut zone_params)?;

        let mut zones = Vec::with_capacity(zone_params.zones.len());
        let mut leds = Vec::with_capacity(zone_params.zones.len());
        let mut colors = Vec::with_capacity(zone_params.zones.len());

        for (idx, z) in zone_params.zones.iter().enumerate() {
            zones.push(Zone {
                name: format!("{idx} - {}", z.zone_type.display_suffix()),
                zone_type: ZoneType::Single,
                start_idx: idx,
                leds_count: 1,
                leds_min: 1,
                leds_max: 1,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            });
            leds.push(Led {
                name: "Entire Zone".into(),
                value: idx as u32,
            });
            colors.push(RgbColor::from_rgb(z.r, z.g, z.b));
        }

        let mut state = ControllerState {
            name: dev_name.into(),
            vendor: "NVIDIA".into(),
            description: "NVIDIA Illumination RGB GPU Device".into(),
            version: String::new(),
            serial: String::new(),
            location: "NVAPI".into(),
            device_type: DeviceType::Gpu,
            flags: ControllerFlags::LOCAL,
            modes: vec![
                Mode {
                    name: "Off".into(),
                    value: NVIDIA_ILLUMINATION_OFF,
                    flags: ModeFlags::empty(),
                    color_mode: ModeColorMode::None,
                    ..Default::default()
                },
                Mode {
                    name: "Direct".into(),
                    value: NVIDIA_ILLUMINATION_DIRECT,
                    flags: ModeFlags::HAS_BRIGHTNESS | ModeFlags::HAS_PER_LED_COLOR,
                    brightness_min: 0,
                    brightness_max: 100,
                    brightness: 100,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                },
            ],
            active_mode: 1,
            zones,
            leds,
            colors,
        };
        state.setup_colors();
        // Restore initial colors read from hardware
        for (i, z) in zone_params.zones.iter().enumerate() {
            if i < state.colors.len() {
                state.colors[i] = RgbColor::from_rgb(z.r, z.g, z.b);
            }
        }

        Ok(Self {
            nvapi,
            treats_rgbw_as_rgb,
            zone_params,
            state,
        })
    }

    fn apply_zone(&mut self, zone_idx: usize) -> Result<()> {
        self.nvapi.zone_get_control(&mut self.zone_params)?;
        let Some(zone) = self.zone_params.zones.get_mut(zone_idx) else {
            return Ok(());
        };
        let active = &self.state.modes[self.state.active_mode];
        let mode_val = active.value;
        let brightness = active.brightness.min(100) as u8;
        let c = self
            .state
            .colors
            .get(zone_idx)
            .copied()
            .unwrap_or(RgbColor::BLACK);

        zone.ctrl_mode = NvIllumCtrlMode::ManualRgb;
        match mode_val {
            NVIDIA_ILLUMINATION_OFF => {
                zone.r = 0;
                zone.g = 0;
                zone.b = 0;
                zone.w = 0;
                zone.brightness_pct = 0;
            }
            _ => {
                let mut r = c.r();
                let mut g = c.g();
                let mut b = c.b();
                let mut w = 0u8;
                match zone.zone_type {
                    NvIllumZoneType::Rgb => {
                        zone.r = r;
                        zone.g = g;
                        zone.b = b;
                        zone.brightness_pct = brightness;
                    }
                    NvIllumZoneType::Rgbw => {
                        if !self.treats_rgbw_as_rgb {
                            let min_rgb = r.min(g).min(b);
                            let max_rgb = r.max(g).max(b);
                            if max_rgb.saturating_sub(min_rgb) <= 10 {
                                r = 0;
                                g = 0;
                                b = 0;
                                w = ((max_rgb as u16 + min_rgb as u16) / 2) as u8;
                            }
                        }
                        zone.r = r;
                        zone.g = g;
                        zone.b = b;
                        zone.w = w;
                        zone.brightness_pct = brightness;
                    }
                    NvIllumZoneType::SingleColor | NvIllumZoneType::ColorFixed => {
                        zone.brightness_pct = if [r, g, b, w] == [0, 0, 0, 0] {
                            0
                        } else {
                            brightness
                        };
                    }
                    NvIllumZoneType::Invalid => {}
                }
            }
        }
        self.nvapi.zone_set_control(&self.zone_params)
    }
}

impl RgbController for NvidiaIlluminationV1Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let count = self.zone_params.zones.len();
        for idx in 0..count {
            self.apply_zone(idx)?;
        }
        Ok(())
    }

    fn device_update_zone_leds(&mut self, zone_idx: usize) -> Result<()> {
        self.apply_zone(zone_idx)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

#[cfg(target_os = "windows")]
pub fn detect_nvidia_illumination() -> Vec<Box<dyn RgbController>> {
    // Windows NVAPI dynamic loader (`nvapi64.dll` / `NvAPI_GPU_ClientIllumZones*`)
    Vec::new()
}

#[cfg(not(target_os = "windows"))]
pub fn detect_nvidia_illumination() -> Vec<Box<dyn RgbController>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct MockNvApi {
        state: Arc<Mutex<NvIllumZoneControlParams>>,
        sets: Arc<Mutex<Vec<NvIllumZoneControlParams>>>,
    }

    impl NvApiAccessor for MockNvApi {
        fn zone_get_control(&mut self, params: &mut NvIllumZoneControlParams) -> Result<()> {
            *params = self.state.lock().unwrap().clone();
            Ok(())
        }

        fn zone_set_control(&mut self, params: &NvIllumZoneControlParams) -> Result<()> {
            *self.state.lock().unwrap() = params.clone();
            self.sets.lock().unwrap().push(params.clone());
            Ok(())
        }
    }

    #[test]
    fn nvidia_illum_pci_lookup_and_rgbw_white_channel() {
        let dev = lookup_nvidia_illum_pci(0x10DE, 0x2206, 0x10DE, 0x1467).unwrap();
        assert_eq!(dev.name, "NVIDIA GeForce RTX 3080 FE");
        assert!(!dev.treats_rgbw_as_rgb);

        let mock = MockNvApi {
            state: Arc::new(Mutex::new(NvIllumZoneControlParams {
                version: NVAPI_ILLUM_ZONE_CONTROL_VERSION,
                b_default: false,
                zones: vec![
                    NvIllumZoneState {
                        zone_type: NvIllumZoneType::Rgbw,
                        ctrl_mode: NvIllumCtrlMode::ManualRgb,
                        r: 0,
                        g: 0,
                        b: 0,
                        w: 0,
                        brightness_pct: 100,
                    },
                    NvIllumZoneState {
                        zone_type: NvIllumZoneType::SingleColor,
                        ctrl_mode: NvIllumCtrlMode::ManualRgb,
                        r: 0,
                        g: 0,
                        b: 0,
                        w: 0,
                        brightness_pct: 50,
                    },
                ],
            })),
            sets: Arc::new(Mutex::new(Vec::new())),
        };

        let mut ctrl =
            NvidiaIlluminationV1Controller::open(Box::new(mock.clone()), dev.treats_rgbw_as_rgb, dev.name)
                .unwrap();
        assert_eq!(ctrl.state().zones[0].name, "0 - RGBW");
        assert_eq!(ctrl.state().zones[1].name, "1 - SINGLE COLOR");

        // Near-white RGB (200, 204, 202) triggers white-channel extraction on RGBW zone
        ctrl.state_mut().set_led(0, RgbColor::from_rgb(200, 204, 202)).unwrap();
        ctrl.state_mut().set_led(1, RgbColor::BLACK).unwrap();
        ctrl.device_update_leds().unwrap();

        let sets = mock.sets.lock().unwrap();
        let last = sets.last().unwrap();
        assert_eq!(last.zones[0].r, 0);
        assert_eq!(last.zones[0].g, 0);
        assert_eq!(last.zones[0].b, 0);
        assert_eq!(last.zones[0].w, 202);
        assert_eq!(last.zones[1].brightness_pct, 0);
    }
}
