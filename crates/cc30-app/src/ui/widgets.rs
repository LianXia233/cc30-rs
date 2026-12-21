//! 通用 UI 组件：移植 FlClash 的圆角卡片、胶囊控件、状态徽标与动效。

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use super::icons::{self, IconKind};
use super::theme::{FontSize, Motion, Theme};

/// 文本快捷构造。
pub fn label(text: impl Into<String>, size: f32, color: u32) -> AnyElement {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(text.into())
        .into_any_element()
}

/// 半粗体文本构造（标题/关键数值）。
pub fn label_semibold(text: impl Into<String>, size: f32, color: u32) -> AnyElement {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
        .into_any_element()
}

/// 状态徽标（胶囊）。
pub fn chip(text: impl Into<String>, color: u32, background: u32) -> AnyElement {
    div()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(rgb(background))
        .text_color(rgb(color))
        .text_size(px(FontSize::XS))
        .child(text.into())
        .into_any_element()
}

/// 页面标题：主色图标徽章 + 标题 + 可选副标题（FlClash 头部样式）。
pub fn section_title(icon: IconKind, title: &str, subtitle: &str) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .pb_1()
        .child(
            div()
                .size(px(44.0))
                .rounded(px(14.0))
                .bg(rgb(Theme::ACCENT_CONTAINER))
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(icon, 24.0, Theme::ACCENT)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(FontSize::XL))
                        .text_color(rgb(Theme::TEXT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
                .when(!subtitle.is_empty(), |el| {
                    el.child(label(subtitle, FontSize::SM, Theme::TEXT_DIM))
                }),
        )
        .into_any_element()
}

/// 指标卡片：圆角大卡片 + 图标徽章 + 大数值 + 副信息 + 动画仪表条。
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
    let bar_id = format!("stat-bar-{title}");
    div()
        .flex_1()
        .min_w(px(200.0))
        .bg(rgb(Theme::CARD))
        .rounded(px(Theme::RADIUS_CARD))
        .shadow(Theme::shadow_e1())
        .p_5()
        .flex()
        .flex_col()
        .gap_3()
        .hover(|s| s.bg(rgb(Theme::CARD_HOVER)))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(30.0))
                        .rounded(px(10.0))
                        .bg(rgba(Theme::alpha(accent, 0.14)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icons::icon(icon, 16.0, accent)),
                )
                .child(label(title, FontSize::SM, Theme::TEXT_DIM)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .text_size(px(FontSize::XXL))
                        .text_color(rgb(Theme::TEXT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .child(label(sub, FontSize::XS, Theme::TEXT_MUTED)),
        )
        .when_some(bar_ratio, |el, ratio| {
            el.child(gauge_bar(&bar_id, ratio.clamp(0.0, 1.0), accent))
        })
        .into_any_element()
}

/// 动画水平仪表条（0.0-1.0），数值变化时平滑填充。
pub fn gauge_bar(id: &str, ratio: f32, color: u32) -> AnyElement {
    let fraction = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(8.0))
        .rounded_full()
        .bg(rgb(Theme::INSET))
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .h_full()
                .rounded_full()
                .overflow_hidden()
                .with_animation(
                    SharedString::from(format!("{id}-pad")),
                    Motion::gauge(),
                    move |el, t| {
                        el.child(
                            div()
                                .w(DefiniteLength::Fraction(fraction * t))
                                .h_full()
                                .rounded_full()
                                .bg(rgb(color)),
                        )
                    },
                ),
        )
        .into_any_element()
}

/// 胶囊主按钮（FlClash 风格）。
pub fn button(
    id: impl Into<ElementId>,
    text: &str,
    highlighted: bool,
    enabled: bool,
    listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let (bg, fg) = if highlighted {
        (Theme::ACCENT, Theme::ON_ACCENT)
    } else {
        (Theme::SURFACE, Theme::TEXT)
    };
    div()
        .id(id)
        .when(enabled, |el| el.cursor_pointer().on_click(listener))
        .px_4()
        .py_2()
        .rounded_full()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(FontSize::SM))
        .font_weight(FontWeight::MEDIUM)
        .when(highlighted, |el| el.shadow(Theme::shadow_mark()))
        .hover(move |s| {
            s.bg(rgb(if highlighted {
                Theme::ACCENT_PRESSED
            } else {
                Theme::SURFACE_HOVER
            }))
        })
        .active(move |s| {
            s.bg(rgb(if highlighted {
                Theme::ACCENT_PRESSED
            } else {
                Theme::INSET
            }))
            .opacity(0.9)
        })
        .opacity(if enabled { 1.0 } else { 0.38 })
        .child(text.to_string())
        .into_any_element()
}

/// 小步进按钮（圆形 +/-）。
pub fn step_button(
    id: impl Into<ElementId>,
    text: &str,
    listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .on_click(listener)
        .size(px(32.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(Theme::SURFACE))
        .text_color(rgb(Theme::TEXT))
        .text_size(px(FontSize::LG))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|s| s.bg(rgb(Theme::SURFACE_HOVER)))
        .active(|s| s.bg(rgb(Theme::INSET)).opacity(0.9))
        .child(text.to_string())
        .into_any_element()
}

/// 分段选择器：胶囊容器 + 选中项主色胶囊（FlClash 分段控件样式）。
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
                (Theme::ACCENT, Theme::ON_ACCENT)
            } else {
                (0, Theme::TEXT_DIM)
            };
            let item = div()
                .id(SharedString::from(format!("{id_prefix}-{i}")))
                .cursor_pointer()
                .on_click(move |_e, w: &mut Window, cx: &mut App| on_select(&i, w, cx))
                .px_4()
                .py_1()
                .rounded_full()
                .text_color(rgb(fg))
                .text_size(px(FontSize::SM))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .when(selected, |el| {
                    el.bg(rgb(bg)).shadow(Theme::shadow_mark())
                })
                .when(!selected, |el| {
                    el.hover(|s| s.bg(rgba(Theme::alpha(Theme::TEXT, 0.06))))
                })
                .child(text.to_string());
            item.with_animation(
                SharedString::from(format!("{id_prefix}-anim-{i}-{selected}")),
                Motion::quick(),
                move |el, t| el.opacity(0.7 + 0.3 * t),
            )
            .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .p_1()
        .rounded_full()
        .bg(rgb(Theme::INSET))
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
    let bg = if selected {
        Theme::ACCENT_CONTAINER
    } else {
        Theme::CARD
    };
    let hover_bg = if selected {
        Theme::ACCENT_CONTAINER_HOVER
    } else {
        Theme::CARD_HOVER
    };
    let title_color = if selected {
        Theme::ON_ACCENT_CONTAINER
    } else {
        Theme::TEXT
    };
    div()
        .id(id)
        .cursor_pointer()
        .on_click(listener)
        .flex_1()
        .min_w(px(180.0))
        .flex()
        .flex_col()
        .gap_2()
        .p_5()
        .bg(rgb(bg))
        .border_1()
        .border_color(if selected {
            rgb(Theme::ACCENT)
        } else {
            rgba(Theme::alpha(Theme::TEXT, 0.05))
        })
        .rounded(px(24.0))
        .when(selected, |el| el.shadow(Theme::shadow_mark()))
        .hover(move |s| s.bg(rgb(hover_bg)))
        .active(|s| s.opacity(0.92))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(12.0))
                        .rounded_full()
                        .bg(rgb(if selected {
                            Theme::ACCENT
                        } else {
                            Theme::OUTLINE_VARIANT
                        })),
                )
                .child(
                    div()
                        .text_size(px(FontSize::LG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(title_color))
                        .child(title.to_string()),
                ),
        )
        .child(label(desc, FontSize::SM, Theme::TEXT_DIM))
        .into_any_element()
}

/// 带标题与可选"不支持"提示的大圆角卡片面板。
pub fn panel(title: &str, enabled: bool, unsupported_reason: Option<&str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .p_6()
        .bg(rgb(Theme::CARD))
        .rounded(px(Theme::RADIUS_CARD))
        .shadow(Theme::shadow_e1())
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(4.0))
                                .h(px(16.0))
                                .rounded_full()
                                .bg(rgb(if enabled {
                                    Theme::ACCENT
                                } else {
                                    Theme::OUTLINE_VARIANT
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(FontSize::MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(Theme::TEXT))
                                .child(title.to_string()),
                        ),
                )
                .when_some(unsupported_reason, |el, reason| {
                    el.when(!enabled, |el| {
                        el.child(chip(reason, Theme::TEXT_DIM, Theme::INSET))
                    })
                }),
        )
        .opacity(if enabled || unsupported_reason.is_some() { 1.0 } else { 0.55 })
}
