//! Windows 原生后端：直接对接七彩虹 MEOW R15/R16（Insyde/CLEVO 方案）的
//! AcpiBridge 设备，完整复刻 CC30 原版的硬件控制协议。
//!
//! 不使用任何厂商 DLL：通过 [`crate::dchu`] 模块构造与原版
//! `InsydeDCHU.dll` 逐字节一致的 IOCTL 请求，支持：
//! * 电源模式切换（WMI 121/25：安静 / 省电 / 性能 / 娱乐，含 DTT/涡轮风扇位）
//! * 风扇遥测（WMI 12）与风扇模式（WMI 121/1：自动/最大/静音/自定义）
//! * 自定义风扇曲线（WMI 14 + AppSettings 第 4 页持久化）
//! * 电池数据包（WMI 7）与 Flexicharger（命令 4/31、WMI 17）
//! * GPU 输出切换（命令 4/21 查询、4/22 设置）
//! * RGB 键盘（命令 103：三区颜色/4 档亮度/灯效 + AppSettings 第 2 页）
//! * 护眼蓝光过滤（GDI SetDeviceGammaRamp）
//!
//! Flexikey 直接调用厂商私有接口：
//! * Flexikey：`kb.dll`（`EnableFilter` / `CreateMacroKeyEx` / `CreateStringKey` 等）
//!
//! 官方驱动（AcpiBridge 与 HKKbdFltr/HKMouFltr）由 [`crate::drivers`] 自动预装。
//! CPU/GPU 超频功能不提供。

use std::ffi::c_void;
use std::sync::Mutex;

use async_trait::async_trait;
use cc30_core::backend::{unsupported, HwBackend};
use cc30_core::model::*;

use crate::dchu;
use crate::vendor;

// ============ Win32 原生 FFI（无需额外 crate） ============

mod win {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;
    pub type Dword = u32;
    pub type Bool = i32;
    pub const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;
    pub const GENERIC_READ: Dword = 0x8000_0000;
    pub const GENERIC_WRITE: Dword = 0x4000_0000;
    pub const FILE_SHARE_READ: Dword = 1;
    pub const FILE_SHARE_WRITE: Dword = 2;
    pub const OPEN_EXISTING: Dword = 3;
    pub const FILE_ATTRIBUTE_NORMAL: Dword = 0x80;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct FileTime {
        pub low: Dword,
        pub high: Dword,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct SystemPowerStatus {
        pub ac_line_status: u8,
        pub battery_flag: u8,
        pub battery_life_percent: u8,
        pub system_status_flag: u8,
        pub battery_life_time: u32,
        pub battery_full_life_time: u32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct ProcessorPowerInformation {
        pub number: u32,
        pub max_mhz: u32,
        pub current_mhz: u32,
        pub mhz_limit: u32,
        pub max_idle_state: u32,
        pub current_idle_state: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn CreateFileW(
            file_name: *const u16,
            desired_access: Dword,
            share_mode: Dword,
            security_attributes: *mut c_void,
            creation_disposition: Dword,
            flags_and_attributes: Dword,
            template_file: Handle,
        ) -> Handle;
        pub fn DeviceIoControl(
            device: Handle,
            io_control_code: Dword,
            in_buffer: *const c_void,
            in_buffer_size: Dword,
            out_buffer: *mut c_void,
            out_buffer_size: Dword,
            bytes_returned: *mut Dword,
            overlapped: *mut c_void,
        ) -> Bool;
        pub fn CloseHandle(object: Handle) -> Bool;
        pub fn GetLastError() -> Dword;
        pub fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> Bool;
        pub fn GetSystemTimes(
            idle: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> Bool;
    }

    #[link(name = "powrprof")]
    unsafe extern "system" {
        pub fn CallNtPowerInformation(
            information_level: u32,
            input_buffer: *mut c_void,
            input_buffer_length: u32,
            output_buffer: *mut c_void,
            output_buffer_length: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        pub fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        pub fn SetDeviceGammaRamp(hdc: *mut c_void, ramp: *const u16) -> Bool;
    }
}

// ============ AcpiBridge 设备封装 ============

struct Device {
    handle: win::Handle,
}

// 句柄仅在 Mutex 保护下串行访问，跨线程移动是安全的
unsafe impl Send for Device {}

impl Device {
    fn open() -> anyhow::Result<Self> {
        let wide: Vec<u16> = dchu::DEVICE_PATH.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe {
            win::CreateFileW(
                wide.as_ptr(),
                win::GENERIC_READ | win::GENERIC_WRITE,
                win::FILE_SHARE_READ | win::FILE_SHARE_WRITE,
                std::ptr::null_mut(),
                win::OPEN_EXISTING,
                win::FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if handle == win::INVALID_HANDLE_VALUE || handle.is_null() {
            let err = unsafe { win::GetLastError() };
            anyhow::bail!(
                "无法打开 AcpiBridge 设备 {}（Win32 错误 {err}）：请确认已安装 CC30 驱动 AcpiBridge.sys（ACPI\\CLV0001）",
                dchu::DEVICE_PATH
            );
        }
        Ok(Self { handle })
    }

    fn ioctl(&self, code: u32, input: &[u8], output: &mut [u8]) -> anyhow::Result<u32> {
        let mut returned = 0u32;
        let ok = unsafe {
            win::DeviceIoControl(
                self.handle,
                code,
                input.as_ptr() as *const c_void,
                input.len() as u32,
                output.as_mut_ptr() as *mut c_void,
                output.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { win::GetLastError() };
            anyhow::bail!("DeviceIoControl(0x{code:08X}) 失败，Win32 错误 {err}");
        }
        Ok(returned)
    }

    /// 调用 ACPI `_DSM` 命令（IOCTL 0x322400）。
    fn call(&self, command: u32, payload: &[u8]) -> anyhow::Result<dchu::MethodResponse> {
        let request = dchu::build_method_request(command, payload);
        let mut response = [0u8; dchu::RESPONSE_SIZE];
        self.ioctl(dchu::IOCTL_ACPI_READ_METHOD, &request, &mut response)?;
        Ok(dchu::parse_method_response(&response))
    }

    fn send(&self, command: u32, payload: &[u8]) -> anyhow::Result<()> {
        self.call(command, payload).map(|_| ())
    }

    /// GetDCHU_Data_Buffer 等价：读取 256 字节 WMI 数据包。
    fn get_wmi_package(&self, command: u32) -> anyhow::Result<[u8; dchu::WMI_PAYLOAD_SIZE]> {
        Ok(self.call(command, &[0u8; dchu::WMI_PAYLOAD_SIZE])?.data_array())
    }

    /// SetDCHU_Data 等价：发送 256 字节 WMI 数据包。
    fn set_wmi_package(&self, command: u32, payload: &[u8]) -> anyhow::Result<()> {
        self.call(command, payload).map(|_| ())
    }

    /// SetWMI(command, data[, subcommand]) 等价（4 字节载荷）。
    fn set_wmi(&self, command: u32, data: u32, subcommand: Option<u8>) -> anyhow::Result<()> {
        let payload = dchu::wmi_set_payload(data, subcommand);
        self.send(command, &payload)
    }

    /// SetDCHU_DataEx 等价：发送命令 4 并返回响应字节数组。
    fn set_wmi_package_ex(&self, command: u32, payload: &[u8]) -> anyhow::Result<[u8; dchu::WMI_PAYLOAD_SIZE]> {
        Ok(self.call(command, payload)?.data_array())
    }

    /// 读取完整 AppSettings 区（4096 字节）。
    fn read_settings(&self) -> anyhow::Result<[u8; dchu::APP_SETTINGS_SIZE]> {
        let request = dchu::app_settings_read_request();
        let mut out = [0u8; dchu::APP_SETTINGS_SIZE];
        self.ioctl(dchu::IOCTL_APP_SETTINGS, &request, &mut out)?;
        Ok(out)
    }

    /// 写入 AppSettings 指定页/偏移。
    fn write_settings(&self, page: usize, offset: usize, data: &[u8]) -> anyhow::Result<()> {
        let idx = dchu::settings_index(page, offset);
        if idx + data.len() > dchu::APP_SETTINGS_SIZE {
            anyhow::bail!("AppSettings 越界：page={page} offset={offset} len={}", data.len());
        }
        let request = dchu::app_settings_write_request(idx as u16, data);
        let mut dummy = [0u8; 0];
        self.ioctl(dchu::IOCTL_APP_SETTINGS, &request, &mut dummy)?;
        Ok(())
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            win::CloseHandle(self.handle);
        }
    }
}

// ============ Windows 后端 ============

/// Windows 后端。
pub struct WindowsBackend {
    dev: Mutex<Device>,
    caps: Capabilities,
    kb_type: u8,
    cpu_prev: Mutex<Option<(u64, u64, u64)>>,
    flexi: Mutex<Option<vendor::FlexiDriver>>,
}

impl WindowsBackend {
    /// 打开 AcpiBridge 设备并探测机型能力。
    pub fn new() -> anyhow::Result<Self> {
        let dev = Device::open()?;

        let settings = dev.read_settings().unwrap_or([0u8; dchu::APP_SETTINGS_SIZE]);
        let mut page7 = [0u8; 256];
        page7.copy_from_slice(&settings[dchu::settings_index(7, 0)..dchu::settings_index(7, 0) + 256]);
        let flags = dchu::parse_feature_list(&page7);

        let wmi13 = dev.get_wmi_package(13).unwrap_or([0u8; 256]);
        let info13 = dchu::parse_wmi13(&wmi13);
        let telemetry = dev
            .get_wmi_package(12)
            .map(|b| dchu::parse_fan_telemetry(&b))
            .unwrap_or(dchu::FanTelemetry {
                cpu_rpm: 0,
                cpu_duty: 0,
                gpu_rpm: 0,
                gpu_duty: 0,
                gpu2_rpm: 0,
                gpu2_duty: 0,
                cpu_temp_c: 0,
                gpu_temp_c: 0,
                gpu2_temp_c: 0,
                sys_temp_c: 0,
                fan_count: 0,
            });

        let gpu_probe = dev
            .set_wmi_package_ex(4, &dchu::gpu_switch_query_payload())
            .map(|b| dchu::parse_gpu_switch_response(&b))
            .unwrap_or(dchu::GpuSwitchState { current: None, mask: 0 });

        let fan_control = flags.version == 0x0100
            || info13.fan_count > 0
            || telemetry.fan_count > 0
            || telemetry.cpu_rpm > 0
            || telemetry.cpu_temp_c > 0;
        let custom_disabled = (wmi13.get(43).copied().unwrap_or(0) >> 1) & 1 == 1;

        let flexikey_available = vendor::find_kb_dll().is_some();

        let caps = Capabilities {
            fan_control,
            fan_curve: fan_control && !custom_disabled,
            power_mode: true,
            gpu_switch: flags.gpu_switch || gpu_probe.mask != 0,
            battery_limit: true,
            keyboard_backlight: info13.kb_type != 0 || flags.version == 0x0100,
            rgb_keyboard: info13.kb_type != 0,
            flexikey: flexikey_available,
        };

        Ok(Self {
            dev: Mutex::new(dev),
            caps,
            kb_type: info13.kb_type,
            cpu_prev: Mutex::new(None),
            flexi: Mutex::new(None),
        })
    }

    /// 采样系统 CPU 占用率（GetSystemTimes 差分）。
    fn sample_cpu_usage(&self) -> Option<f32> {
        let mut idle = win::FileTime::default();
        let mut kernel = win::FileTime::default();
        let mut user = win::FileTime::default();
        let ok = unsafe { win::GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        let ft = |t: win::FileTime| ((t.high as u64) << 32) | t.low as u64;
        let cur = (ft(idle), ft(kernel), ft(user));
        let mut prev = self.cpu_prev.lock().unwrap();
        let usage = prev.map(|(pi, pk, pu)| {
            let d_idle = cur.0.saturating_sub(pi);
            let d_total = cur.1.saturating_sub(pk) + cur.2.saturating_sub(pu);
            if d_total == 0 {
                0.0
            } else {
                ((d_total.saturating_sub(d_idle)) as f32 / d_total as f32 * 100.0).clamp(0.0, 100.0)
            }
        });
        *prev = Some(cur);
        usage
    }

    /// 通过 CallNtPowerInformation 读取当前 CPU 频率（GHz）。
    fn current_cpu_freq_ghz() -> Option<f32> {
        let mut infos = [win::ProcessorPowerInformation::default(); 64];
        let status = unsafe {
            win::CallNtPowerInformation(
                11, // ProcessorInformation
                std::ptr::null_mut(),
                0,
                infos.as_mut_ptr() as *mut c_void,
                (infos.len() * std::mem::size_of::<win::ProcessorPowerInformation>()) as u32,
            )
        };
        if status != 0 {
            return None;
        }
        let mut sum = 0u64;
        let mut count = 0u64;
        for info in infos.iter() {
            if info.current_mhz > 0 {
                sum += info.current_mhz as u64;
                count += 1;
            }
        }
        if count == 0 {
            None
        } else {
            Some(sum as f32 / count as f32 / 1000.0)
        }
    }

    fn read_power_status() -> win::SystemPowerStatus {
        let mut st = win::SystemPowerStatus::default();
        unsafe {
            win::GetSystemPowerStatus(&mut st);
        }
        st
    }

    fn read_settings_page(dev: &Device, page: usize) -> [u8; 256] {
        let mut out = [0u8; 256];
        if let Ok(all) = dev.read_settings() {
            let start = dchu::settings_index(page, 0);
            out.copy_from_slice(&all[start..start + 256]);
        }
        out
    }
}

#[async_trait]
impl HwBackend for WindowsBackend {
    fn name(&self) -> &'static str {
        "windows-acpi-bridge-dchu"
    }

    fn capabilities(&self) -> Capabilities {
        self.caps
    }

    async fn snapshot(&self) -> anyhow::Result<MonitorSnapshot> {
        let cpu_usage = self.sample_cpu_usage();
        let cpu_freq = Self::current_cpu_freq_ghz();
        let power = Self::read_power_status();

        let dev = self.dev.lock().unwrap();
        let settings = dev.read_settings()?;

        // 风扇 / 温度（WMI 12）
        let tele = dev
            .get_wmi_package(12)
            .map(|b| dchu::parse_fan_telemetry(&b))
            .unwrap_or(dchu::FanTelemetry {
                cpu_rpm: 0,
                cpu_duty: 0,
                gpu_rpm: 0,
                gpu_duty: 0,
                gpu2_rpm: 0,
                gpu2_duty: 0,
                cpu_temp_c: 0,
                gpu_temp_c: 0,
                gpu2_temp_c: 0,
                sys_temp_c: 0,
                fan_count: 0,
            });

        // 电源模式（AppSettings 1/1）
        let power_mode = PowerMode::from_id(settings[dchu::settings_index(1, 1)]).unwrap_or_default();

        // 风扇模式（AppSettings 4/5）
        let fan_mode_raw = settings[dchu::settings_index(4, 5)];
        let fan_mode = match fan_mode_raw {
            0 => FanMode::Auto,
            1 => FanMode::Max,
            2 => FanMode::Silent,
            6 => FanMode::Custom,
            _ => FanMode::Auto,
        };

        // GPU 切换（命令 4/21）
        let gpu_switch = dev
            .set_wmi_package_ex(4, &dchu::gpu_switch_query_payload())
            .map(|b| dchu::parse_gpu_switch_response(&b))
            .unwrap_or(dchu::GpuSwitchState { current: None, mask: 0 });

        // 电池数据包（WMI 7）与 Flexicharger（WMI 17）
        let battery_pack = dev
            .get_wmi_package(7)
            .map(|b| dchu::parse_battery_wmi7(&b))
            .ok();
        let charge_limit = dev
            .get_wmi_package(17)
            .ok()
            .and_then(|b| dchu::parse_charge_limits_wmi17(&b));

        let pct = if power.battery_life_percent <= 100 {
            Some(power.battery_life_percent)
        } else {
            None
        };
        let ac_online = Some(power.ac_line_status == 1);
        let charging = if power.battery_flag == 255 {
            ac_online.map(|ac| ac && pct.map(|p| p < 100).unwrap_or(true))
        } else {
            Some(power.battery_flag & 0x08 != 0)
        };

        let battery = BatteryStatus {
            pct,
            charging,
            ac_online,
            cycle_count: battery_pack.map(|p| p.cycle_count),
            design_capacity_mwh: battery_pack.map(|p| p.design_capacity as u32),
            full_capacity_mwh: battery_pack.map(|p| p.full_capacity as u32),
            charge_limit,
        };

        let fans = [
            FanStatus {
                rpm: Some(tele.cpu_rpm),
                duty_pct: Some(tele.cpu_duty.min(100)),
                mode: fan_mode,
            },
            FanStatus {
                rpm: Some(tele.gpu_rpm),
                duty_pct: Some(tele.gpu_duty.min(100)),
                mode: fan_mode,
            },
        ];

        drop(dev);

        Ok(MonitorSnapshot {
            timestamp_ms: 0,
            cpu: CpuStatus {
                temp_c: (tele.cpu_temp_c > 0).then_some(tele.cpu_temp_c as f32),
                usage_pct: cpu_usage,
                freq_ghz: cpu_freq,
            },
            gpu: GpuStatus {
                vendor: GpuVendor::Unknown,
                temp_c: (tele.gpu_temp_c > 0).then_some(tele.gpu_temp_c as f32),
                usage_pct: None,
                freq_mhz: None,
                power_watts: None,
            },
            fans,
            battery,
            power_mode,
            gpu_mode: gpu_switch.current.unwrap_or_default(),
            gpu_switch_mask: gpu_switch.mask,
            capabilities: self.caps,
        })
    }

    async fn set_power_mode(&self, mode: PowerMode) -> anyhow::Result<()> {
        let dev = self.dev.lock().unwrap();
        let settings = dev.read_settings().unwrap_or([0u8; dchu::APP_SETTINGS_SIZE]);
        let dtt_enabled = settings[dchu::settings_index(1, 32)] == 1;
        let turbo_fan = settings[dchu::settings_index(4, 8)] == 1;

        // 持久化当前模式到 AppSettings 1/1
        dev.write_settings(1, 1, &[mode.id()])?;
        // WMI 121/25：应用电源模式（性能模式附带 DTT/涡轮风扇标志）
        let value = dchu::power_mode_wmi_value(mode, dtt_enabled, turbo_fan);
        dev.set_wmi(121, value, Some(25))?;
        Ok(())
    }

    async fn set_fan_mode(&self, mode: FanMode) -> anyhow::Result<()> {
        let dev = self.dev.lock().unwrap();
        // WMI 121/1：设置风扇模式（原版全局模式）
        dev.set_wmi(121, mode.id() as u32, Some(1))?;
        // 持久化到 AppSettings 4/5
        dev.write_settings(4, 5, &[mode.id()])?;
        Ok(())
    }

    async fn set_fan_curve(&self, fan: FanIndex, curve: &FanCurve) -> anyhow::Result<()> {
        curve.validate().map_err(anyhow::Error::msg)?;
        let dev = self.dev.lock().unwrap();
        let page4 = Self::read_settings_page(&dev, 4);
        let (payload, mut updated) = dchu::build_fan_curve_update(&page4, fan, curve);
        updated[5] = FanMode::Custom.id();
        // 命令 14：写入自定义曲线
        dev.set_wmi_package(14, &payload)?;
        // 持久化 AppSettings 第 4 页
        dev.write_settings(4, 0, &updated)?;
        // 切换到自定义模式
        dev.set_wmi(121, FanMode::Custom.id() as u32, Some(1))?;
        Ok(())
    }

    async fn set_charge_limit(&self, limit: ChargeLimit) -> anyhow::Result<()> {
        limit.validate().map_err(anyhow::Error::msg)?;
        let dev = self.dev.lock().unwrap();
        // 命令 4 子功能 31：Flexicharger 开关 + 起止阈值
        dev.set_wmi_package_ex(4, &dchu::charge_limit_payload(&limit))?;
        Ok(())
    }

    async fn set_keyboard_backlight(&self, state: &BacklightState) -> anyhow::Result<()> {
        let level = state.brightness_level.clamp(1, 4);
        let dev = self.dev.lock().unwrap();
        if self.kb_type == 0 {
            // 白色背光键盘：命令 39
            let value: u32 = if state.power { level as u32 } else { 0 };
            dev.send(39, &value.to_le_bytes())?;
        } else {
            // 三区 RGB：命令 103 依次设置颜色、亮度、灯效、分区开关
            for (zone, color) in state.zones.iter().enumerate() {
                let cmd = dchu::kb_zone_color_command(self.kb_type, zone, *color);
                dev.send(103, &cmd)?;
            }
            let brightness = if state.power { dchu::kb_brightness_command(level) } else { dchu::kb_brightness_command(0) };
            dev.send(103, &brightness)?;
            if let Some(effect_cmd) = dchu::kb_effect_command(state.effect) {
                dev.send(103, &effect_cmd)?;
            }
            dev.send(103, &dchu::kb_power_command(state))?;
            if !state.power {
                dev.send(103, &dchu::kb_brightness_command(0))?;
            }
        }
        // 持久化到 AppSettings 第 2 页（原版 InsydeAcpiProt.WriteAcpi*）
        let mut page2 = Self::read_settings_page(&dev, 2);
        dchu::patch_kb_settings(&mut page2, state);
        dev.write_settings(2, 0, &page2)?;
        Ok(())
    }

    async fn set_gpu_mode(&self, mode: GpuMode) -> anyhow::Result<()> {
        let dev = self.dev.lock().unwrap();
        // 命令 4 子功能 22：写 GPU 输出模式（1 仅核显 / 2 独显直连 / 3 MSHybrid / 4 动态）
        dev.set_wmi_package_ex(4, &dchu::gpu_switch_payload(mode))?;
        Ok(())
    }

    async fn apply_flexikey(&self, cfg: &FlexikeyConfig) -> anyhow::Result<()> {
        let mut guard = self.flexi.lock().unwrap();
        if guard.is_none() {
            *guard = Some(vendor::FlexiDriver::load()?);
        }
        match guard.as_ref() {
            Some(driver) => driver.apply(cfg),
            None => Err(unsupported("Flexikey")),
        }
    }

    async fn set_blue_light(&self, level: u8) -> anyhow::Result<()> {
        // 通过 GDI 伽马校正降低蓝光比例：level 0 为原始线性曲线
        let strength = (level.min(100) as f32) / 100.0;
        let mut ramp = [0u16; 768];
        for i in 0..256usize {
            let base = (i * 257) as f32;
            ramp[i] = base as u16; // R
            ramp[256 + i] = (base * (1.0 - 0.05 * strength)) as u16; // G
            ramp[512 + i] = (base * (1.0 - 0.35 * strength)) as u16; // B
        }
        let ok = unsafe {
            let hdc = win::GetDC(std::ptr::null_mut());
            if hdc.is_null() {
                false
            } else {
                let ok = win::SetDeviceGammaRamp(hdc, ramp.as_ptr()) != 0;
                win::ReleaseDC(std::ptr::null_mut(), hdc);
                ok
            }
        };
        if !ok {
            return Err(unsupported("护眼蓝光过滤（SetDeviceGammaRamp 调用失败）"));
        }
        Ok(())
    }
}
