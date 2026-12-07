pub mod asus_aura_gpu;
pub mod colorful_gpu;
pub mod common;
pub mod evga_gpu;
pub mod galax_gpu;
pub mod gigabyte_gpu;
pub mod manli_gpu;
pub mod msi_gpu;
pub mod palit_gpu;
pub mod pci_ids;
pub mod pci_tables;
pub mod pny_gpu;
pub mod powercolor_gpu;
pub mod sapphire_gpu;
pub mod zotac_gpu;

#[cfg(test)]
mod tests;

use rustedcolor_core::ResourceManager;

pub use asus_aura_gpu::{AsusAuraGpuController, detect_asus_aura_gpu};
pub use colorful_gpu::{
    ColorfulGpuController, ColorfulTuringGpuController, detect_colorful_gpu,
    detect_colorful_turing_gpu,
};
pub use common::{
    PciGpuEntry, bus_port_id, detect_i2c_pci_entries, format_i2c_location, is_amd_gpu_i2c_bus,
};
pub use evga_gpu::{
    EvgaAmpereGpuController, EvgaGp102GpuController, EvgaPascalGpuController,
    EvgaTuringGpuController, detect_evga_ampere_gpu, detect_evga_gp102_gpu,
    detect_evga_pascal_gpu, detect_evga_turing_gpu,
};
pub use galax_gpu::{GalaxGpuV1Controller, GalaxGpuV2Controller, detect_galax_gpu};
pub use gigabyte_gpu::{
    GigabyteRgbFusion2BlackwellGpuController, GigabyteRgbFusion2GpuController,
    GigabyteRgbFusionGpuController, detect_gigabyte_rgb_fusion2_blackwell_gpu,
    detect_gigabyte_rgb_fusion2_gpu, detect_gigabyte_rgb_fusion_gpu,
};
pub use manli_gpu::{ManliGpuController, detect_manli_gpu};
pub use msi_gpu::{MsiGpuV1Controller, MsiGpuV2Controller, detect_msi_gpu};
pub use palit_gpu::{PalitGpuV1Controller, PalitGpuV2Controller, detect_palit_gpu};
pub use pci_tables::{
    ASUS_AURA_GPU_PCI_ENTRIES, COLORFUL_GPU_PCI_ENTRIES, COLORFUL_TURING_GPU_PCI_ENTRIES,
    EVGA_AMPERE_GPU_PCI_ENTRIES, EVGA_GP102_GPU_PCI_ENTRIES, EVGA_PASCAL_GPU_PCI_ENTRIES,
    EVGA_TURING_GPU_PCI_ENTRIES, GALAX_GPU_PCI_ENTRIES,
    GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES, GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES,
    GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES, GigabyteBlackwellLayout, MANLI_GPU_PCI_ENTRIES,
    MSI_GPU_PCI_ENTRIES, PALIT_GPU_PCI_ENTRIES, PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES,
    PNY_LOVELACE_GPU_PCI_ENTRIES, POWERCOLOR_GPU_PCI_ENTRIES, SAPPHIRE_GPU_PCI_ENTRIES,
    SapphireVersion, TwoVersion, ZOTAC_BLACKWELL_GPU_PCI_ENTRIES, ZOTAC_TURING_GPU_PCI_ENTRIES,
    ZOTAC_V2_GPU_PCI_ENTRIES,
};
pub use pny_gpu::{
    PnyArgbEpicXGpuController, PnyLovelaceGpuController, detect_pny_argb_epic_x_gpu,
    detect_pny_lovelace_gpu,
};
pub use powercolor_gpu::{
    PowerColorRedDevilV1Controller, PowerColorRedDevilV2Controller, detect_powercolor_gpu,
};
pub use sapphire_gpu::{
    SapphireNitroGlowV1Controller, SapphireNitroGlowV3Controller, detect_sapphire_gpu,
};
pub use zotac_gpu::{
    ZotacBlackwellGpuController, ZotacTuringGpuController, ZotacV2GpuController,
    detect_zotac_blackwell_gpu, detect_zotac_turing_gpu, detect_zotac_v2_gpu,
};

pub fn register_detectors(rm: &ResourceManager) {
    rm.register_i2c_detector_with_settings(
        "ASUS Aura GPU",
        Box::new(|buses, settings| detect_asus_aura_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Colorful GPU",
        Box::new(|buses, settings| detect_colorful_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Colorful Turing GPU",
        Box::new(|buses, settings| detect_colorful_turing_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "EVGA Ampere GPU",
        Box::new(|buses, settings| detect_evga_ampere_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "EVGA GP102 GPU",
        Box::new(|buses, settings| detect_evga_gp102_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "EVGA Pascal GPU",
        Box::new(|buses, settings| detect_evga_pascal_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "EVGA Turing GPU",
        Box::new(|buses, settings| detect_evga_turing_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Galax GPU",
        Box::new(|buses, settings| detect_galax_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Gigabyte RGB Fusion 2 Blackwell GPU",
        Box::new(|buses, settings| detect_gigabyte_rgb_fusion2_blackwell_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Gigabyte RGB Fusion 2 GPU",
        Box::new(|buses, settings| detect_gigabyte_rgb_fusion2_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Gigabyte RGB Fusion GPU",
        Box::new(|buses, settings| detect_gigabyte_rgb_fusion_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Manli GPU",
        Box::new(|buses, settings| detect_manli_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "MSI GPU",
        Box::new(|buses, settings| detect_msi_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Palit GPU",
        Box::new(|buses, settings| detect_palit_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "PNY ARGB Epic-X GPU",
        Box::new(|buses, settings| detect_pny_argb_epic_x_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "PNY Lovelace GPU",
        Box::new(|buses, settings| detect_pny_lovelace_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "PowerColor Red Devil GPU",
        Box::new(|buses, settings| detect_powercolor_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "Sapphire Nitro Glow GPU",
        Box::new(|buses, settings| detect_sapphire_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "ZOTAC Blackwell GPU",
        Box::new(|buses, settings| detect_zotac_blackwell_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "ZOTAC Turing GPU",
        Box::new(|buses, settings| detect_zotac_turing_gpu(buses, settings)),
    );
    rm.register_i2c_detector_with_settings(
        "ZOTAC V2 GPU",
        Box::new(|buses, settings| detect_zotac_v2_gpu(buses, settings)),
    );
}
