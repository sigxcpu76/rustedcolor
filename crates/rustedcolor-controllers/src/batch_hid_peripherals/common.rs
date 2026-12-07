#![allow(dead_code)]

use hidapi::HidApi;
use rustedcolor_core::{HidDeviceInfo, MatrixMap, NativeHidDevice, RgbColor, RgbController};
use std::collections::HashSet;
use tracing::warn;

#[derive(Clone, Copy, Debug)]
pub struct HidMatchSpec {
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
    pub interface_number: Option<i32>,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
}

impl HidMatchSpec {
    pub const fn vid_pid(name: &'static str, vid: u16, pid: u16) -> Self {
        Self {
            name,
            vid,
            pid,
            interface_number: None,
            usage_page: None,
            usage: None,
        }
    }

    pub const fn iface(name: &'static str, vid: u16, pid: u16, interface_number: i32) -> Self {
        Self {
            name,
            vid,
            pid,
            interface_number: Some(interface_number),
            usage_page: None,
            usage: None,
        }
    }

    pub const fn iface_usage_page(
        name: &'static str,
        vid: u16,
        pid: u16,
        interface_number: i32,
        usage_page: u16,
    ) -> Self {
        Self {
            name,
            vid,
            pid,
            interface_number: Some(interface_number),
            usage_page: Some(usage_page),
            usage: None,
        }
    }

    pub const fn page_usage(
        name: &'static str,
        vid: u16,
        pid: u16,
        usage_page: u16,
        usage: u16,
    ) -> Self {
        Self {
            name,
            vid,
            pid,
            interface_number: None,
            usage_page: Some(usage_page),
            usage: Some(usage),
        }
    }

    pub const fn ipu(
        name: &'static str,
        vid: u16,
        pid: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> Self {
        Self {
            name,
            vid,
            pid,
            interface_number: Some(interface_number),
            usage_page: Some(usage_page),
            usage: Some(usage),
        }
    }

    pub fn matches(&self, info: &HidDeviceInfo) -> bool {
        if info.vendor_id != self.vid || info.product_id != self.pid {
            return false;
        }
        if let Some(iface) = self.interface_number
            && info.interface_number != iface
        {
            return false;
        }
        if let Some(up) = self.usage_page
            && info.usage_page != up
        {
            return false;
        }
        if let Some(u) = self.usage
            && info.usage != u
        {
            return false;
        }
        true
    }
}

pub fn detect_matching_hid<F>(
    api: &HidApi,
    devices: &[HidDeviceInfo],
    specs: &[HidMatchSpec],
    mut build: F,
) -> Vec<Box<dyn RgbController>>
where
    F: FnMut(Box<dyn rustedcolor_core::HidTransport>, &HidDeviceInfo, &HidMatchSpec) -> Vec<Box<dyn RgbController>>,
{
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for info in devices {
        let Some(spec) = specs.iter().find(|s| s.matches(info)) else {
            continue;
        };
        if !seen.insert(info.path_str.clone()) {
            continue;
        }
        match NativeHidDevice::open_path(api, &info.path) {
            Ok(dev) => {
                found.extend(build(Box::new(dev), info, spec));
            }
            Err(e) => warn!("Failed to open {}: {e}", spec.name),
        }
    }
    found
}

pub fn register_specs_udev(
    rm: &rustedcolor_core::ResourceManager,
    udev_name: &'static str,
    specs: &[HidMatchSpec],
) {
    let ids: Vec<(Option<u16>, Option<u16>)> = specs
        .iter()
        .map(|s| (Some(s.vid), Some(s.pid)))
        .collect();
    rm.register_usb_hid_udev_ids(udev_name, &ids);
}

pub fn make_matrix_map(height: u32, width: u32, map: &[u32]) -> MatrixMap {
    MatrixMap {
        height,
        width,
        map: map.to_vec(),
    }
}

/// Standard IEEE 802.3 CRC-32 (polynomial `0xEDB88320`, reflected), matching OpenRGB `CRCPP::CRC::CRC_32()`.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Minimal valid 72x72 baseline JPEG encoder for a solid RGB color (used by Elgato Stream Deck MK.2).
/// Produces a compact valid JFIF baseline DCT JPEG (~350 bytes) with 9x9 MCUs of 8x8 blocks.
pub fn encode_solid_jpeg_72x72(color: RgbColor) -> Vec<u8> {
    let r = color.r() as f32;
    let g = color.g() as f32;
    let b = color.b() as f32;

    // ITU-R BT.601 YCbCr centered at 0 for FDCT DC coefficient:
    // DC = 8 * (val - 128) when all 64 samples in 8x8 block are equal.
    let y = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 255.0);
    let cb = (-0.168736 * r - 0.331264 * g + 0.5 * b + 128.0).clamp(0.0, 255.0);
    let cr = (0.5 * r - 0.418688 * g - 0.081312 * b + 128.0).clamp(0.0, 255.0);

    // Quantization table with DC quant = 1 so DC value maps directly without precision loss.
    let y_dc = ((8.0 * (y - 128.0)).round() as i32).clamp(-1024, 1023);
    let cb_dc = ((8.0 * (cb - 128.0)).round() as i32).clamp(-1024, 1023);
    let cr_dc = ((8.0 * (cr - 128.0)).round() as i32).clamp(-1024, 1023);

    // Standard JPEG Annex K DC Huffman codes (luminance & chrominance)
    const DC_LUMA_CODE: [(u16, u8); 12] = [
        (0x00, 2),
        (0x02, 3),
        (0x03, 3),
        (0x04, 3),
        (0x05, 3),
        (0x06, 3),
        (0x0E, 4),
        (0x1E, 5),
        (0x3E, 6),
        (0x7E, 7),
        (0xFE, 8),
        (0x1FE, 9),
    ];
    const DC_CHROMA_CODE: [(u16, u8); 12] = [
        (0x00, 2),
        (0x01, 2),
        (0x02, 2),
        (0x06, 3),
        (0x0E, 4),
        (0x1E, 5),
        (0x3E, 6),
        (0x7E, 7),
        (0xFE, 8),
        (0x1FE, 9),
        (0x3FE, 10),
        (0x7FE, 11),
    ];

    struct BitWriter {
        bytes: Vec<u8>,
        acc: u32,
        bits: u8,
    }
    impl BitWriter {
        fn write_bits(&mut self, val: u32, len: u8) {
            for i in (0..len).rev() {
                let bit = (val >> i) & 1;
                self.acc = (self.acc << 1) | bit;
                self.bits += 1;
                if self.bits == 8 {
                    let b = self.acc as u8;
                    self.bytes.push(b);
                    if b == 0xFF {
                        self.bytes.push(0x00); // JPEG byte stuffing
                    }
                    self.acc = 0;
                    self.bits = 0;
                }
            }
        }
        fn write_dc(&mut self, diff: i32, table: &[(u16, u8); 12]) {
            if diff == 0 {
                let (code, clen) = table[0];
                self.write_bits(code as u32, clen);
                return;
            }
            let abs_v = diff.unsigned_abs();
            let cat = (32 - abs_v.leading_zeros()) as usize;
            let (code, clen) = table[cat.min(11)];
            self.write_bits(code as u32, clen);
            let bits = if diff > 0 {
                diff as u32
            } else {
                ((1i32 << cat) - 1 + diff) as u32
            };
            self.write_bits(bits, cat as u8);
        }
        fn flush(&mut self) {
            if self.bits > 0 {
                let pad = 8 - self.bits;
                self.write_bits((1u32 << pad) - 1, pad);
            }
        }
    }

    let mut out = Vec::with_capacity(384);
    // SOI
    out.extend_from_slice(&[0xFF, 0xD8]);
    // APP0 (JFIF 1.01)
    out.extend_from_slice(&[
        0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00,
        0x01, 0x00, 0x00,
    ]);
    // DQT table 0 (all 1s)
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
    out.resize(out.len() + 64, 1u8);
    // SOF0: 72x72, 3 components (4:4:4 sampling)
    out.extend_from_slice(&[
        0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 72, 0x00, 72, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11,
        0x00, 0x03, 0x11, 0x00,
    ]);
    // DHT: DC luma (0x00)
    out.extend_from_slice(&[
        0xFF, 0xC4, 0x00, 0x1F, 0x00, 0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3,
        4, 5, 6, 7, 8, 9, 10, 11,
    ]);
    // DHT: AC luma (0x10) - only EOB (0x00) needed
    out.extend_from_slice(&[
        0xFF, 0xC4, 0x00, 0x14, 0x10, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00,
    ]);
    // DHT: DC chroma (0x01)
    out.extend_from_slice(&[
        0xFF, 0xC4, 0x00, 0x1F, 0x01, 0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 2, 3,
        4, 5, 6, 7, 8, 9, 10, 11,
    ]);
    // DHT: AC chroma (0x11) - only EOB (0x00) needed
    out.extend_from_slice(&[
        0xFF, 0xC4, 0x00, 0x14, 0x11, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00,
    ]);
    // SOS
    out.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00,
    ]);

    let mut bw = BitWriter {
        bytes: Vec::with_capacity(64),
        acc: 0,
        bits: 0,
    };
    let mut prev_y = 0i32;
    let mut prev_cb = 0i32;
    let mut prev_cr = 0i32;
    // 72x72 = 9x9 MCUs = 81 MCUs
    for _ in 0..81 {
        bw.write_dc(y_dc - prev_y, &DC_LUMA_CODE);
        prev_y = y_dc;
        bw.write_bits(0, 1); // EOB AC luma

        bw.write_dc(cb_dc - prev_cb, &DC_CHROMA_CODE);
        prev_cb = cb_dc;
        bw.write_bits(0, 1); // EOB AC chroma

        bw.write_dc(cr_dc - prev_cr, &DC_CHROMA_CODE);
        prev_cr = cr_dc;
        bw.write_bits(0, 1); // EOB AC chroma
    }
    bw.flush();
    out.extend_from_slice(&bw.bytes);
    // EOI
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}
