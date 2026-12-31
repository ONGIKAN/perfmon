// 诊断信息格式化：吃原始值、吐界面文案；不依赖任何 Windows / FFI 类型，便于 host harness 直测。

/// ① 程序版本：吃编译期版本串（main.rs 用 `env!("CARGO_PKG_VERSION")` 传入）。
/// 空串视为未知，界面显示「不可用」；函数本身不读环境变量。
pub fn format_version(v: &str) -> String {
    if v.is_empty() {
        "不可用".into()
    } else {
        v.into()
    }
}

/// ③ 进程 DPI 感知状态：`None`=查询失败；0/1/2=枚举；其他=未知。
///
/// 注意：枚举 2 在 API 层无法区分 Per-Monitor V1 / V2，文案不写 V2 前缀。
pub fn format_awareness(a: Option<u32>) -> &'static str {
    match a {
        None => "不可用",
        Some(0) => "未感知",
        Some(1) => "系统感知",
        Some(2) => "每显示器感知",
        Some(_) => "未知",
    }
}

/// ④ 窗口所在显示器 DPI：`None` / `0` 视为不可用；缩放百分比由 `crate::dpi::dpi_scale`
/// 折算后四舍五入取整。
pub fn format_dpi(dpi: Option<u32>) -> String {
    match dpi {
        None | Some(0) => "不可用".to_string(),
        Some(d) => {
            let pct = (crate::dpi::dpi_scale(d) * 100.0).round() as u32;
            format!("{d} DPI · {pct}%")
        }
    }
}

/// ⑤ 刷新间隔当前值（来源本轮不显示）。
pub fn format_interval(ms: u32) -> String {
    format!("{ms} ms")
}

/// ② 构建目标：标准库 `consts` 的架构 / 系统拼接，**不是完整三元组**，文案如实标注。
pub fn format_target() -> String {
    format!(
        "{} · {}（架构/系统，非完整三元组）",
        std::env::consts::ARCH,
        std::env::consts::OS
    )
}

/// 把五条诊断项拼成可粘贴的纯文本（CR-LF 分行，末行不带尾随换行）。
///
/// 纯函数：不碰 FFI、不读命令行参数、不读时钟；构建行仍由 `format_target()` 出。
/// 复用既有五个 formatter，不重复造格式化逻辑。
pub fn assemble_diag(
    version: &str,
    awareness: Option<u32>,
    dpi: Option<u32>,
    interval_ms: u32,
) -> String {
    let rows = [
        format!("版本：{}", format_version(version)),
        format!("构建：{}", format_target()),
        format!("DPI 感知：{}", format_awareness(awareness)),
        format!("显示器 DPI：{}", format_dpi(dpi)),
        format!("刷新间隔：{}", format_interval(interval_ms)),
    ];
    let header = format!("PerfMon v{version} 诊断信息");
    std::iter::once(header).chain(rows).collect::<Vec<_>>().join("\r\n")
}

/// 带网络不可信痕迹的诊断文本。
///
/// `net_unreliable == false` 时逐字节等于 `assemble_diag` 的四参结果；为 `true` 时在末尾追加
/// 一行「网络速率：不可信…」，仍不带尾随换行。
pub fn assemble_diag_with_net(
    version: &str,
    awareness: Option<u32>,
    dpi: Option<u32>,
    interval_ms: u32,
    net_unreliable: bool,
) -> String {
    let mut base = assemble_diag(version, awareness, dpi, interval_ms);
    if net_unreliable {
        base.push_str("\r\n网络速率：不可信（有网卡连续 3 帧超出链路速率上限，已按实测放行）");
    }
    base
}

/// 完整模式网络区段条件提示行（主界面全宽单行）。
///
/// `net_unreliable == false` → `None`：不画该行、不占高度；`true` → 固定静态文案。
/// 纯函数：不碰 FFI / 全局状态 / 时钟，输出 `'static` 常量串。
pub fn net_unreliable_line(net_unreliable: bool) -> Option<&'static str> {
    if net_unreliable {
        Some("速率不可信：已按实测计")
    } else {
        None
    }
}

/// 紧凑行 value 模板 `↓ {}   ↑ {}` 里的固定字符数：`↓` + 前导空格 + 3 个间隔空格 + `↑` +
/// 尾空格，共 7 个字符。与 `ui.rs` `compact_body` 的 `format!` 模板绑死；harness 有对应断言。
pub const NET_CELL_FIXED_CHARS: usize = 7;

/// 紧凑模式网络行 value 尾缀；按字符预算决定放不放得下。
///
/// - `false` → `""`：不改变既有拼接。
/// - `true` 且 `down.chars() + NET_CELL_FIXED_CHARS + up.chars() + suffix.chars() <= budget_chars`
///   → `" · 不可信"`；装不下返回 `""`：宁可不出标记，也不让 `DT_END_ELLIPSIS` 省略号把标记吃掉。
///
/// 只对调用方已格式化好的 `down_text` / `up_text` 数字符数，不重新格式化、不堆分配。
pub fn compact_suffix(
    net_unreliable: bool,
    down_text: &str,
    up_text: &str,
    budget_chars: usize,
) -> &'static str {
    const SUFFIX: &str = " · 不可信";
    if !net_unreliable {
        return "";
    }
    let used = down_text.chars().count() + NET_CELL_FIXED_CHARS + up_text.chars().count() + SUFFIX.chars().count();
    if used <= budget_chars {
        SUFFIX
    } else {
        ""
    }
}
