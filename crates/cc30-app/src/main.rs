//! cc30 入口：GUI 模式（GPUI）与 headless 守护模式（纯 Tokio）。
//!
//! 用法：
//! - `cc30`              启动图形界面
//! - `cc30 --headless`   无界面守护模式，向 stdout 打印监控快照（适配无显示环境/远程调试）
//! - `cc30 --mock`       强制使用模拟硬件后端
//! - `cc30 --install-drivers` 预装内置官方驱动（AcpiBridge / HKKbdFltr / HKMouFltr，仅 Windows）
//! - `cc30 --interval=N` 覆盖监控轮询间隔（毫秒）

// Windows 发布构建使用 GUI 子系统，双击启动不弹出控制台窗口；debug 构建保留控制台便于调试。
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod bridge;
mod ui;

use std::sync::Arc;
use std::time::Duration;

use cc30_core::backend::BackendKind;
use cc30_core::config::AppConfig;
use cc30_hal::create_backend;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|a| a == "--headless");
    let force_mock = args.iter().any(|a| a == "--mock");
    let install_drivers = args.iter().any(|a| a == "--install-drivers");

    if install_drivers {
        #[cfg(target_os = "windows")]
        {
            cc30_hal::drivers::ensure_installed()?;
            println!("[cc30] 官方驱动预装完成（AcpiBridge / HKKbdFltr / HKMouFltr）");
            return Ok(());
        }
        #[cfg(not(target_os = "windows"))]
        {
            anyhow::bail!("--install-drivers 仅支持 Windows");
        }
    }
    let interval_ms = args
        .iter()
        .find_map(|a| a.strip_prefix("--interval="))
        .and_then(|v| v.parse::<u64>().ok());

    let mut config = AppConfig::load();
    if let Some(ms) = interval_ms {
        config.refresh_interval_ms = ms.clamp(200, 10_000);
    }

    // 后端选择：显式 --mock 或 Auto 平台探测（探测失败自动回退 Mock）
    let backend_kind = if force_mock { BackendKind::Mock } else { BackendKind::Auto };
    let backend = create_backend(backend_kind);
    let interval = Duration::from_millis(config.refresh_interval_ms);

    if headless {
        run_headless(backend, interval)
    } else {
        run_gui(config, backend, interval)
    }
}

/// headless 守护模式：轮询快照并打印，Ctrl-C 优雅退出。
fn run_headless(backend: Arc<dyn cc30_core::HwBackend>, interval: Duration) -> anyhow::Result<()> {
    let bridge = bridge::RuntimeBridge::new()?;
    println!("[cc30] headless 模式启动（后端：{}，间隔 {}ms）", backend.name(), interval.as_millis());
    bridge.block_on(async move {
        let (handle, _task) = cc30_core::service::spawn_service(backend, interval);
        let mut event_rx = handle.event_rx.resubscribe();
        let sigint = tokio::signal::ctrl_c();
        tokio::pin!(sigint);

        tokio::spawn(async move {
            loop {
                match event_rx.recv().await {
                    Ok(ev) => println!("[cc30][事件] {}", ev.summary()),
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    Err(_) => continue,
                }
            }
        });

        let mut snapshot_rx = handle.snapshot_rx.clone();
        snapshot_rx.mark_changed();
        loop {
            tokio::select! {
                _ = &mut sigint => {
                    println!("\n[cc30] 收到退出信号");
                    break;
                }
                _ = snapshot_rx.changed() => {
                    if let Some(snap) = snapshot_rx.borrow().clone() {
                        print_snapshot(&snap);
                    }
                }
            }
        }
        Ok(())
    })
}

/// 单行打印一帧快照。
fn print_snapshot(snap: &cc30_core::MonitorSnapshot) {
    let cpu = fmt_opt_f(&snap.cpu.temp_c, "°C");
    let cpu_u = fmt_opt_f(&snap.cpu.usage_pct, "%");
    let gpu = fmt_opt_f(&snap.gpu.temp_c, "°C");
    let f1 = fmt_opt_u(&snap.fans[0].rpm, "rpm");
    let f2 = fmt_opt_u(&snap.fans[1].rpm, "rpm");
    let bat = snap
        .battery
        .pct
        .map(|p| format!("{p}%{}", if snap.battery.charging == Some(true) { "(充电中)" } else { "" }))
        .unwrap_or_else(|| "无".into());
    println!(
        "[{ts}] CPU {cpu}/{u} | GPU({vendor}) {gpu} | 风扇 {f1}/{f2} | 电池 {bat} | 模式 {mode}",
        ts = snap.timestamp_ms,
        cpu = cpu,
        u = cpu_u,
        vendor = snap.gpu.vendor.label(),
        gpu = gpu,
        f1 = f1,
        f2 = f2,
        bat = bat,
        mode = snap.power_mode.label(),
    );
}

fn fmt_opt_f(v: &Option<f32>, unit: &str) -> String {
    v.map(|x| format!("{x:.1}{unit}")).unwrap_or_else(|| format!("--{unit}"))
}

fn fmt_opt_u(v: &Option<u32>, unit: &str) -> String {
    v.map(|x| format!("{x}{unit}")).unwrap_or_else(|| format!("--{unit}"))
}

/// GUI 模式：启动 GPUI 应用与 Tokio 监控服务。
fn run_gui(
    config: AppConfig,
    backend: Arc<dyn cc30_core::HwBackend>,
    interval: Duration,
) -> anyhow::Result<()> {
    use gpui::AppContext as _;

    let bridge = bridge::RuntimeBridge::new()?;
    let handle = bridge.start_service(backend, interval);

    gpui::Application::new().run(move |cx: &mut gpui::App| {
        let result = cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(
                    None,
                    gpui::size(gpui::px(1180.0), gpui::px(760.0)),
                    cx,
                ))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("CC30 控制中心".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_window, cx| cx.new(|cx| ui::RootView::new(config, handle, cx)),
        );
        match result {
            Ok(_) => cx.activate(true),
            Err(e) => eprintln!("[cc30] 创建主窗口失败：{e}"),
        }
    });
    Ok(())
}
