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
use diagnose::{format_awareness, format_dpi, format_interval, format_target, format_version};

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

    println!("ALL DIAG CHECKS PASSED");
}
