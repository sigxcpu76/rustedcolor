use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// OS-abstracted x86 Super I/O port transport (`inb` / `outb`).
pub trait SuperIoTransport: Send {
    fn inb(&mut self, port: u16) -> Result<u8>;
    fn outb(&mut self, port: u16, val: u8) -> Result<()>;
}

#[cfg(target_os = "linux")]
mod superio_linux {
    use super::SuperIoTransport;
    use anyhow::{Context, Result};
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Seek, SeekFrom, Write};

    /// Linux `/dev/port` Super I/O transport (requires root or `CAP_SYS_RAWIO`).
    pub struct LinuxDevPortSuperIo {
        file: File,
    }

    impl LinuxDevPortSuperIo {
        pub fn open() -> Result<Self> {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open("/dev/port")
                .context("failed to open /dev/port (requires root or CAP_SYS_RAWIO)")?;
            Ok(Self { file })
        }
    }

    impl SuperIoTransport for LinuxDevPortSuperIo {
        fn inb(&mut self, port: u16) -> Result<u8> {
            self.file.seek(SeekFrom::Start(port as u64))?;
            let mut buf = [0u8; 1];
            self.file.read_exact(&mut buf)?;
            Ok(buf[0])
        }

        fn outb(&mut self, port: u16, val: u8) -> Result<()> {
            self.file.seek(SeekFrom::Start(port as u64))?;
            self.file.write_all(&[val])?;
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
pub use superio_linux::LinuxDevPortSuperIo;

#[cfg(target_os = "windows")]
pub struct WindowsPawnIoSuperIo {
    _private: (),
}

#[cfg(target_os = "windows")]
impl WindowsPawnIoSuperIo {
    pub fn open() -> Result<Self> {
        anyhow::bail!("Windows PawnIO Super I/O transport stub is not implemented")
    }
}

#[cfg(target_os = "windows")]
impl SuperIoTransport for WindowsPawnIoSuperIo {
    fn inb(&mut self, _port: u16) -> Result<u8> {
        anyhow::bail!("Windows PawnIO Super I/O transport stub is not implemented")
    }

    fn outb(&mut self, _port: u16, _val: u8) -> Result<()> {
        anyhow::bail!("Windows PawnIO Super I/O transport stub is not implemented")
    }
}

/// OS-abstracted SCSI pass-through transport (used by FireCuda HDD & ROG Arion).
pub trait ScsiTransport: Send {
    fn device_path(&self) -> &str;
    fn inquiry(&self) -> Result<(String, String)>;
    fn send_cdb(
        &mut self,
        cdb: &[u8],
        data_out: Option<&[u8]>,
        data_in: Option<&mut [u8]>,
    ) -> Result<usize>;
}

#[cfg(target_os = "linux")]
mod scsi_linux {
    use super::ScsiTransport;
    use anyhow::{Context, Result, bail};
    use std::ffi::c_void;
    use std::fs::{File, OpenOptions};
    use std::os::fd::AsRawFd;

    const SG_IO: libc::c_ulong = 0x2285;
    const SG_DXFER_NONE: libc::c_int = -1;
    const SG_DXFER_TO_DEV: libc::c_int = -2;
    const SG_DXFER_FROM_DEV: libc::c_int = -3;

    #[repr(C)]
    struct SgIoHdr {
        interface_id: libc::c_int,
        dxfer_direction: libc::c_int,
        cmd_len: u8,
        mx_sb_len: u8,
        iovec_count: u16,
        dxfer_len: libc::c_uint,
        dxferp: *mut c_void,
        cmdp: *mut u8,
        sbp: *mut u8,
        timeout: libc::c_uint,
        flags: libc::c_uint,
        pack_id: libc::c_int,
        usr_ptr: *mut c_void,
        status: u8,
        masked_status: u8,
        msg_status: u8,
        sb_len_wr: u8,
        host_status: u16,
        driver_status: u16,
        resid: libc::c_int,
        duration: libc::c_uint,
        info: libc::c_uint,
    }

    /// Linux `/dev/sg*` SCSI generic (`SG_IO`) transport.
    pub struct LinuxScsiSg {
        path: String,
        file: File,
    }

    impl LinuxScsiSg {
        pub fn open(path: impl Into<String>) -> Result<Self> {
            let path = path.into();
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .with_context(|| format!("failed to open SCSI device '{path}'"))?;
            Ok(Self { path, file })
        }

        fn exec_cdb(
            &self,
            cdb: &[u8],
            data_out: Option<&[u8]>,
            data_in: Option<&mut [u8]>,
        ) -> Result<usize> {
            if cdb.is_empty() || cdb.len() > u8::MAX as usize {
                bail!("invalid SCSI CDB length {}", cdb.len());
            }
            let mut cdb_buf = cdb.to_vec();
            let mut sense = [0u8; 32];

            let (dxfer_direction, dxfer_len, dxferp) = match (data_out, data_in) {
                (Some(out_buf), None) => (
                    SG_DXFER_TO_DEV,
                    out_buf.len() as libc::c_uint,
                    out_buf.as_ptr() as *mut c_void,
                ),
                (None, Some(in_buf)) => (
                    SG_DXFER_FROM_DEV,
                    in_buf.len() as libc::c_uint,
                    in_buf.as_mut_ptr() as *mut c_void,
                ),
                (None, None) => (SG_DXFER_NONE, 0, std::ptr::null_mut()),
                (Some(_), Some(_)) => {
                    bail!("bidirectional SCSI SG_IO transfer is not supported")
                }
            };

            let mut hdr = SgIoHdr {
                interface_id: b'S' as libc::c_int,
                dxfer_direction,
                cmd_len: cdb_buf.len() as u8,
                mx_sb_len: sense.len() as u8,
                iovec_count: 0,
                dxfer_len,
                dxferp,
                cmdp: cdb_buf.as_mut_ptr(),
                sbp: sense.as_mut_ptr(),
                timeout: 5000,
                flags: 0,
                pack_id: 0,
                usr_ptr: std::ptr::null_mut(),
                status: 0,
                masked_status: 0,
                msg_status: 0,
                sb_len_wr: 0,
                host_status: 0,
                driver_status: 0,
                resid: 0,
                duration: 0,
                info: 0,
            };

            let ret = unsafe { libc::ioctl(self.file.as_raw_fd(), SG_IO, &mut hdr) };
            if ret < 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if hdr.status != 0 || hdr.host_status != 0 || hdr.driver_status != 0 {
                bail!(
                    "SCSI SG_IO error on '{}': status=0x{:02X} host=0x{:04X} driver=0x{:04X}",
                    self.path,
                    hdr.status,
                    hdr.host_status,
                    hdr.driver_status
                );
            }
            let transferred = (dxfer_len as isize - hdr.resid as isize).max(0) as usize;
            Ok(transferred)
        }
    }

    impl ScsiTransport for LinuxScsiSg {
        fn device_path(&self) -> &str {
            &self.path
        }

        fn inquiry(&self) -> Result<(String, String)> {
            let mut buf = [0u8; 96];
            let cdb = [0x12u8, 0x00, 0x00, 0x00, buf.len() as u8, 0x00];
            let n = self.exec_cdb(&cdb, None, Some(&mut buf))?;
            if n < 32 {
                bail!("short SCSI INQUIRY response ({n} bytes) on '{}'", self.path);
            }
            let vendor = String::from_utf8_lossy(&buf[8..16]).trim().to_string();
            let product = String::from_utf8_lossy(&buf[16..32]).trim().to_string();
            Ok((vendor, product))
        }

        fn send_cdb(
            &mut self,
            cdb: &[u8],
            data_out: Option<&[u8]>,
            data_in: Option<&mut [u8]>,
        ) -> Result<usize> {
            self.exec_cdb(cdb, data_out, data_in)
        }
    }

    /// Enumerate `/dev/sg*` SCSI generic device nodes on Linux.
    pub fn enumerate_scsi_sg_devices() -> Vec<String> {
        let mut devs = Vec::new();
        let Ok(entries) = std::fs::read_dir("/dev") else {
            return devs;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(rest) = name.strip_prefix("sg")
                && !rest.is_empty()
                && rest.chars().all(|c| c.is_ascii_digit())
            {
                devs.push(format!("/dev/{}", name));
            }
        }
        devs.sort();
        devs
    }
}

#[cfg(target_os = "linux")]
pub use scsi_linux::{LinuxScsiSg, enumerate_scsi_sg_devices};

#[cfg(target_os = "windows")]
pub struct WindowsSptiScsi {
    path: String,
}

#[cfg(target_os = "windows")]
impl WindowsSptiScsi {
    pub fn open(path: impl Into<String>) -> Result<Self> {
        let _ = path;
        anyhow::bail!("Windows SPTI SCSI transport stub is not implemented")
    }
}

#[cfg(target_os = "windows")]
impl ScsiTransport for WindowsSptiScsi {
    fn device_path(&self) -> &str {
        &self.path
    }

    fn inquiry(&self) -> Result<(String, String)> {
        anyhow::bail!("Windows SPTI SCSI transport stub is not implemented")
    }

    fn send_cdb(
        &mut self,
        _cdb: &[u8],
        _data_out: Option<&[u8]>,
        _data_in: Option<&mut [u8]>,
    ) -> Result<usize> {
        anyhow::bail!("Windows SPTI SCSI transport stub is not implemented")
    }
}

#[cfg(not(target_os = "linux"))]
pub fn enumerate_scsi_sg_devices() -> Vec<String> {
    Vec::new()
}

/// OS-abstracted sysfs filesystem transport (for Linux LED/WMI/platform controllers).
pub trait SysfsTransport: Send {
    fn read_to_string(&self, path: &Path) -> Result<String>;
    fn write_str(&self, path: &Path, val: &str) -> Result<()>;
    fn exists(&self, path: &Path) -> bool;
    fn list_dir(&self, path: &Path) -> Result<Vec<PathBuf>>;
}

/// Native `std::fs` implementation of `SysfsTransport`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeSysfsTransport;

impl SysfsTransport for NativeSysfsTransport {
    fn read_to_string(&self, path: &Path) -> Result<String> {
        std::fs::read_to_string(path)
            .with_context(|| format!("failed to read sysfs file '{}'", path.display()))
    }

    fn write_str(&self, path: &Path, val: &str) -> Result<()> {
        std::fs::write(path, val)
            .with_context(|| format!("failed to write sysfs file '{}'", path.display()))
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn list_dir(&self, path: &Path) -> Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(path)
            .with_context(|| format!("failed to read sysfs directory '{}'", path.display()))?
        {
            out.push(entry?.path());
        }
        out.sort();
        Ok(out)
    }
}
