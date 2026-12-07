pub mod color;
pub mod controller;
pub mod i2c_linux;
pub mod profile;
pub mod resource_manager;
pub mod settings;
pub mod transport;
pub mod types;

pub use color::RgbColor;
pub use controller::{ControllerState, RgbController};
pub use i2c_linux::{I2cBusInfo, LinuxI2cBus, enumerate_i2c_buses};
pub use profile::ProfileManager;
pub use resource_manager::{HidDetectorFn, I2cDetectorFn, ResourceManager};
pub use settings::SettingsManager;
pub use transport::{
    HidDeviceInfo, HidTransport, I2cTransport, NativeHidDevice, enumerate_hid_devices,
    read_dmi_board_name, read_dmi_board_vendor,
};
pub use types::{
    ControllerFlags, DeviceType, Led, MatrixMap, Mode, ModeColorMode, ModeDirection, ModeFlags,
    Segment, Zone, ZoneType,
};
