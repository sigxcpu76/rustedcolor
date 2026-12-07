use anyhow::Result;
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::PathBuf;

use crate::transport::I2cTransport;

/// Linux `/dev/i2c-*` bus metadata discovered from `/sys/bus/i2c/devices/`.
#[derive(Clone, Debug)]
pub struct I2cBusInfo {
    pub bus_id: u32,
    pub dev_path: PathBuf,
    pub name: String,
    pub pci_vendor: u16,
    pub pci_device: u16,
    pub pci_subsystem_vendor: u16,
    pub pci_subsystem_device: u16,
}

#[cfg(target_os = "linux")]
const I2C_SLAVE: libc::c_ulong = 0x0703;
#[cfg(target_os = "linux")]
const I2C_SMBUS: libc::c_ulong = 0x0720;
#[cfg(target_os = "linux")]
const I2C_SMBUS_READ: u8 = 1;
#[cfg(target_os = "linux")]
const I2C_SMBUS_WRITE: u8 = 0;
#[cfg(target_os = "linux")]
const I2C_SMBUS_BYTE_DATA: u32 = 2;
#[cfg(target_os = "linux")]
const I2C_SMBUS_WORD_DATA: u32 = 3;
#[cfg(target_os = "linux")]
const I2C_SMBUS_I2C_BLOCK_DATA: u32 = 8;

#[cfg(target_os = "linux")]
#[repr(C)]
union SmbusData {
    byte: u8,
    word: u16,
    block: [u8; 34],
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct I2cSmbusIoctlData {
    read_write: u8,
    command: u8,
    size: u32,
    data: *mut SmbusData,
}

/// Native Linux `/dev/i2c-N` SMBus transport using `I2C_SLAVE` + `I2C_SMBUS` ioctls.
pub struct LinuxI2cBus {
    pub info: I2cBusInfo,
    file: File,
    current_addr: Option<u8>,
}

impl LinuxI2cBus {
    pub fn open(info: I2cBusInfo) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&info.dev_path)?;
        Ok(Self {
            info,
            file,
            current_addr: None,
        })
    }

    #[cfg(target_os = "linux")]
    fn select_addr(&mut self, addr: u8) -> Result<()> {
        if self.current_addr == Some(addr) {
            return Ok(());
        }
        let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SLAVE, addr as libc::c_ulong) };
        if ret < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        self.current_addr = Some(addr);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub fn read_word_data(&mut self, addr: u8, reg: u8) -> Result<u16> {
        self.select_addr(addr)?;
        let mut data = SmbusData { word: 0 };
        let mut args = I2cSmbusIoctlData {
            read_write: I2C_SMBUS_READ,
            command: reg,
            size: I2C_SMBUS_WORD_DATA,
            data: &mut data,
        };
        let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SMBUS, &mut args) };
        if ret < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(unsafe { data.word })
    }

    #[cfg(target_os = "linux")]
    pub fn write_word_data(&mut self, addr: u8, reg: u8, val: u16) -> Result<()> {
        self.select_addr(addr)?;
        let mut data = SmbusData { word: val };
        let mut args = I2cSmbusIoctlData {
            read_write: I2C_SMBUS_WRITE,
            command: reg,
            size: I2C_SMBUS_WORD_DATA,
            data: &mut data,
        };
        let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SMBUS, &mut args) };
        if ret < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
}

impl I2cTransport for LinuxI2cBus {
    fn bus_name(&self) -> &str {
        &self.info.name
    }

    fn read_byte_data(&mut self, addr: u8, reg: u8) -> Result<u8> {
        #[cfg(target_os = "linux")]
        {
            self.select_addr(addr)?;
            let mut data = SmbusData { byte: 0 };
            let mut args = I2cSmbusIoctlData {
                read_write: I2C_SMBUS_READ,
                command: reg,
                size: I2C_SMBUS_BYTE_DATA,
                data: &mut data,
            };
            let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SMBUS, &mut args) };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(unsafe { data.byte })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn write_byte_data(&mut self, addr: u8, reg: u8, val: u8) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.select_addr(addr)?;
            let mut data = SmbusData { byte: val };
            let mut args = I2cSmbusIoctlData {
                read_write: I2C_SMBUS_WRITE,
                command: reg,
                size: I2C_SMBUS_BYTE_DATA,
                data: &mut data,
            };
            let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SMBUS, &mut args) };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg, val);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn write_block_data(&mut self, addr: u8, reg: u8, payload: &[u8]) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.select_addr(addr)?;
            let len = payload.len().min(32);
            let mut block = [0u8; 34];
            block[0] = len as u8;
            block[1..1 + len].copy_from_slice(&payload[..len]);
            let mut data = SmbusData { block };
            let mut args = I2cSmbusIoctlData {
                read_write: I2C_SMBUS_WRITE,
                command: reg,
                size: I2C_SMBUS_I2C_BLOCK_DATA,
                data: &mut data,
            };
            let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SMBUS, &mut args) };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg, payload);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }
}

fn read_hex_u16(path: &std::path::Path) -> u16 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| {
            let trimmed = s.trim();
            let hex = trimmed.strip_prefix("0x").unwrap_or(trimmed);
            u16::from_str_radix(hex, 16).ok()
        })
        .unwrap_or(0)
}

/// Enumerate Linux I2C/SMBus adapters from `/sys/bus/i2c/devices/i2c-*`.
pub fn enumerate_i2c_buses() -> Vec<I2cBusInfo> {
    let mut buses = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/bus/i2c/devices") else {
        return buses;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().into_owned();
        let Some(num_str) = fname.strip_prefix("i2c-") else {
            continue;
        };
        let Ok(bus_id) = num_str.parse::<u32>() else {
            continue;
        };
        let sys_path = entry.path();
        let name = std::fs::read_to_string(sys_path.join("name"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| fname.clone());
        let dev_dir = sys_path.join("device");
        let pci_vendor = read_hex_u16(&dev_dir.join("vendor"));
        let pci_device = read_hex_u16(&dev_dir.join("device"));
        let pci_subsystem_vendor = read_hex_u16(&dev_dir.join("subsystem_vendor"));
        let pci_subsystem_device = read_hex_u16(&dev_dir.join("subsystem_device"));
        buses.push(I2cBusInfo {
            bus_id,
            dev_path: PathBuf::from(format!("/dev/i2c-{}", bus_id)),
            name,
            pci_vendor,
            pci_device,
            pci_subsystem_vendor,
            pci_subsystem_device,
        });
    }
    buses.sort_by_key(|b| b.bus_id);
    buses
}
