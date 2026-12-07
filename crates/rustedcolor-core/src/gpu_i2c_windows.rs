//! Windows GPU I2C transports via dynamically loaded NVIDIA NVAPI (`nvapi64.dll`)
//! and AMD ADL (`atiadlxx.dll`) display driver libraries (zero kernel driver or signing required).

#[cfg(target_os = "windows")]
use anyhow::Result;

use crate::i2c_linux::I2cBusInfo;

#[cfg(target_os = "windows")]
mod win_gpu_i2c {
    use super::*;
    use crate::transport::I2cTransport;
    use std::ffi::c_void;
    use std::path::PathBuf;
    use tracing::info;
    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    // NVAPI function IDs (matches OpenRGB's nvapi.h)
    const NVAPI_ID_INITIALIZE: u32 = 0x0150_E828;
    const NVAPI_ID_ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
    const NVAPI_ID_GPU_GET_PCI_IDENTIFIERS: u32 = 0x2DDF_B66E;
    const NVAPI_ID_I2C_READ_EX: u32 = 0x4D7B_0709;
    const NVAPI_ID_I2C_WRITE_EX: u32 = 0x283A_C65A;

    const NV_I2C_INFO_VER: u32 = (3 << 16) | (std::mem::size_of::<NvI2cInfoV3>() as u32);

    type NvQueryInterfaceFn = unsafe extern "C" fn(u32) -> *const c_void;
    type NvInitializeFn = unsafe extern "C" fn() -> i32;
    type NvEnumPhysicalGpusFn = unsafe extern "C" fn(*mut *mut c_void, *mut u32) -> i32;
    type NvGetPciIdsFn =
        unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32, *mut u32, *mut u32) -> i32;
    type NvI2cReadExFn = unsafe extern "C" fn(*mut c_void, *mut NvI2cInfoV3, *mut u32) -> i32;
    type NvI2cWriteExFn = unsafe extern "C" fn(*mut c_void, *mut NvI2cInfoV3, *mut u32) -> i32;

    #[repr(C)]
    struct NvI2cInfoV3 {
        version: u32,
        display_mask: u32,
        is_ddc_port: u8,
        i2c_dev_address: u8,
        pb_i2c_reg_address: *mut u8,
        reg_addr_size: u32,
        pb_data: *mut u8,
        cb_size: u32,
        i2c_speed: u32,
        i2c_speed_khz: u32,
        port_id: u8,
        is_port_id_set: u32,
    }

    pub struct WindowsNvapiI2cBus {
        lib: HMODULE,
        gpu_handle: *mut c_void,
        read_ex: NvI2cReadExFn,
        write_ex: NvI2cWriteExFn,
        pub info: I2cBusInfo,
    }

    // SAFETY: NVAPI GPU handle and DLL module are thread-safe when serialized via &mut self.
    unsafe impl Send for WindowsNvapiI2cBus {}

    impl Drop for WindowsNvapiI2cBus {
        fn drop(&mut self) {
            if !self.lib.is_null() {
                unsafe { FreeLibrary(self.lib) };
            }
        }
    }

    impl WindowsNvapiI2cBus {
        fn make_info(
            addr: u8,
            reg: *mut u8,
            reg_len: u32,
            data: *mut u8,
            data_len: u32,
        ) -> NvI2cInfoV3 {
            NvI2cInfoV3 {
                version: NV_I2C_INFO_VER,
                display_mask: 0,
                is_ddc_port: 0,
                i2c_dev_address: addr << 1,
                pb_i2c_reg_address: reg,
                reg_addr_size: reg_len,
                pb_data: data,
                cb_size: data_len,
                i2c_speed: 0xFFFF,
                i2c_speed_khz: 100,
                port_id: 1,
                is_port_id_set: 1,
            }
        }
    }

    impl I2cTransport for WindowsNvapiI2cBus {
        fn bus_name(&self) -> &str {
            &self.info.name
        }

        fn read_byte_data(&mut self, addr: u8, reg: u8) -> Result<u8> {
            let mut reg_buf = [reg];
            let mut data_buf = [0u8; 1];
            let mut info = Self::make_info(addr, reg_buf.as_mut_ptr(), 1, data_buf.as_mut_ptr(), 1);
            let mut unknown = 0u32;
            let rc = unsafe { (self.read_ex)(self.gpu_handle, &mut info, &mut unknown) };
            if rc != 0 {
                anyhow::bail!("NVAPI I2CReadEx failed with status {}", rc);
            }
            Ok(data_buf[0])
        }

        fn write_byte_data(&mut self, addr: u8, reg: u8, val: u8) -> Result<()> {
            let mut reg_buf = [reg];
            let mut data_buf = [val];
            let mut info = Self::make_info(addr, reg_buf.as_mut_ptr(), 1, data_buf.as_mut_ptr(), 1);
            let mut unknown = 0u32;
            let rc = unsafe { (self.write_ex)(self.gpu_handle, &mut info, &mut unknown) };
            if rc != 0 {
                anyhow::bail!("NVAPI I2CWriteEx failed with status {}", rc);
            }
            Ok(())
        }

        fn write_block_data(&mut self, addr: u8, reg: u8, payload: &[u8]) -> Result<()> {
            let mut reg_buf = [reg];
            let mut data_buf = payload.to_vec();
            let mut info = Self::make_info(
                addr,
                reg_buf.as_mut_ptr(),
                1,
                data_buf.as_mut_ptr(),
                data_buf.len() as u32,
            );
            let mut unknown = 0u32;
            let rc = unsafe { (self.write_ex)(self.gpu_handle, &mut info, &mut unknown) };
            if rc != 0 {
                anyhow::bail!("NVAPI I2CWriteEx block failed with status {}", rc);
            }
            Ok(())
        }

        fn read_i2c_block_data(&mut self, addr: u8, reg: u8, len: u8) -> Result<Vec<u8>> {
            let mut reg_buf = [reg];
            let mut data_buf = vec![0u8; len as usize];
            let mut info = Self::make_info(
                addr,
                reg_buf.as_mut_ptr(),
                1,
                data_buf.as_mut_ptr(),
                len as u32,
            );
            let mut unknown = 0u32;
            let rc = unsafe { (self.read_ex)(self.gpu_handle, &mut info, &mut unknown) };
            if rc != 0 {
                anyhow::bail!("NVAPI I2CReadEx block failed with status {}", rc);
            }
            Ok(data_buf)
        }
    }

    pub fn enumerate_windows_gpu_i2c_buses() -> Vec<I2cBusInfo> {
        let mut buses = Vec::new();
        let dll: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        let lib = unsafe { LoadLibraryW(dll.as_ptr()) };
        if !lib.is_null() {
            unsafe {
                if let Some(qi_ptr) = GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr()) {
                    let qi: NvQueryInterfaceFn = std::mem::transmute(qi_ptr);
                    let init_p = qi(NVAPI_ID_INITIALIZE);
                    let enum_p = qi(NVAPI_ID_ENUM_PHYSICAL_GPUS);
                    let pci_p = qi(NVAPI_ID_GPU_GET_PCI_IDENTIFIERS);
                    if !init_p.is_null() && !enum_p.is_null() && !pci_p.is_null() {
                        let init: NvInitializeFn = std::mem::transmute(init_p);
                        let enum_gpus: NvEnumPhysicalGpusFn = std::mem::transmute(enum_p);
                        let get_pci: NvGetPciIdsFn = std::mem::transmute(pci_p);
                        if init() == 0 {
                            let mut handles = [std::ptr::null_mut(); 64];
                            let mut count = 0u32;
                            if enum_gpus(handles.as_mut_ptr(), &mut count) == 0 {
                                for (idx, &gpu) in handles.iter().take(count as usize).enumerate() {
                                    let (mut dev_id, mut subsys_id, mut rev_id, mut ext_id) =
                                        (0u32, 0u32, 0u32, 0u32);
                                    if get_pci(gpu, &mut dev_id, &mut subsys_id, &mut rev_id, &mut ext_id) == 0 {
                                        let vendor = (dev_id & 0xFFFF) as u16;
                                        let device = ((dev_id >> 16) & 0xFFFF) as u16;
                                        let sub_vendor = (subsys_id & 0xFFFF) as u16;
                                        let sub_device = ((subsys_id >> 16) & 0xFFFF) as u16;
                                        info!(
                                            "NVAPI GPU {}: {:04X}:{:04X} (subsys {:04X}:{:04X})",
                                            idx, vendor, device, sub_vendor, sub_device
                                        );
                                        buses.push(I2cBusInfo {
                                            bus_id: 100 + idx as u32,
                                            dev_path: PathBuf::from(format!("NVAPI-GPU-{}", idx)),
                                            name: format!("NVIDIA NVAPI I2C {}", idx),
                                            pci_vendor: vendor,
                                            pci_device: device,
                                            pci_subsystem_vendor: sub_vendor,
                                            pci_subsystem_device: sub_device,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                FreeLibrary(lib);
            }
        }
        buses
    }

    /// Open a live NVAPI I2C bus for GPU index `gpu_idx`.
    pub fn open_nvapi_i2c_bus(gpu_idx: usize, info: I2cBusInfo) -> Result<WindowsNvapiI2cBus> {
        let dll: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        let lib = unsafe { LoadLibraryW(dll.as_ptr()) };
        if lib.is_null() {
            anyhow::bail!("nvapi64.dll not available");
        }
        unsafe {
            let Some(qi_ptr) = GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr()) else {
                FreeLibrary(lib);
                anyhow::bail!("nvapi_QueryInterface symbol missing");
            };
            let qi: NvQueryInterfaceFn = std::mem::transmute(qi_ptr);
            let init_p = qi(NVAPI_ID_INITIALIZE);
            let enum_p = qi(NVAPI_ID_ENUM_PHYSICAL_GPUS);
            let read_p = qi(NVAPI_ID_I2C_READ_EX);
            let write_p = qi(NVAPI_ID_I2C_WRITE_EX);
            if init_p.is_null() || enum_p.is_null() || read_p.is_null() || write_p.is_null() {
                FreeLibrary(lib);
                anyhow::bail!("Required NVAPI I2C functions unavailable");
            }
            let init: NvInitializeFn = std::mem::transmute(init_p);
            let enum_gpus: NvEnumPhysicalGpusFn = std::mem::transmute(enum_p);
            let read_ex: NvI2cReadExFn = std::mem::transmute(read_p);
            let write_ex: NvI2cWriteExFn = std::mem::transmute(write_p);
            if init() != 0 {
                FreeLibrary(lib);
                anyhow::bail!("NVAPI Initialize failed");
            }
            let mut handles = [std::ptr::null_mut(); 64];
            let mut count = 0u32;
            if enum_gpus(handles.as_mut_ptr(), &mut count) != 0 || gpu_idx >= count as usize {
                FreeLibrary(lib);
                anyhow::bail!("NVAPI GPU index {} not found", gpu_idx);
            }
            Ok(WindowsNvapiI2cBus {
                lib,
                gpu_handle: handles[gpu_idx],
                read_ex,
                write_ex,
                info,
            })
        }
    }
}

#[cfg(target_os = "windows")]
pub use win_gpu_i2c::{WindowsNvapiI2cBus, enumerate_windows_gpu_i2c_buses, open_nvapi_i2c_bus};

#[cfg(not(target_os = "windows"))]
pub fn enumerate_windows_gpu_i2c_buses() -> Vec<I2cBusInfo> {
    Vec::new()
}
