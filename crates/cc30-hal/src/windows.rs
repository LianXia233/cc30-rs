//! Windows 原生后端：WMI 标准类监控 + powercfg 电源方案。
//!
//! 监控数据来自 Windows 自带的 WMI 类（MSAcpi_ThermalZoneTemperature、
//! Win32_Processor、Win32_Battery），不依赖具体 OEM。
//! 厂商专有控制（Insyde/CLEVO EC 风扇、超频、背光等）通过
//! `InsydeWmiProvider` 钩子预留：提供厂商 WMI 类描述文件后即可启用，
//! 未配置时对应能力如实报告为不可用，不伪造成功。

use std::process::Command;

use async_trait::async_trait;
use cc30_core::backend::{unsupported, HwBackend};
use cc30_core::model::*;
use wmi::COMLibrary;

/// WMI 查询结果结构（字段名与 WMI 属性一致）。
#[allow(non_snake_case)]
mod wmi_classes {
    use serde::Deserialize;

    #[derive(Deserialize, Debug)]
    #[serde(rename = "Win32_Processor")]
    pub struct Win32Processor {
        #[serde(rename = "LoadPercentage")]
        pub load_percentage: Option<u16>,
        #[serde(rename = "CurrentClockSpeed")]
        pub current_clock_speed: Option<u32>,
        #[serde(rename = "Name")]
        pub name: Option<String>,
    }

    #[derive(Deserialize, Debug)]
    #[serde(rename = "MSAcpi_ThermalZoneTemperature")]
    pub struct ThermalZone {
        #[serde(rename = "CurrentTemperature")]
        pub current_temperature: u32,
        #[serde(rename = "InstanceName")]
        pub instance_name: Option<String>,
    }

    #[derive(Deserialize, Debug)]
    #[serde(rename = "Win32_Battery")]
    pub struct Win32Battery {
        #[serde(rename = "EstimatedChargeRemaining")]
        pub estimated_charge_remaining: Option<u8>,
        #[serde(rename = "BatteryStatus")]
        pub battery_status: Option<u8>,
    }
}

/// Windows 后端。
pub struct WindowsBackend {
    wmi: wmi::WMIConnection,
}

/// Windows 标准电源方案 GUID（系统内置，非本程序硬编码路径类资源）。
const GUID_POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const GUID_HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

impl WindowsBackend {
    /// 初始化 COM 与 WMI 连接。
    pub fn new() -> anyhow::Result<Self> {
        let com = COMLibrary::inproc()?;
        Ok(Self { wmi: wmi::WMIConnection::new(com.into())? })
    }
}

#[async_trait]
impl HwBackend for WindowsBackend {
    fn name(&self) -> &'static str {
        "windows-wmi"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            fan_control: false, // 需 Insyde/CLEVO WMI 提供者（见 InsydeWmiProvider 钩子）
            power_mode: true,
            overclocking: false, // 需厂商 EC 接口，避免未授权操作
            gpu_switch: false,
            battery_limit: false, // 部分机型由 EC 暴露，需厂商提供者
            keyboard_backlight: false,
        }
    }

    async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot> {
        // WMI 调用是阻塞 COM 调用，放线程池避免卡住异步运行时
        let wmi_snapshot = {
            let this = &self;
            tokio::task::spawn_blocking(move || this.collect_wmi_snapshot()).await???
        };

        Ok(MonitorSnapshot {
            timestamp_ms: 0,
            cpu: wmi_snapshot.cpu,
            gpu: GpuStatus::default(),
            fans: [FanStatus::default(), FanStatus::default()],
            battery: wmi_snapshot.battery,
            power_mode: PowerMode::Office,
            gpu_mode: GpuMode::Hybrid,
            capabilities: self.capabilities(),
        })
    }

    async fn set_power_mode(&self, mode: PowerMode) -> anyhow::Result<()> {
        let guid = match mode {
            PowerMode::Quiet => GUID_POWER_SAVER,
            PowerMode::Office => GUID_BALANCED,
            PowerMode::Game | PowerMode::Turbo => GUID_HIGH_PERFORMANCE,
        };
        // powercfg 是系统标准工具，交由 CreateProcess 按 PATH/System32 解析
        let output = tokio::task::spawn_blocking(move || {
            Command::new("powercfg").args(["/setactive", guid]).output()
        })
        .await??;
        if !output.status.success() {
            anyhow::bail!("powercfg 退出码 {:?}（方案 GUID 可能不存在）", output.status.code());
        }
        Ok(())
    }
}

impl WindowsBackend {
    /// 阻塞地采集一轮 WMI 数据。
    fn collect_wmi_snapshot(&self) -> anyhow::Result<WmiSnapshot> {
        let cpu = self
            .wmi
            .query::<wmi_classes::Win32Processor>("SELECT LoadPercentage, CurrentClockSpeed, Name FROM Win32_Processor")
            .ok()
            .and_then(|v| v.into_iter().next())
            .map(|p| CpuStatus {
                usage_pct: p.load_percentage.map(|v| v as f32),
                freq_ghz: p.current_clock_speed.map(|v| v as f32 / 1000.0),
                temp_c: None,
            })
            .unwrap_or_default();

        let temp = self
            .wmi
            .query::<wmi_classes::ThermalZone>("SELECT CurrentTemperature, InstanceName FROM MSAcpi_ThermalZoneTemperature")
            .ok()
            .and_then(|zones| {
                zones
                    .into_iter()
                    .filter(|z| z.current_temperature > 0 && z.current_temperature < 30_000)
                    .map(|z| z.current_temperature as f32 / 10.0)
                    .next_by_max()
            });

        let battery = self
            .wmi
            .query::<wmi_classes::Win32Battery>("SELECT EstimatedChargeRemaining, BatteryStatus FROM Win32_Battery")
            .ok()
            .and_then(|v| v.into_iter().next())
            .map(|b| BatteryStatus {
                pct: b.estimated_charge_remaining,
                // BatteryStatus 2 = 交流供电未放电
                charging: b.battery_status.map(|s| s == 2),
                charge_limit: None,
            })
            .unwrap_or_default();

        let mut c = cpu;
        if c.temp_c.is_none() {
            c.temp_c = temp;
        }

        Ok(WmiSnapshot { cpu: c, battery })
    }
}

struct WmiSnapshot {
    cpu: CpuStatus,
    battery: BatteryStatus,
}

/// 小工具：取迭代器最大值。
trait NextByMax: Iterator {
    fn next_by_max(self) -> Option<Self::Item>;
}

impl<I: Iterator<Item = f32>> NextByMax for I {
    fn next_by_max(mut self) -> Option<f32> {
        let mut best: Option<f32> = None;
        for v in self {
            best = Some(match best {
                Some(b) if b >= v => b,
                _ => v,
            });
        }
        best
    }
}

/// Insyde/CLEVO 厂商 WMI 提供者钩子（预留）。
///
/// 原厂驱动（AcpiBridge.sys + InsydeDCHU）暴露的 WMI 类名与机型相关。
/// 拿到对应设备后，按其文档在此登记 namespace/class/method，
/// 即可启用风扇占空比、充电阈值、键盘背光与超频等控制能力。
/// 出于安全与合规考虑，默认不做任何猜测式调用。
pub struct InsydeWmiProvider {
    pub namespace: String,
}

impl InsydeWmiProvider {
    #[allow(dead_code)]
    fn probe_unsupported(&self) -> anyhow::Error {
        unsupported("Insyde 厂商 WMI 提供者尚未登记")
    }
}
