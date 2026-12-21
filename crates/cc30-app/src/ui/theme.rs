//! 浅色（白色）主题：默认主题，干净明亮的办公风格。

/// 主题色板。
pub struct Theme;

impl Theme {
    /// 窗口底色（浅灰白）
    pub const BG: u32 = 0xf5f7fb;
    /// 侧边栏底色（纯白）
    pub const SIDEBAR: u32 = 0xffffff;
    /// 卡片底色（纯白）
    pub const CARD: u32 = 0xffffff;
    /// 卡片悬停底色
    pub const CARD_HOVER: u32 = 0xeef3fb;
    /// 主强调色（蓝色）
    pub const ACCENT: u32 = 0x2563eb;
    /// 成功/正常
    pub const OK: u32 = 0x16a34a;
    /// 警告（温度偏高）
    pub const WARN: u32 = 0xd97706;
    /// 危险（温度过高/错误）
    pub const DANGER: u32 = 0xdc2626;
    /// 主文本
    pub const TEXT: u32 = 0x1f2937;
    /// 次级文本
    pub const TEXT_DIM: u32 = 0x6b7280;
    /// 分隔线
    pub const BORDER: u32 = 0xe5e7eb;
    /// 控件底色（浅色按钮/输入框）
    pub const SURFACE: u32 = 0xeef2f8;
    /// 控件悬停底色
    pub const SURFACE_HOVER: u32 = 0xe0e7f2;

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
    pub const XS: f32 = 11.0;
    pub const SM: f32 = 13.0;
    pub const MD: f32 = 15.0;
    pub const LG: f32 = 18.0;
    pub const XL: f32 = 26.0;
    pub const XXL: f32 = 38.0;
}
