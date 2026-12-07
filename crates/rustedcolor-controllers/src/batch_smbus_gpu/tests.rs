use std::path::PathBuf;

use rustedcolor_core::{
    I2cBusInfo, I2cTransport, ModeDirection, ResourceManager, RgbColor, RgbController,
    mock_transport::MockI2cTransport,
};

use super::asus_aura_gpu::probe_entry as probe_asus_aura_entry;
use super::colorful_gpu::{probe_colorful_entry, probe_colorful_turing_entry};
use super::common::{PciGpuEntry, bus_port_id, detect_i2c_pci_entries_with_factory, is_amd_gpu_i2c_bus};
use super::evga_gpu::{
    probe_evga_ampere_entry, probe_evga_gp102_entry, probe_evga_pascal_entry,
    probe_evga_turing_entry,
};
use super::galax_gpu::probe_entry as probe_galax_entry;
use super::gigabyte_gpu::{probe_blackwell_entry, probe_fusion2_entry, probe_fusion_entry};
use super::manli_gpu::probe_entry as probe_manli_entry;
use super::msi_gpu::{
    MsiGpuV1Controller, MsiGpuV2Controller, probe_entry as probe_msi_entry,
};
use super::palit_gpu::probe_entry as probe_palit_entry;
use super::pci_ids::*;
use super::pci_tables::*;
use super::powercolor_gpu::{
    PowerColorRedDevilV1Controller, PowerColorRedDevilV2Controller, probe_powercolor_gpu_entry,
};
use super::sapphire_gpu::probe_sapphire_gpu_entry;
use super::zotac_gpu::{
    ZotacBlackwellGpuController, ZotacTuringGpuController, ZotacV2GpuController,
};
use super::*;

fn bus_for_entry<V: Copy + 'static>(entry: &PciGpuEntry<V>, name: &str) -> I2cBusInfo {
    I2cBusInfo {
        bus_id: 7,
        dev_path: PathBuf::from("/dev/i2c-7"),
        name: name.to_string(),
        pci_vendor: entry.pci_vendor,
        pci_device: entry.pci_device,
        pci_subsystem_vendor: entry.pci_subsystem_vendor,
        pci_subsystem_device: entry.pci_subsystem_device,
    }
}

fn match_first<V, F>(
    entries: &[PciGpuEntry<V>],
    entry: &PciGpuEntry<V>,
    bus_name: &str,
    mock: MockI2cTransport,
    probe: F,
) -> Vec<Box<dyn RgbController>>
where
    V: Copy + 'static,
    F: FnMut(&I2cBusInfo, &PciGpuEntry<V>, Box<dyn I2cTransport>) -> Vec<Box<dyn RgbController>>,
{
    let bus_info = bus_for_entry(entry, bus_name);
    detect_i2c_pci_entries_with_factory(
        &[bus_info],
        entries,
        |_, _| Box::new(mock.clone()),
        probe,
    )
}

#[test]
fn pci_table_counts_match_upstream_spec() {
    assert_eq!(ASUS_AURA_GPU_PCI_ENTRIES.len(), 76);
    assert_eq!(COLORFUL_GPU_PCI_ENTRIES.len(), 43);
    assert_eq!(COLORFUL_TURING_GPU_PCI_ENTRIES.len(), 2);
    assert_eq!(EVGA_AMPERE_GPU_PCI_ENTRIES.len(), 60);
    assert_eq!(EVGA_GP102_GPU_PCI_ENTRIES.len(), 8);
    assert_eq!(EVGA_PASCAL_GPU_PCI_ENTRIES.len(), 5);
    assert_eq!(EVGA_TURING_GPU_PCI_ENTRIES.len(), 26);
    assert_eq!(GALAX_GPU_PCI_ENTRIES.len(), 11);
    assert_eq!(GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES.len(), 32);
    assert_eq!(GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES.len(), 104);
    assert_eq!(GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES.len(), 88);
    assert_eq!(MANLI_GPU_PCI_ENTRIES.len(), 1);
    assert_eq!(MSI_GPU_PCI_ENTRIES.len(), 130);
    assert_eq!(PALIT_GPU_PCI_ENTRIES.len(), 68);
    assert_eq!(PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES.len(), 7);
    assert_eq!(PNY_LOVELACE_GPU_PCI_ENTRIES.len(), 12);
    assert_eq!(POWERCOLOR_GPU_PCI_ENTRIES.len(), 11);
    assert_eq!(SAPPHIRE_GPU_PCI_ENTRIES.len(), 34);
    assert_eq!(ZOTAC_BLACKWELL_GPU_PCI_ENTRIES.len(), 3);
    assert_eq!(ZOTAC_TURING_GPU_PCI_ENTRIES.len(), 4);
    assert_eq!(ZOTAC_V2_GPU_PCI_ENTRIES.len(), 17);

    let total = ASUS_AURA_GPU_PCI_ENTRIES.len()
        + COLORFUL_GPU_PCI_ENTRIES.len()
        + COLORFUL_TURING_GPU_PCI_ENTRIES.len()
        + EVGA_AMPERE_GPU_PCI_ENTRIES.len()
        + EVGA_GP102_GPU_PCI_ENTRIES.len()
        + EVGA_PASCAL_GPU_PCI_ENTRIES.len()
        + EVGA_TURING_GPU_PCI_ENTRIES.len()
        + GALAX_GPU_PCI_ENTRIES.len()
        + GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES.len()
        + GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES.len()
        + GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES.len()
        + MANLI_GPU_PCI_ENTRIES.len()
        + MSI_GPU_PCI_ENTRIES.len()
        + PALIT_GPU_PCI_ENTRIES.len()
        + PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES.len()
        + PNY_LOVELACE_GPU_PCI_ENTRIES.len()
        + POWERCOLOR_GPU_PCI_ENTRIES.len()
        + SAPPHIRE_GPU_PCI_ENTRIES.len()
        + ZOTAC_BLACKWELL_GPU_PCI_ENTRIES.len()
        + ZOTAC_TURING_GPU_PCI_ENTRIES.len()
        + ZOTAC_V2_GPU_PCI_ENTRIES.len();
    assert_eq!(total, 742);
}

#[test]
fn bus_helpers_match_linux_and_amd_prefixes() {
    let mut b = bus_for_entry(&ASUS_AURA_GPU_PCI_ENTRIES[0], "NVIDIA i2c adapter 1 at 1:00.0");
    assert_eq!(bus_port_id(&b), Some(1));
    assert!(!is_amd_gpu_i2c_bus(&b));

    b.name = "AMDGPU DM aux hw bus 3".into();
    assert_eq!(bus_port_id(&b), Some(3));

    b.name = "SMBus PIIX4 adapter port 2 at 0b00".into();
    assert_eq!(bus_port_id(&b), Some(2));

    b.name = "AMDGPU DM i2c OEM bus".into();
    assert!(is_amd_gpu_i2c_bus(&b));
}

#[test]
fn register_detectors_runs_cleanly() {
    let rm = ResourceManager::new(None);
    register_detectors(&rm);
    let _ = rm.controller_count();
}

// 1. ASUS Aura GPU
#[test]
fn test_asus_aura_gpu_protocol_and_matching() {
    let entry = &ASUS_AURA_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_byte(entry.i2c_addr, 0x07, 0x05);
    mock.set_byte(entry.i2c_addr, 0x20, 0x15);
    mock.set_byte(entry.i2c_addr, 0x21, 0x89);
    mock.set_byte(entry.i2c_addr, 0x22, 0x70);
    mock.set_byte(entry.i2c_addr, 0x23, 0x02);
    mock.set_byte(entry.i2c_addr, 0x24, 0x44);

    let mut ctrls = match_first(
        ASUS_AURA_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_asus_aura_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    assert_eq!(c.state().name, entry.name);
    assert_eq!(c.state().modes[c.state().active_mode].name, "Direct");

    c.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    c.device_update_leds().unwrap();
    c.device_save_mode().unwrap();
    let bw = mock.byte_writes();
    assert!(bw.contains(&(entry.i2c_addr, 0x04, 0x11)));
    assert!(bw.contains(&(entry.i2c_addr, 0x05, 0x22)));
    assert!(bw.contains(&(entry.i2c_addr, 0x06, 0x33)));
    assert!(bw.contains(&(entry.i2c_addr, 0x0E, 0x01)));
}

// 2. Colorful GPU
#[test]
fn test_colorful_gpu_protocol_and_matching() {
    let entry = &COLORFUL_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.push_raw_response(vec![0xAA, 0xEF, 0x81, 0x02, 0x00]);

    let mut ctrls = match_first(
        COLORFUL_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_colorful_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    c.state_mut().active_mode = 1; // Direct
    c.state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
    c.device_update_mode().unwrap();
    assert!(mock
        .raw_writes()
        .iter()
        .any(|(addr, data)| *addr == entry.i2c_addr && data.starts_with(&[0xAA, 0xEF, 0x12])));
}

// 3. Colorful Turing GPU
#[test]
fn test_colorful_turing_gpu_protocol_and_matching() {
    let entry = &COLORFUL_TURING_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_present_addrs(&[entry.i2c_addr]);

    // Wrong port -> no detection
    let none = match_first(
        COLORFUL_TURING_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 0 at 1:00.0",
        mock.clone(),
        probe_colorful_turing_entry,
    );
    assert!(none.is_empty());

    let mut ctrls = match_first(
        COLORFUL_TURING_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_colorful_turing_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    c.state_mut().active_mode = 1; // Direct
    c.state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    c.device_update_mode().unwrap();
    assert!(mock
        .raw_writes()
        .iter()
        .any(|(addr, data)| *addr == entry.i2c_addr && !data.is_empty()));
}

// 4. EVGA Ampere GPU
#[test]
fn test_evga_ampere_gpu_protocol_and_matching() {
    let entry = &EVGA_AMPERE_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_block(entry.i2c_addr, 0xB1, &[0, 0, 0, 0, 1, 2]); // EVGA_V3_REG_FIRMWARE (6 bytes)
    mock.set_block(entry.i2c_addr, 0xC0, &[0, 1, 1, 1, 1, 1, 1, 1, 1, 0]); // EVGA_V3_REG_MODE (10 bytes)

    let mut ctrls = match_first(
        EVGA_AMPERE_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_evga_ampere_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    c.state_mut().colors[0] = RgbColor::from_rgb(0xDE, 0xAD, 0xBE);
    c.device_update_mode().unwrap();
    assert!(mock
        .block_writes()
        .iter()
        .any(|(addr, _, _)| *addr == entry.i2c_addr));
}

// 5. EVGA GP102 GPU
#[test]
fn test_evga_gp102_gpu_protocol_and_matching() {
    let entry = &EVGA_GP102_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_byte(0x2A, 0x04, 0x1F); // EVGA_GP102_REG_VALID for Backplate (resp_ready == 0xE9)
    mock.set_byte(0x2A, 0x0C, 0x01); // EVGA_GP102_REG_MODE

    let mut ctrls = match_first(
        EVGA_GP102_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_evga_gp102_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    c.state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
    c.device_update_mode().unwrap();
    c.device_update_leds().unwrap();
    let bw = mock.byte_writes();
    assert!(bw.contains(&(0x2A, 0x0C, 0x01)));
    assert!(bw.contains(&(0x2A, 0x30, 0x10)));
    assert!(bw.contains(&(0x2A, 0x31, 0x20)));
    assert!(bw.contains(&(0x2A, 0x32, 0x30)));
}

// 6. EVGA Pascal GPU
#[test]
fn test_evga_pascal_gpu_protocol_and_matching() {
    let entry = &EVGA_PASCAL_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_present_addrs(&[entry.i2c_addr]);

    let mut ctrls = match_first(
        EVGA_PASCAL_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_evga_pascal_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    c.state_mut().colors[0] = RgbColor::from_rgb(0x01, 0x02, 0x03);
    c.device_update_mode().unwrap();
    assert!(!mock.byte_writes().is_empty());
}

// 7. EVGA Turing GPU
#[test]
fn test_evga_turing_gpu_protocol_and_matching() {
    let entry = &EVGA_TURING_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_present_addrs(&[entry.i2c_addr]);
    mock.set_byte(entry.i2c_addr, 0x60, 0x01); // EVGA_V2_REG_MODE (Direct)

    let mut ctrls = match_first(
        EVGA_TURING_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_evga_turing_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    assert_eq!(c.state().modes[c.state().active_mode].name, "Direct");
    c.state_mut().colors[0] = RgbColor::from_rgb(0x40, 0x50, 0x60);
    c.device_update_mode().unwrap();
    c.device_update_leds().unwrap();
    let bw = mock.byte_writes();
    assert!(bw.contains(&(entry.i2c_addr, 0x60, 0x01)));
    assert!(bw.contains(&(entry.i2c_addr, 0x6C, 0x40)));
}

// 8. Galax GPU (V1 + V2)
#[test]
fn test_galax_gpu_v1_and_v2_protocol_and_matching() {
    let entry_v1 = GALAX_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V1)
        .unwrap();
    let mock1 = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock1.set_byte(entry_v1.i2c_addr, 0x00, 0x27);
    mock1.set_byte(entry_v1.i2c_addr, 0x01, 0x10);
    let mut ctrls1 = match_first(
        GALAX_GPU_PCI_ENTRIES,
        entry_v1,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock1.clone(),
        probe_galax_entry,
    );
    assert_eq!(ctrls1.len(), 1);
    ctrls1[0].state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    ctrls1[0].device_update_leds().unwrap();
    assert!(!mock1.byte_writes().is_empty());

    let entry_v2 = GALAX_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V2 && e.i2c_addr == 0x50)
        .unwrap();
    let mock2 = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock2.set_byte(entry_v2.i2c_addr, 0x00, 0x01);
    mock2.set_byte(entry_v2.i2c_addr, 0x01, 0x08);
    let mut ctrls2 = match_first(
        GALAX_GPU_PCI_ENTRIES,
        entry_v2,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock2.clone(),
        probe_galax_entry,
    );
    assert_eq!(ctrls2.len(), 1);
    ctrls2[0].state_mut().colors[0] = RgbColor::from_rgb(0x44, 0x55, 0x66);
    ctrls2[0].device_update_leds().unwrap();
    assert!(!mock2.byte_writes().is_empty());
}

// 9. Gigabyte RGB Fusion 2 Blackwell GPU
#[test]
fn test_gigabyte_blackwell_gpu_protocol_and_matching() {
    let single = GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == GigabyteBlackwellLayout::SingleZone)
        .unwrap();
    let mock_s = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock_s.push_raw_response(vec![0x01, 0x01, 0x01, 0x00]);
    let mut c_s = match_first(
        GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES,
        single,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock_s.clone(),
        probe_blackwell_entry,
    );
    assert_eq!(c_s.len(), 1);
    assert_eq!(c_s[0].state().zones.len(), 1);
    c_s[0].state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    c_s[0].device_update_leds().unwrap();
    assert!(!mock_s.raw_writes().is_empty());

    let multi = GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == GigabyteBlackwellLayout::AorusMaster5080)
        .unwrap();
    let mock_m = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock_m.push_raw_response(vec![0x01, 0x02, 0x01, 0x00]);
    let mut c_m = match_first(
        GIGABYTE_RGB_FUSION2_BLACKWELL_GPU_PCI_ENTRIES,
        multi,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock_m.clone(),
        probe_blackwell_entry,
    );
    assert_eq!(c_m.len(), 1);
    assert!(c_m[0].state().zones.len() > 1);
    c_m[0].device_update_mode().unwrap();
    assert!(!mock_m.raw_writes().is_empty());
}

// 10. Gigabyte RGB Fusion 2 GPU
#[test]
fn test_gigabyte_rgb_fusion2_gpu_protocol_and_matching() {
    let entry = &GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.push_raw_response(vec![0xAB, 0x30, 0x01, 0x00]);
    let mut ctrls = match_first(
        GIGABYTE_RGB_FUSION2_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_fusion2_entry,
    );
    assert_eq!(ctrls.len(), 1);
    ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
    ctrls[0].device_update_mode().unwrap();
    assert!(!mock.raw_writes().is_empty());
}

// 11. Gigabyte RGB Fusion GPU
#[test]
fn test_gigabyte_rgb_fusion_gpu_protocol_and_matching() {
    let entry = GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.i2c_addr == 0x48)
        .unwrap();
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_byte_only(entry.i2c_addr, 0xAB);

    let mut ctrls = match_first(
        GIGABYTE_RGB_FUSION_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_fusion_entry,
    );
    assert_eq!(ctrls.len(), 1);
    ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x00, 0x80);
    ctrls[0].device_update_leds().unwrap();
    assert!(mock.byte_only_writes().contains(&(entry.i2c_addr, 0x40)));
}

// 12. Manli GPU
#[test]
fn test_manli_gpu_protocol_and_matching() {
    let entry = &MANLI_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.push_raw_response(b"N675M-1018\0\0\0\0\0\0\0\0\0\0".to_vec());

    let mut ctrls = match_first(
        MANLI_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        probe_manli_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    c.device_update_mode().unwrap();
    let bw = mock.block_writes();
    assert!(bw
        .iter()
        .any(|(addr, reg, pkt)| *addr == entry.i2c_addr && *reg == 0xA0 && pkt[0] == 0x01));
}

// 13. MSI GPU (V1 + V2)
#[test]
fn test_msi_gpu_v1_and_v2_protocol_and_matching() {
    let entry = &MSI_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_byte(entry.i2c_addr, 0x00, 0x89); // MSIGPU V1 MAGIC

    let bus_info = bus_for_entry(entry, "NVIDIA i2c adapter 1 at 1:00.0");
    let direct_matched = detect_i2c_pci_entries_with_factory(
        &[bus_info],
        MSI_GPU_PCI_ENTRIES,
        |_, _| Box::new(mock.clone()),
        probe_msi_entry,
    );
    assert_eq!(direct_matched.len(), 1);

    let mut v1 = MsiGpuV1Controller::from_transport(Box::new(mock.clone()), entry.i2c_addr, entry.name);
    v1.set_rate_limit_enabled(false);
    v1.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    v1.device_update_mode().unwrap();
    assert!(mock.byte_writes().iter().any(|(a, _, _)| *a == entry.i2c_addr));

    // V2
    let entry_v2 = MSI_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V2)
        .unwrap();
    let mock2 = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock2.set_byte(entry_v2.i2c_addr, 0x01, 0x89); // MSI GPU V2 magic
    let mut v2 = MsiGpuV2Controller::from_transport(
        Box::new(mock2.clone()),
        entry_v2.i2c_addr,
        entry_v2.name,
        entry_v2.pci_device,
        entry_v2.pci_subsystem_device,
    );
    v2.set_delay_enabled(false);
    v2.state_mut().colors[0] = RgbColor::from_rgb(0x44, 0x55, 0x66);
    v2.device_update_mode().unwrap();
    assert!(!mock2.byte_writes().is_empty());
}

// 14. Palit GPU (V1 + V2)
#[test]
fn test_palit_gpu_v1_and_v2_protocol_and_matching() {
    let entry_v1 = PALIT_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V1)
        .unwrap();
    let mock1 = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    for (i, &ch) in b"PALIT".iter().enumerate() {
        mock1.set_byte(entry_v1.i2c_addr, 0x07 + i as u8, ch);
    }
    let mut c1 = match_first(
        PALIT_GPU_PCI_ENTRIES,
        entry_v1,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock1.clone(),
        probe_palit_entry,
    );
    assert_eq!(c1.len(), 1);
    c1[0].state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
    c1[0].device_update_leds().unwrap();
    assert!(mock1.byte_writes().contains(&(entry_v1.i2c_addr, 0x03, 0x10)));

    let entry_v2 = PALIT_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V2)
        .unwrap();
    let mock2 = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock2.set_byte(entry_v2.i2c_addr, 0x00, 0x00);
    mock2.set_byte(entry_v2.i2c_addr, 0xE0, 0x01); // PALIT_V2_MODE_REGISTER < 0x05
    let mut c2 = match_first(
        PALIT_GPU_PCI_ENTRIES,
        entry_v2,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock2.clone(),
        probe_palit_entry,
    );
    assert_eq!(c2.len(), 1);
    c2[0].state_mut().colors[0] = RgbColor::from_rgb(0x70, 0x80, 0x90);
    c2[0].device_update_leds().unwrap();
    assert!(!mock2.byte_writes().is_empty());
}

// 15. PNY ARGB Epic-X GPU
#[test]
fn test_pny_argb_epic_x_gpu_protocol_and_matching() {
    let small = PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES.iter().find(|e| !e.variant).unwrap();
    let mock_s = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    let mut cs = match_first(
        PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES,
        small,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock_s.clone(),
        PnyArgbEpicXGpuController::probe_entry,
    );
    assert_eq!(cs.len(), 1);
    assert_eq!(cs[0].state().zones.len(), 3);
    assert_eq!(cs[0].state().leds.len(), 4 + 20 + 17);
    assert_eq!(cs[0].state().modes[0].brightness, 0xFF);
    cs[0].device_update_mode().unwrap();
    let bw_s = mock_s.block_writes();
    assert!(bw_s.contains(&(0x60, 0x04, vec![0x09, 0xFF, 0x00, 0x00, 0, 0, 0])));
    assert!(bw_s.contains(&(0x60, 0x02, vec![0x09, 0xFF, 0x00, 0x00, 0, 0, 0])));

    cs[0].state_mut().active_mode = 2; // non-Direct active mode: direct LED updates still send 0x09
    cs[0].state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    cs[0].device_update_single_led(0).unwrap();
    assert_eq!(
        mock_s.block_writes().last().unwrap(),
        &(0x60, 0x04, vec![0x09, 0xFF, 20, 0x00, 0x11, 0x22, 0x33])
    );
    cs[0].device_update_zone_leds(0).unwrap();
    assert_eq!(
        mock_s.block_writes().last().unwrap(),
        &(0x60, 0x04, vec![0x09, 0xFF, 23, 0x00, 0, 0, 0])
    );
    cs[0].device_update_leds().unwrap();
    assert_eq!(
        mock_s.block_writes().last().unwrap(),
        &(0x60, 0x02, vec![0x09, 0xFF, 16, 0x00, 0, 0, 0])
    );

    let large = PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES.iter().find(|e| e.variant).unwrap();
    let mock_l = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    let mut cl = match_first(
        PNY_ARGB_EPIC_X_GPU_PCI_ENTRIES,
        large,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock_l.clone(),
        PnyArgbEpicXGpuController::probe_entry,
    );
    assert_eq!(cl.len(), 1);
    assert_eq!(cl[0].state().zones.len(), 4);
    assert_eq!(cl[0].state().leds.len(), 4 + 20 + 19 + 1);
    cl[0].device_update_mode().unwrap();
    let bw_direct = mock_l.block_writes();
    assert!(bw_direct.contains(&(0x60, 0x04, vec![0x09, 0xFF, 0x00, 0x00, 0, 0, 0])));
    assert!(bw_direct.contains(&(0x60, 0x02, vec![0x09, 0xFF, 0x00, 0x00, 0, 0, 0])));
    assert!(bw_direct.contains(&(0x60, 0x0F, vec![0x09, 0xFF, 0x00, 0x00, 0, 0, 0])));
    cl[0].state_mut().active_mode = 2; // Spectrum Cycle
    cl[0].device_update_mode().unwrap();
    let bw = mock_l.block_writes();
    assert!(bw.iter().any(|(_, reg, d)| *reg == 0x04 && d[0] == 0x03));
    assert!(bw.iter().any(|(_, reg, d)| *reg == 0x02 && d[0] == 0x03));
    assert!(bw.iter().any(|(_, reg, d)| *reg == 0x0F && d[0] == 0x03));
}

// 16. PNY Lovelace GPU
#[test]
fn test_pny_lovelace_gpu_protocol_and_matching() {
    let entry = &PNY_LOVELACE_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    let mut ctrls = match_first(
        PNY_LOVELACE_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        PnyLovelaceGpuController::probe_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    assert_eq!(c.state().leds.len(), 3);
    c.state_mut().colors[1] = RgbColor::from_rgb(0xAA, 0x55, 0x11);
    c.device_update_leds().unwrap();
    let bw = mock.block_writes();
    assert_eq!(bw.len(), 3);
    assert_eq!(bw[1], (0x60, 0x02, vec![0x06, 0xFF, 0x01, 0x00, 0xAA, 0x55, 0x11]));

    c.state_mut().active_mode = 5; // Off
    c.device_update_mode().unwrap();
    assert_eq!(mock.block_writes().last().unwrap(), &(0x60, 0x02, vec![0; 7]));
}

// 17. PowerColor Red Devil GPU (V1 + V2)
#[test]
fn test_powercolor_gpu_v1_and_v2_protocol_and_matching() {
    // V1 PCI match & probe
    let entry_v1 = POWERCOLOR_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V1 && e.pci_device > AMD_NAVI10_DEV)
        .unwrap();
    let mock1 = MockI2cTransport::new("AMDGPU DM i2c OEM bus", "/dev/i2c-7");
    mock1.set_block(entry_v1.i2c_addr, 0x90, &[0x01, 0x05, 0x00]);
    mock1.set_block(entry_v1.i2c_addr, 0x81, &[0x01, 0xFF, 0x32]);
    mock1.set_block(entry_v1.i2c_addr, 0x82, &[0x11, 0x22, 0x33]);
    mock1.set_block(entry_v1.i2c_addr, 0x92, &[0x00, 0x00, 0x00]);

    // Wrong bus name -> ignored
    let non_amd = match_first(
        POWERCOLOR_GPU_PCI_ENTRIES,
        entry_v1,
        "AMDGPU DM aux hw bus 0",
        mock1.clone(),
        probe_powercolor_gpu_entry,
    );
    assert!(non_amd.is_empty());

    let mut c1 = PowerColorRedDevilV1Controller::from_transport_with_delay(
        Box::new(mock1.clone()),
        entry_v1.i2c_addr,
        entry_v1.pci_device,
        entry_v1.name,
        false,
    );
    assert_eq!(c1.state().colors[0], RgbColor::from_rgb(0x11, 0x22, 0x33));
    assert_eq!(c1.state().modes.len(), 11); // includes MB sync on Navi21+
    c1.state_mut().colors[0] = RgbColor::from_rgb(0x44, 0x55, 0x66);
    c1.device_update_mode().unwrap();
    let bw1 = mock1.block_writes();
    assert!(bw1.contains(&(0x22, 0x01, vec![0x01, 0xFF, 0x32])));
    assert!(bw1.contains(&(0x22, 0x0E, vec![0x44, 0x55, 0x66])));

    // V2
    let entry_v2 = POWERCOLOR_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == TwoVersion::V2)
        .unwrap();
    let mock2 = MockI2cTransport::new("AMDGPU DM i2c OEM bus", "/dev/i2c-7");
    mock2.set_block(entry_v2.i2c_addr, 0x82, &[0x01, 0x32, 0x00]);
    mock2.set_block(entry_v2.i2c_addr, 0x81, &[0x01, 0x80, 0x20]);
    mock2.set_block(entry_v2.i2c_addr, 0x84, &[0x00, 0x00, 0x00]);
    for i in 0..24u8 {
        mock2.set_block(entry_v2.i2c_addr, 0x90 + i, &[0x01, 0x02, 0x03]);
    }
    let mut c2 = PowerColorRedDevilV2Controller::from_transport_with_delay(
        Box::new(mock2.clone()),
        entry_v2.i2c_addr,
        entry_v2.name,
        false,
    );
    assert_eq!(c2.state().leds.len(), 24);
    assert_eq!(c2.state().zones[2].matrix_map.as_ref().unwrap().map.len(), 14);
    c2.state_mut().colors[5] = RgbColor::from_rgb(0xFF, 0x00, 0xFF);
    c2.device_update_leds().unwrap();
    let bw2 = mock2.block_writes();
    assert_eq!(bw2, vec![(0x22, 0x15, vec![0xFF, 0x00, 0xFF])]);

    // Check V1/V2 probe path directly via probe_powercolor_gpu_entry
    let probed_v2 = match_first(
        POWERCOLOR_GPU_PCI_ENTRIES,
        entry_v2,
        "AMDGPU DM i2c OEM bus",
        mock2.clone(),
        probe_powercolor_gpu_entry,
    );
    assert_eq!(probed_v2.len(), 1);
}

// 18. Sapphire Nitro Glow GPU (V1 + V3)
#[test]
fn test_sapphire_gpu_v1_and_v3_protocol_and_matching() {
    let entry_v1 = SAPPHIRE_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == SapphireVersion::V1)
        .unwrap();
    let mock1 = MockI2cTransport::new("AMDGPU DM i2c OEM bus", "/dev/i2c-7");
    mock1.set_byte_only(entry_v1.i2c_addr, 0x00);
    mock1.set_byte(entry_v1.i2c_addr, 0x00, 0x04);
    mock1.set_byte(entry_v1.i2c_addr, 0x01, 0x01);
    mock1.set_byte(entry_v1.i2c_addr, 0x03, 0x12);
    mock1.set_byte(entry_v1.i2c_addr, 0x04, 0x34);
    mock1.set_byte(entry_v1.i2c_addr, 0x05, 0x56);

    let mut c1 = match_first(
        SAPPHIRE_GPU_PCI_ENTRIES,
        entry_v1,
        "AMDGPU DM i2c OEM bus",
        mock1.clone(),
        probe_sapphire_gpu_entry,
    );
    assert_eq!(c1.len(), 1);
    assert_eq!(c1[0].state().colors[0], RgbColor::from_rgb(0x12, 0x34, 0x56));
    c1[0].state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
    c1[0].device_update_leds().unwrap();
    c1[0].device_update_mode().unwrap();
    let bw1 = mock1.byte_writes();
    assert!(bw1.contains(&(0x55, 0x03, 0xAA)));
    assert!(bw1.contains(&(0x55, 0x04, 0xBB)));
    assert!(bw1.contains(&(0x55, 0x05, 0xCC)));
    assert!(bw1.contains(&(0x55, 0x00, 0x04)));

    let entry_v3 = SAPPHIRE_GPU_PCI_ENTRIES
        .iter()
        .find(|e| e.variant == SapphireVersion::V3)
        .unwrap();
    let mock3 = MockI2cTransport::new("AMDGPU i2c bit bus OEM 0x97", "/dev/i2c-7");
    mock3.set_byte_only(entry_v3.i2c_addr, 0x00);
    mock3.set_byte(entry_v3.i2c_addr, 0x0F, 0x00);
    mock3.set_byte(entry_v3.i2c_addr, 0x10, 0x00);
    mock3.set_byte(entry_v3.i2c_addr, 0x15, 100);
    mock3.set_byte(entry_v3.i2c_addr, 0x1A, 0xFF);
    mock3.set_byte(entry_v3.i2c_addr, 0x1B, 0x80);
    mock3.set_byte(entry_v3.i2c_addr, 0x1C, 0x40);

    let mut c3 = match_first(
        SAPPHIRE_GPU_PCI_ENTRIES,
        entry_v3,
        "AMDGPU i2c bit bus OEM 0x97",
        mock3.clone(),
        probe_sapphire_gpu_entry,
    );
    assert_eq!(c3.len(), 1);
    assert_eq!(c3[0].state().modes[c3[0].state().active_mode].name, "Rainbow Wave");
    assert_eq!(c3[0].state().modes[c3[0].state().active_mode].speed, 100);
    c3[0].state_mut().active_mode = 5; // External Control
    c3[0].device_update_mode().unwrap();
    assert!(mock3.byte_writes().contains(&(0x28, 0x0F, 0x01)));
}

// 19. Zotac Blackwell GPU
#[test]
fn test_zotac_blackwell_gpu_protocol_and_matching() {
    let entry = &ZOTAC_BLACKWELL_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.set_byte(entry.i2c_addr, 0x10, 0x01);
    mock.set_block(entry.i2c_addr, 0xF0, b"FW_1.0.2\0\xFF\xFF");

    let probed = match_first(
        ZOTAC_BLACKWELL_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        ZotacBlackwellGpuController::probe_entry,
    );
    assert_eq!(probed.len(), 1);

    let mut ctrl = ZotacBlackwellGpuController::from_transport_with_delay(
        Box::new(mock.clone()),
        entry.i2c_addr,
        entry.pci_device,
        entry.pci_subsystem_device,
        entry.name,
        false,
    );
    assert_eq!(ctrl.version(), "FW_1.0.2");
    assert_eq!(ctrl.state().zones.len(), 3); // 5080 AMP Extreme: Logo, Side Bar, Infinity Mirror
    ctrl.state_mut().active_mode = 4; // Glide (has direction LR)
    ctrl.state_mut().modes[4].direction = ModeDirection::Right;
    ctrl.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
    ctrl.device_update_zone_leds(0).unwrap();

    let bw = mock.byte_writes();
    assert!(bw.contains(&(0x4B, 0x22, 0x08))); // mode = Glide
    assert!(bw.contains(&(0x4B, 0x23, 0x11))); // R
    assert!(bw.contains(&(0x4B, 0x2B, 0x01))); // dir = Right
    assert!(bw.contains(&(0x4B, 0x17, 0x01))); // commit
}

// 20. Zotac Turing GPU
#[test]
fn test_zotac_turing_gpu_protocol_and_matching() {
    let entry = &ZOTAC_TURING_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    let mut init_pkt = vec![0u8; 32];
    init_pkt[0] = 0x03; // Breathing
    init_pkt[1] = 0xAA;
    init_pkt[2] = 0xBB;
    init_pkt[3] = 0xCC;
    init_pkt[5] = 0x02;
    mock.push_raw_response(init_pkt);

    let mut ctrls = match_first(
        ZOTAC_TURING_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        ZotacTuringGpuController::probe_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    assert_eq!(c.state().modes[c.state().active_mode].name, "Breathing");
    assert_eq!(c.state().colors[0], RgbColor::from_rgb(0xAA, 0xBB, 0xCC));

    c.state_mut().colors[0] = RgbColor::from_rgb(0x01, 0x02, 0x03);
    c.device_update_mode().unwrap();
    let rw = mock.raw_writes();
    assert_eq!(rw[0], (0x49, vec![0xA0, 0xF1, 0x01, 0, 0, 0, 0, 0]));
    assert_eq!(rw[1], (0x49, vec![0xA0, 0x00, 0x03, 0x01, 0x02, 0x03, 0x00, 0x02]));
}

// 21. Zotac V2 GPU
#[test]
fn test_zotac_v2_gpu_protocol_and_matching() {
    let entry = &ZOTAC_V2_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    // 1) probe initial i2c_read_raw
    mock.push_raw_response(vec![0u8; 32]);
    // 2) version response
    mock.push_raw_response(b"N617E-1011\0\0\0\0".to_vec());
    // 3) get_mode response (Static, speed 40, brt 80, dir 1, color RGB(10, 20, 30))
    let mut mode_resp = vec![0u8; 24];
    mode_resp[6] = 0x00;
    mode_resp[7] = 10;
    mode_resp[8] = 20;
    mode_resp[9] = 30;
    mode_resp[10] = 40;
    mode_resp[11] = 80;
    mode_resp[12] = 1;
    mock.push_raw_response(mode_resp);

    let mut ctrls = match_first(
        ZOTAC_V2_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        ZotacV2GpuController::probe_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    assert_eq!(c.state().modes.len(), 16); // N617E-1011 has 3 zones -> all 16 modes
    let flash = c.state().modes.iter().find(|m| m.name == "Flash").unwrap();
    assert!(flash.flags.contains(rustedcolor_core::ModeFlags::HAS_SPEED));
    assert!(!flash.flags.contains(rustedcolor_core::ModeFlags::HAS_BRIGHTNESS));
    assert_eq!(flash.color_mode, rustedcolor_core::ModeColorMode::None);
    assert_eq!(c.state().modes[0].colors[0], RgbColor::from_rgb(10, 20, 30));

    c.state_mut().modes[0].colors[0] = RgbColor::from_rgb(0xFF, 0x80, 0x00);
    c.device_update_mode().unwrap();
    let rw = mock.raw_writes();
    assert_eq!(rw.len(), 5); // version read + get_mode + TurnOnOff(true) + idle(0) + active(1)
    assert_eq!(rw[2].1.len(), 21);
    assert_eq!(rw[2].1[0], 0xA0);
    assert_eq!(rw[2].1[1], 1); // on=1
    assert_eq!(rw[2].1[6], 0); // zone=0
    assert_eq!(rw[2].1[7], 0); // mode=0
    assert_eq!(rw[3].1.len(), 21);
    assert_eq!(rw[3].1[5], 0); // IDLE
    assert_eq!(rw[3].1[6], 3); // zoneNum for 3 zones, no ext strip = (3-1)+0+1 = 3
    assert_eq!(rw[4].1[5], 1); // ACTIVE
    assert_eq!(rw[4].1[8], 0xFF);
}

#[test]
fn test_zotac_v2_single_zone_modes_direction_circuit_and_duet_presets() {
    use rustedcolor_core::{ModeColorMode, ModeFlags};

    let entry = &ZOTAC_V2_GPU_PCI_ENTRIES[0];
    let mock = MockI2cTransport::new("NVIDIA i2c adapter 1 at 1:00.0", "/dev/i2c-7");
    mock.push_raw_response(vec![0u8; 32]); // probe read
    mock.push_raw_response(b"N675E-1019\0\0\0\0".to_vec()); // 1 zone, ext=true -> zoneNum = 2
    mock.push_raw_response(vec![0u8; 24]); // get_mode read

    let mut ctrls = match_first(
        ZOTAC_V2_GPU_PCI_ENTRIES,
        entry,
        "NVIDIA i2c adapter 1 at 1:00.0",
        mock.clone(),
        ZotacV2GpuController::probe_entry,
    );
    assert_eq!(ctrls.len(), 1);
    let c = &mut ctrls[0];
    // Single-zone GPU still has 15 modes (only Flash gated by number_of_zones > 1)
    assert_eq!(c.state().modes.len(), 15);
    assert!(c.state().modes.iter().all(|m| m.name != "Flash"));

    // Random: ModeColorMode::ModeSpecific with 1 color
    let random = c.state().modes.iter().find(|m| m.name == "Random").unwrap();
    assert_eq!(random.color_mode, ModeColorMode::ModeSpecific);
    assert_eq!(random.colors.len(), 1);

    // Directional modes all have HAS_DIRECTION_LR
    for name in ["Slide", "Rainbow", "Rainbow (circuit)", "Marquee", "Marquee (circuit)", "Drip", "Drip (circuit)", "Duet", "Duet (circuit)", "Path"] {
        let m = c.state().modes.iter().find(|m| m.name == name).unwrap();
        assert!(m.flags.contains(ModeFlags::HAS_DIRECTION_LR), "{name} missing HAS_DIRECTION_LR");
    }

    // Duet flags, speed, defaults, and presets
    let duet_idx = c.state().modes.iter().position(|m| m.name == "Duet").unwrap();
    assert!(c.state().modes[duet_idx].flags.contains(ModeFlags::HAS_BRIGHTNESS));
    assert_eq!(c.state().modes[duet_idx].speed, 50);
    assert_eq!(c.state().modes[duet_idx].colors, vec![RgbColor::GREEN, RgbColor::BLUE]);

    // Path sends TurnOnOff(true) + IDLE/ACTIVE with circuit = 0 (not 1!)
    let path_idx = c.state().modes.iter().position(|m| m.name == "Path").unwrap();
    c.state_mut().active_mode = path_idx;
    c.device_update_mode().unwrap();
    let rw = mock.raw_writes();
    let last_active = &rw[rw.len() - 1].1;
    assert_eq!(last_active[6], 2); // zoneNum = (1-1)+1+1 = 2
    assert_eq!(last_active[7], 0x18); // Path
    assert_eq!(last_active[16], 0); // circuit = 0 on Path

    // "(circuit)" mode sets circuit = 1
    let marquee_circuit_idx = c.state().modes.iter().position(|m| m.name == "Marquee (circuit)").unwrap();
    c.state_mut().active_mode = marquee_circuit_idx;
    c.device_update_mode().unwrap();
    let rw = mock.raw_writes();
    assert_eq!(rw[rw.len() - 1].1[16], 1);

    // Duet preset index 0..=3 when matching preset, 4 when custom
    c.state_mut().active_mode = duet_idx;
    c.state_mut().modes[duet_idx].colors = vec![
        RgbColor::from_rgb(0x32, 0xCF, 0xA7),
        RgbColor::from_rgb(0x93, 0x34, 0xC2),
    ];
    c.device_update_mode().unwrap();
    let rw = mock.raw_writes();
    assert_eq!(rw[rw.len() - 1].1[16], 0); // non-circuit Duet -> circuit = 0
    assert_eq!(rw[rw.len() - 1].1[20], 0); // preset 0

    c.state_mut().modes[duet_idx].colors = vec![RgbColor::RED, RgbColor::WHITE];
    c.device_update_mode().unwrap();
    let rw = mock.raw_writes();
    assert_eq!(rw[rw.len() - 1].1[20], 4); // custom -> 4
}
