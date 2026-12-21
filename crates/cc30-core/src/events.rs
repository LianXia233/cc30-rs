//! 服务事件：监控服务向 UI/日志推送的通知。

use serde::{Deserialize, Serialize};

/// 监控服务事件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServiceEvent {
    /// 后端已就绪（含后端名称与能力）
    BackendReady { backend: String },
    /// 命令执行成功
    CommandOk { description: String },
    /// 命令执行失败
    CommandFailed { description: String, error: String },
    /// 服务已停止
    Stopped,
}

impl ServiceEvent {
    /// 生成适合日志/通知中心的摘要文本。
    pub fn summary(&self) -> String {
        match self {
            ServiceEvent::BackendReady { backend } => format!("硬件后端就绪：{backend}"),
            ServiceEvent::CommandOk { description } => format!("已应用：{description}"),
            ServiceEvent::CommandFailed { description, error } => {
                format!("应用失败：{description} —— {error}")
            }
            ServiceEvent::Stopped => "监控服务已停止".to_string(),
        }
    }
}
