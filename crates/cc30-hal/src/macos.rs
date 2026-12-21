//! macOS 后端：低成本兼容策略——暂以 IOKit SMC 之外的通用探测为主，
//! 未探测到可用传感器时由工厂层回退 Mock。
//!
//! 说明：macOS 无公开的 sysfs/hwmon 等价物，SMC 键值读取需 IOKit FFI，
//! 此处仅实现探测入口与降级语义，保持三平台编译与行为一致。

use anyhow::bail;
use async_trait::async_trait;
use cc30_core::backend::HwBackend;
use cc30_core::model::*;

/// macOS 后端（当前为降级实现）。
pub struct MacOsBackend;

impl MacOsBackend {
    /// 探测：当前版本在无法保证数据质量时返回错误，交由工厂层回退 Mock。
    pub fn probe() -> anyhow::Result<Self> {
        bail!("macOS 原生传感器探测尚未实现（低成本兼容策略：回退 Mock）")
    }
}

#[async_trait]
impl HwBackend for MacOsBackend {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot> {
        anyhow::bail!("macOS 后端未启用")
    }
}
