# 常见问题

## 启动与后端

### 为什么侧边栏显示 `mock`，数据明显是假的？

只有使用 `--mock` 参数（或 `Auto` 初始化失败后的开发环境）才会出现模拟数据；
正式构建中 `Auto` 模式初始化失败会**弹出错误对话框并退出**，不会拿假数据冒充真实硬件。
若你在没有传 `--mock` 时看到模拟数据，说明用的是旧版本程序，请更新。

### 启动报错“无法定位程序输入点 TaskDialogIndirect 于动态链接库 cc30.exe 上”？

这是旧版交叉编译缺少 Windows 应用清单导致的：未声明 Common Controls v6 时，
`comctl32.dll` 不会导出 `TaskDialogIndirect`。请使用最新构建（已在 `cc30-app/build.rs`
中嵌入 `Microsoft.Windows.Common-Controls` 6.0 清单）；自行构建时确认
`resources/cc30.manifest` 被正确嵌入最终 exe。

### 程序日志在哪里？怎么排查启动失败原因？

Windows 发布版（GUI 子系统，双击启动）没有控制台，程序会把全部诊断输出
（驱动预装、后端初始化失败原因、panic 信息）写入：

```text
%LOCALAPPDATA%\cc30\logs\cc30.log
```

（在资源管理器地址栏粘贴 `%LOCALAPPDATA%\cc30\logs` 即可打开；超过 4MB 自动重建。）
从控制台启动（如 `cc30 --install-drivers`）时输出仍直接显示在终端，不写日志文件。

### 启动时没有弹出 UAC 提权窗口？

可能原因：

- 当前账户不是管理员，或 UAC 被策略禁用导致提权失败；
- 驱动文件被杀毒/安全软件拦截；
- 系统不是目标机型（无 `ACPI\CLV0001` 设备），驱动无法绑定。

可查看程序输出的 Win32 错误码（`1223` 表示用户取消了 UAC）。

### 为什么 `--install-drivers` 在 Linux/macOS 上提示不支持？

该参数仅用于 Windows 驱动预装。其他平台没有 AcpiBridge 驱动与对应设备。

### 程序会联网吗？会上传数据吗？

不会。应用不发起任何网络请求，也不包含遥测逻辑；配置仅保存在本机配置目录。

## Flexikey

### Flexikey 页面显示“需要已安装官方 CC30 Flexikey 组件”？

说明没有找到可用的 `kb.dll`。正常情况下 Windows 会自动释放内置的
`<本地数据目录>\cc30\vendor\kb.dll`。请检查：

- 本地数据目录是否可写；
- 杀毒软件是否隔离了 `kb.dll` 或 `HKFltrLib.dll`；
- 也可以通过环境变量 `CC30_KB_DLL` 指定一个有效的 `kb.dll` 完整路径。

### 映射配置成功但按键没有反应？

1. 确认键鼠过滤驱动 `HKKbdFltr` / `HKMouFltr` 已安装并注册到 `UpperFilters`；
2. 首次安装过滤驱动后**重启或重新登录**；
3. 在 Flexikey 页面确认已“启用键盘过滤驱动”并点击“应用全部映射”；
4. 某些游戏会以独占/原始输入方式读取键盘，可能绕过过滤驱动，属于原版过滤驱动的限制。

## 硬件功能

### 为什么 Windows 上 GPU 占用/频率显示 `--`？

Windows 后端目前只从 EC 的 WMI 12 读取 GPU 温度与风扇；NVIDIA 占用率/频率/功耗遥测
未接入（GPU 超频相关的 `NVGPU_DLL.dll` 私有接口已按范围移除）。
Linux 后端在 NVML 可用时会显示 GPU 温度/占用/频率/功耗；Mock 后端会生成模拟数据。

### 切换 GPU 输出模式后没有立即生效？

GPU 输出切换通过命令 `4/22` 写入 BIOS/EC，需要**重启**后才能生效。请按界面提示重启。

### 自定义风扇曲线保存失败？

曲线需满足校验范围：

- `T2`：35–85℃；
- `T3`：高于 `T2` 至少 5℃ 且不超过 95℃；
- `D2`：20–99%；
- `D3`：必须高于 `D2`。

超出范围时后端会拒绝并返回错误通知。

### 护眼蓝光过滤报错/无效果？

该功能调用 Windows GDI `SetDeviceGammaRamp`，在部分 HDR、多屏或显卡驱动配置下可能失败；
失败时界面会显示错误通知，不会伪造成功。

## 功能范围

### 为什么没有 CPU/GPU 超频？

这是项目的明确范围决定：不实现 CPU/GPU 超频，界面不展示超频入口，后端不探测也不写入
EC/DCHU/AppSettings 的超频项，避免留下半成品或误触发不稳定配置。

### 为什么没有官方 FnKey 的 OSD/热键守护进程？

`FnKey.exe` 是官方独立的 OSD 覆盖层组件，包含大量图像资源、媒体键与 HSA 事件线程
（IOCTL `0x322404/0x322408`）。本项目聚焦主控制面板功能，电源模式、风扇、电池、
键盘背光等均已直接调用同一套 AcpiBridge 协议实现；不包含该独立 OSD 组件。

## 平台与构建

### Linux 上为什么很多功能置灰？

Linux 后端只使用通用的 hwmon / `/proc/stat` / cpufreq / power_supply / NVML 接口：

- 风扇控制仅在 `pwmN` 可写时开放（需要 root 或 udev 授权）；
- 不支持 CC30 专属的电源模式、自定义曲线、RGB 键盘、GPU 切换与 Flexikey；
- 没有权限时能力自动置灰，不伪造成功。

可使用 `cargo run -p cc30-app -- --mock` 预览完整界面。

### Linux 编译 GPUI 报缺少 Wayland/X11/字体库？

安装 [DEVELOPMENT.md](DEVELOPMENT.md) 中列出的 Debian/Ubuntu 依赖包后重新构建。

### 配置损坏或想恢复默认怎么办？

关闭程序，删除配置文件后重启即可自动生成默认配置：

- Windows：`%APPDATA%\cc30\config.json`
- Linux：`~/.config/cc30/config.json`
- macOS：`~/Library/Application Support/cc30/config.json`

### 内置驱动是否安全、是否违反原厂许可？

`drivers/` 文件来自官方 `05_CC30.zip`，按原始字节内置以保留 `.cat` 签名校验，
版权归 Insyde / CLEVO 等原厂商所有。本项目与七彩虹/Insyde/CLEVO 无关联；
是否分发或使用请自行评估所在地区的许可与合规要求。
