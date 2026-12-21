//! 主界面：侧边栏导航 + 页面路由 + 服务数据绑定。

pub mod icons;
pub mod pages;
pub mod theme;
pub mod widgets;

use std::collections::VecDeque;

use gpui::*;

use cc30_core::config::AppConfig;
use cc30_core::events::ServiceEvent;
use cc30_core::model::*;
use cc30_core::service::{Command, ServiceHandle};

use icons::IconKind;
use theme::{FontSize, Theme};

/// 侧边栏页面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Power,
    Fans,
    Overclock,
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
            Page::Overclock => "超频",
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
            Page::Overclock => IconKind::Overclock,
            Page::Gpu => IconKind::Monitor,
            Page::Battery => IconKind::Battery,
            Page::Keyboard => IconKind::Keyboard,
            Page::Flexikey => IconKind::Flexikey,
            Page::Settings => IconKind::Settings,
        }
    }

    pub const ALL: [Page; 9] = [
        Page::Dashboard,
        Page::Power,
        Page::Fans,
        Page::Overclock,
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
    /// 硬件后端名称（来自 BackendReady 事件）
    pub backend_name: String,
    /// 通知中心（右侧最近 5 条事件）
    pub notices: VecDeque<(String, bool)>,
}

impl RootView {
    pub fn new(config: AppConfig, handle: ServiceHandle, cx: &mut Context<Self>) -> Self {
        let view = Self {
            config,
            handle,
            snapshot: None,
            page: Page::Dashboard,
            backend_name: "连接中…".to_string(),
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
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page;

        div()
            .flex()
            .flex_row()
            .size_full()
            .bg(rgb(Theme::BG))
            .text_color(rgb(Theme::TEXT))
            .child(render_sidebar(self, cx))
            .child(
                div()
                    .id("main-scroll")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .p_6()
                    .gap_4()
                    .overflow_y_scroll()
                    .child(widgets::section_title(page.icon(), page.title(), ""))
                    .child(match page {
                        Page::Dashboard => pages::render_dashboard(self, cx),
                        Page::Power => pages::render_power(self, cx),
                        Page::Fans => pages::render_fans(self, cx),
                        Page::Overclock => pages::render_overclock(self, cx),
                        Page::Gpu => pages::render_gpu(self, cx),
                        Page::Battery => pages::render_battery(self, cx),
                        Page::Keyboard => pages::render_keyboard(self, cx),
                        Page::Flexikey => pages::render_flexikey(self, cx),
                        Page::Settings => pages::render_settings(self, cx),
                    })
                    .child(render_notices(self)),
            )
    }
}

/// 左侧导航栏。
fn render_sidebar(view: &mut RootView, cx: &mut Context<RootView>) -> AnyElement {
    let backend = view.backend_name.clone();

    let items: Vec<AnyElement> = Page::ALL
        .iter()
        .map(|page| {
            let selected = *page == view.page;
            div()
                .id(SharedString::from(format!("nav-{:?}", page)))
                .cursor_pointer()
                .on_click(cx.listener(move |view: &mut RootView, _e, _w, cx| {
                    view.page = *page;
                    cx.notify();
                }))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_4()
                .py_3()
                .text_size(px(FontSize::MD))
                .text_color(rgb(if selected { 0xffffff } else { Theme::TEXT }))
                .bg(rgb(if selected { Theme::ACCENT } else { Theme::SIDEBAR }))
                .hover(|s| {
                    s.bg(rgb(if selected { Theme::ACCENT } else { Theme::CARD_HOVER }))
                })
                .child(icons::icon(
                    page.icon(),
                    18.0,
                    if selected { 0xffffff } else { Theme::TEXT_DIM },
                ))
                .child(page.title().to_string())
                .into_any_element()
        })
        .collect();

    div()
        .w(px(216.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgb(Theme::SIDEBAR))
        .border_r_1()
        .border_color(rgb(Theme::BORDER))
        .child(
            div()
                .px_5()
                .py_5()
                .flex()
                .flex_col()
                .child(label_brand())
                .child(widgets::label(&backend, FontSize::XS, Theme::TEXT_DIM)),
        )
        .child(div().flex().flex_col().flex_1().children(items))
        .child(
            div()
                .px_5()
                .py_4()
                .child(widgets::label("Rust · Tokio · GPUI", FontSize::XS, Theme::TEXT_DIM)),
        )
        .into_any_element()
}

fn label_brand() -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .pb_1()
        .child(icons::brand_mark(30.0))
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(FontSize::LG))
                        .text_color(rgb(Theme::TEXT))
                        .child("CC30 控制中心"),
                ),
        )
        .into_any_element()
}

/// 右下角通知堆栈。
fn render_notices(view: &RootView) -> AnyElement {
    if view.notices.is_empty() {
        return div().into_any_element();
    }
    let items: Vec<AnyElement> = view
        .notices
        .iter()
        .map(|(text, ok)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(rgb(Theme::CARD))
                .border_1()
                .border_color(rgb(if *ok { Theme::OK } else { Theme::DANGER }))
                .text_size(px(FontSize::SM))
                .text_color(rgb(if *ok { Theme::OK } else { Theme::DANGER }))
                .child(text.clone())
                .into_any_element()
        })
        .collect();
    div().flex().flex_col().gap_1().pt_2().children(items).into_any_element()
}
