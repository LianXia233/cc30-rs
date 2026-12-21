//! 模拟后端：完整实现控制接口的仿真硬件，用于开发、演示与无特权环境。
//!
//! 温度按正弦波动，风扇转速对占空比做一阶惯性响应，
//! 所有 set_* 命令都有真实副作用，可完整走通 UI 交互流程。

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
    fan_modes: [FanMode; 2],
    fan_duties: [u8; 2],
    charge_limit: ChargeLimit,
    backlight: BacklightState,
    overclock: OverclockProfile,
    boot_ms: u64,
}

impl MockBackend {
    pub fn new() -> Self {
        Self { inner: std::sync::Mutex::new(MockState {
            power_mode: PowerMode::Office,
            gpu_mode: GpuMode::Hybrid,
            fan_modes: [FanMode::Auto; 2],
            fan_duties: [50, 50],
            charge_limit: ChargeLimit::default(),
            backlight: BacklightState::default(),
            overclock: OverclockProfile::default(),
            boot_ms: now_ms(),
        }) }
    }

    /// 依据电源模式给出目标功耗系数（模拟 Turbo/Quiet 差异）。
    fn power_scale(mode: PowerMode) -> f32 {
        match mode {
            PowerMode::Quiet => 0.45,
            PowerMode::Office => 0.7,
            PowerMode::Game => 0.95,
            PowerMode::Turbo => 1.15,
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
            power_mode: true,
            overclocking: true,
            gpu_switch: true,
            battery_limit: true,
            keyboard_backlight: true,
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

        // 风扇：自动模式按温度映射占空比，其余模式用用户设定值；转速一阶惯性逼近
        let mut fans = [FanStatus::default(); 2];
        for i in 0..2 {
            let duty = match state.fan_modes[i] {
                FanMode::Auto => (40.0 + (if i == 0 { cpu_temp } else { gpu_temp } - 40.0) * 1.4)
                    .clamp(30.0, 100.0),
                FanMode::FullSpeed => 100.0,
                FanMode::Custom => state.fan_duties[i] as f32,
            };
            let target_rpm = 1200.0 + duty * 42.0;
            fans[i] = FanStatus {
                rpm: Some(target_rpm as u32),
                duty_pct: Some(duty as u8),
                mode: state.fan_modes[i],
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
                charging: Some(true),
                charge_limit: Some(state.charge_limit.stop_pct),
            },
            power_mode: state.power_mode,
            gpu_mode: state.gpu_mode,
            capabilities: self.capabilities(),
        })
    }

    async fn set_power_mode(&self, mode: PowerMode) -> anyhow::Result<()> {
        self.inner.lock().unwrap().power_mode = mode;
        Ok(())
    }

    async fn set_fan_mode(&self, fan: FanIndex, mode: FanMode) -> anyhow::Result<()> {
        let mut state = self.inner.lock().unwrap();
        state.fan_modes[fan_index(fan)] = mode;
        Ok(())
    }

    async fn set_fan_duty(&self, fan: FanIndex, duty_pct: u8) -> anyhow::Result<()> {
        if duty_pct > 100 {
            anyhow::bail!("风扇占空比必须在 0-100 之间");
        }
        let mut state = self.inner.lock().unwrap();
        state.fan_modes[fan_index(fan)] = FanMode::Custom;
        state.fan_duties[fan_index(fan)] = duty_pct;
        Ok(())
    }

    async fn set_charge_limit(&self, limit: ChargeLimit) -> anyhow::Result<()> {
        limit.validate().map_err(anyhow::Error::msg)?;
        self.inner.lock().unwrap().charge_limit = limit;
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
        assert_eq!(snap.power_mode, PowerMode::Office);

        backend.set_power_mode(PowerMode::Turbo).await.unwrap();
        let snap = backend.snapshot().await.unwrap();
        assert_eq!(snap.power_mode, PowerMode::Turbo);
        // Turbo 后温度应明显高于办公模式
        assert!(snap.cpu.temp_c.unwrap() > 60.0);

        assert!(backend.set_fan_duty(FanIndex::Cpu, 101).await.is_err());
    }
}
