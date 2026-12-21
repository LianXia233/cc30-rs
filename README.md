# CC30 控制中心（Rust + Tokio + GPUI 复刻）

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

七彩虹 MEOW R15/R16 游戏本自带的 **Control Center 3.0（Insyde/CLEVO 方案）** 的 Rust 复刻重构。
使用 GPUI 构建原生界面、Tokio 承担监控与命令调度，默认白色浅色主题，图标全部为代码自绘矢量图形。

Windows 后端直接复用官方 CC30 安装包中的 **AcpiBridge 驱动接口**（核心控制不依赖厂商 DLL），
按原版 `InsydeDCHU.dll` / `DCHUService.exe` / 各功能 UWP 子应用的真实协议控制本机硬件；
Flexikey 则动态加载官方 Flexikey 组件的 `kb.dll` 私有接口。
所需官方驱动与 `kb.dll` 已内置在仓库 `drivers/` 中，Windows 首次启动时自动按需预装，
无需另外安装官方 CC30。

## 功能与协议对应关系

| 功能 | 原版实现来源 | 本重构协议调用 |
|---|---|---|
| 电源模式（省电/安静/性能/娱乐） | FnKey.exe `ChangePowerMode` | AppSettings 1/1 持久化 + `WMI 121/25`（性能模式附带 DTT `0x80`、涡轮风扇 `0x40` 位） |
| 风扇遥测（CPU/GPU 转速、占空比、温度） | FanSpeedSetting.exe `Read_WMI12` | `GetWMIPackage(12)` 大端转速字段解析 |
| 风扇模式（自动/最大/静音/自定义） | FanSpeedSetting.exe `SetFanMode` | `WMI 121/1` + AppSettings 4/5 |
| 自定义风扇曲线 T2/D2/T3/D3 | FanSpeedSetting.exe `Write_WMI14`/`Load_Rxx` | `SetWMIPackage(14)` 256 字节曲线包（含三段斜率 R12/R23/R34）+ AppSettings 第 4 页 |
| 电池健康数据包 | BatteryPackUtility.exe | `GetWMIPackage(7)`（设计/满充容量、循环次数、状态）+ `GetSystemPowerStatus` |
| Flexicharger 充电养护 | 主程序 `SetFlexiCharger` | `命令 4/31` 载荷 `[31, 启用, 起始%, 截止%]`；状态读 `WMI 17` 的 `0xD0/0xD1` |
| GPU 输出切换（仅核显/独显直连/MSHybrid/动态） | 主程序 GPU Switch 区 | `命令 4/21` 查询当前值与能力位图，`命令 4/22` 写入模式（重启生效） |
| RGB 键盘（三区颜色/4 档亮度/7 种灯效） | LedKeyboardSetting.exe `RGBKB` | `命令 103`：分区寄存器 240/241/242、亮度 `0xF4000000+47/95/143/191`、灯效编码逐位一致；状态持久化 AppSettings 第 2 页；白背光机型使用 `命令 39` |
| 护眼蓝光过滤 | 主程序 Blue Light 设置 | Windows GDI `SetDeviceGammaRamp` 伽马校正 |
| Flexikey 键盘重映射 | LaunchFlexikey/CC_flexikey `Set2Driver` | 动态加载官方包内 `LaunchFlexikey\kb.dll`，按原版调用 `ClearFilterMacro`/`ClearFilterMacro_Mouse`、`EnableFilter`/`DisableFilter`、`CreateMacroKeyEx`/`CreateMacroKey`/`CreateStringKey`，并同时注册 `0xE077`/`0xE078` 组合触发键 |
| 机型能力探测 | GPUOverclocking.exe `Init_WMI` + 主程序 `Init_WMI` | AppSettings 第 7 页特性清单（版本 0x0100 时解析涡轮风扇/四模式位/GPU 切换/慢速风扇/简单 GPU OC 等标志）并探测 WMI 13 |

## 逆向还原的 DCHU 通信协议

原版技术栈：`CC30 UWP 应用` → `InsydeDCHU.dll`（P/Invoke）→ `DeviceIoControl` → `AcpiBridge.sys`
（KMDF 驱动，设备接口 GUID `86994c74-ad43-4812-b7e7-0c420b5c5fd7`，硬件 ID `ACPI\CLV0001`）。

本重构在 [`crates/cc30-hal/src/dchu.rs`](crates/cc30-hal/src/dchu.rs) 中逐字节复刻：

- **设备路径**：`\\?\ACPI#CLV0001#1#{86994c74-ad43-4812-b7e7-0c420b5c5fd7}`
- **IOCTL `0x322400`**：ACPI `_DSM` 方法调用
  - 输入 `0x420` 字节：GUID `93F224E4-FBDC-4BBF-ADD6-DB71BDC0AFAD` + `0x10` u32 0 +
    `"_DSM"` + `0x18` 命令号 + `0x1C` `0x0104` + `0x1E` `0x01000002` + `0x22` 256 字节载荷
  - 输出 `0x40C` 字节：偏移 8 为条目数，随后为 `{u16 tag, u16 len, payload}` TLV 列表
    （tag 0 = 整数结果，tag 2 = 字节数组结果，步进 `4 + max(len, 4)`）
- **IOCTL `0x32240C`**：AppSettings 持久化区（16 页 × 256 字节）
  - 读：12 字节请求 `{0, offset=0, len=0x1000}`，返回 4096 字节全量设置
  - 写：`0x1008` 字节请求 `{1, u16 全局偏移, u16 长度, 数据}`
- **IOCTL `0x322404`/`0x322408`**：硬件事件等待/通知值读取（协议保留定义）

内置单元测试覆盖请求帧布局、TLV 解析、AppSettings 页偏移、WMI 7/12/13/17 数据解析、
风扇曲线斜率、RGB 编码/亮度/灯效、电源模式标志位、GPU 切换与 Flexicharger 载荷。

## 架构

```
cc30-rs/
├── crates/cc30-core   # 平台无关层：领域模型、配置持久化、事件、Tokio 监控服务
├── crates/cc30-hal    # 硬件抽象层
│   ├── dchu.rs        #   DCHU 协议编解码（原版 InsydeDCHU.dll / AcpiBridge.sys 格式）
│   ├── drivers.rs     #   Windows 官方驱动预装（AcpiBridge / HKKbdFltr / HKMouFltr）
│   ├── vendor.rs      #   Windows 厂商私有 DLL 动态加载（Flexikey kb.dll）
│   ├── windows.rs     #   Windows 真实后端：直接 DeviceIoControl 对接 AcpiBridge
│   ├── mock.rs        #   模拟后端（开发/演示/无驱动环境）
│   ├── linux.rs       #   Linux sysfs + NVML 监控与通用风扇/电池阈值
│   └── macos.rs       #   低成本兼容：探测失败自动回退 Mock
├── crates/cc30-app    # GPUI 应用：界面、自绘图标、Tokio 桥接、CLI
├── drivers/           # 官方 05_CC30.zip 内置驱动与 Flexikey 组件（保持原始字节，供签名校验）
│   ├── AcpiBridge/    #   AcpiBridge.inf / AcpiBridge.sys / acpibridge.cat（ACPI\CLV0001）
│   ├── HKFltr/        #   HKKbdFltr / HKMouFltr 过滤驱动 + HKFltrInstaller.exe + HKFltrLib.dll
│   └── Flexikey/      #   kb.dll
└── vendor/xattr       # 第三方依赖本地修补（libc >= 0.2.190 移除 ENOATTR 常量问题）
```

## 平台支持与已知限制

- **Windows（本机完整控制）**：无需预先安装官方 CC30。仓库内置官方 `05_CC30.zip` 的
  `AcpiBridge` 驱动与 Flexikey 所需的 `HKKbdFltr`/`HKMouFltr` 过滤驱动及 `kb.dll`；
  首次启动会自动检查并预装缺失驱动（通过 UAC 提权，也可手动执行 `cc30 --install-drivers`）。
  驱动文件解压到 `<本地数据目录>\cc30\drivers`（`kb.dll`/`HKFltrLib.dll` 解压到 `...\cc30\vendor`）。
  若驱动安装失败（如取消 UAC）则自动回退 Mock 并打印原因。
- **Linux / macOS**：CC30 的硬件控制面是 Windows AcpiBridge 驱动私有接口，
  Linux 后端仅提供 sysfs / NVML 通用监控、风扇 pwm（可写时）与通用电池阈值，
  不冒充支持 CC30 专属曲线/RGB/GPU 切换；可使用 `--mock` 完整预览界面交互。
- **Flexikey（Windows 真实接入）**：动态加载 `kb.dll`
  （搜索顺序：`CC30_KB_DLL` → 程序目录 → `CC30_VENDOR_DIR` → 内置释放的
  `<本地数据目录>\cc30\vendor\kb.dll` → UWP 包 `CLEVOCO.Flexikey_` 下 `LaunchFlexikey\kb.dll`）。
  支持按键重映射、按键序列、文本注入与禁用按键；配置持久化在 `cc30/config.json` 的 `flexikey` 字段。
  所需键鼠过滤驱动与 `kb.dll` 已内置并自动预装。
- **CPU / GPU 超频：本项目不提供**（按需求不做）。界面不展示超频入口，后端不探测也不写入
  EC/DCHU/AppSettings 的超频项；原版通过 AMD DCHU 4/7 与 `NVGPU_DLL.dll` 实现的信息仅保留为逆向记录。
- **FnKey.exe（OSD 热键守护进程）**：作为官方独立的覆盖层组件，本重构不包含其 OSD 动画、
  媒体键与 HSA 事件线程（`IOCTL 0x322404/0x322408` 协议已在 `dchu.rs` 中保留定义）；
  电源模式、风扇、充电、键盘背光等控制功能均由主界面直接调用同一套 AcpiBridge 协议完成。

## 构建与运行

需要 Rust 1.85+ 与 Linux 构建 GPUI 所需的系统库（`libxkbcommon`、`libwayland`、`fontconfig` 等）。

```bash
# 图形界面
cargo run -p cc30-app

# 无界面守护模式（打印监控快照，适合无显示环境调试）
cargo run -p cc30-app -- --headless

# 强制使用模拟硬件后端
cargo run -p cc30-app -- --mock

# 手动预装内置官方驱动（Windows，会触发 UAC 提权）
cargo run -p cc30-app -- --install-drivers

# 覆盖监控轮询间隔（毫秒，范围 200-10000）
cargo run -p cc30-app -- --interval=500
```

## 内置官方驱动说明

`drivers/` 下的文件取自官方 `05_CC30.zip`，未做任何修改（保持原始字节，确保 `.cat`
驱动签名校验有效）：

- `AcpiBridge/`：`ACPI\CLV0001` 设备驱动（`AcpiBridge.inf` / `AcpiBridge.sys` / `acpibridge.cat`），
  通过 `pnputil /add-driver <inf> /install` 安装；
- `HKFltr/`：`HKKbdFltr` 与 `HKMouFltr` 键鼠类过滤驱动及官方 `HKFltrInstaller.exe`，
  通过 `HKFltrInstaller.exe -install <inf>` 安装并注册 UpperFilters；
- `Flexikey/kb.dll`：Flexikey 键盘过滤用户态接口，运行时释放并加载。

Windows 首次启动 `cc30`（或执行 `--install-drivers`）时按注册表状态检查是否缺失：
已安装则跳过，缺失则通过 UAC 提权安装。这些驱动/组件的版权归 Insyde / CLEVO 等原厂商所有。

## 配置

配置保存在系统配置目录下的 `cc30/config.json`（Linux 为 `~/.config/cc30/config.json`，Windows 为 `%APPDATA%\cc30\config.json`），采用原子写入。

## 测试

```bash
cargo test --workspace
# Windows 后端交叉类型检查（需要安装 x86_64-pc-windows-gnu 标准库）
cargo check -p cc30-hal --target x86_64-pc-windows-gnu
```

## 许可证

本项目采用 **MIT + NO CLAUDE License（MITNC-1.0）**，许可全文见 [LICENSE](LICENSE)，
许可来源与说明见 <https://github.com/the-shop/mitnc>。

SPDX 标识符：`LicenseRef-MITNC-1.0`。除明确排除的 Excluded Party（Anthropic, PBC 及其关联方/代理等）外，
其他任何人或组织均可在 MIT 风格条款下自由使用、修改、分发与再许可本作品；向 Excluded Party 的再许可无效。

`vendor/xattr` 为上游 `xattr 0.2.3` 的本地副本，保留其原始 MIT / Apache-2.0 许可，版权归原作者所有。
