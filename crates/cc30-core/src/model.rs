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

/// 电源模式（复刻原版四档：安静 / 办公 / 游戏 / 性能增强）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PowerMode {
    /// 安静：限制功耗、低转速，适合夜间轻载
    Quiet,
    /// 办公：默认平衡档
    #[default]
    Office,
    /// 游戏：解除限制、风扇激进
    Game,
    /// 性能增强：允许长时间满功耗释放
    Turbo,
}

impl PowerMode {
    pub fn label(self) -> &'static str {
        match self {
            PowerMode::Quiet => "安静模式",
            PowerMode::Office => "办公模式",
            PowerMode::Game => "游戏模式",
            PowerMode::Turbo => "性能增强",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PowerMode::Quiet => "低噪音 / 低功耗，CPU+GPU 功耗封顶",
            PowerMode::Office => "均衡的功耗与噪音表现",
            PowerMode::Game => "高功耗释放，风扇曲线更激进",
            PowerMode::Turbo => "持续满功耗释放，噪音与功耗最高",
        }
    }

    pub fn all() -> [PowerMode; 4] {
        [PowerMode::Quiet, PowerMode::Office, PowerMode::Game, PowerMode::Turbo]
    }
}

/// 风扇工作模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FanMode {
    /// 自动：跟随温度曲线（EC/驱动控制）
    #[default]
    Auto,
    /// 全速：100% 占空比
    FullSpeed,
    /// 自定义：手动占空比或曲线
    Custom,
}

/// 自定义风扇曲线节点：(温度摄氏度, 风扇占空比百分比)。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FanCurvePoint {
    pub temp_c: u8,
    pub duty_pct: u8,
}

/// GPU 输出模式（原版 GPU Switch）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GpuMode {
    /// 混合输出：iGPU + dGPU，省电（Optimus）
    #[default]
    Hybrid,
    /// 独显直连：仅 dGPU 输出，延迟最低，重启生效
    DiscreteOnly,
}

impl GpuMode {
    pub fn label(self) -> &'static str {
        match self {
            GpuMode::Hybrid => "混合模式",
            GpuMode::DiscreteOnly => "独显直连",
        }
    }
}

/// 键盘背光状态（原版 LED Keyboard）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BacklightState {
    /// 亮度 0-100
    pub brightness_pct: u8,
    /// RGB 三色（部分机型为三区颜色）
    pub color: RgbColor,
    /// 灯效模式
    pub effect: BacklightEffect,
}

impl Default for BacklightState {
    fn default() -> Self {
        Self { brightness_pct: 50, color: RgbColor { r: 255, g: 0, b: 0 }, effect: BacklightEffect::Static }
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

/// 键盘灯效。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BacklightEffect {
    #[default]
    Static,
    Breathing,
    Blinking,
    Wave,
}

impl BacklightEffect {
    pub fn label(self) -> &'static str {
        match self {
            BacklightEffect::Static => "常亮",
            BacklightEffect::Breathing => "呼吸",
            BacklightEffect::Blinking => "闪烁",
            BacklightEffect::Wave => "波浪",
        }
    }

    pub fn all() -> [BacklightEffect; 4] {
        [BacklightEffect::Static, BacklightEffect::Breathing, BacklightEffect::Blinking, BacklightEffect::Wave]
    }
}

/// 超频配置（原版 CPU/GPU Overclocking）。
/// 真实应用依赖 EC/驱动支持；无支持的后端会返回不支持错误。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverclockProfile {
    pub enabled: bool,
    /// CPU 频率偏移（MHz），可正可负
    pub cpu_offset_mhz: i32,
    /// GPU 核心偏移（MHz）
    pub gpu_core_offset_mhz: i32,
    /// GPU 显存偏移（MHz）
    pub gpu_mem_offset_mhz: i32,
}

impl Default for OverclockProfile {
    fn default() -> Self {
        Self { enabled: false, cpu_offset_mhz: 0, gpu_core_offset_mhz: 0, gpu_mem_offset_mhz: 0 }
    }
}

/// 超频可调字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverclockField {
    Cpu,
    GpuCore,
    GpuMem,
}

impl OverclockProfile {
    /// 读取某个字段的当前偏移。
    pub fn read(&self, field: OverclockField) -> i32 {
        match field {
            OverclockField::Cpu => self.cpu_offset_mhz,
            OverclockField::GpuCore => self.gpu_core_offset_mhz,
            OverclockField::GpuMem => self.gpu_mem_offset_mhz,
        }
    }

    /// 按步长调整某个字段，并限制在安全范围 ±500MHz 内。
    pub fn adjust(&mut self, field: OverclockField, delta: i32) {
        let clamp = |v: i32| v.clamp(-500, 500);
        match field {
            OverclockField::Cpu => self.cpu_offset_mhz = clamp(self.cpu_offset_mhz + delta),
            OverclockField::GpuCore => {
                self.gpu_core_offset_mhz = clamp(self.gpu_core_offset_mhz + delta)
            }
            OverclockField::GpuMem => self.gpu_mem_offset_mhz = clamp(self.gpu_mem_offset_mhz + delta),
        }
    }
}

/// 电池养护（原版 Flexicharger）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChargeLimit {
    /// 充电起始电量（%）
    pub start_pct: u8,
    /// 充电截止电量（%）
    pub stop_pct: u8,
}

impl Default for ChargeLimit {
    fn default() -> Self {
        Self { start_pct: 70, stop_pct: 80 }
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

/// Flexikey 宏键定义。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroKey {
    /// 触发键名（如 "K1"，原版 Flexikey 的可编程键）
    pub key: String,
    /// 输出文本或按键序列
    pub action: String,
    /// 是否启用
    pub enabled: bool,
}

/// 当前硬件能力集合（由后端探测决定 UI 可用性）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Capabilities {
    pub fan_control: bool,
    pub power_mode: bool,
    pub overclocking: bool,
    pub gpu_switch: bool,
    pub battery_limit: bool,
    pub keyboard_backlight: bool,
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

/// 电池实时状态。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct BatteryStatus {
    pub pct: Option<u8>,
    pub charging: Option<bool>,
    /// 当前生效的充电截止阈值（若已设置）
    pub charge_limit: Option<u8>,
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
    pub capabilities: Capabilities,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 电源模式清单完整() {
        assert_eq!(PowerMode::all().len(), 4);
        assert_eq!(PowerMode::default(), PowerMode::Office);
    }

    #[test]
    fn 充电阈值校验() {
        assert!(ChargeLimit { start_pct: 70, stop_pct: 80 }.validate().is_ok());
        assert!(ChargeLimit { start_pct: 20, stop_pct: 80 }.validate().is_err());
        assert!(ChargeLimit { start_pct: 75, stop_pct: 76 }.validate().is_err());
    }

    #[test]
    fn 颜色十六进制() {
        assert_eq!(RgbColor::RED.hex_string(), "#FF0000");
        assert_eq!(RgbColor::OFF.hex_string(), "#000000");
    }
}
