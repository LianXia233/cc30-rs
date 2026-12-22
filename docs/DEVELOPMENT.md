# 开发指南

## 1. 工具链与依赖

- Rust 1.85+（stable，edition 2021）
- 工作区依赖锁定在 `Cargo.lock`，第三方依赖通过 crates.io 获取
- `vendor/xattr` 为本地修补副本：上游 `xattr 0.2.3` 引用 `libc::ENOATTR`，
  而 `libc >= 0.2.190` 已移除该常量，因此通过 `[patch.crates-io]` 指向本地副本

### Linux 构建依赖（Debian/Ubuntu）

GPUI 需要 Wayland/X11 与字体相关开发库：

```bash
sudo apt-get install -y \
  pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev wayland-protocols \
  libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xkb-dev \
  libxcb-image0-dev libxcb-render-util0-dev libxcb-shm0-dev libxcb-cursor-dev \
  libfontconfig1-dev libfreetype-dev libssl-dev
```

### Windows 构建依赖

- Visual Studio 生成工具（MSVC）或 GNU 工具链均可；
- 真实后端自身不依赖外部 crate，Win32 API 通过 `extern "system"` 直接声明；
- 驱动与 Flexikey 组件在编译期通过 `include_bytes!` 打入可执行文件，
  因此发布产物无需额外携带 `drivers/` 目录即可自动预装。

## 2. 常用命令

```bash
# 工作区编译检查（含测试目标）
cargo check --workspace --all-targets

# 运行全部测试
cargo test --workspace

# Windows 后端交叉类型检查（Linux 上需要 rustup target add x86_64-pc-windows-gnu）
cargo check -p cc30-hal --target x86_64-pc-windows-gnu

# 运行 GUI（自动选择平台后端；失败明确报错，模拟数据仅 --mock 提供）
cargo run -p cc30-app

# 强制 Mock 后端
cargo run -p cc30-app -- --mock

# 无界面冒烟
cargo run -p cc30-app -- --headless --mock --interval=500

# 发布构建
cargo build --release -p cc30-app

# Windows 交叉编译发布构建（产物：target/x86_64-pc-windows-gnu/release/cc30.exe）
cargo build --release -p cc30-app --target x86_64-pc-windows-gnu
```

Windows 发布构建通过 `windows_subsystem = "windows"` 使用 GUI 子系统（无控制台窗口）；
debug 构建保留控制台输出，便于查看后端与驱动预装日志。
`crates/cc30-app/build.rs` 会通过 `embed-resource` 嵌入 `resources/cc30.manifest`
（Common Controls v6、PerMonitorV2 DPI 感知与长路径支持），确保 `TaskDialogIndirect`
等系统对话框 API 可正常解析。

> 注：gpui 0.2.2 的 Windows 着色器构建脚本依赖 Windows 主机上的 `fxc.exe`，
> 在 Linux 上交叉编译发布版时需要预编译着色器或改用运行时着色器编译（内置 HLSL 源码）。

> 交叉编译的 `cargo check` 仅验证类型与 FFI 声明，无法验证驱动加载、设备 IOCTL 与
> `kb.dll` 调用等运行时行为；Windows 相关改动需在目标机型上实际测试。

## 3. 测试说明

| 位置 | 覆盖内容 |
|---|---|
| `cc30-core/src/model.rs` | 电源模式清单、充电阈值校验、风扇曲线校验、颜色格式化等 |
| `cc30-core/src/config.rs` | 默认配置序列化往返、缺字段补默认、旧版字段兼容、空对象 |
| `cc30-core/src/service.rs` | 服务轮询与命令执行（测试桩后端） |
| `cc30-hal/src/dchu.rs` | 请求帧、TLV 解析、AppSettings 读写、WMI 7/12/13/17、特性位、风扇曲线、RGB 命令等 |
| `cc30-hal/src/mock.rs` | 快照生成与命令副作用 |

Mock 后端行为对齐原版语义：四档电源模式、风扇模式与自定义曲线、充电阈值、GPU 模式、
三区 RGB 键盘与 Flexikey 配置保存，可用于无硬件环境下的界面开发与自动化冒烟。

## 4. 编码约定

- **跨平台**：核心代码兼容 Linux + Windows，macOS 保持编译通过；
  平台差异通过 `cfg(target_os = "...")` 分支处理，不在公共层混入平台专用 API。
- **路径**：禁止硬编码系统路径与盘符；使用 `dirs`、`std::path` 或系统环境变量定位。
- **不依赖 Shell**：核心与后端逻辑不调用 `sh`/`bash`/PowerShell；Windows 安装驱动使用
  `pnputil.exe` 与官方安装器，并通过 Win32 API 直接提权。
- **行尾**：`.sh`、`.py` 及配置脚本强制 LF；Windows 侧写文本文件时需要显式使用 LF。
  但 `drivers/` 中的官方文件必须保持原始字节，不要转换行尾。
- **注释与文案**：代码注释使用中文；界面文案与文档保持中文，术语首次出现时可附英文。
- **凭据安全**：仓库、配置、日志与提交信息不得包含真实令牌、密码、私钥、Cookie、
  Authorization 头、真实用户手机号/邮箱/公网 IP 等敏感信息；推送前必须执行
  Gitleaks 或等效人工扫描，失败则阻断推送。
- **提交身份**：使用维护者本人身份与匿名 GitHub noreply 邮箱；不要写入 AI 工具身份或签名。

## 5. 新增功能步骤

1. 在 `cc30-core/src/model.rs` 增加模型/配置字段与能力位；
2. 在 `cc30-core/src/service.rs` 增加 `Command` 变体、描述与分发；
3. 在 `cc30-core/src/backend.rs` 为 `HwBackend` 增加带默认“不支持”实现的方法；
4. 在 `cc30-hal/src/dchu.rs` 实现协议编解码并补单元测试；
5. 在 `cc30-hal/src/windows.rs` 实现真实后端调用与快照读取；
6. 在 `cc30-hal/src/mock.rs` 实现模拟行为并同步能力位；
7. 在 `cc30-app/src/ui` 增加界面与交互，按能力位置灰；
8. 更新 `README.md`、`docs/PROTOCOL.md`（涉及协议时）并运行全部检查。

## 6. 发布注意事项

- `cc30-app` 二进制内置了驱动文件（约 4 MB），发布时只需分发可执行文件即可；
- Windows 首次运行会触发 UAC 安装缺失驱动，请在发布说明中告知用户；
- 发布前执行：

```bash
cargo test --workspace
cargo check --workspace --all-targets
cargo check -p cc30-hal --target x86_64-pc-windows-gnu
```

- 推送前对工作区、暂存区以及 `origin/main..HEAD` 的完整提交差异执行脱敏扫描；
  发现真实凭据或个人隐私时必须先移除并重新扫描，不允许通过关闭规则或大范围白名单绕过。
