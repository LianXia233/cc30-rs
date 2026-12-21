//! 领域模型：复刻 Control Center 3.0 的核心概念（电源模式、风扇、超频、GPU 切换等）。

use serde::{Deserialize, Serialize};

/// 笔记本风扇编号（原版 CC30 支持 CPU 风扇 + GPU 风扇双风扇）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FanIndex {
    /// CPU 风扇（风扇 1）
    Cpu,
    /// GPU 风扇（风扇 2）
    Gpu,
}

impl FanIndex {
    pub fn all() -> [FanIndex; 2] {
        [FanIndex::Cpu, FanIndex::Gpu]
    }

    pub fn label(self) -> &'static str {
        match self {
            FanIndex::Cpu => "CPU 风扇",
            FanIndex::Gpu => "GPU 风扇",
        }
    }
}

/// 电源模式（与 CC30 原版一致的四档：安静 / 省电 / 性能 / 娱乐）。
///
/// 数值编号与原版 WMI 协议一致：
/// `0=安静(Quiet), 1=省电(PowerSaving), 2=性能(Performance), 3=娱乐(Entertainment)`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PowerMode {
    /// 安静：低噪音，功耗与风扇转速受限
    #[default]
    Quiet,
    /// 省电：偏重续航，限制性能释放
    PowerSaving,
    /// 性能：满功耗释放，风扇激进
    Performance,
    /// 娱乐：均衡功耗与噪音
    Entertainment,
}

impl PowerMode {
    /// 协议编号（SetWMI 121/25 的 data 值）。
    pub fn id(self) -> u8 {
        match self {
            PowerMode::Quiet => 0,
            PowerMode::PowerSaving => 1,
            PowerMode::Performance => 2,
            PowerMode::Entertainment => 3,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(PowerMode::Quiet),
            1 => Some(PowerMode::PowerSaving),
            2 => Some(PowerMode::Performance),
            3 => Some(PowerMode::Entertainment),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PowerMode::Quiet => "安静模式",
            PowerMode::PowerSaving => "省电模式",
            PowerMode::Performance => "性能模式",
            PowerMode::Entertainment => "娱乐模式",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PowerMode::Quiet => "低噪音优先，CPU/GPU 功耗与风扇转速受限",
            PowerMode::PowerSaving => "续航优先，限制性能释放与待机功耗",
            PowerMode::Performance => "持续满功耗释放，风扇曲线激进",
            PowerMode::Entertainment => "均衡功耗、性能与噪音表现",
        }
    }

    pub fn all() -> [PowerMode; 4] {
        [PowerMode::PowerSaving, PowerMode::Quiet, PowerMode::Performance, PowerMode::Entertainment]
    }
}

/// 风扇工作模式（编号与原版 SetWMI(121,1,mode) 一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FanMode {
    /// 自动：跟随 BIOS/EC 温度曲线
    #[default]
    Auto,
    /// 最大：全速运转
    Max,
    /// 静音：低噪音曲线
    Silent,
    /// 自定义：使用用户曲线（WMI 命令 14）
    Custom,
}

impl FanMode {
    /// 协议编号：Auto=0, Max=1, Silent=2, Custom=6。
    pub fn id(self) -> u8 {
        match self {
            FanMode::Auto => 0,
            FanMode::Max => 1,
            FanMode::Silent => 2,
            FanMode::Custom => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FanMode::Auto => "自动",
            FanMode::Max => "最大",
            FanMode::Silent => "静音",
            FanMode::Custom => "自定义",
        }
    }

    pub fn all() -> [FanMode; 4] {
        [FanMode::Auto, FanMode::Max, FanMode::Silent, FanMode::Custom]
    }
}

/// 自定义风扇曲线的可编辑控制点（对应原版 T2/D2/T3/D3）。
///
/// 原版 BIOS 固定 `T1=0/T4=100/D4=100`，用户只能调整中间两个拐点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanCurve {
    /// 第二拐点温度（℃）
    pub t2: u8,
    /// 第二拐点占空比（%）
    pub d2: u8,
    /// 第三拐点温度（℃）
    pub t3: u8,
    /// 第三拐点占空比（%）
    pub d3: u8,
}

impl Default for FanCurve {
    fn default() -> Self {
        Self { t2: 50, d2: 40, t3: 70, d3: 80 }
    }
}

impl FanCurve {
    pub fn validate(&self) -> Result<(), String> {
        if !(35..=85).contains(&self.t2) {
            return Err(format!("T2 需在 35-85℃ 之间（当前 {}）", self.t2));
        }
        if !(self.t2 + 5..=95).contains(&self.t3) {
            return Err(format!("T3 需高于 T2 至少 5℃ 且不超过 95℃（当前 {}）", self.t3));
        }
        if !(20..=99).contains(&self.d2) {
            return Err(format!("D2 需在 20-99% 之间（当前 {}）", self.d2));
        }
        if !(self.d2 + 1..=100).contains(&self.d3) {
            return Err(format!("D3 需高于 D2（当前 {}）", self.d3));
        }
        Ok(())
    }
}

/// 自定义风扇曲线节点：(温度摄氏度, 风扇占空比百分比)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FanCurvePoint {
    pub temp_c: u8,
    pub duty_pct: u8,
}

/// GPU 输出模式（原版 GPU Switch，编号 1-4 与协议一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GpuMode {
    /// 仅核显
    Integrated,
    /// 独显直连
    Discrete,
    /// 混合输出（MSHybrid / Optimus）
    #[default]
    #[serde(alias = "Hybrid")]
    MsHybrid,
    /// 动态切换
    Dynamic,
}

impl GpuMode {
    /// 协议编号 1..=4。
    pub fn id(self) -> u8 {
        match self {
            GpuMode::Integrated => 1,
            GpuMode::Discrete => 2,
            GpuMode::MsHybrid => 3,
            GpuMode::Dynamic => 4,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(GpuMode::Integrated),
            2 => Some(GpuMode::Discrete),
            3 => Some(GpuMode::MsHybrid),
            4 => Some(GpuMode::Dynamic),
            _ => None,
        }
    }

    /// 能力位图索引（0..=3）。
    pub fn bit_index(self) -> u8 {
        self.id() - 1
    }

    pub fn label(self) -> &'static str {
        match self {
            GpuMode::Integrated => "仅核显",
            GpuMode::Discrete => "独显直连",
            GpuMode::MsHybrid => "MSHybrid 混合输出",
            GpuMode::Dynamic => "动态切换",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            GpuMode::Integrated => "仅核显输出，最省电",
            GpuMode::Discrete => "独显直连屏幕，延迟最低",
            GpuMode::MsHybrid => "核显+独显混合输出（Optimus）",
            GpuMode::Dynamic => "按负载动态切换输出",
        }
    }

    pub fn all() -> [GpuMode; 4] {
        [GpuMode::Integrated, GpuMode::Discrete, GpuMode::MsHybrid, GpuMode::Dynamic]
    }
}

/// 键盘背光状态（原版 LED Keyboard：最多三区 RGB + 4 档亮度 + 灯效）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BacklightState {
    /// 背光总开关
    pub power: bool,
    /// 亮度档位 1-4（原版 4 档）
    pub brightness_level: u8,
    /// 左/中/右三区颜色
    pub zones: [RgbColor; 3],
    /// 灯效模式
    pub effect: BacklightEffect,
}

impl Default for BacklightState {
    fn default() -> Self {
        Self {
            power: true,
            brightness_level: 3,
            zones: [RgbColor::RED; 3],
            effect: BacklightEffect::Static,
        }
    }
}

impl BacklightState {
    /// 当前主色（区域 0）。
    pub fn primary_color(&self) -> RgbColor {
        self.zones[0]
    }

    /// 将三个区域统一设为同一颜色。
    pub fn set_all_color(&mut self, color: RgbColor) {
        self.zones = [color; 3];
    }

    /// 亮度百分比（用于展示）。
    pub fn brightness_pct(&self) -> u8 {
        self.brightness_level.clamp(0, 4) * 25
    }
}

/// RGB 颜色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const RED: RgbColor = RgbColor { r: 255, g: 0, b: 0 };
    pub const GREEN: RgbColor = RgbColor { r: 0, g: 255, b: 0 };
    pub const BLUE: RgbColor = RgbColor { r: 0, g: 0, b: 255 };
    pub const WHITE: RgbColor = RgbColor { r: 255, g: 255, b: 255 };
    pub const YELLOW: RgbColor = RgbColor { r: 255, g: 255, b: 0 };
    pub const CYAN: RgbColor = RgbColor { r: 0, g: 255, b: 255 };
    pub const MAGENTA: RgbColor = RgbColor { r: 255, g: 0, b: 255 };
    pub const OFF: RgbColor = RgbColor { r: 0, g: 0, b: 0 };

    pub fn presets() -> [RgbColor; 8] {
        [Self::WHITE, Self::RED, Self::GREEN, Self::BLUE, Self::YELLOW, Self::CYAN, Self::MAGENTA, Self::OFF]
    }

    pub fn hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// 键盘灯效（对应原版命令 103 的灯效编码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BacklightEffect {
    #[default]
    Static,
    Breathing,
    Wave,
    Cycle,
    Flash,
    Random,
    Tempo,
}

impl BacklightEffect {
    pub fn label(self) -> &'static str {
        match self {
            BacklightEffect::Static => "常亮",
            BacklightEffect::Breathing => "呼吸",
            BacklightEffect::Wave => "波浪",
            BacklightEffect::Cycle => "循环",
            BacklightEffect::Flash => "闪烁",
            BacklightEffect::Random => "随机",
            BacklightEffect::Tempo => "律动",
        }
    }

    /// 原版 SetDCHU_Data(103, u32) 的灯效编码；常亮模式只下发颜色不下发该编码。
    pub fn command_code(self) -> Option<u32> {
        match self {
            BacklightEffect::Static => None,
            BacklightEffect::Breathing => Some(0x1002_A000),
            BacklightEffect::Wave => Some(0xB000_0000),
            BacklightEffect::Cycle => Some(0x3300_0000),
            BacklightEffect::Flash => Some(0xA000_0000),
            BacklightEffect::Random => Some(0x7000_0000),
            BacklightEffect::Tempo => Some(0x9000_0000),
        }
    }

    pub fn all() -> [BacklightEffect; 7] {
        [
            BacklightEffect::Static,
            BacklightEffect::Breathing,
            BacklightEffect::Wave,
            BacklightEffect::Cycle,
            BacklightEffect::Flash,
            BacklightEffect::Random,
            BacklightEffect::Tempo,
        ]
    }
}

/// 电池养护（原版 Flexicharger）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChargeLimit {
    /// 是否启用 Flexicharger
    pub enabled: bool,
    /// 充电起始电量（%）
    pub start_pct: u8,
    /// 充电截止电量（%）
    pub stop_pct: u8,
}

impl Default for ChargeLimit {
    fn default() -> Self {
        Self { enabled: false, start_pct: 70, stop_pct: 80 }
    }
}

impl ChargeLimit {
    pub fn validate(&self) -> Result<(), String> {
        if self.start_pct < 30 || self.start_pct > 95 {
            return Err(format!("充电起始电量需在 30-95 之间（当前 {}）", self.start_pct));
        }
        if self.stop_pct < 40 || self.stop_pct > 100 {
            return Err(format!("充电截止电量需在 40-100 之间（当前 {}）", self.stop_pct));
        }
        if self.stop_pct <= self.start_pct + 5 {
            return Err("充电截止电量应至少高于起始电量 5%".to_string());
        }
        Ok(())
    }
}

/// Flexikey 配置（原版 `C:\ComboKey\profile.xml` + `kb.dll` 过滤驱动的输入重映射）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FlexikeyConfig {
    /// 是否启用键盘过滤驱动
    pub enabled: bool,
    /// 映射列表
    pub mappings: Vec<FlexiMapping>,
}

/// 单条 Flexikey 映射。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlexiMapping {
    /// 触发键虚拟键码（Win32 VK 码）
    pub trigger_vk: u16,
    /// 触发后的动作
    pub action: FlexiAction,
    /// 是否启用该条映射
    pub enabled: bool,
}

/// Flexikey 动作类型（对应原版 `KeyGlobal.KeyActionType`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum FlexiAction {
    /// 重映射为另一个按键（单键按键序列）
    KeyPress { vk: u16 },
    /// 按键宏序列（按下并抬起序列中的每个键）
    Sequence { keys: Vec<u16> },
    /// 输入一段文本（UTF-16 经 `CreateStringKey` 注入）
    Text { text: String },
    /// 禁用该触发键
    Disable,
}

impl FlexiAction {
    pub fn label(&self) -> String {
        match self {
            FlexiAction::KeyPress { vk } => format!("映射为 {}", vk_label(*vk)),
            FlexiAction::Sequence { keys } => {
                let names: Vec<String> = keys.iter().map(|k| vk_label(*k)).collect();
                format!("按键宏 [{}]", names.join(" + "))
            }
            FlexiAction::Text { text } => format!("输入文本「{text}」"),
            FlexiAction::Disable => "禁用该键".to_string(),
        }
    }
}

/// 常见 Win32 虚拟键码显示名。
pub fn vk_label(vk: u16) -> String {
    match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x10 => "Shift".into(),
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x13 => "Pause".into(),
        0x14 => "CapsLock".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x2C => "PrintScreen".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x5B => "Win".into(),
        0x5C => "WinR".into(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x90 => "NumLock".into(),
        0x91 => "ScrollLock".into(),
        0xAD => "静音".into(),
        0xAE => "音量-".into(),
        0xAF => "音量+".into(),
        0xB0 => "下一曲".into(),
        0xB1 => "上一曲".into(),
        0xB2 => "停止".into(),
        0xB3 => "播放/暂停".into(),
        0xB7 => "计算器".into(),
        0xA0..=0xA5 => ["左Shift", "右Shift", "左Ctrl", "右Ctrl", "左Alt", "右Alt"]
            [((vk - 0xA0) as usize).min(5)]
            .to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        other => format!("VK_{other:02X}"),
    }
}

/// 当前硬件能力集合（由后端探测决定 UI 可用性）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Capabilities {
    pub fan_control: bool,
    /// 自定义风扇曲线（WMI 命令 14）
    pub fan_curve: bool,
    pub power_mode: bool,
    pub gpu_switch: bool,
    pub battery_limit: bool,
    pub keyboard_backlight: bool,
    /// 三区 RGB（否则为白色背光）
    pub rgb_keyboard: bool,
    /// Flexikey 键盘过滤驱动（kb.dll）
    pub flexikey: bool,
}

/// 单个风扇实时状态。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct FanStatus {
    pub rpm: Option<u32>,
    pub duty_pct: Option<u8>,
    pub mode: FanMode,
}

/// CPU 实时状态。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct CpuStatus {
    pub temp_c: Option<f32>,
    pub usage_pct: Option<f32>,
    pub freq_ghz: Option<f32>,
}

/// GPU 实时状态。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct GpuStatus {
    pub vendor: GpuVendor,
    pub temp_c: Option<f32>,
    pub usage_pct: Option<f32>,
    pub freq_mhz: Option<u32>,
    pub power_watts: Option<f32>,
}

/// GPU 厂商。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GpuVendor {
    #[default]
    Unknown,
    Nvidia,
    Amd,
    Intel,
}

impl GpuVendor {
    pub fn label(self) -> &'static str {
        match self {
            GpuVendor::Unknown => "未检测",
            GpuVendor::Nvidia => "NVIDIA",
            GpuVendor::Amd => "AMD",
            GpuVendor::Intel => "Intel",
        }
    }
}

/// 电池实时状态（融合 WMI 7 电池包与系统电源状态）。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct BatteryStatus {
    pub pct: Option<u8>,
    pub charging: Option<bool>,
    /// 是否接入交流电
    pub ac_online: Option<bool>,
    /// 循环次数（WMI 7）
    pub cycle_count: Option<u16>,
    /// 设计容量（mWh，WMI 7）
    pub design_capacity_mwh: Option<u32>,
    /// 满充容量（mWh，WMI 7）
    pub full_capacity_mwh: Option<u32>,
    /// 当前生效的充电区间（由 WMI 17 读取）
    pub charge_limit: Option<ChargeLimit>,
}

impl BatteryStatus {
    /// 电池健康度（满充容量 / 设计容量，%）。
    pub fn health_pct(&self) -> Option<u8> {
        match (self.full_capacity_mwh, self.design_capacity_mwh) {
            (Some(full), Some(design)) if design > 0 => {
                Some(((full as f32 / design as f32) * 100.0).round().min(255.0) as u8)
            }
            _ => None,
        }
    }
}

/// 一次完整的监控快照（UI 仪表盘数据源）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonitorSnapshot {
    /// Unix 毫秒时间戳
    pub timestamp_ms: u64,
    pub cpu: CpuStatus,
    pub gpu: GpuStatus,
    /// [CPU 风扇, GPU 风扇]
    pub fans: [FanStatus; 2],
    pub battery: BatteryStatus,
    pub power_mode: PowerMode,
    pub gpu_mode: GpuMode,
    /// GPU 切换可选模式位图：bit0 仅核显, bit1 独显直连, bit2 MSHybrid, bit3 动态
    pub gpu_switch_mask: u8,
    pub capabilities: Capabilities,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 电源模式清单完整() {
        assert_eq!(PowerMode::all().len(), 4);
        assert_eq!(PowerMode::default(), PowerMode::Quiet);
        for mode in PowerMode::all() {
            assert_eq!(PowerMode::from_id(mode.id()), Some(mode));
        }
    }

    #[test]
    fn 充电阈值校验() {
        assert!(ChargeLimit { enabled: true, start_pct: 70, stop_pct: 80 }.validate().is_ok());
        assert!(ChargeLimit { enabled: true, start_pct: 20, stop_pct: 80 }.validate().is_err());
        assert!(ChargeLimit { enabled: true, start_pct: 75, stop_pct: 76 }.validate().is_err());
    }

    #[test]
    fn 风扇曲线校验() {
        assert!(FanCurve::default().validate().is_ok());
        assert!(FanCurve { t2: 50, d2: 40, t3: 45, d3: 80 }.validate().is_err());
        assert!(FanCurve { t2: 50, d2: 80, t3: 70, d3: 60 }.validate().is_err());
    }

    #[test]
    fn 颜色十六进制() {
        assert_eq!(RgbColor::RED.hex_string(), "#FF0000");
        assert_eq!(RgbColor::OFF.hex_string(), "#000000");
    }
}
