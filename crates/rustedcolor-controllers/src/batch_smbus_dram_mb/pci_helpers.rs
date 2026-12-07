use rustedcolor_core::I2cBusInfo;

pub const AMD_VEN: u16 = 0x1022;
pub const AMD_GPU_VEN: u16 = 0x1002;
pub const INTEL_VEN: u16 = 0x8086;
pub const NVIDIA_VEN: u16 = 0x10DE;

pub const AMD_FCH_SMBUS_DEV: u16 = 0x790B;

pub const INTEL_DRAM_SMBUS_DEVS: &[u16] = &[
    0x3A30, // ICH10
    0xA123, // Sunrise Point-H
    0x2085, // Skylake-X PCU
    0xA2A3, // Kaby Lake-H
    0xA323, // Cannon Lake-H
    0x06A3, // Comet Lake-H
    0xA3A3, // Comet Lake-V
    0x43A3, // Tiger Lake
    0x7AA3, // Alder Lake
    0x7A23, // Raptor Lake
    0x7F23, // Arrow Lake
];

pub const ASROCK_SUB_VEN: u16 = 0x1849;
pub const ASUS_SUB_VEN: u16 = 0x1043;
pub const EVGA_SUB_VEN: u16 = 0x3842;
pub const GIGABYTE_SUB_VEN: u16 = 0x1458;

/// Matches upstream `IF_DRAM_SMBUS(ven, dev)` macro in `pci_ids.h`.
pub fn is_dram_smbus(pci_vendor: u16, pci_device: u16) -> bool {
    (pci_vendor == AMD_VEN && pci_device == AMD_FCH_SMBUS_DEV)
        || (pci_vendor == INTEL_VEN && INTEL_DRAM_SMBUS_DEVS.contains(&pci_device))
}

/// Matches upstream `IF_MOBO_SMBUS(ven, dev)` macro in `pci_ids.h`.
pub fn is_mobo_smbus(pci_vendor: u16, pci_device: u16) -> bool {
    pci_vendor == 0
        || (pci_vendor == 0xFFFF && pci_device == 0xFFFF)
        || is_dram_smbus(pci_vendor, pci_device)
}

/// Matches upstream `is_amd_gpu_i2c_bus` in `i2c_amd_gpu.h`.
pub fn is_amd_gpu_i2c_bus(bus_name: &str) -> bool {
    bus_name.starts_with("AMD ADL")
        || bus_name.starts_with("AMDGPU DM i2c OEM bus")
        || bus_name.starts_with("AMDGPU i2c bit bus OEM 0x97")
}

/// Matches upstream `is_intel_gpu_i2c_bus` in `i2c_intel_gpu.h`.
pub fn is_intel_gpu_i2c_bus(pci_vendor: u16, bus_name: &str) -> bool {
    pci_vendor == INTEL_VEN && bus_name.starts_with("Synopsys DesignWare I2C adapter")
}

/// Matches an `I2cBusInfo` against a `(vendor, device, subvendor, subdevice)` PCI tuple.
pub fn bus_matches_pci(
    info: &I2cBusInfo,
    ven: u16,
    dev: u16,
    subven: u16,
    subdev: u16,
) -> bool {
    info.pci_vendor == ven
        && info.pci_device == dev
        && info.pci_subsystem_vendor == subven
        && info.pci_subsystem_device == subdev
}

/// Standard CRC-8 (`poly = 0x07, init = 0x00, xor_out = 0x00, no reflect`) matching `CRCPP::CRC::CRC_8()`.
pub fn crc8_smbus(data: &[u8]) -> u8 {
    let mut crc: u8 = 0x00;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}
