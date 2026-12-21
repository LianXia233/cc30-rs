//! 功能页面渲染：复刻原版 CC30 的各设置面板。

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use cc30_core::model::*;
use cc30_core::service::Command;

use super::icons::IconKind;
use super::theme::{FontSize, Theme};
use super::widgets::*;
use super::RootView;

/// 从快照安全取值的工具。
fn snap<'a>(view: &'a RootView) -> Option<&'a MonitorSnapshot> {
    view.snapshot.as_ref()
}

/// 未获取快照时的占位。
fn loading() -> AnyElement {
    div()
        .p_8()
        .child(label("正在连接硬件服务…", FontSize::MD, Theme::TEXT_DIM))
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
                    PowerMode::Office => "pw-office",
                    PowerMode::Game => "pw-game",
                    PowerMode::Turbo => "pw-turbo",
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
                    s.fans[0].duty_pct.map(|d| d as f32 / 100.0),
                ))
                .child(stat_card(
                    IconKind::Fan,
                    "GPU 风扇",
                    s.fans[1].rpm.map(|r| format!("{r}")).unwrap_or_else(|| "--".into()),
                    "RPM",
                    Theme::ACCENT,
                    s.fans[1].duty_pct.map(|d| d as f32 / 100.0),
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
                    PowerMode::Office => "pm-office",
                    PowerMode::Game => "pm-game",
                    PowerMode::Turbo => "pm-turbo",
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
            "说明：Windows 后端映射到系统电源方案（节能/平衡/高性能）；更高档位需要厂商 EC 接口。",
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

    let fan_panels: Vec<AnyElement> = FanIndex::all()
        .into_iter()
        .enumerate()
        .map(|(i, fan)| {
            let status = &s.fans[i];
            let cfg_mode = view.config.fan_mode(fan);
            let duty = view.config.fan_duty(fan);

            let modes: Vec<AnyElement> = [
                (FanMode::Auto, "自动"),
                (FanMode::FullSpeed, "全速"),
                (FanMode::Custom, "自定义"),
            ]
            .into_iter()
            .map(|(m, name)| {
                button(
                    match (i, m) {
                        (0, FanMode::Auto) => "fan0-auto",
                        (0, FanMode::FullSpeed) => "fan0-full",
                        (0, FanMode::Custom) => "fan0-custom",
                        (_, FanMode::Auto) => "fan1-auto",
                        (_, FanMode::FullSpeed) => "fan1-full",
                        (_, FanMode::Custom) => "fan1-custom",
                    },
                    name,
                    cfg_mode == m,
                    enabled,
                    cx.listener(move |view: &mut RootView, _e, _w, cx| {
                        view.config.set_fan_mode(fan, m);
                        view.send(Command::SetFanMode { fan, mode: m }, cx);
                    }),
                )
                .into_any_element()
            })
            .collect();

            div()
                .flex_1()
                .min_w(px(300.0))
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .bg(rgb(Theme::CARD))
                .border_1()
                .border_color(rgb(Theme::BORDER))
                .rounded_md()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(label(fan.label(), FontSize::MD, Theme::TEXT))
                        .child(label(
                            status.rpm.map(|r| format!("{r} RPM")).unwrap_or_else(|| "--".into()),
                            FontSize::LG,
                            Theme::ACCENT,
                        )),
                )
                .child(gauge_bar((status.duty_pct.unwrap_or(0) as f32) / 100.0, Theme::ACCENT))
                .child(div().flex().flex_row().gap_1().children(modes))
                .when(cfg_mode == FanMode::Custom, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(step_button(
                                if i == 0 { "fan0-dec" } else { "fan1-dec" },
                                "-",
                                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                                    let d = view.config.fan_duty(fan).saturating_sub(5).max(20);
                                    view.config.set_fan_duty(fan, d);
                                    view.send(Command::SetFanDuty { fan, duty_pct: d }, cx);
                                }),
                            ))
                            .child(label(format!("占空比 {duty}%"), FontSize::MD, Theme::TEXT))
                            .child(step_button(
                                if i == 0 { "fan0-inc" } else { "fan1-inc" },
                                "+",
                                cx.listener(move |view: &mut RootView, _e, _w, cx| {
                                    let d = (view.config.fan_duty(fan) + 5).min(100);
                                    view.config.set_fan_duty(fan, d);
                                    view.send(Command::SetFanDuty { fan, duty_pct: d }, cx);
                                }),
                            )),
                    )
                })
                .into_any_element()
        })
        .collect();

    panel("风扇控制", enabled, None)
        .child(div().flex().flex_row().gap_3().flex_wrap().children(fan_panels))
        .child(label(
            if enabled {
                "自动模式由 EC 温度曲线接管；退出程序时会自动交还控制权。"
            } else {
                "当前后端不支持风扇控制（Linux 需要 root 或 pwm 读写授权；Windows 需厂商 EC 驱动）。"
            },
            FontSize::XS,
            Theme::TEXT_DIM,
        ))
        .into_any_element()
}

// ============ 超频 ============

pub fn render_overclock(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.overclocking;
    let oc = view.config.overclock.clone();

    let stepper = |id: &'static str, label_text: &str, field: OverclockField| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .py_2()
            .child(label(label_text, FontSize::SM, Theme::TEXT_DIM))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(step_button(
                        SharedString::from(format!("{id}-dec")),
                        "-",
                        cx.listener(move |view: &mut RootView, _e, _w, cx| {
                            view.config.overclock.adjust(field, -25);
                            cx.notify();
                        }),
                    ))
                    .child(label(oc.read(field).to_string(), FontSize::MD, Theme::TEXT))
                    .child(step_button(
                        SharedString::from(format!("{id}-inc")),
                        "+",
                        cx.listener(move |view: &mut RootView, _e, _w, cx| {
                            view.config.overclock.adjust(field, 25);
                            cx.notify();
                        }),
                    )),
            )
    };

    panel("超频", enabled, Some("需要厂商 EC/驱动接口，当前后端不可用").filter(|_| !enabled))
        .child(stepper("oc-cpu", "CPU 频率偏移 (MHz)", OverclockField::Cpu))
        .child(stepper("oc-core", "GPU 核心偏移 (MHz)", OverclockField::GpuCore))
        .child(stepper("oc-mem", "GPU 显存偏移 (MHz)", OverclockField::GpuMem))
        .child(
            div()
                .pt_2()
                .flex()
                .flex_row()
                .gap_2()
                .child(button(
                    "oc-apply",
                    "应用超频",
                    false,
                    enabled,
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        let oc = view.config.overclock.clone();
                        view.send(Command::ApplyOverclock(oc), cx);
                    }),
                ))
                .child(button(
                    "oc-reset",
                    "恢复默认",
                    false,
                    enabled,
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        view.config.overclock = OverclockProfile::default();
                        let oc = view.config.overclock.clone();
                        view.send(Command::ApplyOverclock(oc), cx);
                    }),
                )),
        )
        .child(label(
            "警告：超频可能影响稳定性与保修，请小幅调整并压测验证。",
            FontSize::XS,
            Theme::WARN,
        ))
        .into_any_element()
}

// ============ GPU 切换 ============

pub fn render_gpu(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let Some(s) = snap(view) else {
        return loading();
    };
    let enabled = s.capabilities.gpu_switch;

    panel("GPU 输出切换", enabled, Some("需要厂商 EC/BIOS 接口，当前后端不可用").filter(|_| !enabled))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(mode_card(
                    "gpu-hybrid",
                    GpuMode::Hybrid.label(),
                    "核显+独显混合输出，续航优先",
                    s.gpu_mode == GpuMode::Hybrid,
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        view.send(Command::SetGpuMode(GpuMode::Hybrid), cx);
                    }),
                ))
                .child(mode_card(
                    "gpu-dgpu",
                    GpuMode::DiscreteOnly.label(),
                    "独显直连屏幕，延迟最低",
                    s.gpu_mode == GpuMode::DiscreteOnly,
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        view.send(Command::SetGpuMode(GpuMode::DiscreteOnly), cx);
                    }),
                )),
        )
        .child(label("切换 GPU 输出模式后必须重启电脑才能生效。", FontSize::XS, Theme::WARN))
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
                .gap_4()
                .flex_wrap()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(label(format!("充电起始 {}%", limit.start_pct), FontSize::MD, Theme::TEXT))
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
                        .gap_2()
                        .child(label(format!("充电截止 {}%", limit.stop_pct), FontSize::MD, Theme::TEXT))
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
                        if limit.validate().is_err() {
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
                .border_1()
                .border_color(rgb(if *c == bl.color { Theme::ACCENT } else { Theme::BORDER }))
                .when(enabled, |el| {
                    el.on_click(cx.listener(move |view: &mut RootView, _e, _w, cx| {
                        view.config.keyboard.color = RgbColor { r, g, b };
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

    panel("键盘背光", enabled, Some("需要厂商 EC 接口（背光通常经 AcpiBridge 控制）").filter(|_| !enabled))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(label("亮度", FontSize::SM, Theme::TEXT_DIM))
                .child(step_button(
                    "kb-bri-dec",
                    "-",
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        view.config.keyboard.brightness_pct = view.config.keyboard.brightness_pct.saturating_sub(10);
                        cx.notify();
                    }),
                ))
                .child(label(format!("{}%", bl.brightness_pct), FontSize::MD, Theme::TEXT))
                .child(step_button(
                    "kb-bri-inc",
                    "+",
                    cx.listener(|view: &mut RootView, _e, _w, cx| {
                        view.config.keyboard.brightness_pct = (view.config.keyboard.brightness_pct + 10).min(100);
                        cx.notify();
                    }),
                )),
        )
        .child(div().flex().flex_row().gap_2().children(colors))
        .child(div().flex().flex_row().gap_1().children(effects))
        .into_any_element()
}

// ============ Flexikey 宏 ============

pub fn render_flexikey(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let macros = view.config.macros.clone();

    let rows: Vec<AnyElement> = macros
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let key = m.key.clone();
            let action = m.action.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .py_2()
                .px_3()
                .bg(rgb(Theme::CARD))
                .rounded_md()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_3()
                        .child(label(key.clone(), FontSize::MD, Theme::ACCENT))
                        .child(label(action, FontSize::SM, Theme::TEXT_DIM)),
                )
                .child(button(
                    SharedString::from(format!("mk-del-{i}")),
                    "删除",
                    false,
                    true,
                    cx.listener(move |view: &mut RootView, _e, _w, cx| {
                        view.config.macros.remove(i);
                        save_config_quiet(view, cx);
                        cx.notify();
                    }),
                ))
                .into_any_element()
        })
        .collect();

    let presets = ["一键静音", "性能拉满", "截屏", "打开计算器"];

    panel("Flexikey 宏键", true, None)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children(if rows.is_empty() {
                    vec![label("暂无宏键。从下方预设添加：", FontSize::SM, Theme::TEXT_DIM).into_any_element()]
                } else {
                    rows
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .pt_2()
                .children(presets.into_iter().enumerate().map(|(i, name)| {
                    button(
                        SharedString::from(format!("mk-add-{i}")),
                        name,
                        false,
                        true,
                        cx.listener(move |view: &mut RootView, _e, _w, cx| {
                            view.config.macros.push(MacroKey {
                                key: format!("K{}", view.config.macros.len() + 1),
                                action: name.to_string(),
                                enabled: true,
                            });
                            save_config_quiet(view, cx);
                            cx.notify();
                        }),
                    )
                    .into_any_element()
                })),
        )
        .child(label("提示：宏回放注入需要系统级输入权限，完整键序录制为路线图功能。", FontSize::XS, Theme::TEXT_DIM))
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
                    view.config.blue_light_filter = match *idx {
                        0 => 0,
                        1 => 30,
                        _ => 70,
                    };
                    // 蓝光过滤随改随存（色温渲染为路线图功能）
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
                    "风扇 {} · 电源 {} · 超频 {} · GPU切换 {} · 电池 {} · 背光 {}",
                    yn(caps.fan_control),
                    yn(caps.power_mode),
                    yn(caps.overclocking),
                    yn(caps.gpu_switch),
                    yn(caps.battery_limit),
                    yn(caps.keyboard_backlight),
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
        .border_color(rgb(Theme::BORDER))
        .child(label(title, FontSize::MD, Theme::TEXT))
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
