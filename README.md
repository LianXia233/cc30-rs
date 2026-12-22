# CC30 控制中心

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)
![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange.svg)
![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue.svg)

面向七彩虹 **MEOW R15/R16**（Insyde/CLEVO 方案）的 **Control Center 3.0** 原生 Rust 重构。
项目使用 [GPUI](https://gpui.rs) 构建桌面界面，Tokio 负责监控采集与命令调度；
在 Windows 上直接对接官方 **AcpiBridge/DCHU** 私有协议控制本机硬件，不依赖 `InsydeDCHU.dll`、
`DCHUService.exe` 或官方 UWP 常驻组件。

> 官方驱动与 Flexikey 组件已内置在仓库 `drivers/` 中，Windows 首次运行时会按需自动预装。
> 本项目不提供 CPU/GPU 超频功能，也不包含官方 FnKey/OSD 热键守护进程。

---

## 项目特点

- **本机专用协议**：逐字节复刻 `InsydeDCHU.dll` → `DeviceIoControl` → `AcpiBridge.sys` 通信格式，
  不通过 WMI/CIM 间接调用，也不伪造成功结果。
- **开箱即用**：内置官方 `AcpiBridge` 驱动、Flexikey 键鼠过滤驱动及 `kb.dll`，
  首次启动自动检查并预装缺失驱动（UAC 提权），无需先安装官方 CC30。
- **FlClash 风格界面**：移植 [concord-net/FlClash](https://github.com/concord-net/FlClash)
  与 `prism_ui` 的浅色配色和动效语言——默认种子色 `#F44847` 的 Material 3 vivid 色板、
  大圆角卡片与多层柔和投影、胶囊按钮/分段控件、侧边栏胶囊选中态、220ms 页面淡入、
  导航指示过渡、仪表条填充与浮动通知滑入动画；全部图标为代码矢量绘制。
- **平台分层**：`cc30-core` 与平台无关；Windows 提供完整控制，Linux 提供基础监控与可选风扇/充电阈值，
  macOS 保持编译兼容（无原生后端时 `Auto` 明确报错，不展示假数据）。
- **可测试性**：协议编解码、配置、服务循环与模拟后端均有单元测试；
  无 Windows 设备时可用 `--mock` 完整预览界面与交互。
- **无网络、无遥测**：应用不发起任何网络请求，配置仅保存在本地 JSON 文件。

## 功能状态

| 功能 | Windows（本机） | Linux | macOS | 说明 |
|---|:---:|:---:|:---:|---|
| 仪表盘监控 | 支持 | 支持（sysfs/NVML） | Mock | CPU 温度/占用/频率、风扇转速、电池状态；Windows 的 GPU 温度来自 EC（WMI 12） |
| 电源模式（安静/省电/性能/娱乐） | 支持 | - | - | `WMI 121/25` + AppSettings 1/1；性能模式附带 DTT/涡轮风扇标志位 |
| 风扇模式（自动/最大/静音/自定义） | 支持 | 部分（PWM 可写时） | - | `WMI 121/1` + AppSettings 4/5；自定义模式使用 `WMI 14` 曲线 |
| 自定义风扇曲线（T2/D2/T3/D3） | 支持 | - | - | 256 字节曲线包 + 三段斜率，持久化到 AppSettings 第 4 页 |
| 电池养护（Flexicharger） | 支持 | 支持截止阈值 | 部分 | 命令 `4/31` 写入；状态读取 `WMI 17` 与 `WMI 7` |
| GPU 输出切换 | 支持 | - | - | 命令 `4/21` 查询能力、`4/22` 切换；**重启后生效** |
| RGB 键盘背光 | 支持 | - | - | 命令 `103`：三区颜色、4 档亮度、7 种灯效；白背光机型使用命令 `39` |
| 护眼蓝光过滤 | 支持 | - | - | Windows GDI `SetDeviceGammaRamp` |
| Flexikey 键盘重映射 | 支持 | - | - | 动态加载 `kb.dll`；支持按键重映射、按键序列、文本注入、禁用按键 |
| 配置持久化 | 支持 | 支持 | 支持 | JSON 保存在系统配置目录，原子写入 |
| CPU / GPU 超频 | 不提供 | - | - | 按项目范围明确不实现 |
| FnKey / OSD 热键守护进程 | 不包含 | - | - | 见 [常见问题](docs/FAQ.md) |

### 界面页面

| 页面 | 内容 |
|---|---|
| 仪表盘 | CPU/GPU/风扇/电池卡片、GPU 占用与输出模式速览、电源模式快捷切换 |
| 电源模式 | 四档模式的切换与说明 |
| 风扇控制 | 全局风扇模式切换，CPU/GPU 自定义曲线调节（步进 1℃，实时下发） |
| GPU 切换 | 仅核显 / 独显直连 / MSHybrid / 动态切换，按能力位图展示可选模式 |
| 电池养护 | 充电起止阈值、电池健康度、循环次数、容量信息 |
| 键盘背光 | 三区颜色选择、亮度、灯效、开关；白背光机型自动降级为单色背光 |
| Flexikey 宏 | 映射列表管理、触发键/动作切换、启用/停用过滤驱动、应用全部映射 |
| 设置 | 刷新间隔、蓝光过滤、保存配置、硬件能力一览 |

## 快速开始

### 环境要求

- **Rust 1.85+**（stable 工具链，edition 2021）
- **Windows 10/11 x64**：可运行真实硬件后端，需允许一次 UAC 提权以安装内置官方驱动
- **Linux**：可编译运行 GPUI 界面与通用监控后端，需要以下系统库（Debian/Ubuntu 示例）：

```bash
sudo apt-get install -y \
  pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev wayland-protocols \
  libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xkb-dev \
  libxcb-image0-dev libxcb-render-util0-dev libxcb-shm0-dev libxcb-cursor-dev \
  libfontconfig1-dev libfreetype-dev libssl-dev
```

- **macOS**：仅保证工作区编译通过；无原生传感器后端时自动使用 Mock。

### 构建与运行

```bash
# 开发运行（自动选择当前平台后端）
cargo run -p cc30-app

# 强制使用模拟后端（无需驱动/硬件，可预览完整界面）
cargo run -p cc30-app -- --mock

# 发布构建（产物：target/release/cc30 或 cc30.exe）
cargo build --release -p cc30-app
```

Windows 平台同样可以直接使用 `cargo build --release -p cc30-app` 构建；
发布版使用 Windows GUI 子系统，双击启动不会弹出控制台窗口（debug 构建保留控制台便于调试）。

### 命令行参数

| 参数 | 说明 |
|---|---|
| `--mock` | 强制使用模拟硬件后端，不访问真实驱动与设备 |
| `--headless` | 无界面守护模式，按间隔向 stdout 打印监控快照，适合远程调试/冒烟测试 |
| `--install-drivers` | 仅 Windows：检查并预装内置官方驱动（`AcpiBridge`、`HKKbdFltr`、`HKMouFltr`），随后退出 |
| `--interval=<ms>` | 覆盖监控轮询间隔，范围 `200`–`10000` 毫秒 |

### Windows 首次运行

1. 直接启动 `cc30.exe`。程序在初始化后端前会检查驱动状态。
2. 若缺少 `AcpiBridge` 或键鼠过滤驱动，会从内置文件释放驱动并通过 UAC 提权安装；
   也可先以管理员身份执行 `cc30.exe --install-drivers`。
3. 驱动安装完成后即可进入真实硬件后端；若初始化失败（取消 UAC、缺驱动、非目标机型等），
   程序会弹出错误对话框说明真实原因并退出，**不会展示模拟数据**。
   模拟数据仅在显式 `--mock` 参数下提供（界面会标注"模拟数据"）。
4. 首次安装键鼠过滤驱动后建议**重启或重新登录**，使 Flexikey 过滤功能生效。

驱动清单、注册表检查项、手动卸载方式与 SHA-256 校验值见 [docs/DRIVERS.md](docs/DRIVERS.md)。

## 文档导航

| 文档 | 内容 |
|---|---|
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 工作区结构、Tokio/GPUI 数据流、后端抽象、UI 与配置设计 |
| [docs/PROTOCOL.md](docs/PROTOCOL.md) | 逆向还原的 AcpiBridge/DCHU 协议、IOCTL、WMI 与 AppSettings 布局 |
| [docs/DRIVERS.md](docs/DRIVERS.md) | 内置官方驱动来源、安装/检查/卸载流程、Flexikey DLL 搜索顺序 |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | 开发环境、测试与交叉检查、编码约定、扩展功能步骤 |
| [docs/FAQ.md](docs/FAQ.md) | 常见问题与故障排查 |

## 配置

配置文件路径由 `dirs` 跨平台解析：

- Windows：`%APPDATA%\cc30\config.json`
- Linux：`~/.config/cc30/config.json`（或 `$XDG_CONFIG_HOME/cc30/config.json`）
- macOS：`~/Library/Application Support/cc30/config.json`

配置使用 JSON 存储，字段缺失时自动补齐默认值，写入采用临时文件替换。完整默认结构示例：

```json
{
  "language": "zh-CN",
  "theme": "light",
  "refresh_interval_ms": 1000,
  "blue_light_filter": 0,
  "power_mode": "Quiet",
  "fans": {
    "mode": "Auto",
    "cpu_curve": { "t2": 50, "d2": 40, "t3": 70, "d3": 80 },
    "gpu_curve": { "t2": 50, "d2": 40, "t3": 70, "d3": 80 }
  },
  "battery": { "enabled": false, "start_pct": 70, "stop_pct": 80 },
  "keyboard": {
    "power": true,
    "brightness_level": 3,
    "zones": [
      { "r": 255, "g": 0, "b": 0 },
      { "r": 255, "g": 0, "b": 0 },
      { "r": 255, "g": 0, "b": 0 }
    ],
    "effect": "Static"
  },
  "gpu_mode": "MsHybrid",
  "flexikey": {
    "enabled": false,
    "mappings": []
  }
}
```

说明：

- `fans` 中的曲线为 `T2/D2/T3/D3` 四个拐点，校验范围为 `T2 35–85℃`、`T3 高于 T2 至少 5℃`、
  `D2 20–99%`、`D3 高于 D2`。
- 电池、键盘、Flexikey 等页面在修改后会自动保存配置，也可在“设置”页点击“保存当前配置”。

## 项目结构

```text
cc30-rs/
├── crates/
│   ├── cc30-core/        平台无关：领域模型、配置、事件、Tokio 监控服务
│   ├── cc30-hal/         硬件抽象层
│   │   ├── dchu.rs       DCHU 协议编解码与响应解析
│   │   ├── drivers.rs    Windows 官方驱动预装
│   │   ├── vendor.rs     Windows 厂商私有 DLL（Flexikey kb.dll）
│   │   ├── windows.rs    Windows AcpiBridge 真实后端
│   │   ├── linux.rs      Linux sysfs/NVML 后端
│   │   ├── macos.rs      macOS 降级后端
│   │   └── mock.rs       模拟后端
│   └── cc30-app/         GPUI 界面、自绘图标、Tokio 桥接、CLI
├── drivers/              内置官方驱动与 Flexikey 组件（保持原始字节）
├── docs/                 项目文档
└── vendor/xattr/         第三方依赖本地修补
```

## 平台与范围说明

- **Windows**：本机完整功能。核心控制直接调用 `AcpiBridge` 设备 IOCTL，Flexikey 通过 `kb.dll`
  与过滤驱动实现；不依赖官方 UWP 应用运行。
- **Linux**：仅提供通用监控（hwmon、`/proc/stat`、cpufreq、NVML）、PWM 可写时的风扇模式，
  以及通过 `charge_control_end_threshold` 设置充电截止阈值；不冒充支持 CC30 专属的电源模式、
  风扇曲线、RGB 与 GPU 切换。无权限时对应能力自动置灰。
- **macOS**：保持三平台编译兼容，原生传感器后端未实现；`Auto` 模式会明确报错，
  仅 `--mock` 提供开发预览。
- **不提供的功能**：CPU/GPU 超频按需求不做；FnKey/OSD 热键守护进程未复刻。
  详见 [docs/FAQ.md](docs/FAQ.md)。

## 开发与测试

```bash
# 工作区编译检查
cargo check --workspace --all-targets

# 全部单元测试
cargo test --workspace

# Windows 后端交叉类型检查（需要安装 x86_64-pc-windows-gnu 标准库）
cargo check -p cc30-hal --target x86_64-pc-windows-gnu

# 无界面 Mock 冒烟
cargo run -p cc30-app -- --headless --mock --interval=500
```

详细的开发约定、协议测试覆盖与新增功能流程见 [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)。

## 安全与免责声明

- 本程序不联网、不上传遥测、不保存任何账户凭据；配置文件仅位于本机配置目录。
- 仓库不包含任何密钥、令牌或真实用户隐私信息；提交前会执行凭据扫描与人工复核。
- `drivers/` 中的驱动与 DLL 来自官方 `05_CC30.zip`，版权归 Insyde / CLEVO 等原厂商所有，
  本项目仅按原始字节内置以便在目标机型上自动预装，未修改其签名相关内容。
- 直接访问底层 ACPI/DCHU 私有接口存在硬件厂商未承诺的风险；本项目与七彩虹/Insyde/CLEVO 无关联，
  使用造成的任何后果由使用者自行承担。

## 许可证

本项目采用 **MIT + NO CLAUDE License（MITNC-1.0）**，许可全文见 [LICENSE](LICENSE)，
许可来源与说明见 <https://github.com/the-shop/mitnc>。

SPDX 标识符：`LicenseRef-MITNC-1.0`。除明确排除的 Excluded Party（Anthropic, PBC 及其关联方/代理等）外，
其他任何人或组织均可在 MIT 风格条款下自由使用、修改、分发与再许可本作品；向 Excluded Party 的再许可无效。

`vendor/xattr` 为上游 `xattr 0.2.3` 的本地副本，保留其原始 MIT / Apache-2.0 许可，版权归原作者所有。
`drivers/` 下的厂商二进制文件不适用本项目许可证，其权利归原厂商所有。
