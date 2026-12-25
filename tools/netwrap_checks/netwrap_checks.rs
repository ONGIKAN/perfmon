//! netwrap 纯函数校验（E1–E10）。
//!
//! 用 `include!` 引入仓库真实的 `src/netwrap.rs`，不复制粘贴一份等价实现；
//! rustc 独立编译运行，不经过 cargo 的 Windows target 构建。
//! dt=1000ms；1 Gbps 卡逐卡 cap = 156,250,000 字节/帧，100 Mbps 卡 = 15,625,000 字节/帧。

include!("../../src/netwrap.rs");

const CAP_1G: u64 = 156_250_000; // 1 Gbps × 1s × 1.25（纯函数 cap，不含 1 MiB 下限）

fn main() {
    // E1 正常增量：cur ≥ prev，普通减法
    let e1 = wrap_delta_u32(1_010_000, 1_000_000, CAP_1G);
    assert_eq!(e1, 10_000, "E1 normal");
    println!("E1 normal increment: {e1}");

    // E2 单卡跨 2^32 一帧：cur < prev，环绕折算 1,296，未超 cap → 保留
    let e2 = wrap_delta_u32(1_000, 4_294_967_000, CAP_1G);
    assert_eq!(e2, 1_296, "E2 wrap once");
    println!("E2 one-wrap delta: {e2}");

    // E3 复位/抖动（cur < prev）：折算值 294,967,796 > cap → 钳 0，不喷峰值
    let e3 = wrap_delta_u32(500, 4_000_000_000, CAP_1G);
    assert_eq!(e3, 0, "E3 reset over-cap: got {e3}");
    println!("E3 reset over-cap clamped: {e3}");

    // E4 N4-2 大跳变（cur ≥ prev）：增量 4,294,966,295 > cap → 钳 0
    let e4 = wrap_delta_u32(4_294_967_295, 1_000, CAP_1G);
    assert_eq!(e4, 0, "E4 spike over-cap: got {e4}");
    println!("E4 spike over-cap clamped: {e4}");

    // E5 已知边界：单帧跨两圈不可检测（wrapping_sub 只给模 2^32 小差值 400，< cap 无法识别）
    // 仅记录现状行为，不做防护；不纳入通过断言。
    let e5 = wrap_delta_u32(500, 100, CAP_1G);
    println!("E5 two-wrap unknown boundary: delta={e5} (expected 400, not protected)");

    // E6 聚合层：正常帧逐卡求和，首帧无 prev 不计增量；两卡均 1 Gbps
    let rows6 = vec![
        (1u32, 1_010_000u32, 503_000u32, 1_000_000_000u32),
        (2u32, 1_000u32, 200_000u32, 1_000_000_000u32),
    ];
    let prev6 = vec![
        (1u32, 1_000_000u32, 500_000u32, 1_000_000_000u32),
        (2u32, 4_294_967_000u32, 200_000u32, 1_000_000_000u32),
    ];
    let (di6, du6, _) = net_aggregate(&rows6, &prev6, 1000);
    assert_eq!(di6, 11_296, "E6 aggregate in: {di6}");
    assert_eq!(du6, 3_000, "E6 aggregate out: {du6}");
    println!("E6 aggregate in={di6} out={du6}");

    // E7 逐卡 cap 生效：1 Gbps 卡 + 100 Mbps 卡同帧。
    // 慢卡（100 Mbps）一帧跳 200,000,000 字节 > 本卡 cap 15,625,000 → 钳 0；
    // 快卡（1 Gbps）同帧 100,000,000 字节 < 本卡 cap 156,250,000 → 仍放行（收紧慢卡不误伤快卡）。
    let rows7 = vec![
        (1u32, 101_000_000u32, 0u32, 1_000_000_000u32), // 快卡：delta 100,000,000
        (2u32, 201_000_000u32, 0u32, 100_000_000u32),   // 慢卡：delta 200,000,000 → 钳 0
    ];
    let prev7 = vec![
        (1u32, 1_000_000u32, 0u32, 1_000_000_000u32),
        (2u32, 1_000_000u32, 0u32, 100_000_000u32),
    ];
    let (di7, du7, _) = net_aggregate(&rows7, &prev7, 1000);
    assert_eq!(di7, 100_000_000, "E7 fast card released, slow card clamped: di={di7}");
    assert_eq!(du7, 0, "E7 out: {du7}");
    println!("E7 fast released / slow clamped: di={di7} du={du7}");

    // E8 下限兜底：speed 读成 0 的卡，10,000 字节增量 < 1 MiB 下限，不被零 cap 误钳 0。
    // （聚合侧 1 MiB 下限由 E8 覆盖；纯函数 frame_cap 本身不含下限，见 E10。）
    let rows8 = vec![(1u32, 1_010_000u32, 0u32, 0u32)];
    let prev8 = vec![(1u32, 1_000_000u32, 0u32, 0u32)];
    let (di8, _, _) = net_aggregate(&rows8, &prev8, 1000);
    assert_eq!(di8, 10_000, "E8 zero-speed floor: di={di8}");
    println!("E8 zero-speed floor kept: di={di8}");

    // E9 慢卡不得借用快卡的宽松额度：100 Mbps 卡 A + 2.5 Gbps 卡 B 同帧。
    // 卡 A 本卡 cap = 15,625,000；喂 150,000,000 字节增量（超过 A 自己上限，但低于 B 的 390,625,000）→ 钳 0。
    // 卡 B 本卡 cap = 390,625,000；正常增量 100,000,000 < 上限 → 照常计入。
    let cap_a = frame_cap(100_000_000, 1000);
    let cap_b = frame_cap(2_500_000_000, 1000);
    assert_eq!(cap_a, 15_625_000, "E9 cap A: {cap_a}");
    assert_eq!(cap_b, 390_625_000, "E9 cap B: {cap_b}");
    let rows9 = vec![
        (1u32, 151_000_000u32, 0u32, 100_000_000u32),  // 卡 A：delta 150,000,000 → 钳 0
        (2u32, 102_000_000u32, 0u32, 2_500_000_000u32), // 卡 B：delta 100,000,000 → 放行
    ];
    let prev9 = vec![
        (1u32, 1_000_000u32, 0u32, 100_000_000u32),
        (2u32, 2_000_000u32, 0u32, 2_500_000_000u32),
    ];
    let (di9, du9, _) = net_aggregate(&rows9, &prev9, 1000);
    assert_eq!(di9, 100_000_000, "E9 slow card clamped, fast card counted: di={di9}");
    assert_eq!(du9, 0, "E9 out: {du9}");
    println!("E9 slow clamped / fast counted: di={di9} du={du9}");

    // E10 frame_cap 纯函数不含下限：speed = 0 时返回 0；
    // 聚合侧 1 MiB 下限对 10,000 字节增量的兜底已由 E8 覆盖，此处不重复造。
    let cap_zero = frame_cap(0, 1000);
    assert_eq!(cap_zero, 0, "E10 frame_cap zero-speed: {cap_zero}");
    println!("E10 frame_cap(0) no floor: {cap_zero}");

    println!("ALL NETWRAP CHECKS PASSED");
}
