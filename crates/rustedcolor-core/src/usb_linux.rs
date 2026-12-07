use anyhow::{Context as AnyhowContext, Result};
use rusb::UsbContext;
use std::time::Duration;

/// Enumerated direct USB (libusb) device metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbDeviceInfo {
    pub bus: u8,
    pub address: u8,
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: String,
    pub manufacturer: String,
    pub product_string: String,
}

/// OS-abstracted direct USB (libusb) transport trait.
pub trait UsbTransport: Send {
    fn control_write(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
        timeout_ms: u64,
    ) -> Result<usize>;
    fn control_read(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        buf: &mut [u8],
        timeout_ms: u64,
    ) -> Result<usize>;
    fn bulk_write(&self, endpoint: u8, data: &[u8], timeout_ms: u64) -> Result<usize>;
    fn bulk_read(&self, endpoint: u8, buf: &mut [u8], timeout_ms: u64) -> Result<usize>;
    fn interrupt_write(&self, endpoint: u8, data: &[u8], timeout_ms: u64) -> Result<usize>;
    fn interrupt_read(&self, endpoint: u8, buf: &mut [u8], timeout_ms: u64) -> Result<usize>;
    fn claim_interface(&mut self, iface: u8) -> Result<()>;
    fn release_interface(&mut self, iface: u8) -> Result<()>;
    fn set_auto_detach_kernel_driver(&mut self, enable: bool) -> Result<()>;
    fn reset_device(&mut self) -> Result<()>;
}

/// Native `rusb` (libusb-1.0) implementation of `UsbTransport`.
pub struct NativeUsbDevice {
    handle: rusb::DeviceHandle<rusb::Context>,
}

impl NativeUsbDevice {
    pub fn open_vid_pid(vendor_id: u16, product_id: u16) -> Result<Self> {
        let ctx = rusb::Context::new().context("failed to initialize libusb context")?;
        let handle = ctx
            .open_device_with_vid_pid(vendor_id, product_id)
            .with_context(|| {
                format!(
                    "USB device {:04X}:{:04X} not found or inaccessible",
                    vendor_id, product_id
                )
            })?;
        Ok(Self { handle })
    }

    pub fn open_bus_address(bus: u8, address: u8) -> Result<Self> {
        let ctx = rusb::Context::new().context("failed to initialize libusb context")?;
        let devices = ctx.devices().context("failed to list USB devices")?;
        for dev in devices.iter() {
            if dev.bus_number() == bus && dev.address() == address {
                let handle = dev.open().with_context(|| {
                    format!("failed to open USB device at bus {bus} address {address}")
                })?;
                return Ok(Self { handle });
            }
        }
        anyhow::bail!("USB device at bus {} address {} not found", bus, address)
    }

    pub fn open_info(info: &UsbDeviceInfo) -> Result<Self> {
        let ctx = rusb::Context::new().context("failed to initialize libusb context")?;
        let devices = ctx.devices().context("failed to list USB devices")?;
        for dev in devices.iter() {
            if dev.bus_number() == info.bus
                && dev.address() == info.address
                && let Ok(desc) = dev.device_descriptor()
                && desc.vendor_id() == info.vendor_id
                && desc.product_id() == info.product_id
            {
                let handle = dev.open().with_context(|| {
                    format!(
                        "failed to open USB device {:04X}:{:04X} (bus {} addr {})",
                        info.vendor_id, info.product_id, info.bus, info.address
                    )
                })?;
                return Ok(Self { handle });
            }
        }
        Self::open_vid_pid(info.vendor_id, info.product_id)
    }
}

impl UsbTransport for NativeUsbDevice {
    fn control_write(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
        timeout_ms: u64,
    ) -> Result<usize> {
        Ok(self.handle.write_control(
            request_type,
            request,
            value,
            index,
            data,
            Duration::from_millis(timeout_ms),
        )?)
    }

    fn control_read(
        &self,
        request_type: u8,
        request: u8,
        value: u16,
        index: u16,
        buf: &mut [u8],
        timeout_ms: u64,
    ) -> Result<usize> {
        Ok(self.handle.read_control(
            request_type,
            request,
            value,
            index,
            buf,
            Duration::from_millis(timeout_ms),
        )?)
    }

    fn bulk_write(&self, endpoint: u8, data: &[u8], timeout_ms: u64) -> Result<usize> {
        Ok(self
            .handle
            .write_bulk(endpoint, data, Duration::from_millis(timeout_ms))?)
    }

    fn bulk_read(&self, endpoint: u8, buf: &mut [u8], timeout_ms: u64) -> Result<usize> {
        Ok(self
            .handle
            .read_bulk(endpoint, buf, Duration::from_millis(timeout_ms))?)
    }

    fn interrupt_write(&self, endpoint: u8, data: &[u8], timeout_ms: u64) -> Result<usize> {
        Ok(self
            .handle
            .write_interrupt(endpoint, data, Duration::from_millis(timeout_ms))?)
    }

    fn interrupt_read(&self, endpoint: u8, buf: &mut [u8], timeout_ms: u64) -> Result<usize> {
        Ok(self
            .handle
            .read_interrupt(endpoint, buf, Duration::from_millis(timeout_ms))?)
    }

    fn claim_interface(&mut self, iface: u8) -> Result<()> {
        Ok(self.handle.claim_interface(iface)?)
    }

    fn release_interface(&mut self, iface: u8) -> Result<()> {
        Ok(self.handle.release_interface(iface)?)
    }

    fn set_auto_detach_kernel_driver(&mut self, enable: bool) -> Result<()> {
        Ok(self.handle.set_auto_detach_kernel_driver(enable)?)
    }

    fn reset_device(&mut self) -> Result<()> {
        Ok(self.handle.reset()?)
    }
}

/// Enumerate all USB devices visible to `libusb`. Returns empty `Vec` if USB is unavailable.
pub fn enumerate_usb_devices() -> Vec<UsbDeviceInfo> {
    let Ok(ctx) = rusb::Context::new() else {
        return Vec::new();
    };
    let Ok(devices) = ctx.devices() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for dev in devices.iter() {
        let Ok(desc) = dev.device_descriptor() else {
            continue;
        };
        let (manufacturer, product_string, serial_number) = if let Ok(handle) = dev.open() {
            let timeout = Duration::from_millis(200);
            let langs = handle.read_languages(timeout).unwrap_or_default();
            if let Some(lang) = langs.first().copied() {
                (
                    handle
                        .read_manufacturer_string(lang, &desc, timeout)
                        .unwrap_or_default(),
                    handle
                        .read_product_string(lang, &desc, timeout)
                        .unwrap_or_default(),
                    handle
                        .read_serial_number_string(lang, &desc, timeout)
                        .unwrap_or_default(),
                )
            } else {
                (
                    handle
                        .read_manufacturer_string_ascii(&desc)
                        .unwrap_or_default(),
                    handle.read_product_string_ascii(&desc).unwrap_or_default(),
                    handle
                        .read_serial_number_string_ascii(&desc)
                        .unwrap_or_default(),
                )
            }
        } else {
            (String::new(), String::new(), String::new())
        };
        out.push(UsbDeviceInfo {
            bus: dev.bus_number(),
            address: dev.address(),
            vendor_id: desc.vendor_id(),
            product_id: desc.product_id(),
            serial_number,
            manufacturer,
            product_string,
        });
    }
    out
}
