use parking_lot::Mutex;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use tracing::{info, warn};

const FFT_SIZE: usize = 256;
const HALF_FFT: usize = FFT_SIZE / 2;

#[derive(Clone, Debug)]
pub struct AudioSpectrum {
    /// 128 normalized frequency magnitudes in `0.0..=1.0`.
    pub bins: [f32; HALF_FFT],
    /// 16 smoothed equalizer bands in `0.0..=1.0`.
    pub bands: [f32; 16],
    /// Overall RMS amplitude in `0.0..=1.0`.
    pub amplitude: f32,
    /// Peak bass energy (low bands) in `0.0..=1.0`.
    pub bass: f32,
}

impl Default for AudioSpectrum {
    fn default() -> Self {
        Self {
            bins: [0.0; HALF_FFT],
            bands: [0.0; 16],
            amplitude: 0.0,
            bass: 0.0,
        }
    }
}

/// PipeWire / PulseAudio loopback FFT capture engine (zero C audio deps).
pub struct AudioCapture {
    spectrum: Arc<Mutex<AudioSpectrum>>,
    running: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Default for AudioCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioCapture {
    pub fn new() -> Self {
        Self {
            spectrum: Arc::new(Mutex::new(AudioSpectrum::default())),
            running: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    pub fn snapshot(&self) -> AudioSpectrum {
        self.spectrum.lock().clone()
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn ensure_started(&mut self) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = self.running.clone();
        let spectrum = self.spectrum.clone();

        let handle = thread::Builder::new()
            .name("rustedcolor-audio-fft".into())
            .spawn(move || {
                let monitor_source = default_monitor_source();
                info!(
                    "Starting audio loopback capture (source: {:?})",
                    monitor_source
                );
                let mut cmd = Command::new("parec");
                cmd.args([
                    "--format=float32le",
                    "--rate=44100",
                    "--channels=1",
                    "--latency-msec=20",
                ]);
                if let Some(ref src) = monitor_source {
                    cmd.arg(format!("--device={}", src));
                }
                cmd.stdout(Stdio::piped()).stderr(Stdio::null());

                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        warn!("Failed to spawn `parec` for audio effects: {e}");
                        running.store(false, Ordering::SeqCst);
                        return;
                    }
                };

                let Some(mut stdout) = child.stdout.take() else {
                    let _ = child.kill();
                    running.store(false, Ordering::SeqCst);
                    return;
                };

                let mut raw = [0u8; FFT_SIZE * 4];
                let mut re = [0.0f32; FFT_SIZE];
                let mut im = [0.0f32; FFT_SIZE];
                let hann: Vec<f32> = (0..FFT_SIZE)
                    .map(|i| {
                        0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32).cos())
                    })
                    .collect();

                while running.load(Ordering::SeqCst) {
                    if stdout.read_exact(&mut raw).is_err() {
                        break;
                    }
                    let mut sum_sq = 0.0f32;
                    for i in 0..FFT_SIZE {
                        let s = f32::from_le_bytes([
                            raw[i * 4],
                            raw[i * 4 + 1],
                            raw[i * 4 + 2],
                            raw[i * 4 + 3],
                        ]);
                        sum_sq += s * s;
                        re[i] = s * hann[i];
                        im[i] = 0.0;
                    }
                    fft_in_place(&mut re, &mut im);

                    let rms = (sum_sq / FFT_SIZE as f32).sqrt();
                    let mut spec = spectrum.lock();
                    spec.amplitude = spec.amplitude * 0.6 + (rms * 4.0).clamp(0.0, 1.0) * 0.4;

                    for k in 0..HALF_FFT {
                        let mag = (re[k] * re[k] + im[k] * im[k]).sqrt() / (FFT_SIZE as f32 * 0.25);
                        let val = mag.clamp(0.0, 1.0);
                        spec.bins[k] = spec.bins[k] * 0.55 + val * 0.45;
                    }

                    for b in 0..16 {
                        let start = b * (HALF_FFT / 16);
                        let end = start + (HALF_FFT / 16);
                        let avg = spec.bins[start..end].iter().sum::<f32>() / (end - start) as f32;
                        spec.bands[b] = (avg * 2.2).clamp(0.0, 1.0);
                    }
                    spec.bass = ((spec.bands[0] + spec.bands[1]) * 0.5).clamp(0.0, 1.0);
                }

                let _ = child.kill();
                let _ = child.wait();
                running.store(false, Ordering::SeqCst);
                info!("Audio loopback capture stopped");
            })
            .ok();

        self.worker = handle;
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

fn default_monitor_source() -> Option<String> {
    let out = Command::new("pactl").arg("get-default-sink").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let sink = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if sink.is_empty() {
        None
    } else {
        Some(format!("{}.monitor", sink))
    }
}

/// In-place Radix-2 Cooley-Tukey FFT (`len` must be a power of 2).
fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let half = len / 2;
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_detects_sine_peak() {
        let mut re = [0.0f32; FFT_SIZE];
        let mut im = [0.0f32; FFT_SIZE];
        for i in 0..FFT_SIZE {
            re[i] = (std::f32::consts::TAU * 8.0 * i as f32 / FFT_SIZE as f32).sin();
        }
        fft_in_place(&mut re, &mut im);
        let mag8 = (re[8] * re[8] + im[8] * im[8]).sqrt();
        let mag1 = (re[1] * re[1] + im[1] * im[1]).sqrt();
        assert!(mag8 > mag1 * 10.0);
    }
}
