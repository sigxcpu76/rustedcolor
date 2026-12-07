use anyhow::Result;
#[cfg(target_os = "linux")]
use rustedcolor_core::{LinuxScsiSg, NativeSysfsTransport, enumerate_scsi_sg_devices};
#[cfg(target_os = "windows")]
use rustedcolor_core::WindowsSptiScsi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, Led, Mode, ModeColorMode, ModeFlags, RgbColor,
    RgbController, ScsiTransport, SysfsTransport, Zone, ZoneType,
};
use std::path::Path;
use tracing::debug;

pub const SEAGATE_MODE_STATIC: i32 = 0x01;
pub const SEAGATE_MODE_BLINK: i32 = 0x02;
pub const SEAGATE_MODE_BREATHING: i32 = 0x03;
pub const SEAGATE_MODE_SPECTRUM: i32 = 0x05;

pub struct SeagateController {
    scsi: Box<dyn ScsiTransport>,
    state: ControllerState,
}

impl SeagateController {
    pub fn new(scsi: Box<dyn ScsiTransport>) -> Self {
        let location = format!("SCSI: {}", scsi.device_path());
        let modes = vec![
            Mode {
                name: "Direct".into(),
                value: SEAGATE_MODE_STATIC,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Flashing".into(),
                value: SEAGATE_MODE_BLINK,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Breathing".into(),
                value: SEAGATE_MODE_BREATHING,
                flags: ModeFlags::HAS_PER_LED_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            },
            Mode {
                name: "Spectrum Cycle".into(),
                value: SEAGATE_MODE_SPECTRUM,
                flags: ModeFlags::HAS_RANDOM_COLOR | ModeFlags::MANUAL_SAVE,
                color_mode: ModeColorMode::Random,
                ..Default::default()
            },
        ];

        let leds = (0..6)
            .map(|i| Led {
                name: "LED Strip LED".into(),
                value: i,
            })
            .collect();

        let mut state = ControllerState {
            name: "Seagate Device".into(),
            vendor: "Seagate".into(),
            description: "Seagate Device".into(),
            version: String::new(),
            serial: String::new(),
            location,
            device_type: DeviceType::Storage,
            flags: ControllerFlags::LOCAL,
            modes,
            active_mode: 0,
            zones: vec![Zone {
                name: "LED Strip".into(),
                zone_type: ZoneType::Linear,
                start_idx: 0,
                leds_count: 6,
                leds_min: 6,
                leds_max: 6,
                matrix_map: None,
                segments: Vec::new(),
                flags: 0,
            }],
            leds,
            colors: vec![RgbColor::BLACK; 6],
        };
        state.setup_colors();

        Self { scsi, state }
    }

    fn send_packet(&mut self, packet: &[u8]) -> Result<()> {
        let cdb = [
            0xD2,
            b'S',
            b'e',
            b't',
            b'L',
            b'e',
            b'd',
            0x00,
            0x00,
            0x30,
            packet.len() as u8,
            0x00,
        ];
        self.scsi.send_cdb(&cdb, Some(packet), None)?;
        Ok(())
    }

    pub fn set_led_static(&mut self, led_id: u8, r: u8, g: u8, b: u8, save: bool) -> Result<()> {
        let save_byte = if save { 0x03 } else { 0x00 };
        let data = [
            0x0E,
            0x00,
            0x01,
            0x09,
            0x01,
            0x06,
            led_id,
            SEAGATE_MODE_STATIC as u8,
            save_byte,
            r,
            g,
            b,
            0xFF,
            0xFF,
        ];
        self.send_packet(&data)
    }

    pub fn set_led_blink(&mut self, led_id: u8, r: u8, g: u8, b: u8, save: bool) -> Result<()> {
        let save_byte = if save { 0x03 } else { 0x00 };
        let data = [
            0x10,
            0x00,
            0x01,
            0x09,
            0x01,
            0x06,
            led_id,
            SEAGATE_MODE_BLINK as u8,
            save_byte,
            0x10,
            0x10,
            r,
            g,
            b,
            0xFF,
            0xFF,
        ];
        self.send_packet(&data)
    }

    pub fn set_led_breathing(&mut self, led_id: u8, r: u8, g: u8, b: u8, save: bool) -> Result<()> {
        let save_byte = if save { 0x03 } else { 0x00 };
        let data = [
            0x14,
            0x00,
            0x01,
            0x09,
            0x01,
            0x06,
            led_id,
            SEAGATE_MODE_BREATHING as u8,
            save_byte,
            0x0F,
            0x0F,
            0x0F,
            0x0F,
            r,
            g,
            b,
            0xFF,
            0xFF,
            0xFF,
            0x00,
        ];
        self.send_packet(&data)
    }

    pub fn set_leds_spectrum(&mut self, led_id: u8, _save: bool) -> Result<()> {
        let data = [
            0x0A,
            0x00,
            0x01,
            0x09,
            0x01,
            0x06,
            led_id,
            SEAGATE_MODE_SPECTRUM as u8,
            0x02,
            0xB4,
        ];
        self.send_packet(&data)
    }

    fn update_single(&mut self, led_idx: usize, save: bool) -> Result<()> {
        let c = self
            .state
            .colors
            .get(led_idx)
            .copied()
            .unwrap_or(RgbColor::BLACK);
        let mode_val = self.state.modes[self.state.active_mode].value;
        match mode_val {
            SEAGATE_MODE_STATIC => {
                self.set_led_static(led_idx as u8, c.r(), c.g(), c.b(), save)?;
            }
            SEAGATE_MODE_BLINK => {
                self.set_led_blink(led_idx as u8, c.r(), c.g(), c.b(), save)?;
            }
            SEAGATE_MODE_BREATHING => {
                self.set_led_breathing(led_idx as u8, c.r(), c.g(), c.b(), save)?;
            }
            SEAGATE_MODE_SPECTRUM => {
                self.set_leds_spectrum(led_idx as u8, save)?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl RgbController for SeagateController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let count = self.state.leds.len();
        for idx in 0..count {
            self.update_single(idx, false)?;
        }
        Ok(())
    }

    fn device_update_single_led(&mut self, led_idx: usize) -> Result<()> {
        self.update_single(led_idx, false)
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }

    fn device_save_mode(&mut self) -> Result<()> {
        let count = self.state.leds.len();
        for idx in 0..count {
            self.update_single(idx, true)?;
        }
        Ok(())
    }
}

fn matches_firecuda_sysfs(sysfs: &dyn SysfsTransport, sg_dev_path: &str) -> Option<bool> {
    let sg_name = Path::new(sg_dev_path).file_name()?.to_str()?;
    let sys_dev = Path::new("/sys/class/scsi_generic")
        .join(sg_name)
        .join("device");
    let vendor = sysfs.read_to_string(&sys_dev.join("vendor")).ok()?;
    let model = sysfs.read_to_string(&sys_dev.join("model")).ok()?;
    Some(vendor.trim().starts_with("Seagate") && model.trim().starts_with("FireCuda HDD"))
}

pub fn detect_seagate_with(
    sysfs: Option<&dyn SysfsTransport>,
    dev_paths: &[String],
    mut open_scsi: impl FnMut(&str) -> Result<Box<dyn ScsiTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    for path in dev_paths {
        // When sysfs metadata is present, filter before opening /dev/sg* (matches upstream scsiapi_linux.c).
        if let Some(s) = sysfs
            && let Some(is_match) = matches_firecuda_sysfs(s, path)
            && !is_match
        {
            continue;
        }
        let Ok(dev) = open_scsi(path) else {
            debug!("Cannot open SCSI device '{path}' (udev permissions?)");
            continue;
        };
        let Ok((vendor, product)) = dev.inquiry() else {
            continue;
        };
        if vendor.starts_with("Seagate") && product.starts_with("FireCuda HDD") {
            found.push(Box::new(SeagateController::new(dev)));
        }
    }
    found
}

#[cfg(target_os = "linux")]
pub fn detect_seagate() -> Vec<Box<dyn RgbController>> {
    let paths = enumerate_scsi_sg_devices();
    let sysfs = NativeSysfsTransport;
    detect_seagate_with(Some(&sysfs), &paths, |p| Ok(Box::new(LinuxScsiSg::open(p)?)))
}

#[cfg(not(target_os = "linux"))]
pub fn detect_seagate() -> Vec<Box<dyn RgbController>> {
    #[cfg(target_os = "windows")]
    {
        let _: fn(String) -> Result<WindowsSptiScsi> = WindowsSptiScsi::open;
        Vec::new()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustedcolor_core::mock_transport::{MockScsiTransport, MockSysfsTransport};

    #[test]
    fn seagate_firecuda_scsi_cdb_and_modes() {
        let sysfs = MockSysfsTransport::new();
        sysfs.set_file("/sys/class/scsi_generic/sg0/device/vendor", "Samsung\n");
        sysfs.set_file("/sys/class/scsi_generic/sg0/device/model", "SSD 990\n");
        sysfs.set_file("/sys/class/scsi_generic/sg1/device/vendor", "Seagate\n");
        sysfs.set_file("/sys/class/scsi_generic/sg1/device/model", "FireCuda HDD\n");

        let mock_sg1 = MockScsiTransport::new("/dev/sg1", "Seagate", "FireCuda HDD");
        let mock_clone = mock_sg1.clone();
        let mut opened_sg0 = false;

        let mut ctrls = detect_seagate_with(
            Some(&sysfs),
            &["/dev/sg0".into(), "/dev/sg1".into()],
            |p| {
                if p == "/dev/sg0" {
                    opened_sg0 = true;
                }
                Ok(Box::new(mock_clone.clone()))
            },
        );
        assert!(!opened_sg0);
        assert_eq!(ctrls.len(), 1);

        let ctrl = &mut ctrls[0];
        assert_eq!(ctrl.state().device_type, DeviceType::Storage);
        assert_eq!(ctrl.state().leds.len(), 6);

        ctrl.state_mut().set_led(2, RgbColor::from_rgb(0x12, 0x34, 0x56)).unwrap();
        ctrl.device_update_single_led(2).unwrap();

        ctrl.state_mut().active_mode = 2; // Breathing
        ctrl.device_save_mode().unwrap();

        let cdbs = mock_sg1.cdbs();
        // First CDB: static led 2
        assert_eq!(
            cdbs[0].0,
            vec![0xD2, b'S', b'e', b't', b'L', b'e', b'd', 0x00, 0x00, 0x30, 0x0E, 0x00]
        );
        assert_eq!(
            cdbs[0].1.as_ref().unwrap(),
            &vec![0x0E, 0x00, 0x01, 0x09, 0x01, 0x06, 2, 0x01, 0x00, 0x12, 0x34, 0x56, 0xFF, 0xFF]
        );
        // Breathing save CDB for led 2 (index 1 + 2 = 3)
        assert_eq!(
            cdbs[3].0,
            vec![0xD2, b'S', b'e', b't', b'L', b'e', b'd', 0x00, 0x00, 0x30, 0x14, 0x00]
        );
        assert_eq!(cdbs[3].1.as_ref().unwrap()[8], 0x03);
    }
}
