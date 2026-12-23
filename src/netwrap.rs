// 纯网络差值逻辑：不依赖任何 Windows / FFI 类型，便于 Linux 侧 harness 直测。

/// 一行接口计数：(dwIndex, in octets, out octets)。
pub type NetRow = (u32, u32, u32);

/// 单张网卡 u32 累计计数器一帧增量（字节）。
/// cur < prev 时按一次 2^32 环绕折算；超过 cap 视为复位/抖动，钳 0。
pub fn wrap_delta_u32(cur: u32, prev: u32, cap: u64) -> u64 {
    let d = cur.wrapping_sub(prev) as u64;
    if d > cap { 0 } else { d }
}

/// 逐帧聚合：rows = (dwIndex, in, out)；prev = 上一帧行表。
/// 按 dwIndex 跨帧配对，逐卡算增量后求和；prev 里找不到的接口首帧不计增量。
/// 返回 (delta_in, delta_out, 新 prev)。
pub fn net_aggregate(
    rows: &[NetRow],
    prev: &[NetRow],
    cap: u64,
) -> (u64, u64, Vec<NetRow>) {
    let mut di = 0u64;
    let mut du = 0u64;
    for &(idx, cin, cout) in rows {
        if let Some(&(_, pin, pout)) = prev.iter().find(|&&(i, _, _)| i == idx) {
            di += wrap_delta_u32(cin, pin, cap);
            du += wrap_delta_u32(cout, pout, cap);
        }
    }
    (di, du, rows.to_vec())
}
