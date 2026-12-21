//! Windows 官方驱动预装。
//!
//! 内置来自官方 `05_CC30.zip` 的驱动组件（保持原始字节，确保 `.cat` 签名校验有效）：
//! * `AcpiBridge`：`ACPI\CLV0001` 设备驱动，提供 DCHU 控制接口；
//! * `HKKbdFltr` / `HKMouFltr`：Flexikey `kb.dll` 所需的键鼠类过滤驱动，
//!   由官方 `HKFltrInstaller.exe -install <inf>` 完成安装与注册。
//!
//! 首次启动或执行 `--install-drivers` 时按需安装（缺失时通过 UAC 提权执行）。

#![cfg(windows)]

use std::ffi::c_void;
use std::path::{Path, PathBuf};

const ACPI_FILES: &[(&str, &[u8])] = &[
    ("AcpiBridge.inf", include_bytes!("../../../drivers/AcpiBridge/AcpiBridge.inf")),
    ("AcpiBridge.sys", include_bytes!("../../../drivers/AcpiBridge/AcpiBridge.sys")),
    ("acpibridge.cat", include_bytes!("../../../drivers/AcpiBridge/acpibridge.cat")),
];

const HKFLTR_FILES: &[(&str, &[u8])] = &[
    ("HKKbdFltr.inf", include_bytes!("../../../drivers/HKFltr/HKKbdFltr.inf")),
    ("HKKbdFltr.sys", include_bytes!("../../../drivers/HKFltr/HKKbdFltr.sys")),
    ("hkkbdfltr.cat", include_bytes!("../../../drivers/HKFltr/hkkbdfltr.cat")),
    ("HKMouFltr.inf", include_bytes!("../../../drivers/HKFltr/HKMouFltr.inf")),
    ("HKMouFltr.sys", include_bytes!("../../../drivers/HKFltr/HKMouFltr.sys")),
    ("hkmoufltr.cat", include_bytes!("../../../drivers/HKFltr/hkmoufltr.cat")),
    ("HKFltrInstaller.exe", include_bytes!("../../../drivers/HKFltr/HKFltrInstaller.exe")),
    ("HKFltrLib.dll", include_bytes!("../../../drivers/HKFltr/HKFltrLib.dll")),
];

mod win {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;
    pub type Hkey = isize;

    pub const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002u32 as i32 as Hkey;
    pub const KEY_READ: u32 = 0x20019;
    pub const RRF_RT_REG_MULTI_SZ: u32 = 0x0000_0020;
    pub const TOKEN_QUERY: u32 = 0x0008;
    pub const TOKEN_ELEVATION_CLASS: u32 = 20;
    pub const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    pub const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
    pub const SW_HIDE: i32 = 0;
    pub const INFINITE: u32 = 0xFFFF_FFFF;

    #[repr(C)]
    pub struct ShellExecuteInfoW {
        pub cb_size: u32,
        pub f_mask: u32,
        pub hwnd: *mut c_void,
        pub lp_verb: *const u16,
        pub lp_file: *const u16,
        pub lp_parameters: *const u16,
        pub lp_directory: *const u16,
        pub n_show: i32,
        pub h_inst_app: *mut c_void,
        pub lp_id_list: *mut c_void,
        pub lp_class: *const u16,
        pub hkey_class: isize,
        pub dw_hot_key: u32,
        pub h_icon_or_monitor: *mut c_void,
        pub h_process: *mut c_void,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegOpenKeyExW(
            key: Hkey,
            sub_key: *const u16,
            options: u32,
            sam_desired: u32,
            result: *mut Hkey,
        ) -> i32;
        pub fn RegCloseKey(key: Hkey) -> i32;
        pub fn RegGetValueW(
            key: Hkey,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            value_type: *mut u32,
            data: *mut c_void,
            data_size: *mut u32,
        ) -> i32;
        pub fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
        pub fn GetTokenInformation(
            token: Handle,
            info_class: u32,
            info: *mut c_void,
            info_len: u32,
            return_len: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetCurrentProcess() -> Handle;
        pub fn CloseHandle(object: Handle) -> i32;
        pub fn WaitForSingleObject(object: Handle, millis: u32) -> u32;
        pub fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
        pub fn GetLastError() -> u32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        pub fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> i32;
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 定位 System32 下的系统工具（通过 `SystemRoot` 环境变量，不硬编码盘符）。
fn system32_tool(name: &str) -> String {
    if let Some(root) = std::env::var_os("SystemRoot") {
        return PathBuf::from(root)
            .join("System32")
            .join(name)
            .to_string_lossy()
            .into_owned();
    }
    name.to_string()
}

/// 驱动文件解压目录：`<本地数据目录>/cc30/drivers`。
fn install_root() -> anyhow::Result<PathBuf> {
    let base = dirs::data_local_dir()
        .or_else(dirs::cache_dir)
        .ok_or_else(|| anyhow::anyhow!("无法定位本地数据目录"))?;
    Ok(base.join("cc30").join("drivers"))
}

fn extract(dir: &Path, files: &[(&str, &[u8])]) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in files {
        let path = dir.join(name);
        let same_len = std::fs::metadata(&path)
            .map(|m| m.len() == bytes.len() as u64)
            .unwrap_or(false);
        if !same_len {
            std::fs::write(&path, bytes)?;
        }
    }
    Ok(())
}

fn reg_key_exists(subkey: &str) -> bool {
    unsafe {
        let key = wide(subkey);
        let mut hkey: win::Hkey = 0;
        let rc = win::RegOpenKeyExW(
            win::HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            0,
            win::KEY_READ,
            &mut hkey,
        );
        if rc == 0 {
            win::RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

fn reg_multi_sz_contains(subkey: &str, value: &str, needle: &str) -> bool {
    unsafe {
        let subkey = wide(subkey);
        let value = wide(value);
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let rc = win::RegGetValueW(
            win::HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            value.as_ptr(),
            win::RRF_RT_REG_MULTI_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
        );
        if rc != 0 {
            return false;
        }
        let len = (size as usize / 2).min(buf.len());
        let text = String::from_utf16_lossy(&buf[..len]);
        text.split('\0').any(|item| item.eq_ignore_ascii_case(needle))
    }
}

const KEYBOARD_CLASS_KEY: &str =
    "SYSTEM\\CurrentControlSet\\Control\\Class\\{4D36E96B-E325-11CE-BFC1-08002BE10318}";
const MOUSE_CLASS_KEY: &str =
    "SYSTEM\\CurrentControlSet\\Control\\Class\\{4D36E96F-E325-11CE-BFC1-08002BE10318}";
const ACPI_INTERFACE_KEY: &str =
    "SYSTEM\\CurrentControlSet\\Control\\DeviceClasses\\{86994c74-ad43-4812-b7e7-0c420b5c5fd7}";

/// AcpiBridge 驱动是否已安装并注册设备接口。
pub fn acpi_installed() -> bool {
    reg_key_exists("SYSTEM\\CurrentControlSet\\Services\\AcpiBridge")
        && reg_key_exists(ACPI_INTERFACE_KEY)
}

/// Flexikey 所需的键盘/鼠标类过滤驱动是否已注册到 UpperFilters。
pub fn hk_filters_installed() -> bool {
    reg_multi_sz_contains(KEYBOARD_CLASS_KEY, "UpperFilters", "HKKbdFltr")
        && reg_multi_sz_contains(MOUSE_CLASS_KEY, "UpperFilters", "HKMouFltr")
}

fn is_elevated() -> bool {
    unsafe {
        let mut token: win::Handle = std::ptr::null_mut();
        if win::OpenProcessToken(win::GetCurrentProcess(), win::TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevated = 0u32;
        let mut returned = 0u32;
        let ok = win::GetTokenInformation(
            token,
            win::TOKEN_ELEVATION_CLASS,
            &mut elevated as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
            &mut returned,
        );
        win::CloseHandle(token);
        ok != 0 && elevated != 0
    }
}

/// 通过 UAC 提权运行安装程序并等待其退出。
fn run_elevated(program: &str, params: &str, dir: &Path) -> anyhow::Result<()> {
    let verb = wide("runas");
    let file = wide(program);
    let parameters = wide(params);
    let directory = wide(&dir.to_string_lossy());

    let mut info = win::ShellExecuteInfoW {
        cb_size: std::mem::size_of::<win::ShellExecuteInfoW>() as u32,
        f_mask: win::SEE_MASK_NOCLOSEPROCESS | win::SEE_MASK_FLAG_NO_UI,
        hwnd: std::ptr::null_mut(),
        lp_verb: verb.as_ptr(),
        lp_file: file.as_ptr(),
        lp_parameters: parameters.as_ptr(),
        lp_directory: directory.as_ptr(),
        n_show: win::SW_HIDE,
        h_inst_app: std::ptr::null_mut(),
        lp_id_list: std::ptr::null_mut(),
        lp_class: std::ptr::null(),
        hkey_class: 0,
        dw_hot_key: 0,
        h_icon_or_monitor: std::ptr::null_mut(),
        h_process: std::ptr::null_mut(),
    };

    unsafe {
        let ok = win::ShellExecuteExW(&mut info);
        if ok == 0 {
            let err = win::GetLastError();
            if err == 1223 {
                anyhow::bail!("安装 {program} 需要管理员权限，用户取消了 UAC 提权");
            }
            anyhow::bail!("启动 {program} 失败（Win32 错误 {err}）");
        }
        if !info.h_process.is_null() {
            win::WaitForSingleObject(info.h_process, win::INFINITE);
            let mut code = 1u32;
            win::GetExitCodeProcess(info.h_process, &mut code);
            win::CloseHandle(info.h_process);
            if code != 0 {
                anyhow::bail!("{program} 退出码 {code}（参数：{params}）");
            }
        }
    }
    Ok(())
}

/// 按需预装官方驱动（缺失时安装，已安装则跳过）。
pub fn ensure_installed() -> anyhow::Result<()> {
    let root = install_root()?;
    let acpi_ok = acpi_installed();
    let filter_ok = hk_filters_installed();
    if acpi_ok && filter_ok {
        return Ok(());
    }
    let elevated = is_elevated();

    if !acpi_ok {
        let dir = root.join("AcpiBridge");
        extract(&dir, ACPI_FILES)?;
        let inf = dir.join("AcpiBridge.inf");
        eprintln!("[cc30-hal] 正在安装官方 AcpiBridge 驱动…");
        let inf_str = inf.to_string_lossy().into_owned();
        let pnputil = system32_tool("pnputil.exe");
        let params = format!("/add-driver \"{inf_str}\" /install");
        if elevated {
            run_direct(&pnputil, &["/add-driver", &inf_str, "/install"], &dir)?;
        } else {
            run_elevated(&pnputil, &params, &dir)?;
        }
    }

    if !filter_ok {
        let dir = root.join("HKFltr");
        extract(&dir, HKFLTR_FILES)?;
        let installer = dir.join("HKFltrInstaller.exe");
        eprintln!("[cc30-hal] 正在安装官方键鼠过滤驱动（HKKbdFltr / HKMouFltr）…");
        for inf in ["HKKbdFltr.inf", "HKMouFltr.inf"] {
            if elevated {
                run_direct(&installer.to_string_lossy(), &["-install", inf], &dir)?;
            } else {
                run_elevated(
                    &installer.to_string_lossy(),
                    &format!("-install {inf}"),
                    &dir,
                )?;
            }
        }
    }
    Ok(())
}

fn run_direct(program: &str, args: &[&str], dir: &Path) -> anyhow::Result<()> {
    let status = std::process::Command::new(program)
        .args(args)
        .current_dir(dir)
        .status()?;
    if !status.success() {
        anyhow::bail!("{program} 退出状态 {status}");
    }
    Ok(())
}
