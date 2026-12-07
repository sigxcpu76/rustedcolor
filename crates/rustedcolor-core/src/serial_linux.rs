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

#[cfg(not(target_os = "linux"))]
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
