//! 硬件抽象 trait：所有平台后端（Windows/Linux/macOS/Mock）实现此接口。

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::model::*;

/// 硬件后端统一接口。
///
/// 全部方法为异步：同步后端（如 sysfs 读取）内部可直接返回，
/// 涉及 WMI/IOCTL 的调用可在线程池中执行而不阻塞 UI。
#[async_trait]
pub trait HwBackend: Send + Sync {
    /// 后端名称（用于日志与设置页显示）
    fn name(&self) -> &'static str;

    /// 当前平台能力集合（决定 UI 控件的可用态）
    fn capabilities(&self) -> Capabilities;

    /// 采集一次完整的监控快照
    async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot>;

    /// 切换电源模式
    async fn set_power_mode(&self, _mode: PowerMode) -> anyhow::Result<()> {
        Err(unsupported("电源模式"))
    }

    /// 设置风扇模式（自动/最大/静音/自定义，原版为全局模式）
    async fn set_fan_mode(&self, _mode: FanMode) -> anyhow::Result<()> {
        Err(unsupported("风扇模式"))
    }

    /// 设置指定风扇的自定义曲线（T2/D2/T3/D3）
    async fn set_fan_curve(&self, _fan: FanIndex, _curve: &FanCurve) -> anyhow::Result<()> {
        Err(unsupported("自定义风扇曲线"))
    }

    /// 设置电池充电阈值（Flexicharger，含启用/停用）
    async fn set_charge_limit(&self, _limit: ChargeLimit) -> anyhow::Result<()> {
        Err(unsupported("电池养护"))
    }

    /// 应用护眼蓝光过滤强度（0 关闭，1-100 强度）
    async fn set_blue_light(&self, _level: u8) -> anyhow::Result<()> {
        Err(unsupported("护眼蓝光过滤"))
    }

    /// 设置键盘背光
    async fn set_keyboard_backlight(&self, _state: &BacklightState) -> anyhow::Result<()> {
        Err(unsupported("键盘背光"))
    }

    /// 切换 GPU 输出模式（通常需重启生效）
    async fn set_gpu_mode(&self, _mode: GpuMode) -> anyhow::Result<()> {
        Err(unsupported("GPU 切换"))
    }

    /// 应用 Flexikey 键盘重映射配置（通过 kb.dll 过滤驱动）
    async fn apply_flexikey(&self, _cfg: &FlexikeyConfig) -> anyhow::Result<()> {
        Err(unsupported("Flexikey"))
    }

    /// 优雅释放（如退出风扇托管，交还 EC 自动控制）
    async fn shutdown(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

/// 标准化"当前平台不支持"错误。
pub fn unsupported(feature: &str) -> anyhow::Error {
    anyhow::anyhow!(format!("当前平台/后端不支持：{feature}"))
}

/// 后端选择策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BackendKind {
    /// 按编译目标与运行环境自动选择
    #[default]
    Auto,
    Mock,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            BackendKind::Auto => "自动",
            BackendKind::Mock => "模拟",
        }
    }
}
