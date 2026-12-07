use anyhow::Result;
use rustedcolor_core::{
    DeviceType, I2cBusInfo, I2cTransport, LinuxI2cBus, RgbController, ScsiTransport,
    SettingsManager, enumerate_scsi_sg_devices, read_dmi_board_name,
};
#[cfg(target_os = "linux")]
use rustedcolor_core::LinuxScsiSg;

use crate::ene_smbus_dram::{
    AURA_MOBO_ADDRESSES, EneIoBackend, EneSmbusDramController, read_ene_enable_save,
    test_ene_smbus_controller,
};

use super::pci_helpers::{ASUS_SUB_VEN, bus_matches_pci, is_mobo_smbus};

#[derive(Copy, Clone, Debug)]
pub struct EneGpuPciEntry {
    pub name: &'static str,
    pub pci_vendor: u16,
    pub pci_device: u16,
    pub pci_subsystem_vendor: u16,
    pub pci_subsystem_device: u16,
    pub i2c_addr: u8,
}

pub const ENE_GPU_PCI_TABLE: &[EneGpuPciEntry] = &[
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3050 Gaming", pci_vendor: 0x10DE, pci_device: 0x2507, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8872, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3060 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2503, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87FB, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3060 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2503, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87F5, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3060 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2487, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8865, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3060 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2504, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8816, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3060 Gaming", pci_vendor: 0x10DE, pci_device: 0x2503, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87F4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3060 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2503, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87F3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3060 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2504, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8818, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3060 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2504, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8821, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3060 Ti V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x883E, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3060 Ti OC", pci_vendor: 0x10DE, pci_device: 0x24C9, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88AC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3060 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2486, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87CA, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3060 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2486, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87CB, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3060 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2486, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87C6, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3060 Ti OC", pci_vendor: 0x10DE, pci_device: 0x2486, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87BA, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3060 Ti OC", pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8827, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3060 Ti V2 OC", pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8834, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3060 Ti V2 OC", pci_vendor: 0x10DE, pci_device: 0x2489, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8835, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 OC", pci_vendor: 0x10DE, pci_device: 0x2484, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87B8, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2484, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87B9, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 White OC", pci_vendor: 0x10DE, pci_device: 0x2484, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87E0, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 V2 Gaming", pci_vendor: 0x10DE, pci_device: 0x2488, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x882D, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2488, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x882C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 V2 White OC", pci_vendor: 0x10DE, pci_device: 0x2488, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8832, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 Gaming", pci_vendor: 0x10DE, pci_device: 0x2484, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87C2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2484, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87C1, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2484, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87BE, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3070 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2488, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8842, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS KO GeForce RTX 3070 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2488, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8843, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2488, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8825, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2482, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x880E, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 Ti V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2482, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8812, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 Ti V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2207, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88BD, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 Ti V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2207, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88BC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2482, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8813, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 Gaming", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87C4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 Gaming", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87B2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG GeForce RTX 3080 GUNDAM EDITION", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87CE, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87B0, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 Gaming", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87AA, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87AC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 White OC", pci_vendor: 0x10DE, pci_device: 0x2206, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87D1, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 V2 Gaming", pci_vendor: 0x10DE, pci_device: 0x2216, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x882F, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2216, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x882E, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 V2 White OC", pci_vendor: 0x10DE, pci_device: 0x2216, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8830, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 V2 Gaming OC ", pci_vendor: 0x10DE, pci_device: 0x2216, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8822, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2216, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x882B, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 V2 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2216, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8823, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 12G Gaming", pci_vendor: 0x10DE, pci_device: 0x220A, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x886F, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 12G Gaming OC", pci_vendor: 0x10DE, pci_device: 0x220A, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x886E, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 12G", pci_vendor: 0x10DE, pci_device: 0x220A, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x886C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 12G OC", pci_vendor: 0x10DE, pci_device: 0x220A, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x886B, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3080 12G OC EVA EDITION", pci_vendor: 0x10DE, pci_device: 0x220A, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8887, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3090 OC EVA EDITION", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8886, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3090 GUNDAM EDITION", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87CD, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 Ti Gaming", pci_vendor: 0x10DE, pci_device: 0x2208, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8803, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3080 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2208, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8802, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG GeForce RTX STRIX 3080 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2208, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8807, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC GeForce RTX 3080 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2208, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8809, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3090 Gaming", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87AD, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3090 Gaming", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87C5, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87AF, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 3090 Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87D9, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87B5, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2204, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x87B3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3090 Ti Gaming", pci_vendor: 0x10DE, pci_device: 0x2203, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8875, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 3090 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2203, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8874, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC GeForce RTX 3090 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2203, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8870, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4060 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2803, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88F6, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4060 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2882, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8908, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4060 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2803, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88FB, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Gaming", pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88DE, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88DF, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88EB, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88EC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 SUPER Gaming", pci_vendor: 0x10DE, pci_device: 0x2783, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8952, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2786, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88F3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 SUPER Gaming", pci_vendor: 0x10DE, pci_device: 0x2783, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8973, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2783, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8972, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti Gaming", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88A4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti Gaming", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88DD, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88A3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88DC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8935, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2705, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8958, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2705, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8957, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti SUPER Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2705, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x895B, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4070 Ti SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2689, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89B0, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 Ti Gaming", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88A6, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88E5, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2782, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88A7, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 Ti SUPER Gaming", pci_vendor: 0x10DE, pci_device: 0x2705, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x896B, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4070 Ti SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2705, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x896D, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 Gaming", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88C0, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 Gaming White", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88C9, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88C8, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88BF, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x889F, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 Gaming", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88A2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 Gaming", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88CB, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88CA, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2704, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88A1, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 SUPER Gaming", pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8963, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 SUPER OC", pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8964, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 SUPER White", pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8969, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4080 SUPER White OC", pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8968, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8962, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4080 SUPER Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2702, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89C9, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x889A, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4090 Gaming OG OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88E6, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x889B, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88E2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88E3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88E8, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x889D, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x889C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88EF, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88F0, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 OC EVA-02", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x890C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8932, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8933, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming White", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88C4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming White", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88F2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88C3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 4090 Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x88F1, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG MATRIX PLATINUM GeForce RTX 4090", pci_vendor: 0x10DE, pci_device: 0x2684, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8934, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5060 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2D05, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A1A, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5060 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2D04, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A08, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2F04, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89F2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 5070 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2F04, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A18, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2C05, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89F4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5070 Ti Gaming BTF White OC", pci_vendor: 0x10DE, pci_device: 0x2C05, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A37, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5070 Ti Gaming White OC", pci_vendor: 0x10DE, pci_device: 0x2C05, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A0C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX GeForce RTX 5070 Ti Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2C05, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A0D, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ProArt GeForce RTX 5070 Ti OC", pci_vendor: 0x10DE, pci_device: 0x2C05, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A53, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5080 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2C02, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89D7, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5090 Gaming OC", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89EE, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF GeForce RTX 5090 Gaming", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89EF, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5080 OC", pci_vendor: 0x10DE, pci_device: 0x2C02, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89DE, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5080 OC WHITE", pci_vendor: 0x10DE, pci_device: 0x2C02, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A2B, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5080", pci_vendor: 0x10DE, pci_device: 0x2C02, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89DF, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5080 WHITE", pci_vendor: 0x10DE, pci_device: 0x2C02, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A2C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5090 OC", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89E3, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5090", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89E4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5090 OC BTF", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A3C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5090 OC BTF", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A5A, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL GeForce RTX 5090 OC WHITE", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A2E, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL LC GeForce RTX 5090 OC", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89EC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG ASTRAL LC OC GeForce RTX 5090 OC", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x89ED, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG MATRIX PLATINUM GeForce RTX 5090", pci_vendor: 0x10DE, pci_device: 0x2B85, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x8A61, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX Radeon RX 6600 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73FF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05D1, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX Radeon RX 6650 XT Gaming", pci_vendor: 0x1002, pci_device: 0x73EF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05E1, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 6700 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73DF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05C9, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX Radeon RX 6700 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73DF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05C7, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX Radeon RX 6750 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73DF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05E5, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 6800 Gaming OC", pci_vendor: 0x1002, pci_device: 0x73BF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04F6, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX Radeon RX 6800 Gaming OC", pci_vendor: 0x1002, pci_device: 0x73BF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04F4, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 6800 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73BF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04F2, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC Radeon RX 6800 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73BF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04F0, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC Radeon RX 6900 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73BF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04F8, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC Radeon RX 6900 XT Gaming OC TOP", pci_vendor: 0x1002, pci_device: 0x73AF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04FC, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 6900 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73BF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04FA, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 6900 XT T16G Gaming", pci_vendor: 0x1002, pci_device: 0x73AF, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x04FE, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 6950 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73A5, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0504, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS ROG STRIX LC Radeon RX 6950 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x73A5, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05E9, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7600 XT O16G Gaming", pci_vendor: 0x1002, pci_device: 0x7480, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0607, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7700 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x747E, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0512, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7800 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x747E, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05FD, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7800 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x747E, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0606, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7800 XT Gaming White OC", pci_vendor: 0x1002, pci_device: 0x747E, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0601, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7900 GRE Gaming OC", pci_vendor: 0x1002, pci_device: 0x744C, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x050C, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7900 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x744C, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x05ED, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 7900 XTX Gaming OC", pci_vendor: 0x1002, pci_device: 0x744C, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0506, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 9060 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x7590, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0620, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 9070 Gaming OC", pci_vendor: 0x1002, pci_device: 0x7550, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0614, i2c_addr: 0x67 },
    EneGpuPciEntry { name: "ASUS TUF Radeon RX 9070 XT Gaming OC", pci_vendor: 0x1002, pci_device: 0x7550, pci_subsystem_vendor: 0x1043, pci_subsystem_device: 0x0613, i2c_addr: 0x67 },
];

pub fn detect_ene_motherboard_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    board_name: &str,
    enable_save: bool,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    if !is_mobo_smbus(bus_info.pci_vendor, bus_info.pci_device) {
        return found;
    }
    if bus_info.pci_subsystem_vendor != ASUS_SUB_VEN
        && bus_info.pci_subsystem_vendor != 0
        && bus_info.pci_subsystem_vendor != 0xFFFF
    {
        return found;
    }

    let dev_name = format!("ASUS {}", board_name);
    for &addr in AURA_MOBO_ADDRESSES {
        if test_ene_smbus_controller(probe_bus, addr)
            && let Some(ctrl_bus) = open_bus()
            && let Some(ctrl) = EneSmbusDramController::probe_i2c(
                ctrl_bus,
                addr,
                &dev_name,
                DeviceType::Motherboard,
                enable_save,
            )
        {
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
    }
    found
}

pub fn detect_ene_motherboards(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let enable_save = read_ene_enable_save(settings);
    let board_name = read_dmi_board_name();
    let mut found = Vec::new();

    for info in buses {
        if !is_mobo_smbus(info.pci_vendor, info.pci_device) {
            continue;
        }
        let Ok(mut probe_bus) = LinuxI2cBus::open(info.clone()) else {
            continue;
        };
        let mut open_bus = || {
            LinuxI2cBus::open(info.clone())
                .ok()
                .map(|b| Box::new(b) as Box<dyn I2cTransport>)
        };
        found.extend(detect_ene_motherboard_on_bus(
            info,
            &mut probe_bus,
            &board_name,
            enable_save,
            &mut open_bus,
        ));
    }
    found
}

pub fn detect_ene_gpu_on_bus(
    bus_info: &I2cBusInfo,
    probe_bus: &mut dyn I2cTransport,
    settings: Option<&SettingsManager>,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let enable_save = settings.map(read_ene_enable_save).unwrap_or(false);
    let mut found = Vec::new();
    for entry in ENE_GPU_PCI_TABLE {
        if let Some(s) = settings
            && !s.is_detector_enabled(entry.name)
        {
            continue;
        }
        if bus_matches_pci(
            bus_info,
            entry.pci_vendor,
            entry.pci_device,
            entry.pci_subsystem_vendor,
            entry.pci_subsystem_device,
        ) && test_ene_smbus_controller(probe_bus, entry.i2c_addr)
            && let Some(ctrl_bus) = open_bus()
            && let Some(ctrl) = EneSmbusDramController::probe_i2c(
                ctrl_bus,
                entry.i2c_addr,
                entry.name,
                DeviceType::Gpu,
                enable_save,
            )
        {
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
    }
    found
}

pub fn detect_ene_gpus(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for info in buses {
        // Quick filter: only open buses matching at least one ASUS GPU PCI ID
        let any_match = ENE_GPU_PCI_TABLE.iter().any(|e| {
            settings.is_detector_enabled(e.name)
                && bus_matches_pci(
                    info,
                    e.pci_vendor,
                    e.pci_device,
                    e.pci_subsystem_vendor,
                    e.pci_subsystem_device,
                )
        });
        if !any_match {
            continue;
        }
        let Ok(mut probe_bus) = LinuxI2cBus::open(info.clone()) else {
            continue;
        };
        let mut open_bus = || {
            LinuxI2cBus::open(info.clone())
                .ok()
                .map(|b| Box::new(b) as Box<dyn I2cTransport>)
        };
        found.extend(detect_ene_gpu_on_bus(
            info,
            &mut probe_bus,
            Some(settings),
            &mut open_bus,
        ));
    }
    found
}

/// Probe a list of SCSI transports for ASUS ROG Strix Arion (`ROG` / `ESD-S1C`).
pub fn detect_rog_arion_from_transports(
    transports: Vec<Box<dyn ScsiTransport>>,
    enable_save: bool,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for scsi in transports {
        let Ok((vendor, product)) = scsi.inquiry() else {
            continue;
        };
        if vendor.starts_with("ROG")
            && product.starts_with("ESD-S1C")
            && let Some(ctrl) = EneSmbusDramController::from_scsi_arion(scsi, enable_save)
        {
            found.push(Box::new(ctrl) as Box<dyn RgbController>);
        }
    }
    found
}

pub fn detect_rog_arion(settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
    let enable_save = read_ene_enable_save(settings);
    let mut transports: Vec<Box<dyn ScsiTransport>> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        for path in enumerate_scsi_sg_devices() {
            if let Ok(sg) = LinuxScsiSg::open(&path) {
                transports.push(Box::new(sg));
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = enumerate_scsi_sg_devices();
    }

    detect_rog_arion_from_transports(transports, enable_save)
}

// ============================================================================
// XPG Spectrix S40G (Linux NVMe admin passthrough / Windows gated stub)
// ============================================================================

#[cfg(target_os = "linux")]
mod spectrix_linux {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::os::fd::AsRawFd;

    const NVME_IOCTL_ADMIN_CMD: std::ffi::c_ulong = 0xC048_4E41;

    unsafe extern "C" {
        fn ioctl(fd: std::ffi::c_int, request: std::ffi::c_ulong, ...) -> std::ffi::c_int;
    }

    #[repr(C)]
    struct NvmePassthruCmd {
        opcode: u8,
        flags: u8,
        rsvd1: u16,
        nsid: u32,
        cdw2: u32,
        cdw3: u32,
        metadata: u64,
        addr: u64,
        metadata_len: u32,
        data_len: u32,
        cdw10: u32,
        cdw11: u32,
        cdw12: u32,
        cdw13: u32,
        cdw14: u32,
        cdw15: u32,
        timeout_ms: u32,
        result: u32,
    }

    pub struct EneNvmeSpectrixBackend {
        file: File,
        path: String,
        dev_addr: u8,
    }

    impl EneNvmeSpectrixBackend {
        pub fn open(path: String, dev_addr: u8) -> Result<Self> {
            let file = OpenOptions::new().read(true).write(true).open(&path)?;
            Ok(Self {
                file,
                path,
                dev_addr,
            })
        }

        fn passthru(&self, opcode: u8, cdw12: u32, cdw13: u32, data: &mut [u8]) -> Result<()> {
            let mut metadata = [0u8; 1];
            let mut cmd = NvmePassthruCmd {
                opcode,
                flags: 0,
                rsvd1: 0,
                nsid: 0,
                cdw2: 0,
                cdw3: 0,
                metadata: metadata.as_mut_ptr() as u64,
                addr: data.as_mut_ptr() as u64,
                metadata_len: 0,
                data_len: data.len() as u32,
                cdw10: 0,
                cdw11: 0,
                cdw12,
                cdw13,
                cdw14: 0,
                cdw15: 0,
                timeout_ms: 0,
                result: 0,
            };
            let ret = unsafe { ioctl(self.file.as_raw_fd(), NVME_IOCTL_ADMIN_CMD, &mut cmd) };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }
    }

    impl EneIoBackend for EneNvmeSpectrixBackend {
        fn location(&self) -> String {
            format!("NVMe: {}", self.path)
        }

        fn max_block(&self) -> usize {
            24
        }

        fn ene_read(&mut self, reg: u16) -> Result<u8> {
            let corrected = reg.swap_bytes() as u32;
            let cdw12 = (corrected << 16) | ((self.dev_addr as u32) << 1);
            let mut data = [0u8; 1];
            self.passthru(0xFA, cdw12, 0x8110_0001, &mut data)?;
            Ok(data[0])
        }

        fn ene_write(&mut self, reg: u16, val: u8) -> Result<()> {
            let corrected = reg.swap_bytes() as u32;
            let cdw12 = (corrected << 16) | ((self.dev_addr as u32) << 1);
            let mut data = [val];
            self.passthru(0xFB, cdw12, 0x0110_0001, &mut data)
        }

        fn ene_write_block(&mut self, reg: u16, data: &[u8]) -> Result<()> {
            let corrected = reg.swap_bytes() as u32;
            let cdw12 = (corrected << 16) | ((self.dev_addr as u32) << 1);
            let cdw13 = 0x0310_0000 | (data.len() as u32);
            let mut buf = data.to_vec();
            self.passthru(0xFB, cdw12, cdw13, &mut buf)
        }
    }

    pub fn detect_spectrix_s40g_impl(settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
        let enable_save = read_ene_enable_save(settings);
        let mut found = Vec::new();
        let mut nvme_idx = 0u32;

        loop {
            let model_path = format!("/sys/class/nvme/nvme{}/model", nvme_idx);
            let Ok(model) = std::fs::read_to_string(&model_path) else {
                break;
            };
            if model.trim_start().starts_with("XPG SPECTRIX S40G") {
                let dev_path = format!("/dev/nvme{}", nvme_idx);
                if let Ok(backend) = EneNvmeSpectrixBackend::open(dev_path, 0x67)
                    && let Some(ctrl) = EneSmbusDramController::from_backend(
                        Box::new(backend),
                        "XPG Spectrix S40G",
                        DeviceType::Storage,
                        enable_save,
                    )
                {
                    found.push(Box::new(ctrl) as Box<dyn RgbController>);
                }
            }
            nvme_idx += 1;
        }

        found
    }
}

#[cfg(target_os = "windows")]
mod spectrix_windows {
    use super::*;

    /// Windows `XPGSpectrixS40GDetect_Windows.cpp` (`QueryDosDeviceW` + `SCSI#Disk&Ven_NVMe&Prod_XPG_SPECTRIX_S40#`).
    pub const WINDOWS_SPECTRIX_DOS_PATTERN: &str = "SCSI#Disk&Ven_NVMe&Prod_XPG_SPECTRIX_S40#";

    pub fn detect_spectrix_s40g_impl(_settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
        Vec::new()
    }
}

pub fn detect_spectrix_s40g(settings: &SettingsManager) -> Vec<Box<dyn RgbController>> {
    #[cfg(target_os = "linux")]
    {
        spectrix_linux::detect_spectrix_s40g_impl(settings)
    }
    #[cfg(target_os = "windows")]
    {
        spectrix_windows::detect_spectrix_s40g_impl(settings)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = settings;
        Vec::new()
    }
}
