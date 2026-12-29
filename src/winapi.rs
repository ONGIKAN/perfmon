//! Raw Win32 FFI. Intentionally crate-free: the whole program links only against
//! system DLLs that ship with Windows. This keeps the binary tiny and startup instant.
// 类型别名沿用 Win32 原名（HANDLE/BOOL/DWORD…），跨语言对齐需要，不做驼峰改写；仅本模块局部放行。
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HDC = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HBITMAP = HGDIOBJ;
pub type HFONT = HGDIOBJ;
pub type HBRUSH = HGDIOBJ;
pub type HPEN = HGDIOBJ;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HMENU = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HKEY = *mut c_void;
pub type HMODULE = *mut c_void;
pub type BOOL = i32;
pub type DWORD = u32;
pub type UINT = u32;
pub type ULONG = u32;
pub type LONG = i32;
pub type WORD = u16;
pub type BYTE = u8;
pub type WCHAR = u16;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type SIZE_T = usize;
pub type COLORREF = u32;
pub type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

pub const NULL: *mut c_void = std::ptr::null_mut();
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

// ---- window styles / messages -------------------------------------------------
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const CS_DBLCLKS: u32 = 0x0008;
pub const SW_SHOW: i32 = 5;
pub const SW_HIDE: i32 = 0;
pub const HWND_TOPMOST: HWND = -1isize as HWND;
pub const HWND_NOTOPMOST: HWND = -2isize as HWND;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_NOZORDER: u32 = 0x0004;

pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_SYSCOMMAND: u32 = 0x0112;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_NCHITTEST: u32 = 0x0084;
pub const WM_CONTEXTMENU: u32 = 0x007B;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_USER: u32 = 0x0400;
pub const HTCLIENT: LRESULT = 1;
pub const MK_LBUTTON: usize = 0x0001;
pub const IDC_ARROW: usize = 32512;
pub const IDI_APPLICATION: usize = 32512;

// ---- menus ---------------------------------------------------------------------
pub const MF_STRING: u32 = 0x0000;
pub const MF_SEPARATOR: u32 = 0x0800;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_POPUP: u32 = 0x0010;
pub const MF_GRAYED: u32 = 0x0001;
pub const TPM_LEFTALIGN: u32 = 0x0000;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_NONOTIFY: u32 = 0x0080;
pub const TPM_RETURNCMD: u32 = 0x0100;

// ---- clipboard / global memory --------------------------------------------------
pub const GMEM_MOVEABLE: UINT = 0x0002;
pub const CF_UNICODETEXT: UINT = 13;

// ---- tray ----------------------------------------------------------------------
pub const NIM_ADD: DWORD = 0;
pub const NIM_MODIFY: DWORD = 1;
pub const NIM_DELETE: DWORD = 2;
pub const NIF_MESSAGE: UINT = 0x0001;
pub const NIF_ICON: UINT = 0x0002;
pub const NIF_TIP: UINT = 0x0004;

// ---- GDI / layered ------------------------------------------------------------
pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: UINT = 0;
pub const AC_SRC_OVER: BYTE = 0;
pub const AC_SRC_ALPHA: BYTE = 1;
pub const ULW_ALPHA: DWORD = 0x0000_0002;
pub const TRANSPARENT: i32 = 1;
pub const DT_LEFT: u32 = 0x0000;
pub const DT_RIGHT: u32 = 0x0002;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_NOPREFIX: u32 = 0x0800;
pub const DT_END_ELLIPSIS: u32 = 0x8000;
pub const DT_CALCRECT: u32 = 0x0400;
pub const PS_SOLID: i32 = 0;
pub const FW_NORMAL: LONG = 400;
pub const FW_BOLD: LONG = 700;
pub const DEFAULT_CHARSET: BYTE = 1;
pub const OUT_TT_PRECIS: BYTE = 4;
pub const CLIP_DEFAULT_PRECIS: BYTE = 0;
pub const ANTIALIASED_QUALITY: BYTE = 4;
pub const DEFAULT_PITCH: BYTE = 0;
pub const FF_DONTCARE: BYTE = 0;
pub const LOGPIXELSX: i32 = 88;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SPI_GETWORKAREA: u32 = 0x0030;

// ---- processes / system --------------------------------------------------------
pub const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
pub const PROCESS_QUERY_INFORMATION: DWORD = 0x0400;
pub const PROCESS_VM_READ: DWORD = 0x0010;
pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
pub const MAX_PATH: usize = 260;
pub const BELOW_NORMAL_PRIORITY_CLASS: DWORD = 0x0000_4000;
pub const ERROR_ALREADY_EXISTS: DWORD = 183;
pub const ERROR_INSUFFICIENT_BUFFER: DWORD = 122;
pub const ERROR_SUCCESS: DWORD = 0;
pub const STILL_ACTIVE: DWORD = 259;
pub const DRIVE_FIXED: DWORD = 3;
pub const FILE_SHARE_READ: DWORD = 1;
pub const FILE_SHARE_WRITE: DWORD = 2;
pub const OPEN_EXISTING: DWORD = 3;
pub const FILE_ATTRIBUTE_NORMAL: DWORD = 0x80;
pub const IOCTL_DISK_PERFORMANCE: DWORD = 0x0007_0020;
pub const IF_TYPE_SOFTWARE_LOOPBACK: DWORD = 24;
pub const IF_OPER_STATUS_OPERATIONAL: DWORD = 5;
pub const NO_SYSTEM_BATTERY: u8 = 128;
pub const SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION: u32 = 8;
pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002usize as HKEY;
pub const KEY_QUERY_VALUE: DWORD = 0x0001;
pub const KEY_SET_VALUE: DWORD = 0x0002;
pub const KEY_READ: DWORD = 0x0002_0019;
pub const KEY_WRITE: DWORD = 0x0002_0006;
pub const REG_SZ: DWORD = 1;
pub const REG_DWORD: DWORD = 4;

// ---------------------------------------------------------------- structures ----
#[repr(C)]
#[derive(Clone, Copy)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SIZE {
    pub cx: LONG,
    pub cy: LONG,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FILETIME {
    pub low: DWORD,
    pub high: DWORD,
}
impl FILETIME {
    pub fn value(&self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}
#[repr(C)]
pub struct MEMORYSTATUSEX {
    pub dwLength: DWORD,
    pub dwMemoryLoad: DWORD,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}
#[repr(C)]
pub struct SYSTEM_INFO {
    pub wProcessorArchitecture: WORD,
    pub wReserved: WORD,
    pub dwPageSize: DWORD,
    pub lpMinimumApplicationAddress: *mut c_void,
    pub lpMaximumApplicationAddress: *mut c_void,
    pub dwActiveProcessorMask: usize,
    pub dwNumberOfProcessors: DWORD,
    pub dwProcessorType: DWORD,
    pub dwAllocationGranularity: DWORD,
    pub wProcessorLevel: WORD,
    pub wProcessorRevision: WORD,
}
#[repr(C)]
pub struct PROCESSENTRY32W {
    pub dwSize: DWORD,
    pub cntUsage: DWORD,
    pub th32ProcessID: DWORD,
    pub th32DefaultHeapID: usize,
    pub th32ModuleID: DWORD,
    pub cntThreads: DWORD,
    pub th32ParentProcessID: DWORD,
    pub pcPriClassBase: LONG,
    pub dwFlags: DWORD,
    pub szExeFile: [WCHAR; MAX_PATH],
}
#[repr(C)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: SIZE_T,
    pub WorkingSetSize: SIZE_T,
    pub QuotaPeakPagedPoolUsage: SIZE_T,
    pub QuotaPagedPoolUsage: SIZE_T,
    pub QuotaPeakNonPagedPoolUsage: SIZE_T,
    pub QuotaNonPagedPoolUsage: SIZE_T,
    pub PagefileUsage: SIZE_T,
    pub PeakPagefileUsage: SIZE_T,
}
#[repr(C)]
pub struct PERFORMANCE_INFORMATION {
    pub cb: DWORD,
    pub CommitTotal: SIZE_T,
    pub CommitLimit: SIZE_T,
    pub CommitPeak: SIZE_T,
    pub PhysicalTotal: SIZE_T,
    pub PhysicalAvailable: SIZE_T,
    pub SystemCache: SIZE_T,
    pub KernelTotal: SIZE_T,
    pub KernelPaged: SIZE_T,
    pub KernelNonpaged: SIZE_T,
    pub PageSize: SIZE_T,
    pub HandleCount: DWORD,
    pub ProcessCount: DWORD,
    pub ThreadCount: DWORD,
}
#[repr(C)]
pub struct SYSTEM_POWER_STATUS {
    pub ACLineStatus: BYTE,
    pub BatteryFlag: BYTE,
    pub BatteryLifePercent: BYTE,
    pub SystemStatusFlag: BYTE,
    pub BatteryLifeTime: DWORD,
    pub BatteryFullLifeTime: DWORD,
}
#[repr(C)]
pub struct IO_COUNTERS {
    pub ReadOperationCount: u64,
    pub WriteOperationCount: u64,
    pub OtherOperationCount: u64,
    pub ReadTransferCount: u64,
    pub WriteTransferCount: u64,
    pub OtherTransferCount: u64,
}
/// SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION (48 bytes on x64).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SysProcPerf {
    pub IdleTime: i64,
    pub KernelTime: i64,
    pub UserTime: i64,
    pub DpcTime: i64,
    pub InterruptTime: i64,
    pub InterruptCount: ULONG,
}
/// MIB_IFROW (604 bytes). Only the octet counters are used; layout must still be exact.
#[repr(C)]
pub struct MIB_IFROW {
    pub wszName: [WCHAR; 256],
    pub dwIndex: DWORD,
    pub dwType: DWORD,
    pub dwMtu: DWORD,
    pub dwSpeed: DWORD,
    pub dwPhysAddrLen: DWORD,
    pub bPhysAddr: [BYTE; 8],
    pub dwAdminStatus: DWORD,
    pub dwOperStatus: DWORD,
    pub dwLastChange: DWORD,
    pub dwInOctets: DWORD,
    pub dwInUcastPkts: DWORD,
    pub dwInNUcastPkts: DWORD,
    pub dwInDiscards: DWORD,
    pub dwInErrors: DWORD,
    pub dwInUnknownProtos: DWORD,
    pub dwOutOctets: DWORD,
    pub dwOutUcastPkts: DWORD,
    pub dwOutNUcastPkts: DWORD,
    pub dwOutDiscards: DWORD,
    pub dwOutErrors: DWORD,
    pub dwOutQLen: DWORD,
}
#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: Option<WndProc>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const WCHAR,
    pub lpszClassName: *const WCHAR,
    pub hIconSm: HICON,
}
#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
    pub lPrivate: DWORD,
}
#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}
#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [DWORD; 3],
}
#[repr(C)]
pub struct BLENDFUNCTION {
    pub BlendOp: BYTE,
    pub BlendFlags: BYTE,
    pub SourceConstantAlpha: BYTE,
    pub AlphaFormat: BYTE,
}
#[repr(C)]
pub struct LOGFONTW {
    pub lfHeight: LONG,
    pub lfWidth: LONG,
    pub lfEscapement: LONG,
    pub lfOrientation: LONG,
    pub lfWeight: LONG,
    pub lfItalic: BYTE,
    pub lfUnderline: BYTE,
    pub lfStrikeOut: BYTE,
    pub lfCharSet: BYTE,
    pub lfOutPrecision: BYTE,
    pub lfClipPrecision: BYTE,
    pub lfQuality: BYTE,
    pub lfPitchAndFamily: BYTE,
    pub lfFaceName: [WCHAR; 32],
}
#[repr(C)]
pub struct SYSTEMTIME {
    pub wYear: WORD,
    pub wMonth: WORD,
    pub wDayOfWeek: WORD,
    pub wDay: WORD,
    pub wHour: WORD,
    pub wMinute: WORD,
    pub wSecond: WORD,
    pub wMilliseconds: WORD,
}
#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub uTimeoutOrVersion: UINT,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: [BYTE; 16],
    pub hBalloonIcon: HICON,
}

// ------------------------------------------------------------------ kernel32 ----
#[link(name = "kernel32")]
extern "system" {
    pub fn GetSystemTimes(idle: *mut FILETIME, kernel: *mut FILETIME, user: *mut FILETIME) -> BOOL;
    pub fn GlobalMemoryStatusEx(buf: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn GetTickCount64() -> u64;
    pub fn GetSystemInfo(info: *mut SYSTEM_INFO);
    pub fn GetLogicalDriveStringsW(len: DWORD, buf: *mut WCHAR) -> DWORD;
    pub fn GetDriveTypeW(root: *const WCHAR) -> DWORD;
    pub fn GetDiskFreeSpaceExW(
        root: *const WCHAR,
        free_avail: *mut u64,
        total: *mut u64,
        total_free: *mut u64,
    ) -> BOOL;
    pub fn CreateToolhelp32Snapshot(flags: DWORD, pid: DWORD) -> HANDLE;
    pub fn Process32FirstW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn Process32NextW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn OpenProcess(access: DWORD, inherit: BOOL, pid: DWORD) -> HANDLE;
    pub fn GetProcessTimes(
        h: HANDLE,
        creation: *mut FILETIME,
        exit: *mut FILETIME,
        kernel: *mut FILETIME,
        user: *mut FILETIME,
    ) -> BOOL;
    pub fn GetProcessIoCounters(h: HANDLE, counters: *mut IO_COUNTERS) -> BOOL;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn SetPriorityClass(h: HANDLE, class: DWORD) -> BOOL;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn CreateFileW(
        name: *const WCHAR,
        access: DWORD,
        share: DWORD,
        sa: *mut c_void,
        disposition: DWORD,
        flags: DWORD,
        template: HANDLE,
    ) -> HANDLE;
    pub fn DeviceIoControl(
        h: HANDLE,
        code: DWORD,
        in_buf: *mut c_void,
        in_size: DWORD,
        out_buf: *mut c_void,
        out_size: DWORD,
        returned: *mut DWORD,
        overlapped: *mut c_void,
    ) -> BOOL;
    pub fn GetModuleHandleW(name: *const WCHAR) -> HMODULE;
    pub fn LoadLibraryW(name: *const WCHAR) -> HMODULE;
    pub fn GetProcAddress(h: HMODULE, name: *const u8) -> *mut c_void;
    pub fn FreeLibrary(h: HMODULE) -> BOOL;
    pub fn GetLastError() -> DWORD;
    pub fn CreateMutexW(sa: *mut c_void, initial: BOOL, name: *const WCHAR) -> HANDLE;
    pub fn GetSystemPowerStatus(status: *mut SYSTEM_POWER_STATUS) -> BOOL;
    pub fn GetComputerNameW(buf: *mut WCHAR, size: *mut DWORD) -> BOOL;
    pub fn Sleep(ms: DWORD);
    pub fn GetProcessHandleCount(h: HANDLE, count: *mut DWORD) -> BOOL;
    pub fn GetSystemTimeAsFileTime(ft: *mut FILETIME);
    pub fn GetLocalTime(st: *mut SYSTEMTIME);
    pub fn QueryFullProcessImageNameW(
        h: HANDLE,
        flags: DWORD,
        buf: *mut WCHAR,
        size: *mut DWORD,
    ) -> BOOL;
    pub fn GlobalAlloc(uFlags: UINT, dwBytes: SIZE_T) -> HANDLE;
    pub fn GlobalLock(hMem: HANDLE) -> *mut c_void;
    pub fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    pub fn GlobalFree(hMem: HANDLE) -> HANDLE;
}

// --------------------------------------------------------------------- psapi ----
#[link(name = "psapi")]
extern "system" {
    pub fn GetPerformanceInfo(info: *mut PERFORMANCE_INFORMATION, size: DWORD) -> BOOL;
    pub fn GetProcessMemoryInfo(h: HANDLE, counters: *mut PROCESS_MEMORY_COUNTERS, size: DWORD) -> BOOL;
}

// ------------------------------------------------------------------ iphlpapi ----
#[link(name = "iphlpapi")]
extern "system" {
    pub fn GetIfTable(table: *mut c_void, size: *mut DWORD, order: BOOL) -> DWORD;
}

// ------------------------------------------------------------------- advapi32 ----
#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(
        key: HKEY,
        subkey: *const WCHAR,
        options: DWORD,
        access: DWORD,
        result: *mut HKEY,
    ) -> LONG;
    pub fn RegQueryValueExW(
        key: HKEY,
        name: *const WCHAR,
        reserved: *mut DWORD,
        kind: *mut DWORD,
        data: *mut BYTE,
        size: *mut DWORD,
    ) -> LONG;
    pub fn RegSetValueExW(
        key: HKEY,
        name: *const WCHAR,
        reserved: DWORD,
        kind: DWORD,
        data: *const BYTE,
        size: DWORD,
    ) -> LONG;
    pub fn RegDeleteValueW(key: HKEY, name: *const WCHAR) -> LONG;
    pub fn RegCloseKey(key: HKEY) -> LONG;
}

// --------------------------------------------------------------------- user32 ----
#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(cls: *const WNDCLASSEXW) -> WORD;
    pub fn CreateWindowExW(
        ex_style: DWORD,
        class: *const WCHAR,
        title: *const WCHAR,
        style: DWORD,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    pub fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    pub fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> BOOL;
    pub fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn GetCursorPos(pt: *mut POINT) -> BOOL;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn SetTimer(hwnd: HWND, id: usize, elapse: UINT, timer_proc: *mut c_void) -> usize;
    pub fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn DefWindowProcW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn PostQuitMessage(code: i32);
    pub fn PostMessageW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> BOOL;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    pub fn UpdateLayeredWindow(
        hwnd: HWND,
        dst_dc: HDC,
        dst_pos: *const POINT,
        size: *const SIZE,
        src_dc: HDC,
        src_pos: *const POINT,
        color_key: COLORREF,
        blend: *const BLENDFUNCTION,
        flags: DWORD,
    ) -> BOOL;
    pub fn LoadIconW(instance: HINSTANCE, resource: *const WCHAR) -> HICON;
    pub fn LoadCursorW(instance: HINSTANCE, resource: *const WCHAR) -> HCURSOR;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn SystemParametersInfoW(
        action: u32,
        param: u32,
        data: *mut c_void,
        winini: u32,
    ) -> BOOL;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: u32, id: usize, text: *const WCHAR) -> BOOL;
    pub fn CheckMenuItem(menu: HMENU, id: u32, flags: u32) -> DWORD;
    pub fn TrackPopupMenu(
        menu: HMENU,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: HWND,
        rect: *const RECT,
    ) -> i32;
    pub fn DestroyMenu(menu: HMENU) -> BOOL;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn MessageBoxW(hwnd: HWND, text: *const WCHAR, caption: *const WCHAR, kind: u32) -> i32;
    pub fn GetSystemMenu(hwnd: HWND, revert: BOOL) -> HMENU;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn SetProcessDPIAware() -> BOOL;
    pub fn FillRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    pub fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
    pub fn CloseClipboard() -> BOOL;
}

// ---------------------------------------------------------------------- gdi32 ----
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn DeleteDC(dc: HDC) -> BOOL;
    pub fn CreateDIBSection(
        dc: HDC,
        info: *const BITMAPINFO,
        usage: UINT,
        bits: *mut *mut c_void,
        section: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
    pub fn SelectObject(dc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    pub fn CreateFontIndirectW(font: *const LOGFONTW) -> HFONT;
    pub fn SetTextColor(dc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetBkMode(dc: HDC, mode: i32) -> i32;
    pub fn DrawTextW(
        dc: HDC,
        text: *const WCHAR,
        count: i32,
        rect: *mut RECT,
        format: u32,
    ) -> i32;
    pub fn GetTextExtentPoint32W(dc: HDC, text: *const WCHAR, count: i32, size: *mut SIZE) -> BOOL;
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn CreatePen(style: i32, width: i32, color: COLORREF) -> HPEN;
    pub fn Rectangle(dc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
    pub fn MoveToEx(dc: HDC, x: i32, y: i32, prev: *mut POINT) -> BOOL;
    pub fn LineTo(dc: HDC, x: i32, y: i32) -> BOOL;
    pub fn GetDeviceCaps(dc: HDC, index: i32) -> i32;
    pub fn GdiFlush() -> BOOL;
}

// -------------------------------------------------------------------- shell32 ----
#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(action: DWORD, data: *mut NOTIFYICONDATAW) -> BOOL;
}

// ------------------------------------------------------------------- helpers -----
pub fn wide(s: &str) -> Vec<WCHAR> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[WCHAR]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Zero-initialised Win32 struct. Every struct above is POD and null/zero is valid.
pub unsafe fn z<T>() -> T {
    std::mem::zeroed()
}

/// Get a Unicode registry string (REG_SZ / REG_EXPAND_SZ).
// P11（注册表类型校验）属本轮明确不做的范围；保留基线 chunks_exact(2) 写法，尾字节按丢失处理。
#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn reg_string(root: HKEY, path: &str, name: &str) -> Option<String> {
    unsafe {
        let mut key: HKEY = NULL;
        let p = wide(path);
        if RegOpenKeyExW(root, p.as_ptr(), 0, KEY_QUERY_VALUE | KEY_READ, &mut key) != 0 {
            return None;
        }
        let n = wide(name);
        let mut size: DWORD = 0;
        let mut kind: DWORD = 0;
        let r = RegQueryValueExW(key, n.as_ptr(), std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut size);
        if r != 0 || size == 0 || size > 64 * 1024 {
            RegCloseKey(key);
            return None;
        }
        let mut bytes = vec![0u8; size as usize];
        let r2 = RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            bytes.as_mut_ptr(),
            &mut size,
        );
        RegCloseKey(key);
        if r2 != 0 {
            return None;
        }
        let units: Vec<u16> = bytes[..size as usize]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Some(from_wide(&units))
    }
}

pub fn reg_dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
    unsafe {
        let mut key: HKEY = NULL;
        let p = wide(path);
        if RegOpenKeyExW(root, p.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) != 0 {
            return None;
        }
        let n = wide(name);
        let mut val: DWORD = 0;
        let mut size = std::mem::size_of::<DWORD>() as DWORD;
        let mut kind: DWORD = 0;
        let r = RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            &mut val as *mut _ as *mut BYTE,
            &mut size,
        );
        RegCloseKey(key);
        if r == 0 { Some(val) } else { None }
    }
}
