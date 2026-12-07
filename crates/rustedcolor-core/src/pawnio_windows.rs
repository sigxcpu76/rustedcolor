//! Windows signed PawnIO (`\\.\PawnIO`) driver interface for elevated SMBus / SuperIO access.
//! Upstream PawnIO (`namazso/PawnIO`) is Microsoft-signed and compatible with Secure Boot & HVCI.

#[cfg(target_os = "windows")]
use anyhow::Result;

/// PawnIO IOCTL control codes (matches upstream `PawnIO` ABI).
pub const IOCTL_PIO_GET_REFCOUNT: u32 = 0x4139_4000;
pub const IOCTL_PIO_LOAD_BINARY: u32 = 0x4139_4004;
pub const IOCTL_PIO_EXECUTE_FN: u32 = 0x4139_4008;

/// Check whether the signed PawnIO kernel driver (`\\.\PawnIO`) is installed and accessible.
/// Returns `false` cleanly on non-Windows, when PawnIO is not installed, or without Admin privileges.
pub fn is_pawnio_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        PawnIoDevice::open().is_ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
mod win_pawnio {
    use super::*;
    use std::io;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    pub struct PawnIoDevice {
        handle: HANDLE,
    }

    // SAFETY: Win32 device handle is owned exclusively by PawnIoDevice.
    unsafe impl Send for PawnIoDevice {}

    impl Drop for PawnIoDevice {
        fn drop(&mut self) {
            if self.handle != INVALID_HANDLE_VALUE && !self.handle.is_null() {
                unsafe { CloseHandle(self.handle) };
            }
        }
    }

    impl PawnIoDevice {
        pub fn open() -> Result<Self> {
            let path: Vec<u16> = r"\\.\PawnIO\0".encode_utf16().collect();
            let handle = unsafe {
                CreateFileW(
                    path.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    std::ptr::null_mut(),
                )
            };
            if handle == INVALID_HANDLE_VALUE || handle.is_null() {
                return Err(io::Error::last_os_error()).map_err(|e| {
                    anyhow::anyhow!(
                        "PawnIO driver not accessible (install PawnIO and run as Administrator for SMBus/SuperIO): {}",
                        e
                    )
                });
            }
            Ok(Self { handle })
        }

        pub fn load_module(&mut self, blob: &[u8]) -> Result<()> {
            let mut returned = 0u32;
            let ok = unsafe {
                DeviceIoControl(
                    self.handle,
                    IOCTL_PIO_LOAD_BINARY,
                    blob.as_ptr() as *const _,
                    blob.len() as u32,
                    std::ptr::null_mut(),
                    0,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(())
        }

        pub fn execute_fn(&mut self, fn_name: &str, input: &[u64], output: &mut [u64]) -> Result<usize> {
            let mut in_buf = vec![0u8; 32 + input.len() * 8];
            let name_bytes = fn_name.as_bytes();
            let copy_len = name_bytes.len().min(31);
            in_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
            for (i, &val) in input.iter().enumerate() {
                in_buf[32 + i * 8..32 + (i + 1) * 8].copy_from_slice(&val.to_le_bytes());
            }
            let mut returned = 0u32;
            let ok = unsafe {
                DeviceIoControl(
                    self.handle,
                    IOCTL_PIO_EXECUTE_FN,
                    in_buf.as_ptr() as *const _,
                    in_buf.len() as u32,
                    output.as_mut_ptr() as *mut _,
                    (output.len() * 8) as u32,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok((returned as usize) / 8)
        }
    }
}

#[cfg(target_os = "windows")]
pub use win_pawnio::PawnIoDevice;
