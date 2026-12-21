//! 英赛德 DCHU（Insyde Driver Control Hub Utility）协议编解码。
//!
//! 本模块逐字节复刻 CC30 原版 `InsydeDCHU.dll` / `AcpiBridge.sys` 的通信格式，
//! 由 Windows 后端直接通过 `DeviceIoControl` 发往 AcpiBridge 设备
//! `\\?\ACPI#CLV0001#1#{86994c74-ad43-4812-b7e7-0c420b5c5fd7}`，
//! 不依赖任何厂商 DLL；其余平台可复用本模块进行协议测试。
//!
//! 协议摘要：
//! * IOCTL `0x322400`：ACPI `_DSM` 方法调用（命令号 + 256 字节载荷，返回 TLV 列表）
//! * IOCTL `0x32240C`：AppSettings 持久化设置区（16 页 × 256 字节 = 4096 字节）
//! * IOCTL `0x322404` / `0x322408`：等待/读取硬件通知事件

use cc30_core::model::*;

/// AcpiBridge 设备接口路径（与原版 DCHUService / ControlGPU 使用的固定路径一致）。
pub const DEVICE_PATH: &str = r"\\?\ACPI#CLV0001#1#{86994c74-ad43-4812-b7e7-0c420b5c5fd7}";

/// IOCTL：调用 ACPI `_DSM` 方法。
pub const IOCTL_ACPI_READ_METHOD: u32 = 0x0032_2400;
/// IOCTL：等待硬件事件。
pub const IOCTL_WAIT_EVENT: u32 = 0x0032_2404;
/// IOCTL：读取通知值。
pub const IOCTL_GET_NOTIFY_VALUE: u32 = 0x0032_2408;
/// IOCTL：读写 AppSettings 持久化设置区。
pub const IOCTL_APP_SETTINGS: u32 = 0x0032_240C;

/// `_DSM` 方法 UUID：`93F224E4-FBDC-4BBF-ADD6-DB71BDC0AFAD`（little-endian 字节序）。
pub const METHOD_GUID: [u8; 16] = [
    0xE4, 0x24, 0xF2, 0x93, 0xDC, 0xFB, 0xBF, 0x4B, 0xAD, 0xD6, 0xDB, 0x71, 0xBD, 0xC0, 0xAF,
    0xAD,
];

/// `_DSM` 输入请求总长（原版 `InsydeDCHU.dll` 固定传入 0x420）。
pub const REQUEST_SIZE: usize = 0x420;
/// `_DSM` 输出响应总长（原版固定分配 0x40C）。
pub const RESPONSE_SIZE: usize = 0x40C;
/// AppSettings 区总大小（16 页 × 256 字节）。
pub const APP_SETTINGS_SIZE: usize = 0x1000;
/// AppSettings 单页大小。
pub const PAGE_SIZE: usize = 256;
/// WMI 载荷长度。
pub const WMI_PAYLOAD_SIZE: usize = 256;

/// 构造 `_DSM` 请求帧（0x420 字节）。
///
/// 布局（与原版一致）：
/// `0x00` GUID、`0x10` u32 0、`0x14` b"_DSM"、`0x18` u32 命令号、
/// `0x1C` u16 0x0104、`0x1E` u32 0x01000002、`0x22` 256 字节载荷，其余补零。
pub fn build_method_request(command: u32, payload: &[u8]) -> [u8; REQUEST_SIZE] {
    let mut buf = [0u8; REQUEST_SIZE];
    buf[0..16].copy_from_slice(&METHOD_GUID);
    buf[16..20].copy_from_slice(&0u32.to_le_bytes());
    buf[20..24].copy_from_slice(b"_DSM");
    buf[24..28].copy_from_slice(&command.to_le_bytes());
    buf[28..30].copy_from_slice(&0x0104u16.to_le_bytes());
    buf[30..34].copy_from_slice(&0x0100_0002u32.to_le_bytes());
    let n = payload.len().min(WMI_PAYLOAD_SIZE);
    buf[34..34 + n].copy_from_slice(&payload[..n]);
    buf
}

/// 解析 `_DSM` 响应帧（0x40C 字节）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MethodResponse {
    /// tag=0 的整数项（`GetDCHU_Data_Integer` 读取的值）
    pub integer: Option<i32>,
    /// tag=2 的字节数组项拼接结果（`GetDCHU_Data_Buffer` / `SetDCHU_DataEx` 的输出）
    pub data: Vec<u8>,
}

impl MethodResponse {
    /// 将字节数组项转换为 256 字节定长缓冲区。
    pub fn data_array(&self) -> [u8; WMI_PAYLOAD_SIZE] {
        let mut out = [0u8; WMI_PAYLOAD_SIZE];
        let n = self.data.len().min(WMI_PAYLOAD_SIZE);
        out[..n].copy_from_slice(&self.data[..n]);
        out
    }
}

/// 解析 `_DSM` 响应 TLV 列表。
///
/// 响应头 12 字节，其中偏移 8 处为条目数；条目为
/// `{u16 tag, u16 len, payload[len]}`，步进按 `4 + max(len, 4)`。
pub fn parse_method_response(buf: &[u8]) -> MethodResponse {
    let mut resp = MethodResponse::default();
    if buf.len() < 12 {
        return resp;
    }
    let count = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize;
    let mut pos = 12usize;
    for _ in 0..count {
        if pos + 4 > buf.len() {
            break;
        }
        let tag = u16::from_le_bytes([buf[pos], buf[pos + 1]]);
        let len = u16::from_le_bytes([buf[pos + 2], buf[pos + 3]]) as usize;
        pos += 4;
        let avail = len.min(buf.len().saturating_sub(pos));
        let payload = &buf[pos..pos + avail];
        match tag {
            0 => {
                if resp.integer.is_none() && payload.len() >= 4 {
                    resp.integer = Some(i32::from_le_bytes([
                        payload[0], payload[1], payload[2], payload[3],
                    ]));
                }
            }
            2 => resp.data.extend_from_slice(payload),
            _ => {}
        }
        pos = pos.saturating_add(len.max(4));
        if pos > buf.len() {
            break;
        }
    }
    resp
}

/// 构造 AppSettings 读取请求（12 字节：`{flag=0, offset=0, len=0x1000}`）。
pub fn app_settings_read_request() -> [u8; 12] {
    let mut buf = [0u8; 12];
    buf[0..4].copy_from_slice(&0u32.to_le_bytes());
    buf[4..6].copy_from_slice(&0u16.to_le_bytes());
    buf[6..8].copy_from_slice(&(APP_SETTINGS_SIZE as u16).to_le_bytes());
    buf
}

/// 构造 AppSettings 写入请求（0x1008 字节：`{flag=1, u16 offset, u16 len, data[4096]}`）。
pub fn app_settings_write_request(offset: u16, data: &[u8]) -> Vec<u8> {
    let len = data.len().min(APP_SETTINGS_SIZE);
    let mut buf = vec![0u8; 8 + APP_SETTINGS_SIZE];
    buf[0..4].copy_from_slice(&1u32.to_le_bytes());
    buf[4..6].copy_from_slice(&offset.to_le_bytes());
    buf[6..8].copy_from_slice(&(len as u16).to_le_bytes());
    buf[8..8 + len].copy_from_slice(&data[..len]);
    buf
}

/// 页/偏移换算为 AppSettings 字节偏移。
pub fn settings_index(page: usize, offset: usize) -> usize {
    page * PAGE_SIZE + offset
}

// ============ WMI 命令载荷编码 ============

/// 构造 `SetWMI(command, data)` 的 4 字节载荷。
pub fn wmi_set_payload(data: u32, subcommand: Option<u8>) -> [u8; 4] {
    let mut bytes = data.to_le_bytes();
    if let Some(sub) = subcommand {
        bytes[3] = sub;
    }
    bytes
}

/// 电源模式切换的 WMI 121/25 值。
///
/// 原版：性能模式(2) 附带涡轮风扇位(0x40)与 DTT 位(0x80)；其余模式直接等于模式编号。
pub fn power_mode_wmi_value(mode: PowerMode, dtt_enabled: bool, turbo_fan: bool) -> u32 {
    if mode == PowerMode::Performance {
        let mut value = 2u32;
        if turbo_fan {
            value |= 0x40;
        }
        if dtt_enabled {
            value |= 0x80;
        }
        value
    } else {
        mode.id() as u32
    }
}

/// Flexicharger 设置载荷（命令 4 子功能 31）。
pub fn charge_limit_payload(limit: &ChargeLimit) -> [u8; WMI_PAYLOAD_SIZE] {
    let mut payload = [0u8; WMI_PAYLOAD_SIZE];
    payload[0] = 31;
    payload[1] = u8::from(limit.enabled);
    payload[2] = limit.start_pct;
    payload[3] = limit.stop_pct;
    payload
}

/// GPU 切换设置载荷（命令 4 子功能 22）。
pub fn gpu_switch_payload(mode: GpuMode) -> [u8; WMI_PAYLOAD_SIZE] {
    let mut payload = [0u8; WMI_PAYLOAD_SIZE];
    payload[0] = 22;
    payload[1] = mode.id();
    payload
}

/// GPU 切换状态查询载荷（命令 4 子功能 21）。
pub fn gpu_switch_query_payload() -> [u8; WMI_PAYLOAD_SIZE] {
    let mut payload = [0u8; WMI_PAYLOAD_SIZE];
    payload[0] = 21;
    payload
}

// ============ WMI 数据解析 ============

/// 风扇遥测（WMI 命令 12）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FanTelemetry {
    pub cpu_rpm: u32,
    pub cpu_duty: u8,
    pub gpu_rpm: u32,
    pub gpu_duty: u8,
    pub gpu2_rpm: u32,
    pub gpu2_duty: u8,
    pub cpu_temp_c: i32,
    pub gpu_temp_c: i32,
    pub gpu2_temp_c: i32,
    pub sys_temp_c: i32,
    pub fan_count: u8,
}

/// 解析 WMI 命令 12 的风扇/温度数据包。
pub fn parse_fan_telemetry(buf: &[u8]) -> FanTelemetry {
    let b = |i: usize| buf.get(i).copied().unwrap_or(0);
    let be16 = |i: usize| ((b(i) as u32) << 8) | b(i + 1) as u32;
    FanTelemetry {
        cpu_rpm: be16(2),
        cpu_duty: b(16),
        gpu_rpm: be16(4),
        gpu_duty: b(19),
        gpu2_rpm: be16(6),
        gpu2_duty: b(22),
        cpu_temp_c: b(18) as i32,
        gpu_temp_c: b(21) as i32,
        gpu2_temp_c: b(24) as i32,
        sys_temp_c: b(40) as i32,
        fan_count: b(39),
    }
}

/// WMI 命令 13 的风扇/键盘基础信息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wmi13Info {
    pub fan_count: u8,
    pub init_fan_mode: u8,
    pub kb_type: u8,
}

/// 解析 WMI 命令 13。
pub fn parse_wmi13(buf: &[u8]) -> Wmi13Info {
    let b = |i: usize| buf.get(i).copied().unwrap_or(0);
    Wmi13Info { fan_count: b(12), init_fan_mode: b(14), kb_type: b(15) & 0x0F }
}

/// 电池数据包（WMI 命令 7）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatteryPack {
    pub version: u16,
    pub manufacture_date: u16,
    pub cycle_count: u16,
    pub full_capacity: u16,
    pub design_capacity: u16,
    pub battery_status: u16,
    pub stop_charging_threshold: u8,
}

/// 解析 WMI 命令 7 的电池数据包。
pub fn parse_battery_wmi7(buf: &[u8]) -> BatteryPack {
    let le16 = |i: usize| {
        u16::from_le_bytes([buf.get(i).copied().unwrap_or(0), buf.get(i + 1).copied().unwrap_or(0)])
    };
    BatteryPack {
        version: le16(0),
        manufacture_date: le16(2),
        cycle_count: le16(4),
        full_capacity: le16(6),
        design_capacity: le16(8),
        battery_status: le16(10),
        stop_charging_threshold: buf.get(20).copied().unwrap_or(0),
    }
}

/// 从 WMI 命令 17 读取 Flexicharger 的充放电限值（偏移 0xD0/0xD1）。
///
/// 与原版 EnergySave 一致：任一值为 0 视为未启用（BIOS 默认 95%/100%）。
pub fn parse_charge_limits_wmi17(buf: &[u8]) -> Option<ChargeLimit> {
    let stop = buf.get(208).copied().unwrap_or(0);
    let start = buf.get(209).copied().unwrap_or(0);
    if stop == 0 || start == 0 {
        return None;
    }
    let enabled = !(start == 95 && stop == 100);
    Some(ChargeLimit { enabled, start_pct: start, stop_pct: stop })
}

/// GPU 切换状态（命令 4 子功能 21 响应）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuSwitchState {
    pub current: Option<GpuMode>,
    /// bit0 仅核显, bit1 独显直连, bit2 MSHybrid, bit3 动态
    pub mask: u8,
}

/// 解析 GPU 切换查询响应数据。
pub fn parse_gpu_switch_response(data: &[u8]) -> GpuSwitchState {
    let current = GpuMode::from_id(data.first().copied().unwrap_or(0));
    let mask = data.get(1).copied().unwrap_or(0);
    GpuSwitchState { current, mask }
}

/// 硬件特性位（来自 AppSettings 第 7 页 + WMI 16/122/96 标志）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FeatureFlags {
    pub version: u16,
    pub turbo_fan: bool,
    /// [安静, 省电, 性能, 娱乐]
    pub power_modes: [bool; 4],
    pub power_mode_ui_id: u8,
    pub gpu_switch: bool,
    pub nvidia_power_off: bool,
    pub slow_fan: bool,
    pub simple_gpu_oc: bool,
    pub uwp_flexikey: bool,
    pub uwp_gpu_oc: bool,
    pub uwp_fan_setting: bool,
    pub cpu_oc: bool,
    pub gpu_oc: bool,
    pub dtt: bool,
    pub amd_manual_mode: bool,
}

/// 解析 AppSettings 第 7 页（256 字节）中的 BIOS 特性清单与 WMI 标志。
pub fn parse_feature_list(page7: &[u8]) -> FeatureFlags {
    let b = |i: usize| page7.get(i).copied().unwrap_or(0);
    let le32 = |i: usize| {
        u32::from_le_bytes([b(i), b(i + 1), b(i + 2), b(i + 3)])
    };
    let mut flags = FeatureFlags {
        version: ((b(0) as u16) << 8) | b(1) as u16,
        ..Default::default()
    };

    if flags.version == 0x0100 {
        let wmi122 = le32(2);
        let wmi16 = le32(6);
        let wmi96 = (b(10) as u32) | ((b(11) as u32) << 8);

        // WMI16 标志
        flags.uwp_flexikey = (wmi16 >> 1) & 1 == 1;
        flags.uwp_gpu_oc = (wmi16 >> 5) & 1 == 1;
        flags.uwp_fan_setting = (wmi16 >> 7) & 1 == 1;
        // WMI122 标志
        flags.cpu_oc = (wmi122 >> 23) & 1 == 1;
        flags.gpu_oc = (wmi122 >> 26) & 1 == 1;
        // WMI96 标志
        flags.dtt = (wmi96 >> 12) & 1 == 1;
        flags.amd_manual_mode = (wmi96 >> 13) & 1 == 1;

        flags.turbo_fan = (b(16) >> 4) & 1 == 1;
        let pm = b(17);
        flags.power_modes = [
            pm & 1 == 1,
            (pm >> 1) & 1 == 1,
            (pm >> 2) & 1 == 1,
            (pm >> 3) & 1 == 1,
        ];
        flags.power_mode_ui_id = (pm >> 4) & 0x0F;
        flags.gpu_switch = b(18) & 1 == 1;
        flags.nvidia_power_off = (b(19) >> 6) & 1 == 1;
        flags.slow_fan = b(20) & 1 == 1;
        flags.simple_gpu_oc = (b(20) >> 3) & 1 == 1;
    }
    flags
}

// ============ 风扇自定义曲线 ============

/// 按原版公式计算折线斜率：`round((d_hi - d_lo) / (t_hi - t_lo) * 2.55 * 16)`。
fn fan_slope(d_lo: i32, d_hi: i32, t_lo: i32, t_hi: i32) -> u16 {
    if t_hi <= t_lo {
        return 0;
    }
    (((d_hi - d_lo) as f32 / (t_hi - t_lo) as f32) * 2.55 * 16.0).round().max(0.0) as u16
}

/// 每路风扇在 AppSettings 第 4 页中的 (D 基址, T 基址)。
const FAN_SLOT_OFFSETS: [(usize, usize); 3] = [(16, 22), (34, 40), (52, 58)];

/// 构造风扇自定义曲线写入载荷（命令 14）以及更新后的 AppSettings 第 4 页。
///
/// 返回 `(cmd14_payload, new_page4)`。原版会同时写回第 4 页以持久化曲线。
pub fn build_fan_curve_update(
    page4: &[u8; WMI_PAYLOAD_SIZE],
    target: FanIndex,
    curve: &FanCurve,
) -> ([u8; WMI_PAYLOAD_SIZE], [u8; WMI_PAYLOAD_SIZE]) {
    let cpu_curve = if matches!(target, FanIndex::Cpu) {
        *curve
    } else {
        curve_from_page4(page4, 0)
    };
    let gpu_curve = if matches!(target, FanIndex::Gpu) {
        *curve
    } else {
        curve_from_page4(page4, 1)
    };

    // 更新第 4 页持久化数据（D2/D3 为百分比，T2/T3 为摄氏度）
    let mut page = *page4;
    for (slot, c) in [(0usize, cpu_curve), (1, gpu_curve), (2, gpu_curve)] {
        let (d_off, t_off) = FAN_SLOT_OFFSETS[slot];
        page[d_off + 1] = c.d2;
        page[d_off + 2] = c.d3;
        page[d_off + 3] = 100;
        page[t_off + 1] = c.t2;
        page[t_off + 2] = c.t3;
        page[t_off + 3] = 100;
    }

    // 构造命令 14 载荷：3 路风扇的 T2/D2/T3/D3（D 按 0-255 缩放）与三段斜率
    let mut payload = [0u8; WMI_PAYLOAD_SIZE];
    for (slot, c) in [(0usize, cpu_curve), (1, gpu_curve), (2, gpu_curve)] {
        let (d_off, t_off) = FAN_SLOT_OFFSETS[slot];
        let d1 = page4[d_off] as i32;
        let t1 = page4[t_off] as i32;
        let r12 = fan_slope(d1, c.d2 as i32, t1, c.t2 as i32);
        let r23 = fan_slope(c.d2 as i32, c.d3 as i32, c.t2 as i32, c.t3 as i32);
        let r34 = fan_slope(c.d3 as i32, 100, c.t3 as i32, 100);

        let (t2o, d2o) = match slot {
            0 => (2usize, 3usize),
            1 => (6, 7),
            _ => (10, 11),
        };
        payload[t2o] = c.t2;
        payload[d2o] = (c.d2 as f32 / 100.0 * 255.0).round() as u8;
        payload[t2o + 2] = c.t3;
        payload[d2o + 2] = (c.d3 as f32 / 100.0 * 255.0).round() as u8;

        let r_base = 14 + slot * 6;
        for (i, r) in [r12, r23, r34].iter().enumerate() {
            payload[r_base + i * 2] = (r >> 8) as u8;
            payload[r_base + i * 2 + 1] = (r & 0xFF) as u8;
        }
    }

    (payload, page)
}

/// 从 AppSettings 第 4 页提取风扇曲线（0=CPU, 1=GPU1, 2=GPU2）。
pub fn curve_from_page4(page4: &[u8; WMI_PAYLOAD_SIZE], fan_slot: usize) -> FanCurve {
    let (d_off, t_off) = FAN_SLOT_OFFSETS.get(fan_slot).copied().unwrap_or((16, 22));
    let at = |i: usize| page4.get(i).copied().unwrap_or(0);
    FanCurve {
        t2: at(t_off + 1),
        d2: at(d_off + 1),
        t3: at(t_off + 2),
        d3: at(d_off + 2),
    }
}

// ============ RGB 键盘 ============

/// 解析 WMI 命令 13 得到的键盘类型（原版 `_wmi13[15] & 0xF`）。
pub fn parse_kb_type(wmi13: &[u8]) -> u8 {
    wmi13.get(15).copied().unwrap_or(0) & 0x0F
}

/// 原版 `SetColor` 的颜色寄存器：左/中/右区。
pub const KB_ZONE_REGISTERS: [u8; 3] = [240, 241, 242];

/// 将 RGB 编码为原版 24 位颜色值。
pub fn encode_kb_color(kb_type: u8, color: RgbColor) -> u32 {
    if kb_type == 6 || kb_type == 22 {
        (color.b as u32) << 16 | (color.r as u32) << 8 | color.g as u32
    } else {
        let b = (40.0 / 51.0 * color.b as f32).round() as u32;
        b << 16 | (color.r as u32) << 8 | color.g as u32
    }
}

/// 构造分区颜色命令 `SetDCHU_Data(103, u32)`。
pub fn kb_zone_color_command(kb_type: u8, zone: usize, color: RgbColor) -> [u8; 4] {
    let reg = KB_ZONE_REGISTERS.get(zone).copied().unwrap_or(240) as u32;
    ((reg << 24) | encode_kb_color(kb_type, color)).to_le_bytes()
}

/// 亮度档位（1-4）对应的原版 PWM 值（47/95/143/191）。
pub fn kb_brightness_value(level: u8) -> u32 {
    match level {
        1 => 47,
        2 => 95,
        3 => 143,
        4 => 191,
        _ => 0,
    }
}

/// 亮度命令 `SetDCHU_Data(103, 0xF4000000 + value)`。
pub fn kb_brightness_command(level: u8) -> [u8; 4] {
    (0xF400_0000u32 + kb_brightness_value(level)).to_le_bytes()
}

/// 灯区开关/上电命令 `0xE0000000 | mask`。
pub fn kb_power_command(state: &BacklightState) -> [u8; 4] {
    let mut mask = 0x0000_0007u32;
    if state.power {
        mask |= 1 << 12;
        mask |= 1 << 16 | 1 << 17 | 1 << 18;
    }
    (0xE000_0000u32 | mask).to_le_bytes()
}

/// 灯效命令 `SetDCHU_Data(103, code)`。
pub fn kb_effect_command(effect: BacklightEffect) -> Option<[u8; 4]> {
    effect.command_code().map(|c| c.to_le_bytes())
}

/// 原版 AppSettings 第 2 页的键盘灯效模式编号。
pub fn kb_effect_mode_id(effect: BacklightEffect) -> u8 {
    match effect {
        BacklightEffect::Random => 0,
        BacklightEffect::Static => 1,
        BacklightEffect::Breathing => 2,
        BacklightEffect::Cycle => 3,
        BacklightEffect::Wave => 4,
        BacklightEffect::Tempo => 6,
        BacklightEffect::Flash => 7,
    }
}

/// 从 AppSettings 第 2 页读取键盘背光状态。
pub fn parse_kb_state(page2: &[u8]) -> BacklightState {
    let b = |i: usize| page2.get(i).copied().unwrap_or(0);
    let color = |off: usize| RgbColor { r: b(off), g: b(off + 1), b: b(off + 2) };
    let brightness = b(35).clamp(1, 4);
    let power = b(80) != 0;
    let effect = match b(32) {
        2 => BacklightEffect::Breathing,
        3 => BacklightEffect::Cycle,
        4 => BacklightEffect::Wave,
        6 => BacklightEffect::Tempo,
        7 => BacklightEffect::Flash,
        0 => BacklightEffect::Random,
        _ => BacklightEffect::Static,
    };
    BacklightState {
        power,
        brightness_level: brightness,
        zones: [color(85), color(89), color(93)],
        effect,
    }
}

/// 将键盘背光状态写入 AppSettings 第 2 页镜像。
pub fn patch_kb_settings(page2: &mut [u8], state: &BacklightState) {
    let set = |buf: &mut [u8], i: usize, v: u8| {
        if i < buf.len() {
            buf[i] = v;
        }
    };
    set(page2, 35, if state.power { state.brightness_level.clamp(1, 4) } else { 0 });
    set(page2, 32, kb_effect_mode_id(state.effect));
    set(page2, 80, u8::from(state.power));
    for (z, off) in [(0usize, 85usize), (1, 89), (2, 93)] {
        let c = state.zones[z];
        set(page2, off, c.r);
        set(page2, off + 1, c.g);
        set(page2, off + 2, c.b);
        set(page2, off - 1, u8::from(state.power));
    }
    let all = state.primary_color();
    set(page2, 81, all.r);
    set(page2, 82, all.g);
    set(page2, 83, all.b);
}

// ============ 测试 ============

#[cfg(test)]
mod tests {
    use super::*;

    fn tlv(tag: u16, payload: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&tag.to_le_bytes());
        v.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        v.extend_from_slice(payload);
        if payload.len() < 4 {
            v.resize(v.len() + (4 - payload.len()), 0);
        }
        v
    }

    #[test]
    fn 请求帧布局与原版一致() {
        let payload = [1u8, 9, 0, 0, 0, 0, 192];
        let req = build_method_request(4, &payload);
        assert_eq!(&req[0..16], &METHOD_GUID);
        assert_eq!(&req[16..20], &[0, 0, 0, 0]);
        assert_eq!(&req[20..24], b"_DSM");
        assert_eq!(&req[24..28], &4u32.to_le_bytes());
        assert_eq!(&req[28..30], &[0x04, 0x01]);
        assert_eq!(&req[30..34], &[0x02, 0x00, 0x00, 0x01]);
        assert_eq!(&req[34..34 + payload.len()], &payload);
        assert_eq!(req.len(), 0x420);
        assert_eq!(req[0x11f], 0, "超出载荷部分必须为零");
    }

    #[test]
    fn 响应_tlv解析_整数与字节数组() {
        let mut buf = vec![0u8; RESPONSE_SIZE];
        buf[8..12].copy_from_slice(&2u32.to_le_bytes());
        let mut body = Vec::new();
        body.extend_from_slice(&tlv(0, &42i32.to_le_bytes()));
        body.extend_from_slice(&tlv(2, &[10u8, 20, 30, 40, 50]));
        buf[12..12 + body.len()].copy_from_slice(&body);
        let resp = parse_method_response(&buf);
        assert_eq!(resp.integer, Some(42));
        assert_eq!(resp.data, vec![10, 20, 30, 40, 50]);
    }

    #[test]
    fn 响应_tlv解析_短载荷按4字节步进() {
        let mut buf = vec![0u8; RESPONSE_SIZE];
        buf[8..12].copy_from_slice(&2u32.to_le_bytes());
        let mut body = Vec::new();
        body.extend_from_slice(&tlv(2, &[7u8]));
        body.extend_from_slice(&tlv(2, &[8u8, 9]));
        buf[12..12 + body.len()].copy_from_slice(&body);
        let resp = parse_method_response(&buf);
        assert_eq!(resp.data, vec![7, 8, 9]);
    }

    #[test]
    fn app_settings读写请求布局() {
        let r = app_settings_read_request();
        assert_eq!(r, [0, 0, 0, 0, 0, 0, 0, 0x10, 0, 0, 0, 0]);
        let w = app_settings_write_request(288, &[1, 2, 3]);
        assert_eq!(&w[0..4], &1u32.to_le_bytes());
        assert_eq!(&w[4..6], &288u16.to_le_bytes());
        assert_eq!(&w[6..8], &3u16.to_le_bytes());
        assert_eq!(&w[8..11], &[1, 2, 3]);
        assert_eq!(w.len(), 0x1008);
        assert_eq!(settings_index(1, 36), 292);
    }

    #[test]
    fn 风扇遥测解析() {
        let mut buf = [0u8; 256];
        buf[2] = 0x0B;
        buf[3] = 0xB8; // CPU 3000 rpm
        buf[4] = 0x0C;
        buf[5] = 0x80; // GPU 3200 rpm
        buf[16] = 60;
        buf[18] = 56;
        buf[19] = 55;
        buf[21] = 62;
        let t = parse_fan_telemetry(&buf);
        assert_eq!(t.cpu_rpm, 3000);
        assert_eq!(t.gpu_rpm, 3200);
        assert_eq!(t.cpu_duty, 60);
        assert_eq!(t.cpu_temp_c, 56);
        assert_eq!(t.gpu_temp_c, 62);
    }

    #[test]
    fn 电池数据解析() {
        let mut buf = [0u8; 256];
        buf[6..8].copy_from_slice(&48000u16.to_le_bytes());
        buf[8..10].copy_from_slice(&60000u16.to_le_bytes());
        buf[4..6].copy_from_slice(&120u16.to_le_bytes());
        let p = parse_battery_wmi7(&buf);
        assert_eq!(p.full_capacity, 48000);
        assert_eq!(p.design_capacity, 60000);
        assert_eq!(p.cycle_count, 120);
    }

    #[test]
    fn 特性清单与电源模式位() {
        let mut page = [0u8; 256];
        page[0] = 0x01; // version 0x0100
        page[16] = 0x10; // TurboFan
        page[17] = 0x0F; // 四模式全支持
        page[18] = 0x01; // GPU switch
        page[20] = 0x09; // slow fan + simple gpu oc
        let f = parse_feature_list(&page);
        assert_eq!(f.version, 0x0100);
        assert!(f.turbo_fan);
        assert!(f.power_modes.iter().all(|&b| b));
        assert!(f.gpu_switch);
        assert!(f.slow_fan);
        assert!(f.simple_gpu_oc);
    }

    #[test]
    fn 电源模式wmi值含dtt与涡轮位() {
        assert_eq!(power_mode_wmi_value(PowerMode::Quiet, false, false), 0);
        assert_eq!(power_mode_wmi_value(PowerMode::PowerSaving, false, false), 1);
        assert_eq!(power_mode_wmi_value(PowerMode::Entertainment, false, false), 3);
        assert_eq!(power_mode_wmi_value(PowerMode::Performance, true, true), 2 | 0x40 | 0x80);
        assert_eq!(power_mode_wmi_value(PowerMode::Performance, false, false), 2);
    }

    #[test]
    fn flexicharger与gpu切换载荷() {
        let limit = ChargeLimit { enabled: true, start_pct: 60, stop_pct: 80 };
        let p = charge_limit_payload(&limit);
        assert_eq!(&p[0..4], &[31, 1, 60, 80]);
        let g = gpu_switch_payload(GpuMode::Discrete);
        assert_eq!(&g[0..2], &[22, 2]);
        let mut resp = [0u8; 16];
        resp[0] = 3;
        resp[1] = 0b1111;
        let st = parse_gpu_switch_response(&resp);
        assert_eq!(st.current, Some(GpuMode::MsHybrid));
        assert_eq!(st.mask, 0b1111);
    }

    #[test]
    fn 充电限值读取() {
        let mut buf = [0u8; 256];
        assert_eq!(parse_charge_limits_wmi17(&buf), None);
        buf[208] = 80;
        buf[209] = 60;
        let l = parse_charge_limits_wmi17(&buf).unwrap();
        assert!(l.enabled);
        assert_eq!((l.start_pct, l.stop_pct), (60, 80));
    }

    #[test]
    fn 风扇曲线载荷计算斜率() {
        let mut page4 = [0u8; 256];
        // CPU: T1=40, D1=20
        page4[22] = 40;
        page4[16] = 20;
        // GPU1: T1=40, D1=30
        page4[40] = 40;
        page4[34] = 30;
        let curve = FanCurve { t2: 60, d2: 50, t3: 80, d3: 90 };
        let (payload, new_page) = build_fan_curve_update(&page4, FanIndex::Cpu, &curve);
        assert_eq!(payload[2], 60);
        assert_eq!(payload[3], 128); // 50/100*255 ≈ 128
        assert_eq!(payload[4], 80);
        assert_eq!(payload[5], 230); // 90/100*255 ≈ 230
        // D2(50)-D1(20)=30, T2(60)-T1(40)=20 → 30/20*2.55*16 ≈ 61
        let r12 = u16::from_be_bytes([payload[14], payload[15]]);
        assert!((60..=62).contains(&r12), "r12={r12}");
        assert_eq!(new_page[17], 50);
        assert_eq!(new_page[23], 60);
        // GPU 风扇保留原曲线（页面中为 0）
        assert_eq!(curve_from_page4(&new_page, 1).d2, 0);
    }

    #[test]
    fn 键盘命令编码与原版一致() {
        assert_eq!(kb_brightness_value(1), 47);
        assert_eq!(kb_brightness_value(4), 191);
        assert_eq!(u32::from_le_bytes(kb_brightness_command(2)), 0xF400_005F);

        // kb_type 6：B<<16 | R<<8 | G；寄存器 240 左区
        let cmd = kb_zone_color_command(6, 0, RgbColor { r: 0x12, g: 0x34, b: 0x56 });
        assert_eq!(u32::from_le_bytes(cmd), (240 << 24) | 0x560000 | 0x1200 | 0x34);

        let on = BacklightState::default();
        let mask = u32::from_le_bytes(kb_power_command(&on));
        assert_eq!(mask & 0xFF00_0000, 0xE000_0000);
        assert_eq!(mask & 0x0007_0000, 0x0007_0000);

        let mut page2 = [0u8; 256];
        patch_kb_settings(&mut page2, &on);
        assert_eq!(page2[35], 3);
        assert_eq!(page2[80], 1);
        let parsed = parse_kb_state(&page2);
        assert!(parsed.power);
        assert_eq!(parsed.zones, on.zones);
        assert_eq!(parsed.effect, BacklightEffect::Static);
    }

    #[test]
    fn 键盘灯效编码() {
        assert_eq!(kb_effect_command(BacklightEffect::Static), None);
        assert_eq!(
            u32::from_le_bytes(kb_effect_command(BacklightEffect::Wave).unwrap()),
            0xB000_0000
        );
        assert_eq!(
            u32::from_le_bytes(kb_effect_command(BacklightEffect::Breathing).unwrap()),
            0x1002_A000
        );
    }
}
