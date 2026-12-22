//! 硬件后端工厂：按运行平台自动检测并分支，亦可显式指定 Mock 后端。

use std::sync::Arc;

use anyhow::Context;
use cc30_core::backend::{BackendKind, HwBackend};

pub mod dchu;
pub mod mock;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod drivers;
#[cfg(target_os = "windows")]
mod vendor;
#[cfg(target_os = "windows")]
pub mod windows;

/// 创建硬件后端。
///
/// - `Mock`：显式模拟后端，仅用于开发/演示；界面会明确标注"模拟数据"，不冒充真实硬件。
/// - `Auto`：选择当前平台原生后端。初始化失败时返回真实错误原因，
///   **绝不静默回退模拟数据**——宁可明确报错，也不展示假信息。
pub fn create_backend(kind: BackendKind) -> anyhow::Result<Arc<dyn HwBackend>> {
    match kind {
        BackendKind::Mock => Ok(Arc::new(mock::MockBackend::new())),
        BackendKind::Auto => create_auto_backend(),
    }
}

#[allow(unused_variables)]
fn create_auto_backend() -> anyhow::Result<Arc<dyn HwBackend>> {
    // 平台检测分支：每个平台只使用原生后端，失败如实上报原因
    #[cfg(target_os = "windows")]
    {
        // 首次运行自动预装官方驱动（AcpiBridge 与 Flexikey 键鼠过滤驱动），已安装则跳过。
        // 预装失败不阻断后续探测（驱动可能已存在），但会并入最终错误信息。
        let driver_note = match drivers::ensure_installed() {
            Ok(()) => None,
            Err(e) => {
                eprintln!("[cc30-hal] 官方驱动预装失败：{e}");
                Some(format!("官方驱动预装失败：{e}"))
            }
        };
        windows::WindowsBackend::new()
            .map(|b| Arc::new(b) as Arc<dyn HwBackend>)
            .context("AcpiBridge 后端初始化失败")
            .or_else(|e| {
                if let Some(note) = driver_note {
                    Err(e.context(note))
                } else {
                    Err(e)
                }
            })
    }
    #[cfg(target_os = "linux")]
    {
        linux::LinuxBackend::probe()
            .map(|b| Arc::new(b) as Arc<dyn HwBackend>)
            .context("Linux 原生后端探测失败")
    }
    #[cfg(target_os = "macos")]
    {
        macos::MacOsBackend::probe()
            .map(|b| Arc::new(b) as Arc<dyn HwBackend>)
            .context("macOS 原生后端探测失败")
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        anyhow::bail!("当前平台没有原生硬件后端")
    }
}
