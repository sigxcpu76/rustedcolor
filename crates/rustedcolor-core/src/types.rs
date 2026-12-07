use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::color::RgbColor;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum DeviceType {
    Motherboard = 0,
    Dram = 1,
    Gpu = 2,
    Cooler = 3,
    LedStrip = 4,
    Keyboard = 5,
    Mouse = 6,
    Mousemat = 7,
    Headset = 8,
    HeadsetStand = 9,
    Gamepad = 10,
    Light = 11,
    Speaker = 12,
    Virtual = 13,
    Storage = 14,
    Case = 15,
    Microphone = 16,
    Accessory = 17,
    Keypad = 18,
    Laptop = 19,
    Monitor = 20,
    Unknown = 21,
}

impl DeviceType {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Motherboard,
            1 => Self::Dram,
            2 => Self::Gpu,
            3 => Self::Cooler,
            4 => Self::LedStrip,
            5 => Self::Keyboard,
            6 => Self::Mouse,
            7 => Self::Mousemat,
            8 => Self::Headset,
            9 => Self::HeadsetStand,
            10 => Self::Gamepad,
            11 => Self::Light,
            12 => Self::Speaker,
            13 => Self::Virtual,
            14 => Self::Storage,
            15 => Self::Case,
            16 => Self::Microphone,
            17 => Self::Accessory,
            18 => Self::Keypad,
            19 => Self::Laptop,
            20 => Self::Monitor,
            _ => Self::Unknown,
        }
    }
}

impl fmt::Display for DeviceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Motherboard => "Motherboard",
            Self::Dram => "DRAM",
            Self::Gpu => "GPU",
            Self::Cooler => "Cooler",
            Self::LedStrip => "LED Strip",
            Self::Keyboard => "Keyboard",
            Self::Mouse => "Mouse",
            Self::Mousemat => "Mousemat",
            Self::Headset => "Headset",
            Self::HeadsetStand => "Headset Stand",
            Self::Gamepad => "Gamepad",
            Self::Light => "Light",
            Self::Speaker => "Speaker",
            Self::Virtual => "Virtual",
            Self::Storage => "Storage",
            Self::Case => "Case",
            Self::Microphone => "Microphone",
            Self::Accessory => "Accessory",
            Self::Keypad => "Keypad",
            Self::Laptop => "Laptop",
            Self::Monitor => "Monitor",
            Self::Unknown => "Unknown",
        };
        f.write_str(s)
    }
}

bitflags! {
    #[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
    pub struct ModeFlags: u32 {
        const HAS_SPEED                = 1 << 0;
        const HAS_DIRECTION_LR         = 1 << 1;
        const HAS_DIRECTION_UD         = 1 << 2;
        const HAS_DIRECTION_HV         = 1 << 3;
        const HAS_BRIGHTNESS           = 1 << 4;
        const HAS_PER_LED_COLOR        = 1 << 5;
        const HAS_MODE_SPECIFIC_COLOR  = 1 << 6;
        const HAS_RANDOM_COLOR         = 1 << 7;
        const MANUAL_SAVE              = 1 << 8;
        const AUTOMATIC_SAVE           = 1 << 9;
        const REQUIRES_ENTIRE_DEVICE   = 1 << 10;
        const HAS_DIRECTION_DIAG       = 1 << 11;
    }
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum ModeDirection {
    #[default]
    Left = 0,
    Right = 1,
    Up = 2,
    Down = 3,
    Horizontal = 4,
    Vertical = 5,
    UpLeft = 6,
    UpRight = 7,
    DownLeft = 8,
    DownRight = 9,
}

impl ModeDirection {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Left,
            1 => Self::Right,
            2 => Self::Up,
            3 => Self::Down,
            4 => Self::Horizontal,
            5 => Self::Vertical,
            6 => Self::UpLeft,
            7 => Self::UpRight,
            8 => Self::DownLeft,
            9 => Self::DownRight,
            _ => Self::Left,
        }
    }
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum ModeColorMode {
    #[default]
    None = 0,
    PerLed = 1,
    ModeSpecific = 2,
    Random = 3,
}

impl ModeColorMode {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::None,
            1 => Self::PerLed,
            2 => Self::ModeSpecific,
            3 => Self::Random,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    pub value: i32,
    pub flags: ModeFlags,
    pub speed_min: u32,
    pub speed_max: u32,
    pub brightness_min: u32,
    pub brightness_max: u32,
    pub colors_min: u32,
    pub colors_max: u32,
    pub speed: u32,
    pub brightness: u32,
    pub direction: ModeDirection,
    pub color_mode: ModeColorMode,
    pub colors: Vec<RgbColor>,
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum ZoneType {
    #[default]
    Single = 0,
    Linear = 1,
    Matrix = 2,
    LinearLoop = 3,
    MatrixLoopX = 4,
    MatrixLoopY = 5,
    Segmented = 6,
}

impl ZoneType {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Single,
            1 => Self::Linear,
            2 => Self::Matrix,
            3 => Self::LinearLoop,
            4 => Self::MatrixLoopX,
            5 => Self::MatrixLoopY,
            6 => Self::Segmented,
            _ => Self::Single,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MatrixMap {
    pub height: u32,
    pub width: u32,
    /// Row-major indices into zone LEDs; `u32::MAX` denotes an empty cell.
    pub map: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Segment {
    pub name: String,
    pub zone_type: ZoneType,
    pub start_idx: u32,
    pub leds_count: u32,
    pub flags: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Led {
    pub name: String,
    pub value: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    pub zone_type: ZoneType,
    pub start_idx: usize,
    pub leds_count: u32,
    pub leds_min: u32,
    pub leds_max: u32,
    pub matrix_map: Option<MatrixMap>,
    pub segments: Vec<Segment>,
    pub flags: u32,
}

impl Zone {
    pub fn is_resizable(&self) -> bool {
        self.leds_min != self.leds_max
    }
}

bitflags! {
    #[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
    pub struct ControllerFlags: u32 {
        const LOCAL = 1 << 0;
        const REMOTE = 1 << 1;
        const VIRTUAL = 1 << 2;
        const RESET_BEFORE_ACTIVE = 1 << 3;
    }
}
