use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerState, DeviceType, HidDeviceInfo, HidTransport, NativeHidDevice, ResourceManager,
    RgbColor, RgbController,
};

#[derive(Clone, Copy, Debug)]
pub struct HardwareHidMatch {
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub interface: Option<i32>,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
}

impl HardwareHidMatch {
    pub const fn new(
        vid: Option<u16>,
        pid: Option<u16>,
        interface: Option<i32>,
        usage_page: Option<u16>,
        usage: Option<u16>,
    ) -> Self {
        Self {
            vid,
            pid,
            interface,
            usage_page,
            usage,
        }
    }

    pub fn matches(&self, info: &HidDeviceInfo) -> bool {
        if let Some(vid) = self.vid
            && info.vendor_id != vid
        {
            return false;
        }
        if let Some(pid) = self.pid
            && info.product_id != pid
        {
            return false;
        }
        if let Some(iface) = self.interface
            && info.interface_number != iface
        {
            return false;
        }
        if let Some(up) = self.usage_page
            && info.usage_page != up
        {
            return false;
        }
        if let Some(u) = self.usage
            && info.usage != u
        {
            return false;
        }
        true
    }
}

pub fn open_hid_transport(api: &HidApi, info: &HidDeviceInfo) -> Option<Box<dyn HidTransport>> {
    NativeHidDevice::open_path(api, &info.path)
        .ok()
        .map(|dev| Box::new(dev) as Box<dyn HidTransport>)
}

pub fn detect_matching_devices<F>(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    matcher: HardwareHidMatch,
    mut build: F,
) -> Vec<Box<dyn RgbController>>
where
    F: FnMut(Box<dyn HidTransport>, &HidDeviceInfo) -> Option<Box<dyn RgbController>>,
{
    let mut out = Vec::new();
    for info in devices {
        if matcher.matches(info)
            && let Some(dev) = open_hid_transport(api, info)
            && let Some(ctrl) = build(dev, info)
        {
            out.push(ctrl);
        }
    }
    out
}

pub fn register_hid_entry<F>(
    rm: &ResourceManager,
    name: &'static str,
    matcher: HardwareHidMatch,
    build: F,
) where
    F: Fn(Box<dyn HidTransport>, &HidDeviceInfo) -> Option<Box<dyn RgbController>>
        + Send
        + Sync
        + 'static,
{
    rm.register_usb_hid_udev_ids(name, &[(matcher.vid, matcher.pid)]);
    rm.register_hid_detector(
        name,
        Box::new(move |api, devices| detect_matching_devices(api, devices, matcher, |d, i| build(d, i))),
    );
}

pub fn hid_write_padded<const N: usize>(dev: &dyn HidTransport, payload: &[u8]) -> anyhow::Result<usize> {
    let mut buf = [0u8; N];
    let n = payload.len().min(N);
    buf[..n].copy_from_slice(&payload[..n]);
    dev.write(&buf)
}

#[allow(dead_code)]
pub fn sleep_ms(ms: u64) {
    #[cfg(not(test))]
    std::thread::sleep(std::time::Duration::from_millis(ms));
    #[cfg(test)]
    let _ = ms;
}

pub fn new_state(
    name: impl Into<String>,
    vendor: impl Into<String>,
    device_type: DeviceType,
) -> ControllerState {
    ControllerState {
        name: name.into(),
        vendor: vendor.into(),
        device_type,
        ..Default::default()
    }
}

pub fn zone_colors(state: &ControllerState, zone_idx: usize) -> &[RgbColor] {
    state.zone_colors(zone_idx).unwrap_or(&[])
}

pub fn zone_for_led(state: &ControllerState, led_idx: usize) -> Option<usize> {
    state.zones.iter().position(|z| {
        led_idx >= z.start_idx && led_idx < z.start_idx + z.leds_count as usize
    })
}

pub struct KeepaliveLoop {
    run: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl KeepaliveLoop {
    pub fn disabled() -> Self {
        Self {
            run: Arc::new(AtomicBool::new(false)),
            handle: None,
        }
    }

    pub fn spawn<F>(interval_ms: u64, mut tick: F) -> Self
    where
        F: FnMut() + Send + 'static,
    {
        let run = Arc::new(AtomicBool::new(true));
        let flag = run.clone();
        let handle = std::thread::spawn(move || {
            let sleep_step = std::time::Duration::from_millis(interval_ms.min(200));
            while flag.load(Ordering::Relaxed) {
                tick();
                let mut elapsed = 0u64;
                while elapsed < interval_ms && flag.load(Ordering::Relaxed) {
                    std::thread::sleep(sleep_step);
                    elapsed = elapsed.saturating_add(sleep_step.as_millis() as u64);
                }
            }
        });
        Self {
            run,
            handle: Some(handle),
        }
    }
}

impl Drop for KeepaliveLoop {
    fn drop(&mut self) {
        self.run.store(false, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
