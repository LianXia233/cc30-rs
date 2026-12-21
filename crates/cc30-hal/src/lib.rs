//! 硬件后端工厂：按运行平台自动检测并分支，亦可显式指定 Mock 后端。

use std::sync::Arc;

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
/// - `Auto`：优先选择原生平台后端，探测失败时回退 Mock，保证程序永远可运行；
/// - `Mock`：强制模拟后端，用于开发、演示与无特权环境。
pub fn create_backend(kind: BackendKind) -> Arc<dyn HwBackend> {
    match kind {
        BackendKind::Mock => Arc::new(mock::MockBackend::new()),
        BackendKind::Auto => create_auto_backend(),
    }
}

#[allow(unused_variables)]
fn create_auto_backend() -> Arc<dyn HwBackend> {
    // 平台检测分支：每个平台先探测可用性，失败则落回下一级
    #[cfg(target_os = "linux")]
    {
        match linux::LinuxBackend::probe() {
            Ok(backend) => return Arc::new(backend),
            Err(e) => eprintln!("[cc30-hal] Linux 原生后端探测失败，回退 Mock：{e}"),
        }
    }
    #[cfg(target_os = "windows")]
    {
        // 首次运行自动预装官方驱动（AcpiBridge 与 Flexikey 键鼠过滤驱动），已安装则跳过
        if let Err(e) = drivers::ensure_installed() {
            eprintln!("[cc30-hal] 官方驱动预装失败，将尝试直接使用现有驱动：{e}");
        }
        match windows::WindowsBackend::new() {
            Ok(backend) => return Arc::new(backend),
            Err(e) => eprintln!("[cc30-hal] Windows AcpiBridge/DCHU 后端初始化失败，回退 Mock：{e}"),
        }
    }
    #[cfg(target_os = "macos")]
    {
        // macOS：低成本兼容——暂仅提供 Mock 数据通道
        if let Ok(backend) = macos::MacOsBackend::probe() {
            return Arc::new(backend);
        }
    }
    Arc::new(mock::MockBackend::new())
}
