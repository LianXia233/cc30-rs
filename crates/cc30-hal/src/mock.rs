//! 模拟后端：完整实现控制接口的仿真硬件，用于开发、演示与无特权环境。
//!
//! 行为对齐 CC30 原版语义：四档电源模式、风扇四模式 + 自定义曲线、
//! Flexicharger、GPU 四模式切换、三区 RGB 键盘与灯效。

use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use cc30_core::backend::HwBackend;
use cc30_core::model::*;

/// 模拟后端内部状态。
pub struct MockBackend {
    inner: std::sync::Mutex<MockState>,
}

struct MockState {
    power_mode: PowerMode,
    gpu_mode: GpuMode,
    fan_mode: FanMode,
    curves: [FanCurve; 2],
    charge_limit: ChargeLimit,
    backlight: BacklightState,
    overclock: OverclockProfile,
    blue_light: u8,
    boot_ms: u64,
}

impl MockBackend {
    pub fn new() -> Self {
        Self {
            inner: std::sync::Mutex::new(MockState {
                power_mode: PowerMode::Quiet,
                gpu_mode: GpuMode::MsHybrid,
                fan_mode: FanMode::Auto,
                curves: [FanCurve::default(); 2],
                charge_limit: ChargeLimit::default(),
                backlight: BacklightState::default(),
                overclock: OverclockProfile::default(),
                blue_light: 0,
                boot_ms: now_ms(),
            }),
        }
    }

    /// 依据电源模式给出目标功耗系数。
    fn power_scale(mode: PowerMode) -> f32 {
        match mode {
            PowerMode::Quiet => 0.45,
            PowerMode::PowerSaving => 0.35,
            PowerMode::Performance => 1.15,
            PowerMode::Entertainment => 0.85,
        }
    }

    /// 按自定义曲线插值风扇占空比。
    fn curve_duty(curve: &FanCurve, temp_c: f32) -> f32 {
        if temp_c <= curve.t2 as f32 {
            30.0
        } else if temp_c <= curve.t3 as f32 {
            let t = (temp_c - curve.t2 as f32) / (curve.t3 as f32 - curve.t2 as f32).max(1.0);
            curve.d2 as f32 + (curve.d3 as f32 - curve.d2 as f32) * t
        } else {
            curve.d3 as f32 + (100.0 - curve.d3 as f32) * ((temp_c - curve.t3 as f32) / 20.0).clamp(0.0, 1.0)
        }
    }
}

#[async_trait]
impl HwBackend for MockBackend {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            fan_control: true,
            fan_curve: true,
            power_mode: true,
            overclocking: true,
            gpu_switch: true,
            battery_limit: true,
            keyboard_backlight: true,
            rgb_keyboard: true,
        }
    }

    async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot> {
        let state = self.inner.lock().unwrap();
        let t = (now_ms().saturating_sub(state.boot_ms)) as f32 / 1000.0;

        // 温度模拟：功耗系数放大正弦波动
        let scale = Self::power_scale(state.power_mode);
        let wave = (t / 20.0).sin() * 0.5 + (t / 7.0).sin() * 0.3;
        let cpu_temp = 45.0 + 22.0 * scale + wave * 6.0;
        let gpu_temp = 42.0 + 26.0 * scale + wave * 8.0;

        // 占用模拟
        let cpu_usage = (35.0 + 30.0 * scale + (t / 5.0).sin() * 15.0).clamp(2.0, 100.0);
        let gpu_usage = (20.0 + 45.0 * scale + (t / 9.0).sin() * 20.0).clamp(1.0, 100.0);

        // 风扇：按原版模式语义计算占空比
        let mut fans = [FanStatus::default(); 2];
        for i in 0..2 {
            let temp = if i == 0 { cpu_temp } else { gpu_temp };
            let duty = match state.fan_mode {
                FanMode::Auto => (40.0 + (temp - 40.0) * 1.4).clamp(30.0, 100.0),
                FanMode::Max => 100.0,
                FanMode::Silent => 35.0,
                FanMode::Custom => Self::curve_duty(&state.curves[i], temp),
            };
            let target_rpm = 1200.0 + duty * 42.0;
            fans[i] = FanStatus {
                rpm: Some(target_rpm as u32),
                duty_pct: Some(duty as u8),
                mode: state.fan_mode,
            };
        }

        Ok(MonitorSnapshot {
            timestamp_ms: now_ms(),
            cpu: CpuStatus {
                temp_c: Some((cpu_temp * 10.0).round() / 10.0),
                usage_pct: Some((cpu_usage * 10.0).round() / 10.0),
                freq_ghz: Some(2.4 + scale * 1.6 + wave * 0.2),
            },
            gpu: GpuStatus {
                vendor: GpuVendor::Nvidia,
                temp_c: Some((gpu_temp * 10.0).round() / 10.0),
                usage_pct: Some((gpu_usage * 10.0).round() / 10.0),
                freq_mhz: Some((1500.0 + scale * 800.0) as u32),
                power_watts: Some(25.0 + scale * 95.0),
            },
            fans,
            battery: BatteryStatus {
                pct: Some(63),
                charging: Some(state.charge_limit.enabled),
                ac_online: Some(true),
                cycle_count: Some(120),
                design_capacity_mwh: Some(60000),
                full_capacity_mwh: Some(57000),
                charge_limit: Some(state.charge_limit),
            },
            power_mode: state.power_mode,
            gpu_mode: state.gpu_mode,
            gpu_switch_mask: 0b1111,
            capabilities: self.capabilities(),
        })
    }

    async fn set_power_mode(&self, mode: PowerMode) -> anyhow::Result<()> {
        self.inner.lock().unwrap().power_mode = mode;
        Ok(())
    }

    async fn set_fan_mode(&self, mode: FanMode) -> anyhow::Result<()> {
        self.inner.lock().unwrap().fan_mode = mode;
        Ok(())
    }

    async fn set_fan_curve(&self, fan: FanIndex, curve: &FanCurve) -> anyhow::Result<()> {
        curve.validate().map_err(anyhow::Error::msg)?;
        let mut state = self.inner.lock().unwrap();
        state.curves[fan_index(fan)] = *curve;
        state.fan_mode = FanMode::Custom;
        Ok(())
    }

    async fn set_charge_limit(&self, limit: ChargeLimit) -> anyhow::Result<()> {
        if limit.enabled {
            limit.validate().map_err(anyhow::Error::msg)?;
        }
        self.inner.lock().unwrap().charge_limit = limit;
        Ok(())
    }

    async fn set_blue_light(&self, level: u8) -> anyhow::Result<()> {
        self.inner.lock().unwrap().blue_light = level.min(100);
        Ok(())
    }

    async fn set_keyboard_backlight(&self, state: &BacklightState) -> anyhow::Result<()> {
        self.inner.lock().unwrap().backlight = state.clone();
        Ok(())
    }

    async fn set_gpu_mode(&self, mode: GpuMode) -> anyhow::Result<()> {
        self.inner.lock().unwrap().gpu_mode = mode;
        Ok(())
    }

    async fn apply_overclock(&self, oc: &OverclockProfile) -> anyhow::Result<()> {
        if oc.cpu_offset_mhz.abs() > 500 {
            anyhow::bail!("CPU 频偏超出安全范围（±500MHz）");
        }
        self.inner.lock().unwrap().overclock = oc.clone();
        Ok(())
    }
}

fn fan_index(fan: FanIndex) -> usize {
    match fan {
        FanIndex::Cpu => 0,
        FanIndex::Gpu => 1,
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn 快照与命令副作用() {
        let backend = MockBackend::new();
        let snap = backend.snapshot().await.unwrap();
        assert!(snap.cpu.temp_c.unwrap() > 30.0);
        assert_eq!(snap.power_mode, PowerMode::Quiet);
        assert_eq!(snap.battery.health_pct(), Some(95));

        backend.set_power_mode(PowerMode::Performance).await.unwrap();
        let snap = backend.snapshot().await.unwrap();
        assert_eq!(snap.power_mode, PowerMode::Performance);
        // 性能模式后温度应明显高于安静模式
        assert!(snap.cpu.temp_c.unwrap() > 60.0);

        // 自定义曲线会切换到 Custom 模式
        backend
            .set_fan_curve(FanIndex::Cpu, &FanCurve { t2: 55, d2: 45, t3: 75, d3: 85 })
            .await
            .unwrap();
        let snap = backend.snapshot().await.unwrap();
        assert_eq!(snap.fans[0].mode, FanMode::Custom);
        assert!(backend
            .set_fan_curve(FanIndex::Cpu, &FanCurve { t2: 80, d2: 40, t3: 70, d3: 80 })
            .await
            .is_err());
        assert!(backend
            .set_charge_limit(ChargeLimit { enabled: true, start_pct: 75, stop_pct: 76 })
            .await
            .is_err());
    }
}
