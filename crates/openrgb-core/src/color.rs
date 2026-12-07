use serde::{Deserialize, Serialize};
use std::fmt;

/// OpenRGB packed color format: `0x00BBGGRR` (matches C++ `RGBColor`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default, Serialize, Deserialize)]
#[repr(transparent)]
pub struct RgbColor(pub u32);

impl RgbColor {
    pub const BLACK: Self = Self::from_rgb(0, 0, 0);
    pub const WHITE: Self = Self::from_rgb(255, 255, 255);
    pub const RED: Self = Self::from_rgb(255, 0, 0);
    pub const GREEN: Self = Self::from_rgb(0, 255, 0);
    pub const BLUE: Self = Self::from_rgb(0, 0, 255);
    pub const CYAN: Self = Self::from_rgb(0, 255, 255);
    pub const MAGENTA: Self = Self::from_rgb(255, 0, 255);
    pub const YELLOW: Self = Self::from_rgb(255, 255, 0);

    #[inline]
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self(((b as u32) << 16) | ((g as u32) << 8) | (r as u32))
    }

    #[inline]
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw & 0x00FF_FFFF)
    }

    #[inline]
    pub const fn raw(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn r(self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    #[inline]
    pub const fn g(self) -> u8 {
        ((self.0 >> 8) & 0xFF) as u8
    }

    #[inline]
    pub const fn b(self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }

    #[inline]
    pub const fn to_rgb(self) -> [u8; 3] {
        [self.r(), self.g(), self.b()]
    }

    #[inline]
    pub const fn to_bgr_u32(self) -> u32 {
        ((self.r() as u32) << 16) | ((self.g() as u32) << 8) | (self.b() as u32)
    }

    /// Convert HSV (h in 0..360, s in 0..=1, v in 0..=1) to `RgbColor`.
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(360.0);
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r1, g1, b1) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        Self::from_rgb(
            ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }

    /// Convert `RgbColor` to HSV (h in 0..360, s in 0..=1, v in 0..=1).
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let r = self.r() as f32 / 255.0;
        let g = self.g() as f32 / 255.0;
        let b = self.b() as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let h = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if max == g {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        let s = if max == 0.0 { 0.0 } else { delta / max };
        (h, s, max)
    }

    /// Linearly interpolate between `self` and `other` by `t` in `0.0..=1.0`.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let r = self.r() as f32 + (other.r() as f32 - self.r() as f32) * t;
        let g = self.g() as f32 + (other.g() as f32 - self.g() as f32) * t;
        let b = self.b() as f32 + (other.b() as f32 - self.b() as f32) * t;
        Self::from_rgb(
            r.round().clamp(0.0, 255.0) as u8,
            g.round().clamp(0.0, 255.0) as u8,
            b.round().clamp(0.0, 255.0) as u8,
        )
    }

    /// Scale brightness by `factor` in `0.0..=1.0`.
    pub fn scale(self, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        Self::from_rgb(
            (self.r() as f32 * f).round().clamp(0.0, 255.0) as u8,
            (self.g() as f32 * f).round().clamp(0.0, 255.0) as u8,
            (self.b() as f32 * f).round().clamp(0.0, 255.0) as u8,
        )
    }

    /// Parse `#RRGGBB`, `RRGGBB`, or common CSS color names.
    pub fn parse(input: &str) -> Option<Self> {
        let s = input.trim().to_ascii_lowercase();
        match s.as_str() {
            "black" | "off" => return Some(Self::BLACK),
            "white" => return Some(Self::WHITE),
            "red" => return Some(Self::RED),
            "green" | "lime" => return Some(Self::GREEN),
            "blue" => return Some(Self::BLUE),
            "cyan" | "aqua" => return Some(Self::CYAN),
            "magenta" | "fuchsia" => return Some(Self::MAGENTA),
            "yellow" => return Some(Self::YELLOW),
            "orange" => return Some(Self::from_rgb(255, 165, 0)),
            "purple" => return Some(Self::from_rgb(128, 0, 128)),
            "pink" => return Some(Self::from_rgb(255, 105, 180)),
            _ => {}
        }
        let hex = s.strip_prefix('#').unwrap_or(&s);
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(Self::from_rgb(r, g, b));
        }
        None
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r(), self.g(), self.b())
    }
}

impl fmt::Debug for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RgbColor(#{:02X}{:02X}{:02X})", self.r(), self.g(), self.b())
    }
}

impl fmt::Display for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r(), self.g(), self.b())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_packing_and_parsing() {
        let c = RgbColor::from_rgb(0x12, 0x34, 0x56);
        assert_eq!(c.raw(), 0x0056_3412);
        assert_eq!(c.r(), 0x12);
        assert_eq!(c.g(), 0x34);
        assert_eq!(c.b(), 0x56);
        assert_eq!(RgbColor::parse("#123456"), Some(c));
        assert_eq!(RgbColor::parse("magenta"), Some(RgbColor::MAGENTA));
    }

    #[test]
    fn hsv_and_lerp() {
        let red = RgbColor::from_hsv(0.0, 1.0, 1.0);
        assert_eq!(red, RgbColor::RED);
        let mid = RgbColor::BLACK.lerp(RgbColor::WHITE, 0.5);
        assert_eq!(mid, RgbColor::from_rgb(128, 128, 128));
    }
}
