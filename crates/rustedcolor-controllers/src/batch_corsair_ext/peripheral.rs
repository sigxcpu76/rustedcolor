use anyhow::Result;
use hidapi::HidApi;
use rustedcolor_core::{
    ControllerFlags, ControllerState, DeviceType, HidDeviceInfo, HidTransport, Led, MatrixMap,
    Mode, ModeColorMode, ModeDirection, ModeFlags, NativeHidDevice, RgbColor, RgbController, Zone,
    ZoneType,
};
use tracing::{info, warn};

pub const CORSAIR_VID: u16 = 0x1B1C;
const PKT_LEN: usize = 65;

const CMD_WRITE: u8 = 0x07;
const CMD_READ: u8 = 0x0E;
const CMD_STREAM: u8 = 0x7F;

const PROP_FIRMWARE_INFO: u8 = 0x01;
const PROP_SPECIAL_FUNCTION: u8 = 0x04;
const PROP_LIGHTING_CONTROL: u8 = 0x05;
const PROP_SUBMIT_MOUSE_COLOR: u8 = 0x22;
const PROP_SUBMIT_KBZONES_COLOR_24: u8 = 0x25;
const PROP_SUBMIT_KEYBOARD_COLOR_24: u8 = 0x28;

const LIGHTING_CTRL_SOFTWARE: u8 = 0x02;

const K55_PRO_XT_FILLER: [u8; 113] = [
    0x70, 0x6E, 0x4E, 0x4D, 0x4C, 0x65, 0x6F, 0x2C, 0x4B, 0x4A, 0x49, 0x48, 0x47, 0x46, 0x45, 0x05,
    0x19, 0x06, 0x1B, 0x1D, 0x64, 0x6A, 0x34, 0x6B, 0x6C, 0x69, 0x38, 0x37, 0x36, 0x10, 0x11, 0x16,
    0x04, 0x39, 0x2F, 0x13, 0x12, 0x0C, 0x18, 0x33, 0x0F, 0x0E, 0x0D, 0x0B, 0x0A, 0x09, 0x07, 0x27,
    0x7A, 0x26, 0x25, 0x24, 0x23, 0x22, 0x21, 0x20, 0x1C, 0x17, 0x15, 0x08, 0x1A, 0x14, 0x2B, 0x2D,
    0x3F, 0x3E, 0x3D, 0x3C, 0x3B, 0x3A, 0x29, 0x1F, 0x1E, 0x35, 0x44, 0x43, 0x42, 0x41, 0x40, 0x62,
    0x00, 0x5B, 0x5A, 0x59, 0x5E, 0x5D, 0x5C, 0x88, 0x87, 0x86, 0x85, 0x84, 0x83, 0x63, 0x53, 0x4F,
    0x61, 0x60, 0x5F, 0x58, 0x57, 0x56, 0x55, 0x54, 0x2A, 0x2E, 0x28, 0x32, 0x30, 0x51, 0x50, 0x52,
    0x6D,
];

const MODE_DIRECT_VALUE: i32 = 0xFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorsairKeyboardLayout {
    Normal,
    K95Plat,
    K95,
    K55,
    K70Mk2,
    K68,
    K70LuxRgb,
}

#[derive(Clone, Copy)]
pub struct CorsairPeripheralSpec {
    pub pid: u16,
    pub name: &'static str,
    pub device_type: DeviceType,
    pub interface_number: i32,
    pub usage_page: u16,
    pub supports_hw_modes: bool,
    pub is_k55_pro_xt: bool,
}

pub const CORSAIR_PERIPHERAL_SPECS: &[CorsairPeripheralSpec] = &[
    // Keyboards (21)
    CorsairPeripheralSpec { pid: 0x1B3D, name: "Corsair K55 RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B17, name: "Corsair K65 RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B37, name: "Corsair K65 LUX RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B39, name: "Corsair K65 RGB RAPIDFIRE", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B4F, name: "Corsair K68 RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B3F, name: "Corsair K68 RED", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1BA5, name: "Corsair K68 RED SHADOW", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B13, name: "Corsair K70 RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B36, name: "Corsair K70 LUX", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B33, name: "Corsair K70 LUX RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B38, name: "Corsair K70 RGB RAPIDFIRE", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B49, name: "Corsair K70 RGB MK.2", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: true, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B6B, name: "Corsair K70 RGB MK.2 SE", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B55, name: "Corsair K70 RGB MK.2 Low Profile", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: true, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1BC6, name: "Corsair K70 RGB PRO Optomechanical", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B11, name: "Corsair K95 RGB", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B2D, name: "Corsair K95 RGB PLATINUM", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B82, name: "Corsair K95 RGB PLATINUM SE", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B20, name: "Corsair Strafe", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B44, name: "Corsair Strafe Red", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B48, name: "Corsair Strafe MK.2", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    // Mice (14)
    CorsairPeripheralSpec { pid: 0x1B34, name: "Corsair Glaive RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B74, name: "Corsair Glaive RGB PRO", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B3C, name: "Corsair Harpoon RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B75, name: "Corsair Harpoon RGB PRO", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B5D, name: "Corsair Ironclaw RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B12, name: "Corsair M65", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B2E, name: "Corsair M65 PRO", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B5A, name: "Corsair M65 RGB Elite", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B5C, name: "Corsair Nightsword", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B1E, name: "Corsair Scimitar RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B3E, name: "Corsair Scimitar PRO RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B8B, name: "Corsair Scimitar Elite RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B2F, name: "Corsair Sabre RGB", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    CorsairPeripheralSpec { pid: 0x1B32, name: "Corsair Sabre RGB Optical", device_type: DeviceType::Mouse, interface_number: 1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    // Mousemat (1)
    CorsairPeripheralSpec { pid: 0x1B3B, name: "Corsair MM800 RGB Polaris", device_type: DeviceType::Mousemat, interface_number: -1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    // Headset Stand (1)
    CorsairPeripheralSpec { pid: 0x0A34, name: "Corsair ST100 RGB", device_type: DeviceType::HeadsetStand, interface_number: -1, usage_page: 0xFFC2, supports_hw_modes: false, is_k55_pro_xt: false },
    // K55 RGB PRO XT (1)
    CorsairPeripheralSpec { pid: 0x1BA1, name: "Corsair K55 RGB PRO XT", device_type: DeviceType::Keyboard, interface_number: 1, usage_page: 0xFF42, supports_hw_modes: true, is_k55_pro_xt: true },
];

const KEYS_NORMAL: &[usize] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26,
    0x27, 0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
    0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78,
    79, 80, 81, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 96, 97,
    98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112, 113, 115,
    116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135,
    136, 137, 139, 140, 141, 0x10, 114,
];

const KEYS_K70_MK2: &[usize] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26,
    0x27, 0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
    0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78,
    79, 80, 81, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 96, 97,
    98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112, 113, 115,
    116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135,
    136, 137, 139, 140, 141, 16, 114, 47, 59, 125,
];

const KEYS_K95_PLAT: &[usize] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26,
    0x27, 0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
    0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78,
    79, 80, 81, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 96, 97,
    98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112, 113, 115,
    116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135,
    136, 137, 139, 140, 141, 0x10, 114, 0x0A, 0x16, 0x22, 0x2E, 0x3A, 0x46, 125,
    144, 145, 146, 158, 160, 147, 148, 149, 150, 151, 152, 153,
    154, 155, 159, 162, 161, 156, 157,
];

const KEYS_K95: &[usize] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26,
    0x27, 0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
    0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78,
    79, 80, 81, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 96, 97,
    98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112, 113, 115,
    116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135,
    136, 137, 139, 140, 141, 0x10, 114, 0x0A, 0x16, 0x22, 0x2E, 0x3A, 0x46, 0x52, 0x5E, 0x6A, 0x76, 0x3B, 0x47, 0x53,
    0x5F, 0x6B, 0x77, 0x83, 0x8F, 0x0B, 0x17, 0x23, 0x2F,
];

const ST100_REMAP: [usize; 9] = [0, 1, 2, 3, 5, 6, 7, 8, 4];

const K55_PRO_XT_KEYS: &[usize] = &[
    127, 128, 129, 130, 131, 132, 37, 49, 39, 53, 102, 101, 26, 96, 104, 54, 27, 16, 0, 25,
    103, 55, 28, 22, 18, 23, 56, 29, 4, 3, 2, 57, 30, 17, 5, 21, 31, 58, 32, 19,
    6, 1, 40, 59, 33, 24, 7, 60, 34, 20, 9, 13, 61, 35, 8, 10, 12, 14, 11, 50,
    62, 41, 15, 47, 51, 107, 63, 42, 43, 48, 52, 118, 64, 38, 44, 46, 106, 97, 65, 36,
    105, 66, 69, 72, 76, 67, 70, 73, 78, 77, 68, 71, 74, 75, 79, 91, 88, 85, 94, 80,
    92, 89, 86, 81, 93, 90, 87, 95, 82, 83, 84,
];

fn layout_for_pid(pid: u16) -> CorsairKeyboardLayout {
    match pid {
        0x1B2D => CorsairKeyboardLayout::K95Plat,
        0x1B11 => CorsairKeyboardLayout::K95,
        0x1B3D => CorsairKeyboardLayout::K55,
        0x1B33 => CorsairKeyboardLayout::K70LuxRgb,
        0x1B38 | 0x1B49 | 0x1B6B | 0x1B55 | 0x1B48 => CorsairKeyboardLayout::K70Mk2,
        0x1B4F => CorsairKeyboardLayout::K68,
        _ => CorsairKeyboardLayout::Normal,
    }
}

pub struct CorsairPeripheralController {
    dev: Box<dyn HidTransport>,
    is_k55_pro_xt: bool,
    layout: CorsairKeyboardLayout,
    physical_layout: u8,
    state: ControllerState,
}

impl CorsairPeripheralController {
    pub fn open_with_pid(dev: Box<dyn HidTransport>, pid: u16, location: String) -> Result<Self> {
        let spec = CORSAIR_PERIPHERAL_SPECS
            .iter()
            .find(|s| s.pid == pid)
            .ok_or_else(|| anyhow::anyhow!("Unsupported Corsair Peripheral PID 0x{:04X}", pid))?;

        if spec.is_k55_pro_xt {
            return Self::open_k55_pro_xt(dev, spec, location);
        }

        let mut ctrl = Self {
            dev,
            is_k55_pro_xt: false,
            layout: layout_for_pid(pid),
            physical_layout: 0,
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Corsair".into(),
                description: "Corsair RGB Peripheral Device".into(),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: spec.device_type,
                flags: ControllerFlags::LOCAL,
                modes: build_peripheral_modes(spec.supports_hw_modes),
                active_mode: 0,
                zones: Vec::new(),
                leds: Vec::new(),
                colors: Vec::new(),
            },
        };

        ctrl.read_firmware_info(pid);
        if matches!(
            ctrl.layout,
            CorsairKeyboardLayout::K55
                | CorsairKeyboardLayout::K95Plat
                | CorsairKeyboardLayout::K70Mk2
                | CorsairKeyboardLayout::K68
        ) {
            ctrl.special_function_control()?;
        }
        ctrl.lighting_control()?;
        if matches!(
            ctrl.layout,
            CorsairKeyboardLayout::K55
                | CorsairKeyboardLayout::K95Plat
                | CorsairKeyboardLayout::K70Mk2
                | CorsairKeyboardLayout::K68
        ) {
            ctrl.setup_k55_k95_lighting_control()?;
        }

        ctrl.setup_zones();
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn open_k55_pro_xt(
        dev: Box<dyn HidTransport>,
        spec: &CorsairPeripheralSpec,
        location: String,
    ) -> Result<Self> {
        let mut ctrl = Self {
            dev,
            is_k55_pro_xt: true,
            layout: CorsairKeyboardLayout::Normal,
            physical_layout: 0,
            state: ControllerState {
                name: spec.name.into(),
                vendor: "Corsair".into(),
                description: "Corsair K55 RGB PRO XT Keyboard Device".into(),
                version: String::new(),
                serial: String::new(),
                location,
                device_type: DeviceType::Keyboard,
                flags: ControllerFlags::LOCAL,
                modes: build_k55_pro_xt_modes(),
                active_mode: 0,
                zones: Vec::new(),
                leds: Vec::new(),
                colors: Vec::new(),
            },
        };

        ctrl.k55_xt_lighting_control()?;
        ctrl.setup_k55_xt_zones();
        info!("Initialized {}", ctrl.state.name);
        Ok(ctrl)
    }

    fn read_firmware_info(&mut self, fallback_pid: u16) {
        let mut usb_buf = [0u8; PKT_LEN];
        let mut offset = 0usize;

        for _ in 0..2 {
            usb_buf.fill(0);
            usb_buf[1] = CMD_READ;
            usb_buf[2] = PROP_FIRMWARE_INFO;
            let _ = self.dev.write(&usb_buf);
            let mut n = self.dev.read_timeout(&mut usb_buf, 200).unwrap_or(0);
            offset = 0;

            if n == 0 {
                usb_buf.fill(0);
                usb_buf[1] = CMD_READ;
                usb_buf[2] = PROP_FIRMWARE_INFO;
                let _ = self.dev.send_feature_report(&usb_buf);
                n = self.dev.get_feature_report(&mut usb_buf).unwrap_or(0);
                offset = 1;
            }
            if n == 0 {
                break;
            }
            let dtype = usb_buf[0x14 + offset];
            if dtype == 0xC0 || dtype == 0xC1 || dtype == 0xC2 {
                break;
            }
        }

        let dtype = usb_buf[0x14 + offset];
        match dtype {
            0xC0 => {
                let fw_pid = ((usb_buf[0x0E] as u16) << 8) | (usb_buf[0x0F] as u16);
                self.layout = layout_for_pid(if fw_pid != 0 { fw_pid } else { fallback_pid });
                self.physical_layout = usb_buf[0x17 + offset];
                self.state.device_type = DeviceType::Keyboard;
                self.state.version = format!("{}.{}", usb_buf[0x09 + offset], usb_buf[0x08 + offset]);
            }
            0xC1 => {
                self.state.device_type = DeviceType::Mouse;
                let _ = self.special_function_control();
                self.state.version = format!("{}.{}", usb_buf[0x09 + offset], usb_buf[0x08 + offset]);
            }
            0xC2 => {
                let fw_pid = ((usb_buf[0x0F] as u16) << 8) | (usb_buf[0x0E] as u16);
                self.state.device_type = if fw_pid == 0x0A34 || fallback_pid == 0x0A34 {
                    DeviceType::HeadsetStand
                } else {
                    DeviceType::Mousemat
                };
                let _ = self.special_function_control();
                self.state.version = format!("{}.{}", usb_buf[0x09 + offset], usb_buf[0x08 + offset]);
            }
            _ => {
                if self.state.device_type == DeviceType::Mouse
                    || self.state.device_type == DeviceType::Mousemat
                    || self.state.device_type == DeviceType::HeadsetStand
                {
                    let _ = self.special_function_control();
                }
            }
        }
    }

    fn special_function_control(&self) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_SPECIAL_FUNCTION;
        usb_buf[3] = LIGHTING_CTRL_SOFTWARE;
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn lighting_control(&self) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_LIGHTING_CONTROL;
        usb_buf[3] = LIGHTING_CTRL_SOFTWARE;
        usb_buf[5] = match self.state.device_type {
            DeviceType::Mouse => 0x01,
            DeviceType::Mousemat => 0x04,
            _ => 0x03,
        };
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn setup_k55_k95_lighting_control(&self) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_LIGHTING_CONTROL;
        usb_buf[3] = 0x08;
        usb_buf[5] = 0x01;
        self.dev.write(&usb_buf)?;

        let skipped: &[u8] = if self.physical_layout == 1 {
            if matches!(
                self.layout,
                CorsairKeyboardLayout::K70Mk2 | CorsairKeyboardLayout::K70LuxRgb
            ) {
                &[0x3f, 0x41, 0x42, 0x50, 0x53, 0x55, 0x6f, 0x78, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x7e, 0x7f, 0x80, 0x81]
            } else {
                &[0x3f, 0x41, 0x42, 0x50, 0x53, 0x55, 0x6f, 0x78, 0x7e, 0x7f, 0x80, 0x81]
            }
        } else {
            &[0x31, 0x3f, 0x41, 0x42, 0x51, 0x53, 0x55, 0x6f, 0x7e, 0x7f, 0x80, 0x81]
        };

        let mut identifier = 0u8;
        for _ in 0..4 {
            usb_buf.fill(0);
            usb_buf[1] = CMD_WRITE;
            usb_buf[2] = 0x40;
            usb_buf[3] = 0x1E;
            for j in 0..30 {
                for &s in skipped {
                    if identifier == s {
                        identifier = identifier.wrapping_add(1);
                    }
                }
                usb_buf[5 + 2 * j] = identifier;
                identifier = identifier.wrapping_add(1);
                usb_buf[5 + 2 * j + 1] = 0xC0;
            }
            self.dev.write(&usb_buf)?;
        }
        Ok(())
    }

    fn k55_xt_lighting_control(&self) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = 0x08;
        usb_buf[2] = 0x01;
        usb_buf[3] = 0x03;
        usb_buf[5] = 0x02;
        self.dev.write(&usb_buf)?;

        usb_buf.fill(0);
        usb_buf[1] = 0x08;
        usb_buf[2] = 0x02;
        usb_buf[3] = 0x5F;
        self.dev.write(&usb_buf)?;

        usb_buf.fill(0);
        usb_buf[1] = 0x08;
        usb_buf[2] = 0x0D;
        usb_buf[4] = 0x01;
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn setup_zones(&mut self) {
        let mut zones = Vec::new();
        let mut leds = Vec::new();
        match self.state.device_type {
            DeviceType::Keyboard => match self.layout {
                CorsairKeyboardLayout::K55 => {
                    for zname in ["Left", "Middle", "Right"] {
                        zones.push(Zone {
                            name: zname.into(),
                            zone_type: ZoneType::Single,
                            start_idx: leds.len(),
                            leds_count: 1,
                            leds_min: 1,
                            leds_max: 1,
                            matrix_map: None,
                            segments: Vec::new(),
                            flags: 0,
                        });
                        leds.push(Led {
                            name: zname.to_uppercase(),
                            value: leds.len() as u32,
                        });
                    }
                }
                CorsairKeyboardLayout::K95Plat => {
                    zones.push(Zone {
                        name: "Keyboard".into(),
                        zone_type: ZoneType::Matrix,
                        start_idx: 0,
                        leds_count: 120,
                        leds_min: 120,
                        leds_max: 120,
                        matrix_map: Some(MatrixMap {
                            height: 7,
                            width: 24,
                            map: (0..168).map(|i| if i < 120 { i } else { u32::MAX }).collect(),
                        }),
                        segments: Vec::new(),
                        flags: 0,
                    });
                    zones.push(Zone {
                        name: "Light Bar".into(),
                        zone_type: ZoneType::Linear,
                        start_idx: 120,
                        leds_count: 19,
                        leds_min: 19,
                        leds_max: 19,
                        matrix_map: None,
                        segments: Vec::new(),
                        flags: 0,
                    });
                    for i in 0..139 {
                        leds.push(Led {
                            name: if i < 120 {
                                format!("Key {}", i + 1)
                            } else {
                                format!("Light Bar {}", i - 119)
                            },
                            value: i as u32,
                        });
                    }
                }
                CorsairKeyboardLayout::K95 => {
                    zones.push(Zone {
                        name: "Keyboard".into(),
                        zone_type: ZoneType::Matrix,
                        start_idx: 0,
                        leds_count: 135,
                        leds_min: 135,
                        leds_max: 135,
                        matrix_map: Some(MatrixMap {
                            height: 7,
                            width: 26,
                            map: (0..182).map(|i| if i < 135 { i } else { u32::MAX }).collect(),
                        }),
                        segments: Vec::new(),
                        flags: 0,
                    });
                    for i in 0..135 {
                        leds.push(Led {
                            name: format!("Key {}", i + 1),
                            value: i as u32,
                        });
                    }
                }
                CorsairKeyboardLayout::K70LuxRgb | CorsairKeyboardLayout::K70Mk2 => {
                    zones.push(Zone {
                        name: "Keyboard".into(),
                        zone_type: ZoneType::Matrix,
                        start_idx: 0,
                        leds_count: 116,
                        leds_min: 116,
                        leds_max: 116,
                        matrix_map: Some(MatrixMap {
                            height: 7,
                            width: 23,
                            map: (0..161).map(|i| if i < 116 { i } else { u32::MAX }).collect(),
                        }),
                        segments: Vec::new(),
                        flags: 0,
                    });
                    for i in 0..116 {
                        leds.push(Led {
                            name: format!("Key {}", i + 1),
                            value: i as u32,
                        });
                    }
                }
                CorsairKeyboardLayout::Normal | CorsairKeyboardLayout::K68 => {
                    zones.push(Zone {
                        name: "Keyboard".into(),
                        zone_type: ZoneType::Matrix,
                        start_idx: 0,
                        leds_count: 113,
                        leds_min: 113,
                        leds_max: 113,
                        matrix_map: Some(MatrixMap {
                            height: 6,
                            width: 23,
                            map: (0..138).map(|i| if i < 113 { i } else { u32::MAX }).collect(),
                        }),
                        segments: Vec::new(),
                        flags: 0,
                    });
                    for i in 0..113 {
                        leds.push(Led {
                            name: format!("Key {}", i + 1),
                            value: i as u32,
                        });
                    }
                }
            },
            DeviceType::Mouse => {
                zones.push(Zone {
                    name: "Mouse Zone".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 0,
                    leds_count: 15,
                    leds_min: 15,
                    leds_max: 15,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
                for i in 0..15 {
                    leds.push(Led {
                        name: format!("Mouse LED {}", i + 1),
                        value: i,
                    });
                }
            }
            DeviceType::Mousemat => {
                zones.push(Zone {
                    name: "Mousemat Zone".into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: 15,
                    leds_min: 15,
                    leds_max: 15,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
                for i in 0..15 {
                    leds.push(Led {
                        name: format!("Mousemat LED {}", i + 1),
                        value: i,
                    });
                }
            }
            DeviceType::HeadsetStand => {
                zones.push(Zone {
                    name: "Base LED Strip".into(),
                    zone_type: ZoneType::Linear,
                    start_idx: 0,
                    leds_count: 8,
                    leds_min: 8,
                    leds_max: 8,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
                zones.push(Zone {
                    name: "Logo".into(),
                    zone_type: ZoneType::Single,
                    start_idx: 8,
                    leds_count: 1,
                    leds_min: 1,
                    leds_max: 1,
                    matrix_map: None,
                    segments: Vec::new(),
                    flags: 0,
                });
                for i in 0..9 {
                    leds.push(Led {
                        name: format!("Mousemat LED {}", i + 1),
                        value: i,
                    });
                }
            }
            _ => {}
        }

        self.state.zones = zones;
        self.state.leds = leds;
        self.state.setup_colors();
    }

    fn setup_k55_xt_zones(&mut self) {
        let count = K55_PRO_XT_KEYS.len() as u32;
        self.state.zones = vec![Zone {
            name: "Keyboard".into(),
            zone_type: ZoneType::Matrix,
            start_idx: 0,
            leds_count: count,
            leds_min: count,
            leds_max: count,
            matrix_map: Some(MatrixMap {
                height: 6,
                width: 24,
                map: (0..144).map(|i| if i < count { i } else { u32::MAX }).collect(),
            }),
            segments: Vec::new(),
            flags: 0,
        }];
        self.state.leds = (0..count)
            .map(|i| Led {
                name: format!("Key {}", i + 1),
                value: i,
            })
            .collect();
        self.state.setup_colors();
    }

    fn stream_packet(&self, packet_id: u8, data: &[u8]) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = CMD_STREAM;
        usb_buf[2] = packet_id;
        usb_buf[3] = data.len() as u8;
        usb_buf[5..5 + data.len().min(60)].copy_from_slice(&data[..data.len().min(60)]);
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn submit_keyboard_full_colors(&self, channel: u8, count: u8, finish_val: u8) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_SUBMIT_KEYBOARD_COLOR_24;
        usb_buf[3] = channel;
        usb_buf[4] = count;
        usb_buf[5] = finish_val;
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn send_keyboard_full(&self) -> Result<()> {
        let mut red = [0u8; 168];
        let mut grn = [0u8; 168];
        let mut blu = [0u8; 168];
        let (key_map, data_sz) = match self.layout {
            CorsairKeyboardLayout::K95Plat => (KEYS_K95_PLAT, 48usize),
            CorsairKeyboardLayout::K95 => (KEYS_K95, 48usize),
            CorsairKeyboardLayout::K70Mk2 | CorsairKeyboardLayout::K70LuxRgb => (KEYS_K70_MK2, 24usize),
            _ => (KEYS_NORMAL, 24usize),
        };
        for (idx, &c) in self.state.colors.iter().enumerate() {
            if let Some(&slot) = key_map.get(idx)
                && slot < 168
            {
                red[slot] = c.r();
                grn[slot] = c.g();
                blu[slot] = c.b();
            }
        }
        for (plane, buf, finish) in [(1u8, &red, 1u8), (2u8, &grn, 1u8), (3u8, &blu, 2u8)] {
            self.stream_packet(1, &buf[0..60])?;
            self.stream_packet(2, &buf[60..120])?;
            self.stream_packet(3, &buf[120..120 + data_sz])?;
            self.submit_keyboard_full_colors(plane, 3, finish)?;
        }
        Ok(())
    }

    fn send_k55_zones(&self) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_SUBMIT_KBZONES_COLOR_24;
        for (i, c) in self.state.colors.iter().take(3).enumerate() {
            usb_buf[5 + i * 3] = c.r();
            usb_buf[6 + i * 3] = c.g();
            usb_buf[7 + i * 3] = c.b();
        }
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn send_mouse_colors(&self) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        let count = self.state.colors.len().min(15);
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_SUBMIT_MOUSE_COLOR;
        usb_buf[3] = count as u8;
        for (i, c) in self.state.colors.iter().take(count).enumerate() {
            usb_buf[5 + i * 4] = i as u8;
            usb_buf[6 + i * 4] = c.r();
            usb_buf[7 + i * 4] = c.g();
            usb_buf[8 + i * 4] = c.b();
        }
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn send_mousemat_colors(&self, colors: &[RgbColor]) -> Result<()> {
        let mut usb_buf = [0u8; PKT_LEN];
        let count = colors.len().min(19);
        usb_buf[1] = CMD_WRITE;
        usb_buf[2] = PROP_SUBMIT_MOUSE_COLOR;
        usb_buf[3] = count as u8;
        for (i, c) in colors.iter().take(count).enumerate() {
            usb_buf[5 + i * 3] = c.r();
            usb_buf[6 + i * 3] = c.g();
            usb_buf[7 + i * 3] = c.b();
        }
        self.dev.write(&usb_buf)?;
        Ok(())
    }

    fn send_k55_pro_xt_colors(&self) -> Result<()> {
        let mut bank = [0u8; 3 * 137];
        for (idx, &c) in self.state.colors.iter().enumerate() {
            if let Some(&slot) = K55_PRO_XT_KEYS.get(idx)
                && slot < 137
            {
                bank[slot] = c.r();
                bank[137 + slot] = c.g();
                bank[274 + slot] = c.b();
            }
        }
        let mut offset = 0usize;
        let first_len = PKT_LEN - 12;
        let mut usb_buf = [0u8; PKT_LEN];
        usb_buf[1] = 0x08;
        usb_buf[2] = 0x06;
        usb_buf[4] = 0x9B;
        usb_buf[5] = 0x01;
        usb_buf[12..PKT_LEN].copy_from_slice(&bank[..first_len]);
        offset += first_len;
        self.dev.write(&usb_buf)?;

        let chunk_len = PKT_LEN - 4;
        for _ in 0..6 {
            let mut next_buf = [0u8; PKT_LEN];
            next_buf[1] = 0x08;
            next_buf[2] = 0x07;
            next_buf[4] = 0x9B;
            next_buf[5] = 0x01;
            let copy_len = (bank.len() - offset).min(chunk_len);
            next_buf[4..4 + copy_len].copy_from_slice(&bank[offset..offset + copy_len]);
            offset += copy_len;
            self.dev.write(&next_buf)?;
        }
        Ok(())
    }
}

fn build_peripheral_modes(supports_hw: bool) -> Vec<Mode> {
    let mut modes = vec![Mode {
        name: "Direct".into(),
        value: MODE_DIRECT_VALUE,
        flags: ModeFlags::HAS_PER_LED_COLOR,
        color_mode: ModeColorMode::PerLed,
        ..Default::default()
    }];
    if supports_hw {
        let hw_flags = ModeFlags::HAS_SPEED
            | ModeFlags::HAS_RANDOM_COLOR
            | ModeFlags::HAS_MODE_SPECIFIC_COLOR
            | ModeFlags::HAS_BRIGHTNESS
            | ModeFlags::AUTOMATIC_SAVE;
        modes.push(Mode {
            name: "ColorPulse".into(),
            value: 0x01,
            flags: hw_flags,
            speed_min: 1,
            speed_max: 3,
            speed: 1,
            brightness_min: 0,
            brightness_max: 3,
            brightness: 1,
            color_mode: ModeColorMode::Random,
            colors: vec![RgbColor::BLACK; 2],
            ..Default::default()
        });
        modes.push(Mode {
            name: "RainbowWave".into(),
            value: 0x03,
            flags: ModeFlags::HAS_SPEED
                | ModeFlags::HAS_DIRECTION_LR
                | ModeFlags::HAS_DIRECTION_UD
                | ModeFlags::HAS_BRIGHTNESS
                | ModeFlags::AUTOMATIC_SAVE,
            speed_min: 1,
            speed_max: 3,
            speed: 1,
            direction: ModeDirection::Left,
            brightness_min: 0,
            brightness_max: 3,
            brightness: 1,
            color_mode: ModeColorMode::None,
            ..Default::default()
        });
    }
    modes
}

fn build_k55_pro_xt_modes() -> Vec<Mode> {
    vec![
        Mode {
            name: "Direct".into(),
            value: 0xFFFF,
            flags: ModeFlags::HAS_PER_LED_COLOR,
            color_mode: ModeColorMode::PerLed,
            ..Default::default()
        },
        Mode {
            name: "Static".into(),
            value: 0x207E,
            flags: ModeFlags::HAS_MODE_SPECIFIC_COLOR,
            colors_min: 1,
            colors_max: 1,
            colors: vec![RgbColor::BLACK; 1],
            color_mode: ModeColorMode::ModeSpecific,
            ..Default::default()
        },
        Mode {
            name: "RainbowWave".into(),
            value: 0xB94C,
            flags: ModeFlags::HAS_SPEED | ModeFlags::HAS_DIRECTION_LR | ModeFlags::HAS_DIRECTION_UD,
            speed_min: 3,
            speed_max: 5,
            speed: 4,
            direction: ModeDirection::Right,
            color_mode: ModeColorMode::None,
            ..Default::default()
        },
    ]
}

impl RgbController for CorsairPeripheralController {
    fn state(&self) -> &ControllerState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ControllerState {
        &mut self.state
    }

    fn device_update_leds(&mut self) -> Result<()> {
        if self.is_k55_pro_xt {
            return self.send_k55_pro_xt_colors();
        }
        match self.state.device_type {
            DeviceType::Keyboard => {
                if self.layout == CorsairKeyboardLayout::K55 {
                    self.send_k55_zones()
                } else {
                    self.send_keyboard_full()
                }
            }
            DeviceType::Mouse => self.send_mouse_colors(),
            DeviceType::Mousemat => {
                let cols = self.state.colors.clone();
                self.send_mousemat_colors(&cols)
            }
            DeviceType::HeadsetStand => {
                let mut remap = vec![RgbColor::BLACK; self.state.colors.len()];
                for (i, &dst) in ST100_REMAP.iter().enumerate() {
                    if i < self.state.colors.len() && dst < remap.len() {
                        remap[dst] = self.state.colors[i];
                    }
                }
                self.send_mousemat_colors(&remap)
            }
            _ => Ok(()),
        }
    }

    fn device_update_mode(&mut self) -> Result<()> {
        let Some(mode) = self.state.modes.get(self.state.active_mode).cloned() else {
            return Ok(());
        };
        if self.is_k55_pro_xt {
            if mode.value == 0xFFFF {
                self.k55_xt_lighting_control()?;
            } else {
                self.k55_xt_lighting_control()?;

                let mut usb_buf = [0u8; PKT_LEN];
                usb_buf[1] = 0x08;
                usb_buf[2] = 0x0D;
                usb_buf[3] = 0x01;
                usb_buf[4] = 0x61;
                usb_buf[5] = 0x6D;
                self.dev.write(&usb_buf)?;

                usb_buf.fill(0);
                usb_buf[1] = 0x08;
                usb_buf[2] = 0x09;
                usb_buf[3] = 0x01;
                self.dev.write(&usb_buf)?;

                usb_buf.fill(0);
                usb_buf[1] = 0x08;
                usb_buf[2] = 0x06;
                usb_buf[3] = 0x01;
                usb_buf[4] = 0x78;
                usb_buf[8] = (mode.value & 0xFF) as u8;
                usb_buf[9] = ((mode.value >> 8) & 0xFF) as u8;
                if mode.color_mode != ModeColorMode::None {
                    usb_buf[10] = if mode.color_mode == ModeColorMode::Random {
                        0x01
                    } else {
                        0x00
                    };
                }
                if mode.value == 0x0B {
                    usb_buf[10] = 0x02;
                }
                usb_buf[11] = mode.speed as u8;
                usb_buf[12] = match mode.direction {
                    ModeDirection::Left => if mode.value == 0x09 { 0x00 } else { 0x03 },
                    ModeDirection::Right => if mode.value == 0x09 { 0x01 } else { 0x02 },
                    ModeDirection::Up => 0x00,
                    ModeDirection::Down => 0x01,
                    _ => 0x00,
                };

                let mut fill_dest_idx = 0x0Fusize;
                let mut fill_src_idx = 0usize;
                if usb_buf[10] != 0x01 {
                    let color_cnt = mode.colors.len().min(8);
                    usb_buf[14] = color_cnt as u8;
                    for (i, c) in mode.colors.iter().take(color_cnt).enumerate() {
                        let base = 0x0F + i * 4;
                        usb_buf[base] = 0xFF;
                        usb_buf[base + 1] = c.b();
                        usb_buf[base + 2] = c.g();
                        usb_buf[base + 3] = c.r();
                        usb_buf[4] = usb_buf[4].wrapping_add(4);
                        fill_dest_idx += 4;
                    }
                }
                let first_fill = (PKT_LEN - fill_dest_idx).min(K55_PRO_XT_FILLER.len());
                usb_buf[fill_dest_idx..fill_dest_idx + first_fill]
                    .copy_from_slice(&K55_PRO_XT_FILLER[..first_fill]);
                fill_src_idx += first_fill;
                self.dev.write(&usb_buf)?;

                let cont1_len = (PKT_LEN - 4).min(K55_PRO_XT_FILLER.len() - fill_src_idx);
                usb_buf.fill(0);
                usb_buf[1] = 0x08;
                usb_buf[2] = 0x07;
                usb_buf[3] = 0x01;
                usb_buf[4..4 + cont1_len]
                    .copy_from_slice(&K55_PRO_XT_FILLER[fill_src_idx..fill_src_idx + cont1_len]);
                fill_src_idx += cont1_len;
                self.dev.write(&usb_buf)?;

                let rem_len = K55_PRO_XT_FILLER.len() - fill_src_idx;
                usb_buf.fill(0);
                usb_buf[1] = 0x08;
                usb_buf[2] = 0x07;
                usb_buf[3] = 0x01;
                if rem_len > 0 {
                    usb_buf[4..4 + rem_len].copy_from_slice(&K55_PRO_XT_FILLER[fill_src_idx..]);
                }
                self.dev.write(&usb_buf)?;

                usb_buf.fill(0);
                usb_buf[1] = 0x08;
                usb_buf[2] = 0x05;
                usb_buf[3] = 0x01;
                usb_buf[4] = 0x01;
                self.dev.write(&usb_buf)?;
            }
            return Ok(());
        }

        if mode.value == MODE_DIRECT_VALUE {
            if matches!(
                self.layout,
                CorsairKeyboardLayout::K55
                    | CorsairKeyboardLayout::K95Plat
                    | CorsairKeyboardLayout::K70Mk2
                    | CorsairKeyboardLayout::K68
            ) {
                self.special_function_control()?;
            }
            self.lighting_control()?;
        } else {
            let mut usb_buf = [0u8; PKT_LEN];
            usb_buf[1] = CMD_WRITE;
            usb_buf[2] = PROP_LIGHTING_CONTROL;
            usb_buf[3] = 0x02;
            usb_buf[5] = mode.brightness as u8;
            self.dev.write(&usb_buf)?;

            // Send "lght_00.d"
            usb_buf.fill(0);
            usb_buf[1] = CMD_WRITE;
            usb_buf[2] = 0x17;
            usb_buf[3] = 0x05;
            usb_buf[5..14].copy_from_slice(b"lght_00.d");
            self.dev.write(&usb_buf)?;

            usb_buf.fill(0);
            usb_buf[1] = CMD_STREAM;
            usb_buf[2] = 0x01;
            usb_buf[3] = 0x0D;
            usb_buf[5] = mode.value as u8;
            usb_buf[8] = match mode.direction {
                ModeDirection::Left => 0x01,
                ModeDirection::Right => 0x02,
                ModeDirection::Up => 0x03,
                ModeDirection::Down => 0x04,
                ModeDirection::Horizontal => 0x05,
                ModeDirection::Vertical => 0x06,
                _ => 0x00,
            };
            if mode.value == 0x03 {
                usb_buf[9] = mode.speed as u8;
            } else {
                usb_buf[6] = mode.speed as u8;
            }
            if mode.color_mode == ModeColorMode::Random {
                usb_buf[7] = 0x01;
            } else if mode.color_mode == ModeColorMode::ModeSpecific {
                usb_buf[7] = 0x03;
                if let Some(c0) = mode.colors.first() {
                    usb_buf[10] = c0.r();
                    usb_buf[11] = c0.g();
                    usb_buf[12] = c0.b();
                    usb_buf[13] = 0xFF;
                }
                if let Some(c1) = mode.colors.get(1) {
                    usb_buf[14] = c1.r();
                    usb_buf[15] = c1.g();
                    usb_buf[16] = c1.b();
                    usb_buf[17] = 0xFF;
                }
            }
            self.dev.write(&usb_buf)?;

            // Stop stream and commit (0x17 0x09, then 0x17 0x08)
            usb_buf.fill(0);
            usb_buf[1] = CMD_WRITE;
            usb_buf[2] = 0x17;
            usb_buf[3] = 0x09;
            self.dev.write(&usb_buf)?;

            usb_buf[3] = 0x08;
            self.dev.write(&usb_buf)?;
        }
        Ok(())
    }
}

pub fn detect_corsair_peripheral(
    api: &HidApi,
    devices: &[HidDeviceInfo],
) -> Vec<Box<dyn RgbController>> {
    let mut found: Vec<Box<dyn RgbController>> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for info in devices {
        if info.vendor_id != CORSAIR_VID {
            continue;
        }
        let Some(spec) = CORSAIR_PERIPHERAL_SPECS
            .iter()
            .find(|s| s.pid == info.product_id)
        else {
            continue;
        };
        if spec.interface_number != -1
            && info.interface_number != -1
            && info.interface_number != spec.interface_number
        {
            continue;
        }
        if info.usage_page != 0 && info.usage_page != spec.usage_page {
            continue;
        }
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => match CorsairPeripheralController::open_with_pid(
                Box::new(dev),
                spec.pid,
                format!("HID: {}", info.path_str),
            ) {
                Ok(c) => found.push(Box::new(c)),
                Err(e) => warn!("Failed to init {}: {e}", spec.name),
            },
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}
