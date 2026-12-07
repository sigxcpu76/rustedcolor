use anyhow::{Result, bail};
#[cfg(target_os = "linux")]
use rustedcolor_core::NativeSysfsTransport;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, MatrixMap, Mode, ModeColorMode, ModeFlags,
    RgbController, SysfsTransport, Zone, ZoneType,
};
use std::path::Path;

pub const FRAMEWORK_DESKTOP_CROS_EC_DEV: &str = "/dev/cros_ec";
pub const FRAMEWORK_DESKTOP_MAX_LEDS: usize = 128;
pub const FRAMEWORK_DESKTOP_LEDS_PER_CMD: usize = 64;
pub const FRAMEWORK_DESKTOP_FAN_LEDS: u32 = 8;

pub const EC_CMD_RGBKBD_SET_COLOR: u32 = 0x013A;

const NA: u32 = u32::MAX;
const FAN_MATRIX_MAP: [u32; 9] = [
    1, 0, 7, //
    2, NA, 6, //
    3, 4, 5, //
];

/// Transport abstraction for ChromeOS Embedded Controller (`cros_ec`) RGB commands.
pub trait CrosEcTransport: Send {
    fn location(&self) -> &str;
    fn send_rgbkbd_set_color(&mut self, start: u8, colors: &[[u8; 3]]) -> Result<()>;
}

#[cfg(target_os = "linux")]
mod cros_ec_linux {
    use super::{CrosEcTransport, EC_CMD_RGBKBD_SET_COLOR};
    use anyhow::{Context, Result, bail};
    use std::fs::{File, OpenOptions};
    use std::os::fd::AsRawFd;

    #[repr(C)]
    struct CrosEcCommandV2Header {
        version: u32,
        command: u32,
        outsize: u32,
        insize: u32,
        result: u32,
    }

    #[repr(C)]
    struct CrosEcCommandV2 {
        header: CrosEcCommandV2Header,
        data: [u8; 256],
    }

    unsafe extern "C" {
        fn ioctl(
            fd: std::os::raw::c_int,
            request: std::os::raw::c_ulong,
            ...
        ) -> std::os::raw::c_int;
    }

    // _IOWR(0xEC, 0, sizeof(CrosEcCommandV2Header) = 20)
    const CROS_EC_DEV_IOCXCMD_V2: std::os::raw::c_ulong =
        (3 << 30) | ((std::mem::size_of::<CrosEcCommandV2Header>() as std::os::raw::c_ulong) << 16) | (0xEC << 8);

    pub struct LinuxCrosEcDevice {
        path: String,
        file: File,
    }

    impl LinuxCrosEcDevice {
        pub fn open(path: impl Into<String>) -> Result<Self> {
            let path = path.into();
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .with_context(|| format!("failed to open cros_ec device '{path}'"))?;
            Ok(Self { path, file })
        }
    }

    impl CrosEcTransport for LinuxCrosEcDevice {
        fn location(&self) -> &str {
            &self.path
        }

        fn send_rgbkbd_set_color(&mut self, start: u8, colors: &[[u8; 3]]) -> Result<()> {
            if colors.len() > 64 {
                bail!("cros_ec rgbkbd packet exceeds 64 LEDs ({})", colors.len());
            }
            let count = colors.len() as u8;
            let mut cmd = CrosEcCommandV2 {
                header: CrosEcCommandV2Header {
                    version: 0,
                    command: EC_CMD_RGBKBD_SET_COLOR,
                    outsize: 2 + (colors.len() as u32) * 3,
                    insize: 0,
                    result: 0,
                },
                data: [0u8; 256],
            };
            cmd.data[0] = start;
            cmd.data[1] = count;
            for (i, &[r, g, b]) in colors.iter().enumerate() {
                cmd.data[2 + i * 3] = r;
                cmd.data[2 + i * 3 + 1] = g;
                cmd.data[2 + i * 3 + 2] = b;
            }
            let ret = unsafe {
                ioctl(
                    self.file.as_raw_fd(),
                    CROS_EC_DEV_IOCXCMD_V2,
                    &mut cmd as *mut CrosEcCommandV2,
                )
            };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if cmd.header.result != 0 {
                bail!(
                    "EC_CMD_RGBKBD_SET_COLOR on '{}' returned EC error {}",
                    self.path,
                    cmd.header.result
                );
            }
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
pub use cros_ec_linux::LinuxCrosEcDevice;

pub struct FrameworkDesktopController {
    dev: Box<dyn CrosEcTransport>,
    last_led_count: usize,
    state: ControllerState,
}

impl FrameworkDesktopController {
    pub fn new(dev: Box<dyn CrosEcTransport>) -> Self {
        let location = dev.location().to_string();
        let mut state = ControllerState {
            name: "Framework Desktop".into(),
            vendor: "Framework".into(),
            description: "Framework Desktop ARGB Header (cros_ec)".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Motherboard,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones: Vec::new(),
            leds: Vec::new(),
            colors: Vec::new(),
        };
        Self::rebuild_zone(&mut state, FRAMEWORK_DESKTOP_FAN_LEDS);
        Self {
            dev,
            last_led_count: 0,
            state,
        }
    }

    fn rebuild_zone(state: &mut ControllerState, leds_count: u32) {
        let fan_layout = leds_count == FRAMEWORK_DESKTOP_FAN_LEDS;
        let zone_name = "ARGB Header".to_string();
        let leds: Vec<Led> = (0..leds_count)
            .map(|i| Led {
                name: format!("{zone_name}, LED {}", i + 1),
                value: i,
            })
            .collect();
        state.zones = vec![Zone {
            name: zone_name,
            zone_type: if fan_layout {
                ZoneType::Matrix
            } else {
                ZoneType::Linear
            },
            start_idx: 0,
            leds_count,
            leds_min: 0,
            leds_max: FRAMEWORK_DESKTOP_MAX_LEDS as u32,
            matrix_map: if fan_layout {
                Some(MatrixMap {
                    height: 3,
                    width: 3,
                    map: FAN_MATRIX_MAP.to_vec(),
                })
            } else {
                None
            },
            segments: Vec::new(),
            flags: 0,
        }];
        state.leds = leds;
        state.setup_colors();
    }
}

impl RgbController for FrameworkDesktopController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn resize_zone(&mut self, zone_idx: usize, new_size: u32) -> Result<()> {
        if zone_idx != 0 {
            bail!("zone index {} out of range", zone_idx);
        }
        if new_size > FRAMEWORK_DESKTOP_MAX_LEDS as u32 {
            bail!(
                "zone 'ARGB Header' size {} outside [0..={}]",
                new_size,
                FRAMEWORK_DESKTOP_MAX_LEDS
            );
        }
        Self::rebuild_zone(&mut self.state, new_size);
        Ok(())
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let mut send_colors: Vec<[u8; 3]> = self
            .state
            .colors
            .iter()
            .take(FRAMEWORK_DESKTOP_MAX_LEDS)
            .map(|c| c.to_rgb())
            .collect();
        let current_count = self.state.colors.len().min(FRAMEWORK_DESKTOP_MAX_LEDS);

        // Clear previously lit LEDs if the zone was shrunk.
        if send_colors.len() < self.last_led_count {
            send_colors.resize(self.last_led_count, [0, 0, 0]);
        }
        self.last_led_count = current_count;

        for (chunk_idx, chunk) in send_colors.chunks(FRAMEWORK_DESKTOP_LEDS_PER_CMD).enumerate() {
            let start = (chunk_idx * FRAMEWORK_DESKTOP_LEDS_PER_CMD) as u8;
            self.dev.send_rgbkbd_set_color(start, chunk)?;
        }
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        Ok(())
    }
}

pub fn is_framework_desktop_dmi(sysfs: &dyn SysfsTransport) -> bool {
    let vendor = sysfs
        .read_to_string(Path::new("/sys/class/dmi/id/board_vendor"))
        .or_else(|_| sysfs.read_to_string(Path::new("/sys/devices/virtual/dmi/id/board_vendor")))
        .unwrap_or_default();
    let product = sysfs
        .read_to_string(Path::new("/sys/class/dmi/id/product_name"))
        .or_else(|_| sysfs.read_to_string(Path::new("/sys/devices/virtual/dmi/id/product_name")))
        .unwrap_or_default();
    vendor.trim() == "Framework" && product.trim().starts_with("Desktop")
}

pub fn detect_framework_desktop_with(
    sysfs: &dyn SysfsTransport,
    open_cros_ec: impl FnOnce() -> Result<Box<dyn CrosEcTransport>>,
) -> Vec<Box<dyn RgbController>> {
    if !is_framework_desktop_dmi(sysfs) {
        return Vec::new();
    }
    match open_cros_ec() {
        Ok(dev) => vec![Box::new(FrameworkDesktopController::new(dev))],
        Err(_) => Vec::new(),
    }
}

#[cfg(target_os = "linux")]
pub fn detect_framework_desktop() -> Vec<Box<dyn RgbController>> {
    let sysfs = NativeSysfsTransport;
    detect_framework_desktop_with(&sysfs, || {
        Ok(Box::new(LinuxCrosEcDevice::open(
            FRAMEWORK_DESKTOP_CROS_EC_DEV,
        )?))
    })
}

#[cfg(not(target_os = "linux"))]
pub fn detect_framework_desktop() -> Vec<Box<dyn RgbController>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::RgbColor;
    use rustedcolor_core::mock_transport::MockSysfsTransport;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct MockCrosEcTransport {
        packets: Arc<Mutex<Vec<(u8, Vec<[u8; 3]>)>>>,
    }

    impl MockCrosEcTransport {
        fn packets(&self) -> Vec<(u8, Vec<[u8; 3]>)> {
            self.packets.lock().unwrap().clone()
        }
    }

    impl CrosEcTransport for MockCrosEcTransport {
        fn location(&self) -> &str {
            FRAMEWORK_DESKTOP_CROS_EC_DEV
        }

        fn send_rgbkbd_set_color(&mut self, start: u8, colors: &[[u8; 3]]) -> Result<()> {
            self.packets.lock().unwrap().push((start, colors.to_vec()));
            Ok(())
        }
    }

    #[test]
    fn framework_desktop_dmi_chunking_and_shrink() {
        let sysfs = MockSysfsTransport::new();
        sysfs.set_file("/sys/class/dmi/id/board_vendor", "Framework\n");
        sysfs.set_file("/sys/class/dmi/id/product_name", "Desktop (AMD Ryzen)\n");

        let ec = MockCrosEcTransport::default();
        let ec_clone = ec.clone();

        let mut ctrls = detect_framework_desktop_with(&sysfs, || Ok(Box::new(ec_clone)));
        assert_eq!(ctrls.len(), 1);
        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().zones[0].zone_type, ZoneType::Matrix);
        assert_eq!(ctrl.state().leds.len(), 8);

        // Resize to 70 LEDs -> switches to Linear and splits across 2 packets (64 + 6).
        ctrl.resize_zone(0, 70).unwrap();
        assert_eq!(ctrl.state().zones[0].zone_type, ZoneType::Linear);
        ctrl.state_mut().set_all_leds(RgbColor::from_rgb(10, 20, 30));
        ctrl.device_update_leds().unwrap();

        let pkts = ec.packets();
        assert_eq!(pkts.len(), 2);
        assert_eq!(pkts[0].0, 0);
        assert_eq!(pkts[0].1.len(), 64);
        assert_eq!(pkts[1].0, 64);
        assert_eq!(pkts[1].1.len(), 6);

        // Shrink back to 4 LEDs -> clears LEDs 4..70 to [0, 0, 0].
        ctrl.resize_zone(0, 4).unwrap();
        ctrl.state_mut().set_all_leds(RgbColor::from_rgb(1, 2, 3));
        ctrl.device_update_leds().unwrap();
        let pkts = ec.packets();
        assert_eq!(pkts.len(), 4);
        assert_eq!(pkts[2].1[0], [1, 2, 3]);
        assert_eq!(pkts[2].1[4], [0, 0, 0]);
        assert_eq!(pkts[3].1.len(), 6);
        assert_eq!(pkts[3].1[5], [0, 0, 0]);
    }
}
