# CC30 控制中心（Rust + Tokio + GPUI 复刻）

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

七彩虹 MEOW R15/R16 游戏本自带的 **Control Center 3.0（CLEVO 方案）** 的跨平台 Rust 复刻重构。
使用 GPUI 构建原生界面、Tokio 承担监控与命令调度，默认白色浅色主题，图标全部为代码自绘矢量图形。

## 功能

- **仪表盘**：CPU/GPU 温度、占用、频率、功耗，双风扇转速，电池状态实时监控
- **电源模式**：安静 / 办公 / 游戏 / 性能增强四档切换
- **风扇控制**：CPU / GPU 风扇自动、全速、自定义占空比调节
- **超频**：CPU 频偏、GPU 核心/显存偏移配置（需后端支持）
- **GPU 切换**：混合输出 / 独显直连
- **电池养护**：Flexicharger 充电起止阈值设置
- **键盘背光**：亮度、8 色预设、常亮/呼吸/闪烁/波浪灯效
- **Flexikey 宏键**：自定义宏键预设管理与持久化
- **设置**：刷新间隔、护眼蓝光过滤档位、配置持久化、硬件能力探测展示

## 架构

```
cc30-rs/
├── crates/cc30-core   # 平台无关层：领域模型、配置持久化、事件、Tokio 监控服务
├── crates/cc30-hal    # 硬件抽象层：HwBackend trait + 平台后端
│   ├── mock           #   模拟后端（开发/演示/无特权环境）
│   ├── linux          #   sysfs(hwmon/power_supply/cpufreq) + /proc/stat + NVML
│   ├── windows        #   WMI 监控 + powercfg 电源方案（厂商 EC 接口预留钩子）
│   └── macos          #   低成本兼容：探测失败自动回退 Mock
├── crates/cc30-app    # GPUI 应用：界面、自绘图标、Tokio 桥接、CLI
└── vendor/xattr       # 第三方依赖本地修补（libc >= 0.2.190 移除 ENOATTR 常量问题）
```

设计要点：

- **软硬件解耦**：`cc30-core` 的 `HwBackend` trait 定义全部控制接口，各平台后端按能力如实上报，不支持的项在 UI 上禁用并提示原因
- **双运行时桥接**：Tokio 独立线程运行监控服务，经 `watch`/`mpsc`/`broadcast` 通道与 GPUI 主线程通信
- **跨平台**：不硬编码系统路径，配置经 `dirs` 解析到系统配置目录；不依赖特定 Shell 或发行版
- **行尾统一 LF**

## 构建与运行

需要 Rust 1.85+ 与 Linux 构建 GPUI 所需的系统库（`libxkbcommon`、`libwayland`、`fontconfig` 等）。

```bash
# 图形界面
cargo run -p cc30-app

# 无界面守护模式（打印监控快照，适合无显示环境调试）
cargo run -p cc30-app -- --headless

# 强制使用模拟硬件后端
cargo run -p cc30-app -- --mock

# 覆盖监控轮询间隔（毫秒，范围 200-10000）
cargo run -p cc30-app -- --interval=500
```

## 配置

配置保存在系统配置目录下的 `cc30/config.json`（Linux 为 `~/.config/cc30/config.json`，Windows 为 `%APPDATA%\cc30\config.json`），采用原子写入。

## 测试

```bash
cargo test -p cc30-core -p cc30-hal
```

## 说明

- 本项目的 `cc30-hal` 后端按各平台公开接口实现监控与控制，厂商私有 EC 能力（如：背光、风扇占空比、超频）在对应后端中作为可扩展钩子预留，未登记时明确报告"不支持"而非伪造成功
- `vendor/xattr` 为上游 `xattr 0.2.3` 的本地副本，仅修正 Linux 下 `ENOATTR` 常量兼容性，许可证与版权归原作者所有

## 许可证

本项目采用 **MIT + NO CLAUDE License（MITNC-1.0）**，许可全文见 [LICENSE](LICENSE)，
许可来源与说明见 <https://github.com/the-shop/mitnc>。

SPDX 标识符：`LicenseRef-MITNC-1.0`。除明确排除的 Excluded Party（Anthropic, PBC 及其关联方/代理等）外，
其他任何人或组织均可在 MIT 风格条款下自由使用、修改、分发与再许可本作品；向 Excluded Party 的再许可无效。

`vendor/xattr` 为上游 `xattr 0.2.3` 的本地副本，保留其原始 MIT / Apache-2.0 许可，版权归原作者所有。
