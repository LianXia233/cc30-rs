//! Tokio 监控服务：周期轮询硬件快照 + 异步命令执行，通过 watch/broadcast 通道与 UI 解耦。

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{broadcast, mpsc, watch};

use crate::backend::HwBackend;
use crate::events::ServiceEvent;
use crate::model::*;

/// 发往监控服务的控制命令。
#[derive(Debug, Clone)]
pub enum Command {
    SetPowerMode(PowerMode),
    SetFanMode(FanMode),
    SetFanCurve { fan: FanIndex, curve: FanCurve },
    SetChargeLimit(ChargeLimit),
    SetKeyboardBacklight(BacklightState),
    SetGpuMode(GpuMode),
    ApplyFlexikey(FlexikeyConfig),
    SetBlueLight(u8),
}

impl Command {
    /// 命令的可读描述（用于通知与日志）。
    pub fn describe(&self) -> String {
        match self {
            Command::SetPowerMode(m) => format!("电源模式 → {}", m.label()),
            Command::SetFanMode(mode) => format!("风扇模式 → {}", mode.label()),
            Command::SetFanCurve { fan, .. } => format!("{} 自定义曲线", fan.label()),
            Command::SetChargeLimit(l) => {
                if l.enabled {
                    format!("Flexicharger 开启 {}%-{}%", l.start_pct, l.stop_pct)
                } else {
                    "Flexicharger 关闭".to_string()
                }
            }
            Command::SetKeyboardBacklight(_) => "键盘背光".to_string(),
            Command::SetGpuMode(m) => format!("GPU 输出 → {}", m.label()),
            Command::ApplyFlexikey(cfg) => {
                if cfg.enabled {
                    format!("Flexikey 已应用 {} 条映射", cfg.mappings.iter().filter(|m| m.enabled).count())
                } else {
                    "Flexikey 过滤驱动已停用".to_string()
                }
            }
            Command::SetBlueLight(level) => {
                if *level == 0 {
                    "护眼蓝光过滤关闭".to_string()
                } else {
                    format!("护眼蓝光过滤 → {level}%")
                }
            }
        }
    }
}

/// 监控服务句柄：UI / headless 客户端持有。
/// 事件接收端不可克隆（每条事件只送达一个接收者），需要多路订阅时先 `event_rx.resubscribe()`。
pub struct ServiceHandle {
    /// 最新监控快照（None 表示尚未完成首次采集）
    pub snapshot_rx: watch::Receiver<Option<MonitorSnapshot>>,
    /// 发送控制命令
    pub command_tx: mpsc::Sender<Command>,
    /// 服务事件流（日志、toast 通知）
    pub event_rx: broadcast::Receiver<ServiceEvent>,
    /// 硬件后端名称（创建服务时同步取得，UI 直接读取，不依赖事件时序）
    pub backend_name: String,
}

/// 启动监控服务循环。
///
/// 返回服务句柄；内部任务在 Tokio 运行时中持续运行。
pub fn spawn_service(
    backend: Arc<dyn HwBackend>,
    refresh_interval: Duration,
) -> (ServiceHandle, tokio::task::JoinHandle<()>) {
    let (snapshot_tx, snapshot_rx) = watch::channel(None::<MonitorSnapshot>);
    let (command_tx, mut command_rx) = mpsc::channel::<Command>(64);
    let (event_tx, event_rx) = broadcast::channel::<ServiceEvent>(128);

    let backend_name = backend.name();
    let _ = event_tx.send(ServiceEvent::BackendReady { backend: backend_name.to_string() });

    let join = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(refresh_interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    match backend.snapshot().await {
                        Ok(mut snap) => {
                            snap.timestamp_ms = now_ms();
                            snapshot_tx.send_replace(Some(snap));
                        }
                        Err(e) => {
                            let _ = event_tx.send(ServiceEvent::CommandFailed {
                                description: "采集监控快照".to_string(),
                                error: e.to_string(),
                            });
                        }
                    }
                }
                Some(cmd) = command_rx.recv() => {
                    let description = cmd.describe();
                    let result = execute_command(&*backend, &cmd).await;
                    let event = match result {
                        Ok(()) => ServiceEvent::CommandOk { description },
                        Err(e) => ServiceEvent::CommandFailed { description, error: e.to_string() },
                    };
                    let _ = event_tx.send(event);
                    // 命令可能改变状态（如风扇模式），立即刷新一次快照
                    if let Ok(mut snap) = backend.snapshot().await {
                        snap.timestamp_ms = now_ms();
                        snapshot_tx.send_replace(Some(snap));
                    }
                }
                else => break,
            }
        }

        let _ = backend.shutdown().await;
        let _ = event_tx.send(ServiceEvent::Stopped);
    });

    (
        ServiceHandle {
            snapshot_rx,
            command_tx,
            event_rx,
            backend_name: backend_name.to_string(),
        },
        join,
    )
}

/// 执行单条控制命令。
async fn execute_command(backend: &dyn HwBackend, cmd: &Command) -> anyhow::Result<()> {
    match cmd {
        Command::SetPowerMode(m) => backend.set_power_mode(*m).await,
        Command::SetFanMode(mode) => backend.set_fan_mode(*mode).await,
        Command::SetFanCurve { fan, curve } => backend.set_fan_curve(*fan, curve).await,
        Command::SetChargeLimit(l) => backend.set_charge_limit(*l).await,
        Command::SetKeyboardBacklight(s) => backend.set_keyboard_backlight(s).await,
        Command::SetGpuMode(m) => backend.set_gpu_mode(*m).await,
        Command::ApplyFlexikey(cfg) => backend.apply_flexikey(cfg).await,
        Command::SetBlueLight(level) => backend.set_blue_light(*level).await,
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU8, Ordering};

    /// 测试桩后端：返回固定快照并记录命令。
    struct StubBackend {
        command_count: AtomicU8,
    }

    #[async_trait::async_trait]
    impl HwBackend for StubBackend {
        fn name(&self) -> &'static str {
            "stub"
        }

        fn capabilities(&self) -> Capabilities {
            Capabilities { fan_control: true, ..Default::default() }
        }

        async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot> {
            let mut snap = MonitorSnapshot::default();
            snap.cpu.temp_c = Some(55.0);
            snap.fans[0].rpm = Some(2400);
            Ok(snap)
        }

        async fn set_power_mode(&self, _mode: PowerMode) -> anyhow::Result<()> {
            self.command_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[tokio::test]
    async fn 服务轮询与命令执行() {
        let backend = Arc::new(StubBackend { command_count: AtomicU8::new(0) });
        let (mut handle, join) = spawn_service(backend, Duration::from_millis(10));

        // 等待首帧快照
        let mut rx = handle.snapshot_rx.clone();
        rx.mark_changed();
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if rx.changed().await.is_err() {
                    panic!("快照通道关闭");
                }
                if rx.borrow().is_some() {
                    break;
                }
            }
        })
        .await
        .expect("未收到首帧快照");
        assert_eq!(rx.borrow().as_ref().unwrap().cpu.temp_c, Some(55.0));

        // 发送命令并等待生效
        handle.command_tx.send(Command::SetPowerMode(PowerMode::Performance)).await.unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Ok(ev) = handle.event_rx.recv().await {
                    if matches!(ev, ServiceEvent::CommandOk { .. }) {
                        break;
                    }
                }
            }
        })
        .await
        .expect("未收到命令成功事件");

        join.abort();
    }
}
