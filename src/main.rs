#![windows_subsystem = "windows"]
#![allow(non_snake_case)]

mod diagnose;
mod dpi;
mod metrics;
mod netwrap;
mod ui;
mod winapi;

use crate::metrics::{Metrics, Sampler};
use crate::ui::{Render, ViewOptions};
use crate::winapi::*;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;

const TIMER_ID: usize = 1;
const TRAY_ID: UINT = 1;
const WM_TRAY: UINT = WM_USER + 100;
const MB_OK: u32 = 0;
const MB_ICONINFORMATION: u32 = 0x40;

const ID_MS_500: u32 = 100;
const ID_MS_1000: u32 = 101;
const ID_MS_2000: u32 = 102;
const ID_MS_5000: u32 = 103;
const ID_COMPACT: u32 = 110;
const ID_GPU: u32 = 111;
const ID_DISKIO: u32 = 112;
const ID_TOPMOST: u32 = 113;
const ID_AUTOSTART: u32 = 114;
const ID_RESET: u32 = 115;
const ID_ABOUT: u32 = 116;
const ID_EXIT: u32 = 117;
// 两条失败灰条（配置写入失败 / 开机自启写入失败）共用此占位 menu id。
// 两条灰条均为 MF_GRAYED、不可点击；apply_menu 的命令分派从不匹配该 id，
// 它也不承担图标 / tooltip / tip 语义。共用同一 id 是有意为之，不是复制粘贴遗漏。
const ID_CONFIG_FAIL: u32 = 118;
// 诊断子菜单的 5 条只读灰项：均为 MF_GRAYED、不可点击，命令分派不匹配它们。
// 用独立编号（119–123）而不是复用 ID_CONFIG_FAIL，避免同一菜单内出现 5 个同 id 项
// （Windows 允许重复 id，但按 id 反查时只会命中第一项，留歧义没意义）。
const ID_DIAG_VER: u32 = 119;
const ID_DIAG_TARGET: u32 = 120;
const ID_DIAG_AWARE: u32 = 121;
const ID_DIAG_DPI: u32 = 122;
const ID_DIAG_INTERVAL: u32 = 123;
// 诊断子菜单里唯一可点击的项：把五条诊断项拼成纯文本写进剪贴板。
const ID_DIAG_COPY: u32 = 124;

static mut APP_PTR: *mut App = std::ptr::null_mut();

fn app_ptr() -> *mut App {
    unsafe { *std::ptr::addr_of_mut!(APP_PTR) }
}
fn app() -> &'static mut App {
    unsafe { &mut *app_ptr() }
}

struct App {
    hwnd: HWND,
    render: Render,
    sampler: Sampler,
    opts: ViewOptions,
    metrics: Metrics,
    icon: HICON,
    dragging: bool,
    drag_dx: i32,
    drag_dy: i32,
    x: i32,
    y: i32,
    tick: u32,
    visible: bool,
    config_failed: bool,
    /// 本次进程内一次「开机自启」注册表写入失败标志；仅进程内可见，不写进 ini、不持久化
    /// （勾选态每次启动由注册表重查，持久化会复活陈旧告警）。
    autostart_failed: bool,
    /// 上次 tip 文案采用的失败态，用于检测配置失败标志翻转后即时刷新。
    tip_failed: bool,
    /// 上一帧的网络速率不可信标志；仅用于 false→true 翻转沿当帧留一条日志，不写进 ini。
    net_unreliable_prev: bool,
}

impl App {
    fn redraw(&mut self) {
        let h = self.render.paint(&self.metrics, &self.opts);
        self.render.present(self.hwnd, h);
    }

    fn refresh_timer(&self) {
        unsafe {
            KillTimer(self.hwnd, TIMER_ID);
            if SetTimer(self.hwnd, TIMER_ID, self.opts.interval_ms, NULL) == 0 {
                log_config_failure("定时器创建失败（SetTimer 返回 0），采样停止");
            }
        }
    }

    fn set_visible(&mut self, show: bool) {
        if self.visible == show {
            return;
        }
        self.visible = show;
        unsafe {
            if show {
                ShowWindow(self.hwnd, SW_SHOW);
                self.refresh_timer();
                self.redraw();
            } else {
                ShowWindow(self.hwnd, SW_HIDE);
                KillTimer(self.hwnd, TIMER_ID);
            }
        }
    }

    fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        // A layered window's surface follows the window; no repaint needed while dragging.
        unsafe {
            SetWindowPos(
                self.hwnd,
                NULL as HWND,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn tray(&self, action: DWORD, tip: &str) {
        unsafe {
            let mut n: NOTIFYICONDATAW = z();
            n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
            n.hWnd = self.hwnd;
            n.uID = TRAY_ID;
            n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            n.uCallbackMessage = WM_TRAY;
            n.hIcon = self.icon;
            let t = wide(tip);
            for (i, &c) in t.iter().take(127).enumerate() {
                n.szTip[i] = c;
            }
            Shell_NotifyIconW(action, &mut n);
        }
    }

    fn apply_menu(&mut self, id: u32) {
        match id {
            ID_MS_500 | ID_MS_1000 | ID_MS_2000 | ID_MS_5000 => {
                self.opts.interval_ms = match id {
                    ID_MS_500 => 500,
                    ID_MS_1000 => 1000,
                    ID_MS_2000 => 2000,
                    _ => 5000,
                };
                self.refresh_timer();
            }
            ID_COMPACT => {
                self.opts.compact = !self.opts.compact;
                self.redraw();
            }
            ID_GPU => {
                self.opts.gpu = !self.opts.gpu;
                self.sampler.set_gpu(self.opts.gpu);
                self.redraw();
            }
            ID_DISKIO => {
                self.opts.disk_io = !self.opts.disk_io;
                self.redraw();
            }
            ID_TOPMOST => {
                self.opts.topmost = !self.opts.topmost;
                unsafe {
                    SetWindowPos(
                        self.hwnd,
                        if self.opts.topmost { HWND_TOPMOST } else { HWND_NOTOPMOST },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            ID_AUTOSTART => {
                let want = !self.opts.autostart;
                if set_autostart(want) {
                    self.opts.autostart = want;
                    self.autostart_failed = false;
                } else {
                    self.autostart_failed = true;
                    log_config_failure("开机自启写入失败（注册表权限受限），勾选未变更");
                }
            }
            ID_RESET => {
                let (x, y) = default_position(self.render.w);
                self.move_to(x, y);
            }
            ID_ABOUT => unsafe {
                let text = wide(
                    "PerfMon · 零依赖 Rust 系统监控器\n\n\
                     左键拖动：移动窗口\n\
                     双击：完整 / 精简模式\n\
                     右键：菜单（刷新间隔、模块开关、置顶、自启）\n\
                     托盘左键：显示 / 隐藏（隐藏时停止采样）\n\n\
                     采样由定时器驱动，无渲染循环、无后台线程、无第三方依赖。\n\
                     磁盘 I/O 统计需要管理员权限；GPU 数据来自 NVML。",
                );
                let cap = wide("关于 PerfMon");
                MessageBoxW(self.hwnd, text.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONINFORMATION);
            },
            ID_DIAG_COPY => unsafe {
                let text = diagnose::assemble_diag_with_net(
                    env!("CARGO_PKG_VERSION"),
                    process_dpi_awareness(),
                    window_dpi(self.hwnd),
                    self.opts.interval_ms,
                    self.metrics.net_unreliable,
                );
                if !copy_diag_to_clipboard(self.hwnd, &text) {
                    log_config_failure("剪贴板写入失败（OpenClipboard/SetClipboardData 未成功）");
                }
            },
            ID_EXIT => unsafe {
                PostQuitMessage(0);
            },
            _ => {}
        }
        self.config_failed = config_failed_after_save(save_config(&self.opts, self.x, self.y));
    }

    // 保留基线取模写法（is_multiple_of 自 Rust 1.87.0 起稳定，高于 1.70 基线门槛，故不用）。
    #[allow(clippy::manual_is_multiple_of)]
    fn on_timer(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let every = (3000 / self.opts.interval_ms.max(1)).max(1);
        let collect = self.tick % every == 0 || self.tick == 1;
        self.metrics = self.sampler.sample(collect, self.opts.gpu, self.opts.disk_io);
        // 网络速率不可信 false→true 翻转沿当帧留一条日志；恢复 false 后再次越界可再写一条，不每帧重复。
        if self.metrics.net_unreliable && !self.net_unreliable_prev {
            log_config_failure("网络速率不可信：某网卡连续 3 帧超出链路速率上限，已放开钳制按实测计");
        }
        self.net_unreliable_prev = self.metrics.net_unreliable;
        self.redraw();
        // 失败态翻转当帧即刷新 tip；其余帧仍按 10 tick 批量更新。
        if should_refresh_tip(self.config_failed, self.tip_failed, self.tick) {
            let mut tip = format!(
                "PerfMon  CPU {:.0}%  内存 {:.0}%",
                self.metrics.cpu_total, self.metrics.mem_load
            );
            if self.config_failed {
                tip.push_str("（配置未保存）");
            }
            self.tip_failed = self.config_failed;
            self.tray(NIM_MODIFY, &tip);
        }
    }
}

/// 纯判断：tip 是否需要本轮重建。失败态翻转当帧即刷新；其余帧按 10 tick 批量刷新。
fn should_refresh_tip(config_failed: bool, tip_failed: bool, tick: u32) -> bool {
    config_failed != tip_failed || tick % 10 == 0
}

// ------------------------------------------------------------------ config -------
fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("RustPerfMonitor").join("config.ini")
}

fn load_config() -> (i32, i32, ViewOptions) {
    let mut o = ViewOptions::default();
    let mut x = i32::MIN;
    let mut y = i32::MIN;
    if let Ok(text) = fs::read_to_string(config_path()) {
        for line in text.lines() {
            let mut it = line.splitn(2, '=');
            let k = it.next().unwrap_or("").trim();
            let v = it.next().unwrap_or("").trim();
            match k {
                "x" => x = v.parse().unwrap_or(i32::MIN),
                "y" => y = v.parse().unwrap_or(i32::MIN),
                "interval" => {
                    let n: u32 = v.parse().unwrap_or(1000);
                    if [500, 1000, 2000, 5000].contains(&n) {
                        o.interval_ms = n;
                    }
                }
                "compact" => o.compact = v == "1",
                "gpu" => o.gpu = v == "1",
                "diskio" => o.disk_io = v == "1",
                "topmost" => o.topmost = v == "1",
                _ => {}
            }
        }
    }
    o.autostart = is_autostart();
    (x, y, o)
}

fn save_config(o: &ViewOptions, x: i32, y: i32) -> bool {
    let text = format!(
        "x={}\ny={}\ninterval={}\ncompact={}\ngpu={}\ndiskio={}\ntopmost={}\n",
        x,
        y,
        o.interval_ms,
        o.compact as u8,
        o.gpu as u8,
        o.disk_io as u8,
        o.topmost as u8,
    );
    let p = config_path();
    let mut ok = true;
    if let Some(dir) = p.parent() {
        if let Err(e) = fs::create_dir_all(dir) {
            log_config_failure(&format!("create_dir_all 失败: {e}"));
            ok = false;
        }
    }
    if let Err(e) = fs::write(p, text) {
        log_config_failure(&format!("写入 config.ini 失败: {e}"));
        ok = false;
    }
    ok
}

// 配置写盘失败时追加到 panic 日志，与 main() 中注册的钩子同文件留痕，不静默丢弃。
fn log_config_failure(msg: &str) {
    let path = std::env::temp_dir().join("perfmon_panic.log");
    let text = format!("PerfMon config: {msg}\n");
    let mut f = match fs::OpenOptions::new().create(true).append(true).open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("PerfMon config: 打开日志失败: {e}");
            return;
        }
    };
    if let Err(e) = std::io::Write::write_all(&mut f, text.as_bytes()) {
        eprintln!("PerfMon config: 写入日志失败: {e}");
    }
}

fn is_autostart() -> bool {
    unsafe {
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let name = wide("RustPerfMonitor");
        let mut key: HKEY = NULL;
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) != 0 {
            return false;
        }
        let mut size: DWORD = 0;
        let r = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        );
        RegCloseKey(key);
        r == 0
    }
}

fn set_autostart(on: bool) -> bool {
    unsafe {
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let name = wide("RustPerfMonitor");
        let mut key: HKEY = NULL;
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_SET_VALUE | KEY_WRITE, &mut key) != 0 {
            return false;
        }
        let ok: bool;
        if on {
            if let Ok(exe) = std::env::current_exe() {
                // Run 键约定：含空格/括号的路径必须首尾包双引号，否则系统按空格截断解析。
                let exe_str = format!("\"{}\"", exe.to_string_lossy());
                let mut v = wide(&exe_str);
                if v.last() != Some(&0) {
                    v.push(0);
                }
                ok = RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    v.as_ptr() as *const BYTE,
                    (v.len() * 2) as DWORD,
                ) == 0;
            } else {
                ok = false;
            }
        } else {
            ok = RegDeleteValueW(key, name.as_ptr()) == 0;
        }
        RegCloseKey(key);
        ok
    }
}

// -------------------------------------------------------------------- menu -------
/// 纯判断：菜单灰条各自独立。`config_failed` 表 ini 写盘失败；`autostart_failed` 表本次自启
/// 注册表写入失败。两条可同时出现；均为进程内标志，不进 ini。
fn menu_notes(config_failed: bool, autostart_failed: bool) -> (bool, bool) {
    (config_failed, autostart_failed)
}

/// 纯判断：把 `save_config` 的写盘结果翻成失败标志。`save_config` 成功返 `true`、失败返 `false`，
/// 而 `config_failed` 语义为「写盘失败」，故取反；`save_config` 本体与 ini 文本一行不动。
fn config_failed_after_save(wrote_ok: bool) -> bool {
    !wrote_ok
}

unsafe fn show_menu(hwnd: HWND, o: &ViewOptions, config_failed: bool, autostart_failed: bool) -> Option<u32> {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return None;
    }
    macro_rules! item {
        ($m:expr, $id:expr, $text:expr, $checked:expr) => {{
            let t = wide($text);
            let f = MF_STRING | if $checked { MF_CHECKED } else { 0 };
            AppendMenuW($m, f, $id as usize, t.as_ptr());
        }};
    }
    let sub = CreatePopupMenu();
    item!(sub, ID_MS_500, "0.5 秒（更灵敏）", o.interval_ms == 500);
    item!(sub, ID_MS_1000, "1 秒（推荐）", o.interval_ms == 1000);
    item!(sub, ID_MS_2000, "2 秒", o.interval_ms == 2000);
    item!(sub, ID_MS_5000, "5 秒（最省电）", o.interval_ms == 5000);
    let t = wide("刷新间隔");
    AppendMenuW(menu, MF_POPUP, sub as usize, t.as_ptr());
    let t = wide("");
    AppendMenuW(menu, MF_SEPARATOR, 0, t.as_ptr());
    item!(menu, ID_COMPACT, "精简模式", o.compact);
    item!(menu, ID_GPU, "GPU 监控 (NVML)", o.gpu);
    item!(menu, ID_DISKIO, "磁盘 I/O 统计（需管理员）", o.disk_io);
    item!(menu, ID_TOPMOST, "窗口置顶", o.topmost);
    item!(menu, ID_AUTOSTART, "开机自启", o.autostart);
    AppendMenuW(menu, MF_SEPARATOR, 0, t.as_ptr());
    item!(menu, ID_RESET, "重置位置", false);
    item!(menu, ID_ABOUT, "关于 / 操作说明", false);

    // 诊断信息：只读灰色子菜单，5 条 MF_GRAYED 灰项，不可点击；灰项用独立 id
    // ID_DIAG_VER..ID_DIAG_INTERVAL（119-123），不复用 ID_CONFIG_FAIL——同一菜单里堆 5 个
    // 同 id 会让按 id 反查只命中第一项。灰项不进 apply_menu 分派。两条只读 API 只在
    // 菜单展开这一刻查询一次，不进定时器回调、不进每帧绘制。
    let awareness = process_dpi_awareness();
    let win_dpi = window_dpi(hwnd);
    let diag = CreatePopupMenu();
    if !diag.is_null() {
        let rows: [(u32, String); 5] = [
            (ID_DIAG_VER, format!("版本：{}", diagnose::format_version(env!("CARGO_PKG_VERSION")))),
            (ID_DIAG_TARGET, format!("构建：{}", diagnose::format_target())),
            (ID_DIAG_AWARE, format!("DPI 感知：{}", diagnose::format_awareness(awareness))),
            (ID_DIAG_DPI, format!("显示器 DPI：{}", diagnose::format_dpi(win_dpi))),
            (ID_DIAG_INTERVAL, format!("刷新间隔：{}", diagnose::format_interval(o.interval_ms))),
        ];
        for (id, row) in rows {
            let row_t = wide(&row);
            AppendMenuW(diag, MF_GRAYED, id as usize, row_t.as_ptr());
        }
        AppendMenuW(diag, MF_SEPARATOR, 0, t.as_ptr());
        let copy_t = wide("复制诊断信息");
        AppendMenuW(diag, MF_STRING, ID_DIAG_COPY as usize, copy_t.as_ptr());
        let diag_t = wide("诊断信息");
        AppendMenuW(menu, MF_POPUP, diag as usize, diag_t.as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, t.as_ptr());
    let (show_config, show_autostart) = menu_notes(config_failed, autostart_failed);
    // 两条灰条共用 ID_CONFIG_FAIL 占位 id：均 MF_GRAYED 不可点、apply_menu 从不匹配，
    // 共用为有意安排（见该常量上方注释），此处保持不拆。
    if show_config {
        let ft = wide("配置写入失败，详见 %TEMP%\\perfmon_panic.log");
        AppendMenuW(menu, MF_GRAYED, ID_CONFIG_FAIL as usize, ft.as_ptr());
    }
    if show_autostart {
        let ft = wide("开机自启写入失败（注册表权限受限），勾选未变更");
        AppendMenuW(menu, MF_GRAYED, ID_CONFIG_FAIL as usize, ft.as_ptr());
    }
    item!(menu, ID_EXIT, "退出", false);

    let mut p: POINT = z();
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        p.x,
        p.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    DestroyMenu(menu);
    if cmd > 0 { Some(cmd as u32) } else { None }
}

// --------------------------------------------------------------- window proc ------
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    if app_ptr().is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    match msg {
        WM_TIMER if w == TIMER_ID => {
            app().on_timer();
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => 0,
        WM_NCHITTEST => HTCLIENT,
        WM_LBUTTONDOWN => {
            let mut p: POINT = z();
            GetCursorPos(&mut p);
            let mut r: RECT = z();
            GetWindowRect(hwnd, &mut r);
            let a = app();
            a.dragging = true;
            a.drag_dx = p.x - r.left;
            a.drag_dy = p.y - r.top;
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE if w & MK_LBUTTON != 0 => {
            let mut p: POINT = z();
            GetCursorPos(&mut p);
            let dragging = app().dragging;
            if dragging {
                let (dx, dy) = {
                    let a = app();
                    (a.drag_dx, a.drag_dy)
                };
                app().move_to(p.x - dx, p.y - dy);
            }
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let (x, y, o) = {
                let a = app();
                a.dragging = false;
                (a.x, a.y, a.opts.clone())
            };
            app().config_failed = config_failed_after_save(save_config(&o, x, y));
            0
        }
        WM_LBUTTONDBLCLK => {
            let a = app();
            a.opts.compact = !a.opts.compact;
            a.redraw();
            let (x, y, o) = (a.x, a.y, a.opts.clone());
            a.config_failed = config_failed_after_save(save_config(&o, x, y));
            0
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            let (h, o, failed, auto_failed) = {
                let a = app();
                (a.hwnd, a.opts.clone(), a.config_failed, a.autostart_failed)
            };
            if let Some(id) = show_menu(h, &o, failed, auto_failed) {
                app().apply_menu(id);
            }
            0
        }
        WM_TRAY => {
            let low = (l & 0xFFFF) as u32;
            if low == WM_LBUTTONUP || low == WM_LBUTTONDBLCLK {
                let visible = app().visible;
                app().set_visible(!visible);
            } else if low == WM_RBUTTONUP || low == WM_CONTEXTMENU {
                let (h, o, failed, auto_failed) = {
                    let a = app();
                    (a.hwnd, a.opts.clone(), a.config_failed, a.autostart_failed)
                };
                if let Some(id) = show_menu(h, &o, failed, auto_failed) {
                    app().apply_menu(id);
                }
            }
            0
        }
        WM_DPICHANGED => {
            let a = app();
            // wParam 低 16 位 = 新 X DPI、高 16 位 = 新 Y DPI，取低 16 位。
            let nd = (w & 0xFFFF) as u32;
            let scale = if nd == 0 { system_scale() } else { crate::dpi::dpi_scale(nd) };
            if (scale - a.render.scale).abs() > 0.01 {
                if let Some(r) = Render::new(scale) {
                    a.render = r;
                    a.redraw();
                }
            }
            // lParam 是 RECT*（不是打包坐标）：只采纳系统建议的位置；建议宽高自留——本仓高度是
            // 动态 used_h，套系统建议高度会裁内容。move_to 走 SWP_NOSIZE 摆位并同步回写 x/y。
            if l != 0 {
                let r = l as *const RECT;
                if let Some((x, y, _, _)) =
                    crate::dpi::suggested_rect((*r).left, (*r).top, (*r).right, (*r).bottom)
                {
                    a.move_to(x, y);
                }
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

// ------------------------------------------------------------------- startup -----
fn work_area() -> RECT {
    unsafe {
        let mut r: RECT = z();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as *mut c_void, 0) == 0 {
            r.left = 0;
            r.top = 0;
            r.right = GetSystemMetrics(SM_CXSCREEN);
            r.bottom = GetSystemMetrics(SM_CYSCREEN);
        }
        r
    }
}

fn default_position(w: i32) -> (i32, i32) {
    let r = work_area();
    (r.right - w - 12, r.top + 12)
}

fn system_scale() -> f32 {
    unsafe {
        let dc = GetDC(NULL as HWND);
        let dpi = GetDeviceCaps(dc, LOGPIXELSX);
        ReleaseDC(NULL as HWND, dc);
        (dpi as f32 / 96.0).clamp(0.75, 3.0)
    }
}

// 保留基线 b"…\0" 空终止字面量，维持 1.70 基线工具链门槛。
#[allow(clippy::manual_c_str_literals)]
fn enable_dpi_awareness() {
    unsafe {
        let lib = LoadLibraryW(wide("user32.dll").as_ptr());
        if !lib.is_null() {
            let p = GetProcAddress(lib, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if !p.is_null() {
                type SetCtx = unsafe extern "system" fn(*mut c_void) -> BOOL;
                let f: SetCtx = std::mem::transmute_copy(&p);
                if f(-4isize as *mut c_void) != 0 {
                    return;
                }
            }
        }
        SetProcessDPIAware();
    }
}

/// 启动时按窗口实际所在显示器的 DPI 纠偏一次。
///
/// `GetDpiForWindow` 最低 Win10 1607，动态从 user32 解析：拿不到函数、返回 0 或折算后
/// 与现有 scale 差 ≤ 0.01 时，保留传入的 render 原样返回。这里只重建绘图资源，
/// 不做任何 SetWindowPos 定位调整（多屏定位是冻结项）。
unsafe fn correct_render_dpi(hwnd: HWND, render: Render) -> Render {
    let lib = LoadLibraryW(wide("user32.dll").as_ptr());
    if lib.is_null() {
        return render;
    }
    let p = GetProcAddress(lib, b"GetDpiForWindow\0".as_ptr());
    if p.is_null() {
        return render;
    }
    type GetDpi = unsafe extern "system" fn(HWND) -> u32;
    let f: GetDpi = std::mem::transmute_copy(&p);
    let dpi = f(hwnd);
    if dpi == 0 {
        return render;
    }
    let scale = crate::dpi::dpi_scale(dpi);
    if (scale - render.scale).abs() <= 0.01 {
        return render;
    }
    match Render::new(scale) {
        Some(r) => r,
        None => render,
    }
}

/// 查询当前进程的 DPI 感知枚举。
///
/// `GetProcessDpiAwareness` 属 shcore.dll（最低 Win8.1），按既有范本动态解析：拿不到库 / 函数、
/// HRESULT 非 S_OK(0)、或写回枚举值越界（>2）一律返回 `None` → 界面「不可用」。
/// 句柄用 `GetCurrentProcess()` 伪句柄：无需 `OpenProcess`/`CloseHandle`，也不涉及权限申请。
unsafe fn process_dpi_awareness() -> Option<u32> {
    let lib = LoadLibraryW(wide("shcore.dll").as_ptr());
    if lib.is_null() {
        return None;
    }
    let p = GetProcAddress(lib, b"GetProcessDpiAwareness\0".as_ptr());
    if p.is_null() {
        return None;
    }
    type GetAware = unsafe extern "system" fn(HANDLE, *mut u32) -> i32;
    let f: GetAware = std::mem::transmute_copy(&p);
    let mut value: u32 = 0;
    let hr = f(GetCurrentProcess(), &mut value);
    if hr != 0 {
        return None;
    }
    if value > 2 {
        return None;
    }
    Some(value)
}

/// 查询窗口所在显示器的 DPI（只读展示：不据此重建 Render、不做任何摆位）。
///
/// `GetDpiForWindow` 最低 Win10 1607，动态从 user32 解析；拿不到函数或返回 0 → `None`。
unsafe fn window_dpi(hwnd: HWND) -> Option<u32> {
    let lib = LoadLibraryW(wide("user32.dll").as_ptr());
    if lib.is_null() {
        return None;
    }
    let p = GetProcAddress(lib, b"GetDpiForWindow\0".as_ptr());
    if p.is_null() {
        return None;
    }
    type GetDpi = unsafe extern "system" fn(HWND) -> u32;
    let f: GetDpi = std::mem::transmute_copy(&p);
    let dpi = f(hwnd);
    if dpi == 0 {
        None
    } else {
        Some(dpi)
    }
}

/// 把诊断文本以 `CF_UNICODETEXT` 写进剪贴板。单次尝试、不重试、不 `Sleep`；失败走调用方
/// 留痕，不弹 MsgBox。
///
/// 所有权要点：`SetClipboardData` 成功后系统接管内存块，本函数**不再 `GlobalFree`**，也不再
/// 解引用锁定指针；仅在失败路径释放已分配的句柄。顺序固定为
/// OpenClipboard → EmptyClipboard → GlobalAlloc → GlobalLock → 拷贝 → GlobalUnlock
/// → SetClipboardData → CloseClipboard（Unlock 必须在 SetClipboardData 之前）。
unsafe fn copy_diag_to_clipboard(hwnd: HWND, text: &str) -> bool {
    // 含尾 NUL 的 UTF-16 单元；bytes 是字节数（每单元 2 字节）。
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0u16)).collect();
    let bytes = units.len() * 2;

    // 1. OpenClipboard：失败时剪贴板从未打开，不需要配对关闭。
    if OpenClipboard(hwnd) == 0 {
        return false;
    }
    // 2. EmptyClipboard：已打开，失败必须配对关闭。
    if EmptyClipboard() == 0 {
        CloseClipboard();
        return false;
    }
    // 3. GlobalAlloc：分配失败无句柄可释放。
    let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
    if h.is_null() {
        CloseClipboard();
        return false;
    }
    // 4. GlobalLock：锁失败释放已分配句柄。
    let p = GlobalLock(h);
    if p.is_null() {
        GlobalFree(h);
        CloseClipboard();
        return false;
    }
    std::ptr::copy_nonoverlapping(units.as_ptr(), p as *mut u16, units.len());
    // 锁计数 -1；返回值不据此重试（本流程 Lock/Unlock 各一次）。
    GlobalUnlock(h);
    // 5. SetClipboardData：失败释放句柄；成功则 h 所有权移交系统，禁止再释放。
    if SetClipboardData(CF_UNICODETEXT, h).is_null() {
        GlobalFree(h);
        CloseClipboard();
        return false;
    }
    CloseClipboard();
    true
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("PerfMon panic: {}\n", info);
        let path = std::env::temp_dir().join("perfmon_panic.log");
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = std::io::Write::write_all(&mut f, text.as_bytes());
        }
    }));

    unsafe {
        enable_dpi_awareness();
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);

        let mutex = CreateMutexW(NULL, TRUE, wide("Local\\RustPerfMonitorSingleton").as_ptr());
        if mutex.is_null() {
            let t = wide("无法创建单实例互斥体，程序退出。");
            let c = wide("PerfMon");
            MessageBoxW(NULL as HWND, t.as_ptr(), c.as_ptr(), MB_OK);
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let t = wide("PerfMon 已经在运行中（查看屏幕右上角或系统托盘）。");
            let c = wide("PerfMon");
            MessageBoxW(NULL as HWND, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONINFORMATION);
            CloseHandle(mutex);
            return;
        }
    }

    let scale = system_scale();
    let (mut x, mut y, opts) = load_config();
    let Some(render) = Render::new(scale) else {
        unsafe {
            let t = wide("无法创建绘图资源，程序退出。");
            let c = wide("PerfMon");
            MessageBoxW(NULL as HWND, t.as_ptr(), c.as_ptr(), MB_OK);
        }
        return;
    };
    let wa = work_area();
    if x == i32::MIN || y == i32::MIN || x < wa.left - 200 || x > wa.right - 40 || y < wa.top - 200 || y > wa.bottom - 40 {
        (x, y) = default_position(render.w);
    }

    let mut sampler = Sampler::new(opts.gpu);
    // Prime the delta-based counters so the very first frame shows real numbers.
    let _ = sampler.sample(true, opts.gpu, opts.disk_io);
    unsafe { Sleep(180) };
    let metrics = sampler.sample(true, opts.gpu, opts.disk_io);

    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls_name = wide("PerfMonWindowClass");
        let title = wide("PerfMon");
        let mut wc: WNDCLASSEXW = z();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as UINT;
        wc.style = CS_DBLCLKS;
        wc.lpfnWndProc = Some(wnd_proc as WndProc);
        wc.hInstance = hinst;
        wc.hCursor = LoadCursorW(NULL as HINSTANCE, IDC_ARROW as *const WCHAR);
        wc.lpszClassName = cls_name.as_ptr();
        if RegisterClassExW(&wc) == 0 {
            let t = wide("窗口类注册失败。");
            let c = wide("PerfMon");
            MessageBoxW(NULL as HWND, t.as_ptr(), c.as_ptr(), MB_OK);
            return;
        }
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if opts.topmost {
            ex |= WS_EX_TOPMOST;
        }
        let hwnd = CreateWindowExW(
            ex,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            x,
            y,
            render.w,
            (720.0 * scale) as i32,
            NULL as HWND,
            NULL,
            hinst,
            NULL,
        );
        if hwnd.is_null() {
            let t = wide("窗口创建失败。");
            let c = wide("PerfMon");
            MessageBoxW(NULL as HWND, t.as_ptr(), c.as_ptr(), MB_OK);
            return;
        }
        // 窗口创建成功后、首次 redraw 前，按所在显示器 DPI 纠偏一次（配置文件把窗口
        // 恢复到另一台不同缩放比例的显示器时，system_scale() 取的主显示器 DPI 可能偏）。
        let render = correct_render_dpi(hwnd, render);

        let icon = LoadIconW(NULL as HINSTANCE, IDI_APPLICATION as *const WCHAR);
        if icon.is_null() {
            log_config_failure("托盘图标加载失败（LoadIconW 返回 NULL），托盘退化为无图标");
        }
        let app_box = Box::new(App {
            hwnd,
            render,
            sampler,
            opts,
            metrics,
            icon,
            dragging: false,
            drag_dx: 0,
            drag_dy: 0,
            x,
            y,
            tick: 0,
            visible: true,
            config_failed: false,
            autostart_failed: false,
            tip_failed: false,
            net_unreliable_prev: false,
        });
        APP_PTR = Box::into_raw(app_box);

        let a = app();
        a.tray(NIM_ADD, "PerfMon 正在监控");
        a.refresh_timer();
        ShowWindow(hwnd, SW_SHOW);
        a.redraw();

        loop {
            let mut msg: MSG = z();
            let r = GetMessageW(&mut msg, NULL as HWND, 0, 0);
            if r <= 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let a = app();
        a.tray(NIM_DELETE, "");
        let (cx, cy, co) = (a.x, a.y, a.opts.clone());
        // 退出前不再更新菜单标志：进程即将退出，无消费者；ini 里也不含这两个标志，
        // 下次启动由注册表重新探测自启态。此处仅保留 ini 落盘副作用。
        let _ = save_config(&co, cx, cy);
        let p = app_ptr();
        APP_PTR = std::ptr::null_mut();
        drop(Box::from_raw(p));
    }
}

#[cfg(test)]
mod tip_tests {
    use super::{config_failed_after_save, menu_notes, should_refresh_tip};

    #[test]
    fn no_flip_non_decimal_is_false() {
        // ① 未翻转且非整十 → false
        assert!(!should_refresh_tip(false, false, 1));
        assert!(!should_refresh_tip(true, true, 11));
    }

    #[test]
    fn no_flip_decimal_is_true() {
        // ② 未翻转但整十 → true
        assert!(should_refresh_tip(false, false, 10));
        assert!(should_refresh_tip(true, true, 20));
    }

    #[test]
    fn config_failed_after_save_inverts() {
        // 写盘成功 → 不置失败；写盘失败 → 置失败。
        assert!(!config_failed_after_save(true));
        assert!(config_failed_after_save(false));
    }

    #[test]
    fn menu_notes_four_states() {
        // ① 都 false；② 只有 config；③ 只有 autostart；④ 两个都真。两条独立，可同时出现。
        assert_eq!(menu_notes(false, false), (false, false));
        assert_eq!(menu_notes(true, false), (true, false));
        assert_eq!(menu_notes(false, true), (false, true));
        assert_eq!(menu_notes(true, true), (true, true));
    }

    #[test]
    fn flip_either_direction_is_true() {
        // ③④ 翻转两个方向（false→true、true→false），无论整十与否都 true
        assert!(should_refresh_tip(false, true, 1));
        assert!(should_refresh_tip(false, true, 13));
        assert!(should_refresh_tip(true, false, 3));
        assert!(should_refresh_tip(true, false, 20));
    }
}
