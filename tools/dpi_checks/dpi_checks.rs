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

    println!("ALL DPI CHECKS PASSED");
}
