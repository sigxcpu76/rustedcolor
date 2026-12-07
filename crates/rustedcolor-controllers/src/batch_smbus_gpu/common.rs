use rustedcolor_core::{
    I2cBusInfo, I2cTransport, LinuxI2cBus, RgbController, SettingsManager,
};
use tracing::debug;

#[derive(Copy, Clone, Debug)]
pub struct PciGpuEntry<V: Copy + 'static = ()> {
    pub name: &'static str,
    pub pci_vendor: u16,
    pub pci_device: u16,
    pub pci_subsystem_vendor: u16,
    pub pci_subsystem_device: u16,
    pub i2c_addr: u8,
    pub variant: V,
}

impl<V: Copy + 'static> PciGpuEntry<V> {
    pub const fn matches(&self, bus: &I2cBusInfo) -> bool {
        bus.pci_vendor == self.pci_vendor
            && bus.pci_device == self.pci_device
            && bus.pci_subsystem_vendor == self.pci_subsystem_vendor
            && bus.pci_subsystem_device == self.pci_subsystem_device
    }
}

/// Extract port_id from Linux I2C adapter name, matching upstream `i2c_smbus_linux.cpp`.
pub fn bus_port_id(bus: &I2cBusInfo) -> Option<u16> {
    let prefixes = [
        "NVIDIA i2c adapter ",
        "AMDGPU DM aux hw bus ",
        "SMBus PIIX4 adapter port ",
    ];
    for prefix in prefixes {
        if let Some(rest) = bus.name.strip_prefix(prefix) {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(port) = digits.parse::<u16>() {
                return Some(port);
            }
        }
    }
    None
}

/// Match upstream `i2c_amd_gpu.h` `is_amd_gpu_i2c_bus`.
pub fn is_amd_gpu_i2c_bus(bus: &I2cBusInfo) -> bool {
    const PREFIXES: &[&str] = &[
        "AMD ADL",
        "AMDGPU DM i2c OEM bus",
        "AMDGPU i2c bit bus OEM 0x97",
    ];
    PREFIXES.iter().any(|p| bus.name.starts_with(p))
}

pub fn format_i2c_location(bus: &dyn I2cTransport, addr: u8) -> String {
    if bus.dev_path().is_empty() {
        format!("I2C: {}, address 0x{:02X}", bus.bus_name(), addr)
    } else {
        format!(
            "I2C: {} ({}), address 0x{:02X}",
            bus.bus_name(),
            bus.dev_path(),
            addr
        )
    }
}

pub fn detect_i2c_pci_entries<V, F>(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
    entries: &[PciGpuEntry<V>],
    mut probe: F,
) -> Vec<Box<dyn RgbController>>
where
    V: Copy + 'static,
    F: FnMut(&I2cBusInfo, &PciGpuEntry<V>, Box<dyn I2cTransport>) -> Vec<Box<dyn RgbController>>,
{
    let mut found = Vec::new();
    for entry in entries {
        if !settings.is_detector_enabled(entry.name) {
            continue;
        }
        for bus in buses {
            if entry.matches(bus) {
                match LinuxI2cBus::open(bus.clone()) {
                    Ok(i2c) => {
                        found.extend(probe(bus, entry, Box::new(i2c)));
                    }
                    Err(e) => {
                        debug!(
                            "Cannot open I2C bus {} for '{}': {}",
                            bus.dev_path.display(),
                            entry.name,
                            e
                        );
                    }
                }
            }
        }
    }
    found
}

#[cfg(test)]
pub fn detect_i2c_pci_entries_with_factory<V, T, P>(
    buses: &[I2cBusInfo],
    entries: &[PciGpuEntry<V>],
    mut make_transport: T,
    mut probe: P,
) -> Vec<Box<dyn RgbController>>
where
    V: Copy + 'static,
    T: FnMut(&I2cBusInfo, &PciGpuEntry<V>) -> Box<dyn I2cTransport>,
    P: FnMut(&I2cBusInfo, &PciGpuEntry<V>, Box<dyn I2cTransport>) -> Vec<Box<dyn RgbController>>,
{
    let mut found = Vec::new();
    for entry in entries {
        for bus in buses {
            if entry.matches(bus) {
                let transport = make_transport(bus, entry);
                found.extend(probe(bus, entry, transport));
            }
        }
    }
    found
}
