pub mod asus_aura_usb;
pub mod batch_corsair_ext;
pub mod batch_hid_hardware;
pub mod batch_hid_keyboards;
pub mod batch_hid_peripherals;
pub mod batch_net_serial_usb;
pub mod batch_platform;
pub mod batch_smbus_dram_mb;
pub mod batch_smbus_gpu;
pub mod batch_vendor_ext;
pub mod corsair_lighting_node;
pub mod crucial_corsair_dram;
pub mod ene_smbus_dram;
pub mod gigabyte_fusion2_usb;
pub mod hyperx;
pub mod logitech_lightsync;
pub mod msi_mystic_light;
pub mod nzxt_hue2;
pub mod qmk_wooting;
pub mod razer;
pub mod steelseries;
pub mod virtual_device;

use rustedcolor_core::ResourceManager;

pub use asus_aura_usb::AsusAuraUsbController;
pub use corsair_lighting_node::CorsairLightingNodeController;
pub use crucial_corsair_dram::CorsairDramController;
pub use ene_smbus_dram::EneSmbusDramController;
pub use gigabyte_fusion2_usb::GigabyteFusion2UsbController;
pub use hyperx::HyperXController;
pub use logitech_lightsync::LogitechLightsyncController;
pub use msi_mystic_light::MsiMysticLightController;
pub use nzxt_hue2::NzxtHue2Controller;
pub use qmk_wooting::WootingController;
pub use razer::RazerController;
pub use steelseries::SteelSeriesController;
pub use virtual_device::VirtualController;

/// Register all ported hardware detectors with the `ResourceManager`.
pub fn register_all_detectors(rm: &ResourceManager) {
    rm.register_hid_detector("Razer", Box::new(razer::detect_razer));
    rm.register_hid_detector(
        "Gigabyte RGB Fusion 2 USB",
        Box::new(gigabyte_fusion2_usb::detect_gigabyte_fusion2_usb),
    );
    rm.register_hid_detector("ASUS Aura USB", Box::new(asus_aura_usb::detect_asus_aura_usb));
    rm.register_hid_detector(
        "Logitech Lightsync",
        Box::new(logitech_lightsync::detect_logitech_lightsync),
    );
    rm.register_hid_detector(
        "Corsair Lighting Node",
        Box::new(corsair_lighting_node::detect_corsair_lighting_node),
    );
    rm.register_hid_detector(
        "MSI Mystic Light",
        Box::new(msi_mystic_light::detect_msi_mystic_light),
    );
    rm.register_hid_detector("SteelSeries", Box::new(steelseries::detect_steelseries));
    rm.register_hid_detector("HyperX", Box::new(hyperx::detect_hyperx));
    rm.register_hid_detector("NZXT Hue 2", Box::new(nzxt_hue2::detect_nzxt_hue2));
    rm.register_hid_detector("Wooting", Box::new(qmk_wooting::detect_wooting));
    rm.register_i2c_detector(
        "ENE SMBus DRAM",
        Box::new(ene_smbus_dram::detect_ene_smbus_dram),
    );
    rm.register_i2c_detector(
        "Corsair SMBus DRAM",
        Box::new(crucial_corsair_dram::detect_corsair_dram),
    );

    batch_corsair_ext::register_detectors(rm);
    batch_vendor_ext::register_detectors(rm);
    batch_smbus_dram_mb::register_detectors(rm);
    batch_smbus_gpu::register_detectors(rm);
    batch_hid_keyboards::register_detectors(rm);
    batch_hid_hardware::register_detectors(rm);
    batch_hid_peripherals::register_detectors(rm);
    batch_net_serial_usb::register_detectors(rm);
    batch_platform::register_detectors(rm);
}
