//! Windows 厂商私有接口动态加载：
//! * Flexikey `kb.dll`（键盘过滤驱动宏/重映射 `CreateMacroKeyEx` / `CreateStringKey` 等）
//! * UWP 应用包文件定位（通过 AppModel 包仓库 + `GetPackagePathByFullName`）
//!
//! 不复制、不重打包任何厂商二进制，直接加载本机已安装 CC30 包内的私有 DLL。

#![cfg(windows)]

use std::ffi::c_void;
use std::path::PathBuf;

use cc30_core::model::*;

// ============ Win32 FFI ============

mod win {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;
    pub type Hkey = isize;

    pub const HKEY_CURRENT_USER: Hkey = 0x8000_0001u32 as i32 as Hkey;
    pub const KEY_READ: u32 = 0x20019;
    pub const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn LoadLibraryExW(
            file_name: *const u16,
            file: Handle,
            flags: u32,
        ) -> Handle;
        pub fn GetProcAddress(module: Handle, proc_name: *const u8) -> *mut c_void;
        pub fn FreeLibrary(module: Handle) -> i32;
        pub fn GetPackagePathByFullName(
            package_full_name: *const u16,
            path_length: *mut u32,
            path: *mut u16,
        ) -> i32;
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
        pub fn RegEnumKeyExW(
            key: Hkey,
            index: u32,
            name: *mut u16,
            name_len: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_len: *mut u32,
            last_write_time: *mut c_void,
        ) -> i32;
        pub fn RegCloseKey(key: Hkey) -> i32;
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// 在注册表 AppModel 包仓库中查找指定前缀的 UWP 包并拼接相对路径。
///
/// 例如 `find_package_file("CLEVOCO.Flexikey_", r"LaunchFlexikey\kb.dll")`。
pub fn find_package_file(package_prefix: &str, relative: &str) -> Option<PathBuf> {
    unsafe {
        let subkey = wide(
            "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages",
        );
        let mut root: win::Hkey = 0;
        if win::RegOpenKeyExW(
            win::HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            win::KEY_READ,
            &mut root,
        ) != 0
        {
            return None;
        }
        let mut found: Option<PathBuf> = None;
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let rc = win::RegEnumKeyExW(
                root,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if rc != 0 {
                break;
            }
            index += 1;
            let full_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if !full_name.starts_with(package_prefix) {
                continue;
            }
            let full_wide = wide(&full_name);
            let mut len = 0u32;
            let _ = win::GetPackagePathByFullName(full_wide.as_ptr(), &mut len, std::ptr::null_mut());
            if len == 0 {
                continue;
            }
            let mut path_buf = vec![0u16; len as usize + 2];
            let mut len2 = path_buf.len() as u32;
            let hr = win::GetPackagePathByFullName(full_wide.as_ptr(), &mut len2, path_buf.as_mut_ptr());
            if hr != 0 {
                continue;
            }
            while path_buf.last() == Some(&0) {
                path_buf.pop();
            }
            let root_path = PathBuf::from(String::from_utf16_lossy(&path_buf));
            let mut candidate = root_path;
            for part in relative.split(['\\', '/']) {
                if !part.is_empty() {
                    candidate.push(part);
                }
            }
            if candidate.exists() {
                found = Some(candidate);
                break;
            }
        }
        win::RegCloseKey(root);
        found
    }
}

unsafe fn resolve<T: Copy>(module: win::Handle, name: &str) -> Option<T> {
    let cname = std::ffi::CString::new(name).ok()?;
    let ptr = win::GetProcAddress(module, cname.as_ptr() as *const u8);
    if ptr.is_null() {
        return None;
    }
    Some(std::mem::transmute_copy(&ptr))
}

// ============ Flexikey kb.dll ============

/// 原版 `Set2Driver.ClevoKB`。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClevoKb {
    pub vk_key: i32,
    pub down_delay: i32,
    pub up_delay: i32,
}

/// 原版 `Set2Driver.ClevoKeyEx`。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClevoKeyEx {
    pub key: i32,
    pub status: i32,
    pub delay_time: i32,
}

type SimpleKbFn = unsafe extern "C" fn() -> i32;
type CreateMacroKeyExFn = unsafe extern "C" fn(*const ClevoKb, *const ClevoKeyEx) -> i32;
type CreateMacroKeyFn = unsafe extern "C" fn(*const ClevoKb, *const ClevoKb) -> i32;
type CreateStringKeyFn =
    unsafe extern "C" fn(*const ClevoKb, *const ClevoKb, *const u8, *const ClevoKb) -> i32;

/// 已解析的 Flexikey `kb.dll` 过滤驱动接口。
pub struct FlexiDriver {
    /// 以整数保存模块句柄，保证 `FlexiDriver` 可跨线程（`HwBackend` 需 Send + Sync）。
    module: usize,
    enable: SimpleKbFn,
    disable: SimpleKbFn,
    clear: SimpleKbFn,
    disable_mouse: SimpleKbFn,
    clear_mouse: SimpleKbFn,
    create_macro_ex: CreateMacroKeyExFn,
    create_macro: CreateMacroKeyFn,
    create_string: CreateStringKeyFn,
}

/// 原版为可编程键同时注册的三组触发键：原始键、`0xE077`、`0xE078`（57463/57464）。
const FLEXI_ALT_TRIGGERS: [i32; 2] = [57463, 57464];

const BUNDLED_KB_DLL: &[u8] = include_bytes!("../../../drivers/Flexikey/kb.dll");
const BUNDLED_HKFLTR_LIB: &[u8] = include_bytes!("../../../drivers/HKFltr/HKFltrLib.dll");

/// 释放内置官方 `kb.dll` 与其依赖 `HKFltrLib.dll` 到本地数据目录。
///
/// 两者需位于同一目录，`LoadLibraryExW(LOAD_WITH_ALTERED_SEARCH_PATH)` 才能解析依赖。
fn extract_bundled_kb() -> Option<PathBuf> {
    let dir = dirs::data_local_dir()
        .or_else(dirs::cache_dir)?
        .join("cc30")
        .join("vendor");
    std::fs::create_dir_all(&dir).ok()?;
    let write_if_changed = |name: &str, bytes: &[u8]| -> Option<PathBuf> {
        let path = dir.join(name);
        let same = std::fs::metadata(&path)
            .map(|m| m.len() == bytes.len() as u64)
            .unwrap_or(false);
        if !same {
            std::fs::write(&path, bytes).ok()?;
        }
        Some(path)
    };
    write_if_changed("HKFltrLib.dll", BUNDLED_HKFLTR_LIB)?;
    write_if_changed("kb.dll", BUNDLED_KB_DLL)
}

/// 查找 Flexikey `kb.dll` 的路径（不加载）。
pub fn find_kb_dll() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("CC30_KB_DLL") {
        candidates.push(PathBuf::from(p));
    }
    if let Some(dir) = exe_dir() {
        candidates.push(dir.join("kb.dll"));
    }
    if let Ok(dir) = std::env::var("CC30_VENDOR_DIR") {
        candidates.push(PathBuf::from(dir).join("kb.dll"));
    }
    if let Some(p) = extract_bundled_kb() {
        candidates.push(p);
    }
    if let Some(p) = find_package_file("CLEVOCO.Flexikey_", r"LaunchFlexikey\kb.dll") {
        candidates.push(p);
    }
    candidates.into_iter().find(|p| p.exists())
}

impl FlexiDriver {
    pub fn load() -> anyhow::Result<Self> {
        let path = find_kb_dll().ok_or_else(|| {
            anyhow::anyhow!(
                "未找到 Flexikey kb.dll：请安装官方 CC30 的 Flexikey 组件，或将 kb.dll 放到程序目录/设置 CC30_KB_DLL"
            )
        })?;
        let module = unsafe {
            win::LoadLibraryExW(
                wide(&path.to_string_lossy()).as_ptr(),
                std::ptr::null_mut(),
                win::LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if module.is_null() {
            anyhow::bail!("加载 {} 失败", path.display());
        }
        unsafe {
            let get = |name: &str| -> anyhow::Result<*mut c_void> {
                let cname = std::ffi::CString::new(name)?;
                let p = win::GetProcAddress(module, cname.as_ptr() as *const u8);
                if p.is_null() {
                    anyhow::bail!("kb.dll 缺少导出函数 {name}");
                }
                Ok(p)
            };
            let _ = get("EnableFilter")?;
            let _ = get("CreateMacroKeyEx")?;
            let _ = get("CreateMacroKey")?;
            let _ = get("CreateStringKey")?;
            Ok(Self {
                module: module as usize,
                enable: resolve(module, "EnableFilter")
                    .ok_or_else(|| anyhow::anyhow!("EnableFilter 解析失败"))?,
                disable: resolve(module, "DisableFilter")
                    .ok_or_else(|| anyhow::anyhow!("DisableFilter 解析失败"))?,
                clear: resolve(module, "ClearFilterMacro")
                    .ok_or_else(|| anyhow::anyhow!("ClearFilterMacro 解析失败"))?,
                disable_mouse: resolve(module, "DisableFilter_Mouse")
                    .ok_or_else(|| anyhow::anyhow!("DisableFilter_Mouse 解析失败"))?,
                clear_mouse: resolve(module, "ClearFilterMacro_Mouse")
                    .ok_or_else(|| anyhow::anyhow!("ClearFilterMacro_Mouse 解析失败"))?,
                create_macro_ex: resolve(module, "CreateMacroKeyEx")
                    .ok_or_else(|| anyhow::anyhow!("CreateMacroKeyEx 解析失败"))?,
                create_macro: resolve(module, "CreateMacroKey")
                    .ok_or_else(|| anyhow::anyhow!("CreateMacroKey 解析失败"))?,
                create_string: resolve(module, "CreateStringKey")
                    .ok_or_else(|| anyhow::anyhow!("CreateStringKey 解析失败"))?,
            })
        }
    }

    /// 按原版 `Set2Driver` 流程下发全部映射。
    pub fn apply(&self, cfg: &FlexikeyConfig) -> anyhow::Result<()> {
        unsafe {
            // 原版 Set_Filiter_Driver：每次先清空键盘/鼠标过滤器，再按启用状态重配
            (self.clear)();
            (self.clear_mouse)();
            if !cfg.enabled {
                (self.disable)();
                (self.disable_mouse)();
                return Ok(());
            }
            (self.enable)();
            (self.disable_mouse)();

            for mapping in cfg.mappings.iter().filter(|m| m.enabled) {
                self.apply_mapping(mapping)?;
            }
        }
        Ok(())
    }

    fn apply_mapping(&self, mapping: &FlexiMapping) -> anyhow::Result<()> {
        let trigger = mapping.trigger_vk as i32;
        // 原版对每个触发键都按 3 变量组注册：单独触发键 + 两个 Fn 组合虚拟键
        let hotkeys = [
            [ClevoKb { vk_key: trigger, ..Default::default() }, ClevoKb::default()],
            [
                ClevoKb { vk_key: FLEXI_ALT_TRIGGERS[0], ..Default::default() },
                ClevoKb { vk_key: trigger, ..Default::default() },
            ],
            [
                ClevoKb { vk_key: FLEXI_ALT_TRIGGERS[1], ..Default::default() },
                ClevoKb { vk_key: trigger, ..Default::default() },
            ],
        ];
        unsafe {
            match &mapping.action {
                FlexiAction::Disable => {
                    let empty = [ClevoKb::default(); 16];
                    for hk in &hotkeys {
                        (self.create_macro)(hk.as_ptr(), empty.as_ptr());
                    }
                }
                FlexiAction::KeyPress { vk } => {
                    let events = [
                        ClevoKeyEx { key: *vk as i32, status: 1, delay_time: 0 },
                        ClevoKeyEx { key: *vk as i32, status: 0, delay_time: 0 },
                    ];
                    for hk in &hotkeys {
                        (self.create_macro_ex)(hk.as_ptr(), events.as_ptr());
                    }
                }
                FlexiAction::Sequence { keys } => {
                    if keys.is_empty() {
                        let empty = [ClevoKb::default(); 16];
                        for hk in &hotkeys {
                            (self.create_macro)(hk.as_ptr(), empty.as_ptr());
                        }
                    } else {
                        let mut events = Vec::with_capacity(keys.len() * 2 + 1);
                        for key in keys {
                            events.push(ClevoKeyEx { key: *key as i32, status: 1, delay_time: 0 });
                            events.push(ClevoKeyEx { key: *key as i32, status: 0, delay_time: 0 });
                        }
                        events.push(ClevoKeyEx::default());
                        for hk in &hotkeys {
                            (self.create_macro_ex)(hk.as_ptr(), events.as_ptr());
                        }
                    }
                }
                FlexiAction::Text { text } => {
                    let bytes: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
                    let start = [ClevoKb::default(); 6];
                    let end = [ClevoKb::default(); 6];
                    for hk in &hotkeys {
                        (self.create_string)(
                            hk.as_ptr(),
                            start.as_ptr(),
                            bytes.as_ptr(),
                            end.as_ptr(),
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

impl Drop for FlexiDriver {
    fn drop(&mut self) {
        unsafe {
            if self.module != 0 {
                win::FreeLibrary(self.module as win::Handle);
            }
        }
    }
}
