use anyhow::Result;
use rustedcolor_core::RgbColor;
use rand::Rng;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use tracing::warn;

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

// Intentional omission: `Shaders` (`OpenRGBEffectsPlugin` `Effects/Shaders/Shaders.cpp`)
// Upstream compiles arbitrary user GLSL fragment shaders using an offscreen Qt/OpenGL
// `QOpenGLContext` + `QGLSLHighlighter` runtime. Pulling in `wgpu`/`naga`/`glutin`/EGL solely
// for headless CPU readback introduces heavy GPU/windowing dependencies and fails on headless
// systems without an EGL/GPU device. `Shaders` is therefore intentionally omitted from
// `available_effects()`; `legacy_import.rs` recognizes `"EffectClassName": "Shaders"`, logs a
// warning, and skips it gracefully without failing import.

#[derive(Clone, Debug)]
struct GifFrame {
    width: usize,
    height: usize,
    delay_secs: f32,
    pixels: Vec<RgbColor>,
}

/// Animated GIF player (`EffectClassName`: `"GifPlayer"` / `"GIFPlayer"`).
///
/// Decodes animated `.gif` frames from `params.gif_path` (caching `loaded_path` so frames are
/// only re-decoded when the path changes) and falls back to an animated palette gradient when
/// no file is loaded.
#[derive(Default)]
pub struct GifPlayer {
    loaded_path: Option<PathBuf>,
    loaded_from_bytes: bool,
    frames: Vec<GifFrame>,
    frame_idx: usize,
    elapsed_in_frame: f32,
    fallback_phase: f32,
    load_count: usize,
}

impl GifPlayer {
    /// Decode an animated GIF directly from an in-memory byte slice (useful for tests).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let frames = Self::decode_gif_reader(Cursor::new(bytes))?;
        Ok(Self {
            loaded_path: None,
            loaded_from_bytes: true,
            frames,
            frame_idx: 0,
            elapsed_in_frame: 0.0,
            fallback_phase: 0.0,
            load_count: 1,
        })
    }

    pub fn loaded_path(&self) -> Option<&Path> {
        self.loaded_path.as_deref()
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn current_frame_index(&self) -> usize {
        self.frame_idx
    }

    pub fn load_count(&self) -> usize {
        self.load_count
    }

    fn reload_if_needed(&mut self, desired_path: Option<&PathBuf>) {
        let same_path = match (&self.loaded_path, desired_path) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        };
        if same_path {
            return;
        }

        self.loaded_path = desired_path.cloned();
        self.loaded_from_bytes = false;
        self.frame_idx = 0;
        self.elapsed_in_frame = 0.0;
        self.frames.clear();

        if let Some(path) = desired_path {
            match std::fs::read(path).map_err(anyhow::Error::from).and_then(|bytes| {
                Self::decode_gif_reader(Cursor::new(bytes))
            }) {
                Ok(frames) => {
                    self.frames = frames;
                    self.load_count += 1;
                }
                Err(err) => {
                    warn!("GifPlayer failed to load {}: {err}", path.display());
                }
            }
        }
    }

    fn decode_gif_reader<R: std::io::Read>(reader: R) -> Result<Vec<GifFrame>> {
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = opts.read_info(reader)?;
        let canvas_w = (decoder.width() as usize).max(1);
        let canvas_h = (decoder.height() as usize).max(1);
        let mut canvas = vec![RgbColor::BLACK; canvas_w * canvas_h];
        let mut frames = Vec::new();

        while let Some(frame) = decoder.read_next_frame()? {
            let prev_canvas = if frame.dispose == gif::DisposalMethod::Previous {
                Some(canvas.clone())
            } else {
                None
            };

            let fw = frame.width as usize;
            let fh = frame.height as usize;
            let fx = frame.left as usize;
            let fy = frame.top as usize;
            let rgba = &frame.buffer;

            for y in 0..fh {
                let cy = fy + y;
                if cy >= canvas_h {
                    continue;
                }
                for x in 0..fw {
                    let cx = fx + x;
                    if cx >= canvas_w {
                        continue;
                    }
                    let idx = (y * fw + x) * 4;
                    if idx + 3 >= rgba.len() {
                        continue;
                    }
                    let a = rgba[idx + 3];
                    if a > 0 {
                        canvas[cy * canvas_w + cx] =
                            RgbColor::from_rgb(rgba[idx], rgba[idx + 1], rgba[idx + 2]);
                    }
                }
            }

            let delay_secs = if frame.delay == 0 {
                0.1
            } else {
                (frame.delay as f32 * 0.01).max(0.01)
            };
            frames.push(GifFrame {
                width: canvas_w,
                height: canvas_h,
                delay_secs,
                pixels: canvas.clone(),
            });

            match frame.dispose {
                gif::DisposalMethod::Background => {
                    for y in 0..fh {
                        let cy = fy + y;
                        if cy >= canvas_h {
                            continue;
                        }
                        for x in 0..fw {
                            let cx = fx + x;
                            if cx < canvas_w {
                                canvas[cy * canvas_w + cx] = RgbColor::BLACK;
                            }
                        }
                    }
                }
                gif::DisposalMethod::Previous => {
                    if let Some(prev) = prev_canvas {
                        canvas = prev;
                    }
                }
                gif::DisposalMethod::Any | gif::DisposalMethod::Keep => {}
            }
        }

        Ok(frames)
    }
}

impl RgbEffect for GifPlayer {
    fn class_name(&self) -> &'static str { "GifPlayer" }
    fn display_name(&self) -> &'static str { "GIF Player" }
    fn category(&self) -> EffectCategory { EffectCategory::Special }
    fn step(&mut self, dt: f32, params: &EffectParams, out: &mut [RgbColor]) {
        if !(self.loaded_from_bytes && params.gif_path.is_none()) {
            self.reload_if_needed(params.gif_path.as_ref());
        }

        if self.frames.is_empty() {
            self.fallback_phase = (self.fallback_phase + dt * params.speed as f32 * 0.015).rem_euclid(1.0);
            let n = out.len().max(1) as f32;
            for (i, c) in out.iter_mut().enumerate() {
                let t = (self.fallback_phase + i as f32 / n).rem_euclid(1.0);
                *c = params.palette_color(t, self.fallback_phase * 5.0);
            }
            return;
        }

        let speed_scale = (params.speed.max(1) as f32) / 50.0;
        self.elapsed_in_frame += dt * speed_scale;
        while self.frames.len() > 1 {
            let delay = self.frames[self.frame_idx].delay_secs.max(0.01);
            if self.elapsed_in_frame < delay {
                break;
            }
            self.elapsed_in_frame -= delay;
            self.frame_idx = (self.frame_idx + 1) % self.frames.len();
        }

        let frame = &self.frames[self.frame_idx];
        let n = out.len();
        if n == 0 || frame.width == 0 || frame.height == 0 {
            return;
        }
        let sample_y = frame.height / 2;
        for (i, c) in out.iter_mut().enumerate() {
            let sample_x = if n <= 1 {
                frame.width / 2
            } else {
                (i * (frame.width - 1)) / (n - 1)
            };
            *c = frame.pixels[sample_y * frame.width + sample_x];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    fn encode_two_frame_test_gif(c0: [u8; 3], c1: [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        let palette = [
            c0[0], c0[1], c0[2],
            c1[0], c1[1], c1[2],
        ];
        {
            let mut encoder = gif::Encoder::new(&mut out, 4, 2, &palette).unwrap();
            encoder.set_repeat(gif::Repeat::Infinite).unwrap();

            let mut frame0 = gif::Frame::default();
            frame0.width = 4;
            frame0.height = 2;
            frame0.delay = 10; // 100 ms
            frame0.buffer = Cow::Borrowed(&[0u8; 8]);
            encoder.write_frame(&frame0).unwrap();

            let mut frame1 = gif::Frame::default();
            frame1.width = 4;
            frame1.height = 2;
            frame1.delay = 10; // 100 ms
            frame1.buffer = Cow::Borrowed(&[1u8; 8]);
            encoder.write_frame(&frame1).unwrap();
        }
        out
    }

    #[test]
    fn gif_player_decodes_memory_frames_and_advances() {
        let bytes = encode_two_frame_test_gif([255, 0, 0], [0, 0, 255]);
        let mut player = GifPlayer::from_bytes(&bytes).expect("valid animated GIF");
        assert_eq!(player.frame_count(), 2);
        assert_eq!(player.current_frame_index(), 0);

        let params = EffectParams::default();
        let mut buf = vec![RgbColor::BLACK; 4];

        // Frame 0 (red)
        player.step(0.02, &params, &mut buf);
        assert_eq!(player.current_frame_index(), 0);
        assert!(buf.iter().all(|&c| c == RgbColor::RED));

        // Advance past 100ms delay -> Frame 1 (blue)
        player.step(0.10, &params, &mut buf);
        assert_eq!(player.current_frame_index(), 1);
        assert!(buf.iter().all(|&c| c == RgbColor::BLUE));

        // Advance past second 100ms delay -> wraps to Frame 0 (red)
        player.step(0.10, &params, &mut buf);
        assert_eq!(player.current_frame_index(), 0);
        assert!(buf.iter().all(|&c| c == RgbColor::RED));
    }

    #[test]
    fn gif_player_caches_loaded_path_and_falls_back_when_cleared() {
        let dir = std::env::temp_dir().join(format!(
            "rustedcolor_gif_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path_a = dir.join("a.gif");
        let path_b = dir.join("b.gif");
        std::fs::write(&path_a, encode_two_frame_test_gif([0, 255, 0], [255, 255, 0])).unwrap();
        std::fs::write(&path_b, encode_two_frame_test_gif([0, 255, 255], [255, 0, 255])).unwrap();

        let mut player = GifPlayer::default();
        let mut params = EffectParams::default();
        let mut buf = vec![RgbColor::BLACK; 4];

        // Fallback gradient when no file is loaded
        player.step(0.05, &params, &mut buf);
        assert_eq!(player.load_count(), 0);
        assert_eq!(player.frame_count(), 0);
        assert!(buf.iter().any(|&c| c != RgbColor::BLACK));

        // Set path_a -> loads once, then remains cached across steps
        params.gif_path = Some(path_a.clone());
        player.step(0.02, &params, &mut buf);
        assert_eq!(player.loaded_path(), Some(path_a.as_path()));
        assert_eq!(player.load_count(), 1);
        assert!(buf.iter().all(|&c| c == RgbColor::GREEN));

        player.step(0.02, &params, &mut buf);
        player.step(0.02, &params, &mut buf);
        assert_eq!(player.load_count(), 1);

        // Switch to path_b -> reloads
        params.gif_path = Some(path_b.clone());
        player.step(0.02, &params, &mut buf);
        assert_eq!(player.loaded_path(), Some(path_b.as_path()));
        assert_eq!(player.load_count(), 2);
        assert!(buf.iter().all(|&c| c == RgbColor::CYAN));

        // Clear path -> clears frames and resumes palette fallback
        params.gif_path = None;
        player.step(0.05, &params, &mut buf);
        assert_eq!(player.loaded_path(), None);
        assert_eq!(player.frame_count(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
