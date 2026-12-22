# 架构设计

本文说明 `cc30-rs` 的分层结构、运行时数据流以及各平台后端的实现边界。

## 1. 工作区划分

工作区由三个 crate 组成，依赖方向为 `cc30-app → cc30-hal → cc30-core`：

| Crate | 职责 | 平台相关 |
|---|---|---|
| `cc30-core` | 领域模型、配置持久化、服务事件、`HwBackend` trait、Tokio 监控服务 | 否 |
| `cc30-hal` | 各平台后端实现：DCHU 协议编解码、Windows 驱动/DLL 接入、Linux sysfs、Mock | 是 |
| `cc30-app` | GPUI 界面、自绘图标与组件、Tokio/GPUI 桥接、CLI 入口 | 界面层跨平台 |

```mermaid
flowchart LR
    UI["cc30-app<br/>GPUI 界面 / CLI"] -->|Command (mpsc)| SVC["cc30-core<br/>监控服务"]
    SVC -->|MonitorSnapshot (watch)| UI
    SVC -->|ServiceEvent (broadcast)| UI
    SVC --> HAL["HwBackend trait"]
    HAL --> WIN["windows.rs<br/>dchu.rs / drivers.rs / vendor.rs"]
    HAL --> LIN["linux.rs<br/>sysfs + NVML"]
    HAL --> MAC["macos.rs<br/>回退 Mock"]
    HAL --> MOCK["mock.rs"]
```

设计约束：

- `cc30-core` 不引入任何平台 FFI 或路径常量，可在任意平台编译测试。
- 平台选择在 `cc30-hal::create_backend` 中通过 `cfg(target_os = ...)` 编译期分支并结合运行时探测；
  初始化失败时返回真实错误原因（`Auto` 模式不回退模拟数据），模拟后端仅在显式 `--mock` 下使用。
- 界面不直接访问硬件，只发送 `Command` 并渲染 `MonitorSnapshot`。

## 2. 运行时与数据流

### 2.1 Tokio/GPUI 双运行时桥接

GPUI 在主线程渲染，Tokio 在独立线程运行监控服务（[`RuntimeBridge`](../crates/cc30-app/src/bridge.rs)）：

- `RuntimeBridge::new()` 创建 2 个 worker 的多线程 Tokio 运行时；
- 两侧通过 Tokio 同步原语通信，不依赖 Tokio 反应器，可在 GPUI 异步执行器中等待：
  - `watch::Receiver<Option<MonitorSnapshot>>`：服务推送最新快照；
  - `mpsc::Sender<Command>`：界面发送控制命令；
  - `broadcast::Receiver<ServiceEvent>`：命令结果、后端就绪、停止等事件。

### 2.2 服务循环

[`cc30-core/src/service.rs`](../crates/cc30-core/src/service.rs) 的 `spawn_service` 在单个 Tokio 任务中 `select!`：

1. **定时采集**：按 `refresh_interval_ms` 调用 `backend.snapshot()`，更新 `watch` 快照；
2. **命令执行**：收到 `Command` 后调用 `execute_command`，向 `broadcast` 发送
   `CommandOk` 或 `CommandFailed`，随后立即重新采集一次快照（例如切换风扇模式后刷新状态）。

服务退出时调用 `backend.shutdown()` 并发送 `Stopped` 事件。

### 2.3 事件

[`ServiceEvent`](../crates/cc30-core/src/events.rs) 定义：

- `BackendReady { backend }`：后端名称与能力就绪；
- `CommandOk { description }` / `CommandFailed { description, error }`：命令结果；
- `Stopped`：服务停止。

界面在右下角通知区展示最近 5 条事件。

## 3. 核心领域模型

[`cc30-core/src/model.rs`](../crates/cc30-core/src/model.rs) 中的主要类型：

- `PowerMode`：`Quiet / PowerSaving / Performance / Entertainment`，协议编号 `0..3`；
- `FanMode`：`Auto / Max / Silent / Custom`，协议编号 `0 / 1 / 2 / 6`；
- `FanCurve`：可编辑拐点 `T2/D2/T3/D3` 与校验规则；
- `GpuMode`：`Integrated / Discrete / MsHybrid / Dynamic`，协议编号 `1..4`；
- `BacklightState` / `RgbColor` / `BacklightEffect`：三区颜色、4 档亮度、7 种灯效；
- `ChargeLimit`：Flexicharger 开关与起止百分比；
- `FlexikeyConfig` / `FlexiMapping` / `FlexiAction`：Flexikey 键盘重映射；
- `Capabilities`：后端能力位集合，决定界面控件是否可用；
- `MonitorSnapshot`：一次采集的完整状态，供仪表盘与各页面渲染。

`Capabilities` 的能力位：

| 字段 | 含义 | 主要来源 |
|---|---|---|
| `fan_control` | 风扇模式控制 | WMI 12/13 与 AppSettings 第 7 页 |
| `fan_curve` | 自定义温度曲线 | WMI 13 自定义禁用位 + 能力位 |
| `power_mode` | 电源模式切换 | 原版固定支持 WMI 121/25 |
| `gpu_switch` | GPU 输出切换 | 第 7 页标志或命令 4/21 位图 |
| `battery_limit` | 电池充电阈值 | 电池存在 |
| `keyboard_backlight` | 键盘背光 | WMI 13 `kb_type` 或版本 0x0100 |
| `rgb_keyboard` | 三区 RGB（否则为白色背光） | WMI 13 `kb_type != 0` |
| `flexikey` | Flexikey 驱动可用 | 能定位到 `kb.dll` |

## 4. 配置持久化

[`cc30-core/src/config.rs`](../crates/cc30-core/src/config.rs)：

- 路径：`dirs::config_dir()/cc30/config.json`；
- 反序列化：`#[serde(default)]`，旧配置缺字段自动补默认值，未知字段忽略；
- 写入：序列化到 `config.json.tmp` 后重命名替换，避免半写文件；
- 保存时机：电池、键盘、Flexikey 等页面修改后调用 `save_config_quiet`，设置页也提供手动保存按钮。

## 5. 硬件后端

`HwBackend` trait（[`cc30-core/src/backend.rs`](../crates/cc30-core/src/backend.rs)）定义：

- 只读：`name()`、`capabilities()`、`snapshot()`；
- 控制：`set_power_mode`、`set_fan_mode`、`set_fan_curve`、`set_charge_limit`、
  `set_blue_light`、`set_keyboard_backlight`、`set_gpu_mode`、`apply_flexikey`；
- 生命周期：`shutdown()`。

所有控制方法的默认实现返回“不支持”错误，具体后端按能力覆盖，界面根据 `Capabilities` 置灰不可用项。

### 5.1 Windows 后端

[`cc30-hal/src/windows.rs`](../crates/cc30-hal/src/windows.rs)：

- 通过 `CreateFileW` 打开 `\\?\ACPI#CLV0001#1#{86994c74-ad43-4812-b7e7-0c420b5c5fd7}`，
  用 `Mutex<Device>` 串行化 `DeviceIoControl` 调用；
- 协议编码/解析集中在 [`dchu.rs`](../crates/cc30-hal/src/dchu.rs)，与平台代码解耦，
  可在任意平台运行单元测试；
- 初始化时读取 AppSettings 第 7 页、WMI 13、WMI 12 与命令 4/21，推断能力集合；
- `snapshot()` 组合：系统 CPU 占用/频率（`GetSystemTimes`、`CallNtPowerInformation`）、
  WMI 12 温度/风扇、AppSettings 模式状态、WMI 7/17 电池、命令 4/21 GPU 切换状态；
- CPU/GPU 温度与风扇转速来自 EC；当前 Windows 侧未接入 NVIDIA 占用/频率/功耗遥测；
- Flexikey 通过 [`vendor.rs`](../crates/cc30-hal/src/vendor.rs) 懒加载 `kb.dll` 并转发映射；
- 驱动预装由 [`drivers.rs`](../crates/cc30-hal/src/drivers.rs) 在 `create_auto_backend`
  之前完成，详见 [DRIVERS.md](DRIVERS.md)。

### 5.2 Linux 后端

[`cc30-hal/src/linux.rs`](../crates/cc30-hal/src/linux.rs) 通过标准文件系统接口探测：

- hwmon：CPU 温度、`fanN_input` 转速、`pwmN` 占空比（可写才开放控制）；
- `/proc/stat`：CPU 占用率差分；`/sys/devices/system/cpu`：平均频率；
- `/sys/class/power_supply/BAT0|BAT1`：电量、状态、容量、循环次数与截止阈值；
- NVML（`nvml` feature，默认开启）：NVIDIA GPU 温度/占用/频率/功耗；
- 不支持 CC30 专属的电源模式、风扇曲线、RGB、GPU 切换与 Flexikey，对应能力置 `false`。

### 5.3 macOS 与 Mock 后端

- `macos.rs` 当前探测直接返回错误（由调用方明确报错），仅保证编译兼容；
- `mock.rs` 模拟温度、占用、风扇曲线、电池、模式切换与 Flexikey 配置保存，
  用于无硬件环境下的界面开发与演示。

## 6. 界面层

[`cc30-app/src/ui`](../crates/cc30-app/src/ui)：

- `RootView` 持有配置、服务句柄、最新快照、当前页面、后端名称与通知队列；
- 两个后台泵任务分别监听 `snapshot_rx` 与 `event_rx`，通过 `cx.update` 回到 UI 线程并 `cx.notify()`；
- `Page` 枚举包含 8 个页面：仪表盘、电源、风扇、GPU 切换、电池、键盘、Flexikey、设置；
- `theme.rs` 移植 FlClash / `prism_ui` 的浅色配色与动效参数：种子色 `#F44847` 的
  Material 3 vivid 色板（`surfaceContainer` / `surfaceBright` / `surfaceContainerHigh` 等
  表面层级）、28px 大卡片圆角、三层柔和投影（`shadow_e1/e2/mark`）以及 220ms 页面淡入、
  300ms 导航指示强调缓动、320ms 仪表条填充、260ms 通知滑入与循环呼吸加载动画；
- `icons.rs` 在 24×24 网格上用 `PathBuilder` 自绘全部功能图标与品牌标识；
- `widgets.rs` 提供 FlClash 风格圆角卡片、胶囊按钮、分段选择器、状态徽标与动画仪表条；
- `pages.rs` 负责页面状态到界面的映射与交互回调；
- `mod.rs` 管理侧边栏胶囊选中态、页面切换过渡与右下角浮动通知栈。

## 7. 扩展功能指引

新增一个硬件功能时，按以下顺序修改：

1. `cc30-core/src/model.rs`：增加配置/状态模型与 `Capabilities` 能力位；
2. `cc30-core/src/service.rs`：增加 `Command` 变体、描述与分发；
3. `cc30-core/src/backend.rs`：为 `HwBackend` 增加带默认“不支持”实现的方法；
4. `cc30-hal/src/windows.rs` + `dchu.rs`：实现真实协议编码、下发与状态读取；
5. `cc30-hal/src/mock.rs`（以及其他平台后端如需要）：实现模拟行为并保持能力位一致；
6. `cc30-app/src/ui/pages.rs` 与 `ui/mod.rs`：增加界面控件、根据能力位置灰；
7. 在 `dchu.rs` 中为协议编解码补充单元测试，并更新 `README.md` 与 `docs/PROTOCOL.md`。
