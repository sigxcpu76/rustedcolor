use anyhow::Result;
use hidapi::{HidApi, HidDevice};
use std::ffi::CString;

/// Enumerated HID device metadata (OS-agnostic).
#[derive(Clone, Debug)]
pub struct HidDeviceInfo {
    pub path: CString,
    pub path_str: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: String,
    pub manufacturer: String,
    pub product_string: String,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
}

/// OS-abstracted HID device handle.
pub trait HidTransport: Send {
    fn write(&self, data: &[u8]) -> Result<usize>;
    fn read_timeout(&self, buf: &mut [u8], timeout_ms: i32) -> Result<usize>;
    fn read(&self, buf: &mut [u8]) -> Result<usize> {
        self.read_timeout(buf, -1)
    }
    fn send_feature_report(&self, data: &[u8]) -> Result<()>;
    fn get_feature_report(&self, buf: &mut [u8]) -> Result<usize>;
}

/// Native `hidapi` (Linux hidraw) implementation of `HidTransport`.
pub struct NativeHidDevice {
    inner: HidDevice,
}

impl NativeHidDevice {
    pub fn open_path(api: &HidApi, path: &CString) -> Result<Self> {
        let inner = api.open_path(path)?;
        Ok(Self { inner })
    }
}

impl HidTransport for NativeHidDevice {
    fn write(&self, data: &[u8]) -> Result<usize> {
        Ok(self.inner.write(data)?)
    }

    fn read_timeout(&self, buf: &mut [u8], timeout_ms: i32) -> Result<usize> {
        Ok(self.inner.read_timeout(buf, timeout_ms)?)
    }

    fn send_feature_report(&self, data: &[u8]) -> Result<()> {
        self.inner.send_feature_report(data)?;
        Ok(())
    }

    fn get_feature_report(&self, buf: &mut [u8]) -> Result<usize> {
        Ok(self.inner.get_feature_report(buf)?)
    }
}

/// Enumerate all HID devices on the system using `hidapi`.
pub fn enumerate_hid_devices(api: &HidApi) -> Vec<HidDeviceInfo> {
    api.device_list()
        .map(|d| HidDeviceInfo {
            path: d.path().to_owned(),
            path_str: d.path().to_string_lossy().into_owned(),
            vendor_id: d.vendor_id(),
            product_id: d.product_id(),
            serial_number: d.serial_number().unwrap_or_default().to_string(),
            manufacturer: d.manufacturer_string().unwrap_or_default().to_string(),
            product_string: d.product_string().unwrap_or_default().to_string(),
            interface_number: d.interface_number(),
            usage_page: d.usage_page(),
            usage: d.usage(),
        })
        .collect()
}

/// OS-abstracted I2C/SMBus interface (for motherboard/RAM/GPU I2C controllers).
pub trait I2cTransport: Send {
    fn bus_name(&self) -> &str;
    fn dev_path(&self) -> &str {
        ""
    }
    fn write_quick(&mut self, _addr: u8, _val: u8) -> Result<()> {
        anyhow::bail!("I2C write_quick not implemented")
    }
    fn read_byte(&mut self, _addr: u8) -> Result<u8> {
        anyhow::bail!("I2C read_byte not implemented")
    }
    fn write_byte(&mut self, _addr: u8, _val: u8) -> Result<()> {
        anyhow::bail!("I2C write_byte not implemented")
    }
    fn read_byte_data(&mut self, addr: u8, reg: u8) -> Result<u8>;
    fn write_byte_data(&mut self, addr: u8, reg: u8, val: u8) -> Result<()>;
    fn read_word_data(&mut self, _addr: u8, _reg: u8) -> Result<u16> {
        anyhow::bail!("I2C read_word_data not implemented")
    }
    fn write_word_data(&mut self, _addr: u8, _reg: u8, _val: u16) -> Result<()> {
        anyhow::bail!("I2C write_word_data not implemented")
    }
    fn read_block_data(&mut self, _addr: u8, _reg: u8) -> Result<Vec<u8>> {
        anyhow::bail!("I2C read_block_data not implemented")
    }
    fn write_block_data(&mut self, addr: u8, reg: u8, data: &[u8]) -> Result<()>;
    fn write_smbus_block_data(&mut self, _addr: u8, _reg: u8, _data: &[u8]) -> Result<()> {
        anyhow::bail!("I2C write_smbus_block_data not implemented")
    }
    fn read_i2c_block_data(&mut self, _addr: u8, _reg: u8, _len: u8) -> Result<Vec<u8>> {
        anyhow::bail!("I2C read_i2c_block_data not implemented")
    }
    fn i2c_write_raw(&mut self, _addr: u8, _data: &[u8]) -> Result<()> {
        anyhow::bail!("I2C i2c_write_raw not implemented")
    }
    fn i2c_read_raw(&mut self, _addr: u8, _buf: &mut [u8]) -> Result<usize> {
        anyhow::bail!("I2C i2c_read_raw not implemented")
    }
}

#[cfg(target_os = "windows")]
fn read_windows_bios_reg_string(value_name: &str) -> String {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};

    let subkey: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\BIOS\0"
        .encode_utf16()
        .collect();
    let val: Vec<u16> = value_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut buf = [0u16; 256];
    let mut byte_len = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut byte_len,
        )
    };
    if status != 0 || byte_len < 2 {
        return String::new();
    }
    let u16_len = (byte_len as usize / 2).min(buf.len());
    let end = buf[..u16_len]
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(u16_len);
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

/// Read motherboard DMI board name on Linux (`/sys/class/dmi/id/board_name`) or Windows registry.
pub fn read_dmi_board_name() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/sys/class/dmi/id/board_name")
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }
    #[cfg(target_os = "windows")]
    {
        read_windows_bios_reg_string("BaseBoardProduct")
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        String::new()
    }
}

/// Read motherboard DMI board vendor on Linux (`/sys/class/dmi/id/board_vendor`) or Windows registry.
pub fn read_dmi_board_vendor() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/sys/class/dmi/id/board_vendor")
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }
    #[cfg(target_os = "windows")]
    {
        read_windows_bios_reg_string("BaseBoardManufacturer")
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        String::new()
    }
}
