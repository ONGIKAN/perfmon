// 纯 DPI 缩放折算：不依赖任何 Windows / FFI 类型，便于 Linux 侧 harness 直测。

/// 把 Windows 报告的每英寸点数（DPI）折算成界面缩放系数。
///
/// `dpi == 0` 表示未知：调用方必须回退到 `system_scale()`（主显示器 DPI），本函数不承担
/// 该回退语义；此时函数本身按下限 0.75 返回，不能直接当有效值使用。
/// 输出按 [0.75, 3.0] 夹取，与 `system_scale()` 的既有口径一致。
pub fn dpi_scale(dpi: u32) -> f32 {
    (dpi as f32 / 96.0).clamp(0.75, 3.0)
}
