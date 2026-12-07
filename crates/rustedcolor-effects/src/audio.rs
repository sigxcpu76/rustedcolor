use parking_lot::Mutex;
#[cfg(not(target_os = "windows"))]
use std::io::Read;
#[cfg(not(target_os = "windows"))]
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
                #[cfg(target_os = "windows")]
                {
                    run_windows_wasapi_loopback(running, spectrum);
                    return;
                }

                #[cfg(not(target_os = "windows"))]
                {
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
                    let mut samples = [0.0f32; FFT_SIZE];
                    while running.load(Ordering::SeqCst) {
                        if stdout.read_exact(&mut raw).is_err() {
                            break;
                        }
                        for i in 0..FFT_SIZE {
                            samples[i] = f32::from_le_bytes([
                                raw[i * 4],
                                raw[i * 4 + 1],
                                raw[i * 4 + 2],
                                raw[i * 4 + 3],
                            ]);
                        }
                        process_audio_frame(&samples, &spectrum);
                    }

                    let _ = child.kill();
                    let _ = child.wait();
                    running.store(false, Ordering::SeqCst);
                    info!("Audio loopback capture stopped");
                }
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

fn process_audio_frame(samples: &[f32; FFT_SIZE], spectrum: &Arc<Mutex<AudioSpectrum>>) {
    let mut re = [0.0f32; FFT_SIZE];
    let mut im = [0.0f32; FFT_SIZE];
    let mut sum_sq = 0.0f32;
    for i in 0..FFT_SIZE {
        let s = samples[i];
        sum_sq += s * s;
        let hann = 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32).cos());
        re[i] = s * hann;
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

#[cfg(target_os = "windows")]
fn run_windows_wasapi_loopback(running: Arc<AtomicBool>, spectrum: Arc<Mutex<AudioSpectrum>>) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        warn!("No Windows default audio output device for WASAPI loopback");
        running.store(false, Ordering::SeqCst);
        return;
    };
    let Ok(cfg) = device.default_output_config() else {
        warn!("Failed to query Windows WASAPI output config");
        running.store(false, Ordering::SeqCst);
        return;
    };
    let channels = cfg.channels().max(1) as usize;
    let stream_cfg: cpal::StreamConfig = cfg.into();
    info!(
        "Starting Windows WASAPI loopback capture ({} Hz, {} ch)",
        stream_cfg.sample_rate.0, channels
    );

    let mut ring = Vec::with_capacity(FFT_SIZE);
    let spec_cb = spectrum.clone();
    let stream = match device.build_input_stream(
        &stream_cfg,
        move |data: &[f32], _| {
            for frame in data.chunks(channels) {
                let mono = frame.iter().copied().sum::<f32>() / channels as f32;
                ring.push(mono);
                if ring.len() >= FFT_SIZE {
                    let mut buf = [0.0f32; FFT_SIZE];
                    buf.copy_from_slice(&ring[..FFT_SIZE]);
                    ring.clear();
                    process_audio_frame(&buf, &spec_cb);
                }
            }
        },
        move |err| warn!("WASAPI loopback stream error: {err}"),
        None,
    ) {
        Ok(s) => s,
        Err(e) => {
            warn!("Failed to build WASAPI loopback stream: {e}");
            running.store(false, Ordering::SeqCst);
            return;
        }
    };

    if let Err(e) = stream.play() {
        warn!("Failed to start WASAPI loopback stream: {e}");
        running.store(false, Ordering::SeqCst);
        return;
    }

    while running.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(stream);
    info!("Windows WASAPI loopback capture stopped");
}

#[cfg(not(target_os = "windows"))]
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
