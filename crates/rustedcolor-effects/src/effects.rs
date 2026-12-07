use rustedcolor_core::RgbColor;
use rand::Rng;

use crate::effect::{EffectCategory, EffectParams, RgbEffect};
use crate::effects_extra;
use crate::effects_special;

#[derive(Copy, Clone, Debug)]
pub struct EffectDescriptor {
    pub class_name: &'static str,
    pub display_name: &'static str,
    pub category: EffectCategory,
}

pub fn available_effects() -> &'static [EffectDescriptor] {
    &[
        EffectDescriptor { class_name: "RainbowWave", display_name: "Rainbow Wave", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "SpectrumCycling", display_name: "Spectrum Cycling", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "ColorWheel", display_name: "Color Wheel", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "CustomGradientWave", display_name: "Custom Gradient Wave", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "Hypnotoad", display_name: "Hypnotoad", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "Breathing", display_name: "Breathing", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "BreathingCircle", display_name: "Breathing Circle", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Comet", display_name: "Comet", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Marquee", display_name: "Marquee", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "RandomMarquee", display_name: "Random Marquee", category: EffectCategory::Random },
        EffectDescriptor { class_name: "Visor", display_name: "Visor", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Fill", display_name: "Fill", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Stack", display_name: "Stack", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "SparkleFade", display_name: "Sparkle Fade", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "CrossingBeams", display_name: "Crossing Beams", category: EffectCategory::Beams },
        EffectDescriptor { class_name: "RotatingBeam", display_name: "Rotating Beam", category: EffectCategory::Beams },
        EffectDescriptor { class_name: "Lightning", display_name: "Lightning", category: EffectCategory::Random },
        EffectDescriptor { class_name: "Bloom", display_name: "Bloom", category: EffectCategory::Random },
        EffectDescriptor { class_name: "StarryNight", display_name: "Starry Night", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Rain", display_name: "Rain", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Wavy", display_name: "Wavy", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "SmoothBlink", display_name: "Smooth Blink", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Sunrise", display_name: "Sunrise", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Sequence", display_name: "Sequence", category: EffectCategory::Advanced },
        // Extra visual effects
        EffectDescriptor { class_name: "BouncingBall", display_name: "Bouncing Ball", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Bubbles", display_name: "Bubbles", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Clock", display_name: "Clock", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "DoubleRotatingRainbow", display_name: "Double Rotating Rainbow", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "RadialRainbow", display_name: "Radial Rainbow", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "RotatingRainbow", display_name: "Rotating Rainbow", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "NoiseMap", display_name: "Noise Map", category: EffectCategory::Rainbow },
        EffectDescriptor { class_name: "GradientWave", display_name: "Gradient Wave", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "MovingPanes", display_name: "Moving Panes", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "Policing", display_name: "Policing", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Swap", display_name: "Swap", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "MotionPoint", display_name: "Motion Point", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "MotionPoints", display_name: "Motion Points", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Mosaic", display_name: "Mosaic", category: EffectCategory::Simple },
        EffectDescriptor { class_name: "Spiral", display_name: "Spiral", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "SwirlCircles", display_name: "Swirl Circles", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "ZigZag", display_name: "ZigZag", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "RandomSpin", display_name: "Random Spin", category: EffectCategory::Random },
        // Audio-reactive effects (PipeWire/PulseAudio loopback FFT)
        EffectDescriptor { class_name: "AudioVUMeter", display_name: "Audio VU Meter", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "AudioSync", display_name: "Audio Sync", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "AudioVisualizer", display_name: "Audio Visualizer", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "AudioParty", display_name: "Audio Party", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "AudioSine", display_name: "Audio Sine", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "SwirlCirclesAudio", display_name: "Swirl Circles Audio", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "AudioBubbles", display_name: "Audio Bubbles", category: EffectCategory::Audio },
        EffectDescriptor { class_name: "AudioStar", display_name: "Audio Star", category: EffectCategory::Audio },
        // Special & remaining Advanced effects
        EffectDescriptor { class_name: "Layers", display_name: "Layers", category: EffectCategory::Special },
        EffectDescriptor { class_name: "Ambient", display_name: "Ambient (Screen Mirror)", category: EffectCategory::Special },
        EffectDescriptor { class_name: "Mask", display_name: "Mask", category: EffectCategory::Special },
        EffectDescriptor { class_name: "GifPlayer", display_name: "GIF Player", category: EffectCategory::Special },
        EffectDescriptor { class_name: "CustomBlink", display_name: "Custom Blink", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "CustomMarquee", display_name: "Custom Marquee", category: EffectCategory::Advanced },
        EffectDescriptor { class_name: "FractalMotion", display_name: "Fractal Motion", category: EffectCategory::Advanced },
    ]
}

pub fn create_effect(class_name: &str) -> Option<Box<dyn RgbEffect>> {
    Some(match class_name {
        "RainbowWave" => Box::new(RainbowWave::default()),
        "SpectrumCycling" => Box::new(SpectrumCycling::default()),
        "ColorWheel" => Box::new(ColorWheel::default()),
        "CustomGradientWave" => Box::new(CustomGradientWave::default()),
        "Hypnotoad" => Box::new(Hypnotoad::default()),
        "Breathing" => Box::new(Breathing::default()),
        "BreathingCircle" => Box::new(BreathingCircle::default()),
        "Comet" => Box::new(Comet::default()),
        "Marquee" => Box::new(Marquee::default()),
        "RandomMarquee" => Box::new(RandomMarquee::default()),
        "Visor" => Box::new(Visor::default()),
        "Fill" => Box::new(Fill::default()),
        "Stack" => Box::new(Stack::default()),
        "SparkleFade" => Box::new(SparkleFade::default()),
        "CrossingBeams" => Box::new(CrossingBeams::default()),
        "RotatingBeam" => Box::new(RotatingBeam::default()),
        "Lightning" => Box::new(Lightning::default()),
        "Bloom" => Box::new(Bloom::default()),
        "StarryNight" => Box::new(StarryNight::default()),
        "Rain" => Box::new(Rain::default()),
        "Wavy" => Box::new(Wavy::default()),
        "SmoothBlink" => Box::new(SmoothBlink::default()),
        "Sunrise" => Box::new(Sunrise::default()),
        "Sequence" => Box::new(Sequence::default()),
        "BouncingBall" => Box::new(effects_extra::BouncingBall::default()),
        "Bubbles" => Box::new(effects_extra::Bubbles::default()),
        "Clock" => Box::new(effects_extra::Clock),
        "DoubleRotatingRainbow" => Box::new(effects_extra::DoubleRotatingRainbow::default()),
        "RadialRainbow" => Box::new(effects_extra::RadialRainbow::default()),
        "RotatingRainbow" => Box::new(effects_extra::RotatingRainbow::default()),
        "NoiseMap" => Box::new(effects_extra::NoiseMap::default()),
        "GradientWave" => Box::new(effects_extra::GradientWave::default()),
        "MovingPanes" => Box::new(effects_extra::MovingPanes::default()),
        "Policing" => Box::new(effects_extra::Policing::default()),
        "Swap" => Box::new(effects_extra::Swap::default()),
        "MotionPoint" => Box::new(effects_extra::MotionPoint::default()),
        "MotionPoints" => Box::new(effects_extra::MotionPoints::default()),
        "Mosaic" => Box::new(effects_extra::Mosaic::default()),
        "Spiral" => Box::new(effects_extra::Spiral::default()),
        "SwirlCircles" => Box::new(effects_extra::SwirlCircles::default()),
        "ZigZag" => Box::new(effects_extra::ZigZag::default()),
        "RandomSpin" => Box::new(effects_extra::RandomSpin::default()),
        "AudioVUMeter" => Box::new(effects_extra::AudioVUMeter),
        "AudioSync" => Box::new(effects_extra::AudioSync::default()),
        "AudioVisualizer" => Box::new(effects_extra::AudioVisualizer),
        "AudioParty" => Box::new(effects_extra::AudioParty::default()),
        "AudioSine" => Box::new(effects_extra::AudioSine::default()),
        "SwirlCirclesAudio" => Box::new(effects_extra::SwirlCirclesAudio::default()),
        "AudioBubbles" => Box::new(effects_special::AudioBubbles::default()),
        "AudioStar" => Box::new(effects_special::AudioStar::default()),
        "Layers" => Box::new(effects_special::Layers::default()),
        "Ambient" => Box::new(effects_special::Ambient::default()),
        "Mask" => Box::new(effects_special::Mask),
        "GifPlayer" => Box::new(effects_special::GifPlayer::default()),
        "CustomBlink" => Box::new(effects_special::CustomBlink::default()),
        "CustomMarquee" => Box::new(effects_special::CustomMarquee::default()),
        "FractalMotion" => Box::new(effects_special::FractalMotion::default()),
        _ => return None,
    })
}

#[derive(Default)]
struct RainbowWave { phase: f32 }
impl RgbEffect for RainbowWave {
    fn class_name(&self) -> &'static str { "RainbowWave" }
    fn display_name(&self) -> &'static str { "Rainbow Wave" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn slider2_label(&self) -> Option<&'static str> { Some("Frequency") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * params.speed as f32 * 2.5).rem_euclid(360.0);
        let freq = (params.slider2_val.max(1) as f32) / 25.0;
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let hue = (self.phase + (i as f32 / n) * 360.0 * freq).rem_euclid(360.0);
            *c = RgbColor::from_hsv(hue, 1.0, 1.0);
        }
    }
}

#[derive(Default)]
struct SpectrumCycling { hue: f32 }
impl RgbEffect for SpectrumCycling {
    fn class_name(&self) -> &'static str { "SpectrumCycling" }
    fn display_name(&self) -> &'static str { "Spectrum Cycling" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.hue = (self.hue + dt * params.speed as f32 * 1.5).rem_euclid(360.0);
        out.fill(RgbColor::from_hsv(self.hue, 1.0, 1.0));
    }
}

#[derive(Default)]
struct ColorWheel { angle: f32 }
impl RgbEffect for ColorWheel {
    fn class_name(&self) -> &'static str { "ColorWheel" }
    fn display_name(&self) -> &'static str { "Color Wheel" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.angle = (self.angle + dt * params.speed as f32 * 2.0).rem_euclid(360.0);
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let frac = i as f32 / n;
            let hue = (self.angle + frac * 360.0).rem_euclid(360.0);
            *c = RgbColor::from_hsv(hue, 1.0, 1.0);
        }
    }
}

#[derive(Default)]
struct CustomGradientWave { phase: f32 }
impl RgbEffect for CustomGradientWave {
    fn class_name(&self) -> &'static str { "CustomGradientWave" }
    fn display_name(&self) -> &'static str { "Custom Gradient Wave" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn slider2_label(&self) -> Option<&'static str> { Some("Spread") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.phase = (self.phase + dt * params.speed as f32 * 0.01).rem_euclid(1.0);
        let spread = (params.slider2_val.max(5) as f32) / 50.0;
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let t = (self.phase + (i as f32 / n) * spread).rem_euclid(1.0);
            *c = params.palette_color(t, self.phase * 10.0);
        }
    }
}

#[derive(Default)]
struct Hypnotoad { t: f32 }
impl RgbEffect for Hypnotoad {
    fn class_name(&self) -> &'static str { "Hypnotoad" }
    fn display_name(&self) -> &'static str { "Hypnotoad" }
    fn category(&self) -> EffectCategory { EffectCategory::Rainbow }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.08;
        let mid = out.len() as f32 / 2.0;
        for (i, c) in out.iter_mut().enumerate() {
            let dist = (i as f32 - mid).abs();
            let hue = (dist * 24.0 - self.t * 90.0).rem_euclid(360.0);
            *c = RgbColor::from_hsv(hue, 1.0, 1.0);
        }
    }
}

#[derive(Default)]
struct Breathing { phase: f32, color_idx: usize }
impl RgbEffect for Breathing {
    fn class_name(&self) -> &'static str { "Breathing" }
    fn display_name(&self) -> &'static str { "Breathing" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let prev = self.phase;
        self.phase = (self.phase + dt * params.speed as f32 * 0.06) % std::f32::consts::TAU;
        if self.phase < prev {
            self.color_idx = self.color_idx.wrapping_add(1);
        }
        let intensity = (self.phase.sin() * 0.5 + 0.5).powf(1.5);
        let base = if params.random_colors || params.user_colors.is_empty() {
            RgbColor::from_hsv((self.color_idx as f32 * 67.0) % 360.0, 1.0, 1.0)
        } else {
            params.user_colors[self.color_idx % params.user_colors.len()]
        };
        out.fill(base.scale(intensity));
    }
}

#[derive(Default)]
struct BreathingCircle { phase: f32, color_idx: usize }
impl RgbEffect for BreathingCircle {
    fn class_name(&self) -> &'static str { "BreathingCircle" }
    fn display_name(&self) -> &'static str { "Breathing Circle" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let prev = self.phase;
        self.phase = (self.phase + dt * params.speed as f32 * 0.06) % std::f32::consts::TAU;
        if self.phase < prev {
            self.color_idx = self.color_idx.wrapping_add(1);
        }
        let breathe = self.phase.sin() * 0.5 + 0.5;
        let base = if params.random_colors || params.user_colors.is_empty() {
            RgbColor::from_hsv((self.color_idx as f32 * 67.0) % 360.0, 1.0, 1.0)
        } else {
            params.user_colors[self.color_idx % params.user_colors.len()]
        };
        let n = out.len().max(1) as f32;
        let mid = (n - 1.0) * 0.5;
        let max_r = (n * 0.5).max(1.0);
        let ring_radius = breathe * max_r;
        let ring_width = (max_r * 0.35).max(1.2);
        for (i, c) in out.iter_mut().enumerate() {
            let dist = (i as f32 - mid).abs();
            let k = (1.0 - (dist - ring_radius).abs() / ring_width).clamp(0.0, 1.0);
            *c = base.scale(k * (0.25 + 0.75 * breathe));
        }
    }
}

#[derive(Default)]
struct Comet { pos: f32 }
impl RgbEffect for Comet {
    fn class_name(&self) -> &'static str { "Comet" }
    fn display_name(&self) -> &'static str { "Comet" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn slider2_label(&self) -> Option<&'static str> { Some("Comet Size") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let n = out.len().max(1) as f32;
        self.pos = (self.pos + dt * params.speed as f32 * 0.35).rem_euclid(n);
        let tail = ((params.slider2_val.max(5) as f32) / 100.0 * n).max(1.0);
        let base = params.primary_color(self.pos);
        for (i, c) in out.iter_mut().enumerate() {
            let d = (self.pos - i as f32).rem_euclid(n);
            let k = (1.0 - d / tail).clamp(0.0, 1.0);
            *c = base.scale(k * k);
        }
    }
}

#[derive(Default)]
struct Marquee { offset: f32 }
impl RgbEffect for Marquee {
    fn class_name(&self) -> &'static str { "Marquee" }
    fn display_name(&self) -> &'static str { "Marquee" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn slider2_label(&self) -> Option<&'static str> { Some("Spacing") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.offset += dt * params.speed as f32 * 0.25;
        let spacing = ((params.slider2_val / 15).max(2)) as usize;
        let shift = self.offset as usize;
        let base = params.primary_color(self.offset);
        for (i, c) in out.iter_mut().enumerate() {
            *c = if (i + shift) % spacing == 0 { base } else { RgbColor::BLACK };
        }
    }
}

struct RandomMarquee {
    offset: f32,
    last_shift: usize,
    current_color: RgbColor,
}
impl Default for RandomMarquee {
    fn default() -> Self {
        Self {
            offset: 0.0,
            last_shift: usize::MAX,
            current_color: RgbColor::MAGENTA,
        }
    }
}
impl RgbEffect for RandomMarquee {
    fn class_name(&self) -> &'static str { "RandomMarquee" }
    fn display_name(&self) -> &'static str { "Random Marquee" }
    fn category(&self) -> EffectCategory { EffectCategory::Random }
    fn slider2_label(&self) -> Option<&'static str> { Some("Spacing") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.offset += dt * params.speed as f32 * 0.25;
        let spacing = ((params.slider2_val / 15).max(2)) as usize;
        let shift = self.offset as usize;
        if shift != self.last_shift {
            self.last_shift = shift;
            let mut rng = rand::thread_rng();
            self.current_color = if params.random_colors || params.user_colors.is_empty() {
                RgbColor::from_hsv(rng.gen_range(0.0..360.0), 1.0, 1.0)
            } else {
                params.palette_color(rng.r#gen(), self.offset)
            };
        }
        for (i, c) in out.iter_mut().enumerate() {
            *c = if (i + shift) % spacing == 0 { self.current_color } else { RgbColor::BLACK };
        }
    }
}

#[derive(Default)]
struct Visor { t: f32 }
impl RgbEffect for Visor {
    fn class_name(&self) -> &'static str { "Visor" }
    fn display_name(&self) -> &'static str { "Visor" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn slider2_label(&self) -> Option<&'static str> { Some("Width") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.08;
        let n = out.len().max(1) as f32;
        let head = (self.t.sin() * 0.5 + 0.5) * (n - 1.0).max(0.0);
        let width = ((params.slider2_val.max(5) as f32) / 100.0 * n * 0.4).max(1.0);
        let c1 = params.primary_color(self.t);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        for (i, c) in out.iter_mut().enumerate() {
            let d = (i as f32 - head).abs();
            let k = (1.0 - d / width).clamp(0.0, 1.0);
            *c = c2.lerp(c1, k);
        }
    }
}

#[derive(Default)]
struct Fill { progress: f32 }
impl RgbEffect for Fill {
    fn class_name(&self) -> &'static str { "Fill" }
    fn display_name(&self) -> &'static str { "Fill" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.progress = (self.progress + dt * params.speed as f32 * 0.015).rem_euclid(1.0);
        let n = out.len().max(1) as f32;
        let lit = self.progress * n;
        let col = params.primary_color(self.progress * 10.0);
        for (i, c) in out.iter_mut().enumerate() {
            *c = if (i as f32) < lit { col } else { RgbColor::BLACK };
        }
    }
}

#[derive(Default)]
struct Stack { progress: f32 }
impl RgbEffect for Stack {
    fn class_name(&self) -> &'static str { "Stack" }
    fn display_name(&self) -> &'static str { "Stack" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.progress = (self.progress + dt * params.speed as f32 * 0.02).rem_euclid(1.0);
        let n = out.len().max(1);
        let stacked = ((self.progress * n as f32) as usize).min(n);
        let col = params.primary_color(self.progress * 5.0);
        for (i, c) in out.iter_mut().enumerate() {
            *c = if i >= n.saturating_sub(stacked) { col } else { RgbColor::BLACK };
        }
    }
}

#[derive(Default)]
struct SparkleFade { levels: Vec<f32>, colors: Vec<RgbColor> }
impl RgbEffect for SparkleFade {
    fn class_name(&self) -> &'static str { "SparkleFade" }
    fn display_name(&self) -> &'static str { "Sparkle Fade" }
    fn category(&self) -> EffectCategory { EffectCategory::Simple }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        if self.levels.len() != out.len() {
            self.levels.resize(out.len(), 0.0);
            self.colors.resize(out.len(), RgbColor::WHITE);
        }
        let mut rng = rand::thread_rng();
        let decay = dt * (params.speed.max(5) as f32) * 0.03;
        for i in 0..out.len() {
            self.levels[i] = (self.levels[i] - decay).max(0.0);
            if self.levels[i] == 0.0 && rng.gen_bool((dt * 1.5).clamp(0.0, 0.5) as f64) {
                self.levels[i] = 1.0;
                self.colors[i] = params.palette_color(rng.r#gen(), 0.0);
            }
            out[i] = self.colors[i].scale(self.levels[i]);
        }
    }
}

#[derive(Default)]
struct CrossingBeams { t: f32 }
impl RgbEffect for CrossingBeams {
    fn class_name(&self) -> &'static str { "CrossingBeams" }
    fn display_name(&self) -> &'static str { "Crossing Beams" }
    fn category(&self) -> EffectCategory { EffectCategory::Beams }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.06;
        let n = out.len().max(1) as f32;
        let p1 = (self.t.sin() * 0.5 + 0.5) * n;
        let p2 = ((self.t * 1.37).cos() * 0.5 + 0.5) * n;
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::CYAN);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::MAGENTA);
        for (i, c) in out.iter_mut().enumerate() {
            let k1 = (1.0 - (i as f32 - p1).abs() / (n * 0.25).max(1.0)).clamp(0.0, 1.0);
            let k2 = (1.0 - (i as f32 - p2).abs() / (n * 0.25).max(1.0)).clamp(0.0, 1.0);
            *c = RgbColor::from_rgb(
                ((c1.r() as f32 * k1 + c2.r() as f32 * k2).min(255.0)) as u8,
                ((c1.g() as f32 * k1 + c2.g() as f32 * k2).min(255.0)) as u8,
                ((c1.b() as f32 * k1 + c2.b() as f32 * k2).min(255.0)) as u8,
            );
        }
    }
}

#[derive(Default)]
struct RotatingBeam { angle: f32 }
impl RgbEffect for RotatingBeam {
    fn class_name(&self) -> &'static str { "RotatingBeam" }
    fn display_name(&self) -> &'static str { "Rotating Beam" }
    fn category(&self) -> EffectCategory { EffectCategory::Beams }
    fn slider2_label(&self) -> Option<&'static str> { Some("Glow") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.angle += dt * params.speed as f32 * 0.09;
        let n = out.len().max(1) as f32;
        let center = (self.angle.sin() * 0.5 + 0.5) * (n - 1.0).max(0.0);
        let glow = (params.slider2_val.max(5) as f32 / 100.0 * n * 0.5).max(1.0);
        let col = params.primary_color(self.angle);
        for (i, c) in out.iter_mut().enumerate() {
            let k = (1.0 - (i as f32 - center).abs() / glow).clamp(0.0, 1.0);
            *c = col.scale(k);
        }
    }
}

#[derive(Default)]
struct Lightning { flash: f32 }
impl RgbEffect for Lightning {
    fn class_name(&self) -> &'static str { "Lightning" }
    fn display_name(&self) -> &'static str { "Lightning" }
    fn category(&self) -> EffectCategory { EffectCategory::Random }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let mut rng = rand::thread_rng();
        self.flash = (self.flash - dt * 5.0).max(0.0);
        if self.flash < 0.05 && rng.gen_bool((dt * params.speed as f32 * 0.04).clamp(0.0, 0.5) as f64) {
            self.flash = 1.0;
        }
        let col = params.user_colors.first().copied().unwrap_or(RgbColor::from_rgb(200, 220, 255));
        out.fill(col.scale(self.flash));
    }
}

#[derive(Default)]
struct Bloom { hues: Vec<f32>, speeds: Vec<f32> }
impl RgbEffect for Bloom {
    fn class_name(&self) -> &'static str { "Bloom" }
    fn display_name(&self) -> &'static str { "Bloom" }
    fn category(&self) -> EffectCategory { EffectCategory::Random }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        let mut rng = rand::thread_rng();
        if self.hues.len() != out.len() {
            self.hues = (0..out.len()).map(|_| rng.gen_range(0.0..360.0)).collect();
            self.speeds = (0..out.len()).map(|_| rng.gen_range(0.5..2.0)).collect();
        }
        for i in 0..out.len() {
            self.hues[i] = (self.hues[i] + dt * params.speed as f32 * self.speeds[i]).rem_euclid(360.0);
            out[i] = RgbColor::from_hsv(self.hues[i], 0.9, 1.0);
        }
    }
}

#[derive(Default)]
struct StarryNight { stars: Vec<f32>, colors: Vec<RgbColor> }
impl RgbEffect for StarryNight {
    fn class_name(&self) -> &'static str { "StarryNight" }
    fn display_name(&self) -> &'static str { "Starry Night" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn slider2_label(&self) -> Option<&'static str> { Some("Star Density") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        if self.stars.len() != out.len() {
            self.stars.resize(out.len(), 0.0);
            self.colors.resize(out.len(), RgbColor::WHITE);
        }
        let mut rng = rand::thread_rng();
        let prob = (dt * (params.slider2_val.max(5) as f32) * 0.05).clamp(0.0, 0.4) as f64;
        for i in 0..out.len() {
            self.stars[i] = (self.stars[i] - dt * (params.speed.max(5) as f32) * 0.025).max(0.0);
            if self.stars[i] == 0.0 && rng.gen_bool(prob) {
                self.stars[i] = 1.0;
                self.colors[i] = params.palette_color(rng.r#gen(), 0.0);
            }
            out[i] = self.colors[i].scale(self.stars[i]);
        }
    }
}

#[derive(Default)]
struct Rain { drops: Vec<(f32, RgbColor)> }
impl RgbEffect for Rain {
    fn class_name(&self) -> &'static str { "Rain" }
    fn display_name(&self) -> &'static str { "Rain" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn slider2_label(&self) -> Option<&'static str> { Some("Drops") }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        out.fill(RgbColor::BLACK);
        let n = out.len().max(1) as f32;
        let max_drops = ((params.slider2_val / 10).max(1)) as usize;
        let mut rng = rand::thread_rng();
        if self.drops.len() < max_drops && rng.gen_bool(0.15) {
            self.drops.push((0.0, params.palette_color(rng.r#gen(), 0.0)));
        }
        for (pos, col) in &mut self.drops {
            *pos += dt * params.speed as f32 * 0.3;
            let idx = *pos as usize;
            if idx < out.len() {
                out[idx] = *col;
                if idx > 0 {
                    out[idx - 1] = col.scale(0.4);
                }
            }
        }
        self.drops.retain(|(pos, _)| *pos < n);
    }
}

#[derive(Default)]
struct Wavy { t: f32 }
impl RgbEffect for Wavy {
    fn class_name(&self) -> &'static str { "Wavy" }
    fn display_name(&self) -> &'static str { "Wavy" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.08;
        let n = out.len().max(1) as f32;
        for (i, c) in out.iter_mut().enumerate() {
            let v = ((i as f32 / n) * std::f32::consts::TAU * 2.0 + self.t).sin() * 0.5 + 0.5;
            *c = params.palette_color(v, self.t);
        }
    }
}

#[derive(Default)]
struct SmoothBlink { t: f32 }
impl RgbEffect for SmoothBlink {
    fn class_name(&self) -> &'static str { "SmoothBlink" }
    fn display_name(&self) -> &'static str { "Smooth Blink" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t += dt * params.speed as f32 * 0.08;
        let v = (self.t.sin().max(0.0)).powf(2.0);
        let c1 = params.user_colors.first().copied().unwrap_or(RgbColor::RED);
        let c2 = params.user_colors.get(1).copied().unwrap_or(RgbColor::BLACK);
        out.fill(c2.lerp(c1, v));
    }
}

#[derive(Default)]
struct Sunrise { t: f32 }
impl RgbEffect for Sunrise {
    fn class_name(&self) -> &'static str { "Sunrise" }
    fn display_name(&self) -> &'static str { "Sunrise" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t = (self.t + dt * params.speed as f32 * 0.015).rem_euclid(1.0);
        let mid = out.len() as f32 / 2.0;
        let radius = self.t * mid.max(1.0);
        let sun = RgbColor::from_rgb(255, 190, 40);
        let sky = RgbColor::from_rgb(180, 30, 10);
        for (i, c) in out.iter_mut().enumerate() {
            let d = (i as f32 - mid).abs();
            let k = (1.0 - d / radius.max(0.1)).clamp(0.0, 1.0);
            *c = RgbColor::BLACK.lerp(sky, (k * 1.5).min(1.0)).lerp(sun, (k * k).min(1.0));
        }
    }
}

#[derive(Default)]
struct Sequence { t: f32 }
impl RgbEffect for Sequence {
    fn class_name(&self) -> &'static str { "Sequence" }
    fn display_name(&self) -> &'static str { "Sequence" }
    fn category(&self) -> EffectCategory { EffectCategory::Advanced }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        self.t = (self.t + dt * params.speed as f32 * 0.01).rem_euclid(1.0);
        out.fill(params.palette_color(self.t, self.t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_effects_instantiate_and_step() {
        let params = EffectParams::default();
        let mut buf = vec![RgbColor::BLACK; 16];
        for desc in available_effects() {
            let mut eff = create_effect(desc.class_name).expect("effect should instantiate");
            for _ in 0..5 {
                eff.step(0.05, &params, &mut buf);
            }
        }
    }

    #[test]
    fn breathing_circle_and_random_marquee_metadata_and_step() {
        let descs = available_effects();
        let bc = descs
            .iter()
            .find(|d| d.class_name == "BreathingCircle")
            .expect("BreathingCircle descriptor missing");
        assert_eq!(bc.display_name, "Breathing Circle");
        assert_eq!(bc.category, EffectCategory::Simple);

        let rm = descs
            .iter()
            .find(|d| d.class_name == "RandomMarquee")
            .expect("RandomMarquee descriptor missing");
        assert_eq!(rm.display_name, "Random Marquee");
        assert_eq!(rm.category, EffectCategory::Random);

        let gp = descs
            .iter()
            .find(|d| d.class_name == "GifPlayer")
            .expect("GifPlayer descriptor missing");
        assert_eq!(gp.display_name, "GIF Player");
        assert_eq!(gp.category, EffectCategory::Special);

        let params = EffectParams::default();
        let mut eff_bc = create_effect("BreathingCircle").unwrap();
        let mut buf_bc = vec![RgbColor::BLACK; 12];
        eff_bc.step(0.25, &params, &mut buf_bc);
        assert!(buf_bc.iter().any(|&c| c != RgbColor::BLACK));

        let mut eff_rm = create_effect("RandomMarquee").unwrap();
        let mut buf_rm = vec![RgbColor::BLACK; 12];
        eff_rm.step(0.1, &params, &mut buf_rm);
        assert!(buf_rm.iter().any(|&c| c != RgbColor::BLACK));
        assert!(buf_rm.iter().any(|&c| c == RgbColor::BLACK));
    }
}
