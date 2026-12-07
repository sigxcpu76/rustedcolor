/// Corsair iCUE inter-process mutex name (`CorsairDeviceGuard.cpp`).
pub const CORSAIR_DEVICE_GUARD_MUTEX_NAME: &str = "Global\\CorsairLinkReadWriteGuardMutex";

/// Cross-platform device guard abstraction matching upstream `DeviceGuard`.
pub trait DeviceGuard: Send {
    fn acquire(&mut self);
    fn release(&mut self);
}

#[cfg(target_os = "windows")]
mod win_guard {
    use super::{CORSAIR_DEVICE_GUARD_MUTEX_NAME, DeviceGuard};
    use std::ffi::{CString, c_void};

    type Handle = *mut c_void;
    type Dword = u32;
    type Bool = i32;

    const INFINITE: Dword = 0xFFFF_FFFF;
    const WAIT_OBJECT_0: Dword = 0x0000_0000;
    const WAIT_ABANDONED: Dword = 0x0000_0080;
    const SECURITY_DESCRIPTOR_REVISION: Dword = 1;

    #[repr(C)]
    struct SecurityAttributes {
        n_length: Dword,
        lp_security_descriptor: *mut c_void,
        b_inherit_handle: Bool,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexA(
            lp_mutex_attributes: *mut SecurityAttributes,
            b_initial_owner: Bool,
            lp_name: *const i8,
        ) -> Handle;
        fn WaitForSingleObject(h_handle: Handle, dw_milliseconds: Dword) -> Dword;
        fn ReleaseMutex(h_mutex: Handle) -> Bool;
        fn CloseHandle(h_object: Handle) -> Bool;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn InitializeSecurityDescriptor(
            p_security_descriptor: *mut c_void,
            dw_revision: Dword,
        ) -> Bool;
        fn SetSecurityDescriptorDacl(
            p_security_descriptor: *mut c_void,
            b_dacl_present: Bool,
            p_dacl: *mut c_void,
            b_dacl_defaulted: Bool,
        ) -> Bool;
    }

    /// Windows iCUE mutex guard preventing concurrent Corsair USB/HID accesses.
    pub struct CorsairDeviceGuard {
        mutex_handle: Handle,
    }

    unsafe impl Send for CorsairDeviceGuard {}

    impl CorsairDeviceGuard {
        pub fn new() -> Self {
            let mut sd = [0u8; 64];
            let mut sa = SecurityAttributes {
                n_length: std::mem::size_of::<SecurityAttributes>() as Dword,
                lp_security_descriptor: sd.as_mut_ptr() as *mut c_void,
                b_inherit_handle: 0,
            };
            let cname = CString::new(CORSAIR_DEVICE_GUARD_MUTEX_NAME).expect("static mutex name");
            let handle = unsafe {
                InitializeSecurityDescriptor(sa.lp_security_descriptor, SECURITY_DESCRIPTOR_REVISION);
                SetSecurityDescriptorDacl(sa.lp_security_descriptor, 1, std::ptr::null_mut(), 0);
                CreateMutexA(&mut sa, 0, cname.as_ptr())
            };
            Self {
                mutex_handle: handle,
            }
        }
    }

    impl Default for CorsairDeviceGuard {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for CorsairDeviceGuard {
        fn drop(&mut self) {
            if !self.mutex_handle.is_null() {
                unsafe {
                    CloseHandle(self.mutex_handle);
                }
            }
        }
    }

    impl DeviceGuard for CorsairDeviceGuard {
        fn acquire(&mut self) {
            if self.mutex_handle.is_null() {
                return;
            }
            loop {
                let res = unsafe { WaitForSingleObject(self.mutex_handle, INFINITE) };
                if res == WAIT_OBJECT_0 {
                    break;
                }
                if res == WAIT_ABANDONED {
                    unsafe {
                        ReleaseMutex(self.mutex_handle);
                    }
                } else {
                    break;
                }
            }
        }

        fn release(&mut self) {
            if !self.mutex_handle.is_null() {
                unsafe {
                    ReleaseMutex(self.mutex_handle);
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod unix_guard {
    use super::DeviceGuard;

    /// Non-Windows stub matching upstream `CorsairDeviceGuard` (`#ifdef _WIN32` no-op).
    #[derive(Debug, Default)]
    pub struct CorsairDeviceGuard {
        acquired: bool,
    }

    impl CorsairDeviceGuard {
        pub fn new() -> Self {
            Self { acquired: false }
        }

        pub fn is_acquired(&self) -> bool {
            self.acquired
        }
    }

    impl DeviceGuard for CorsairDeviceGuard {
        fn acquire(&mut self) {
            self.acquired = true;
        }

        fn release(&mut self) {
            self.acquired = false;
        }
    }
}

#[cfg(target_os = "windows")]
pub use win_guard::CorsairDeviceGuard;
#[cfg(not(target_os = "windows"))]
pub use unix_guard::CorsairDeviceGuard;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corsair_guard_acquire_release() {
        assert_eq!(
            CORSAIR_DEVICE_GUARD_MUTEX_NAME,
            "Global\\CorsairLinkReadWriteGuardMutex"
        );
        let mut guard = CorsairDeviceGuard::new();
        guard.acquire();
        #[cfg(not(target_os = "windows"))]
        assert!(guard.is_acquired());
        guard.release();
        #[cfg(not(target_os = "windows"))]
        assert!(!guard.is_acquired());
    }
}
