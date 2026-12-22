//! 主界面：FlClash 风格侧边导航 + 页面路由 + 服务数据绑定 + 过渡动效。

pub mod icons;
pub mod pages;
pub mod theme;
pub mod widgets;

use std::collections::VecDeque;

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use cc30_core::config::AppConfig;
use cc30_core::events::ServiceEvent;
use cc30_core::model::*;
use cc30_core::service::{Command, ServiceHandle};

use icons::IconKind;
use theme::{FontSize, Motion, Theme};

/// 侧边栏页面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Power,
    Fans,
    Gpu,
    Battery,
    Keyboard,
    Flexikey,
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "仪表盘",
            Page::Power => "电源模式",
            Page::Fans => "风扇控制",
            Page::Gpu => "GPU 切换",
            Page::Battery => "电池养护",
            Page::Keyboard => "键盘背光",
            Page::Flexikey => "Flexikey 宏",
            Page::Settings => "设置",
        }
    }

    /// 侧边栏与标题使用的自绘功能图标。
    pub fn icon(self) -> IconKind {
        match self {
            Page::Dashboard => IconKind::Dashboard,
            Page::Power => IconKind::Power,
            Page::Fans => IconKind::Fan,
            Page::Gpu => IconKind::Monitor,
            Page::Battery => IconKind::Battery,
            Page::Keyboard => IconKind::Keyboard,
            Page::Flexikey => IconKind::Flexikey,
            Page::Settings => IconKind::Settings,
        }
    }

    pub const ALL: [Page; 8] = [
        Page::Dashboard,
        Page::Power,
        Page::Fans,
        Page::Gpu,
        Page::Battery,
        Page::Keyboard,
        Page::Flexikey,
        Page::Settings,
    ];
}

/// 根视图：持有配置、服务句柄与最新快照。
pub struct RootView {
    pub config: AppConfig,
    pub handle: ServiceHandle,
    pub snapshot: Option<MonitorSnapshot>,
    pub page: Page,
    /// 页面切换序号：驱动页面/导航选中态过渡动画重新播放。
    pub page_seq: u64,
    /// 硬件后端名称（来自 BackendReady 事件）
    pub backend_name: String,
    /// 通知中心（最近 5 条事件）
    pub notices: VecDeque<(String, bool)>,
}

impl RootView {
    pub fn new(config: AppConfig, handle: ServiceHandle, cx: &mut Context<Self>) -> Self {
        // 后端名称直接取自服务句柄（同步可靠）；事件泵仅补充后续变化
        let backend_name = handle.backend_name.clone();
        let view = Self {
            config,
            handle,
            snapshot: None,
            page: Page::Dashboard,
            page_seq: 0,
            backend_name,
            notices: VecDeque::new(),
        };

        // 快照泵：watch 通道变化 -> 更新 UI（watch 不依赖 Tokio 反应器，可直接 await）
        let mut snapshot_rx = view.handle.snapshot_rx.clone();
        snapshot_rx.mark_changed();
        cx.spawn(async move |this, cx| {
            loop {
                if snapshot_rx.changed().await.is_err() {
                    break;
                }
                let snap = snapshot_rx.borrow().clone();
                let ok = this
                    .update(cx, |view, cx| {
                        view.snapshot = snap;
                        cx.notify();
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        // 事件泵：服务事件 -> 后端名 + 通知中心
        let mut event_rx = view.handle.event_rx.resubscribe();
        cx.spawn(async move |this, cx| loop {
            let event = match event_rx.recv().await {
                Ok(ev) => ev,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                Err(_) => continue,
            };
            let is_ok = matches!(event, ServiceEvent::CommandOk { .. });
            if let ServiceEvent::BackendReady { backend } = &event {
                let name = backend.clone();
                let ok = this
                    .update(cx, |view, cx| {
                        view.backend_name = name;
                        cx.notify();
                    })
                    .is_ok();
                if !ok {
                    break;
                }
                continue;
            }
            let text = event.summary();
            let ok = this
                .update(cx, |view, cx| {
                    view.push_notice(text, is_ok);
                    cx.notify();
                })
                .is_ok();
            if !ok {
                break;
            }
        })
        .detach();

        view
    }

    /// 追加一条通知，保留最近 5 条。
    fn push_notice(&mut self, text: String, ok: bool) {
        self.notices.push_front((text, ok));
        self.notices.truncate(5);
    }

    /// 异步发送控制命令。
    fn send(&self, cmd: Command, cx: &mut Context<Self>) {
        let tx = self.handle.command_tx.clone();
        cx.spawn(async move |_, _| {
            let _ = tx.send(cmd).await;
        })
        .detach();
        cx.notify();
    }

    /// 切换页面（触发页面淡入与导航指示过渡）。
    fn goto(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
        }
        self.page_seq = self.page_seq.wrapping_add(1);
        cx.notify();
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page;
        let seq = self.page_seq;
        let is_mock = self.backend_name.to_lowercase().contains("mock")
            || self.backend_name.to_lowercase().contains("simulat");

        let content = match page {
            Page::Dashboard => pages::render_dashboard(self, cx),
            Page::Power => pages::render_power(self, cx),
            Page::Fans => pages::render_fans(self, cx),
            Page::Gpu => pages::render_gpu(self, cx),
            Page::Battery => pages::render_battery(self, cx),
            Page::Keyboard => pages::render_keyboard(self, cx),
            Page::Flexikey => pages::render_flexikey(self, cx),
            Page::Settings => pages::render_settings(self, cx),
        };

        // 页面切换淡入 + 轻微上移（FlClash fadeTab 过渡）
        let animated_page = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(content)
            .with_animation(
                SharedString::from(format!("page-{page:?}-{seq}")),
                Motion::page_enter(),
                |el, t| {
                    el.opacity(t)
                        .mt(px((1.0 - Motion::ease_out_cubic(t)) * 10.0))
                },
            );

        div()
            .flex()
            .flex_row()
            .size_full()
            .bg(rgb(Theme::BG))
            .text_color(rgb(Theme::TEXT))
            .child(render_sidebar(self, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("main-scroll")
                            .size_full()
                            .flex()
                            .flex_col()
                            .px(px(28.0))
                            .pt_6()
                            .pb(px(96.0))
                            .gap_4()
                            .overflow_y_scroll()
                            .child(widgets::section_title(page.icon(), page.title(), ""))
                            .when(is_mock, |el| el.child(mock_banner()))
                            .child(animated_page),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_6()
                            .right_6()
                            .child(render_notices(self)),
                    ),
            )
    }
}

/// 模拟后端警告横幅：提示当前页面展示的是模拟数据而非真实硬件状态。
fn mock_banner() -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .px(px(16.0))
        .py(px(12.0))
        .rounded(px(14.0))
        .bg(rgb(Theme::WARN_CONTAINER))
        .border_1()
        .border_color(rgba(Theme::alpha(Theme::WARN, 0.35)))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(div().size(px(8.0)).rounded_full().bg(rgb(Theme::WARN)))
                .child(
                    div()
                        .text_size(px(FontSize::SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(Theme::mix(Theme::TEXT, Theme::WARN, 0.45)))
                        .child("当前为模拟数据（--mock 开发模式）：展示的是仿真状态，非真实硬件"),
                ),
        )
        .child(
            div()
                .text_size(px(FontSize::XS))
                .text_color(rgb(Theme::TEXT_DIM))
                .child("该模式仅用于开发预览，控制操作不会作用于真实硬件。诊断日志见：%LOCALAPPDATA%\\cc30\\logs\\cc30.log"),
        )
        .into_any_element()
}

/// 左侧导航栏（FlClash 圆角胶囊选中态）。
fn render_sidebar(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let backend = view.backend_name.clone();
    let page_seq = view.page_seq;
    let is_mock = backend.to_lowercase().contains("mock")
        || backend.to_lowercase().contains("simulat");

    let items: Vec<AnyElement> = Page::ALL
        .iter()
        .map(|page| {
            let page = *page;
            let selected = page == view.page;
            let item = div()
                .id(SharedString::from(format!("nav-{page:?}")))
                .cursor_pointer()
                .on_click(cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.goto(page, cx);
                }))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded(px(18.0))
                .text_size(px(FontSize::MD))
                .text_color(rgb(if selected {
                    Theme::ON_ACCENT_CONTAINER
                } else {
                    Theme::TEXT
                }))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .when(selected, |el| el.bg(rgb(Theme::ACCENT_CONTAINER)))
                .when(!selected, |el| {
                    el.hover(|s| s.bg(rgba(Theme::alpha(Theme::TEXT, 0.05))))
                })
                .child(icons::icon(
                    page.icon(),
                    19.0,
                    if selected {
                        Theme::ACCENT
                    } else {
                        Theme::TEXT_DIM
                    },
                ))
                .child(page.title().to_string());

            if selected {
                item.with_animation(
                    SharedString::from(format!("nav-anim-{page:?}-{page_seq}")),
                    Motion::nav_select(),
                    |el, t| {
                        el.bg(rgb(Theme::mix(
                            Theme::SIDEBAR,
                            Theme::ACCENT_CONTAINER,
                            t,
                        )))
                        .opacity(0.72 + 0.28 * t)
                    },
                )
                .into_any_element()
            } else {
                item.into_any_element()
            }
        })
        .collect();

    let (status_dot, status_bg, status_fg) = if is_mock {
        (
            Theme::WARN,
            Theme::WARN_CONTAINER,
            Theme::mix(Theme::TEXT, Theme::WARN, 0.35),
        )
    } else {
        (
            Theme::OK,
            Theme::OK_CONTAINER,
            Theme::mix(Theme::TEXT, Theme::OK, 0.35),
        )
    };

    div()
        .w(px(228.0))
        .flex_shrink_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(rgb(Theme::SIDEBAR))
        .border_r_1()
        .border_color(rgba(Theme::alpha(Theme::OUTLINE_VARIANT, 0.35)))
        .child(
            div()
                .px_5()
                .pt_6()
                .pb_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icons::brand_mark(34.0))
                        .child(
                            div()
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(Theme::TEXT))
                                .child("CC30 控制中心"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(rgb(status_bg))
                        .child(
                            div()
                                .size(px(7.0))
                                .rounded_full()
                                .bg(rgb(status_dot)),
                        )
                        .child(
                            div()
                                .text_size(px(FontSize::XS))
                                .text_color(rgb(status_fg))
                                .child(backend),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .flex_1()
                .children(items),
        )
        .child(
            div().px_5().py_4().child(
                div()
                    .text_size(px(FontSize::XS))
                    .text_color(rgb(Theme::TEXT_MUTED))
                    .child("Rust · Tokio · GPUI"),
            ),
        )
        .into_any_element()
}

/// 右下角浮动通知栈（FlClash 风格圆角胶囊 + 滑入动画）。
fn render_notices(view: &RootView) -> AnyElement {
    if view.notices.is_empty() {
        return div().into_any_element();
    }
    let items: Vec<AnyElement> = view
        .notices
        .iter()
        .enumerate()
        .map(|(i, (text, ok))| {
            let accent = if *ok { Theme::OK } else { Theme::DANGER };
            let toast = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_4()
                .py_3()
                .rounded(px(16.0))
                .bg(rgb(Theme::CARD))
                .border_1()
                .border_color(rgba(Theme::alpha(accent, 0.28)))
                .shadow(Theme::shadow_e2())
                .child(
                    div()
                        .size(px(8.0))
                        .rounded_full()
                        .bg(rgb(accent)),
                )
                .child(
                    div()
                        .text_size(px(FontSize::SM))
                        .text_color(rgb(Theme::TEXT))
                        .child(text.clone()),
                );
            toast
                .with_animation(
                    SharedString::from(format!("toast-{i}-{text}")),
                    Motion::toast_in(),
                    |el, t| el.opacity(t).mr(px((1.0 - t) * 14.0)),
                )
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap_2()
        .children(items)
        .into_any_element()
}
