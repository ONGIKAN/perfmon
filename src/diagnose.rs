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
