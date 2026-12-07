use rustedcolor_core::I2cTransport;
use std::collections::HashMap;
use std::path::Path;

pub const JEDEC_KINGSTON: u16 = 0x0117;
pub const JEDEC_CORSAIR: u16 = 0x021D;
pub const JEDEC_ADATA: u16 = 0x044A;
pub const JEDEC_GSKILL: u16 = 0x044C;
pub const JEDEC_TEAMGROUP: u16 = 0x046E;
pub const JEDEC_KINGSTON_2: u16 = 0x300F;
pub const JEDEC_KINGSTON_3: u16 = 0x3011;
pub const JEDEC_PATRIOT: u16 = 0x8501;
pub const JEDEC_PATRIOT_STEEL: u16 = 0xFF7E;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SpdMemoryType {
    Reserved = 0,
    Ddr4Sdram = 12,
    Ddr4eSdram = 14,
    Lpddr4Sdram = 16,
    Lpddr4xSdram = 17,
    Ddr5Sdram = 18,
    Lpddr5Sdram = 19,
    Unknown = 20,
}

impl SpdMemoryType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Reserved,
            12 => Self::Ddr4Sdram,
            14 => Self::Ddr4eSdram,
            16 => Self::Lpddr4Sdram,
            17 => Self::Lpddr4xSdram,
            18 => Self::Ddr5Sdram,
            19 => Self::Lpddr5Sdram,
            _ => Self::Unknown,
        }
    }

    pub fn is_ddr4_family(self) -> bool {
        matches!(
            self,
            Self::Ddr4Sdram | Self::Ddr4eSdram | Self::Lpddr4Sdram | Self::Lpddr4xSdram
        )
    }

    pub fn is_ddr5_family(self) -> bool {
        matches!(self, Self::Ddr5Sdram | Self::Lpddr5Sdram)
    }
}

const BASIC_MEMORY_TYPE_ADDR: u16 = 0x02;

const DDR4_EEPROM_LENGTH: u16 = 512;
const DDR4_PAGE_SHIFT: u16 = 8;
const DDR4_PAGE_MASK: u16 = 0xFF;
const DDR4_JEDEC_ID_ADDR: u16 = 0x140;
const DDR4_PART_NR_START: u16 = 0x149;
const DDR4_PART_NR_LEN: usize = 20;
const DDR4_MANUF_SPECIFIC_START: u16 = 0x161;
const DDR4_MANUF_SPECIFIC_LEN: u16 = 29;

const DDR5_EEPROM_LENGTH: u16 = 1024;
const DDR5_PAGE_SHIFT: u16 = 7;
const DDR5_PAGE_MASK: u16 = 0x7F;
const DDR5_MREG_VIRTUAL_PAGE: u8 = 0x0B;
const DDR5_JEDEC_ID_ADDR: u16 = 0x200;
const DDR5_PART_NR_START: u16 = 0x209;
const DDR5_PART_NR_LEN: usize = 30;
const DDR5_MANUF_SPECIFIC_START: u16 = 0x22B;
const DDR5_MANUF_SPECIFIC_LEN: u16 = 85;

#[derive(Clone, Debug)]
enum SpdBackend {
    Ee1004(Vec<u8>),
    Spd5118(Vec<u8>),
    Ddr4Direct,
    Ddr5Direct,
}

#[derive(Clone, Debug)]
pub struct SpdSlot {
    pub address: u8,
    pub memory_type: SpdMemoryType,
    pub jedec_id: u16,
    backend: SpdBackend,
    cache: HashMap<u16, u8>,
}

impl SpdSlot {
    pub fn index(&self) -> u8 {
        self.address.saturating_sub(0x50)
    }

    pub fn read_byte(&mut self, bus: &mut dyn I2cTransport, offset: u16) -> u8 {
        if let Some(&cached) = self.cache.get(&offset) {
            return cached;
        }
        let val = match &self.backend {
            SpdBackend::Ee1004(dump) | SpdBackend::Spd5118(dump) => {
                dump.get(offset as usize).copied().unwrap_or(0xFF)
            }
            SpdBackend::Ddr4Direct => {
                if offset >= DDR4_EEPROM_LENGTH {
                    0xFF
                } else {
                    let page = (offset >> DDR4_PAGE_SHIFT) as u8;
                    let _ = bus.write_byte_data(0x36 + page, 0x00, 0xFF);
                    let reg = (offset & DDR4_PAGE_MASK) as u8;
                    bus.read_byte_data(self.address, reg).unwrap_or(0xFF)
                }
            }
            SpdBackend::Ddr5Direct => {
                if offset >= DDR5_EEPROM_LENGTH {
                    0xFF
                } else {
                    let page = (offset >> DDR5_PAGE_SHIFT) as u8;
                    let _ = bus.write_byte_data(self.address, DDR5_MREG_VIRTUAL_PAGE, page);
                    let reg = ((offset & DDR5_PAGE_MASK) as u8) | 0x80;
                    bus.read_byte_data(self.address, reg).unwrap_or(0xFF)
                }
            }
        };
        self.cache.insert(offset, val);
        val
    }

    pub fn manufacturer_data(&mut self, bus: &mut dyn I2cTransport, idx: u16) -> u8 {
        if self.memory_type.is_ddr5_family() {
            if idx >= DDR5_MANUF_SPECIFIC_LEN {
                0
            } else {
                self.read_byte(bus, DDR5_MANUF_SPECIFIC_START + idx)
            }
        } else if idx >= DDR4_MANUF_SPECIFIC_LEN {
            0
        } else {
            self.read_byte(bus, DDR4_MANUF_SPECIFIC_START + idx)
        }
    }

    pub fn part_number(&mut self, bus: &mut dyn I2cTransport) -> String {
        let (start, len) = if self.memory_type.is_ddr5_family() {
            (DDR5_PART_NR_START, DDR5_PART_NR_LEN)
        } else {
            (DDR4_PART_NR_START, DDR4_PART_NR_LEN)
        };
        let mut raw = Vec::with_capacity(len);
        for i in 0..len {
            raw.push(self.read_byte(bus, start + i as u16));
        }
        while raw.last().is_some_and(|&b| b == 0 || b == b' ') {
            raw.pop();
        }
        String::from_utf8_lossy(&raw).into_owned()
    }
}

fn try_read_sysfs_eeprom(driver: &str, bus_id: u32, addr: u8) -> Option<Vec<u8>> {
    let path = format!("/sys/bus/i2c/drivers/{driver}/{bus_id}-{addr:04x}/eeprom");
    let p = Path::new(&path);
    if p.exists() {
        std::fs::read(p).ok()
    } else {
        None
    }
}

fn ddr4_direct_available(bus: &mut dyn I2cTransport, spd_addr: u8) -> bool {
    let _ = bus.write_byte(0x36, 0x00);
    matches!(bus.read_byte_data(spd_addr, 0x00), Ok(0x23))
}

fn ddr5_direct_available(bus: &mut dyn I2cTransport, spd_addr: u8) -> bool {
    let mut retry = true;
    loop {
        let Ok(magic) = bus.read_byte_data(spd_addr, 0x00) else {
            return false;
        };
        let Ok(sensor) = bus.read_byte_data(spd_addr, 0x01) else {
            return false;
        };
        if magic == 0x51 && (sensor & 0xEF) == 0x08 {
            return true;
        }
        let Ok(page) = bus.read_byte_data(spd_addr, DDR5_MREG_VIRTUAL_PAGE) else {
            return false;
        };
        if retry && page > 0 && page < (DDR5_EEPROM_LENGTH >> DDR5_PAGE_SHIFT) as u8 {
            let _ = bus.write_byte_data(spd_addr, DDR5_MREG_VIRTUAL_PAGE, 0);
            retry = false;
        } else {
            return false;
        }
    }
}

/// Probe a single SPD address (`0x50..=0x57`), matching upstream `SPDDetector` + `SPDWrapper`.
pub fn probe_spd_slot(
    bus: &mut dyn I2cTransport,
    bus_id: u32,
    spd_addr: u8,
    hint_type: SpdMemoryType,
    allow_sysfs: bool,
) -> Option<SpdSlot> {
    let backend = if allow_sysfs {
        if let Some(dump) = try_read_sysfs_eeprom("ee1004", bus_id, spd_addr) {
            SpdBackend::Ee1004(dump)
        } else if let Some(dump) = try_read_sysfs_eeprom("spd5118", bus_id, spd_addr) {
            SpdBackend::Spd5118(dump)
        } else if (hint_type == SpdMemoryType::Reserved || hint_type.is_ddr4_family())
            && ddr4_direct_available(bus, spd_addr)
        {
            SpdBackend::Ddr4Direct
        } else if (hint_type == SpdMemoryType::Reserved || hint_type.is_ddr5_family())
            && ddr5_direct_available(bus, spd_addr)
        {
            SpdBackend::Ddr5Direct
        } else {
            return None;
        }
    } else if (hint_type == SpdMemoryType::Reserved || hint_type.is_ddr4_family())
        && ddr4_direct_available(bus, spd_addr)
    {
        SpdBackend::Ddr4Direct
    } else if (hint_type == SpdMemoryType::Reserved || hint_type.is_ddr5_family())
        && ddr5_direct_available(bus, spd_addr)
    {
        SpdBackend::Ddr5Direct
    } else {
        return None;
    };

    let mut slot = SpdSlot {
        address: spd_addr,
        memory_type: hint_type,
        jedec_id: 0,
        backend,
        cache: HashMap::new(),
    };

    let mem_type = SpdMemoryType::from_u8(slot.read_byte(bus, BASIC_MEMORY_TYPE_ADDR));
    if !mem_type.is_ddr4_family() && !mem_type.is_ddr5_family() {
        return None;
    }
    slot.memory_type = mem_type;

    let jedec_addr = if mem_type.is_ddr5_family() {
        DDR5_JEDEC_ID_ADDR
    } else {
        DDR4_JEDEC_ID_ADDR
    };
    let b0 = slot.read_byte(bus, jedec_addr) as u16;
    let b1 = (slot.read_byte(bus, jedec_addr + 1) & 0x7F) as u16;
    slot.jedec_id = (b0 << 8).wrapping_add(b1).wrapping_sub(1);

    Some(slot)
}

/// Scan SPD slots `0x50..=0x57` on a DRAM SMBus adapter.
pub fn scan_spd_slots(
    bus: &mut dyn I2cTransport,
    bus_id: u32,
    allow_sysfs: bool,
) -> (SpdMemoryType, Vec<SpdSlot>) {
    let mut slots = Vec::new();
    let mut dram_type = SpdMemoryType::Reserved;
    for spd_addr in 0x50u8..=0x57 {
        if let Some(slot) = probe_spd_slot(bus, bus_id, spd_addr, dram_type, allow_sysfs) {
            dram_type = slot.memory_type;
            slots.push(slot);
        }
    }
    (dram_type, slots)
}
