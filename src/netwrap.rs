// 纯网络差值逻辑：不依赖任何 Windows / FFI 类型，便于 Linux 侧 harness 直测。

/// 一行接口计数：(dwIndex, in octets, out octets, link speed bps)。
pub type NetRow = (u32, u32, u32, u32);

/// 单帧合理性上限（字节）：链路速率 × dt/8 × 1.25 余量；不含下限，调用方补 1 MiB。
pub fn frame_cap(speed_bps: u64, dt_ms: u64) -> u64 {
    let frame = speed_bps.saturating_mul(dt_ms) / 1000 / 8;
    frame.saturating_mul(5) / 4
}

/// 单张网卡 u32 累计计数器一帧增量（字节）。
///
/// 两分支语义：
/// - `cur >= prev`：普通增量（普通减法）；超 cap 判复位/抖动，钳 0。
/// - `cur < prev`：按一次 2^32 环绕折算；折算值超 cap 判复位或跨两圈异常，钳 0。
///
/// 单帧跨两圈（计数器一帧内绕回 ≥2 次）不可检测：`wrapping_sub` 只能给出模 2^32 的小差值，
/// 一圈与两圈无法从单帧读数区分；该边界本轮不防护。
pub fn wrap_delta_u32(cur: u32, prev: u32, cap: u64) -> u64 {
    let d = cur.wrapping_sub(prev) as u64;
    if d > cap { 0 } else { d }
}

/// 逐帧聚合：rows = (dwIndex, in, out, speed)；prev = 上一帧行表。
/// 按 dwIndex 跨帧配对，逐卡用本卡链路速率经 `frame_cap` 算本行 cap，各自算增量后求和；
/// prev 里找不到的接口首帧不计增量。1 MiB/帧 下限在此兜底：dwSpeed 读成 0 或误报极小时，
/// 不让正常帧被逐卡 cap 误钳 0。返回 (delta_in, delta_out, 新 prev)。
pub fn net_aggregate(
    rows: &[NetRow],
    prev: &[NetRow],
    dt_ms: u64,
) -> (u64, u64, Vec<NetRow>) {
    let mut di = 0u64;
    let mut du = 0u64;
    for &(idx, cin, cout, speed) in rows {
        if let Some(&(_, pin, pout, _)) = prev.iter().find(|&&(i, _, _, _)| i == idx) {
            let cap = frame_cap(speed as u64, dt_ms).max(1 << 20);
            di += wrap_delta_u32(cin, pin, cap);
            du += wrap_delta_u32(cout, pout, cap);
        }
    }
    (di, du, rows.to_vec())
}
