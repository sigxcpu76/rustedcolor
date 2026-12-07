use rustedcolor_core::RgbColor;
use rand::Rng;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::audio::AudioSpectrum;
use crate::effect::{EffectCategory, EffectParams, RgbEffect};

/// Blend modes matching `OpenRGBEffectsPlugin` `Layers` composer.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BlendMode {
    Screen,
    Multiply,
    Overlay,
    Lighten,
    Darken,
    Difference,
}

pub fn blend_color(a: RgbColor, b: RgbColor, mode: BlendMode) -> RgbColor {
    let ch = |x: u8, y: u8| -> u8 {
        let xf = x as f32 / 255.0;
        let yf = y as f32 / 255.0;
        let out = match mode {
            BlendMode::Screen => 1.0 - (1.0 - xf) * (1.0 - yf),
            BlendMode::Multiply => xf * yf,
            BlendMode::Overlay => {
                if xf < 0.5 { 2.0 * xf * yf } else { 1.0 - 2.0 * (1.0 - xf) * (1.0 - yf) }
            }
            BlendMode::Lighten => xf.max(yf),
            BlendMode::Darken => xf.min(yf),
            BlendMode::Difference => (xf - yf).abs(),
        };
        (out * 255.0).round().clamp(0.0, 255.0) as u8
    };
    RgbColor::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// Multi-layer effect compositor (composes base wave + sparkle overlay using Screen blend).
#[derive(Default)]
pub struct Layers {
    t: f32,
}
impl RgbEffect for Layers {
    fn class_name(&self) -> &'static str { "Layers" }
    fn display_name(&self) -> &'static str { "Layers" }
    fn category(&self) -> EffectCategory { EffectCategory::Special }
    fn slider2_label(&self) -> Option<&'static str> { Some("Blend Mode (0-5)") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.06;
        let mode = match params.slider2_val % 6 {
            0 => BlendMode::Screen,
            1 => BlendMode::Multiply,
            2 => BlendMode::Overlay,
            3 => BlendMode::Lighten,
            4 => BlendMode::Darken,
            _ => BlendMode::Difference,
        };
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let f = i as f32 / n;
            let layer_a = RgbColor::from_hsv((f * 360.0 + self.t * 40.0).rem_euclid(360.0), 1.0, 0.8);
            let pulse = ((f * std::f32::consts::TAU * 2.0 - self.t * 2.0).sin() * 0.5 + 0.5).powf(2.0);
            let layer_b = params.primary_color(self.t).scale(pulse);
            *c = blend_color(layer_a, layer_b, mode);
        }
    }
}

/// Ambient screen mirroring (Wayland `grim` / X11 `import` PPM sampler with temporal smoothing).
pub struct Ambient {
    last_capture: Option<Instant>,
    target: Vec<RgbColor>,
    current: Vec<RgbColor>,
}
impl Default for Ambient {
    fn default() -> Self {
        Self {
            last_capture: None,
            target: Vec::new(),
            current: Vec::new(),
        }
    }
}
impl RgbEffect for Ambient {
    fn class_name(&self) -> &'static str { "Ambient" }
    fn display_name(&self) -> &'static str { "Ambient" }
    fn category(&self) -> EffectCategory { EffectCategory::Special }
    fn slider2_label(&self) -> Option<&'static str> { Some("Smoothness") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        if self.target.len() != out.len() {
            self.target.resize(out.len(), RgbColor::BLACK);
            self.current.resize(out.len(), RgbColor::BLACK);
        }
        let now = Instant::now();
        let should_cap = self
            .last_capture
            .map(|t| now.saturating_duration_since(t) >= Duration::from_millis(120))
            .unwrap_or(true);
        if should_cap {
            self.last_capture = Some(now);
            if let Some(sampled) = capture_screen_strip(out.len()) {
                self.target = sampled;
            }
        }
        let smooth = (1.0 - (params.slider2_val.min(95) as f32 / 100.0)).max(0.05);
        let alpha = (dt * 20.0 * smooth).clamp(0.05, 1.0);
        for i in 0..out.len() {
            self.current[i] = self.current[i].lerp(self.target[i], alpha);
            out[i] = self.current[i];
        }
    }
}

fn capture_screen_strip(samples: usize) -> Option<Vec<RgbColor>> {
    if samples == 0 {
        return None;
    }
    // Try Wayland `grim -t ppm -s 0.05 -` first (fast tiny PPM)
    let out = Command::new("grim")
        .args(["-t", "ppm", "-s", "0.05", "-"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_ppm_horizontal_strip(&out.stdout, samples)
}

fn parse_ppm_horizontal_strip(data: &[u8], samples: usize) -> Option<Vec<RgbColor>> {
    // Parse binary P6 PPM header: P6 <width> <height> <maxval>\n<RGB...>
    if !data.starts_with(b"P6") {
        return None;
    }
    let mut i = 2usize;
    let mut tokens = Vec::new();
    while tokens.len() < 3 && i < data.len() {
        while i < data.len() && data[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < data.len() && data[i] == b'#' {
            while i < data.len() && data[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < data.len() && !data[i].is_ascii_whitespace() {
            i += 1;
        }
        tokens.push(std::str::from_utf8(&data[start..i]).ok()?.parse::<usize>().ok()?);
    }
    if tokens.len() < 3 || i + 1 >= data.len() {
        return None;
    }
    let (w, h) = (tokens[0], tokens[1]);
    let pixels = &data[i + 1..];
    if w == 0 || h == 0 || pixels.len() < w * h * 3 {
        return None;
    }
    let mut result = vec![RgbColor::BLACK; samples];
    for s in 0..samples {
        let x0 = (s * w) / samples;
        let x1 = (((s + 1) * w) / samples).max(x0 + 1).min(w);
        let (mut r_sum, mut g_sum, mut b_sum, mut count) = (0u64, 0u64, 0u64, 0u64);
        for y in (0..h).step_by(2) {
            for x in x0..x1 {
                let idx = (y * w + x) * 3;
                r_sum += pixels[idx] as u64;
                g_sum += pixels[idx + 1] as u64;
                b_sum += pixels[idx + 2] as u64;
                count += 1;
            }
        }
        if count > 0 {
            result[s] = RgbColor::from_rgb(
                (r_sum / count) as u8,
                (g_sum / count) as u8,
                (b_sum / count) as u8,
            );
        }
    }
    Some(result)
}

#[derive(Default)]
pub struct Mask;
impl RgbEffect for Mask {
    fn class_name(&self) -> &'static str { "Mask" }
    fn display_name(&self) -> &'static str { "Mask" }
    fn category(&self) -> EffectCategory { EffectCategory::Special }
    fn slider2_label(&self) -> Option<&'static str> { Some("Window Width %") }
    fn step(&mut self, _dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let n = out.len().max(1);
        let lit = ((params.slider2_val.min(100) as usize * n) / 100).max(1);
        let col = params.primary_color(0.0);
        for (i, c) in out.iter_mut().enumerate() {
            *c = if i < lit { col } else { RgbColor::BLACK };
        }
    }
}

#[derive(Default)]
pub struct CustomBlink { t: f32 }
impl RgbEffect for CustomBlink {
    fn class_name(&self) -> &'static str { "CustomBlink" }
    fn display_name(&self) -> &'static str { "Custom Blink" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.1;
        let on = (self.t as usize) % 2 == 0;
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::WHITE);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        out.fill(if on { c1 } else { c2 });
    }
}

#[derive(Default)]
pub struct CustomMarquee { offset: f32 }
impl RgbEffect for CustomMarquee {
    fn class_name(&self) -> &'static str { "CustomMarquee" }
    fn display_name(&self) -> &'static str { "Custom Marquee" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.offset += dt * params.speed as f32 * 0.25;
        let shift = self.offset as usize;
        let palette = if params.user_colors.is_empty() {
            &[RgbColor::RED, RgbColor::GREEN, RgbColor::BLUE][..]
        } else {
            &params.user_colors[..]
        };
        for (i, c) in out.iter_mut().enumerate() {
            *c = palette[(i + shift) % palette.len()];
        }
    }
}

#[derive(Default)]
pub struct FractalMotion { t: f32 }
impl RgbEffect for FractalMotion {
    fn class_name(&self) -> &'static str { "FractalMotion" }
    fn display_name(&self) -> &'static str { "Fractal Motion" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.05;
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let x = i as f32 / n;
            let mut v = 0.0f32;
            for oct in 1..=4 {
                let f = (1 << oct) as f32;
                v += (x * f * std::f32::consts::TAU + self.t * (oct as f32)).sin() / f;
            }
            *c = params.palette_color((v * 0.8 + 0.5).clamp(0.0, 1.0), self.t);
        }
    }
}

#[derive(Default)]
pub struct AudioBubbles { bubbles: Vec<(f32, f32, RgbColor)> }
impl RgbEffect for AudioBubbles {
    fn class_name(&self) -> &'static str { "AudioBubbles" }
    fn display_name(&self) -> &'static str { "Audio Bubbles" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) { out.fill(RgbColor::BLACK); }
    fn step_with_audio(&mut self, dt: f32, params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        let mut rng = rand::thread_rng();
        let n = out.len().max(1) as f32;
        if spec.bass > 0.35 && self.bubbles.len() < 8 {
            self.bubbles.push((rng.gen_range(0.0..n), 0.0, params.palette_color(rng.r#gen(), 0.0)));
        }
        out.fill(RgbColor::BLACK);
        for (center, radius, col) in &mut self.bubbles {
            *radius += dt * (8.0 + spec.amplitude * 25.0);
            for (i, c) in out.iter_mut().enumerate() {
                let d = ((i as f32 - *center).abs() - *radius).abs();
                if d < 1.5 {
                    *c = c.lerp(*col, (1.0 - d / 1.5).clamp(0.0, 1.0));
                }
            }
        }
        self.bubbles.retain(|(_, r, _)| *r < n * 0.65 + 2.0);
    }
}

#[derive(Default)]
pub struct AudioStar { phase: f32 }
impl RgbEffect for AudioStar {
    fn class_name(&self) -> &'static str { "AudioStar" }
    fn display_name(&self) -> &'static str { "Audio Star" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) { out.fill(RgbColor::BLACK); }
    fn step_with_audio(&mut self, dt: f32, _params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * 45.0).rem_euclid(360.0);
        let mid = out.len() as f32 / 2.0;
        let reach = (spec.amplitude * mid * 1.4).max(0.5);
        for (i, c) in out.iter_mut().enumerate() {
            let d = (i as f32 - mid).abs();
            let k = (1.0 - d / reach).clamp(0.0, 1.0);
            *c = RgbColor::from_hsv((self.phase + d * 15.0).rem_euclid(360.0), 1.0, k);
        }
    }
}
