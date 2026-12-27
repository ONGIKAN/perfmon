// 纯 DPI 缩放折算：不依赖任何 Windows / FFI 类型，便于 Linux 侧 harness 直测。

/// 把 Windows 报告的每英寸点数（DPI）折算成界面缩放系数。
///
/// `dpi == 0` 表示未知：调用方必须回退到 `system_scale()`（主显示器 DPI），本函数不承担
/// 该回退语义；此时函数本身按下限 0.75 返回，不能直接当有效值使用。
/// 输出按 [0.75, 3.0] 夹取，与 `system_scale()` 的既有口径一致。
pub fn dpi_scale(dpi: u32) -> f32 {
    (dpi as f32 / 96.0).clamp(0.75, 3.0)
}

/// 把 `WM_DPICHANGED` 建议矩形（`left/top/right/bottom`，均为 i32）折算成摆位要的
/// `(x, y, w, h)`。这是 `lParam` 解引用出的 `RECT` 字段，不是 16 位打包坐标，无需符号扩展。
/// 退化矩形（宽或高 ≤ 0）返回 `None`，调用方保留现有几何不动。
pub fn suggested_rect(
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Option<(i32, i32, i32, i32)> {
    let w = right - left;
    let h = bottom - top;
    if w <= 0 || h <= 0 {
        return None;
    }
    Some((left, top, w, h))
}
