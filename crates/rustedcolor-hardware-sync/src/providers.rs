use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub enum FeatureKind {
    HwmonFile { path: PathBuf, scale: f64 },
    CpuUsagePercent,
    RamUsagePercent,
    LoadAvg { index: usize },
    NvidiaSmi { gpu_index: u32, field: String },
}

#[derive(Clone, Debug)]
pub struct HardwareFeature {
    pub name: String,
    pub unit: String,
    pub kind: FeatureKind,
}

#[derive(Clone, Debug)]
pub struct HardwareDevice {
    pub name: String,
    pub features: Vec<HardwareFeature>,
}

/// Pure-Rust Linux telemetry provider (hwmon sysfs, /proc/stat, /proc/meminfo, /proc/loadavg, nvidia-smi).
pub struct HardwareMonitor {
    devices: Vec<HardwareDevice>,
    prev_cpu: Mutex<Option<(u64, u64)>>,
}

impl HardwareMonitor {
    pub fn discover() -> Self {
        let mut devices = Vec::new();

        // 1. CPU Usage
        devices.push(HardwareDevice {
            name: "CPU".into(),
            features: vec![HardwareFeature {
                name: "CPU Usage".into(),
                unit: "%".into(),
                kind: FeatureKind::CpuUsagePercent,
            }],
        });

        // 2. RAM Usage
        devices.push(HardwareDevice {
            name: "RAM Usage".into(),
            features: vec![HardwareFeature {
                name: "Percent Usage".into(),
                unit: "%".into(),
                kind: FeatureKind::RamUsagePercent,
            }],
        });

        // 3. Load Averages
        devices.push(HardwareDevice {
            name: "Load Averages".into(),
            features: vec![
                HardwareFeature {
                    name: "Load 1min".into(),
                    unit: "".into(),
                    kind: FeatureKind::LoadAvg { index: 0 },
                },
                HardwareFeature {
                    name: "Load 5min".into(),
                    unit: "".into(),
                    kind: FeatureKind::LoadAvg { index: 1 },
                },
                HardwareFeature {
                    name: "Load 15min".into(),
                    unit: "".into(),
                    kind: FeatureKind::LoadAvg { index: 2 },
                },
            ],
        });

        // 4. Linux hwmon (/sys/class/hwmon/hwmon*)
        discover_hwmon(&mut devices);

        // 5. NVIDIA GPUs via nvidia-smi (if installed)
        discover_nvidia(&mut devices);

        Self {
            devices,
            prev_cpu: Mutex::new(read_cpu_ticks()),
        }
    }

    pub fn devices(&self) -> &[HardwareDevice] {
        &self.devices
    }

    pub fn read_value(&self, hw_idx: usize, feat_idx: usize) -> Option<f64> {
        let feat = self.devices.get(hw_idx)?.features.get(feat_idx)?;
        match &feat.kind {
            FeatureKind::HwmonFile { path, scale } => {
                let raw = fs::read_to_string(path).ok()?;
                let val: f64 = raw.trim().parse().ok()?;
                Some(val * scale)
            }
            FeatureKind::CpuUsagePercent => self.read_cpu_percent(),
            FeatureKind::RamUsagePercent => read_ram_percent(),
            FeatureKind::LoadAvg { index } => read_load_avg(*index),
            FeatureKind::NvidiaSmi { gpu_index, field } => read_nvidia_field(*gpu_index, field),
        }
    }

    fn read_cpu_percent(&self) -> Option<f64> {
        let cur = read_cpu_ticks()?;
        let mut guard = self.prev_cpu.lock().ok()?;
        let pct = if let Some(prev) = *guard {
            let total_diff = cur.0.saturating_sub(prev.0);
            let idle_diff = cur.1.saturating_sub(prev.1);
            if total_diff == 0 {
                0.0
            } else {
                ((total_diff - idle_diff) as f64 / total_diff as f64) * 100.0
            }
        } else {
            0.0
        };
        *guard = Some(cur);
        Some(pct.clamp(0.0, 100.0))
    }
}

#[cfg(target_os = "linux")]
fn read_cpu_ticks() -> Option<(u64, u64)> {
    let raw = fs::read_to_string("/proc/stat").ok()?;
    let line = raw.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let nums: Vec<u64> = parts.filter_map(|p| p.parse().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let total: u64 = nums.iter().sum();
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    Some((total, idle))
}

#[cfg(target_os = "windows")]
fn read_cpu_ticks() -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    let to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut kernel = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut user = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let idle_t = to_u64(idle);
    let total_t = to_u64(kernel).saturating_add(to_u64(user));
    Some((total_t, idle_t))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn read_cpu_ticks() -> Option<(u64, u64)> {
    None
}

#[cfg(target_os = "linux")]
fn read_ram_percent() -> Option<f64> {
    let raw = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = 0.0f64;
    let mut avail = 0.0f64;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail = rest.split_whitespace().next()?.parse().ok()?;
        }
    }
    if total <= 0.0 {
        return None;
    }
    Some(((total - avail) / total * 100.0).clamp(0.0, 100.0))
}

#[cfg(target_os = "windows")]
fn read_ram_percent() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return None;
    }
    Some((status.dwMemoryLoad as f64).clamp(0.0, 100.0))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn read_ram_percent() -> Option<f64> {
    None
}

fn read_load_avg(idx: usize) -> Option<f64> {
    let raw = fs::read_to_string("/proc/loadavg").ok()?;
    raw.split_whitespace().nth(idx)?.parse().ok()
}

fn discover_hwmon(out: &mut Vec<HardwareDevice>) {
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return;
    };
    let mut hwmon_paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    hwmon_paths.sort();

    for dir in hwmon_paths {
        let chip_name = fs::read_to_string(dir.join("name"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| {
                dir.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("hwmon")
                    .to_string()
            });

        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        let mut features = Vec::new();
        let mut file_names: Vec<String> = files
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        file_names.sort();

        for fname in file_names {
            if let Some(prefix) = fname.strip_suffix("_input") {
                let (scale, unit) = if prefix.starts_with("temp") {
                    (0.001, "°C")
                } else if prefix.starts_with("fan") {
                    (1.0, "RPM")
                } else if prefix.starts_with("power") {
                    (1e-6, "W")
                } else if prefix.starts_with("in") {
                    (0.001, "V")
                } else {
                    continue;
                };
                let label = fs::read_to_string(dir.join(format!("{}_label", prefix)))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| prefix.to_string());
                features.push(HardwareFeature {
                    name: label,
                    unit: unit.into(),
                    kind: FeatureKind::HwmonFile {
                        path: dir.join(&fname),
                        scale,
                    },
                });
            }
        }
        if !features.is_empty() {
            out.push(HardwareDevice {
                name: chip_name,
                features,
            });
        }
    }
}

fn discover_nvidia(out: &mut Vec<HardwareDevice>) {
    let Ok(output) = Command::new("nvidia-smi")
        .args(["--query-gpu=gpu_name,index", "--format=csv,noheader"])
        .output()
    else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if parts.len() >= 2
            && let Ok(idx) = parts[1].parse::<u32>()
        {
            out.push(HardwareDevice {
                name: format!("NVIDIA: {}", parts[0]),
                features: vec![
                    HardwareFeature {
                        name: "temperature.gpu".into(),
                        unit: "°C".into(),
                        kind: FeatureKind::NvidiaSmi { gpu_index: idx, field: "temperature.gpu".into() },
                    },
                    HardwareFeature {
                        name: "utilization.gpu".into(),
                        unit: "%".into(),
                        kind: FeatureKind::NvidiaSmi { gpu_index: idx, field: "utilization.gpu".into() },
                    },
                    HardwareFeature {
                        name: "utilization.memory".into(),
                        unit: "%".into(),
                        kind: FeatureKind::NvidiaSmi { gpu_index: idx, field: "utilization.memory".into() },
                    },
                    HardwareFeature {
                        name: "memory.used".into(),
                        unit: "MiB".into(),
                        kind: FeatureKind::NvidiaSmi { gpu_index: idx, field: "memory.used".into() },
                    },
                ],
            });
        }
    }
}

fn read_nvidia_field(gpu_index: u32, field: &str) -> Option<f64> {
    let output = Command::new("nvidia-smi")
        .args([
            "-i",
            &gpu_index.to_string(),
            &format!("--query-gpu={}", field),
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}
