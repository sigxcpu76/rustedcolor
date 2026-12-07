use rustedcolor_core::RgbColor;
use rand::Rng;

use crate::audio::AudioSpectrum;
use crate::effect::{EffectCategory, EffectParams, RgbEffect};

#[derive(Default)]
pub struct BouncingBall {
    pos: f32,
    vel: f32,
    hue: f32,
}
impl RgbEffect for BouncingBall {
    fn class_name(&self) -> &'static str { "BouncingBall" }
    fn display_name(&self) -> &'static str { "Bouncing Ball" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let n = out.len().max(1) as f32;
        if self.vel == 0.0 {
            self.vel = 12.0;
        }
        self.vel -= 28.0 * dt;
        self.pos += self.vel * dt * (params.speed as f32 / 50.0).max(0.2);
        if self.pos <= 0.0 {
            self.pos = 0.0;
            self.vel = self.vel.abs().max(14.0);
            self.hue = (self.hue + 45.0) % 360.0;
        } else if self.pos >= n - 1.0 {
            self.pos = n - 1.0;
            self.vel = -self.vel.abs();
        }
        let col = if params.random_colors {
            RgbColor::from_hsv(self.hue, 1.0, 1.0)
        } else {
            params.primary_color(self.hue)
        };
        for (i, c) in out.iter_mut().enumerate() {
            let k = (1.0 - (i as f32 - self.pos).abs() / 2.5).clamp(0.0, 1.0);
            *c = col.scale(k);
        }
    }
}

#[derive(Default)]
pub struct Bubbles {
    bubbles: Vec<(f32, f32, RgbColor)>, // (center, radius, color)
}
impl RgbEffect for Bubbles {
    fn class_name(&self) -> &'static str { "Bubbles" }
    fn display_name(&self) -> &'static str { "Bubbles" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let mut rng = rand::thread_rng();
        let n = out.len().max(1) as f32;
        if self.bubbles.len() < 5 && rng.gen_bool(0.1) {
            self.bubbles.push((
                rng.gen_range(0.0..n),
                0.0,
                params.palette_color(rng.r#gen(), 0.0),
            ));
        }
        out.fill(RgbColor::BLACK);
        for (center, radius, col) in &mut self.bubbles {
            *radius += dt * (params.speed as f32 * 0.15).max(1.0);
            for (i, c) in out.iter_mut().enumerate() {
                let ring = ((i as f32 - *center).abs() - *radius).abs();
                if ring < 1.2 {
                    let k = (1.0 - ring / 1.2).clamp(0.0, 1.0);
                    *c = c.lerp(*col, k);
                }
            }
        }
        self.bubbles.retain(|(_, r, _)| *r < n * 0.6 + 2.0);
    }
}

#[derive(Default)]
pub struct Clock;
impl RgbEffect for Clock {
    fn class_name(&self) -> &'static str { "Clock" }
    fn display_name(&self) -> &'static str { "Clock" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, _dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let s = (secs % 60) as f32 / 60.0;
        let m = ((secs / 60) % 60) as f32 / 60.0;
        let h = ((secs / 3600) % 12) as f32 / 12.0;
        let n = out.len().max(1) as f32;
        let c_h = params.user_colors.first().copied().unwrap_or(RgbColor::RED);
        let c_m = params.user_colors.get(1).copied().unwrap_or(RgbColor::GREEN);
        let c_s = params.user_colors.get(2).copied().unwrap_or(RgbColor::BLUE);
        out.fill(RgbColor::BLACK);
        let idx_h = ((h * n) as usize).min(out.len().saturating_sub(1));
        let idx_m = ((m * n) as usize).min(out.len().saturating_sub(1));
        let idx_s = ((s * n) as usize).min(out.len().saturating_sub(1));
        if !out.is_empty() {
            out[idx_h] = c_h;
            out[idx_m] = c_m;
            out[idx_s] = c_s;
        }
    }
}

#[derive(Default)]
pub struct DoubleRotatingRainbow { phase: f32 }
impl RgbEffect for DoubleRotatingRainbow {
    fn class_name(&self) -> &'static str { "DoubleRotatingRainbow" }
    fn display_name(&self) -> &'static str { "Double Rotating Rainbow" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * params.speed as f32 * 2.5).rem_euclid(360.0);
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let f = i as f32 / n;
            let hue = (self.phase + (f * 2.0).sin() * 180.0 + f * 360.0).rem_euclid(360.0);
            *c = RgbColor::from_hsv(hue, 1.0, 1.0);
        }
    }
}

#[derive(Default)]
pub struct RadialRainbow { phase: f32 }
impl RgbEffect for RadialRainbow {
    fn class_name(&self) -> &'static str { "RadialRainbow" }
    fn display_name(&self) -> &'static str { "Radial Rainbow" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn slider2_label(&self) -> Option<&'static str> { Some("Frequency") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * params.speed as f32 * 2.5).rem_euclid(360.0);
        let mid = out.len() as f32 / 2.0;
        let freq = (params.slider2_val.max(5) as f32) / 20.0;
        for (i, c) in out.iter_mut().enumerate() {
            let dist = (i as f32 - mid).abs() / mid.max(1.0);
            let hue = (dist * 360.0 * freq - self.phase).rem_euclid(360.0);
            *c = RgbColor::from_hsv(hue, 1.0, 1.0);
        }
    }
}

#[derive(Default)]
pub struct RotatingRainbow { phase: f32 }
impl RgbEffect for RotatingRainbow {
    fn class_name(&self) -> &'static str { "RotatingRainbow" }
    fn display_name(&self) -> &'static str { "Rotating Rainbow" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * params.speed as f32 * 2.0).rem_euclid(360.0);
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let hue = (self.phase + (i as f32 / n) * 180.0).rem_euclid(360.0);
            *c = RgbColor::from_hsv(hue, 1.0, 1.0);
        }
    }
}

#[derive(Default)]
pub struct NoiseMap { t: f32 }
impl RgbEffect for NoiseMap {
    fn class_name(&self) -> &'static str { "NoiseMap" }
    fn display_name(&self) -> &'static str { "Noise Map" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.05;
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let x = i as f32 / n * 6.0;
            let v = ((x + self.t).sin() * 0.5
                + (x * 2.3 - self.t * 1.4).cos() * 0.3
                + (x * 4.7 + self.t * 0.7).sin() * 0.2)
                * 0.5
                + 0.5;
            *c = params.palette_color(v, self.t);
        }
    }
}

#[derive(Default)]
pub struct GradientWave { phase: f32 }
impl RgbEffect for GradientWave {
    fn class_name(&self) -> &'static str { "GradientWave" }
    fn display_name(&self) -> &'static str { "Gradient Wave" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * params.speed as f32 * 0.015).rem_euclid(1.0);
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let t = (self.phase + i as f32 / n).rem_euclid(1.0);
            *c = params.palette_color(t, self.phase);
        }
    }
}

#[derive(Default)]
pub struct MovingPanes { t: f32 }
impl RgbEffect for MovingPanes {
    fn class_name(&self) -> &'static str { "MovingPanes" }
    fn display_name(&self) -> &'static str { "Moving Panes" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn slider2_label(&self) -> Option<&'static str> { Some("Divisions") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.08;
        let divs = (params.slider2_val / 20).max(2) as usize;
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::RED);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::BLUE);
        let len = out.len().max(1);
        let shift = (self.t.sin() * 0.5 + 0.5) * len as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let pane = ((i + shift as usize) * divs / len) % 2;
            *c = if pane == 0 { c1 } else { c2 };
        }
    }
}

#[derive(Default)]
pub struct Policing { t: f32 }
impl RgbEffect for Policing {
    fn class_name(&self) -> &'static str { "Policing" }
    fn display_name(&self) -> &'static str { "Policing" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.12;
        let half = out.len() / 2;
        let flip = (self.t as usize) % 2 == 0;
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::RED);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::BLUE);
        for (i, c) in out.iter_mut().enumerate() {
            *c = if (i < half) == flip { c1 } else { c2 };
        }
    }
}

#[derive(Default)]
pub struct Swap { t: f32 }
impl RgbEffect for Swap {
    fn class_name(&self) -> &'static str { "Swap" }
    fn display_name(&self) -> &'static str { "Swap" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t = (self.t + dt * params.speed as f32 * 0.04).rem_euclid(2.0);
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::MAGENTA);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::CYAN);
        let k = if self.t < 1.0 { self.t } else { 2.0 - self.t };
        let half = out.len() / 2;
        for (i, c) in out.iter_mut().enumerate() {
            *c = if i < half { c1.lerp(c2, k) } else { c2.lerp(c1, k) };
        }
    }
}

#[derive(Default)]
pub struct MotionPoint { t: f32 }
impl RgbEffect for MotionPoint {
    fn class_name(&self) -> &'static str { "MotionPoint" }
    fn display_name(&self) -> &'static str { "Motion Point" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.08;
        let n = out.len().max(1) as f32;
        let p = (self.t.sin() * 0.5 + 0.5) * (n - 1.0).max(0.0);
        let col = params.primary_color(self.t);
        for (i, c) in out.iter_mut().enumerate() {
            let k = (1.0 - (i as f32 - p).abs() / 1.8).clamp(0.0, 1.0);
            *c = col.scale(k);
        }
    }
}

#[derive(Default)]
pub struct MotionPoints { t: f32 }
impl RgbEffect for MotionPoints {
    fn class_name(&self) -> &'static str { "MotionPoints" }
    fn display_name(&self) -> &'static str { "Motion Points" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn slider2_label(&self) -> Option<&'static str> { Some("Points") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.06;
        let count = ((params.slider2_val / 15).max(2)) as usize;
        let n = out.len().max(1) as f32;
        out.fill(RgbColor::BLACK);
        for p_idx in 0..count {
            let phase = self.t * (1.0 + p_idx as f32 * 0.23) + p_idx as f32 * 1.7;
            let pos = (phase.sin() * 0.5 + 0.5) * (n - 1.0).max(0.0);
            let col = params.palette_color(p_idx as f32 / count as f32, self.t);
            for (i, c) in out.iter_mut().enumerate() {
                let k = (1.0 - (i as f32 - pos).abs() / 1.5).clamp(0.0, 1.0);
                if k > 0.0 {
                    *c = c.lerp(col, k);
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Mosaic { timers: Vec<f32>, colors: Vec<RgbColor> }
impl RgbEffect for Mosaic {
    fn class_name(&self) -> &'static str { "Mosaic" }
    fn display_name(&self) -> &'static str { "Mosaic" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let mut rng = rand::thread_rng();
        if self.timers.len() != out.len() {
            self.timers = (0..out.len()).map(|_| rng.gen_range(0.0..1.0)).collect();
            self.colors = (0..out.len())
                .map(|_| params.palette_color(rng.r#gen(), 0.0))
                .collect();
        }
        for i in 0..out.len() {
            self.timers[i] -= dt * (params.speed as f32 * 0.04).max(0.2);
            if self.timers[i] <= 0.0 {
                self.timers[i] = rng.gen_range(0.4..1.5);
                self.colors[i] = params.palette_color(rng.r#gen(), 0.0);
            }
            out[i] = self.colors[i];
        }
    }
}

#[derive(Default)]
pub struct Spiral { t: f32 }
impl RgbEffect for Spiral {
    fn class_name(&self) -> &'static str { "Spiral" }
    fn display_name(&self) -> &'static str { "Spiral" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.1;
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let v = ((i as f32 / n * std::f32::consts::TAU * 3.0) - self.t).sin() * 0.5 + 0.5;
            *c = params.palette_color(v, self.t);
        }
    }
}

#[derive(Default)]
pub struct SwirlCircles { t: f32 }
impl RgbEffect for SwirlCircles {
    fn class_name(&self) -> &'static str { "SwirlCircles" }
    fn display_name(&self) -> &'static str { "Swirl Circles" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.09;
        let n = out.len().max(1) as f32;
        let p1 = (self.t.sin() * 0.5 + 0.5) * n;
        let p2 = ((-self.t).sin() * 0.5 + 0.5) * n;
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::MAGENTA);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::CYAN);
        for (i, c) in out.iter_mut().enumerate() {
            let k1 = (1.0 - (i as f32 - p1).abs() / (n * 0.35).max(1.0)).clamp(0.0, 1.0);
            let k2 = (1.0 - (i as f32 - p2).abs() / (n * 0.35).max(1.0)).clamp(0.0, 1.0);
            *c = RgbColor::BLACK.lerp(c1, k1).lerp(c2, k2);
        }
    }
}

#[derive(Default)]
pub struct ZigZag { pos: f32 }
impl RgbEffect for ZigZag {
    fn class_name(&self) -> &'static str { "ZigZag" }
    fn display_name(&self) -> &'static str { "ZigZag" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let n = out.len().max(1) as f32;
        self.pos = (self.pos + dt * params.speed as f32 * 0.25).rem_euclid(n * 2.0);
        let head = if self.pos < n { self.pos } else { n * 2.0 - self.pos };
        let col = params.primary_color(self.pos);
        for (i, c) in out.iter_mut().enumerate() {
            let k = (1.0 - (i as f32 - head).abs() / 3.0).clamp(0.0, 1.0);
            *c = col.scale(k);
        }
    }
}

#[derive(Default)]
pub struct RandomSpin { phase: f32, speed_mult: f32 }
impl RgbEffect for RandomSpin {
    fn class_name(&self) -> &'static str { "RandomSpin" }
    fn display_name(&self) -> &'static str { "Random Spin" }
    fn category(&self) -> EffectCategory { EffectCategory::Random }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let mut rng = rand::thread_rng();
        if self.speed_mult == 0.0 || rng.gen_bool(0.01) {
            self.speed_mult = rng.gen_range(-2.5..2.5);
        }
        self.phase = (self.phase + dt * params.speed as f32 * 0.02 * self.speed_mult).rem_euclid(1.0);
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            *c = params.palette_color((self.phase + i as f32 / n).rem_euclid(1.0), self.phase);
        }
    }
}

// --- Audio-reactive effects ---

pub trait AudioEffectHelper {
    fn step_audio(&mut self, dt: f32, params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]);
}

#[derive(Default)]
pub struct AudioVUMeter;
impl RgbEffect for AudioVUMeter {
    fn class_name(&self) -> &'static str { "AudioVUMeter" }
    fn display_name(&self) -> &'static str { "Audio VU Meter" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
    }
    fn step_with_audio(&mut self, _dt: f32, _params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        let n = out.len().max(1);
        let lit = (spec.amplitude * n as f32).round() as usize;
        for (i, c) in out.iter_mut().enumerate() {
            if i < lit {
                let frac = i as f32 / n as f32;
                let hue = (120.0 * (1.0 - frac)).clamp(0.0, 120.0); // green -> yellow -> red
                *c = RgbColor::from_hsv(hue, 1.0, 1.0);
            } else {
                *c = RgbColor::BLACK;
            }
        }
    }
}

#[derive(Default)]
pub struct AudioSync { history: Vec<RgbColor> }
impl RgbEffect for AudioSync {
    fn class_name(&self) -> &'static str { "AudioSync" }
    fn display_name(&self) -> &'static str { "Audio Sync" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
    }
    fn step_with_audio(&mut self, _dt: f32, _params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        if self.history.len() != out.len() {
            self.history.resize(out.len(), RgbColor::BLACK);
        }
        let mut peak_band = 0usize;
        let mut peak_val = 0.0f32;
        for (b, &v) in spec.bands.iter().enumerate() {
            if v > peak_val {
                peak_val = v;
                peak_band = b;
            }
        }
        let new_col = RgbColor::from_hsv((peak_band as f32 / 16.0) * 300.0, 1.0, peak_val.clamp(0.0, 1.0));
        if !self.history.is_empty() {
            self.history.rotate_right(1);
            self.history[0] = new_col;
        }
        out.copy_from_slice(&self.history);
    }
}

#[derive(Default)]
pub struct AudioVisualizer;
impl RgbEffect for AudioVisualizer {
    fn class_name(&self) -> &'static str { "AudioVisualizer" }
    fn display_name(&self) -> &'static str { "Audio Visualizer" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
    }
    fn step_with_audio(&mut self, _dt: f32, _params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        let n = out.len().max(1);
        for (i, c) in out.iter_mut().enumerate() {
            let band = (i * 16) / n;
            let amp = spec.bands[band.min(15)];
            let hue = (i as f32 / n as f32) * 300.0;
            *c = RgbColor::from_hsv(hue, 1.0, amp);
        }
    }
}

#[derive(Default)]
pub struct AudioParty { hue: f32 }
impl RgbEffect for AudioParty {
    fn class_name(&self) -> &'static str { "AudioParty" }
    fn display_name(&self) -> &'static str { "Audio Party" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
    }
    fn step_with_audio(&mut self, dt: f32, params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        if spec.bass > 0.45 {
            self.hue = (self.hue + 40.0 + dt * params.speed as f32) % 360.0;
        }
        let col = RgbColor::from_hsv(self.hue, 1.0, (0.15 + spec.amplitude * 0.85).clamp(0.0, 1.0));
        out.fill(col);
    }
}

#[derive(Default)]
pub struct AudioSine { phase: f32 }
impl RgbEffect for AudioSine {
    fn class_name(&self) -> &'static str { "AudioSine" }
    fn display_name(&self) -> &'static str { "Audio Sine" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
    }
    fn step_with_audio(&mut self, dt: f32, params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        self.phase += dt * (2.0 + spec.amplitude * 12.0);
        let n = out.len().max(1) as f32;
        let base = params.primary_color(self.phase);
        for (i, c) in out.iter_mut().enumerate() {
            let wave = ((i as f32 / n) * std::f32::consts::TAU * 2.0 + self.phase).sin() * 0.5 + 0.5;
            *c = base.scale((wave * spec.amplitude * 1.4).clamp(0.0, 1.0));
        }
    }
}

#[derive(Default)]
pub struct SwirlCirclesAudio { t: f32 }
impl RgbEffect for SwirlCirclesAudio {
    fn class_name(&self) -> &'static str { "SwirlCirclesAudio" }
    fn display_name(&self) -> &'static str { "Swirl Circles Audio" }
    fn category(&self) -> EffectCategory { EffectCategory::Audio }
    fn uses_audio(&self) -> bool { true }
    fn step(&mut self, _dt: f32, _params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
    }
    fn step_with_audio(&mut self, dt: f32, params: &EffectParams, spec: &AudioSpectrum, out: &mut [RgbColor]) {
        self.t += dt * (1.0 + spec.bass * 10.0);
        let n = out.len().max(1) as f32;
        let center = (self.t.sin() * 0.5 + 0.5) * n;
        let radius = (0.15 + spec.amplitude * 0.6) * n;
        let col = params.palette_color((self.t * 0.1).rem_euclid(1.0), self.t);
        for (i, c) in out.iter_mut().enumerate() {
            let k = (1.0 - (i as f32 - center).abs() / radius.max(1.0)).clamp(0.0, 1.0);
            *c = col.scale(k);
        }
    }
}
