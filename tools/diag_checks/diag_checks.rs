//! diag 纯函数校验（版本 / 感知状态 / 显示器 DPI / 间隔 / 构建目标文案）。
//!
//! 用 `include!` 引入仓库真实的 `src/diagnose.rs` 与 `src/dpi.rs`，不复制粘贴一份等价实现；
//! rustc 独立编译运行，不经过 cargo 的 Windows target 构建。
// 透传 include 的 dpi.rs 里 `suggested_rect` 在本 harness 不被调用，属跨文件附带函数，
// 不在这里复制/裁剪源码，故只对 harness 本地放行 dead_code。
#![allow(dead_code)]

mod dpi {
    include!("../../src/dpi.rs");
}
mod diagnose {
    include!("../../src/diagnose.rs");
}
use diagnose::{
    assemble_diag, assemble_diag_with_net, format_awareness, format_dpi, format_interval,
    format_target, format_version,
};

fn main() {
    // ① 版本：编译期版本串由 main.rs 传入；空串视为未知 → 不可用。
    assert_eq!(format_version("1.0.15"), "1.0.15");
    println!("format_version(\"1.0.15\") = {}", format_version("1.0.15"));
    assert_eq!(format_version(""), "不可用");
    println!("format_version(\"\") = 不可用 (空串未知哨兵，由调用方传入版本串)");

    // ③ 感知状态：None=查询失败；0/1/2=枚举；其他=未知。
    assert_eq!(format_awareness(None), "不可用");
    println!("awareness None = 不可用");
    assert_eq!(format_awareness(Some(0)), "未感知");
    println!("awareness Some(0) = 未感知");
    assert_eq!(format_awareness(Some(1)), "系统感知");
    println!("awareness Some(1) = 系统感知");
    assert_eq!(format_awareness(Some(2)), "每显示器感知");
    println!("awareness Some(2) = 每显示器感知");
    assert_eq!(format_awareness(Some(3)), "未知");
    println!("awareness Some(3) = 未知");

    // ④ 显示器 DPI：None / 0 不可用；否则 `{dpi} DPI · {pct}%`，pct 由 dpi_scale 折算取整。
    assert_eq!(format_dpi(None), "不可用");
    println!("dpi None = 不可用");
    assert_eq!(format_dpi(Some(0)), "不可用");
    println!("dpi Some(0) = 不可用");
    let d96 = format_dpi(Some(96));
    assert!(d96.contains("96 DPI"), "got {d96}");
    assert!(d96.contains("100%"), "got {d96}");
    println!("dpi Some(96) = {d96}");
    let d144 = format_dpi(Some(144));
    assert!(d144.contains("144 DPI"), "got {d144}");
    assert!(d144.contains("150%"), "got {d144}");
    println!("dpi Some(144) = {d144}");

    // ⑤ 刷新间隔当前值（来源不显示）。
    assert_eq!(format_interval(500), "500 ms");
    assert_eq!(format_interval(1000), "1000 ms");
    assert_eq!(format_interval(2000), "2000 ms");
    assert_eq!(format_interval(5000), "5000 ms");
    println!("interval 500/1000/2000/5000 ms = 500/1000/2000/5000 ms");

    // ② 构建目标：只验格式非空、含分隔符；不绑死具体架构/系统串（host 上是 linux 环境）。
    let t = format_target();
    assert!(!t.is_empty(), "target empty");
    assert!(t.contains(" · "), "got {t}");
    println!("target = {t}");

    // ---- assemble_diag 拼装（A1–A8） ----

    // A1 全可用：首行标识 + 五条逐项命中，构建行含 ` · `。
    let a1 = assemble_diag("1.0.16", Some(2), Some(144), 1000);
    assert!(a1.contains("PerfMon v1.0.16 诊断信息"), "got {a1}");
    assert!(a1.contains("版本：1.0.16"), "got {a1}");
    assert!(a1.contains("DPI 感知：每显示器感知"), "got {a1}");
    assert!(a1.contains("显示器 DPI：144 DPI · 150%"), "got {a1}");
    assert!(a1.contains("刷新间隔：1000 ms"), "got {a1}");
    assert!(a1.contains(" · "), "got {a1}");
    println!("A1 full available:\n{a1}");

    // A2 全不可用：版本/感知/DPI 三行原样「不可用」，不出现伪造感知名或 DPI 数值。
    let a2 = assemble_diag("", None, None, 1000);
    assert!(a2.contains("版本：不可用"), "got {a2}");
    assert!(a2.contains("DPI 感知：不可用"), "got {a2}");
    assert!(a2.contains("显示器 DPI：不可用"), "got {a2}");
    assert!(!a2.contains("每显示器感知"), "got {a2}");
    assert!(!a2.contains(" DPI · "), "got {a2}");
    println!("A2 unavailable:\n{a2}");

    // A3 未感知 + 96 DPI + 500 ms。
    let a3 = assemble_diag("1.0.16", Some(0), Some(96), 500);
    assert!(a3.contains("未感知"), "got {a3}");
    assert!(a3.contains("96 DPI · 100%"), "got {a3}");
    assert!(a3.contains("500 ms"), "got {a3}");
    println!("A3:\n{a3}");

    // A4 系统感知；dpi Some(0) 走不可用分支；间隔 2000 ms。
    let a4 = assemble_diag("1.0.16", Some(1), Some(0), 2000);
    assert!(a4.contains("系统感知"), "got {a4}");
    assert!(a4.contains("显示器 DPI：不可用"), "got {a4}");
    assert!(a4.contains("2000 ms"), "got {a4}");
    println!("A4:\n{a4}");

    // A5 换行结构：总行数 6（首行 + 5 行），分隔为 \r\n，无孤立 LF。
    for (label, text) in [("A1", &a1), ("A2", &a2)] {
        let n_lines = text.split("\r\n").count();
        assert_eq!(n_lines, 6, "{label} lines={n_lines}");
        assert_eq!(text.matches("\r\n").count(), 5, "{label} crlf count");
        assert!(!text.replace("\r\n", "").contains('\n'), "{label} lone LF");
        println!("{label} lines=6, crlf=5, no lone LF");
    }

    // A6 结尾无尾随空白：不以 CR/LF/空格结尾；A1 末行以间隔值收尾。
    for (label, text) in [("A1", &a1), ("A2", &a2)] {
        assert!(!text.ends_with("\r"), "{label} trailing CR");
        assert!(!text.ends_with("\n"), "{label} trailing LF");
        assert!(!text.ends_with(' '), "{label} trailing space");
    }
    assert!(a1.ends_with("1000 ms"), "got {a1}");
    println!("A6 no trailing whitespace");

    // A7 未知枚举 Some(3)：感知行含「未知」。
    let a7 = assemble_diag("1.0.16", Some(3), None, 1000);
    assert!(a7.contains("未知"), "got {a7}");
    println!("A7 unknown awareness:\n{a7}");

    // A8 版本串非空：首行版本号与输入一致（format_version 既有两条断言保留在上文）。
    let a8 = assemble_diag("1.0.16", None, None, 1000);
    assert!(a8.contains("PerfMon v1.0.16 诊断信息"), "got {a8}");
    println!("A8 version header matches input");

    // ---- assemble_diag_with_net：网络不可信条件行 ----

    // net=false：逐字节等于 assemble_diag 四参结果（CR-LF 与末行无空行口径一致）。
    let base = assemble_diag("1.0.16", Some(2), Some(144), 1000);
    let off = assemble_diag_with_net("1.0.16", Some(2), Some(144), 1000, false);
    assert_eq!(off, base, "net=false 逐字节等于 base");
    assert_eq!(base.split("\r\n").count(), 6, "base 仍 6 行");
    assert!(!off.ends_with("\r"), "off trailing CR");
    assert!(!off.ends_with("\n"), "off trailing LF");

    // net=true：末尾追加一条网络不可信行；首行标识不变，行数 6 → 7，末行不带尾随换行。
    let net_line = "网络速率：不可信（有网卡连续 3 帧超出链路速率上限，已按实测放行）";
    let on = assemble_diag_with_net("1.0.16", Some(2), Some(144), 1000, true);
    assert_eq!(on, format!("{base}\r\n{net_line}"), "net=true 追加条件行");
    assert!(on.starts_with("PerfMon v1.0.16 诊断信息"), "got {on}");
    assert_eq!(on.split("\r\n").count(), 7, "on 7 行");
    assert_eq!(on.matches("\r\n").count(), 6, "on 6 个 CR-LF");
    assert!(!on.ends_with("\r"), "on trailing CR");
    assert!(!on.ends_with("\n"), "on trailing LF");
    println!("assemble_diag_with_net on:\n{on}");

    println!("ALL DIAG CHECKS PASSED");
}
