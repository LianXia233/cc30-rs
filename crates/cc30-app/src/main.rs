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
    // GUI 子系统下无控制台，先把诊断输出重定向到日志文件（必须在任何输出之前）
    redirect_output_to_log();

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

    // 后端选择：显式 --mock 或 Auto 平台探测（失败即报错，不回退模拟数据）
    let backend_kind = if force_mock { BackendKind::Mock } else { BackendKind::Auto };
    let backend = match create_backend(backend_kind) {
        Ok(backend) => backend,
        Err(e) => {
            let msg = format!(
                "无法初始化硬件后端：\n{e:#}\n\n解决方法：\n  1. 以管理员身份运行：cc30 --install-drivers\n  2. 首次安装过滤驱动后重启系统\n  3. 在设备管理器确认存在 ACPI\\CLV0001 设备\n\n诊断日志：%LOCALAPPDATA%\\cc30\\logs\\cc30.log"
            );
            fatal_error(&msg);
            anyhow::bail!("{e:#}");
        }
    };
    let interval = Duration::from_millis(config.refresh_interval_ms);

    if headless {
        run_headless(backend, interval)
    } else {
        run_gui(config, backend, interval)
    }
}

/// Windows 发布构建（GUI 子系统）没有控制台，`eprintln!` 的诊断信息会被丢弃。
/// 将 stdout/stderr 重定向到 `%LOCALAPPDATA%\cc30\logs\cc30.log`（超过 4MB 自动重建），
/// 使驱动预装、后端回退原因、panic 信息均可查看。
///
/// 仅当进程没有有效 stderr（双击/资源管理器启动）时才重定向；
/// 从控制台启动时保留控制台输出，便于 `--install-drivers` / `--headless` 使用。
#[cfg(all(target_os = "windows", not(debug_assertions)))]
fn redirect_output_to_log() {
    use std::fs::OpenOptions;
    use std::os::windows::io::AsRawHandle;

    extern "system" {
        fn GetStdHandle(nstdhandle: u32) -> isize;
        fn SetStdHandle(nstdhandle: u32, hhandle: isize) -> i32;
    }

    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5; // (DWORD)-11
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4; // (DWORD)-12
    const INVALID_HANDLE_VALUE: isize = -1;

    // 已有控制台或被重定向（如从终端启动）时不处理
    let current = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
    if current != 0 && current != INVALID_HANDLE_VALUE {
        return;
    }

    let Some(base) = dirs::data_local_dir() else { return };
    let dir = base.join("cc30").join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("cc30.log");
    let truncated = std::fs::metadata(&path)
        .map(|m| m.len() > 4 * 1024 * 1024)
        .unwrap_or(false);
    let open = if truncated {
        OpenOptions::new().create(true).write(true).truncate(true).open(&path)
    } else {
        OpenOptions::new().create(true).append(true).open(&path)
    };
    let Ok(file) = open else { return };
    let handle = file.as_raw_handle() as isize;
    // 进程生命周期内保持句柄有效
    std::mem::forget(file);
    unsafe {
        SetStdHandle(STD_OUTPUT_HANDLE, handle);
        SetStdHandle(STD_ERROR_HANDLE, handle);
    }
}

/// 非 Windows 发布构建或 debug 构建无需重定向。
#[cfg(not(all(target_os = "windows", not(debug_assertions))))]
fn redirect_output_to_log() {}

/// 以可见方式报告致命错误：Windows 发布版（无控制台）弹系统错误对话框，其余输出到 stderr。
#[cfg(target_os = "windows")]
fn fatal_error(msg: &str) {
    #[cfg(not(debug_assertions))]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        extern "system" {
            fn MessageBoxW(
                hwnd: isize,
                text: *const u16,
                caption: *const u16,
                utype: u32,
            ) -> i32;
        }

        const MB_ICONERROR: u32 = 0x0000_0010;
        let text: Vec<u16> =
            OsStr::new(msg).encode_wide().chain(std::iter::once(0)).collect();
        let caption: Vec<u16> = OsStr::new("CC30 控制中心")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MessageBoxW(0, text.as_ptr(), caption.as_ptr(), MB_ICONERROR);
        }
        return;
    }
    #[cfg(debug_assertions)]
    eprintln!("[cc30] {msg}");
}

#[cfg(not(target_os = "windows"))]
fn fatal_error(msg: &str) {
    eprintln!("[cc30] {msg}");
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
