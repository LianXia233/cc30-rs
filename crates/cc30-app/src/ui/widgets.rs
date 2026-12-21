//! 通用 UI 组件：统计卡片、仪表条、按钮、分段选择器等。

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use super::icons::{self, IconKind};
use super::theme::{FontSize, Theme};

/// 文本快捷构造。
pub fn label(text: impl Into<String>, size: f32, color: u32) -> AnyElement {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(text.into())
        .into_any_element()
}

/// 页面标题：自绘功能图标 + 标题 + 可选副标题。
pub fn section_title(icon: IconKind, title: &str, subtitle: &str) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .pb_3()
        .child(icons::icon(icon, 26.0, Theme::ACCENT))
        .child(
            div()
                .flex()
                .flex_col()
                .child(label(title, FontSize::XL, Theme::TEXT))
                .when(!subtitle.is_empty(), |el| {
                    el.child(label(subtitle, FontSize::SM, Theme::TEXT_DIM))
                }),
        )
        .into_any_element()
}

/// 指标卡片：图标 + 标题 + 大数值 + 副信息 + 可选仪表条。
pub fn stat_card(
    icon: IconKind,
    title: impl Into<String>,
    value: impl Into<String>,
    sub: impl Into<String>,
    accent: u32,
    bar_ratio: Option<f32>,
) -> AnyElement {
    let title = title.into();
    let value = value.into();
    let sub = sub.into();
    div()
        .flex_1()
        .min_w(px(210.0))
        .bg(rgb(Theme::CARD))
        .border_1()
        .border_color(rgb(Theme::BORDER))
        .rounded_md()
        .p_4()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icons::icon(icon, 16.0, accent))
                .child(label(title, FontSize::SM, Theme::TEXT_DIM)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .child(label(value, FontSize::XXL, accent))
                .child(div().text_color(rgb(Theme::TEXT_DIM)).child(sub)),
        )
        .when_some(bar_ratio, |el, ratio| {
            el.child(gauge_bar(ratio.clamp(0.0, 1.0), accent))
        })
        .into_any_element()
}

/// 水平仪表条（0.0-1.0）。
pub fn gauge_bar(ratio: f32, color: u32) -> AnyElement {
    let fraction = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(6.0))
        .rounded(px(3.0))
        .bg(rgb(Theme::BG))
        .overflow_hidden()
        .child(
            div()
                .w(DefiniteLength::Fraction(fraction))
                .h_full()
                .bg(rgb(color))
                .rounded(px(3.0)),
        )
        .into_any_element()
}

/// 主按钮（可选高亮态）。
pub fn button(
    id: impl Into<ElementId>,
    text: &str,
    highlighted: bool,
    enabled: bool,
    listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let (bg, fg) = if highlighted {
        (Theme::ACCENT, 0xffffff)
    } else {
        (Theme::SURFACE, Theme::TEXT)
    };
    div()
        .id(id)
        .when(enabled, |el| el.cursor_pointer().on_click(listener))
        .px_4()
        .py_2()
        .rounded_md()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(FontSize::MD))
        .hover(|s| s.bg(rgb(if highlighted { Theme::ACCENT } else { Theme::SURFACE_HOVER })))
        .opacity(if enabled { 1.0 } else { 0.45 })
        .child(text.to_string())
        .into_any_element()
}

/// 小步进按钮（+/-）。
pub fn step_button(
    id: impl Into<ElementId>,
    text: &str,
    listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .on_click(listener)
        .size(px(30.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(rgb(Theme::SURFACE))
        .text_color(rgb(Theme::TEXT))
        .text_size(px(FontSize::LG))
        .hover(|s| s.bg(rgb(Theme::SURFACE_HOVER)))
        .child(text.to_string())
        .into_any_element()
}

/// 分段选择器：选项集合中高亮选中项，选中回调接收 `&usize`（适配 cx.listener）。
pub fn segmented(
    id_prefix: &'static str,
    options: &[&str],
    selected: usize,
    on_select: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_select = std::rc::Rc::new(on_select);
    let items: Vec<AnyElement> = options
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let selected = i == selected;
            let on_select = on_select.clone();
            let (bg, fg) = if selected {
                (Theme::ACCENT, 0xffffff)
            } else {
                (Theme::BG, Theme::TEXT_DIM)
            };
            div()
                .id(SharedString::from(format!("{id_prefix}-{i}")))
                .cursor_pointer()
                .on_click(move |_e, w: &mut Window, cx: &mut App| on_select(&i, w, cx))
                .px_4()
                .py_2()
                .bg(rgb(bg))
                .text_color(rgb(fg))
                .text_size(px(FontSize::SM))
                .hover(|s| s.bg(rgb(if selected { Theme::ACCENT } else { Theme::CARD_HOVER })))
                .child(text.to_string())
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_row()
        .rounded_md()
        .overflow_hidden()
        .border_1()
        .border_color(rgb(Theme::BORDER))
        .children(items)
        .into_any_element()
}

/// 模式选择大卡片（电源模式/GPU 模式用）。
pub fn mode_card(
    id: impl Into<ElementId>,
    title: &str,
    desc: &str,
    selected: bool,
    listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let border = if selected { Theme::ACCENT } else { Theme::BORDER };
    div()
        .id(id)
        .cursor_pointer()
        .on_click(listener)
        .flex_1()
        .min_w(px(200.0))
        .flex()
        .flex_col()
        .p_4()
        .bg(rgb(if selected { Theme::CARD_HOVER } else { Theme::CARD }))
        .border_1()
        .border_color(rgb(border))
        .rounded_md()
        .hover(|s| s.bg(rgb(Theme::CARD_HOVER)))
        .child(label(title, FontSize::LG, if selected { Theme::ACCENT } else { Theme::TEXT }))
        .child(label(desc, FontSize::SM, Theme::TEXT_DIM))
        .into_any_element()
}

/// 带标题与可选"不支持"遮罩的面板区块。
pub fn panel(title: &str, enabled: bool, unsupported_reason: Option<&str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(label(title, FontSize::MD, Theme::TEXT))
                .when_some(unsupported_reason, |el, reason| {
                    el.when(!enabled, |el| {
                        el.child(label(reason, FontSize::XS, Theme::TEXT_DIM))
                    })
                }),
        )
        .opacity(if enabled || unsupported_reason.is_some() { 1.0 } else { 0.5 })
}
