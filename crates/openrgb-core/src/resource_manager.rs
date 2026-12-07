use anyhow::Result;
use hidapi::HidApi;
use parking_lot::{Mutex, RwLock};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{info, warn};

use crate::controller::RgbController;
use crate::i2c_linux::{I2cBusInfo, enumerate_i2c_buses};
use crate::profile::ProfileManager;
use crate::settings::SettingsManager;
use crate::transport::{HidDeviceInfo, enumerate_hid_devices};

/// A detector callback inspects available HID devices and returns discovered controllers.
pub type HidDetectorFn =
    Box<dyn Fn(&HidApi, &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// A detector callback inspects available Linux I2C/SMBus adapters and returns discovered controllers.
pub type I2cDetectorFn =
    Box<dyn Fn(&[I2cBusInfo]) -> Vec<Box<dyn RgbController>> + Send + Sync>;

/// Central hub managing detected RGB controllers, profiles, and settings.
pub struct ResourceManager {
    controllers: RwLock<Vec<Arc<Mutex<Box<dyn RgbController>>>>>,
    detectors: RwLock<Vec<(String, HidDetectorFn)>>,
    i2c_detectors: RwLock<Vec<(String, I2cDetectorFn)>>,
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
            i2c_detectors: RwLock::new(Vec::new()),
            settings: RwLock::new(settings),
            profiles: RwLock::new(profiles),
        })
    }

    pub fn register_hid_detector(&self, name: impl Into<String>, detector: HidDetectorFn) {
        self.detectors.write().push((name.into(), detector));
    }

    pub fn register_i2c_detector(&self, name: impl Into<String>, detector: I2cDetectorFn) {
        self.i2c_detectors.write().push((name.into(), detector));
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

        let mut discovered: Vec<Arc<Mutex<Box<dyn RgbController>>>> = Vec::new();
        let detectors = self.detectors.read();
        for (name, detector) in detectors.iter() {
            let found = detector(&api, &devices);
            if !found.is_empty() {
                info!("Detector '{}' found {} controller(s)", name, found.len());
                for ctrl in found {
                    discovered.push(Arc::new(Mutex::new(ctrl)));
                }
            }
        }

        let i2c_buses = enumerate_i2c_buses();
        if !i2c_buses.is_empty() {
            info!("Enumerated {} I2C/SMBus adapter(s)", i2c_buses.len());
            let i2c_detectors = self.i2c_detectors.read();
            for (name, detector) in i2c_detectors.iter() {
                let found = detector(&i2c_buses);
                if !found.is_empty() {
                    info!("I2C Detector '{}' found {} controller(s)", name, found.len());
                    for ctrl in found {
                        discovered.push(Arc::new(Mutex::new(ctrl)));
                    }
                }
            }
        }

        // Restore persisted zone sizes (including any imported from legacy Configuration.json)
        let saved_sizes = self.settings.read().load_zone_sizes();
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
            warn!("No physical RGB controllers detected (check udev permissions if devices are connected)");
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
