use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone, ZoneType,
};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;

const CMD_SET: u8 = 0x01;
const CMD_GET: u8 = 0x02;
const CMD_STOP_TX: u8 = 0x05;
const CMD_BLK_W1: u8 = 0x06;
const CMD_BLK_WN: u8 = 0x07;
const CMD_START_TX: u8 = 0x0D;

const VALUE_MODE: u8 = 0x03;
const MODE_HW: u8 = 0x01;
const MODE_SW: u8 = 0x02;

const WRITE_WIRED_ID: u8 = 0x08;
const WRITE_WIRELESS_ID: u8 = 0x09;
const WRITE_K57_WIRED_ID: u8 = 0x80;

const LIGHT_CTRL1: u8 = 0x01;
const LIGHT_CTRL2: u8 = 0x22;

const MODE_DIRECT: i32 = 0x0012;
const MODE_STATIC: i32 = 0x207E;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum V2Flavor {
    Software,
    Hardware,
}

#[derive(Clone, Copy)]
pub struct V2ZoneSpec {
    pub name: &'static str,
    pub zone_type: ZoneType,
    pub rows: u8,
    pub cols: u8,
}

#[derive(Clone, Copy)]
pub struct CorsairV2DeviceSpec {
    pub pid: u16,
    pub name: &'static str,
    pub device_type: DeviceType,
    pub flavor: V2Flavor,
    pub rows: u8,
    pub cols: u8,
    pub zones: &'static [V2ZoneSpec],
    pub light_ctrl_reg: u8,
    pub pkt_size: usize,
}

const Z_KB_1X6: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Linear, rows: 1, cols: 6 }];
const Z_KB_7X22: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 7, cols: 22 }];
const Z_KB_6X21: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 21 }];
const Z_KB_6X14: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 14 }];
const Z_KB_6X17: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 6, cols: 17 }];
const Z_KB_5X14: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 5, cols: 14 }];
const Z_KB_7X21: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 7, cols: 21 }];
const Z_KB_7X17: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 7, cols: 17 }];
const Z_KB_8X22: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 8, cols: 22 }];
const Z_KB_12X24: &[V2ZoneSpec] = &[V2ZoneSpec { name: "Keyboard", zone_type: ZoneType::Matrix, rows: 12, cols: 24 }];

const Z_DARK_CORE: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Side Buttons", zone_type: ZoneType::Linear, rows: 1, cols: 4 },
    V2ZoneSpec { name: "Rear Left", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Rear Right", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "DPI & Indicator Zone", zone_type: ZoneType::Linear, rows: 1, cols: 4 },
];
const Z_HARPOON_WL: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Indicator", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_IRONCLAW_WL: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Buttons", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Side Zone", zone_type: ZoneType::Linear, rows: 1, cols: 3 },
];
const Z_KATAR_PRO: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "DPI", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_M55: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Middle Button", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_M65_ULTRA_WIRED: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Indicator", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_M65_ULTRA_WL: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "DPI", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_M75_WIRED: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_M75_WL: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Bottom", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_SCIMITAR_V2: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Scroll Wheel", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Front Right", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Side Buttons", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Front Left", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];
const Z_MM700: &[V2ZoneSpec] = &[
    V2ZoneSpec { name: "Left", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Right", zone_type: ZoneType::Single, rows: 1, cols: 1 },
    V2ZoneSpec { name: "Logo", zone_type: ZoneType::Single, rows: 1, cols: 1 },
];

pub const CORSAIR_V2_DEVICES: &[CorsairV2DeviceSpec] = &[
    // Keyboards
    CorsairV2DeviceSpec { pid: 0x1BA4, name: "Corsair K55 RGB PRO", device_type: DeviceType::Keyboard, flavor: V2Flavor::Software, rows: 1, cols: 6, zones: Z_KB_1X6, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B6E, name: "Corsair K57 RGB (Wired)", device_type: DeviceType::Keyboard, flavor: V2Flavor::Software, rows: 7, cols: 22, zones: Z_KB_7X22, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B62, name: "Corsair K57 RGB (Wireless)", device_type: DeviceType::Keyboard, flavor: V2Flavor::Software, rows: 7, cols: 22, zones: Z_KB_7X22, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BA0, name: "Corsair K60 RGB PRO", device_type: DeviceType::Keyboard, flavor: V2Flavor::Software, rows: 6, cols: 21, zones: Z_KB_6X21, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B8D, name: "Corsair K60 RGB PRO SE", device_type: DeviceType::Keyboard, flavor: V2Flavor::Software, rows: 6, cols: 21, zones: Z_KB_6X21, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BAD, name: "Corsair K60 RGB PRO Low Profile", device_type: DeviceType::Keyboard, flavor: V2Flavor::Software, rows: 6, cols: 21, zones: Z_KB_6X21, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BC7, name: "Corsair K60 RGB PRO TKL Black", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 6, cols: 21, zones: Z_KB_6X21, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BED, name: "Corsair K60 RGB PRO TKL White", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 6, cols: 21, zones: Z_KB_6X21, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BAF, name: "Corsair K65 Mini", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 6, cols: 14, zones: Z_KB_6X14, light_ctrl_reg: 0x6E, pkt_size: 1025 },
    CorsairV2DeviceSpec { pid: 0x1BFD, name: "Corsair K70 Core RGB", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 6, cols: 21, zones: Z_KB_6X21, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x2B01, name: "Corsair K70 Core RGB TKL", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 6, cols: 17, zones: Z_KB_6X17, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BB6, name: "Corsair K70 PRO MINI WIRELESS Black", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 5, cols: 14, zones: Z_KB_5X14, light_ctrl_reg: 0x5F, pkt_size: 1025 },
    CorsairV2DeviceSpec { pid: 0x1BD3, name: "Corsair K70 PRO MINI WIRELESS White", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 5, cols: 14, zones: Z_KB_5X14, light_ctrl_reg: 0x5F, pkt_size: 1025 },
    CorsairV2DeviceSpec { pid: 0x1BC4, name: "Corsair K70 RGB PRO", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 7, cols: 21, zones: Z_KB_7X21, light_ctrl_reg: 0x5F, pkt_size: 129 },
    CorsairV2DeviceSpec { pid: 0x1BB3, name: "Corsair K70 RGB PRO V2", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 7, cols: 21, zones: Z_KB_7X21, light_ctrl_reg: 0x5F, pkt_size: 1025 },
    CorsairV2DeviceSpec { pid: 0x1BD4, name: "Corsair K70 PRO OPX White", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 7, cols: 21, zones: Z_KB_7X21, light_ctrl_reg: 0x5F, pkt_size: 1025 },
    CorsairV2DeviceSpec { pid: 0x1B73, name: "Corsair K70 RGB TKL", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 7, cols: 17, zones: Z_KB_7X17, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BB9, name: "Corsair K70 RGB TKL Champion Series", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 7, cols: 17, zones: Z_KB_7X17, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B89, name: "Corsair K95 RGB PLATINUM XT", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 8, cols: 22, zones: Z_KB_8X22, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B7C, name: "Corsair K100 RGB Optical", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 12, cols: 24, zones: Z_KB_12X24, light_ctrl_reg: 0x5F, pkt_size: 1025 },
    CorsairV2DeviceSpec { pid: 0x1BC5, name: "Corsair K100 RGB Optical", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 12, cols: 24, zones: Z_KB_12X24, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B7D, name: "Corsair K100 MX Red", device_type: DeviceType::Keyboard, flavor: V2Flavor::Hardware, rows: 12, cols: 24, zones: Z_KB_12X24, light_ctrl_reg: 0x5F, pkt_size: 65 },
    // Mice
    CorsairV2DeviceSpec { pid: 0x1B4B, name: "Corsair Dark Core RGB SE (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 12, zones: Z_DARK_CORE, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B7E, name: "Corsair Dark Core RGB Pro SE (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 12, zones: Z_DARK_CORE, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B5E, name: "Corsair Harpoon Wireless (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Software, rows: 1, cols: 2, zones: Z_HARPOON_WL, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B4C, name: "Corsair Ironclaw Wireless (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Software, rows: 1, cols: 6, zones: Z_IRONCLAW_WL, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x2B32, name: "Corsair Ironclaw Wireless SE (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Software, rows: 1, cols: 6, zones: Z_IRONCLAW_WL, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B93, name: "Corsair Katar Pro", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 2, zones: Z_KATAR_PRO, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BBA, name: "Corsair Katar Pro V2", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 2, zones: Z_KATAR_PRO, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BAC, name: "Corsair Katar Pro XT", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 2, zones: Z_KATAR_PRO, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B70, name: "Corsair M55 RGB PRO", device_type: DeviceType::Mouse, flavor: V2Flavor::Software, rows: 1, cols: 2, zones: Z_M55, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1B9E, name: "Corsair M65 RGB Ultra Wired", device_type: DeviceType::Mouse, flavor: V2Flavor::Software, rows: 1, cols: 3, zones: Z_M65_ULTRA_WIRED, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BB5, name: "Corsair M65 RGB Ultra Wireless (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 2, zones: Z_M65_ULTRA_WL, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BF0, name: "Corsair M75 Gaming Mouse", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 2, zones: Z_M75_WIRED, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BF1, name: "Corsair M75 Wireless (Wired)", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 2, zones: Z_M75_WL, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BE3, name: "Corsair Scimitar Elite RGB", device_type: DeviceType::Mouse, flavor: V2Flavor::Hardware, rows: 1, cols: 5, zones: Z_SCIMITAR_V2, light_ctrl_reg: 0x5F, pkt_size: 65 },
    // Mousemats
    CorsairV2DeviceSpec { pid: 0x1B9B, name: "Corsair MM700", device_type: DeviceType::Mousemat, flavor: V2Flavor::Software, rows: 1, cols: 3, zones: Z_MM700, light_ctrl_reg: 0x5F, pkt_size: 65 },
    CorsairV2DeviceSpec { pid: 0x1BC9, name: "Corsair MM700 3XL", device_type: DeviceType::Mousemat, flavor: V2Flavor::Software, rows: 1, cols: 3, zones: Z_MM700, light_ctrl_reg: 0x5F, pkt_size: 65 },
];

pub const CORSAIR_V2_SLIPSTREAM_RECEIVER_PIDS: &[(u16, &str, V2Flavor)] = &[
    (0x2B00, "Corsair Ironclaw Wireless SE", V2Flavor::Software),
    (0x1BDC, "Corsair M75 Wireless", V2Flavor::Hardware),
    (0x1BA6, "Corsair Slipstream Wireless Receiver HW", V2Flavor::Hardware),
    (0x1B65, "Corsair Slipstream Wireless Receiver SW", V2Flavor::Software),
    (0x1B66, "Corsair Slipstream Wireless Receiver HW", V2Flavor::Software),
];

pub const CORSAIR_V2_ALL_DETECTOR_PIDS: &[(u16, &str)] = &[
    (0x1BA4, "Corsair K55 RGB PRO"),
    (0x1B6E, "Corsair K57 RGB (Wired)"),
    (0x1BA0, "Corsair K60 RGB PRO"),
    (0x1B8D, "Corsair K60 RGB PRO SE"),
    (0x1BAD, "Corsair K60 RGB PRO Low Profile"),
    (0x1BC7, "Corsair K60 RGB PRO TKL Black"),
    (0x1BED, "Corsair K60 RGB PRO TKL White"),
    (0x1BAF, "Corsair K65 Mini"),
    (0x1BFD, "Corsair K70 Core RGB"),
    (0x2B01, "Corsair K70 Core RGB TKL"),
    (0x1BB6, "Corsair K70 PRO MINI WIRELESS Black"),
    (0x1BD3, "Corsair K70 PRO MINI WIRELESS White"),
    (0x1BC4, "Corsair K70 RGB PRO"),
    (0x1BB3, "Corsair K70 RGB PRO V2"),
    (0x1BD4, "Corsair K70 PRO OPX White"),
    (0x1B73, "Corsair K70 RGB TKL"),
    (0x1BB9, "Corsair K70 RGB TKL Champion Series"),
    (0x1B89, "Corsair K95 RGB PLATINUM XT"),
    (0x1B7C, "Corsair K100 RGB Optical"),
    (0x1BC5, "Corsair K100 RGB Optical"),
    (0x1B7D, "Corsair K100 MX Red"),
    (0x1B4B, "Corsair Dark Core RGB SE (Wired)"),
    (0x1B7E, "Corsair Dark Core RGB Pro SE (Wired)"),
    (0x1B5E, "Corsair Harpoon Wireless (Wired)"),
    (0x1B4C, "Corsair Ironclaw Wireless (Wired)"),
    (0x2B32, "Corsair Ironclaw Wireless SE (Wired)"),
    (0x2B00, "Corsair Ironclaw Wireless SE"),
    (0x1B93, "Corsair Katar Pro"),
    (0x1BBA, "Corsair Katar Pro V2"),
    (0x1BAC, "Corsair Katar Pro XT"),
    (0x1B70, "Corsair M55 RGB PRO"),
    (0x1B9E, "Corsair M65 RGB Ultra Wired"),
    (0x1BB5, "Corsair M65 RGB Ultra Wireless (Wired)"),
    (0x1BF0, "Corsair M75 Gaming Mouse"),
    (0x1BDC, "Corsair M75 Wireless"),
    (0x1BF1, "Corsair M75 Wireless (Wired)"),
    (0x1BE3, "Corsair Scimitar Elite RGB"),
    (0x1BA6, "Corsair Slipstream Wireless Receiver HW"),
    (0x1B65, "Corsair Slipstream Wireless Receiver SW"),
    (0x1B66, "Corsair Slipstream Wireless Receiver HW"),
    (0x1B9B, "Corsair MM700"),
    (0x1BC9, "Corsair MM700 3XL"),
];

pub struct CorsairPeripheralV2Controller {
    dev: Box<dyn HidTransport>,
    spec: &'static CorsairV2DeviceSpec,
    write_cmd: u8,
    skip_reads: bool,
    light_ctrl: u8,
    state: ControllerState,
}

impl CorsairPeripheralV2Controller {
    pub fn open_with_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let mut write_cmd = WRITE_WIRED_ID;
        let mut skip_reads = false;
        let mut light_ctrl = LIGHT_CTRL2;
        let mut device_pid = pid;
        let mut override_name: Option<&'static str> = None;

        if let Some(&(_, rname, _)) = CORSAIR_V2_SLIPSTREAM_RECEIVER_PIDS
            .iter()
            .find(|&&(rpid, _, _)| rpid == pid)
        {
            write_cmd = WRITE_WIRELESS_ID;
            override_name = Some(rname);
            device_pid = Self::query_address_retry(&*dev, write_cmd, 65, 0x12).unwrap_or(pid);
        } else if pid == 0x1B6E {
            write_cmd = WRITE_K57_WIRED_ID;
            light_ctrl = LIGHT_CTRL1;
            skip_reads = true;
        }

        let spec = CORSAIR_V2_DEVICES
            .iter()
            .find(|s| s.pid == device_pid)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Unsupported Corsair V2 device PID 0x{:04X} (transport pid 0x{:04X})",
                    device_pid,
                    pid
                )
            })?;

        let mut ctrl = Self {
            dev,
            spec,
            write_cmd,
            skip_reads,
            light_ctrl,
            state: ControllerState {
                name: override_name.unwrap_or(spec.name).into(),
                vendor: "Corsair".into(),
                description: if spec.flavor == V2Flavor::Hardware {
                    "Corsair Peripheral V2 HW Device".into()
                } else {
                    "Corsair Peripheral V2 SW Device".into()
                },
                version: String::new(),
                serial: String::new(),
                location,
                device_type: spec.device_type,
                flags: ControllerFlags::LOCAL,
                modes: vec![Mode {
                    name: "Direct".into(),
                    value: MODE_DIRECT,
                    flags: ModeFlags::HAS_PER_LED_COLOR,
                    color_mode: ModeColorMode::PerLed,
                    ..Default::default()
                }],
                active_mode: 0,
                zones: Vec::new(),
                leds: Vec::new(),
                colors: Vec::new(),
            },
        };

        if ctrl.state.description.contains("HW") {
            ctrl.state.modes.push(Mode {
                name: "Static".into(),
                value: MODE_STATIC,
                flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR | ModeFlags::HAS_BRIGHTNESS,
                colors_min: 1,
                colors_max: 1,
                colors: vec![RgbColor::BLACK; 1],
                brightness_min: 0,
                brightness_max: 0xFF,
                brightness: 0xFF,
                color_mode: ModeColorMode::ModeSpecific,
                ..Default::default()
            });
        }

        if ctrl.light_ctrl == LIGHT_CTRL2
            && !matches!(
                device_pid,
                0x1B7C | 0x1BC5 | 0x1B7D | 0x1BB6 | 0x1BD3 | 0x1BB3 | 0x1BAF | 0x1BD4
            )
        {
            let res = ctrl.start_transaction(0);
            if res > 0 {
                ctrl.light_ctrl = LIGHT_CTRL1;
                let _ = ctrl.start_transaction(0);
            }
            ctrl.stop_transaction(0);
        }

        ctrl.set_render_mode(MODE_SW)?;
        ctrl.lighting_control(spec.light_ctrl_reg)?;
        ctrl.setup_zones();
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn query_address_retry(
        dev: &dyn HidTransport,
        write_cmd: u8,
        pkt_size: usize,
        address: u8,
    ) -> Option<u16> {
        const RETRIES: usize = 8;
        for attempt in 0..RETRIES {
            if let Some(val) = Self::query_address(dev, write_cmd, pkt_size, address) {
                return Some(val);
            }
            if attempt + 1 < RETRIES {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        None
    }

    fn query_address(
        dev: &dyn HidTransport,
        write_cmd: u8,
        pkt_size: usize,
        address: u8,
    ) -> Option<u16> {
        let mut buf = vec![0u8; pkt_size.max(65)];
        buf[1] = write_cmd;
        buf[2] = CMD_GET;
        buf[3] = address;
        dev.write(&buf).ok()?;
        let mut read = vec![0u8; pkt_size.max(65)];
        let n = dev.read_timeout(&mut read, 50).ok()?;
        if n >= 7 && read[2] == 0 {
            let val = ((read[4] as u16) << 8) | (read[3] as u16);
            if val != 0 {
                return Some(val);
            }
        }
        None
    }

    fn set_render_mode(&self, mode: u8) -> Result<()> {
        let mut buf = vec![0u8; self.spec.pkt_size];
        buf[1] = self.write_cmd;
        buf[2] = CMD_SET;
        buf[3] = VALUE_MODE;
        buf[5] = mode;
        self.dev.write(&buf)?;
        if !self.skip_reads {
            let mut r = vec![0u8; self.spec.pkt_size];
            let _ = self.dev.read_timeout(&mut r, 50);
        }
        Ok(())
    }

    fn lighting_control(&self, opt1: u8) -> Result<()> {
        let mut buf = vec![0u8; self.spec.pkt_size];
        buf[1] = self.write_cmd;
        buf[2] = CMD_GET;
        buf[3] = opt1;
        self.dev.write(&buf)?;
        if !self.skip_reads {
            let mut r = vec![0u8; self.spec.pkt_size];
            let _ = self.dev.read_timeout(&mut r, 50);
        }
        Ok(())
    }

    fn start_transaction(&self, opt1: u8) -> u8 {
        let mut buf = vec![0u8; self.spec.pkt_size];
        buf[1] = self.write_cmd;
        buf[2] = CMD_START_TX;
        buf[3] = opt1;
        buf[4] = self.light_ctrl;
        let _ = self.dev.write(&buf);
        if !self.skip_reads {
            let mut r = vec![0u8; self.spec.pkt_size];
            if self.dev.read_timeout(&mut r, 50).unwrap_or(0) > 2 {
                return r[2];
            }
        }
        0
    }

    fn stop_transaction(&self, opt1: u8) {
        let mut buf = vec![0u8; self.spec.pkt_size];
        buf[1] = self.write_cmd;
        buf[2] = CMD_STOP_TX;
        buf[3] = 0x01;
        buf[4] = opt1;
        let _ = self.dev.write(&buf);
        if !self.skip_reads {
            let mut r = vec![0u8; self.spec.pkt_size];
            let _ = self.dev.read_timeout(&mut r, 50);
        }
    }

    fn send_leds_payload(&self, data: &[u8]) -> Result<()> {
        let _ = self.start_transaction(1);
        let offset1 = 8usize;
        let offset2 = 4usize;
        let mut remaining = data.len();
        let mut buf = vec![0u8; self.spec.pkt_size];
        buf[1] = self.write_cmd;
        buf[2] = CMD_BLK_W1;
        buf[3] = 1;
        buf[4] = (data.len() & 0xFF) as u8;
        buf[5] = ((data.len() >> 8) & 0xFF) as u8;

        let first_cap = self.spec.pkt_size.saturating_sub(offset1);
        let first_copy = remaining.min(first_cap);
        buf[offset1..offset1 + first_copy].copy_from_slice(&data[..first_copy]);
        self.dev.write(&buf)?;

        if !self.skip_reads {
            let mut resp = vec![0u8; self.spec.pkt_size];
            let _ = self.dev.read_timeout(&mut resp, 3);
        }

        remaining -= first_copy;
        let cont_cap = self.spec.pkt_size.saturating_sub(offset2);
        while remaining > 0 {
            let index = data.len() - remaining;
            let copy_bytes = remaining.min(cont_cap);
            buf.fill(0);
            buf[1] = self.write_cmd;
            buf[2] = CMD_BLK_WN;
            buf[3] = 1;
            buf[offset2..offset2 + copy_bytes].copy_from_slice(&data[index..index + copy_bytes]);
            self.dev.write(&buf)?;
            remaining -= copy_bytes;
        }

        self.stop_transaction(0);
        Ok(())
    }

    fn setup_zones(&mut self) {
        let mut zones = Vec::new();
        let mut leds = Vec::new();
        for z in self.spec.zones {
            let count = (z.rows as u32) * (z.cols as u32);
            let matrix_map = if z.zone_type == ZoneType::Matrix {
                Some(MatrixMap {
                    height: z.rows as u32,
                    width: z.cols as u32,
                    map: (0..count).collect(),
                })
            } else {
                None
            };
            let start_idx = leds.len();
            for led_idx in 0..count {
                leds.push(Led {
                    name: format!("{} {}", z.name, led_idx),
                    value: leds.len() as u32,
                });
            }
            zones.push(Zone {
                name: z.name.into(),
                zone_type: z.zone_type,
                start_idx,
                leds_count: count,
                leds_min: count,
                leds_max: count,
                matrix_map,
                segments: Vec::new(),
                flags: 0,
            });
        }
        self.state.zones = zones;
        self.state.leds = leds;
        self.state.setup_colors();
    }
}

impl Drop for CorsairPeripheralV2Controller {
    fn drop(&mut self) {
        let _ = self.set_render_mode(MODE_HW);
    }
}

impl RgbController for CorsairPeripheralV2Controller {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        let count = self.state.colors.len();
        if self.spec.flavor == V2Flavor::Hardware && self.light_ctrl == LIGHT_CTRL2 {
            // Triplets with 2-byte header (0x0012 LE)
            let mut payload = vec![0u8; count * 3 + 2];
            payload[0] = (MODE_DIRECT & 0xFF) as u8;
            payload[1] = ((MODE_DIRECT >> 8) & 0xFF) as u8;
            for (i, c) in self.state.colors.iter().enumerate() {
                payload[2 + i * 3] = c.r();
                payload[2 + i * 3 + 1] = c.g();
                payload[2 + i * 3 + 2] = c.b();
            }
            self.send_leds_payload(&payload)
        } else {
            // Colour blocks: R..., G..., B...
            let mut payload = vec![0u8; count * 3];
            for (i, c) in self.state.colors.iter().enumerate() {
                payload[i] = c.r();
                payload[count + i] = c.g();
                payload[count * 2 + i] = c.b();
            }
            self.send_leds_payload(&payload)
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        self.device_update_leds()
    }
}

pub fn detect_corsair_peripheral_v2(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        if !CORSAIR_V2_ALL_DETECTOR_PIDS
            .iter()
            .any(|&(pid, _)| pid == info.product_id)
        {
            continue;
        }
        if info.interface_number != -1 && info.interface_number != 1 {
            continue;
        }
        if info.usage_page != 0 && info.usage_page != 0xFF42 {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairPeripheralV2Controller::open_with_pid(
                Box::new(dev),
                info.product_id,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init Corsair V2 PID 0x{:04X}: {e}", info.product_id),
            },
            Err(e) => warn!("Failed to open Corsair V2 PID 0x{:04X}: {e}", info.product_id),
        }
    }
    found
}
