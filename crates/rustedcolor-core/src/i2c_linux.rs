use anyhow::Result;
#[cfg(target_os = "linux")]
use std::fs::{File, OpenOptions};
#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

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

pub const I2C_SMBUS_READ: u8 = 1;
pub const I2C_SMBUS_WRITE: u8 = 0;
pub const I2C_SMBUS_QUICK: u32 = 0;
pub const I2C_SMBUS_BYTE: u32 = 1;
pub const I2C_SMBUS_BYTE_DATA: u32 = 2;
pub const I2C_SMBUS_WORD_DATA: u32 = 3;
pub const I2C_SMBUS_BLOCK_DATA: u32 = 5;
pub const I2C_SMBUS_I2C_BLOCK_DATA: u32 = 8;

#[cfg(target_os = "linux")]
const I2C_SLAVE: libc::c_ulong = 0x0703;
#[cfg(target_os = "linux")]
const I2C_SMBUS: libc::c_ulong = 0x0720;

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

/// Native I2C/SMBus transport: `/dev/i2c-N` ioctls on Linux, NVAPI GPU I2C on Windows.
pub struct LinuxI2cBus {
    pub info: I2cBusInfo,
    dev_path_str: String,
    #[cfg(target_os = "linux")]
    file: File,
    #[cfg(target_os = "linux")]
    current_addr: Option<u8>,
    #[cfg(target_os = "windows")]
    nvapi: crate::gpu_i2c_windows::WindowsNvapiI2cBus,
}

impl LinuxI2cBus {
    pub fn open(info: I2cBusInfo) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&info.dev_path)?;
            let dev_path_str = info.dev_path.to_string_lossy().into_owned();
            Ok(Self {
                info,
                dev_path_str,
                file,
                current_addr: None,
            })
        }
        #[cfg(target_os = "windows")]
        {
            let dev_path_str = info.dev_path.to_string_lossy().into_owned();
            if let Some(idx_str) = dev_path_str.strip_prefix("NVAPI-GPU-")
                && let Ok(gpu_idx) = idx_str.parse::<usize>()
            {
                let nvapi = crate::gpu_i2c_windows::open_nvapi_i2c_bus(gpu_idx, info.clone())?;
                return Ok(Self {
                    info,
                    dev_path_str,
                    nvapi,
                });
            }
            anyhow::bail!("Unsupported Windows I2C bus '{}'", dev_path_str)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = info;
            anyhow::bail!("I2C/SMBus not supported on this OS")
        }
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
    fn smbus_ioctl(
        &mut self,
        addr: u8,
        read_write: u8,
        command: u8,
        size: u32,
        data: *mut SmbusData,
    ) -> Result<()> {
        self.select_addr(addr)?;
        let mut args = I2cSmbusIoctlData {
            read_write,
            command,
            size,
            data,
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

    fn dev_path(&self) -> &str {
        &self.dev_path_str
    }

    fn write_quick(&mut self, addr: u8, val: u8) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.smbus_ioctl(addr, val & 1, 0, I2C_SMBUS_QUICK, std::ptr::null_mut())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, val);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn read_byte(&mut self, addr: u8) -> Result<u8> {
        #[cfg(target_os = "linux")]
        {
            let mut data = SmbusData { byte: 0 };
            self.smbus_ioctl(addr, I2C_SMBUS_READ, 0, I2C_SMBUS_BYTE, &mut data)?;
            Ok(unsafe { data.byte })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = addr;
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn write_byte(&mut self, addr: u8, val: u8) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.smbus_ioctl(addr, I2C_SMBUS_WRITE, val, I2C_SMBUS_BYTE, std::ptr::null_mut())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, val);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn read_byte_data(&mut self, addr: u8, reg: u8) -> Result<u8> {
        #[cfg(target_os = "linux")]
        {
            let mut data = SmbusData { byte: 0 };
            self.smbus_ioctl(addr, I2C_SMBUS_READ, reg, I2C_SMBUS_BYTE_DATA, &mut data)?;
            Ok(unsafe { data.byte })
        }
        #[cfg(target_os = "windows")]
        {
            self.nvapi.read_byte_data(addr, reg)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = (addr, reg);
            anyhow::bail!("I2C not supported on this OS")
        }
    }

    fn write_byte_data(&mut self, addr: u8, reg: u8, val: u8) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            let mut data = SmbusData { byte: val };
            self.smbus_ioctl(addr, I2C_SMBUS_WRITE, reg, I2C_SMBUS_BYTE_DATA, &mut data)
        }
        #[cfg(target_os = "windows")]
        {
            self.nvapi.write_byte_data(addr, reg, val)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = (addr, reg, val);
            anyhow::bail!("I2C not supported on this OS")
        }
    }

    fn read_word_data(&mut self, addr: u8, reg: u8) -> Result<u16> {
        #[cfg(target_os = "linux")]
        {
            let mut data = SmbusData { word: 0 };
            self.smbus_ioctl(addr, I2C_SMBUS_READ, reg, I2C_SMBUS_WORD_DATA, &mut data)?;
            Ok(unsafe { data.word })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn write_word_data(&mut self, addr: u8, reg: u8, val: u16) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            let mut data = SmbusData { word: val };
            self.smbus_ioctl(addr, I2C_SMBUS_WRITE, reg, I2C_SMBUS_WORD_DATA, &mut data)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg, val);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn read_block_data(&mut self, addr: u8, reg: u8) -> Result<Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            let mut data = SmbusData { block: [0u8; 34] };
            self.smbus_ioctl(addr, I2C_SMBUS_READ, reg, I2C_SMBUS_BLOCK_DATA, &mut data)?;
            let block = unsafe { data.block };
            let len = (block[0] as usize).min(32);
            Ok(block[1..1 + len].to_vec())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn write_block_data(&mut self, addr: u8, reg: u8, payload: &[u8]) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            let len = payload.len().min(32);
            let mut block = [0u8; 34];
            block[0] = len as u8;
            block[1..1 + len].copy_from_slice(&payload[..len]);
            let mut data = SmbusData { block };
            self.smbus_ioctl(
                addr,
                I2C_SMBUS_WRITE,
                reg,
                I2C_SMBUS_I2C_BLOCK_DATA,
                &mut data,
            )
        }
        #[cfg(target_os = "windows")]
        {
            self.nvapi.write_block_data(addr, reg, payload)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = (addr, reg, payload);
            anyhow::bail!("I2C not supported on this OS")
        }
    }

    fn write_smbus_block_data(&mut self, addr: u8, reg: u8, payload: &[u8]) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            let len = payload.len().min(32);
            let mut block = [0u8; 34];
            block[0] = len as u8;
            block[1..1 + len].copy_from_slice(&payload[..len]);
            let mut data = SmbusData { block };
            self.smbus_ioctl(addr, I2C_SMBUS_WRITE, reg, I2C_SMBUS_BLOCK_DATA, &mut data)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg, payload);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn read_i2c_block_data(&mut self, addr: u8, reg: u8, len: u8) -> Result<Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            let req_len = len.min(32);
            let mut block = [0u8; 34];
            block[0] = req_len;
            let mut data = SmbusData { block };
            self.smbus_ioctl(
                addr,
                I2C_SMBUS_READ,
                reg,
                I2C_SMBUS_I2C_BLOCK_DATA,
                &mut data,
            )?;
            let out_block = unsafe { data.block };
            let actual = (out_block[0] as usize).min(req_len as usize).min(32);
            Ok(out_block[1..1 + actual].to_vec())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, reg, len);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn i2c_write_raw(&mut self, addr: u8, data: &[u8]) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.select_addr(addr)?;
            let ret = unsafe {
                libc::write(
                    self.file.as_raw_fd(),
                    data.as_ptr().cast::<libc::c_void>(),
                    data.len(),
                )
            };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if (ret as usize) != data.len() {
                anyhow::bail!("short I2C raw write: {} of {} bytes", ret, data.len());
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, data);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }

    fn i2c_read_raw(&mut self, addr: u8, buf: &mut [u8]) -> Result<usize> {
        #[cfg(target_os = "linux")]
        {
            self.select_addr(addr)?;
            let ret = unsafe {
                libc::read(
                    self.file.as_raw_fd(),
                    buf.as_mut_ptr().cast::<libc::c_void>(),
                    buf.len(),
                )
            };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(ret as usize)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (addr, buf);
            anyhow::bail!("Linux I2C not supported on this OS")
        }
    }
}

fn read_hex_u16(path: &Path) -> u16 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| {
            let trimmed = s.trim();
            let hex = trimmed.strip_prefix("0x").unwrap_or(trimmed);
            u16::from_str_radix(hex, 16).ok()
        })
        .unwrap_or(0)
}

fn find_pci_ancestor_dir(sys_path: &Path) -> Option<PathBuf> {
    if let Ok(resolved) = std::fs::canonicalize(sys_path) {
        let mut cur: Option<&Path> = Some(&resolved);
        while let Some(dir) = cur {
            if dir.join("vendor").is_file() && dir.join("device").is_file() {
                return Some(dir.to_path_buf());
            }
            cur = dir.parent();
        }
    }
    let fallback = sys_path.join("device");
    if fallback.join("vendor").is_file() && fallback.join("device").is_file() {
        Some(fallback)
    } else {
        None
    }
}

/// Enumerate I2C/SMBus adapters (Linux `/sys/bus/i2c/devices/i2c-*`, Windows NVAPI GPU I2C).
pub fn enumerate_i2c_buses() -> Vec<I2cBusInfo> {
    #[cfg(target_os = "windows")]
    {
        return crate::gpu_i2c_windows::enumerate_windows_gpu_i2c_buses();
    }
    #[cfg(not(target_os = "windows"))]
    {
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
        if name == "DPMST" {
            continue;
        }
        let (pci_vendor, pci_device, pci_subsystem_vendor, pci_subsystem_device) =
            if let Some(dev_dir) = find_pci_ancestor_dir(&sys_path) {
                (
                    read_hex_u16(&dev_dir.join("vendor")),
                    read_hex_u16(&dev_dir.join("device")),
                    read_hex_u16(&dev_dir.join("subsystem_vendor")),
                    read_hex_u16(&dev_dir.join("subsystem_device")),
                )
            } else {
                (0, 0, 0, 0)
            };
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
}
