use anyhow::Result;
use hidapi::HidApi;
use parking_lot::{Mutex, RwLock};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{info, warn};

use crate::controller::RgbController;
use crate::i2c_linux::{I2cBusInfo, enumerate_i2c_buses};
use crate::profile::ProfileManager;
use crate::serial_linux::{SerialPortInfo, enumerate_usb_serial_ports};
use crate::settings::SettingsManager;
use crate::transport::{HidDeviceInfo, enumerate_hid_devices};
use crate::udev::{UdevRuleEntry, UdevRuleKind, generate_udev_rules as render_udev_rules};
use crate::usb_linux::{UsbDeviceInfo, enumerate_usb_devices};

/// A detector callback inspects available HID devices and returns discovered controllers.
pub type HidDetectorFn =
    Box<dyn Fn(&HidApi, &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A settings-aware HID detector callback.
pub type HidSettingsDetectorFn = Box<
    dyn Fn(&HidApi, &[HidDeviceInfo], &SettingsManager) -> Vec<Box<dyn RgbController>>
        + Send
        + Sync,
>;

/// A detector callback inspects available Linux I2C/SMBus adapters and returns discovered controllers.
pub type I2cDetectorFn =
    Box<dyn Fn(&[I2cBusInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A settings-aware I2C/SMBus detector callback.
pub type I2cSettingsDetectorFn =
    Box<dyn Fn(&[I2cBusInfo], &SettingsManager) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A detector callback inspects enumerated libusb devices and returns discovered controllers.
pub type UsbDetectorFn =
    Box<dyn Fn(&[UsbDeviceInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A detector callback inspects enumerated USB serial ports and returns discovered controllers.
pub type SerialDetectorFn =
    Box<dyn Fn(&[SerialPortInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A detector callback reads `OpenRGB.json` settings (and optionally I2C buses) to create controllers.
pub type SettingsDetectorFn =
    Box<dyn Fn(&SettingsManager, &[I2cBusInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A platform detector callback reads `OpenRGB.json` settings and probes sysfs/SuperIO/SCSI/Debug devices.
pub type PlatformDetectorFn =
    Box<dyn Fn(&SettingsManager) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// Central hub managing detected RGB controllers, profiles, udev rules, and settings.
pub struct ResourceManager {
    controllers: RwLock<Vec<Arc<Mutex<Box<dyn RgbController>>>>>,
    detectors: RwLock<Vec<(String, HidDetectorFn)>>,
    hid_settings_detectors: RwLock<Vec<(String, HidSettingsDetectorFn)>>,
    i2c_detectors: RwLock<Vec<(String, I2cDetectorFn)>>,
    i2c_settings_detectors: RwLock<Vec<(String, I2cSettingsDetectorFn)>>,
    usb_detectors: RwLock<Vec<(String, UsbDetectorFn)>>,
    serial_detectors: RwLock<Vec<(String, SerialDetectorFn)>>,
    settings_detectors: RwLock<Vec<(String, SettingsDetectorFn)>>,
    platform_detectors: RwLock<Vec<(String, PlatformDetectorFn)>>,
    udev_rules: RwLock<Vec<UdevRuleEntry>>,
    pub settings: RwLock<SettingsManager>,
    pub profiles: RwLock<ProfileManager>,
}

impl ResourceManager {
    pub fn new(config_dir: Option<PathBuf>) -> Arc<Self> {
        let settings = SettingsManager::load(config_dir);
        let profiles = ProfileManager::new(settings.config_dir());
        Arc::new(Self {
            controllers: RwLock::new(Vec::new()),
            detectors: RwLock::new(Vec::new()),
            hid_settings_detectors: RwLock::new(Vec::new()),
            i2c_detectors: RwLock::new(Vec::new()),
            i2c_settings_detectors: RwLock::new(Vec::new()),
            usb_detectors: RwLock::new(Vec::new()),
            serial_detectors: RwLock::new(Vec::new()),
            settings_detectors: RwLock::new(Vec::new()),
            platform_detectors: RwLock::new(Vec::new()),
            udev_rules: RwLock::new(Vec::new()),
            settings: RwLock::new(settings),
            profiles: RwLock::new(profiles),
        })
    }

    pub fn register_hid_detector(&self, name: impl Into<String>, detector: HidDetectorFn) {
        self.detectors.write().push((name.into(), detector));
    }

    pub fn register_hid_detector_with_settings(
        &self,
        name: impl Into<String>,
        detector: HidSettingsDetectorFn,
    ) {
        self.hid_settings_detectors
            .write()
            .push((name.into(), detector));
    }

    pub fn register_i2c_detector(&self, name: impl Into<String>, detector: I2cDetectorFn) {
        self.i2c_detectors.write().push((name.into(), detector));
    }

    pub fn register_i2c_detector_with_settings(
        &self,
        name: impl Into<String>,
        detector: I2cSettingsDetectorFn,
    ) {
        self.i2c_settings_detectors
            .write()
            .push((name.into(), detector));
    }

    pub fn register_usb_detector(&self, name: impl Into<String>, detector: UsbDetectorFn) {
        self.usb_detectors.write().push((name.into(), detector));
    }

    pub fn register_serial_detector(&self, name: impl Into<String>, detector: SerialDetectorFn) {
        self.serial_detectors.write().push((name.into(), detector));
    }

    pub fn register_settings_detector(
        &self,
        name: impl Into<String>,
        detector: SettingsDetectorFn,
    ) {
        self.settings_detectors
            .write()
            .push((name.into(), detector));
    }

    pub fn register_platform_detector(
        &self,
        name: impl Into<String>,
        detector: PlatformDetectorFn,
    ) {
        self.platform_detectors
            .write()
            .push((name.into(), detector));
    }

    pub fn register_udev_rule(&self, entry: UdevRuleEntry) {
        self.udev_rules.write().push(entry);
    }

    pub fn register_usb_hid_udev_ids(
        &self,
        name: &'static str,
        ids: &[(Option<u16>, Option<u16>)],
    ) {
        let mut rules = self.udev_rules.write();
        for &(vid, pid) in ids {
            rules.push(UdevRuleKind::UsbHid { name, vid, pid });
        }
    }

    pub fn register_usb_hid_vid_pids(&self, name: &'static str, ids: &[(u16, u16)]) {
        let mut rules = self.udev_rules.write();
        for &(vid, pid) in ids {
            rules.push(UdevRuleKind::UsbHid {
                name,
                vid: Some(vid),
                pid: Some(pid),
            });
        }
    }

    pub fn generate_udev_rules(&self) -> String {
        let rules = self.udev_rules.read();
        render_udev_rules(&rules)
    }

    pub fn add_controller(&self, controller: Box<dyn RgbController>) {
        self.controllers
            .write()
            .push(Arc::new(Mutex::new(controller)));
    }

    pub fn controllers(&self) -> Vec<Arc<Mutex<Box<dyn RgbController>>>> {
        self.controllers.read().clone()
    }

    pub fn controller_count(&self) -> usize {
        self.controllers.read().len()
    }

    pub fn get_controller(&self, idx: usize) -> Option<Arc<Mutex<Box<dyn RgbController>>>> {
        self.controllers.read().get(idx).cloned()
    }

    /// Re-run all registered hardware detectors.
    pub fn detect_devices(&self) -> Result<usize> {
        let api = HidApi::new()?;
        let devices = enumerate_hid_devices(&api);
        info!("Enumerated {} HID device entries", devices.len());

        let settings = self.settings.read();
        let mut discovered: Vec<Arc<Mutex<Box<dyn RgbController>>>> = Vec::new();

        // 1. HID detectors (legacy + settings-aware)
        {
            let detectors = self.detectors.read();
            for (name, detector) in detectors.iter() {
                if !settings.is_detector_enabled(name) {
                    continue;
                }
                let found = detector(&api, &devices);
                if !found.is_empty() {
                    info!("Detector '{}' found {} controller(s)", name, found.len());
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }
        {
            let hid_settings_detectors = self.hid_settings_detectors.read();
            for (name, detector) in hid_settings_detectors.iter() {
                if !settings.is_detector_enabled(name) {
                    continue;
                }
                let found = detector(&api, &devices, &settings);
                if !found.is_empty() {
                    info!("Detector '{}' found {} controller(s)", name, found.len());
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }

        // 2. I2C/SMBus detectors (legacy + settings-aware)
        let i2c_buses = enumerate_i2c_buses();
        if !i2c_buses.is_empty() {
            info!("Enumerated {} I2C/SMBus adapter(s)", i2c_buses.len());
            {
                let i2c_detectors = self.i2c_detectors.read();
                for (name, detector) in i2c_detectors.iter() {
                    if !settings.is_detector_enabled(name) {
                        continue;
                    }
                    let found = detector(&i2c_buses);
                    if !found.is_empty() {
                        info!("I2C Detector '{}' found {} controller(s)", name, found.len());
                        for ctrl in found {
                            discovered.push(Arc::new(Mutex::new(ctrl)));
                        }
                    }
                }
            }
            {
                let i2c_settings_detectors = self.i2c_settings_detectors.read();
                for (name, detector) in i2c_settings_detectors.iter() {
                    if !settings.is_detector_enabled(name) {
                        continue;
                    }
                    let found = detector(&i2c_buses, &settings);
                    if !found.is_empty() {
                        info!("I2C Detector '{}' found {} controller(s)", name, found.len());
                        for ctrl in found {
                            discovered.push(Arc::new(Mutex::new(ctrl)));
                        }
                    }
                }
            }
        }

        // 3. Direct USB (libusb) detectors
        let usb_detectors = self.usb_detectors.read();
        if !usb_detectors.is_empty() {
            let usb_devices = enumerate_usb_devices();
            info!("Enumerated {} libusb device(s)", usb_devices.len());
            for (name, detector) in usb_detectors.iter() {
                if !settings.is_detector_enabled(name) {
                    continue;
                }
                let found = detector(&usb_devices);
                if !found.is_empty() {
                    info!("USB Detector '{}' found {} controller(s)", name, found.len());
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }

        // 4. USB serial detectors
        let serial_detectors = self.serial_detectors.read();
        if !serial_detectors.is_empty() {
            let serial_ports = enumerate_usb_serial_ports();
            info!("Enumerated {} USB serial port(s)", serial_ports.len());
            for (name, detector) in serial_detectors.iter() {
                if !settings.is_detector_enabled(name) {
                    continue;
                }
                let found = detector(&serial_ports);
                if !found.is_empty() {
                    info!(
                        "Serial Detector '{}' found {} controller(s)",
                        name,
                        found.len()
                    );
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }

        // 5. Settings-based (Network/IP & configured Serial/I2C) detectors
        {
            let settings_detectors = self.settings_detectors.read();
            for (name, detector) in settings_detectors.iter() {
                if !settings.is_detector_enabled(name) {
                    continue;
                }
                let found = detector(&settings, &i2c_buses);
                if !found.is_empty() {
                    info!(
                        "Settings Detector '{}' found {} controller(s)",
                        name,
                        found.len()
                    );
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }

        // 6. Platform detectors (Linux sysfs/SuperIO/SCSI/Debug)
        {
            let platform_detectors = self.platform_detectors.read();
            for (name, detector) in platform_detectors.iter() {
                if !settings.is_detector_enabled(name) {
                    continue;
                }
                let found = detector(&settings);
                if !found.is_empty() {
                    info!(
                        "Platform Detector '{}' found {} controller(s)",
                        name,
                        found.len()
                    );
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }

        // 7. Restore persisted zone sizes (including any imported from legacy Configuration.json)
        let saved_sizes = settings.load_zone_sizes();
        drop(settings);

        for ctrl_arc in &discovered {
            let mut ctrl = ctrl_arc.lock();
            let cname = ctrl.state().name.clone();
            if let Some(zmap) = saved_sizes.get(&cname) {
                let zone_names: Vec<(usize, String, bool)> = ctrl
                    .state()
                    .zones
                    .iter()
                    .enumerate()
                    .map(|(i, z)| (i, z.name.clone(), z.is_resizable()))
                    .collect();
                for (z_idx, zname, resizable) in zone_names {
                    if resizable && let Some(&sz) = zmap.get(&zname) {
                        if let Err(e) = ctrl.resize_zone(z_idx, sz) {
                            warn!("Failed to restore zone '{}' size {}: {e}", zname, sz);
                        } else if sz > 0 {
                            info!("Restored '{}' zone '{}' -> {} LEDs", cname, zname, sz);
                        }
                    }
                }
            }
        }

        let count = discovered.len();
        *self.controllers.write() = discovered;
        if count == 0 {
            warn!(
                "No physical RGB controllers detected (check udev permissions if devices are connected)"
            );
        }
        Ok(count)
    }

    /// Persist all resizable zone LED counts to `<config_dir>/rust_zone_sizes.json`.
    pub fn save_zone_sizes(&self) -> Result<()> {
        let mut sizes = self.settings.read().load_zone_sizes();
        for ctrl_arc in self.controllers() {
            let ctrl = ctrl_arc.lock();
            let st = ctrl.state();
            let entry = sizes.entry(st.name.clone()).or_default();
            for z in &st.zones {
                if z.is_resizable() {
                    entry.insert(z.name.clone(), z.leds_count);
                }
            }
        }
        self.settings.read().save_zone_sizes(&sizes)
    }
}
