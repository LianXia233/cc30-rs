//! Tokio 与 GPUI 双运行时桥接。
//!
//! Tokio 独立线程运行（监控服务/定时器/IO），GPUI 主线程渲染；
//! 两侧通过 `tokio::sync::watch`（快照）与 `mpsc`（命令）通道通信，
//! 这些同步原语不依赖 Tokio 反应器，可在 GPUI 的后台执行器中 await。

use std::time::Duration;

use cc30_core::backend::HwBackend;
use cc30_core::service::{spawn_service, ServiceHandle};
use std::sync::Arc;

/// Tokio 运行时持有者。
pub struct RuntimeBridge {
    rt: tokio::runtime::Runtime,
}

impl RuntimeBridge {
    /// 创建独立线程的多线程 Tokio 运行时。
    pub fn new() -> anyhow::Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("cc30-tokio")
            .enable_all()
            .build()?;
        Ok(Self { rt })
    }

    /// 在运行时内启动监控服务，返回句柄（句柄可安全跨线程交给 GPUI）。
    pub fn start_service(
        &self,
        backend: Arc<dyn HwBackend>,
        interval: Duration,
    ) -> ServiceHandle {
        self.rt.block_on(async { spawn_service(backend, interval).0 })
    }

    /// 在运行时内执行一段异步代码（用于 headless 模式主循环）。
    pub fn block_on<F, T>(&self, fut: F) -> T
    where
        F: std::future::Future<Output = T>,
    {
        self.rt.block_on(fut)
    }
}
