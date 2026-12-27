//! dpi 纯函数校验（`dpi_scale` 折算与上下限夹取）。
//!
//! 用 `include!` 引入仓库真实的 `src/dpi.rs`，不复制粘贴一份等价实现；
//! rustc 独立编译运行，不经过 cargo 的 Windows target 构建。

include!("../../src/dpi.rs");

fn main() {
    // 标准档位：96 DPI = 100% 缩放
    assert_eq!(dpi_scale(96), 1.0);
    println!("dpi_scale(96) = 1.0");

    assert_eq!(dpi_scale(120), 1.25);
    println!("dpi_scale(120) = 1.25");

    assert_eq!(dpi_scale(144), 1.5);
    println!("dpi_scale(144) = 1.5");

    assert_eq!(dpi_scale(192), 2.0);
    println!("dpi_scale(192) = 2.0");

    assert_eq!(dpi_scale(288), 3.0);
    println!("dpi_scale(288) = 3.0");

    // 低于下限 72 DPI → 夹到 0.75
    assert_eq!(dpi_scale(72), 0.75);
    println!("dpi_scale(72) = 0.75 (lower clamp)");

    // 高于上限 960 DPI（96*10）→ 夹到 3.0
    assert_eq!(dpi_scale(96 * 10), 3.0);
    println!("dpi_scale(960) = 3.0 (upper clamp)");

    // dpi == 0 是未知哨兵：函数本身按下限 0.75 返回；不能直接当有效值使用，
    // 由调用方回退到 system_scale()。
    assert_eq!(dpi_scale(0), 0.75);
    println!("dpi_scale(0) = 0.75 (0 是未知哨兵，由调用方回退，函数本身返回 0.75)");

    // R1 常规正坐标：(left, top, right, bottom) -> (x, y, w, h)
    assert_eq!(
        suggested_rect(100, 50, 460, 300),
        Some((100, 50, 360, 250))
    );
    println!("R1 regular rect: {:?}", suggested_rect(100, 50, 460, 300));

    // R2 负坐标按 i32 原样保留，不做 16 位扩展
    assert_eq!(
        suggested_rect(-200, -100, 160, 200),
        Some((-200, -100, 360, 300))
    );
    println!("R2 negative coords: {:?}", suggested_rect(-200, -100, 160, 200));

    // R3 right == left，宽 0 → None
    assert_eq!(suggested_rect(100, 50, 100, 300), None);
    println!("R3 zero width: None");

    // R4 bottom == top，高 0 → None
    assert_eq!(suggested_rect(100, 50, 460, 50), None);
    println!("R4 zero height: None");

    // R5 right < left → None
    assert_eq!(suggested_rect(460, 50, 100, 300), None);
    println!("R5 reversed width: None");

    // R6 bottom < top → None
    assert_eq!(suggested_rect(100, 300, 460, 50), None);
    println!("R6 reversed height: None");

    // R7 高 0 退化 → None
    assert_eq!(suggested_rect(0, 0, 100, 0), None);
    println!("R7 degenerate height: None");

    // R8 i32 极端负坐标不截断
    assert_eq!(
        suggested_rect(-2_000_000_000, -2_000_000_000, -1_999_999_000, -1_999_999_000),
        Some((-2_000_000_000, -2_000_000_000, 1000, 1000))
    );
    println!(
        "R8 extreme negative: {:?}",
        suggested_rect(-2_000_000_000, -2_000_000_000, -1_999_999_000, -1_999_999_000)
    );

    // R9 越过 ±32767 边界仍合法（RECT 字段为 i32，无 16 位限制）
    assert_eq!(
        suggested_rect(32767, 32767, 65535, 65535),
        Some((32767, 32767, 32768, 32768))
    );
    println!("R9 beyond 32767: {:?}", suggested_rect(32767, 32767, 65535, 65535));

    // R10 i32 极值相减溢出 → checked_sub 返回 None（不依赖回绕后恰好为负）
    assert_eq!(suggested_rect(i32::MIN, 0, i32::MAX, 10), None);
    println!("R10 overflow width: None");

    // R11 高度方向溢出同样为 None
    assert_eq!(suggested_rect(0, i32::MIN, 10, i32::MAX), None);
    println!("R11 overflow height: None");

    println!("ALL DPI CHECKS PASSED");
}
