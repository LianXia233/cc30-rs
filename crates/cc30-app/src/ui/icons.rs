//! 自绘矢量图标：全部通过 GPUI canvas + PathBuilder 实时绘制，
//! 不依赖字体字形、外部图片或 SVG 资源文件。
//!
//! 所有图标统一在 24×24 设计网格上定义，按目标尺寸等比缩放。

use gpui::*;

use super::theme::Theme;

/// 图标类型（应用功能图标集合）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// 仪表盘（四宫格）
    Dashboard,
    /// 电源模式（电源符号）
    Power,
    /// 风扇
    Fan,
    /// 超频（闪电）
    Overclock,
    /// CPU（芯片）
    Cpu,
    /// 显示 / GPU
    Monitor,
    /// 电池
    Battery,
    /// 键盘背光
    Keyboard,
    /// Flexikey 宏（星芒）
    Flexikey,
    /// 设置（齿轮）
    Settings,
    /// 温度计
    Thermometer,
}

/// 绘制一个功能图标。
pub fn icon(kind: IconKind, size: f32, color: u32) -> AnyElement {
    let color = rgb(color);
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| paint_icon(kind, bounds, color, window),
    )
    .size(px(size))
    .flex_shrink_0()
    .into_any_element()
}

/// 应用品牌标识：强调色圆角方块 + 白色闪电。
pub fn brand_mark(size: f32) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let (_scale, pt) = frame(bounds);

            // 圆角方块底
            let mut bg = PathBuilder::fill();
            rounded_rect(&mut bg, &pt, 1.0, 1.0, 22.0, 22.0, 6.0);
            paint(&mut bg, rgb(Theme::ACCENT), window);

            // 白色闪电
            let mut bolt = PathBuilder::fill();
            bolt.add_polygon(
                &[
                    pt(13.6, 3.2),
                    pt(6.2, 13.2),
                    pt(11.2, 13.2),
                    pt(10.6, 20.8),
                    pt(18.0, 10.8),
                    pt(13.0, 10.8),
                ],
                true,
            );
            paint(&mut bolt, rgb(0xffffff), window);
        },
    )
    .size(px(size))
    .flex_shrink_0()
    .into_any_element()
}

// ============ 绘制基础 ============

/// 建立设计坐标(24×24) -> 屏幕像素的映射，返回缩放系数与坐标映射闭包。
fn frame(bounds: Bounds<Pixels>) -> (f32, impl Fn(f32, f32) -> Point<Pixels>) {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let scale = w.min(h) / 24.0;
    let ox = bounds.origin.x;
    let oy = bounds.origin.y;
    let pt = move |x: f32, y: f32| Point { x: ox + px(x * scale), y: oy + px(y * scale) };
    (scale, pt)
}

/// 描边路径的线宽（设计网格单位，随缩放）。
const STROKE: f32 = 1.8;

fn paint(builder: &mut PathBuilder, color: Rgba, window: &mut Window) {
    if let Ok(path) = std::mem::take(builder).build() {
        window.paint_path(path, color);
    }
}

/// 圆角矩形（三次贝塞尔近似），可同时用于描边/填充 builder。
fn rounded_rect(
    b: &mut PathBuilder,
    pt: &impl Fn(f32, f32) -> Point<Pixels>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.5523;
    b.move_to(pt(x + r, y));
    b.line_to(pt(x + w - r, y));
    b.cubic_bezier_to(pt(x + w, y + r), pt(x + w - r + k, y), pt(x + w, y + r - k));
    b.line_to(pt(x + w, y + h - r));
    b.cubic_bezier_to(pt(x + w - r, y + h), pt(x + w, y + h - r + k), pt(x + w - r + k, y + h));
    b.line_to(pt(x + r, y + h));
    b.cubic_bezier_to(pt(x, y + h - r), pt(x + r - k, y + h), pt(x, y + h - r + k));
    b.line_to(pt(x, y + r));
    b.cubic_bezier_to(pt(x + r, y), pt(x, y + r - k), pt(x + r - k, y));
    b.close();
}

/// 圆（多边形逼近）。
fn circle(
    b: &mut PathBuilder,
    pt: &impl Fn(f32, f32) -> Point<Pixels>,
    cx: f32,
    cy: f32,
    r: f32,
    segments: u32,
) {
    let mut points = Vec::with_capacity(segments as usize);
    for i in 0..segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        points.push(pt(cx + r * c, cy + r * s));
    }
    b.add_polygon(&points, true);
}

/// 直线段（独立子路径）。
fn line(b: &mut PathBuilder, pt: &impl Fn(f32, f32) -> Point<Pixels>, x1: f32, y1: f32, x2: f32, y2: f32) {
    b.move_to(pt(x1, y1));
    b.line_to(pt(x2, y2));
}

// ============ 图标绘制 ============

fn paint_icon(kind: IconKind, bounds: Bounds<Pixels>, color: Rgba, window: &mut Window) {
    let (scale, pt) = frame(bounds);
    let stroke_w = px(STROKE * scale);

    match kind {
        IconKind::Dashboard => {
            let mut b = PathBuilder::stroke(stroke_w);
            rounded_rect(&mut b, &pt, 3.0, 3.0, 7.4, 7.4, 1.8);
            rounded_rect(&mut b, &pt, 13.6, 3.0, 7.4, 7.4, 1.8);
            rounded_rect(&mut b, &pt, 3.0, 13.6, 7.4, 7.4, 1.8);
            rounded_rect(&mut b, &pt, 13.6, 13.6, 7.4, 7.4, 1.8);
            paint(&mut b, color, window);
        }
        IconKind::Power => {
            // 电源符号：上方开口圆弧 + 竖线
            let mut b = PathBuilder::stroke(stroke_w);
            let (cx, cy, r) = (12.0_f32, 12.8_f32, 7.2_f32);
            let a1 = -60.0_f32.to_radians();
            let a2 = 240.0_f32.to_radians();
            b.move_to(pt(cx + r * a1.cos(), cy + r * a1.sin()));
            b.arc_to(
                Point { x: px(r * scale), y: px(r * scale) },
                px(0.0),
                true,
                true,
                pt(cx + r * a2.cos(), cy + r * a2.sin()),
            );
            line(&mut b, &pt, 12.0, 2.6, 12.0, 11.0);
            paint(&mut b, color, window);
        }
        IconKind::Fan => {
            let mut b = PathBuilder::stroke(stroke_w);
            circle(&mut b, &pt, 12.0, 12.0, 8.6, 36);
            // 三片扇叶
            for angle in [90.0_f32, 210.0, 330.0] {
                let a = angle.to_radians();
                circle(&mut b, &pt, 12.0 + 4.4 * a.cos(), 12.0 + 4.4 * a.sin(), 2.5, 20);
            }
            paint(&mut b, color, window);
            // 中心轴
            let mut hub = PathBuilder::fill();
            circle(&mut hub, &pt, 12.0, 12.0, 1.7, 16);
            paint(&mut hub, color, window);
        }
        IconKind::Overclock => {
            let mut b = PathBuilder::fill();
            b.add_polygon(
                &[
                    pt(13.6, 2.0),
                    pt(5.2, 13.2),
                    pt(10.8, 13.2),
                    pt(10.2, 22.0),
                    pt(18.8, 10.8),
                    pt(13.2, 10.8),
                ],
                true,
            );
            paint(&mut b, color, window);
        }
        IconKind::Cpu => {
            let mut b = PathBuilder::stroke(stroke_w);
            rounded_rect(&mut b, &pt, 6.0, 6.0, 12.0, 12.0, 2.0);
            rounded_rect(&mut b, &pt, 9.6, 9.6, 4.8, 4.8, 0.9);
            // 四边引脚
            for x in [9.4_f32, 12.0, 14.6] {
                line(&mut b, &pt, x, 2.6, x, 6.0);
                line(&mut b, &pt, x, 18.0, x, 21.4);
            }
            for y in [9.4_f32, 12.0, 14.6] {
                line(&mut b, &pt, 2.6, y, 6.0, y);
                line(&mut b, &pt, 18.0, y, 21.4, y);
            }
            paint(&mut b, color, window);
        }
        IconKind::Monitor => {
            let mut b = PathBuilder::stroke(stroke_w);
            rounded_rect(&mut b, &pt, 2.6, 4.0, 18.8, 12.2, 2.0);
            line(&mut b, &pt, 12.0, 16.2, 12.0, 20.0);
            line(&mut b, &pt, 7.8, 20.4, 16.2, 20.4);
            paint(&mut b, color, window);
        }
        IconKind::Battery => {
            let mut b = PathBuilder::stroke(stroke_w);
            rounded_rect(&mut b, &pt, 2.2, 7.4, 17.2, 9.2, 2.0);
            paint(&mut b, color, window);
            let mut fill = PathBuilder::fill();
            rounded_rect(&mut fill, &pt, 19.8, 10.2, 2.4, 3.6, 1.0);
            rounded_rect(&mut fill, &pt, 4.6, 9.8, 7.0, 4.4, 1.0);
            paint(&mut fill, color, window);
        }
        IconKind::Keyboard => {
            let mut b = PathBuilder::stroke(stroke_w);
            rounded_rect(&mut b, &pt, 2.0, 6.2, 20.0, 11.6, 2.2);
            paint(&mut b, color, window);
            let mut fill = PathBuilder::fill();
            for x in [5.0_f32, 8.2, 11.4, 14.6, 17.8] {
                rounded_rect(&mut fill, &pt, x, 9.4, 1.8, 1.8, 0.5);
            }
            for x in [5.0_f32, 8.2, 14.6, 17.8] {
                rounded_rect(&mut fill, &pt, x, 13.0, 1.8, 1.8, 0.5);
            }
            rounded_rect(&mut fill, &pt, 10.6, 13.0, 3.2, 1.8, 0.5);
            paint(&mut fill, color, window);
        }
        IconKind::Flexikey => {
            let mut b = PathBuilder::fill();
            b.add_polygon(
                &[
                    pt(12.0, 2.2),
                    pt(14.4, 9.6),
                    pt(21.8, 12.0),
                    pt(14.4, 14.4),
                    pt(12.0, 21.8),
                    pt(9.6, 14.4),
                    pt(2.2, 12.0),
                    pt(9.6, 9.6),
                ],
                true,
            );
            paint(&mut b, color, window);
        }
        IconKind::Settings => {
            let mut b = PathBuilder::stroke(stroke_w);
            circle(&mut b, &pt, 12.0, 12.0, 3.2, 24);
            circle(&mut b, &pt, 12.0, 12.0, 6.4, 32);
            // 八个轮齿
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let (s, c) = a.sin_cos();
                line(&mut b, &pt, 12.0 + 6.8 * c, 12.0 + 6.8 * s, 12.0 + 8.8 * c, 12.0 + 8.8 * s);
            }
            paint(&mut b, color, window);
        }
        IconKind::Thermometer => {
            let mut fill = PathBuilder::fill();
            rounded_rect(&mut fill, &pt, 10.6, 2.6, 2.8, 12.0, 1.4);
            circle(&mut fill, &pt, 12.0, 17.4, 3.4, 24);
            paint(&mut fill, color, window);
            let mut b = PathBuilder::stroke(px(1.5 * scale));
            line(&mut b, &pt, 15.6, 6.4, 17.8, 6.4);
            line(&mut b, &pt, 15.6, 9.4, 17.2, 9.4);
            line(&mut b, &pt, 15.6, 12.4, 17.8, 12.4);
            paint(&mut b, color, window);
        }
    }
}
