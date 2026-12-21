//! 应用配置持久化：JSON 存储，路径经由 `dirs` 跨平台解析，不硬编码系统路径。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::*;

/// 应用配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 界面语言："zh-CN" / "en"
    pub language: String,
    /// 主题："light"（默认白色） / "dark"
    pub theme: String,
    /// 监控轮询间隔（毫秒）
    pub refresh_interval_ms: u64,
    /// 护眼蓝光过滤开关（0 关闭；>0 为色温强度 1-100）
    pub blue_light_filter: u8,
    pub power_mode: PowerMode,
    pub fans: FansConfig,
    pub battery: ChargeLimit,
    pub keyboard: BacklightState,
    pub gpu_mode: GpuMode,
    pub overclock: OverclockProfile,
    /// Flexikey 宏键列表
    pub macros: Vec<MacroKey>,
}

/// 风扇配置（模式为全局，曲线按风扇保存）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FansConfig {
    /// 全局风扇模式（原版 SetWMI(121,1,mode)）
    pub mode: FanMode,
    /// CPU 风扇自定义曲线
    pub cpu_curve: FanCurve,
    /// GPU 风扇自定义曲线
    pub gpu_curve: FanCurve,
}

impl Default for FansConfig {
    fn default() -> Self {
        Self { mode: FanMode::Auto, cpu_curve: FanCurve::default(), gpu_curve: FanCurve::default() }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            theme: "light".to_string(),
            refresh_interval_ms: 1000,
            blue_light_filter: 0,
            power_mode: PowerMode::default(),
            fans: FansConfig::default(),
            battery: ChargeLimit::default(),
            keyboard: BacklightState::default(),
            gpu_mode: GpuMode::default(),
            overclock: OverclockProfile::default(),
            macros: Vec::new(),
        }
    }
}

impl AppConfig {
    /// 返回配置文件路径：<系统配置目录>/cc30/config.json。
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("cc30").join("config.json"))
    }

    /// 从磁盘加载配置；文件缺失或损坏时返回默认配置。
    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                eprintln!("[cc30] 配置解析失败，已回退默认值：{e}（路径：{}）", path.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    /// 保存配置到磁盘（原子替换写入）。
    pub fn save(&self) -> anyhow::Result<()> {
        let Some(path) = Self::config_path() else {
            anyhow::bail!("无法定位系统配置目录");
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// 取指定风扇的自定义曲线。
    pub fn fan_curve(&self, fan: FanIndex) -> FanCurve {
        match fan {
            FanIndex::Cpu => self.fans.cpu_curve,
            FanIndex::Gpu => self.fans.gpu_curve,
        }
    }

    /// 设置指定风扇的自定义曲线。
    pub fn set_fan_curve(&mut self, fan: FanIndex, curve: FanCurve) {
        match fan {
            FanIndex::Cpu => self.fans.cpu_curve = curve,
            FanIndex::Gpu => self.fans.gpu_curve = curve,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 默认配置可序列化往返() {
        let cfg = AppConfig::default();
        let text = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(cfg, back);
    }

    #[test]
    fn 部分字段缺失时补默认值() {
        let back: AppConfig = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(back.language, "en");
        assert_eq!(back.refresh_interval_ms, 1000);
        assert_eq!(back.power_mode, PowerMode::Quiet);
    }

    #[test]
    fn 旧版配置字段兼容() {
        // 旧版保存的 gpu_mode="Hybrid" 仍可反序列化为 MSHybrid
        let back: AppConfig = serde_json::from_str(r#"{"gpu_mode":"Hybrid"}"#).unwrap();
        assert_eq!(back.gpu_mode, GpuMode::MsHybrid);
        // 旧版 battery 缺少 enabled 字段时默认停用
        let back: AppConfig = serde_json::from_str(r#"{"battery":{"start_pct":60,"stop_pct":80}}"#).unwrap();
        assert!(!back.battery.enabled);
        assert_eq!(back.battery.start_pct, 60);
    }

    #[test]
    fn 完全空对象也合法() {
        let back: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(back, AppConfig::default());
    }
}
