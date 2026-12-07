use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialStopBits {
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialParity {
    None,
    Odd,
    Even,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerialConfig {
    pub baud: u32,
    pub data_bits: u8,
    pub stop_bits: SerialStopBits,
    pub parity: SerialParity,
}

impl Default for SerialConfig {
    fn default() -> Self {
        Self {
            baud: 115_200,
            data_bits: 8,
            stop_bits: SerialStopBits::One,
            parity: SerialParity::None,
        }
    }
}

/// Enumerated USB serial port metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerialPortInfo {
    pub port_path: String,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    pub manufacturer: String,
    pub product: String,
    pub serial: String,
}

/// OS-abstracted serial port transport trait.
pub trait SerialTransport: Send {
    fn port_name(&self) -> &str;
    fn write(&mut self, data: &[u8]) -> Result<usize>;
    fn read(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize>;
    fn flush_rx(&mut self) -> Result<()>;
    fn set_dtr(&mut self, level: bool) -> Result<()>;
    fn set_rts(&mut self, level: bool) -> Result<()>;
    fn send_break(&mut self, duration_ms: u32) -> Result<()>;
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{SerialConfig, SerialParity, SerialPortInfo, SerialStopBits, SerialTransport};
    use anyhow::Result;
    use std::ffi::CString;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    const NCCS2: usize = 19;
    const BOTHER: libc::tcflag_t = 0o010000;
    const TCGETS2: libc::c_ulong = 0x802C_542A;
    const TCSETS2: libc::c_ulong = 0x402C_542B;

    #[repr(C)]
    struct Termios2 {
        c_iflag: libc::tcflag_t,
        c_oflag: libc::tcflag_t,
        c_cflag: libc::tcflag_t,
        c_lflag: libc::tcflag_t,
        c_line: libc::cc_t,
        c_cc: [libc::cc_t; NCCS2],
        c_ispeed: libc::speed_t,
        c_ospeed: libc::speed_t,
    }

    pub struct NativeSerialPort {
        port_path: String,
        fd: OwnedFd,
    }

    impl NativeSerialPort {
        pub fn open(port_path: &str, config: SerialConfig) -> Result<Self> {
            let c_path = CString::new(port_path)?;
            let raw_fd = unsafe {
                libc::open(
                    c_path.as_ptr(),
                    libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK,
                )
            };
            if raw_fd < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };

            if unsafe { libc::flock(fd.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }

            let mut opts: Termios2 = unsafe { std::mem::zeroed() };
            if unsafe { libc::ioctl(fd.as_raw_fd(), TCGETS2, &mut opts) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }

            opts.c_cflag &= !libc::CBAUD;
            opts.c_cflag |= BOTHER | libc::CLOCAL | libc::CREAD;
            opts.c_ispeed = config.baud;
            opts.c_ospeed = config.baud;

            match config.parity {
                SerialParity::None => {
                    opts.c_cflag &= !(libc::PARENB | libc::PARODD);
                }
                SerialParity::Odd => {
                    opts.c_cflag |= libc::PARENB | libc::PARODD;
                }
                SerialParity::Even => {
                    opts.c_cflag |= libc::PARENB;
                    opts.c_cflag &= !libc::PARODD;
                }
            }

            opts.c_cflag &= !libc::CSIZE;
            opts.c_cflag |= match config.data_bits {
                5 => libc::CS5,
                6 => libc::CS6,
                7 => libc::CS7,
                _ => libc::CS8,
            };

            match config.stop_bits {
                SerialStopBits::Two => opts.c_cflag |= libc::CSTOPB,
                SerialStopBits::One => opts.c_cflag &= !libc::CSTOPB,
            }

            opts.c_cflag &= !libc::CRTSCTS;
            opts.c_lflag &=
                !(libc::ICANON | libc::ECHO | libc::ECHOE | libc::ECHONL | libc::ISIG | libc::IEXTEN);
            opts.c_iflag &= !(libc::IXON
                | libc::IXOFF
                | libc::IXANY
                | libc::IGNBRK
                | libc::BRKINT
                | libc::PARMRK
                | libc::ISTRIP
                | libc::INLCR
                | libc::IGNCR
                | libc::ICRNL);
            opts.c_oflag &= !libc::OPOST;

            if unsafe { libc::ioctl(fd.as_raw_fd(), TCSETS2, &opts) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }

            Ok(Self {
                port_path: port_path.to_string(),
                fd,
            })
        }

        pub fn open_baud(port_path: &str, baud: u32) -> Result<Self> {
            Self::open(
                port_path,
                SerialConfig {
                    baud,
                    ..Default::default()
                },
            )
        }
    }

    impl Drop for NativeSerialPort {
        fn drop(&mut self) {
            unsafe {
                libc::flock(self.fd.as_raw_fd(), libc::LOCK_UN | libc::LOCK_NB);
            }
        }
    }

    impl SerialTransport for NativeSerialPort {
        fn port_name(&self) -> &str {
            &self.port_path
        }

        fn write(&mut self, data: &[u8]) -> Result<usize> {
            let mut written = 0usize;
            while written < data.len() {
                let n = unsafe {
                    libc::write(
                        self.fd.as_raw_fd(),
                        data[written..].as_ptr().cast::<libc::c_void>(),
                        data.len() - written,
                    )
                };
                if n < 0 {
                    let err = std::io::Error::last_os_error();
                    if err.kind() == std::io::ErrorKind::WouldBlock {
                        let mut pfd = libc::pollfd {
                            fd: self.fd.as_raw_fd(),
                            events: libc::POLLOUT,
                            revents: 0,
                        };
                        let pret = unsafe { libc::poll(&mut pfd, 1, 1000) };
                        if pret <= 0 {
                            return Err(err.into());
                        }
                        continue;
                    }
                    return Err(err.into());
                }
                written += n as usize;
            }
            unsafe {
                libc::tcdrain(self.fd.as_raw_fd());
            }
            Ok(written)
        }

        fn read(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            let mut pfd = libc::pollfd {
                fd: self.fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let timeout = timeout_ms.min(i32::MAX as u32) as libc::c_int;
            let ready = unsafe { libc::poll(&mut pfd, 1, timeout) };
            if ready < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if ready == 0 {
                return Ok(0);
            }
            let n = unsafe {
                libc::read(
                    self.fd.as_raw_fd(),
                    buf.as_mut_ptr().cast::<libc::c_void>(),
                    buf.len(),
                )
            };
            if n < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::WouldBlock {
                    return Ok(0);
                }
                return Err(err.into());
            }
            Ok(n as usize)
        }

        fn flush_rx(&mut self) -> Result<()> {
            if unsafe { libc::tcflush(self.fd.as_raw_fd(), libc::TCIFLUSH) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }

        fn set_dtr(&mut self, level: bool) -> Result<()> {
            let mut status: libc::c_int = 0;
            if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCMGET, &mut status) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if level {
                status |= libc::TIOCM_DTR;
            } else {
                status &= !libc::TIOCM_DTR;
            }
            if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCMSET, &status) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }

        fn set_rts(&mut self, level: bool) -> Result<()> {
            let mut status: libc::c_int = 0;
            if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCMGET, &mut status) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if level {
                status |= libc::TIOCM_RTS;
            } else {
                status &= !libc::TIOCM_RTS;
            }
            if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCMSET, &status) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }

        fn send_break(&mut self, duration_ms: u32) -> Result<()> {
            if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCSBRK) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            std::thread::sleep(Duration::from_millis(duration_ms.max(1) as u64));
            if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCCBRK) } < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }
    }

    fn read_trimmed(path: &Path) -> String {
        std::fs::read_to_string(path)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }

    fn read_hex_opt(path: &Path) -> Option<u16> {
        let raw = std::fs::read_to_string(path).ok()?;
        let trimmed = raw.trim().strip_prefix("0x").unwrap_or(raw.trim());
        u16::from_str_radix(trimmed, 16).ok()
    }

    fn find_usb_device_dir(tty_sysfs: &Path) -> Option<PathBuf> {
        let resolved = std::fs::canonicalize(tty_sysfs).ok()?;
        if !resolved.to_string_lossy().contains("usb") {
            return None;
        }
        let mut cur: Option<&Path> = Some(&resolved);
        while let Some(dir) = cur {
            if dir.join("idVendor").is_file() && dir.join("idProduct").is_file() {
                return Some(dir.to_path_buf());
            }
            cur = dir.parent();
        }
        None
    }

    /// Scan `/sys/class/tty/ttyUSB*` and `/sys/class/tty/ttyACM*` for USB serial devices.
    pub fn enumerate_usb_serial_ports() -> Vec<SerialPortInfo> {
        let mut ports = Vec::new();
        let Ok(entries) = std::fs::read_dir("/sys/class/tty") else {
            return ports;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("ttyUSB") && !name.starts_with("ttyACM") {
                continue;
            }
            let Some(usb_dir) = find_usb_device_dir(&entry.path()) else {
                continue;
            };
            let vendor_id = read_hex_opt(&usb_dir.join("idVendor"));
            let product_id = read_hex_opt(&usb_dir.join("idProduct"));
            ports.push(SerialPortInfo {
                port_path: format!("/dev/{}", name),
                vendor_id,
                product_id,
                manufacturer: read_trimmed(&usb_dir.join("manufacturer")),
                product: read_trimmed(&usb_dir.join("product")),
                serial: read_trimmed(&usb_dir.join("serial")),
            });
        }
        ports.sort_by(|a, b| a.port_path.cmp(&b.port_path));
        ports
    }
}

#[cfg(target_os = "windows")]
mod linux_impl {
    use super::{SerialConfig, SerialParity, SerialPortInfo, SerialStopBits, SerialTransport};
    use anyhow::{Context, Result};
    use std::io;
    use windows_sys::Win32::Devices::Communication::{
        CLRDTR, CLRRTS, COMMTIMEOUTS, ClearCommBreak, DCB, EVENPARITY, EscapeCommFunction,
        GetCommState, NOPARITY, ODDPARITY, ONESTOPBIT, PURGE_RXCLEAR, PurgeComm, SETDTR, SETRTS,
        SetCommBreak, SetCommState, SetCommTimeouts, TWOSTOPBITS,
    };
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
    };

    pub struct NativeSerialPort {
        port_path: String,
        handle: HANDLE,
    }

    // SAFETY: Win32 serial HANDLE is owned exclusively by NativeSerialPort and accessed via &mut self.
    unsafe impl Send for NativeSerialPort {}

    impl Drop for NativeSerialPort {
        fn drop(&mut self) {
            if self.handle != INVALID_HANDLE_VALUE && !self.handle.is_null() {
                unsafe { CloseHandle(self.handle) };
            }
        }
    }

    impl NativeSerialPort {
        pub fn open(port_path: &str, config: SerialConfig) -> Result<Self> {
            let win_path = if port_path.starts_with(r"\\.\") {
                port_path.to_string()
            } else {
                format!(r"\\.\{}", port_path)
            };
            let wide: Vec<u16> = win_path.encode_utf16().chain(std::iter::once(0)).collect();
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    std::ptr::null_mut(),
                )
            };
            if handle == INVALID_HANDLE_VALUE || handle.is_null() {
                return Err(io::Error::last_os_error())
                    .with_context(|| format!("failed to open serial port '{}'", port_path));
            }

            let mut dcb: DCB = unsafe { std::mem::zeroed() };
            dcb.DCBlength = std::mem::size_of::<DCB>() as u32;
            if unsafe { GetCommState(handle, &mut dcb) } == 0 {
                let err = io::Error::last_os_error();
                unsafe { CloseHandle(handle) };
                return Err(err.into());
            }
            dcb.BaudRate = config.baud;
            dcb.ByteSize = config.data_bits;
            dcb.Parity = match config.parity {
                SerialParity::None => NOPARITY,
                SerialParity::Even => EVENPARITY,
                SerialParity::Odd => ODDPARITY,
            };
            dcb.StopBits = match config.stop_bits {
                SerialStopBits::One => ONESTOPBIT,
                SerialStopBits::Two => TWOSTOPBITS,
            };
            if unsafe { SetCommState(handle, &dcb) } == 0 {
                let err = io::Error::last_os_error();
                unsafe { CloseHandle(handle) };
                return Err(err.into());
            }

            let timeouts = COMMTIMEOUTS {
                ReadIntervalTimeout: 50,
                ReadTotalTimeoutMultiplier: 0,
                ReadTotalTimeoutConstant: 100,
                WriteTotalTimeoutMultiplier: 0,
                WriteTotalTimeoutConstant: 500,
            };
            let _ = unsafe { SetCommTimeouts(handle, &timeouts) };

            Ok(Self {
                port_path: port_path.to_string(),
                handle,
            })
        }

        pub fn open_baud(port_path: &str, baud: u32) -> Result<Self> {
            Self::open(
                port_path,
                SerialConfig {
                    baud,
                    ..Default::default()
                },
            )
        }
    }

    impl SerialTransport for NativeSerialPort {
        fn port_name(&self) -> &str {
            &self.port_path
        }

        fn write(&mut self, data: &[u8]) -> Result<usize> {
            let mut written: u32 = 0;
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    data.as_ptr(),
                    data.len() as u32,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(written as usize)
        }

        fn read(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize> {
            let timeouts = COMMTIMEOUTS {
                ReadIntervalTimeout: 0,
                ReadTotalTimeoutMultiplier: 0,
                ReadTotalTimeoutConstant: timeout_ms.max(1),
                WriteTotalTimeoutMultiplier: 0,
                WriteTotalTimeoutConstant: 500,
            };
            let _ = unsafe { SetCommTimeouts(self.handle, &timeouts) };
            let mut read: u32 = 0;
            let ok = unsafe {
                ReadFile(
                    self.handle,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(read as usize)
        }

        fn flush_rx(&mut self) -> Result<()> {
            if unsafe { PurgeComm(self.handle, PURGE_RXCLEAR) } == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(())
        }

        fn set_dtr(&mut self, level: bool) -> Result<()> {
            let func = if level { SETDTR } else { CLRDTR };
            if unsafe { EscapeCommFunction(self.handle, func) } == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(())
        }

        fn set_rts(&mut self, level: bool) -> Result<()> {
            let func = if level { SETRTS } else { CLRRTS };
            if unsafe { EscapeCommFunction(self.handle, func) } == 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(())
        }

        fn send_break(&mut self, duration_ms: u32) -> Result<()> {
            let _ = unsafe { SetCommBreak(self.handle) };
            std::thread::sleep(std::time::Duration::from_millis(duration_ms.max(1) as u64));
            let _ = unsafe { ClearCommBreak(self.handle) };
            Ok(())
        }
    }

    pub fn enumerate_usb_serial_ports() -> Vec<SerialPortInfo> {
        let mut ports = Vec::new();
        let subkey: Vec<u16> = "HARDWARE\\DEVICEMAP\\SERIALCOMM\0".encode_utf16().collect();
        let mut hkey = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
            return ports;
        }
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let mut data_buf = [0u16; 256];
            let mut data_bytes = (data_buf.len() * 2) as u32;
            let mut reg_type = 0u32;
            let res = unsafe {
                RegEnumValueW(
                    hkey,
                    index,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    &mut reg_type,
                    data_buf.as_mut_ptr() as *mut u8,
                    &mut data_bytes,
                )
            };
            if res != 0 {
                break;
            }
            let u16_len = (data_bytes as usize / 2).min(data_buf.len());
            let end = data_buf[..u16_len].iter().position(|&c| c == 0).unwrap_or(u16_len);
            let port_name = String::from_utf16_lossy(&data_buf[..end]).trim().to_string();
            if !port_name.is_empty() {
                ports.push(SerialPortInfo {
                    port_path: port_name,
                    vendor_id: None,
                    product_id: None,
                    manufacturer: String::new(),
                    product: String::new(),
                    serial: String::new(),
                });
            }
            index += 1;
        }
        unsafe { RegCloseKey(hkey) };
        ports.sort_by(|a, b| a.port_path.cmp(&b.port_path));
        ports
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod linux_impl {
    use super::{SerialConfig, SerialPortInfo, SerialTransport};
    use anyhow::Result;

    pub struct NativeSerialPort {
        port_path: String,
    }

    impl NativeSerialPort {
        pub fn open(port_path: &str, _config: SerialConfig) -> Result<Self> {
            let _ = port_path;
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }

        pub fn open_baud(port_path: &str, _baud: u32) -> Result<Self> {
            let _ = port_path;
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }
    }

    impl SerialTransport for NativeSerialPort {
        fn port_name(&self) -> &str {
            &self.port_path
        }

        fn write(&mut self, _data: &[u8]) -> Result<usize> {
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }

        fn read(&mut self, _buf: &mut [u8], _timeout_ms: u32) -> Result<usize> {
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }

        fn flush_rx(&mut self) -> Result<()> {
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }

        fn set_dtr(&mut self, _level: bool) -> Result<()> {
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }

        fn set_rts(&mut self, _level: bool) -> Result<()> {
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }

        fn send_break(&mut self, _duration_ms: u32) -> Result<()> {
            anyhow::bail!("NativeSerialPort is only supported on Linux")
        }
    }

    pub fn enumerate_usb_serial_ports() -> Vec<SerialPortInfo> {
        Vec::new()
    }
}

pub use linux_impl::{NativeSerialPort, enumerate_usb_serial_ports};
