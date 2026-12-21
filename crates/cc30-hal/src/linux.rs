//! Linux 原生后端：sysfs(hwmon/power_supply/cpufreq) + /proc/stat + NVML。
//!
//! 全部通过语言标准库/跨平台约定路径访问，不依赖特定发行版与 Shell；
//! 写操作（pwm/曲线）需要 root 权限，无权限时对应能力自动降级为不可用。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;
use cc30_core::backend::{unsupported, HwBackend};
use cc30_core::model::*;

/// 上一次 /proc/stat 采样，用于计算 CPU 占用率。
struct ProcStat {
    idle_total: u64,
    all_total: u64,
}

/// Linux 后端。
pub struct LinuxBackend {
    /// CPU 封装温度文件（hwmon tempN_input，单位：毫摄氏度）
    cpu_temp_path: Option<PathBuf>,
    /// 风扇转速文件（hwmon fanN_input，单位：RPM）
    fan_rpm_paths: Vec<PathBuf>,
    /// 风扇占空比文件（hwmon pwmN，0-255）
    fan_pwm_paths: Vec<PathBuf>,
    /// 各核心 cpufreq 目录（scaling_cur_freq，单位：kHz）
    cpu_freq_dirs: Vec<PathBuf>,
    /// 电池目录（/sys/class/power_supply/BAT0）
    battery_dir: Option<PathBuf>,
    proc_stat: Mutex<Option<ProcStat>>,
    nvml: Option<NvmlHandle>,
    /// pwmN 可写（探测结果，代表风扇控制权）
    pwm_writable: bool,
}

#[cfg(feature = "nvml")]
struct NvmlHandle {
    nvml: nvml_wrapper::Nvml,
}

#[cfg(feature = "nvml")]
impl NvmlHandle {
    fn try_init() -> Option<Self> {
        nvml_wrapper::Nvml::init().ok().map(|nvml| Self { nvml })
    }
}

impl LinuxBackend {
    /// 探测并构造 Linux 后端：枚举 hwmon 设备、电源供应与 NVML。
    pub fn probe() -> anyhow::Result<Self> {
        let hwmons = list_hwmons();

        // CPU 封装温度：优先 label 含 "Package"/"Tdie"/"Tctl" 的 temp 输入
        let cpu_temp_path = hwmons
            .iter()
            .filter_map(|dir| find_cpu_temp(dir))
            .next();

        // 风扇：收集所有 fanN_input + 对应 pwmN
        let mut fan_rpm_paths = Vec::new();
        let mut fan_pwm_paths = Vec::new();
        for dir in &hwmons {
            let Ok(entries) = fs::read_dir(dir) else { continue };
            let mut inputs: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("fan") && n.ends_with("_input"))
                        .unwrap_or(false)
                })
                .collect();
            inputs.sort();
            for rpm in inputs {
                if let Some(pwm) = rpm
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.strip_prefix("fan").and_then(|r| r.strip_suffix("_input")))
                    .map(|n| dir.join(format!("pwm{n}")))
                {
                    fan_rpm_paths.push(rpm);
                    fan_pwm_paths.push(pwm);
                }
            }
        }

        // cpufreq 目录
        let cpu_freq_dirs = fs::read_dir("/sys/devices/system/cpu")
            .map(|rd| {
                let mut dirs: Vec<PathBuf> = rd
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.starts_with("cpu") && n[3..].chars().all(|c| c.is_ascii_digit()))
                            .unwrap_or(false)
                    })
                    .collect();
                dirs.sort_by_key(|p| cpu_sort_key(p.as_path()));
                dirs
            })
            .unwrap_or_default();

        // 电池：优先 BAT0
        let battery_dir = ["/sys/class/power_supply/BAT0", "/sys/class/power_supply/BAT1"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists());

        // pwm 可写探测（root 或 udev 规则放行时为真）
        let pwm_writable = fan_pwm_paths
            .first()
            .map(|p| fs::metadata(p).map(|m| !m.permissions().readonly()).unwrap_or(false))
            .unwrap_or(false);

        let nvml = {
            #[cfg(feature = "nvml")]
            {
                NvmlHandle::try_init()
            }
            #[cfg(not(feature = "nvml"))]
            {
                None
            }
        };

        Ok(Self {
            cpu_temp_path,
            fan_rpm_paths,
            fan_pwm_paths,
            cpu_freq_dirs,
            battery_dir,
            proc_stat: Mutex::new(None),
            nvml,
            pwm_writable,
        })
    }
}

#[async_trait]
impl HwBackend for LinuxBackend {
    fn name(&self) -> &'static str {
        "linux-sysfs"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            // 内核 pwm 接口可用且可写才开放风扇控制
            fan_control: self.pwm_writable && !self.fan_pwm_paths.is_empty(),
            // 自定义温度曲线依赖 CC30 的 WMI 14 协议，通用 sysfs 后端不提供
            fan_curve: false,
            // 电源模式可经 power-profiles-daemon 平台侧扩展，此处保守关闭
            power_mode: false,
            overclocking: false,
            gpu_switch: false,
            battery_limit: self.battery_dir.is_some(),
            keyboard_backlight: false,
            rgb_keyboard: false,
        }
    }

    async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot> {
        let cpu_temp = self
            .cpu_temp_path
            .as_deref()
            .and_then(read_milli_celsius);

        let cpu_usage = self.sample_cpu_usage();
        let cpu_freq = avg_cpu_freq_ghz(&self.cpu_freq_dirs);

        let mut fans = [FanStatus::default(); 2];
        for (i, slot) in fans.iter_mut().enumerate().take(2) {
            slot.rpm = self.fan_rpm_paths.get(i).and_then(|p| read_u32(p));
            slot.duty_pct = self.fan_pwm_paths.get(i).and_then(|p| read_u32(p)).map(|v| (v * 100 / 255) as u8);
            slot.mode = FanMode::Auto;
        }

        let battery = self
            .battery_dir
            .as_deref()
            .map(|dir| {
                let status = fs::read_to_string(dir.join("status")).ok();
                let ac_online = status.as_deref().map(|s| s.trim() == "Charging" || s.trim() == "Full");
                let charging = status.as_deref().map(|s| s.trim() == "Charging");
                let stop = read_u32(&dir.join("charge_control_end_threshold")).map(|v| v as u8);
                BatteryStatus {
                    pct: read_u32(&dir.join("capacity")).map(|v| v as u8),
                    charging,
                    ac_online,
                    cycle_count: read_u32(&dir.join("cycle_count")).map(|v| v as u16),
                    design_capacity_mwh: read_u32(&dir.join("charge_full_design"))
                        .or_else(|| read_u32(&dir.join("energy_full_design"))),
                    full_capacity_mwh: read_u32(&dir.join("charge_full"))
                        .or_else(|| read_u32(&dir.join("energy_full"))),
                    charge_limit: stop.map(|stop_pct| ChargeLimit {
                        enabled: stop_pct < 100,
                        start_pct: if stop_pct < 100 { stop_pct.saturating_sub(10).max(30) } else { 70 },
                        stop_pct,
                    }),
                }
            })
            .unwrap_or_default();

        let gpu = self.read_nvidia_gpu();

        Ok(MonitorSnapshot {
            timestamp_ms: 0,
            cpu: CpuStatus { temp_c: cpu_temp, usage_pct: cpu_usage, freq_ghz: cpu_freq },
            gpu,
            fans,
            battery,
            power_mode: PowerMode::Quiet,
            gpu_mode: GpuMode::MsHybrid,
            gpu_switch_mask: 0,
            capabilities: self.capabilities(),
        })
    }

    async fn set_fan_mode(&self, mode: FanMode) -> anyhow::Result<()> {
        if !self.pwm_writable {
            return Err(unsupported("风扇控制（需要 root 权限或 hwmon pwm 读写授权）"));
        }
        if mode == FanMode::Custom {
            return Err(unsupported("自定义温度曲线（通用 sysfs 后端不提供 CC30 WMI 14 曲线接口）"));
        }
        if self.fan_pwm_paths.is_empty() {
            anyhow::bail!("未找到可用的 pwm 控制文件");
        }
        for pwm in &self.fan_pwm_paths {
            let enable_path = pwm.with_file_name(format!("{}_enable", file_name(pwm)));
            match mode {
                // pwmN_enable: 0=全速, 1=手动, 2+=自动（芯片相关，写 2 失败时尝试 0）
                FanMode::Auto => {
                    if enable_path.exists() {
                        fs::write(&enable_path, "2")
                            .or_else(|_| fs::write(&enable_path, "0"))?;
                    }
                }
                FanMode::Max => {
                    if enable_path.exists() {
                        fs::write(&enable_path, "0")?;
                    } else {
                        fs::write(pwm, "255")?;
                    }
                }
                FanMode::Silent => {
                    if enable_path.exists() {
                        fs::write(&enable_path, "1")?;
                    }
                    fs::write(pwm, format!("{}", 255 * 30 / 100))?;
                }
                FanMode::Custom => unreachable!(),
            }
        }
        Ok(())
    }

    async fn set_charge_limit(&self, limit: ChargeLimit) -> anyhow::Result<()> {
        if limit.enabled {
            limit.validate().map_err(anyhow::Error::msg)?;
        }
        let Some(dir) = &self.battery_dir else {
            return Err(unsupported("电池阈值（未找到电池设备）"));
        };
        let path = dir.join("charge_control_end_threshold");
        if !path.exists() {
            return Err(unsupported("电池阈值（内核未暴露 charge_control_end_threshold）"));
        }
        let stop = if limit.enabled { limit.stop_pct } else { 100 };
        fs::write(&path, format!("{stop}"))?;
        Ok(())
    }

    async fn shutdown(&self) -> anyhow::Result<()> {
        // 退出前把 pwm 控制权交还内核自动策略，避免风扇被锁在手动模式
        if self.pwm_writable {
            for pwm in &self.fan_pwm_paths {
                let enable = pwm.with_file_name(format!("{}_enable", file_name(pwm)));
                if enable.exists() {
                    let _ = fs::write(&enable, "2");
                }
            }
        }
        Ok(())
    }
}

impl LinuxBackend {
    /// 采样 CPU 占用率：两次 /proc/stat 差值（首次采样返回 None）。
    fn sample_cpu_usage(&self) -> Option<f32> {
        let text = fs::read_to_string("/proc/stat").ok()?;
        let first = text.lines().next()?;
        let mut fields = first.split_whitespace().skip(1).filter_map(|v| v.parse::<u64>().ok());
        let (user, nice, system, idle, iowait, irq, softirq, steal) =
            (fields.next()?, fields.next()?, fields.next()?, fields.next()?, fields.next()?, fields.next()?, fields.next()?, fields.next().unwrap_or(0));
        let idle_total = idle + iowait;
        let all_total = user + nice + system + idle + iowait + irq + softirq + steal;

        let mut guard = self.proc_stat.lock().unwrap();
        let prev = guard.replace(ProcStat { idle_total, all_total })?;
        let d_all = all_total.saturating_sub(prev.all_total);
        let d_idle = idle_total.saturating_sub(prev.idle_total);
        if d_all == 0 {
            return None;
        }
        Some((1.0 - d_idle as f32 / d_all as f32) * 100.0)
    }

    /// 读取 NVIDIA GPU 状态（NVML 可用时）。
    fn read_nvidia_gpu(&self) -> GpuStatus {
        #[cfg(feature = "nvml")]
        if let Some(handle) = &self.nvml {
            if let Ok(device) = handle.nvml.device_by_index(0) {
                use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
                return GpuStatus {
                    vendor: GpuVendor::Nvidia,
                    temp_c: device.temperature(TemperatureSensor::Gpu).ok().map(|v| v as f32),
                    usage_pct: device.utilization_rates().ok().map(|u| u.gpu as f32),
                    freq_mhz: device.clock_info(Clock::Graphics).ok(),
                    power_watts: device.power_usage().ok().map(|mw| mw as f32 / 1000.0),
                };
            }
        }
        GpuStatus { vendor: GpuVendor::Unknown, ..Default::default() }
    }
}

/// 枚举 /sys/class/hwmon 下的设备目录。
fn list_hwmons() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/hwmon") {
        for entry in rd.filter_map(Result::ok) {
            out.push(entry.path());
        }
    }
    out.sort();
    out
}

/// 在一个 hwmon 目录里找 CPU 封装温度输入文件。
fn find_cpu_temp(dir: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<(u32, PathBuf)> = Vec::new();
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        let name = name.to_str()?;
        if let Some(n) = name.strip_prefix("temp").and_then(|r| r.strip_suffix("_label")) {
            let label = fs::read_to_string(entry.path()).ok()?;
            let lower = label.trim().to_ascii_lowercase();
            let prio = if lower.contains("package") || lower.contains("tdie") || lower.contains("tctl") {
                0
            } else if lower.contains("core") {
                1
            } else {
                2
            };
            candidates.push((prio, dir.join(format!("temp{n}_input"))));
        }
    }
    candidates.sort_by_key(|(prio, _)| *prio);
    candidates.into_iter().find(|(prio, p)| *prio <= 1 && p.exists()).map(|(_, p)| p)
}

/// 读取整型文件内容（忽略尾部换行）。
fn read_u32(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// 读取毫摄氏度并转为摄氏度。
fn read_milli_celsius(path: &Path) -> Option<f32> {
    read_u32(path).map(|v| v as f32 / 1000.0)
}

/// 计算全部核心平均频率（GHz）。
fn avg_cpu_freq_ghz(dirs: &[PathBuf]) -> Option<f32> {
    if dirs.is_empty() {
        return None;
    }
    let mut total = 0u64;
    let mut count = 0u32;
    for dir in dirs {
        if let Some(khz) = read_u32(&dir.join("cpufreq/scaling_cur_freq")) {
            total += khz as u64;
            count += 1;
        }
    }
    (count > 0).then(|| total as f32 / count as f32 / 1_000_000.0)
}

/// cpuN 目录按数字排序。
fn cpu_sort_key(p: &Path) -> u32 {
    p.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("cpu"))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// 取路径最后一段文件名。
fn file_name(p: &Path) -> String {
    p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string()
}
