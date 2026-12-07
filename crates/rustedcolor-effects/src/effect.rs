use rustedcolor_core::RgbColor;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::audio::AudioSpectrum;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum EffectCategory {
    Audio,
    Rainbow,
    Simple,
    Beams,
    Random,
    Advanced,
    Special,
}

impl EffectCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Rainbow => "Rainbow",
            Self::Simple => "Simple",
            Self::Beams => "Beams",
            Self::Random => "Random",
            Self::Advanced => "Advanced",
            Self::Special => "Special",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectParams {
    pub fps: u32,
    pub speed: u32,
    pub slider2_val: u32,
    pub brightness: u32,
    pub temperature: i32,
    pub tint: i32,
    pub random_colors: bool,
    pub only_first_color: bool,
    pub user_colors: Vec<RgbColor>,
    pub auto_start: bool,
    #[serde(default)]
    pub gif_path: Option<PathBuf>,
}

impl Default for EffectParams {
    fn default() -> Self {
        Self {
            fps: 60,
            speed: 50,
            slider2_val: 50,
            brightness: 100,
            temperature: 0,
            tint: 0,
            random_colors: false,
            only_first_color: false,
            user_colors: vec![
                RgbColor::from_rgb(255, 0, 128),
                RgbColor::from_rgb(0, 200, 255),
                RgbColor::from_rgb(128, 0, 255),
            ],
            auto_start: false,
            gif_path: None,
        }
    }
}

impl EffectParams {
    pub fn primary_color(&self, time: f32) -> RgbColor {
        if self.random_colors {
            RgbColor::from_hsv((time * 40.0) % 360.0, 1.0, 1.0)
        } else {
            self.user_colors
                .first()
                .copied()
                .unwrap_or(RgbColor::MAGENTA)
        }
    }

    pub fn palette_color(&self, t: f32, time: f32) -> RgbColor {
        if self.random_colors || self.user_colors.is_empty() {
            return RgbColor::from_hsv((t * 360.0 + time * 30.0).rem_euclid(360.0), 1.0, 1.0);
        }
        if self.only_first_color || self.user_colors.len() == 1 {
            return self.user_colors[0];
        }
        let n = self.user_colors.len();
        let scaled = t.rem_euclid(1.0) * n as f32;
        let idx = (scaled.floor() as usize) % n;
        let next = (idx + 1) % n;
        let frac = scaled - scaled.floor();
        self.user_colors[idx].lerp(self.user_colors[next], frac)
    }

    /// Apply brightness (0..=100) and color temperature (-100..=100) post-processing.
    pub fn post_process(&self, color: RgbColor) -> RgbColor {
        let br = (self.brightness.min(100) as f32) / 100.0;
        let mut r = color.r() as f32 * br;
        let g = color.g() as f32 * br;
        let mut b = color.b() as f32 * br;

        if self.temperature != 0 {
            let temp = (self.temperature.clamp(-100, 100) as f32) / 100.0;
            if temp > 0.0 {
                // Warmer
                r *= 1.0 + temp * 0.15;
                b *= 1.0 - temp * 0.35;
            } else {
                // Cooler
                r *= 1.0 + temp * 0.35;
                b *= 1.0 - temp * 0.15;
            }
        }
        RgbColor::from_rgb(
            r.round().clamp(0.0, 255.0) as u8,
            g.round().clamp(0.0, 255.0) as u8,
            b.round().clamp(0.0, 255.0) as u8,
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct ZoneTarget {
    pub controller_name: String,
    pub zone_idx: usize,
    pub reverse: bool,
}

pub trait RgbEffect: Send {
    fn class_name(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn category(&self) -> EffectCategory;
    fn slider2_label(&self) -> Option<&'static str> {
        None
    }
    fn uses_audio(&self) -> bool {
        false
    }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]);
    fn step_with_audio(
        &mut self,
        dt: f32,
        params: &EffectParams,
        _spectrum: &AudioSpectrum,
        out: &mut [RgbColor],
    ) {
        self.step(dt, params, out);
    }
}
