//! FlClash 风格浅色主题：移植自 concord-net/FlClash 及 prism_ui 的默认配色。
//!
//! 默认种子色为 `#F44847`（vivid 浅色方案），页面/卡片/文本均使用 Material 3
//! 调色板 token；同时定义圆角、阴影与动效曲线，保持与 FlClash 一致的视觉语言。

use std::time::Duration;

use gpui::*;

/// 主题色板（FlClash 默认 vivid 浅色方案，种子色 `#F44847`）。
pub struct Theme;

#[allow(dead_code)]
impl Theme {
    // ---- 强调色 ----
    /// 主强调色（FlClash 品牌红）。
    pub const ACCENT: u32 = 0xf44847;
    /// 主强调色按下态。
    pub const ACCENT_PRESSED: u32 = 0xdc3d3c;
    /// 主强调色上的文字/图标。
    pub const ON_ACCENT: u32 = 0xffffff;
    /// 主强调色容器（选中态浅红底）。
    pub const ACCENT_CONTAINER: u32 = 0xffdad7;
    /// 主强调色容器悬停态。
    pub const ACCENT_CONTAINER_HOVER: u32 = 0xffcfcb;
    /// 主强调色容器上的文字。
    pub const ON_ACCENT_CONTAINER: u32 = 0x7e2a28;

    /// 次级强调色。
    pub const SECONDARY: u32 = 0x9f3f3b;
    /// 次级强调色容器。
    pub const SECONDARY_CONTAINER: u32 = 0xff9992;
    /// 次级强调色容器上的文字。
    pub const ON_SECONDARY_CONTAINER: u32 = 0x57090c;

    // ---- 表面层级 ----
    /// 页面底色（`SurfaceLevel.page` = surfaceContainer）。
    pub const BG: u32 = 0xf6ebea;
    /// 侧边栏底色（surfaceContainerLow）。
    pub const SIDEBAR: u32 = 0xfcf1f0;
    /// 卡片底色（SurfaceLevel.card = surfaceBright）。
    pub const CARD: u32 = 0xfff8f7;
    /// 卡片悬停底色（surfaceContainerHigh）。
    pub const CARD_HOVER: u32 = 0xf0e6e4;
    /// 控件/内嵌块底色（surfaceContainerHigh）。
    pub const SURFACE: u32 = 0xf0e6e4;
    /// 控件悬停底色（surfaceContainerHighest）。
    pub const SURFACE_HOVER: u32 = 0xe5d8d6;
    /// 最深内嵌层级（surfaceContainerHighest / inset）。
    pub const INSET: u32 = 0xebe0df;
    /// 分隔线/描边（由 outlineVariant 混合得到）。
    pub const BORDER: u32 = 0xe6d9d7;
    /// 轮廓色（outline）。
    pub const OUTLINE: u32 = 0x8f6f6d;
    /// 弱轮廓色（outlineVariant）。
    pub const OUTLINE_VARIANT: u32 = 0xd0c4c2;

    // ---- 文本 ----
    /// 主文本（onSurface）。
    pub const TEXT: u32 = 0x271816;
    /// 次级文本（onSurfaceVariant）。
    pub const TEXT_DIM: u32 = 0x5b403e;
    /// 弱文本（outline）。
    pub const TEXT_MUTED: u32 = 0x8f6f6d;

    // ---- 状态色（FlClash vivid 状态填充） ----
    /// 成功/正常。
    pub const OK: u32 = 0x00a741;
    /// 成功容器底色。
    pub const OK_CONTAINER: u32 = 0xd5f5df;
    /// 警告（温度偏高）。
    pub const WARN: u32 = 0xde7405;
    /// 警告容器底色。
    pub const WARN_CONTAINER: u32 = 0xffe3c2;
    /// 危险（温度过高/错误）。
    pub const DANGER: u32 = 0xba1a1a;
    /// 危险填充色（destructive / errorFill）。
    pub const DANGER_FILL: u32 = 0xff383c;
    /// 危险容器底色（errorContainer）。
    pub const DANGER_CONTAINER: u32 = 0xffdad6;
    /// 危险容器上的文字（onErrorContainer）。
    pub const ON_DANGER_CONTAINER: u32 = 0x410002;

    // ---- 圆角 ----
    /// 大面积卡片圆角（接近 FlClash DashboardCorner.desktopCard）。
    pub const RADIUS_CARD: f32 = 28.0;
    /// 内嵌块圆角。
    pub const RADIUS_BLOCK: f32 = 20.0;
    /// 行/控件圆角。
    pub const RADIUS_CONTROL: f32 = 16.0;

    /// 把一个 sRGB 颜色按 alpha 包装为 `0xRRGGBBAA`（配合 `rgba()` 使用）。
    pub fn alpha(color: u32, alpha: f32) -> u32 {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
        ((color & 0x00ff_ffff) << 8) | a
    }

    /// 在两个 sRGB 颜色之间线性插值。
    pub fn mix(a: u32, b: u32, t: f32) -> u32 {
        let t = t.clamp(0.0, 1.0);
        let [_, ar, ag, ab] = a.to_be_bytes();
        let [_, br, bg, bb] = b.to_be_bytes();
        let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u32;
        (lerp(ar, br) << 16) | (lerp(ag, bg) << 8) | lerp(ab, bb)
    }

    /// FlClash `DashboardShadows.e1` 浅色投影（卡片/面板默认层级）。
    pub fn shadow_e1() -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.05)).into(),
                offset: point(px(0.0), px(0.5)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
            },
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.04)).into(),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(8.0),
                spread_radius: px(0.0),
            },
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.09)).into(),
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(-6.0),
            },
        ]
    }

    /// FlClash `DashboardShadows.e2` 悬停/浮层投影。
    pub fn shadow_e2() -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.06)).into(),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(4.0),
                spread_radius: px(0.0),
            },
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.08)).into(),
                offset: point(px(0.0), px(10.0)),
                blur_radius: px(28.0),
                spread_radius: px(0.0),
            },
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.20)).into(),
                offset: point(px(0.0), px(32.0)),
                blur_radius: px(64.0),
                spread_radius: px(-12.0),
            },
        ]
    }

    /// 小尺寸标记/按钮投影（FlClash `DashboardShadows.mark`）。
    pub fn shadow_mark() -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.08)).into(),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(3.0),
                spread_radius: px(0.0),
            },
            BoxShadow {
                color: rgba(Self::alpha(0x000000, 0.14)).into(),
                offset: point(px(0.0), px(4.0)),
                blur_radius: px(12.0),
                spread_radius: px(0.0),
            },
        ]
    }

    /// 依据温度给出状态色（<70 正常，<85 警告，否则危险）。
    pub fn temp_color(temp_c: f32) -> u32 {
        if temp_c < 70.0 {
            Self::OK
        } else if temp_c < 85.0 {
            Self::WARN
        } else {
            Self::DANGER
        }
    }
}

/// 字号（px）。
pub struct FontSize;
impl FontSize {
    pub const XS: f32 = 12.0;
    pub const SM: f32 = 13.0;
    pub const MD: f32 = 15.0;
    pub const LG: f32 = 19.0;
    pub const XL: f32 = 28.0;
    pub const XXL: f32 = 36.0;
}

/// 动效时长与缓动曲线（对齐 FlClash / prism_ui 的 motion 参数）。
pub struct Motion;

impl Motion {
    /// 页面切换淡入时长（FlClash `fadeTabDuration = 220ms`）。
    pub const PAGE: Duration = Duration::from_millis(220);
    /// 常规控件过渡时长（FlClash `midDuration = 200ms`）。
    pub const FAST: Duration = Duration::from_millis(200);
    /// 卡片/选中态过渡时长（FlClash `commonDuration = 300ms`）。
    pub const NORMAL: Duration = Duration::from_millis(300);
    /// 仪表条填充时长。
    pub const GAUGE: Duration = Duration::from_millis(320);
    /// 通知进入时长。
    pub const TOAST: Duration = Duration::from_millis(260);
    /// 加载呼吸周期。
    pub const PULSE: Duration = Duration::from_millis(1200);

    /// 三次缓出（接近 `Curves.easeOutCubic`）。
    pub fn ease_out_cubic(t: f32) -> f32 {
        1.0 - (1.0 - t).clamp(0.0, 1.0).powi(3)
    }

    /// 三次缓入缓出（FlClash 页签切换曲线 `Curves.easeInOut`）。
    pub fn ease_in_out_cubic(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
        }
    }

    /// FlClash 导航指示器使用的 `easeInOutCubicEmphasized` 近似曲线。
    pub fn ease_in_out_emphasized(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        // cubic-bezier(0.05, 0.7, 0.1, 1)
        let inv = 1.0 - t;
        let p0 = 0.0;
        let p1 = 0.7;
        let p2 = 1.0;
        let p3 = 1.0;
        let y = inv * inv * inv * p0
            + 3.0 * inv * inv * t * p1
            + 3.0 * inv * t * t * p2
            + t * t * t * p3;
        y.clamp(0.0, 1.0)
    }

    /// 页面进入动画：淡入 + 轻微上移。
    pub fn page_enter() -> Animation {
        Animation::new(Self::PAGE).with_easing(Self::ease_in_out_cubic)
    }

    /// 选中态/按钮进入动画。
    pub fn quick() -> Animation {
        Animation::new(Self::FAST).with_easing(Self::ease_out_cubic)
    }

    /// 导航选中指示过渡（FlClash 导航指示约 300ms 强调缓动）。
    pub fn nav_select() -> Animation {
        Animation::new(Self::NORMAL).with_easing(Self::ease_in_out_emphasized)
    }

    /// 仪表条填充动画。
    pub fn gauge() -> Animation {
        Animation::new(Self::GAUGE).with_easing(Self::ease_out_cubic)
    }

    /// 通知滑入动画。
    pub fn toast_in() -> Animation {
        Animation::new(Self::TOAST).with_easing(Self::ease_out_cubic)
    }

    /// 循环呼吸（加载态）。
    pub fn pulse() -> Animation {
        Animation::new(Self::PULSE)
            .repeat()
            .with_easing(pulsating_between(0.35, 0.9))
    }
}
