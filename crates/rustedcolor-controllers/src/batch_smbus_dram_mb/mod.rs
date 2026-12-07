pub mod asrock;
pub mod ene_ext;
pub mod evga;
pub mod gigabyte_fusion;
pub mod gigabyte_fusion2_dram;
pub mod gigabyte_fusion2_smbus;
pub mod hyperx_dram;
pub mod kingston_fury_dram;
pub mod patriot_viper;
pub mod patriot_viper_steel;
pub mod pci_helpers;
pub mod spd;
pub mod tforce_xtreem;

use rustedcolor_core::{
    I2cBusInfo, I2cTransport, LinuxI2cBus, ResourceManager, RgbController, SettingsManager,
    UdevRuleKind,
};
use tracing::debug;

use crate::crucial_corsair_dram::{detect_corsair_vengeance_on_bus, detect_crucial_dram};
use pci_helpers::is_dram_smbus;
use spd::{
    JEDEC_CORSAIR, JEDEC_KINGSTON, JEDEC_KINGSTON_2, JEDEC_KINGSTON_3, JEDEC_PATRIOT,
    JEDEC_PATRIOT_STEEL, JEDEC_TEAMGROUP, SpdSlot, scan_spd_slots,
};

pub fn detect_i2c_dram_spd_on_bus(
    probe_bus: &mut dyn I2cTransport,
    bus_id: u32,
    allow_sysfs: bool,
    settings: Option<&SettingsManager>,
    open_bus: &mut dyn FnMut() -> Option<Box<dyn I2cTransport>>,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    let (dram_type, slots) = scan_spd_slots(probe_bus, bus_id, allow_sysfs);
    if slots.is_empty() {
        return found;
    }

    let enabled = |name: &str| settings.is_none_or(|s| s.is_detector_enabled(name));

    if dram_type.is_ddr4_family() {
        let corsair_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| s.jedec_id == JEDEC_CORSAIR)
            .cloned()
            .collect();
        if !corsair_slots.is_empty() && enabled("Corsair Vengeance RGB DRAM") {
            found.extend(detect_corsair_vengeance_on_bus(
                probe_bus,
                &corsair_slots,
                open_bus,
            ));
        }

        let mut kingston_ddr4_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| s.jedec_id == JEDEC_KINGSTON || s.jedec_id == JEDEC_KINGSTON_2)
            .cloned()
            .collect();
        if !kingston_ddr4_slots.is_empty() && enabled("Kingston Fury DDR4 DRAM") {
            if let Some(bus) = open_bus() {
                found.extend(kingston_fury_dram::detect_kingston_fury_on_bus(
                    bus,
                    &mut kingston_ddr4_slots,
                    false,
                ));
            }
        }

        let mut hyperx_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| s.jedec_id == JEDEC_KINGSTON)
            .cloned()
            .collect();
        if !hyperx_slots.is_empty() && enabled("HyperX DRAM") {
            if let Some(bus) = open_bus() {
                found.extend(hyperx_dram::detect_hyperx_dram_on_bus(
                    bus,
                    &mut hyperx_slots,
                ));
            }
        }

        let mut patriot_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| s.jedec_id == JEDEC_PATRIOT)
            .cloned()
            .collect();
        if !patriot_slots.is_empty() && enabled("Patriot Viper") {
            if let Some(bus) = open_bus() {
                found.extend(patriot_viper::detect_patriot_viper_on_bus(
                    bus,
                    &mut patriot_slots,
                ));
            }
        }

        let mut patriot_steel_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| s.jedec_id == JEDEC_PATRIOT_STEEL)
            .cloned()
            .collect();
        if !patriot_steel_slots.is_empty() && enabled("Patriot Viper Steel") {
            if let Some(bus) = open_bus() {
                found.extend(patriot_viper_steel::detect_patriot_viper_steel_on_bus(
                    bus,
                    &mut patriot_steel_slots,
                ));
            }
        }

        let team_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| s.jedec_id == JEDEC_TEAMGROUP)
            .cloned()
            .collect();
        if !team_slots.is_empty() && enabled("T-Force Xtreem DDR4 DRAM") {
            found.extend(tforce_xtreem::detect_tforce_xtreem_on_bus(
                open_bus,
                &team_slots,
            ));
        }
    } else if dram_type.is_ddr5_family() {
        let mut kingston_ddr5_slots: Vec<SpdSlot> = slots
            .iter()
            .filter(|s| {
                s.jedec_id == JEDEC_KINGSTON
                    || s.jedec_id == JEDEC_KINGSTON_2
                    || s.jedec_id == JEDEC_KINGSTON_3
            })
            .cloned()
            .collect();
        if !kingston_ddr5_slots.is_empty() && enabled("Kingston Fury DDR5 DRAM") {
            if let Some(bus) = open_bus() {
                found.extend(kingston_fury_dram::detect_kingston_fury_on_bus(
                    bus,
                    &mut kingston_ddr5_slots,
                    true,
                ));
            }
        }
    }

    found
}

pub fn detect_i2c_dram_spd(
    buses: &[I2cBusInfo],
    settings: &SettingsManager,
) -> Vec<Box<dyn RgbController>> {
    let mut found = Vec::new();
    for info in buses {
        if !is_dram_smbus(info.pci_vendor, info.pci_device) {
            continue;
        }
        let Ok(mut probe_bus) = LinuxI2cBus::open(info.clone()) else {
            debug!("Cannot open {} (permissions?)", info.dev_path.display());
            continue;
        };
        let mut open_bus = || {
            LinuxI2cBus::open(info.clone())
                .ok()
                .map(|b| Box::new(b) as Box<dyn I2cTransport>)
        };
        found.extend(detect_i2c_dram_spd_on_bus(
            &mut probe_bus,
            info.bus_id,
            true,
            Some(settings),
            &mut open_bus,
        ));
    }
    found
}

pub fn register_detectors(rm: &ResourceManager) {
    // ENE SMBus expanded targets (Motherboard, GPU, ROG Arion SCSI-bridge, XPG Spectrix S40G)
    rm.register_i2c_detector_with_settings(
        "ASUS Aura SMBus Motherboard",
        Box::new(ene_ext::detect_ene_motherboards),
    );
    rm.register_i2c_detector_with_settings(
        "ENE SMBus GPU",
        Box::new(ene_ext::detect_ene_gpus),
    );
    rm.register_platform_detector("ASUS ROG Arion", Box::new(ene_ext::detect_rog_arion));
    rm.register_udev_rule(UdevRuleKind::Custom {
        name: "ASUS ROG Arion",
        rule: "SUBSYSTEM==\"scsi_generic\", ATTRS{idVendor}==\"0b05\", ATTRS{idProduct}==\"1932\", TAG+=\"uaccess\", TAG+=\"ASUS_ROG_Arion\"",
    });
    rm.register_platform_detector("XPG Spectrix S40G", Box::new(ene_ext::detect_spectrix_s40g));

    // Crucial Ballistix DRAM
    rm.register_i2c_detector("Crucial Ballistix", Box::new(detect_crucial_dram));

    // ASRock Motherboard & GPU SMBus
    rm.register_i2c_detector(
        "ASRock Motherboard SMBus Controllers",
        Box::new(asrock::detect_asrock_smbus_mobos),
    );
    rm.register_i2c_detector_with_settings(
        "ASRock GPU SMBus Controllers",
        Box::new(asrock::detect_asrock_gpus),
    );

    // EVGA Motherboard SMBus
    rm.register_i2c_detector(
        "EVGA Motherboard SMBus Controllers",
        Box::new(evga::detect_evga_smbus),
    );

    // Gigabyte RGB Fusion (legacy, Fusion 2 DRAM, Fusion 2 SMBus)
    rm.register_i2c_detector(
        "Gigabyte RGB Fusion 2 DRAM",
        Box::new(gigabyte_fusion2_dram::detect_gigabyte_fusion2_dram),
    );
    rm.register_i2c_detector_with_settings(
        "Gigabyte RGB Fusion 2 SMBus",
        Box::new(gigabyte_fusion2_smbus::detect_gigabyte_fusion2_smbus),
    );
    rm.register_i2c_detector(
        "Gigabyte RGB Fusion",
        Box::new(gigabyte_fusion::detect_gigabyte_fusion),
    );

    // SPD-indexed DRAM controllers (Corsair Vengeance, HyperX, Kingston Fury DDR4/5, Patriot Viper/Steel, T-Force Xtreem)
    rm.register_i2c_detector_with_settings("I2C DRAM SPD Devices", Box::new(detect_i2c_dram_spd));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crucial_corsair_dram::{
        CrucialController, detect_corsair_dram_on_bus, detect_crucial_on_bus,
    };
    use crate::ene_smbus_dram::{EneSmbusDramController, detect_ene_dram_on_bus};
    use anyhow::Result;
    use rustedcolor_core::mock_transport::{MockI2cTransport, MockScsiTransport};
    use rustedcolor_core::{DeviceType, RgbColor, SettingsManager};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    /// Stateful 16-bit ENE/Micron I2C mock supporting `0x00` address-pointer writes + `0x81`/`0x01`/`0x03`.
    #[derive(Clone)]
    struct Reg16I2cMock {
        dev_path: String,
        bus_name: String,
        present: Vec<u8>,
        byte_regs: Arc<Mutex<HashMap<(u8, u8), u8>>>,
        reg16: Arc<Mutex<HashMap<(u8, u16), u8>>>,
        ptr: Arc<Mutex<HashMap<u8, u16>>>,
        smbus_blocks: Arc<Mutex<Vec<(u8, u8, Vec<u8>)>>>,
    }

    impl Reg16I2cMock {
        fn new(bus_name: &str, dev_path: &str, present: &[u8]) -> Self {
            Self {
                dev_path: dev_path.into(),
                bus_name: bus_name.into(),
                present: present.to_vec(),
                byte_regs: Arc::new(Mutex::new(HashMap::new())),
                reg16: Arc::new(Mutex::new(HashMap::new())),
                ptr: Arc::new(Mutex::new(HashMap::new())),
                smbus_blocks: Arc::new(Mutex::new(Vec::new())),
            }
        }
        fn set_byte(&self, addr: u8, reg: u8, val: u8) {
            self.byte_regs.lock().unwrap().insert((addr, reg), val);
        }
        fn set_reg16(&self, addr: u8, reg: u16, val: u8) {
            self.reg16.lock().unwrap().insert((addr, reg), val);
        }
        fn set_reg16_str(&self, addr: u8, base: u16, s: &[u8]) {
            for (i, &b) in s.iter().enumerate() {
                self.set_reg16(addr, base + i as u16, b);
            }
        }
    }

    impl I2cTransport for Reg16I2cMock {
        fn bus_name(&self) -> &str {
            &self.bus_name
        }
        fn dev_path(&self) -> &str {
            &self.dev_path
        }
        fn write_quick(&mut self, addr: u8, _val: u8) -> Result<()> {
            if self.present.contains(&addr) {
                Ok(())
            } else {
                anyhow::bail!("no device")
            }
        }
        fn read_byte(&mut self, addr: u8) -> Result<u8> {
            if self.present.contains(&addr) {
                Ok(0)
            } else {
                anyhow::bail!("no device")
            }
        }
        fn write_byte(&mut self, addr: u8, _val: u8) -> Result<()> {
            if self.present.contains(&addr) {
                Ok(())
            } else {
                anyhow::bail!("no device")
            }
        }
        fn read_byte_data(&mut self, addr: u8, reg: u8) -> Result<u8> {
            if reg == 0x81
                && let Some(&p) = self.ptr.lock().unwrap().get(&addr)
                && let Some(&v) = self.reg16.lock().unwrap().get(&(addr, p))
            {
                return Ok(v);
            }
            self.byte_regs
                .lock()
                .unwrap()
                .get(&(addr, reg))
                .copied()
                .ok_or_else(|| anyhow::anyhow!("missing byte ({addr:02x},{reg:02x})"))
        }
        fn write_byte_data(&mut self, addr: u8, reg: u8, val: u8) -> Result<()> {
            if reg == 0x01
                && let Some(&p) = self.ptr.lock().unwrap().get(&addr)
            {
                self.reg16.lock().unwrap().insert((addr, p), val);
            }
            self.byte_regs.lock().unwrap().insert((addr, reg), val);
            Ok(())
        }
        fn read_word_data(&mut self, _addr: u8, _reg: u8) -> Result<u16> {
            Ok(0)
        }
        fn write_word_data(&mut self, addr: u8, reg: u8, val: u16) -> Result<()> {
            if reg == 0x00 {
                self.ptr.lock().unwrap().insert(addr, val.swap_bytes());
            }
            Ok(())
        }
        fn read_block_data(&mut self, _addr: u8, _reg: u8) -> Result<Vec<u8>> {
            Ok(Vec::new())
        }
        fn write_block_data(&mut self, _addr: u8, _reg: u8, _data: &[u8]) -> Result<()> {
            Ok(())
        }
        fn write_smbus_block_data(&mut self, addr: u8, reg: u8, data: &[u8]) -> Result<()> {
            self.smbus_blocks
                .lock()
                .unwrap()
                .push((addr, reg, data.to_vec()));
            Ok(())
        }
    }

    fn dram_bus_info() -> I2cBusInfo {
        I2cBusInfo {
            bus_id: 0,
            name: "SMBus PIIX4 adapter at 0b00".into(),
            dev_path: PathBuf::from("/dev/i2c-0"),
            pci_vendor: pci_helpers::AMD_VEN,
            pci_device: pci_helpers::AMD_FCH_SMBUS_DEV,
            pci_subsystem_vendor: 0x1043,
            pci_subsystem_device: 0x87C0,
        }
    }

    fn seed_ddr4_spd(mock: &MockI2cTransport, addr: u8, jedec_id: u16, manuf: &[u8]) {
        mock.set_byte(addr, 0x00, 0x23);
        mock.set_byte(addr, 0x02, spd::SpdMemoryType::Ddr4Sdram as u8);
        let raw_jedec = jedec_id.wrapping_add(1);
        let b0 = ((raw_jedec >> 8) & 0xFF) as u8;
        let b1 = ((raw_jedec & 0x7F) | 0x80) as u8;
        mock.set_byte(addr, 0x40, b0);
        mock.set_byte(addr, 0x41, b1);
        for (i, &b) in manuf.iter().enumerate() {
            mock.set_byte(addr, 0x61 + i as u8, b);
        }
    }

    fn seed_ddr5_spd(mock: &MockI2cTransport, addr: u8, jedec_id: u16, manuf: &[u8]) {
        mock.set_byte(addr, 0x00, 0x51);
        mock.set_byte(addr, 0x01, 0x08);
        mock.set_byte(addr, 0x0B, 0x00);
        mock.set_byte(addr, 0x80 + 0x02, spd::SpdMemoryType::Ddr5Sdram as u8);
        let raw_jedec = jedec_id.wrapping_add(1);
        let b0 = ((raw_jedec >> 8) & 0xFF) as u8;
        let b1 = ((raw_jedec & 0x7F) | 0x80) as u8;
        mock.set_byte(addr, 0x80, b0);
        mock.set_byte(addr, 0x81, b1);
        for (i, &b) in manuf.iter().enumerate() {
            mock.set_byte(addr, 0x80 + 0x2B + i as u8, b);
        }
    }

    #[test]
    fn ene_smbus_dram_mobo_gpu_and_rog_arion() {
        // 1) ENE DRAM probe + direct color write
        let dram_mock = Reg16I2cMock::new("SMBus PIIX4", "/dev/i2c-0", &[0x71]);
        for i in 0xA0u8..0xB0u8 {
            dram_mock.set_byte(0x71, i, i - 0xA0);
        }
        dram_mock.set_reg16_str(0x71, 0x1030, &[0u8; 16]);
        dram_mock.set_reg16_str(0x71, 0x1000, b"DIMM_LED-0102\0\0\0");
        dram_mock.set_reg16_str(0x71, 0x1C00, &[0u8; 64]);
        dram_mock.set_reg16(0x71, 0x1C02, 5);
        let mut dram_probe = dram_mock.clone();
        let ctrls = detect_ene_dram_on_bus(&mut dram_probe, false, &mut || {
            Some(Box::new(dram_mock.clone()))
        });
        assert_eq!(ctrls.len(), 1);
        assert_eq!(ctrls[0].state().location, "I2C: /dev/i2c-0 (0x71)");
        assert_eq!(ctrls[0].state().device_type, DeviceType::Dram);

        // Direct update on EneSmbusDramController via probe_i2c
        let direct_mock = Reg16I2cMock::new("SMBus", "/dev/i2c-1", &[0x4E]);
        direct_mock.set_reg16_str(0x4E, 0x1000, b"AUMA0-E6K5-0106\0");
        direct_mock.set_reg16_str(0x4E, 0x1C00, &[0u8; 64]);
        direct_mock.set_reg16(0x4E, 0x1C02, 4);
        let mut mobo = EneSmbusDramController::probe_i2c(
            Box::new(direct_mock.clone()),
            0x4E,
            "ASUS ROG STRIX",
            DeviceType::Motherboard,
            false,
        )
        .expect("probe_i2c mobo");
        assert_eq!(mobo.state().device_type, DeviceType::Motherboard);
        assert_eq!(mobo.state().location, "I2C: /dev/i2c-1 (0x4E)");
        mobo.state_mut().active_mode = 0; // Direct
        mobo.state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        mobo.device_update_leds().unwrap();
        assert!(!direct_mock.smbus_blocks.lock().unwrap().is_empty());

        // 2) ENE GPU table match
        let gpu_entry = &ene_ext::ENE_GPU_PCI_TABLE[0];
        let gpu_info = I2cBusInfo {
            bus_id: 2,
            name: "NVIDIA i2c adapter".into(),
            dev_path: PathBuf::from("/dev/i2c-2"),
            pci_vendor: gpu_entry.pci_vendor,
            pci_device: gpu_entry.pci_device,
            pci_subsystem_vendor: gpu_entry.pci_subsystem_vendor,
            pci_subsystem_device: gpu_entry.pci_subsystem_device,
        };
        let gpu_mock = Reg16I2cMock::new("NVIDIA", "/dev/i2c-2", &[gpu_entry.i2c_addr]);
        for i in 0xA0u8..0xB0u8 {
            gpu_mock.set_byte(gpu_entry.i2c_addr, i, i - 0xA0);
        }
        gpu_mock.set_reg16_str(gpu_entry.i2c_addr, 0x1030, &[0u8; 16]);
        gpu_mock.set_reg16_str(gpu_entry.i2c_addr, 0x1000, b"AUMA0-E6K5-0106\0");
        gpu_mock.set_reg16_str(gpu_entry.i2c_addr, 0x1C00, &[0u8; 64]);
        gpu_mock.set_reg16(gpu_entry.i2c_addr, 0x1C02, 4);
        let mut gpu_probe = gpu_mock.clone();
        let gpus = ene_ext::detect_ene_gpu_on_bus(
            &gpu_info,
            &mut gpu_probe,
            None,
            &mut || Some(Box::new(gpu_mock.clone())),
        );
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].state().device_type, DeviceType::Gpu);

        // 3) ROG Arion SCSI-bridge
        let scsi = MockScsiTransport::new("/dev/sg0", "ROG     ", "ESD-S1C         ");
        scsi.push_response(vec![b'0']);
        let mut arion_ctrls =
            ene_ext::detect_rog_arion_from_transports(vec![Box::new(scsi.clone())], false);
        assert_eq!(arion_ctrls.len(), 1);
        assert_eq!(arion_ctrls[0].state().device_type, DeviceType::Storage);
        arion_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x22, 0x44, 0x66);
        arion_ctrls[0].device_update_leds().unwrap();
        assert!(!scsi.cdbs().is_empty());
    }

    #[test]
    fn corsair_dram_and_vengeance_and_crucial() {
        // Corsair Vengeance RGB Pro / Dominator Platinum DDR4
        let addr = 0x58u8;
        let corsair_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        corsair_mock.set_present_addrs(&[addr]);
        corsair_mock.set_byte(addr, 0x43, 0x1B);
        corsair_mock.set_byte(addr, 0x44, 0x03);
        corsair_mock.set_byte(addr, 0x30, 0x00); // status ready
        let mut cprobe = corsair_mock.clone();
        let mut cctrls = detect_corsair_dram_on_bus(&mut cprobe, &mut || {
            Some(Box::new(corsair_mock.clone()))
        });
        assert_eq!(cctrls.len(), 1);
        assert_eq!(cctrls[0].state().leds.len(), 10);
        assert_eq!(
            cctrls[0].state().location,
            format!("I2C: /dev/i2c-0 (0x{:02X})", addr)
        );
        cctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        cctrls[0].device_update_leds().unwrap();
        assert!(!corsair_mock.smbus_block_writes().is_empty());

        // Crucial Ballistix (0x20 probe + color write)
        let crucial_mock = Reg16I2cMock::new("SMBus PIIX4", "/dev/i2c-0", &[0x20]);
        for i in 0xA0u8..0xB0u8 {
            crucial_mock.set_byte(0x20, i, i - 0xA0);
        }
        crucial_mock.set_reg16_str(0x20, 0x1030, b"Micron\0");
        crucial_mock.set_reg16_str(0x20, 0x1000, b"Crucial-01\0");
        let mut cr_probe = crucial_mock.clone();
        let mut cr_ctrls =
            detect_crucial_on_bus(&mut cr_probe, &mut || Some(Box::new(crucial_mock.clone())));
        assert_eq!(cr_ctrls.len(), 1);
        assert_eq!(cr_ctrls[0].state().leds.len(), 8);
        cr_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x10, 0x20, 0x30);
        cr_ctrls[0].device_update_leds().unwrap();
        assert!(!crucial_mock.smbus_blocks.lock().unwrap().is_empty());
        let _ = CrucialController::new;

        // Corsair Vengeance DDR4 via SPD
        let v_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        v_mock.set_present_addrs(&[0x50, 0x58]);
        seed_ddr4_spd(&v_mock, 0x50, JEDEC_CORSAIR, &[]);
        for reg in 0xA0u8..0xB0u8 {
            v_mock.set_byte(0x58, reg, 0xBA);
        }
        let mut v_probe = v_mock.clone();
        let mut v_ctrls =
            detect_i2c_dram_spd_on_bus(&mut v_probe, 0, false, None, &mut || {
                Some(Box::new(v_mock.clone()))
            });
        assert_eq!(v_ctrls.len(), 1);
        assert_eq!(v_ctrls[0].state().name, "Corsair Vengeance RGB");
        v_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0xFF, 0x10, 0x20);
        v_ctrls[0].device_update_leds().unwrap();
        assert!(
            v_mock
                .byte_writes()
                .iter()
                .any(|&(a, r, v)| a == 0x58 && r == 0xB0 && v == 0xFF)
        );
    }

    #[test]
    fn asrock_evga_and_gigabyte_mobo_dram() {
        // ASRock Polychrome V2
        let asr_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        asr_mock.set_present_addrs(&[asrock::ASROCK_MOBO_SMBUS_ADDR]);
        asr_mock.set_block(asrock::ASROCK_MOBO_SMBUS_ADDR, 0x00, &[0x03, 0x05]);
        asr_mock.set_block(
            asrock::ASROCK_MOBO_SMBUS_ADDR,
            0x33,
            &[8, 8, 8, 8, 8, 1],
        );
        let mut asr_info = dram_bus_info();
        asr_info.pci_subsystem_vendor = pci_helpers::ASROCK_SUB_VEN;
        let mut asr_probe = asr_mock.clone();
        let mut asr_ctrls =
            asrock::detect_asrock_mobo_on_bus(&asr_info, &mut asr_probe, "X570 Taichi", &mut || {
                Some(Box::new(asr_mock.clone()))
            });
        assert_eq!(asr_ctrls.len(), 1);
        assert!(asr_ctrls[0].state().name.contains("ASRock"));
        assert!(!asr_ctrls[0].state().zones.is_empty());
        asr_ctrls[0].state_mut().active_mode = 1; // Static
        asr_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
        asr_ctrls[0].device_update_mode().unwrap();
        assert!(!asr_mock.smbus_block_writes().is_empty());

        // ASRock GPU SMBus
        let agpu = &asrock::ASROCK_GPU_PCI_TABLE[0];
        let agpu_info = I2cBusInfo {
            bus_id: 3,
            name: "AMDGPU DM i2c OEM bus 0".into(),
            dev_path: PathBuf::from("/dev/i2c-3"),
            pci_vendor: agpu.pci_vendor,
            pci_device: agpu.pci_device,
            pci_subsystem_vendor: agpu.pci_subsystem_vendor,
            pci_subsystem_device: agpu.pci_subsystem_device,
        };
        let agpu_mock = MockI2cTransport::new("AMDGPU", "/dev/i2c-3");
        agpu_mock.push_raw_response(vec![0x14, 0x00, 0x01, 0x01, 0x08, 0x00, 0x00, 0x00]); // ch 3 enabled
        agpu_mock.push_raw_response(vec![0x14, 0x00, 0x02, 0x01, 0x01, 0x00, 0x00, 0x00]); // led counts
        let mut agpu_ctrls = asrock::detect_asrock_gpu_on_bus(&agpu_info, None, &mut || {
            Some(Box::new(agpu_mock.clone()))
        });
        assert_eq!(agpu_ctrls.len(), 1);
        agpu_ctrls[0].device_update_leds().unwrap();
        assert!(!agpu_mock.raw_writes().is_empty());

        // EVGA ACX 30
        let evga_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        evga_mock.set_present_addrs(&[evga::EVGA_SMBUS_ADDRESS]);
        evga_mock.set_byte(evga::EVGA_SMBUS_ADDRESS, 0x01, 0x01);
        evga_mock.set_byte(evga::EVGA_SMBUS_ADDRESS, 0x0C, 0x01);
        let mut evga_info = dram_bus_info();
        evga_info.pci_subsystem_vendor = pci_helpers::EVGA_SUB_VEN;
        let mut evga_probe = evga_mock.clone();
        let mut evga_ctrls =
            evga::detect_evga_on_bus(&evga_info, &mut evga_probe, "Z390 DARK", &mut || {
                Some(Box::new(evga_mock.clone()))
            });
        assert_eq!(evga_ctrls.len(), 1);
        evga_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x01, 0x02, 0x03);
        evga_ctrls[0].device_update_leds().unwrap();
        assert!(
            evga_mock
                .byte_writes()
                .iter()
                .any(|&(a, r, v)| a == evga::EVGA_SMBUS_ADDRESS && r == 0x09 && v == 0x01)
        );

        // Gigabyte RGB Fusion 2 DRAM
        let gfd_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        gfd_mock.set_present_addrs(&[gigabyte_fusion2_dram::RGB_FUSION2_DRAM_ADDR]);
        gfd_mock.set_word(gigabyte_fusion2_dram::RGB_FUSION2_DRAM_ADDR, 0xED, 0x3282);
        gfd_mock.set_word(gigabyte_fusion2_dram::RGB_FUSION2_DRAM_ADDR, 0xEB, 0x0800);
        let mut gfd_probe = gfd_mock.clone();
        let mut gfd_ctrls = gigabyte_fusion2_dram::detect_gigabyte_fusion2_dram_on_bus(
            &dram_bus_info(),
            &mut gfd_probe,
            &mut || Some(Box::new(gfd_mock.clone())),
        );
        assert_eq!(gfd_ctrls.len(), 1);
        gfd_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        gfd_ctrls[0].device_update_leds().unwrap();
        assert!(!gfd_mock.smbus_block_writes().is_empty());

        // Gigabyte RGB Fusion 2 SMBus (IT8295)
        let gf2_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        gf2_mock.set_present_addrs(&[gigabyte_fusion2_smbus::RGB_FUSION_2_SMBUS_ADDR]);
        gf2_mock.set_byte(gigabyte_fusion2_smbus::RGB_FUSION_2_SMBUS_ADDR, 0xF2, 0x00);
        let mut gf2_info = dram_bus_info();
        gf2_info.pci_subsystem_vendor = pci_helpers::GIGABYTE_SUB_VEN;
        let settings = SettingsManager::load(None);
        let mut gf2_probe = gf2_mock.clone();
        let mut gf2_ctrls = gigabyte_fusion2_smbus::detect_gigabyte_fusion2_smbus_on_bus(
            &gf2_info,
            &mut gf2_probe,
            "Gigabyte Technology Co., Ltd.",
            "X470 AORUS ULTRA GAMING-CF",
            &settings,
            &mut || Some(Box::new(gf2_mock.clone())),
        );
        assert_eq!(gf2_ctrls.len(), 1);
        gf2_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        gf2_ctrls[0].device_update_leds().unwrap();
        assert!(!gf2_mock.word_writes().is_empty());

        // Gigabyte RGB Fusion (legacy)
        let gf_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        gf_mock.set_present_addrs(&[gigabyte_fusion::RGB_FUSION_SMBUS_ADDR]);
        gf_mock.set_byte(gigabyte_fusion::RGB_FUSION_SMBUS_ADDR, 0xF2, 0xC4);
        let mut gf_probe = gf_mock.clone();
        let mut gf_ctrls = gigabyte_fusion::detect_gigabyte_fusion_on_bus(
            &gf2_info,
            &mut gf_probe,
            &mut || Some(Box::new(gf_mock.clone())),
        );
        assert_eq!(gf_ctrls.len(), 1);
        gf_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x44, 0x55, 0x66);
        gf_ctrls[0].device_update_leds().unwrap();
        assert!(!gf_mock.byte_writes().is_empty());
    }

    #[test]
    fn spd_dram_families_hyperx_kingston_patriot_and_tforce() {
        let settings = SettingsManager::load(None);

        // 1) HyperX Fury DDR4
        let hx_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        hx_mock.set_present_addrs(&[0x50, hyperx_dram::HYPERX_ADDR]);
        seed_ddr4_spd(&hx_mock, 0x50, JEDEC_KINGSTON, &[0, 0, 0, 0, 0, 0, 0x01]);
        hx_mock.set_byte_only(hyperx_dram::HYPERX_ADDR, 0x00);
        let mut hx_probe = hx_mock.clone();
        let mut hx_ctrls = detect_i2c_dram_spd_on_bus(
            &mut hx_probe,
            0,
            false,
            Some(&settings),
            &mut || Some(Box::new(hx_mock.clone())),
        );
        assert_eq!(hx_ctrls.len(), 1);
        assert_eq!(hx_ctrls[0].state().name, "HyperX Fury RGB");
        assert_eq!(hx_ctrls[0].state().leds.len(), 5);
        hx_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0xDE, 0xAD, 0xBE);
        hx_ctrls[0].device_update_leds().unwrap();
        assert!(hx_mock.byte_writes().iter().any(|&(a, r, v)| a == 0x27 && r == 0x11 && v == 0xDE));

        // 2) Kingston Fury DDR5
        let kf_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        kf_mock.set_present_addrs(&[0x50, kingston_fury_dram::FURY_BASE_ADDR_DDR5]);
        let mut kf_manuf = vec![0u8; 0x1A];
        kf_manuf[0x18] = 0x00;
        kf_manuf[0x19] = 0x11; // Renegade DDR5
        seed_ddr5_spd(&kf_mock, 0x50, JEDEC_KINGSTON, &kf_manuf);
        kf_mock.set_word(kingston_fury_dram::FURY_BASE_ADDR_DDR5, 0x09, 0x1000);
        let mut kf_probe = kf_mock.clone();
        let mut kf_ctrls = detect_i2c_dram_spd_on_bus(
            &mut kf_probe,
            0,
            false,
            Some(&settings),
            &mut || Some(Box::new(kf_mock.clone())),
        );
        assert_eq!(kf_ctrls.len(), 1);
        assert_eq!(kf_ctrls[0].state().name, "Kingston Fury Renegade DDR5");
        assert_eq!(kf_ctrls[0].state().leds.len(), 12);
        kf_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x11, 0x22, 0x33);
        kf_ctrls[0].device_update_leds().unwrap();
        assert!(
            kf_mock
                .byte_writes()
                .iter()
                .any(|&(a, r, v)| a == 0x60 && r == 0x50 && v == 0x11)
        );

        // 3) Patriot Viper RGB
        let pv_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        pv_mock.set_present_addrs(&[0x50, patriot_viper::VIPER_ADDR]);
        seed_ddr4_spd(&pv_mock, 0x50, JEDEC_PATRIOT, b"MICSYS_D");
        let mut pv_probe = pv_mock.clone();
        let mut pv_ctrls = detect_i2c_dram_spd_on_bus(
            &mut pv_probe,
            0,
            false,
            Some(&settings),
            &mut || Some(Box::new(pv_mock.clone())),
        );
        assert_eq!(pv_ctrls.len(), 1);
        assert_eq!(pv_ctrls[0].state().name, "Patriot Viper RGB");
        pv_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0xAA, 0xBB, 0xCC);
        pv_ctrls[0].device_update_leds().unwrap();
        assert!(
            pv_mock
                .byte_writes()
                .iter()
                .any(|&(a, r, v)| a == 0x77 && r == 0x30 && v == 0xAA)
        );

        // 4) Patriot Viper Steel RGB
        let pvs_mock = MockI2cTransport::new("SMBus PIIX4", "/dev/i2c-0");
        pvs_mock.set_present_addrs(&[0x50, patriot_viper_steel::VIPER_STEEL_ADDR]);
        seed_ddr4_spd(&pvs_mock, 0x50, JEDEC_PATRIOT_STEEL, b"PDA1\0\0\0\0");
        let mut pvs_probe = pvs_mock.clone();
        let mut pvs_ctrls = detect_i2c_dram_spd_on_bus(
            &mut pvs_probe,
            0,
            false,
            Some(&settings),
            &mut || Some(Box::new(pvs_mock.clone())),
        );
        assert_eq!(pvs_ctrls.len(), 1);
        assert_eq!(pvs_ctrls[0].state().name, "Patriot Viper Steel RGB");
        pvs_ctrls[0].state_mut().colors[0] = RgbColor::from_rgb(0x12, 0x34, 0x56);
        pvs_ctrls[0].device_update_leds().unwrap();
        assert!(
            pvs_mock
                .byte_writes()
                .iter()
                .any(|&(a, r, v)| a == 0x77 && r == 0x17 && v == 0x12)
        );

        // 5) T-Force Xtreem RGB (probe + folded LED offset write)
        let tf_mock = Reg16I2cMock::new("SMBus PIIX4", "/dev/i2c-0", &[0x50, 0x70]);
        for i in 0x90u16..=0xA0u16 {
            tf_mock.set_reg16(0x70, i, (i - 0x80) as u8);
        }
        tf_mock.set_reg16(0x70, 0xE020, 0x01); // Direct
        assert!(tforce_xtreem::test_tforce_xtreem_controller(&mut tf_mock.clone(), 0x70));
        let mut tf_ctrl = tforce_xtreem::TForceXtreemController::new(Box::new(tf_mock.clone()), 0x70);
        assert_eq!(tf_ctrl.state().leds.len(), 15);
        tf_ctrl.state_mut().active_mode = 0; // Direct
        tf_ctrl.state_mut().colors[1] = RgbColor::from_rgb(0x77, 0x88, 0x99);
        tf_ctrl.device_update_single_led(1).unwrap();
        // LED 1 maps via xtreem_led_offset(1) = 14 -> [R, B, G] = [0x77, 0x99, 0x88]
        assert!(
            tf_mock
                .smbus_blocks
                .lock()
                .unwrap()
                .iter()
                .any(|(a, cmd, data)| *a == 0x70 && *cmd == 0x03 && data == &[0x77, 0x99, 0x88])
        );
    }

    #[test]
    fn registers_all_detectors_and_arion_udev_rule() {
        let rm = ResourceManager::new(None);
        register_detectors(&rm);
        let rules = rm.generate_udev_rules();
        assert!(rules.contains("ASUS_ROG_Arion"));
        assert!(rules.contains("1932"));
    }
}
