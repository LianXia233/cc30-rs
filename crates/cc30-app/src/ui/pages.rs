//! 功能页面渲染：复刻原版 CC30 的各设置面板。

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use cc30_core::model::*;
use cc30_core::service::Command;

use super::icons::IconKind;
use super::theme::{FontSize, Motion, Theme};
use super::widgets::*;
use super::RootView;

/// 从快照安全取值的工具。
fn snap<'a>(view: &'a RootView) -> Option<&'a MonitorSnapshot> {
    view.snapshot.as_ref()
}

/// 未获取快照时的占位（呼吸动画）。
fn loading() -> AnyElement {
    div()
        .p_8()
        .child(
            div()
                .text_size(px(FontSize::MD))
                .text_color(rgb(Theme::TEXT_DIM))
                .child("正在连接硬件服务…")
                .with_animation(
                    SharedString::from("loading-pulse"),
                    Motion::pulse(),
                    |el, t| el.opacity(t),
                ),
        )
        .into_any_element()
}

// ============ 仪表盘 ============

pub fn render_dashboard(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };

    let cpu_temp = s.cpu.temp_c;
    let cpu_temp_color = cpu_temp.map(Theme::temp_color).unwrap_or(Theme::TEXT_DIM);
    let gpu_temp_color = s.gpu.temp_c.map(Theme::temp_color).unwrap_or(Theme::TEXT_DIM);

    let power_cards: Vec<AnyElement> = PowerMode::all()
        .into_iter()
        .map(|mode| {
            let selected = mode == s.power_mode;
            mode_card(
                match mode {
                    PowerMode::Quiet => "pw-quiet",
                    PowerMode::PowerSaving => "pw-saving",
                    PowerMode::Performance => "pw-perf",
                    PowerMode::Entertainment => "pw-ent",
                },
                mode.label(),
                mode.description(),
                selected,
                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.send(Command::SetPowerMode(mode), cx);
                }),
            )
            .into_any_element()
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap_4()
        // 四象限指标
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(stat_card(
                    IconKind::Thermometer,
                    "CPU 温度",
                    cpu_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "--".into()),
                    s.cpu.freq_ghz.map(|f| format!("{f:.2} GHz")).unwrap_or_default(),
                    cpu_temp_color,
                    cpu_temp.map(|t| (t - 30.0) / 60.0),
                ))
                .child(stat_card(
                    IconKind::Cpu,
                    "CPU 占用",
                    s.cpu.usage_pct.map(|u| format!("{u:.0}%")).unwrap_or_else(|| "--".into()),
                    "",
                    Theme::ACCENT,
                    s.cpu.usage_pct.map(|u| u / 100.0),
                ))
                .child(stat_card(
                    IconKind::Monitor,
                    format!("GPU · {}", s.gpu.vendor.label()),
                    s.gpu.temp_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "--".into()),
                    s.gpu
                        .power_watts
                        .map(|p| format!("{p:.0} W"))
                        .unwrap_or_default(),
                    gpu_temp_color,
                    s.gpu.temp_c.map(|t| (t - 30.0) / 70.0),
                ))
                .child(stat_card(
                    IconKind::Battery,
                    "电池",
                    s.battery.pct.map(|p| format!("{p}%")).unwrap_or_else(|| "--".into()),
                    if s.battery.charging == Some(true) { "充电中" } else { "电池供电" },
                    if s.battery.charging == Some(true) { Theme::OK } else { Theme::TEXT_DIM },
                    s.battery.pct.map(|p| p as f32 / 100.0),
                )),
        )
        // 风扇速览
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(stat_card(
                    IconKind::Fan,
                    "CPU 风扇",
                    s.fans[0].rpm.map(|r| format!("{r}")).unwrap_or_else(|| "--".into()),
                    "RPM",
                    Theme::ACCENT,
                    // EC 未上报占空比（0/None）时不渲染仪表条
                    s.fans[0].duty_pct.filter(|d| *d > 0).map(|d| d as f32 / 100.0),
                ))
                .child(stat_card(
                    IconKind::Fan,
                    "GPU 风扇",
                    s.fans[1].rpm.map(|r| format!("{r}")).unwrap_or_else(|| "--".into()),
                    "RPM",
                    Theme::ACCENT,
                    s.fans[1].duty_pct.filter(|d| *d > 0).map(|d| d as f32 / 100.0),
                ))
                .child(stat_card(
                    IconKind::Monitor,
                    "GPU 占用",
                    s.gpu.usage_pct.map(|u| format!("{u:.0}%")).unwrap_or_else(|| "--".into()),
                    s.gpu.freq_mhz.map(|f| format!("{f} MHz")).unwrap_or_default(),
                    Theme::ACCENT,
                    s.gpu.usage_pct.map(|u| u / 100.0),
                ))
                .child(stat_card(
                    IconKind::Monitor,
                    "GPU 输出",
                    s.gpu_mode.label().to_string(),
                    "切换后需重启",
                    Theme::TEXT,
                    None,
                )),
        )
        // 电源模式快捷区
        .child(
            panel("电源模式", s.capabilities.power_mode, None)
                .child(div().flex().flex_row().gap_2().children(power_cards)),
        )
        .into_any_element()
}

// ============ 电源模式 ============

pub fn render_power(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.power_mode;

    let cards: Vec<AnyElement> = PowerMode::all()
        .into_iter()
        .map(|mode| {
            mode_card(
                match mode {
                    PowerMode::Quiet => "pm-quiet",
                    PowerMode::PowerSaving => "pm-saving",
                    PowerMode::Performance => "pm-perf",
                    PowerMode::Entertainment => "pm-ent",
                },
                mode.label(),
                mode.description(),
                mode == s.power_mode,
                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.send(Command::SetPowerMode(mode), cx);
                }),
            )
            .into_any_element()
        })
        .collect();

    panel(
        "电源模式",
        enabled,
        if enabled { None } else { Some("当前后端不支持电源模式切换") },
    )
    .child(div().flex().flex_row().gap_2().flex_wrap().children(cards))
    .child(
        div().pt_2().child(label(
            "说明：Windows 后端经 AcpiBridge 下发 WMI 121/25（性能模式附带 DTT 与涡轮风扇标志），并持久化到 AppSettings 1/1。",
            FontSize::XS,
            Theme::TEXT_DIM,
        )),
    )
    .into_any_element()
}

// ============ 风扇控制 ============

pub fn render_fans(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.fan_control;
    let curve_enabled = s.capabilities.fan_curve;
    let global_mode = view.config.fans.mode;

    // 全局风扇模式（原版 SetWMI(121,1,mode) 为全局模式）
    let mode_buttons: Vec<AnyElement> = FanMode::all()
        .into_iter()
        .map(|m| {
            let usable = enabled && (m != FanMode::Custom || curve_enabled);
            button(
                SharedString::from(format!("fanmode-{}", m.id())),
                m.label(),
                global_mode == m,
                usable,
                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.config.fans.mode = m;
                    // 选择自定义模式前先下发两条曲线，保证立即生效
                    if m == FanMode::Custom
                        && view.snapshot.as_ref().map(|s| s.capabilities.fan_curve).unwrap_or(false)
                    {
                        let cpu = view.config.fans.cpu_curve;
                        let gpu = view.config.fans.gpu_curve;
                        view.send(Command::SetFanCurve { fan: FanIndex::Cpu, curve: cpu }, cx);
                        view.send(Command::SetFanCurve { fan: FanIndex::Gpu, curve: gpu }, cx);
                    }
                    view.send(Command::SetFanMode(m), cx);
                }),
            )
            .into_any_element()
        })
        .collect();

    let fan_panels: Vec<AnyElement> = FanIndex::all()
        .into_iter()
        .enumerate()
        .map(|(i, fan)| {
            let status = &s.fans[i];
            let curve = view.config.fan_curve(fan);

            let step = |suffix: &'static str, delta: i32, field: u8| {
                let id = SharedString::from(format!("fan{i}-{suffix}"));
                let text = if delta > 0 { "+" } else { "-" };
                step_button(
                    id,
                    text,
                    cx.listener(move |view: &mut RootView, _e, _w, cx| {
                        let mut c = view.config.fan_curve(fan);
                        match field {
                            0 => c.t2 = (c.t2 as i32 + delta).clamp(35, 85) as u8,
                            1 => c.d2 = (c.d2 as i32 + delta).clamp(20, 99) as u8,
                            2 => c.t3 = (c.t3 as i32 + delta).clamp(40, 95) as u8,
                            _ => c.d3 = (c.d3 as i32 + delta).clamp(21, 100) as u8,
                        }
                        if c.t3 < c.t2 + 5 {
                            c.t3 = (c.t2 + 5).min(95);
                        }
                        if c.d3 <= c.d2 {
                            c.d3 = (c.d2 + 1).min(100);
                        }
                        view.config.set_fan_curve(fan, c);
                        view.send(Command::SetFanCurve { fan, curve: c }, cx);
                    }),
                )
            };

            let curve_row = |name: &str, value: String, suffix_minus: &'static str, suffix_plus: &'static str, field: u8| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(label(name, FontSize::SM, Theme::TEXT_DIM))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(step(suffix_minus, -5, field))
                            .child(label(value, FontSize::MD, Theme::TEXT))
                            .child(step(suffix_plus, 5, field)),
                    )
            };

            div()
                .flex_1()
                .min_w(px(300.0))
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .bg(rgb(Theme::SURFACE))
                .rounded(px(Theme::RADIUS_BLOCK))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(label_semibold(fan.label(), FontSize::MD, Theme::TEXT))
                        .child(
                            div()
                                .text_size(px(FontSize::LG))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(Theme::ACCENT))
                                .child(
                                    status
                                        .rpm
                                        .map(|r| format!("{r} RPM"))
                                        .unwrap_or_else(|| "--".into()),
                                ),
                        ),
                )
                // EC 未上报 GPU 风扇占空比（0/None）时隐藏仪表条，避免出现"空条"
                .when(
                    status.duty_pct.map(|d| d > 0).unwrap_or(false),
                    |el| {
                        el.child(gauge_bar(
                            &format!("fan-bar-{i}"),
                            (status.duty_pct.unwrap_or(0) as f32) / 100.0,
                            Theme::ACCENT,
                        ))
                    },
                )
                .when(global_mode == FanMode::Custom && curve_enabled, |el| {
                    el.child(curve_row("拐点温度 T2", format!("{}℃", curve.t2), "t2-dec", "t2-inc", 0))
                        .child(curve_row("拐点转速 D2", format!("{}%", curve.d2), "d2-dec", "d2-inc", 1))
                        .child(curve_row("拐点温度 T3", format!("{}℃", curve.t3), "t3-dec", "t3-inc", 2))
                        .child(curve_row("拐点转速 D3", format!("{}%", curve.d3), "d3-dec", "d3-inc", 3))
                })
                .into_any_element()
        })
        .collect();

    panel("风扇控制", enabled, None)
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .pb_2()
                .child(label("模式", FontSize::SM, Theme::TEXT_DIM))
                .children(mode_buttons),
        )
        .child(div().flex().flex_row().gap_3().flex_wrap().children(fan_panels))
        .child(label(
            if enabled {
                "自动/最大/静音对应 WMI 121/1；自定义模式经 WMI 14 写入 T2/D2/T3/D3 四点曲线并持久化到 AppSettings 第 4 页。"
            } else {
                "当前后端不支持风扇控制（Linux 需要 root 或 pwm 读写授权；Windows 需 AcpiBridge 驱动）。"
            },
            FontSize::XS,
            Theme::TEXT_DIM,
        ))
        .into_any_element()
}

// ============ GPU 切换 ============

pub fn render_gpu(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.gpu_switch;

    let cards: Vec<AnyElement> = GpuMode::all()
        .into_iter()
        .filter(|m| s.gpu_switch_mask == 0 || (s.gpu_switch_mask & (1 << m.bit_index())) != 0)
        .map(|m| {
            let id = SharedString::from(format!("gpu-{}", m.id()));
            mode_card(
                id,
                m.label(),
                m.description(),
                s.gpu_mode == m,
                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.send(Command::SetGpuMode(m), cx);
                }),
            )
            .into_any_element()
        })
        .collect();

    panel("GPU 输出切换", enabled, Some("需要厂商 EC/BIOS 接口，当前后端不可用").filter(|_| !enabled))
        .child(div().flex().flex_row().gap_2().flex_wrap().children(cards))
        .child(label(
            "对应命令 4/22（1 仅核显 / 2 独显直连 / 3 MSHybrid / 4 动态），切换后必须重启电脑才能生效。",
            FontSize::XS,
            Theme::WARN,
        ))
        .into_any_element()
}

// ============ 电池养护 ============

pub fn render_battery(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.battery_limit;
    let limit = view.config.battery;

    panel("电池养护（Flexicharger）", enabled, Some("当前后端不支持充电阈值控制").filter(|_| !enabled))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .pb_2()
                .child(button(
                    "bat-toggle",
                    if limit.enabled { "停用 Flexicharger" } else { "启用 Flexicharger" },
                    limit.enabled,
                    enabled,
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        view.config.battery.enabled = !view.config.battery.enabled;
                        let limit = view.config.battery;
                        view.send(Command::SetChargeLimit(limit), cx);
                    }),
                ))
                .child(label(
                    match s.battery.health_pct() {
                        Some(h) => format!("电池健康度 {h}%"),
                        None => "电池健康度 --".into(),
                    },
                    FontSize::SM,
                    if s.battery.health_pct().map(|h| h >= 80).unwrap_or(true) {
                        Theme::OK
                    } else {
                        Theme::WARN
                    },
                ))
                .child(label(
                    s.battery
                        .cycle_count
                        .map(|c| format!("循环次数 {c}"))
                        .unwrap_or_else(|| "循环次数 --".into()),
                    FontSize::SM,
                    Theme::TEXT_DIM,
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_4()
                .flex_wrap()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(190.0))
                        .gap_2()
                        .p_4()
                        .rounded(px(Theme::RADIUS_BLOCK))
                        .bg(rgb(Theme::SURFACE))
                        .child(label_semibold(
                            format!("充电起始 {}%", limit.start_pct),
                            FontSize::MD,
                            Theme::TEXT,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(step_button(
                                    "bat-start-dec",
                                    "-",
                                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                                        view.config.battery.start_pct = view.config.battery.start_pct.saturating_sub(5).max(30);
                                        cx.notify();
                                    }),
                                ))
                                .child(step_button(
                                    "bat-start-inc",
                                    "+",
                                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                                        view.config.battery.start_pct = (view.config.battery.start_pct + 5).min(95);
                                        cx.notify();
                                    }),
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(190.0))
                        .gap_2()
                        .p_4()
                        .rounded(px(Theme::RADIUS_BLOCK))
                        .bg(rgb(Theme::SURFACE))
                        .child(label_semibold(
                            format!("充电截止 {}%", limit.stop_pct),
                            FontSize::MD,
                            Theme::TEXT,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(step_button(
                                    "bat-stop-dec",
                                    "-",
                                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                                        view.config.battery.stop_pct = view.config.battery.stop_pct.saturating_sub(5).max(40);
                                        cx.notify();
                                    }),
                                ))
                                .child(step_button(
                                    "bat-stop-inc",
                                    "+",
                                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                                        view.config.battery.stop_pct = (view.config.battery.stop_pct + 5).min(100);
                                        cx.notify();
                                    }),
                                )),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .pt_1()
                .child(button(
                    "bat-apply",
                    "应用阈值",
                    false,
                    enabled,
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        let limit = view.config.battery;
                        if limit.enabled && limit.validate().is_err() {
                            view.push_notice_ui("阈值不合法：截止需高于起始 5%", false, cx);
                            return;
                        }
                        view.send(Command::SetChargeLimit(limit), cx);
                    }),
                ))
                .child(label(
                    s.battery
                        .pct
                        .map(|p| format!("当前电量 {p}%"))
                        .unwrap_or_else(|| "未检测到电池".into()),
                    FontSize::SM,
                    Theme::TEXT_DIM,
                ))
                .child(label(
                    "对应命令 4/31：载荷 [31, 启用, 起始%, 截止%]；状态经 WMI 17 的 0xD0/0xD1 读取。",
                    FontSize::XS,
                    Theme::TEXT_DIM,
                )),
        )
        .into_any_element()
}

// ============ 键盘背光 ============

pub fn render_keyboard(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.keyboard_backlight;
    let bl = view.config.keyboard.clone();
    let primary = bl.primary_color();

    let colors: Vec<AnyElement> = RgbColor::presets()
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let (r, g, b) = (c.r, c.g, c.b);
            div()
                .id(SharedString::from(format!("kb-color-{i}")))
                .when(enabled, |el| el.cursor_pointer())
                .size(px(34.0))
                .rounded(px(17.0))
                .bg(rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32))
                .border_2()
                .border_color(if *c == primary {
                    rgb(Theme::ACCENT)
                } else {
                    rgba(Theme::alpha(Theme::TEXT, 0.08))
                })
                .when(*c == primary, |el| el.shadow(Theme::shadow_mark()))
                .when(enabled, |el| {
                    el.on_click(cx.listener(move |view: &mut RootView, _e, _w, cx| {
                        view.config.keyboard.set_all_color(RgbColor { r, g, b });
                        let st = view.config.keyboard.clone();
                        view.send(Command::SetKeyboardBacklight(st), cx);
                    }))
                })
                .into_any_element()
        })
        .collect();

    let effects: Vec<AnyElement> = BacklightEffect::all()
        .into_iter()
        .enumerate()
        .map(|(i, eff)| {
            button(
                SharedString::from(format!("kb-eff-{i}")),
                eff.label(),
                bl.effect == eff,
                enabled,
                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.config.keyboard.effect = eff;
                    let st = view.config.keyboard.clone();
                    view.send(Command::SetKeyboardBacklight(st), cx);
                }),
            )
            .into_any_element()
        })
        .collect();

    panel(
        "键盘背光",
        enabled,
        Some("需要 AcpiBridge 驱动（命令 103 三区 RGB / 命令 39 白色背光）").filter(|_| !enabled),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(button(
                "kb-power",
                if bl.power { "关闭背光" } else { "开启背光" },
                bl.power,
                enabled,
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    view.config.keyboard.power = !view.config.keyboard.power;
                    let st = view.config.keyboard.clone();
                    view.send(Command::SetKeyboardBacklight(st), cx);
                }),
            ))
            .child(label("亮度", FontSize::SM, Theme::TEXT_DIM))
            .child(step_button(
                "kb-bri-dec",
                "-",
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    let lv = view.config.keyboard.brightness_level.saturating_sub(1).clamp(1, 4);
                    view.config.keyboard.brightness_level = lv;
                    let st = view.config.keyboard.clone();
                    view.send(Command::SetKeyboardBacklight(st), cx);
                }),
            ))
            .child(label(
                format!("{} 档 ({})", bl.brightness_level.clamp(1, 4), if bl.power { format!("{}%", bl.brightness_pct()) } else { "关".into() }),
                FontSize::MD,
                Theme::TEXT,
            ))
            .child(step_button(
                "kb-bri-inc",
                "+",
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    let lv = (view.config.keyboard.brightness_level + 1).clamp(1, 4);
                    view.config.keyboard.brightness_level = lv;
                    let st = view.config.keyboard.clone();
                    view.send(Command::SetKeyboardBacklight(st), cx);
                }),
            )),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(label("颜色（三区同步）", FontSize::SM, Theme::TEXT_DIM))
            .children(colors),
    )
    .child(div().flex().flex_row().gap_1().flex_wrap().children(effects))
    .child(label(
        "对应命令 103：分区寄存器 240/241/242，亮度 0xF4000000+档位 PWM(47/95/143/191)，灯效编码与原版逐位一致；状态持久化到 AppSettings 第 2 页。",
        FontSize::XS,
        Theme::TEXT_DIM,
    ))
    .into_any_element()
}

// ============ Flexikey 键盘重映射 ============

/// 可用作触发器/目标的常见按键。
const FLEXI_KEY_CHOICES: &[(u16, &str)] = &[
    (0x70, "F1"),
    (0x71, "F2"),
    (0x72, "F3"),
    (0x73, "F4"),
    (0x74, "F5"),
    (0x75, "F6"),
    (0x76, "F7"),
    (0x77, "F8"),
    (0x78, "F9"),
    (0x79, "F10"),
    (0x7A, "F11"),
    (0x7B, "F12"),
    (0x2D, "Insert"),
    (0x24, "Home"),
    (0x21, "PageUp"),
    (0x2E, "Delete"),
    (0x23, "End"),
    (0x22, "PageDown"),
    (0x2C, "PrintScreen"),
    (0x13, "Pause"),
    (0x91, "ScrollLock"),
    (0x09, "Tab"),
    (0x14, "CapsLock"),
    (0x20, "Space"),
];

fn flexi_action_presets() -> Vec<(&'static str, FlexiAction)> {
    vec![
        ("静音键", FlexiAction::KeyPress { vk: 0xAD }),
        ("音量减", FlexiAction::KeyPress { vk: 0xAE }),
        ("音量加", FlexiAction::KeyPress { vk: 0xAF }),
        ("播放/暂停", FlexiAction::KeyPress { vk: 0xB3 }),
        ("下一曲", FlexiAction::KeyPress { vk: 0xB0 }),
        ("上一曲", FlexiAction::KeyPress { vk: 0xB1 }),
        ("截屏", FlexiAction::KeyPress { vk: 0x2C }),
        ("计算器", FlexiAction::KeyPress { vk: 0xB7 }),
        ("禁用该键", FlexiAction::Disable),
        ("输入文本 CC30", FlexiAction::Text { text: "CC30".into() }),
    ]
}

fn flexikey_apply(
    view: &mut RootView,
    cx: &mut Context<RootView>,
    mutate: impl FnOnce(&mut FlexikeyConfig),
) {
    mutate(&mut view.config.flexikey);
    let cfg = view.config.flexikey.clone();
    let supported = view
        .snapshot
        .as_ref()
        .map(|s| s.capabilities.flexikey)
        .unwrap_or(false);
    if supported {
        view.send(Command::ApplyFlexikey(cfg), cx);
    }
    save_config_quiet(view, cx);
    cx.notify();
}

pub fn render_flexikey(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.flexikey;
    let fx = view.config.flexikey.clone();
    let presets = flexi_action_presets();

    let rows: Vec<AnyElement> = fx
        .mappings
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let trigger_name = vk_label(m.trigger_vk);
            let action_label = m.action.label();
            let is_enabled = m.enabled;

            let next_trigger = {
                let pos = FLEXI_KEY_CHOICES
                    .iter()
                    .position(|(vk, _)| *vk == m.trigger_vk);
                match pos {
                    Some(p) => FLEXI_KEY_CHOICES[(p + 1) % FLEXI_KEY_CHOICES.len()],
                    None => FLEXI_KEY_CHOICES[0],
                }
            };
            let next_trigger_vk = next_trigger.0;
            let cur_action = m.action.clone();
            let preset_len = presets.len();
            let next_action = {
                let pos = presets.iter().position(|(_, a)| *a == cur_action);
                let idx = match pos {
                    Some(p) => (p + 1) % preset_len,
                    None => 0,
                };
                presets[idx].1.clone()
            };
            let next_action_label = presets
                .iter()
                .find(|(_, a)| *a == next_action)
                .map(|(n, _)| *n)
                .unwrap_or("切换");
            let _ = next_action_label;

            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .py_2()
                .px_3()
                .bg(rgb(Theme::SURFACE))
                .rounded(px(Theme::RADIUS_BLOCK))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(button(
                            SharedString::from(format!("fx-en-{i}")),
                            if is_enabled { "已启用" } else { "已停用" },
                            is_enabled,
                            true,
                            cx.listener(move |view: &mut RootView, _e, _w, cx| {
                                flexikey_apply(view, cx, |fx| {
                                    if let Some(m) = fx.mappings.get_mut(i) {
                                        m.enabled = !m.enabled;
                                    }
                                });
                            }),
                        ))
                        .child(label(
                            format!("触发键 {}", trigger_name),
                            FontSize::MD,
                            Theme::ACCENT,
                        ))
                        .child(label(action_label, FontSize::SM, Theme::TEXT_DIM)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            SharedString::from(format!("fx-key-{i}")),
                            "换触发键",
                            false,
                            true,
                            cx.listener(move |view: &mut RootView, _e, _w, cx| {
                                flexikey_apply(view, cx, |fx| {
                                    if let Some(m) = fx.mappings.get_mut(i) {
                                        m.trigger_vk = next_trigger_vk;
                                    }
                                });
                            }),
                        ))
                        .child(button(
                            SharedString::from(format!("fx-act-{i}")),
                            "换动作",
                            false,
                            true,
                            cx.listener({
                                let next_action = next_action.clone();
                                move |view: &mut RootView, _e, _w, cx| {
                                    flexikey_apply(view, cx, |fx| {
                                        if let Some(m) = fx.mappings.get_mut(i) {
                                            m.action = next_action.clone();
                                            m.enabled = true;
                                        }
                                    });
                                }
                            }),
                        ))
                        .child(button(
                            SharedString::from(format!("fx-del-{i}")),
                            "删除",
                            false,
                            true,
                            cx.listener(move |view: &mut RootView, _e, _w, cx| {
                                flexikey_apply(view, cx, |fx| {
                                    if i < fx.mappings.len() {
                                        fx.mappings.remove(i);
                                    }
                                });
                            }),
                        )),
                )
                .into_any_element()
        })
        .collect();

    panel(
        "Flexikey 键盘重映射",
        enabled,
        Some("需要已安装官方 CC30 Flexikey 组件（LaunchFlexikey/kb.dll 与键盘过滤驱动）")
            .filter(|_| !enabled),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(button(
                "fx-enable",
                if fx.enabled { "停用键盘过滤驱动" } else { "启用键盘过滤驱动" },
                fx.enabled,
                enabled,
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    flexikey_apply(view, cx, |fx| fx.enabled = !fx.enabled);
                }),
            ))
            .child(button(
                "fx-apply",
                "应用全部映射",
                false,
                enabled,
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    let cfg = view.config.flexikey.clone();
                    view.send(Command::ApplyFlexikey(cfg), cx);
                    cx.notify();
                }),
            ))
            .child(button(
                "fx-add",
                "添加映射",
                false,
                true,
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    flexikey_apply(view, cx, |fx| {
                        let used: Vec<u16> = fx.mappings.iter().map(|m| m.trigger_vk).collect();
                        let trigger = FLEXI_KEY_CHOICES
                            .iter()
                            .map(|(vk, _)| *vk)
                            .find(|vk| !used.contains(vk))
                            .unwrap_or(0x78);
                        fx.mappings.push(FlexiMapping {
                            trigger_vk: trigger,
                            action: FlexiAction::KeyPress { vk: 0xAD },
                            enabled: true,
                        });
                        fx.enabled = true;
                    });
                }),
            )),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(if rows.is_empty() {
                vec![label(
                    "暂无映射。点击“添加映射”后可为 F1-F12、Insert/Home 等键配置按键重映射、宏序列、文本或禁用。",
                    FontSize::SM,
                    Theme::TEXT_DIM,
                )
                .into_any_element()]
            } else {
                rows
            }),
    )
    .child(label(
        "对应 kb.dll 私有接口：ClearFilterMacro/EnableFilter/CreateMacroKeyEx/CreateStringKey，并同时注册 0xE077/0xE078 组合触发键，流程与原版 Set2Driver 一致。",
        FontSize::XS,
        Theme::TEXT_DIM,
    ))
    .into_any_element()
}

// ============ 设置 ============

pub fn render_settings(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let caps = s.capabilities;

    panel("常规设置", true, None)
        .child(setting_row(
            "监控刷新间隔",
            segmented(
                "set-interval",
                &["500ms", "1s", "2s"],
                match view.config.refresh_interval_ms {
                    500 => 0,
                    1000 => 1,
                    _ => 2,
                },
                cx.listener(|view: &mut RootView, idx: &usize, _w, cx| {
                    view.config.refresh_interval_ms = match *idx {
                        0 => 500,
                        1 => 1000,
                        _ => 2000,
                    };
                    view.push_notice_ui("刷新间隔将在重启后生效", true, cx);
                }),
            ),
        ))
        .child(setting_row(
            "护眼蓝光过滤",
            segmented(
                "set-blue",
                &["关闭", "轻微", "较强"],
                if view.config.blue_light_filter == 0 {
                    0
                } else if view.config.blue_light_filter < 50 {
                    1
                } else {
                    2
                },
                cx.listener(|view: &mut RootView, idx: &usize, _w, cx| {
                    let level = match *idx {
                        0 => 0,
                        1 => 30,
                        _ => 70,
                    };
                    view.config.blue_light_filter = level;
                    view.send(Command::SetBlueLight(level), cx);
                    save_config_quiet(view, cx);
                    cx.notify();
                }),
            ),
        ))
        .child(setting_row(
            "配置持久化",
            button(
                "set-save",
                "保存当前配置",
                false,
                true,
                cx.listener(|view: &mut RootView, _e, _w, cx| {
                    let cfg = view.config.clone();
                    match cfg.save() {
                        Ok(()) => view.push_notice_ui("配置已保存", true, cx),
                        Err(e) => view.push_notice_ui(&format!("保存失败：{e}"), false, cx),
                    }
                    cx.notify();
                }),
            ),
        ))
        .child(setting_row(
            "硬件能力",
            label(
                format!(
                    "风扇 {} · 曲线 {} · 电源 {} · GPU切换 {} · 电池 {} · 背光 {}{} · Flexikey {}",
                    yn(caps.fan_control),
                    yn(caps.fan_curve),
                    yn(caps.power_mode),
                    yn(caps.gpu_switch),
                    yn(caps.battery_limit),
                    yn(caps.keyboard_backlight),
                    if caps.rgb_keyboard { "(RGB)" } else { "" },
                    yn(caps.flexikey),
                ),
                FontSize::SM,
                Theme::TEXT_DIM,
            ),
        ))
        .into_any_element()
}

fn yn(b: bool) -> &'static str {
    if b {
        "✓"
    } else {
        "✗"
    }
}

fn setting_row(title: &str, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .py_3()
        .border_b_1()
        .border_color(rgba(Theme::alpha(Theme::TEXT, 0.07)))
        .child(label_semibold(title, FontSize::MD, Theme::TEXT))
        .child(control)
        .into_any_element()
}

/// 静默保存配置，失败仅打印日志。
fn save_config_quiet(view: &RootView, _cx: &mut Context<RootView>) {
    if let Err(e) = view.config.save() {
        eprintln!("[cc30] 配置保存失败：{e}");
    }
}

impl RootView {
    /// 通知中心辅助入口。
    fn push_notice_ui(&mut self, text: &str, ok: bool, cx: &mut Context<Self>) {
        self.notices.push_front((text.to_string(), ok));
        self.notices.truncate(5);
        cx.notify();
    }
}
