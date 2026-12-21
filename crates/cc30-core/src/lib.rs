//! CC30 控制中心核心库。
//!
//! 本 crate 为平台无关层：领域模型、配置持久化、事件与 Tokio 监控服务。
//! 硬件访问由 [`cc30_core::backend::HwBackend`] trait 抽象，具体后端见 cc30-hal。

pub mod backend;
pub mod config;
pub mod events;
pub mod model;
pub mod service;

pub use backend::HwBackend;
pub use config::AppConfig;
pub use model::*;
