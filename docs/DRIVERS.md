# 内置官方驱动与 Flexikey 组件

`drivers/` 目录保存从官方 `05_CC30.zip` 中原样提取的驱动与组件文件。
这些文件**未做任何修改**，以保持 `.cat` 驱动签名校验有效；请勿随意改动其字节内容、
换行符或文件名大小写。

## 1. 文件清单

| 路径 | 大小（字节） | 作用 | SHA-256 |
|---|---:|---|---|
| `drivers/AcpiBridge/AcpiBridge.inf` | 2531 | `ACPI\CLV0001` 设备安装信息 | `21e665b3121702bfa6d6c6939b7afa05c6eb7db6670b847d36e2470c7b997ee8` |
| `drivers/AcpiBridge/AcpiBridge.sys` | 64032 | AcpiBridge KMDF 驱动 | `64729bb218ef3ada9ca4b94565f1285e36782b11f5e4b2b3d467e4053a31e6c0` |
| `drivers/AcpiBridge/acpibridge.cat` | 11356 | AcpiBridge 驱动签名目录 | `02d8535755afa4a8ecde2f21a8bef492c1af8c606b977bb3272e36ca699d4a96` |
| `drivers/HKFltr/HKKbdFltr.inf` | 3494 | 键盘类过滤驱动安装信息 | `3b8989db2454e5d1f00afb1c3a0abcbee7c3e40eca212bbe26d1750b972056d5` |
| `drivers/HKFltr/HKKbdFltr.sys` | 40320 | 键盘类过滤驱动 | `a66bc6dace0f217cab5cfcf556897fbffbbeffacebca8eecef7749761ceaf6c6` |
| `drivers/HKFltr/hkkbdfltr.cat` | 10377 | 键盘过滤驱动签名目录 | - |
| `drivers/HKFltr/HKMouFltr.inf` | 3432 | 鼠标类过滤驱动安装信息 | `f900ab0541728ae69a078f72febec556fb4ac114408c9667c962b16aa0e6a7a7` |
| `drivers/HKFltr/HKMouFltr.sys` | 38552 | 鼠标类过滤驱动 | `6c6d7506e9a49d0696b8c6f006002e67750b081e97ca4d5b385ede412cedc945` |
| `drivers/HKFltr/hkmoufltr.cat` | 10167 | 鼠标过滤驱动签名目录 | - |
| `drivers/HKFltr/HKFltrInstaller.exe` | 425552 | 官方过滤驱动安装器 | - |
| `drivers/HKFltr/HKFltrLib.dll` | 457808 | `kb.dll` 依赖的过滤驱动通信库 | - |
| `drivers/Flexikey/kb.dll` | 2625536 | Flexikey 键盘重映射用户态接口 | `90722ff44d4595930a30da5854e30fb5c10087037e2f7f4ac742e40db4e194bf` |

> 未列出 SHA-256 的条目为辅助工具/库文件，同样来自官方压缩包原样提取。

### 驱动说明

- **AcpiBridge**：类 `System`，硬件 ID `ACPI\CLV0001`，创建设备接口
  `{86994c74-ad43-4812-b7e7-0c420b5c5fd7}`，提供本项目使用的 DCHU IOCTL。
- **HKKbdFltr / HKMouFltr**：`Keyboard` / `Mouse` 类过滤驱动（`DriverPackageType = ClassFilter`），
  安装后在对应类键的 `UpperFilters` 中追加自身，供 `kb.dll` / `HKFltrLib.dll` 实现按键拦截与宏注入。

## 2. 预装流程

实现位于 [`crates/cc30-hal/src/drivers.rs`](../crates/cc30-hal/src/drivers.rs)，
在 Windows 后端初始化之前调用；也可手动执行 `cc30 --install-drivers`。

### 2.1 释放路径

通过 `dirs::data_local_dir()` 定位本地数据目录（Windows 默认为 `%LOCALAPPDATA%`）：

```text
<本地数据目录>\cc30\
├── drivers\
│   ├── AcpiBridge\   # AcpiBridge.inf / AcpiBridge.sys / acpibridge.cat
│   └── HKFltr\       # HKKbdFltr / HKMouFltr 与官方安装器
└── vendor\           # kb.dll + HKFltrLib.dll（Flexikey 运行时释放）
```

释放时比较文件长度，已存在且长度一致则跳过写入。

### 2.2 状态检查

| 组件 | 检查方式 |
|---|---|
| AcpiBridge | 注册表存在 `HKLM\SYSTEM\CurrentControlSet\Services\AcpiBridge` 且存在设备接口键 `HKLM\SYSTEM\CurrentControlSet\Control\DeviceClasses\{86994c74-ad43-4812-b7e7-0c420b5c5fd7}` |
| 键盘过滤驱动 | `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4D36E96B-E325-11CE-BFC1-08002BE10318}` 的 `UpperFilters` 包含 `HKKbdFltr` |
| 鼠标过滤驱动 | `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4D36E96F-E325-11CE-BFC1-08002BE10318}` 的 `UpperFilters` 包含 `HKMouFltr` |

已安装的组件会跳过，不重复弹 UAC。

### 2.3 安装命令

- **AcpiBridge**：
  - 已提权：直接执行 `%SystemRoot%\System32\pnputil.exe /add-driver "<inf>" /install`；
  - 未提权：通过 `ShellExecuteExW(verb="runas")` 以管理员身份运行同一命令并等待退出。
- **键鼠过滤驱动**：从释放目录运行官方安装器（工作目录设为释放目录）：
  - `HKFltrInstaller.exe -install HKKbdFltr.inf`
  - `HKFltrInstaller.exe -install HKMouFltr.inf`
  - 提权方式同上。

若用户取消 UAC（Win32 错误 `1223`）或安装器返回非零退出码，会记录原因；
后端探测失败时程序会报错退出（弹出错误框说明真实原因），不展示模拟数据。

### 2.4 安装后建议

首次安装键鼠过滤驱动后建议**重启或重新登录**，使新的 `UpperFilters` 生效。
AcpiBridge 安装后通常可立即打开设备；若设备未就绪，重启后再次启动程序即可。

## 3. Flexikey `kb.dll` 搜索顺序

由 [`crates/cc30-hal/src/vendor.rs`](../crates/cc30-hal/src/vendor.rs) 的 `find_kb_dll()` 决定：

1. 环境变量 `CC30_KB_DLL` 指定的完整路径；
2. 程序所在目录下的 `kb.dll`；
3. 环境变量 `CC30_VENDOR_DIR` 目录下的 `kb.dll`；
4. 内置释放的 `<本地数据目录>\cc30\vendor\kb.dll`（同时释放 `HKFltrLib.dll`）；
5. 已安装 UWP 包 `CLEVOCO.Flexikey_*` 下的 `LaunchFlexikey\kb.dll`
   （通过注册表 AppModel 包仓库 + `GetPackagePathByFullName` 定位）。

`kb.dll` 通过 `LoadLibraryExW(..., LOAD_WITH_ALTERED_SEARCH_PATH)` 加载，
因此依赖的 `HKFltrLib.dll` 必须与其位于同一目录。

### 注册的导出函数

| 导出 | 用途 |
|---|---|
| `EnableFilter` / `DisableFilter` | 启用/停用键盘过滤 |
| `ClearFilterMacro` | 清空键盘过滤宏 |
| `DisableFilter_Mouse` / `ClearFilterMacro_Mouse` | 关闭并清空鼠标过滤（当前配置不使用鼠标过滤） |
| `CreateMacroKeyEx` | 写入按键事件序列（按下/抬起） |
| `CreateMacroKey` | 清空某触发键的宏 |
| `CreateStringKey` | 注入 UTF-16LE 文本 |

对每个触发键，按原版同时注册三组热键：原始触发键，以及带 `0xE077`（57463）、
`0xE078`（57464）Fn 组合前缀的触发键。

## 4. 手动验证

以管理员身份打开 PowerShell：

```powershell
# 查看已安装的 AcpiBridge 驱动包
pnputil /enum-drivers | Select-String -Pattern "AcpiBridge|acpibridge" -Context 2,2

# 查看设备状态（应能看到 ACPI\CLV0001）
Get-PnpDevice | Where-Object { $_.InstanceId -like "ACPI\CLV0001*" }

# 查看键盘类过滤驱动注册
Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4D36E96B-E325-11CE-BFC1-08002BE10318}" UpperFilters

# 查看鼠标类过滤驱动注册
Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4D36E96F-E325-11CE-BFC1-08002BE10318}" UpperFilters

# 查看释放出的 Flexikey 组件
Get-ChildItem "$env:LOCALAPPDATA\cc30\vendor"
```

也可以直接运行：

```powershell
cc30.exe --install-drivers
```

重复执行是安全的：已安装的组件会被跳过。

## 5. 手动卸载

1. 卸载键鼠过滤驱动：进入释放目录 `<本地数据目录>\cc30\drivers\HKFltr`，以管理员身份运行：
   `HKFltrInstaller.exe -uninstall HKKbdFltr.inf` 与
   `HKFltrInstaller.exe -uninstall HKMouFltr.inf`，然后重启；
2. 卸载 AcpiBridge：先用 `pnputil /enum-drivers` 找到 `AcpiBridge` 对应的 `oemXX.inf`，
   再执行 `pnputil /delete-driver oemXX.inf /uninstall`；
3. 可选：删除 `<本地数据目录>\cc30` 目录清理释放出的驱动与 DLL。

如果曾安装官方 CC30，卸载前请确认不要误删官方安装的驱动包。

## 6. 版权与安全说明

- `drivers/` 中所有文件均来自官方 `05_CC30.zip`，版权归 Insyde / CLEVO 等原厂商所有；
  本项目仅按原始字节内置以保证在目标机型上可离线预装。
- 驱动文件保持原始字节，避免破坏 `.cat` 签名校验；不要用文本编辑器修改 INF。
- 安装驱动需要管理员权限，请确认来源可信后再允许 UAC 提权。
- 也可通过环境变量 `CC30_KB_DLL` / `CC30_VENDOR_DIR` 覆盖 `kb.dll` 的查找位置，
  便于自行调试或使用其他已安装官方组件。
