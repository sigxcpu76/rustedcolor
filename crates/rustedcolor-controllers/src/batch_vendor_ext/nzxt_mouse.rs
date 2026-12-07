use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, Mode,
    ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const NZXT_VID: u16 = 0x1E71;
pub const NZXT_LIFT_PID: u16 = 0x2100;

pub const NZXT_MOUSE_UDEV_IDS: &[(Option<u16>, Option<u16>)] =
    &[(Some(NZXT_VID), Some(NZXT_LIFT_PID))];

pub struct NzxtMouseController {
    dev: Box<dyn HidTransport>,
    state: ControllerState,
}

impl NzxtMouseController {
    pub fn open(dev: Box<dyn HidTransport>, location: String) -> Result<Self> {
        let mut req = [0u8; 64];
        req[0] = 0x43;
        req[1] = 0x81;
        req[3] = 0x01;
        let _ = dev.write(&req);
        let mut resp = [0u8; 64];
        let mut fw = String::new();
        for _ in 0..5 {
            match dev.read_timeout(&mut resp, 30) {
                Ok(n) if n >= 6 && resp[0] == 0x43 && resp[1] == 0x86 => {
                    fw = format!("{}.{}.{}", resp[3], resp[4], resp[5]);
                    break;
                }
                Ok(0) | Err(_) => break,
                _ => {}
            }
        }

        let zones = vec![
            Zone { name: "Left".into(), zone_type: ZoneType::Linear, start_idx: 0, leds_count: 3, leds_min: 3, leds_max: 3, ..Default::default() },
            Zone { name: "Right".into(), zone_type: ZoneType::Linear, start_idx: 3, leds_count: 3, leds_min: 3, leds_max: 3, ..Default::default() },
        ];
        let leds = (0..3).map(|i| Led { name: format!("Left LED {i}"), value: i })
            .chain((0..3).map(|i| Led { name: format!("Right LED {i}"), value: i + 3 }))
            .collect();
        let state = ControllerState {
            name: "NZXT Lift".into(),
            vendor: "NZXT".into(),
            description: "NZXT Mouse Device".into(),
            version: fw,
            location,
            device_type: DeviceType::Mouse,
            flags: ControllerFlags::LOCAL,
            modes: vec![Mode {
                name: "Direct".into(),
                value: 0xFFFF,
                flags: ModeFlags::HAS_PER_LED_COLOR,
                color_mode: ModeColorMode::PerLed,
                ..Default::default()
            }],
            active_mode: 0,
            zones,
            leds,
            colors: vec![RgbColor::BLACK; 6],
            ..Default::default()
        };
        info!("Initialized {}", state.name);
        Ok(Self { dev, state })
    }
}

impl RgbController for NzxtMouseController {
    fn state(&self) -> &ControllerState { &self.state }
    fn state_mut(&mut self) -> &mut ControllerState { &mut self.state }

    fn device_update_leds(&mut self) -> Result<()> {
        let g = |i: usize| self.state.colors.get(i).copied().unwrap_or(RgbColor::BLACK);
        let mut pkt = [0u8; 64];
        pkt[0] = 0x43;
        pkt[1] = 0xAE;
        pkt[3] = 0x10;
        pkt[4] = 0x02;
        pkt[5] = 0x3F;
        pkt[24] = 0x06;
        let order = [(25usize, g(2)), (29, g(1)), (33, g(0)), (37, g(3)), (41, g(4)), (45, g(5))];
        for (off, c) in order {
            pkt[off] = c.r();
            pkt[off + 1] = c.g();
            pkt[off + 2] = c.b();
        }
        self.dev.write(&pkt)?;
        Ok(())
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn matches_nzxt_mouse(info: &HidDeviceInfo) -> bool {
    info.vendor_id == NZXT_VID
        && info.product_id == NZXT_LIFT_PID
        && (info.interface_number == -1 || info.interface_number == 0)
        && (info.usage_page == 0 || (info.usage_page == 0xFFCA && info.usage == 1))
}

pub fn detect_nzxt_mouse(api: &HidApi, devices: &[HidDeviceInfo]) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for info in devices {
        if !matches_nzxt_mouse(info) {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match NzxtMouseController::open(Box::new(dev), format!("HID: {}", info.path_str)) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init NZXT Lift: {e}"),
            },
            Err(e) => warn!("Failed to open NZXT Lift: {e}"),
        }
    }
    found
}
