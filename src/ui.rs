//! GDI + layered-window renderer. A 32bpp top-down DIB is drawn once per sample,
//! then its alpha channel is rebuilt and premultiplied before UpdateLayeredWindow.
//! No per-frame compositor work, no animation loop, no GPU context.
#![allow(dead_code)]

use crate::diagnose::{compact_suffix, net_unreliable_line};
use crate::metrics::{fmt_bytes, fmt_rate, fmt_uptime, Metrics, HISTORY};
use crate::winapi::*;
use std::ffi::c_void;

const BG: COLORREF = rgb(19, 21, 28);
const PANEL: COLORREF = rgb(26, 29, 38);
const GRID: COLORREF = rgb(46, 51, 64);
const TITLE: COLORREF = rgb(126, 139, 165);
const TEXT: COLORREF = rgb(232, 237, 246);
const SUB: COLORREF = rgb(148, 159, 180);
const DIM: COLORREF = rgb(104, 114, 134);
const C_CPU: COLORREF = rgb(88, 198, 250);
const C_MEM: COLORREF = rgb(172, 134, 250);
const C_GPU: COLORREF = rgb(88, 216, 160);
const C_DISK: COLORREF = rgb(248, 188, 94);
const C_DOWN: COLORREF = rgb(96, 174, 255);
const C_UP: COLORREF = rgb(250, 124, 114);
const C_WARN: COLORREF = rgb(250, 94, 94);
const BORDER: COLORREF = rgb(66, 74, 92);
const ALPHA: u8 = 238;

const F_TITLE: usize = 0;
const F_SMALL: usize = 1;
const F_MID: usize = 2;
const F_BIG: usize = 3;
const F_TINY: usize = 4;

#[derive(Clone)]
pub struct ViewOptions {
    pub compact: bool,
    pub gpu: bool,
    pub disk_io: bool,
    pub interval_ms: u32,
    pub topmost: bool,
    pub autostart: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        ViewOptions {
            compact: false,
            gpu: true,
            disk_io: true,
            interval_ms: 1000,
            topmost: true,
            autostart: false,
        }
    }
}

fn font(px: i32, bold: bool, face: &str) -> HFONT {
    unsafe {
        let mut lf: LOGFONTW = z();
        lf.lfHeight = -px;
        lf.lfWeight = if bold { FW_BOLD } else { FW_NORMAL };
        lf.lfCharSet = DEFAULT_CHARSET;
        lf.lfOutPrecision = OUT_TT_PRECIS;
        lf.lfClipPrecision = CLIP_DEFAULT_PRECIS;
        lf.lfQuality = ANTIALIASED_QUALITY;
        lf.lfPitchAndFamily = DEFAULT_PITCH | FF_DONTCARE;
        let w = wide(face);
        for (i, &c) in w.iter().take(31).enumerate() {
            lf.lfFaceName[i] = c;
        }
        CreateFontIndirectW(&lf)
    }
}

/// Horizontal span of a rounded rectangle for one scanline. Computed once per row
/// instead of once per pixel - keeps the 1 Hz repaint essentially free.
fn row_span(y: i32, w: i32, h: i32, r: i32) -> Option<(i32, i32)> {
    if y < 0 || y >= h || r <= 0 {
        return None;
    }
    let dy = if y < r {
        r - y
    } else if y > h - 1 - r {
        y - (h - 1 - r)
    } else {
        0
    };
    if dy > r {
        return None;
    }
    let max_dx = ((r * r - dy * dy).max(0) as f64).sqrt().floor() as i32;
    let lo = (r - max_dx).max(0);
    let hi = (w - 1 - r + max_dx).min(w - 1);
    if lo > hi { None } else { Some((lo, hi)) }
}

fn heat(v: f32) -> COLORREF {
    if v >= 85.0 {
        C_WARN
    } else if v >= 60.0 {
        C_DISK
    } else {
        C_CPU
    }
}

/// 磁盘占用百分比，钳制在 0..=100（used>total 的配额 / 卷影副本等边缘情况）。
fn disk_pct(used: u64, total: u64) -> f32 {
    if total > 0 {
        (used as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// 磁盘 I/O 段标题三态：用户手动关闭 / 开启但无权限 / 开启且正常。纯判断，供 Linux harness 直测。
enum DiskIoHead {
    Closed,
    NoPermission,
    Ready,
}

fn disk_io_head(enabled: bool, ok: bool) -> DiskIoHead {
    match (enabled, ok) {
        (false, _) => DiskIoHead::Closed,
        (true, false) => DiskIoHead::NoPermission,
        (true, true) => DiskIoHead::Ready,
    }
}

/// 按字符截断到 n 个字符，且不切断末尾字形的重音：
/// 长度 ≤ n 时原样返回；截断后若被切掉的首字符是组合附加符号（U+0300–U+036F），
/// 说明末尾字形被切半，先剥尾部附加符号再剥所属基字，避免「有基字没重音」或「孤立重音」。
/// emoji / ZWJ 复杂序列不在本轮处理。
fn truncate_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut out: String = s.chars().take(n).collect();
    if let Some(next) = s.chars().nth(n) {
        if (0x0300..=0x036F).contains(&(next as u32)) {
            // 末尾字形被切半：先剥尾部组合附加符号，再剥所属基字。
            while let Some(ch) = out.chars().next_back() {
                if (0x0300..=0x036F).contains(&(ch as u32)) {
                    out.pop();
                } else {
                    break;
                }
            }
            out.pop();
        }
    }
    out
}

/// 显存 / 功耗失败哨兵映射：调用未成功时展示 n/a，不用零值顶替，沿用温度等 extra() 同款口径。
fn mem_bytes(ok: bool, v: u64) -> String {
    if ok { fmt_bytes(v) } else { "n/a".to_string() }
}

fn power_str(ok: bool, v: f32) -> String {
    if ok { format!("{:.0} W", v) } else { "n/a".to_string() }
}

/// 占用率百分比失败哨兵映射：调用未成功时展示 n/a，不用零值顶替，沿用 mem_bytes / power_str 同款口径。
fn util_pct(ok: bool, v: i32) -> String {
    if ok { format!("{}%", v) } else { "n/a".to_string() }
}

pub struct Render {
    pub w: i32,
    pub h_max: i32,
    pub scale: f32,
    screen_dc: HDC,
    mem_dc: HDC,
    dib: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u8,
    fonts: [HFONT; 5],
    brushes: Vec<(COLORREF, HBRUSH)>,
    pub last_h: i32,
    y: i32,
    pad: i32,
    cw: i32,
    /// 完整模式条件行缓存：只在 `m.net_unreliable` 翻转沿重算，稳定态复用静态串。
    net_line: Option<&'static str>,
}

impl Render {
    pub fn new(scale: f32) -> Option<Self> {
        unsafe {
            let w = (360.0 * scale).round() as i32;
            let h_max = (1000.0 * scale).round() as i32;
            let screen_dc = GetDC(NULL as HWND);
            if screen_dc.is_null() {
                return None;
            }
            let mut hdr: BITMAPINFOHEADER = z();
            hdr.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as DWORD;
            hdr.biWidth = w;
            hdr.biHeight = -h_max; // top-down
            hdr.biPlanes = 1;
            hdr.biBitCount = 32;
            hdr.biCompression = BI_RGB;
            let bmi = BITMAPINFO {
                bmiHeader: hdr,
                bmiColors: [0; 3],
            };
            let mut raw: *mut c_void = NULL;
            let dib = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut raw, NULL, 0);
            if dib.is_null() || raw.is_null() {
                ReleaseDC(NULL as HWND, screen_dc);
                return None;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            let old_bmp = SelectObject(mem_dc, dib);
            let px = |p: f32| (p * scale).round() as i32;
            Some(Render {
                w,
                h_max,
                scale,
                screen_dc,
                mem_dc,
                dib,
                old_bmp,
                bits: raw as *mut u8,
                fonts: [
                    font(px(11.0), true, "Microsoft YaHei UI"),
                    font(px(11.0), false, "Microsoft YaHei UI"),
                    font(px(13.0), false, "Microsoft YaHei UI"),
                    font(px(21.0), true, "Segoe UI"),
                    font(px(9.5), false, "Microsoft YaHei UI"),
                ],
                brushes: Vec::with_capacity(16),
                last_h: 0,
                y: 0,
                pad: px(14.0),
                cw: w - px(28.0),
                net_line: None,
            })
        }
    }

    fn brush(&mut self, c: COLORREF) -> HBRUSH {
        if let Some((_, h)) = self.brushes.iter().find(|(x, _)| *x == c) {
            return *h;
        }
        let h = unsafe { CreateSolidBrush(c) };
        self.brushes.push((c, h));
        h
    }

    fn px(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }

    /// 紧凑模式 value 列可容纳的字符数（估算阈值，非精确像素）。
    ///
    /// 字符宽度按 `px(9.5)` 粗估（F_MID 13px 字号下混合中英文的平均 advance）；
    /// 字符宽度为估算、真机未验。四档 DPI 实算预算（`col = cw − px(50)`，`per = px(9.5)`）：
    /// 96 DPI 100% → col 282 / per 10 → 28；120 DPI 125% → 352 / 12 → 29；
    /// 144 DPI 150% → 423 / 14 → 30；192 DPI 200% → 564 / 19 → 29。
    /// 只用于「后缀装不下就返回空串」的兜底，不参与精确排版。
    fn compact_budget_chars(&self) -> usize {
        let col = self.cw - self.px(50.0);
        let per = self.px(9.5).max(1) as usize;
        (col.max(0) as usize) / per
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: COLORREF) {
        if w <= 0 || h <= 0 {
            return;
        }
        let b = self.brush(c);
        unsafe {
            let r = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            FillRect(self.mem_dc, &r, b);
        }
    }

    // GDI 文本绘制辅助函数既有签名参数较多；补丁版不做参数打包重构，仅此函数局部放行。
    #[allow(clippy::too_many_arguments)]
    fn text(&self, x: i32, y: i32, w: i32, h: i32, s: &str, fi: usize, c: COLORREF, right: bool) {
        unsafe {
            let old = SelectObject(self.mem_dc, self.fonts[fi]);
            SetBkMode(self.mem_dc, TRANSPARENT);
            SetTextColor(self.mem_dc, c);
            let ws = wide(s);
            let mut r = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            let mut fmt = DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER | DT_END_ELLIPSIS;
            if right {
                fmt |= DT_RIGHT;
            } else {
                fmt |= DT_LEFT;
            }
            DrawTextW(self.mem_dc, ws.as_ptr(), -1, &mut r, fmt);
            SelectObject(self.mem_dc, old);
        }
    }

    fn section(&mut self, title: &str, right: &str) {
        let h = self.px(20.0);
        self.text(self.pad, self.y, self.cw / 2, h, title, F_TITLE, TITLE, false);
        if !right.is_empty() {
            self.text(
                self.pad + self.cw / 2,
                self.y,
                self.cw / 2,
                h,
                right,
                F_TINY,
                DIM,
                true,
            );
        }
        self.y += h;
    }

    fn big_value(&mut self, value: &str, note: &str, c: COLORREF) {
        let h = self.px(28.0);
        self.text(self.pad, self.y, self.cw * 2 / 3, h, value, F_BIG, c, false);
        self.text(
            self.pad + self.cw / 2,
            self.y,
            self.cw / 2,
            h,
            note,
            F_SMALL,
            SUB,
            true,
        );
        self.y += h;
    }

    fn bar(&mut self, pct: f32, c: COLORREF) {
        let h = self.px(7.0);
        self.rect(self.pad, self.y, self.cw, h, GRID);
        let fill = ((self.cw as f32) * pct.clamp(0.0, 100.0) / 100.0) as i32;
        self.rect(self.pad, self.y, fill, h, c);
        self.y += h + self.px(5.0);
    }

    fn kv(&mut self, left: &str, right: &str) {
        let h = self.px(18.0);
        self.text(self.pad, self.y, self.cw * 2 / 3, h, left, F_SMALL, SUB, false);
        if !right.is_empty() {
            self.text(
                self.pad + self.cw / 3,
                self.y,
                self.cw * 2 / 3,
                h,
                right,
                F_SMALL,
                SUB,
                true,
            );
        }
        self.y += h;
    }

    fn separator(&mut self) {
        self.rect(self.pad, self.y + self.px(4.0), self.cw, 1, GRID);
        self.y += self.px(10.0);
    }

    fn spark(&mut self, data: &[f64], cap: f64, c: COLORREF, h: i32) {
        let h = self.px(h as f32);
        self.rect(self.pad, self.y, self.cw, h, PANEL);
        let max = data.iter().copied().fold(cap, f64::max).max(1.0);
        let slot = self.cw as f32 / HISTORY as f32;
        let bw = (slot as i32 - 1).clamp(1, 4);
        let off = HISTORY.saturating_sub(data.len());
        for (i, &v) in data.iter().enumerate() {
            let bh = ((v / max).clamp(0.0, 1.0) * h as f64) as i32;
            if bh > 0 {
                let x = self.pad + (((off + i) as f32) * slot) as i32;
                self.rect(x, self.y + h - bh, bw, bh, c);
            }
        }
        self.y += h + self.px(6.0);
    }

    fn cpu_spark(&mut self, m: &Metrics) {
        let h = self.px(34.0);
        self.rect(self.pad, self.y, self.cw, h, PANEL);
        let slot = self.cw as f32 / HISTORY as f32;
        let bw = (slot as i32 - 1).clamp(1, 4);
        let off = HISTORY.saturating_sub(m.hist.cpu.len());
        // Auto-scale so idle machines still show a readable waveform; the numeric
        // readout above always reports the true percentage.
        let peak = m.hist.cpu.iter().copied().fold(25.0f32, f32::max);
        let scale_max = (peak * 1.2).clamp(25.0, 100.0) as f64;
        for (i, &v) in m.hist.cpu.iter().enumerate() {
            let bh = ((v as f64 / scale_max).clamp(0.0, 1.0) * h as f64) as i32;
            if bh > 0 {
                let x = self.pad + (((off + i) as f32) * slot) as i32;
                self.rect(x, self.y + h - bh, bw, bh, heat(v));
            }
        }
        self.y += h + self.px(6.0);
    }

    fn core_grid(&mut self, m: &Metrics) {
        let n = m.cpu_cores.len();
        if n == 0 {
            return;
        }
        let cols: i32 = if n <= 8 { 4 } else { 6 };
        let rows: i32 = ((n as i32) + cols - 1) / cols;
        let row_h = self.px(16.0);
        let cw = self.cw / cols;
        for r in 0..rows {
            for c in 0..cols {
                let idx = (r * cols + c) as usize;
                if idx >= n {
                    break;
                }
                let v = m.cpu_cores[idx];
                let x = self.pad + c * cw;
                let y = self.y + r * row_h;
                let bar_w = cw - self.px(26.0);
                let bar_h = self.px(8.0);
                self.rect(x, y + self.px(3.0), bar_w, bar_h, GRID);
                self.rect(
                    x,
                    y + self.px(3.0),
                    (bar_w as f32 * v / 100.0) as i32,
                    bar_h,
                    heat(v),
                );
                self.text(
                    x + bar_w + self.px(3.0),
                    y,
                    cw - bar_w - self.px(3.0),
                    row_h,
                    &format!("{:.0}", v),
                    F_TINY,
                    SUB,
                    true,
                );
            }
        }
        self.y += rows * row_h + self.px(7.0);
    }

    fn header(&mut self, m: &Metrics) {
        let h = self.px(38.0);
        self.rect(0, 0, self.w, h, PANEL);
        self.rect(0, 0, self.px(3.0), h, C_CPU);
        self.text(
            self.pad,
            0,
            self.cw / 2,
            h,
            "PERF MONITOR  ·  系统监控",
            F_TITLE,
            TEXT,
            false,
        );
        self.text(
            self.pad + self.cw / 2,
            0,
            self.cw / 2,
            h,
            &format!(
                "{:02}:{:02}:{:02}   自身 {:.1}% / {}",
                m.hour,
                m.minute,
                m.second,
                m.self_cpu,
                fmt_bytes(m.self_rss)
            ),
            F_TINY,
            SUB,
            true,
        );
        self.y = h + self.px(6.0);
    }

    fn footer(&mut self, m: &Metrics, o: &ViewOptions) {
        self.separator();
        self.text(
            self.pad,
            self.y,
            self.cw,
            self.px(17.0),
            &format!(
                "开机 {}  ·  进程 {}  ·  线程 {}  ·  句柄 {}",
                fmt_uptime(m.uptime_s),
                m.proc_count,
                m.thread_count,
                m.handle_count
            ),
            F_TINY,
            DIM,
            false,
        );
        self.y += self.px(17.0);
        let battery = match &m.battery {
            Some(b) => {
                let state = if b.charging {
                    " 充电中"
                } else if b.ac {
                    " 外接电源"
                } else {
                    ""
                };
                let remain = if !b.ac && b.remain_min > 0 {
                    format!(" 剩余 {} 分钟", b.remain_min)
                } else {
                    String::new()
                };
                format!("电池 {}%{}{}  ·  ", b.percent, state, remain)
            }
            None => String::new(),
        };
        self.text(
            self.pad,
            self.y,
            self.cw,
            self.px(17.0),
            &format!(
                "{}刷新 {:.1}s  ·  采样 {:.1} ms  ·  双击折叠 / 右键菜单",
                battery,
                o.interval_ms as f32 / 1000.0,
                m.sample_ms
            ),
            F_TINY,
            DIM,
            false,
        );
        self.y += self.px(17.0) + self.px(10.0);
    }

    fn compact_body(&mut self, m: &Metrics, o: &ViewOptions) {
        // 紧凑后缀：对已格式化好的速率串做一次整数字符预算比较，不重建速率格式化；
        // 现有 `format!` 每帧照常重建（与现状一致），后缀选择本身零堆分配。
        let net_down = fmt_rate(m.net_down_bps);
        let net_up = fmt_rate(m.net_up_bps);
        let net_suffix = compact_suffix(m.net_unreliable, &net_down, &net_up, self.compact_budget_chars());
        let rows: Vec<(&str, String, COLORREF, f32)> = vec![
            (
                "CPU",
                format!("{:.1}%   {} 核", m.cpu_total, m.logical_cpus),
                C_CPU,
                m.cpu_total,
            ),
            (
                "内存",
                format!("{} / {}   {:.0}%", fmt_bytes(m.mem_used), fmt_bytes(m.mem_total), m.mem_load),
                C_MEM,
                m.mem_load,
            ),
            (
                "GPU",
                match &m.gpu {
                    Some(g) => {
                        // 温度哨兵 -1 与完整模式同口径：取不到显示 n/a，不外露负值
                        let temp = if g.temp < 0 {
                            "n/a".to_string()
                        } else {
                            format!("{}°C", g.temp)
                        };
                        format!("{}   {}   {}", util_pct(g.util_ok, g.util), temp, power_str(g.power_ok, g.power_w))
                    }
                    None => {
                        // 菜单开关仍可区分两种 None：o.gpu=false 是监控被关；o.gpu=true 是开着但 NVML 取不到
                        if o.gpu {
                            "NVML 不可用".to_string()
                        } else {
                            "未启用".to_string()
                        }
                    }
                },
                C_GPU,
                m.gpu.as_ref().map(|g| g.util as f32).unwrap_or(0.0),
            ),
            (
                "网络",
                format!("↓ {}   ↑ {}{}", net_down, net_up, net_suffix),
                C_DOWN,
                ((m.net_down_bps + m.net_up_bps) as f64 / (1024.0 * 1024.0)).min(100.0) as f32,
            ),
        ];
        for (label, value, color, pct) in rows {
            let h = self.px(24.0);
            self.text(self.pad, self.y, self.px(48.0), h, label, F_TITLE, color, false);
            self.text(
                self.pad + self.px(50.0),
                self.y,
                self.cw - self.px(50.0),
                h,
                &value,
                F_MID,
                TEXT,
                true,
            );
            self.y += h;
            self.rect(self.pad, self.y, self.cw, self.px(2.0), GRID);
            self.rect(
                self.pad,
                self.y,
                (self.cw as f32 * pct.clamp(0.0, 100.0) / 100.0) as i32,
                self.px(2.0),
                color,
            );
            self.y += self.px(6.0);
        }
        self.footer(m, o);
    }

    fn full_body(&mut self, m: &Metrics, o: &ViewOptions) {
        // ---- CPU ----
        self.section(
            "CPU  ·  处理器",
            &format!("{} 逻辑核  ·  {} MHz", m.logical_cpus, m.cpu_mhz),
        );
        self.big_value(
            &format!("{:.1}%", m.cpu_total),
            if m.cpu_total >= 85.0 { "高负载" } else { "总占用" },
            heat(m.cpu_total),
        );
        self.cpu_spark(m);
        self.text(
            self.pad,
            self.y,
            self.cw,
            self.px(15.0),
            &truncate_chars(&m.cpu_name, 46),
            F_TINY,
            DIM,
            false,
        );
        self.y += self.px(15.0);
        self.core_grid(m);
        self.separator();

        // ---- Memory ----
        self.section(
            "内存  ·  MEMORY",
            &format!("提交 {} / {}", fmt_bytes(m.commit_total), fmt_bytes(m.commit_limit)),
        );
        self.big_value(
            &format!("{} / {}", fmt_bytes(m.mem_used), fmt_bytes(m.mem_total)),
            &format!("{:.0}%  可用 {}", m.mem_load, fmt_bytes(m.mem_avail)),
            C_MEM,
        );
        self.bar(m.mem_load, C_MEM);
        self.kv(
            &format!("缓存 {}  ·  页面提交 {:.0}%", fmt_bytes(m.cache), if m.commit_limit > 0 { m.commit_total as f64 / m.commit_limit as f64 * 100.0 } else { 0.0 }),
            "",
        );
        self.separator();

        // ---- GPU ----
        if o.gpu {
            let head = match &m.gpu {
                Some(g) => truncate_chars(&g.name, 26),
                None => "未检测到 NVIDIA GPU".to_string(),
            };
            self.section("GPU  ·  显卡", &head);
            match &m.gpu {
                Some(g) => {
                    self.big_value(
                        &util_pct(g.util_ok, g.util),
                        &format!("显存 {}  ·  {}", util_pct(g.util_ok, g.mem_util), mem_bytes(g.mem_ok, g.mem_used)),
                        C_GPU,
                    );
                    self.bar(g.util as f32, C_GPU);
                    let extra = |v: i32, suffix: &str| {
                        if v < 0 { "n/a".to_string() } else { format!("{}{}", v, suffix) }
                    };
                    self.kv(
                        &format!(
                            "{} / {}  ·  {}  ·  {}",
                            mem_bytes(g.mem_ok, g.mem_used),
                            mem_bytes(g.mem_ok, g.mem_total),
                            extra(g.temp, "°C"),
                            power_str(g.power_ok, g.power_w)
                        ),
                        "",
                    );
                    self.kv(
                        &format!(
                            "核心 {}  ·  显存 {}",
                            extra(g.clock, " MHz"),
                            extra(g.mem_clock, " MHz")
                        ),
                        &format!(
                            "风扇 {}  ·  编/解 {} / {}%",
                            extra(g.fan, "%"),
                            extra(g.enc, ""),
                            extra(g.dec, "")
                        ),
                    );
                }
                None => {
                    self.text(self.pad, self.y, self.cw, self.px(22.0), "NVML 不可用（非 N 卡 / 驱动未装）", F_SMALL, DIM, false);
                    self.y += self.px(22.0);
                }
            }
            self.separator();
        }

        // ---- Disk ----
        let io_head = match disk_io_head(o.disk_io, m.disk_io_ok) {
            DiskIoHead::Closed => "磁盘 I/O 已关闭（菜单可开启）".to_string(),
            DiskIoHead::NoPermission => "I/O 统计需管理员权限".to_string(),
            DiskIoHead::Ready => format!(
                "R {}  W {}",
                fmt_rate(m.disk_read_bps),
                fmt_rate(m.disk_write_bps)
            ),
        };
        self.section("磁盘  ·  STORAGE", &io_head);
        if m.disks.is_empty() {
            self.text(self.pad, self.y, self.cw, self.px(18.0), "未检测到固定磁盘", F_SMALL, DIM, false);
            self.y += self.px(18.0);
        }
        for d in &m.disks {
            let pct = disk_pct(d.used, d.total);
            let h = self.px(19.0);
            self.text(self.pad, self.y, self.px(30.0), h, &format!("{}:", d.letter), F_SMALL, TEXT, false);
            self.text(
                self.pad + self.px(30.0),
                self.y,
                self.cw / 2 - self.px(30.0),
                h,
                &format!("{:.0}%   空 {}", pct, fmt_bytes(d.free)),
                F_SMALL,
                SUB,
                false,
            );
            self.text(
                self.pad + self.cw / 2,
                self.y,
                self.cw / 2,
                h,
                &format!("{} / {}", fmt_bytes(d.used), fmt_bytes(d.total)),
                F_SMALL,
                TEXT,
                true,
            );
            self.y += h;
            self.rect(self.pad, self.y, self.cw, self.px(3.0), GRID);
            self.rect(
                self.pad,
                self.y,
                (self.cw as f32 * pct / 100.0) as i32,
                self.px(3.0),
                if pct > 90.0 { C_WARN } else { C_DISK },
            );
            self.y += self.px(7.0);
        }
        if m.disk_io_ok {
            self.spark(
                &m.hist.disk_r,
                1024.0 * 1024.0,
                C_DISK,
                22,
            );
        }
        self.separator();

        // ---- Network ----
        self.section(
            "网络  ·  NETWORK",
            &format!(
                "{}  ·  {} 接口",
                if m.net_link_bps >= 1_000_000_000 {
                    format!("{:.1} Gbps", m.net_link_bps as f64 / 1e9)
                } else {
                    format!("{} Mbps", m.net_link_bps / 1_000_000)
                },
                m.net_if_count
            ),
        );
        let h = self.px(24.0);
        self.text(self.pad, self.y, self.cw / 2, h, &format!("↓  {}", fmt_rate(m.net_down_bps)), F_MID, C_DOWN, false);
        self.text(self.pad + self.cw / 2, self.y, self.cw / 2, h, &format!("↑  {}", fmt_rate(m.net_up_bps)), F_MID, C_UP, true);
        self.y += h;
        let max_net = m
            .hist
            .net_d
            .iter()
            .chain(m.hist.net_u.iter())
            .copied()
            .fold(8.0 * 1024.0, f64::max)
            * 1.15;
        self.spark(&m.hist.net_d, max_net, C_DOWN, 26);
        self.kv(
            &format!("本会话累计  ↓ {}   ↑ {}", fmt_bytes(m.net_session_down), fmt_bytes(m.net_session_up)),
            "",
        );
        // 条件行：仅 `net_unreliable` 翻转沿重算缓存，稳定态复用静态串；false 当帧不画、不占高度。
        let want = net_unreliable_line(m.net_unreliable);
        if want != self.net_line {
            self.net_line = want;
        }
        if let Some(line) = self.net_line {
            let h_line = self.px(18.0);
            self.text(self.pad, self.y, self.cw, h_line, line, F_SMALL, SUB, false);
            self.y += h_line;
        }
        self.separator();

        // ---- Processes ----
        self.section("进程  ·  TOP 5", "CPU 按整机容量归一");
        if m.processes.is_empty() {
            self.text(self.pad, self.y, self.cw, self.px(18.0), "正在采集…", F_SMALL, DIM, false);
            self.y += self.px(18.0);
        }
        let name_w = self.cw - self.px(190.0);
        for p in m.processes.iter().take(5) {
            let h = self.px(19.0);
            // 进程名为空（受限 / 受保护进程等）时回退显示 PID，左列不留白
            let name = if p.name.is_empty() {
                format!("PID {}", p.pid)
            } else {
                truncate_chars(&p.name, 18)
            };
            self.text(self.pad, self.y, name_w, h, &name, F_SMALL, TEXT, false);
            self.text(
                self.pad + name_w,
                self.y,
                self.px(44.0),
                h,
                &format!("{:.1}%", p.cpu),
                F_SMALL,
                if p.cpu > 20.0 { C_WARN } else { C_CPU },
                true,
            );
            self.text(
                self.pad + name_w + self.px(44.0),
                self.y,
                self.px(66.0),
                h,
                &fmt_bytes(p.rss),
                F_TINY,
                SUB,
                true,
            );
            self.text(
                self.pad + self.cw - self.px(80.0),
                self.y,
                self.px(80.0),
                h,
                &fmt_rate(p.io_bps),
                F_TINY,
                DIM,
                true,
            );
            self.y += h;
        }
        self.y += self.px(3.0);
        self.footer(m, o);
    }

    /// Draw one frame. Returns the pixel height actually used.
    pub fn paint(&mut self, m: &Metrics, o: &ViewOptions) -> i32 {
        unsafe {
            std::ptr::write_bytes(self.bits, 0, (self.w * self.h_max * 4) as usize);
        }
        self.rect(0, 0, self.w, self.h_max, BG);
        self.y = 0;
        self.header(m);
        if o.compact {
            self.compact_body(m, o);
        } else {
            self.full_body(m, o);
        }
        let used_h = (self.y + self.px(4.0)).min(self.h_max);
        unsafe {
            GdiFlush();
        }
        self.apply_alpha(used_h);
        used_h
    }

    fn apply_alpha(&mut self, used_h: i32) {
        let w = self.w;
        let r = self.px(11.0).max(1);
        let a = ALPHA as u32;
        // Premultiply lookup table: 256 entries instead of 3 divisions per pixel.
        let mut lut = [0u8; 256];
        for (v, slot) in lut.iter_mut().enumerate() {
            *slot = (v as u32 * a / 255) as u8;
        }
        let (br, bg, bb) = (
            lut[(BORDER & 0xFF) as usize],
            lut[((BORDER >> 8) & 0xFF) as usize],
            lut[((BORDER >> 16) & 0xFF) as usize],
        );
        let buf = unsafe {
            std::slice::from_raw_parts_mut(self.bits, (w * self.h_max * 4) as usize)
        };
        for y in 0..used_h {
            let base = (y * w * 4) as usize;
            let (lo, hi) = match row_span(y, w, used_h, r) {
                Some(v) => v,
                None => {
                    unsafe {
                        std::ptr::write_bytes(buf.as_mut_ptr().add(base), 0, (w * 4) as usize);
                    }
                    continue;
                }
            };
            unsafe {
                std::ptr::write_bytes(buf.as_mut_ptr().add(base), 0, (lo * 4) as usize);
                std::ptr::write_bytes(
                    buf.as_mut_ptr().add(base + ((hi + 1) * 4) as usize),
                    0,
                    ((w - hi - 1) * 4) as usize,
                );
            }
            // Inner (1px inset) span determines the 1px border ring.
            let (ilo, ihi) = match row_span(y - 1, w - 2, used_h - 2, r - 1) {
                Some((a, b)) => (a + 1, b + 1),
                None => (1, 0),
            };
            for x in lo..=hi {
                let i = base + (x * 4) as usize;
                let edge = x < ilo || x > ihi;
                let (b, g, rr) = if edge {
                    (br, bg, bb)
                } else {
                    (lut[buf[i] as usize], lut[buf[i + 1] as usize], lut[buf[i + 2] as usize])
                };
                buf[i] = b;
                buf[i + 1] = g;
                buf[i + 2] = rr;
                buf[i + 3] = ALPHA;
            }
        }
    }

    pub fn present(&mut self, hwnd: HWND, used_h: i32) {
        unsafe {
            if used_h != self.last_h {
                SetWindowPos(
                    hwnd,
                    NULL as HWND,
                    0,
                    0,
                    self.w,
                    used_h,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                self.last_h = used_h;
            }
            let mut wr: RECT = z();
            GetWindowRect(hwnd, &mut wr);
            let dst = POINT {
                x: wr.left,
                y: wr.top,
            };
            let src = POINT { x: 0, y: 0 };
            let size = SIZE {
                cx: self.w,
                cy: used_h,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA,
            };
            UpdateLayeredWindow(
                hwnd,
                self.screen_dc,
                &dst,
                &size,
                self.mem_dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for Render {
    fn drop(&mut self) {
        unsafe {
            for &f in &self.fonts {
                DeleteObject(f);
            }
            for &(_, b) in &self.brushes {
                DeleteObject(b);
            }
            SelectObject(self.mem_dc, self.old_bmp);
            DeleteObject(self.dib);
            DeleteDC(self.mem_dc);
            ReleaseDC(NULL as HWND, self.screen_dc);
        }
    }
}

#[cfg(test)]
mod truncate_tests {
    use super::{
        disk_io_head, disk_pct, fmt_bytes, mem_bytes, power_str, truncate_chars, util_pct, DiskIoHead,
    };

    #[test]
    fn within_limit_returns_decomposed_unchanged() {
        // ① 长度 ≤ n：分解形尾字重音不许被剥，原样返回。
        let decomposed = "e\u{0301}";
        assert_eq!(truncate_chars(decomposed, 2), decomposed);
        assert_eq!(truncate_chars(decomposed, 5), decomposed);
        let run = "a\u{0300}\u{0301}";
        assert_eq!(truncate_chars(run, 3), run);
        assert_eq!(truncate_chars("abc", 46), "abc");
        assert_eq!(truncate_chars("", 18), "");
    }

    #[test]
    fn cuts_between_base_and_mark_drops_half_grapheme() {
        // ② 截断点落在基字与附加符号之间：尾部既不留孤立附加符号，也不留半截字形。
        // "ab" + U+0301 + "c"，n=2 切在 b 与符号之间 → 剥掉 b 这个被切半的基字，剩 "a"。
        let s = "ab\u{0301}c";
        assert_eq!(truncate_chars(s, 2), "a");
        // "e" + U+0301 + "x"，n=1 切在 e 与符号之间 → 整个末字形被剥掉，结果为空。
        let t = "e\u{0301}x";
        assert_eq!(truncate_chars(t, 1), "");
        // 切进附加符号串："a" + U+0300 + U+0301 + "b"，n=2 → 剥符号 U+0300 再剥基字 a。
        let u = "a\u{0300}\u{0301}b";
        assert_eq!(truncate_chars(u, 2), "");
    }

    #[test]
    fn ascii_truncation_matches_old_take() {
        // ③ 纯 ASCII 截断行为与旧 chars().take(n) 完全一致；被切首字符非组合符号直接返回前 n 个。
        assert_eq!(truncate_chars("abcdef", 3), "abc");
        assert_eq!(truncate_chars("abcdef", 6), "abcdef");
        assert_eq!(truncate_chars("xyz", 18), "xyz");
    }

    #[test]
    fn edge_cases_do_not_panic() {
        // 空串 / n=0：直接为空。
        assert_eq!(truncate_chars("", 0), "");
        assert_eq!(truncate_chars("abc", 0), "");
        // 只有组合符号、没有基字（两个 U+0301），n=1：剥掉残留符号后无基字可 pop，结果为空，不 panic。
        assert_eq!(truncate_chars("\u{0301}\u{0301}", 1), "");
    }

    #[test]
    fn disk_io_head_three_states() {
        // ① 用户手动关闭 → Closed；② 开启但无权限 → NoPermission；③ 开启且正常 → Ready。
        assert!(matches!(disk_io_head(false, false), DiskIoHead::Closed));
        assert!(matches!(disk_io_head(false, true), DiskIoHead::Closed));
        assert!(matches!(disk_io_head(true, false), DiskIoHead::NoPermission));
        assert!(matches!(disk_io_head(true, true), DiskIoHead::Ready));
    }

    #[test]
    fn disk_pct_clamps_overfull() {
        assert_eq!(disk_pct(120, 100), 100.0);
        assert_eq!(disk_pct(100, 0), 0.0);
        assert_eq!(disk_pct(0, 100), 0.0);
        assert!((disk_pct(50, 100) - 50.0).abs() < f32::EPSILON);
    }

    #[test]
    fn gpu_failed_fields_map_to_n_a() {
        // 调用失败 → n/a，不用零值顶替。
        assert_eq!(mem_bytes(false, 0), "n/a");
        assert_eq!(power_str(false, 0.0), "n/a");
        assert_eq!(util_pct(false, 0), "n/a");
        // 调用成功且真实值为 0（显卡真空闲）→ 照常显示 0，不一概 n/a。
        assert_eq!(mem_bytes(true, 0), fmt_bytes(0));
        assert_eq!(power_str(true, 0.0), "0 W");
        assert_eq!(util_pct(true, 0), "0%");
        assert_eq!(mem_bytes(true, 1024), fmt_bytes(1024));
        assert_eq!(power_str(true, 12.3), "12 W");
        assert_eq!(util_pct(true, 37), "37%");
    }
}
