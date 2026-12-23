//! Metric collection. One pass per timer tick, no background threads, no polling loops.
//! Every subsystem is best-effort: if an API needs elevation or is unavailable on this
//! machine, the field degrades to "n/a" instead of breaking the whole monitor.
#![allow(non_snake_case)]

use crate::winapi::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Instant;

pub const HISTORY: usize = 60;

#[derive(Clone, Default)]
pub struct DiskInfo {
    pub letter: char,
    pub used: u64,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Default)]
pub struct GpuInfo {
    pub name: String,
    pub util: i32,
    pub mem_util: i32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub temp: i32,
    pub power_w: f32,
    pub fan: i32,
    pub clock: i32,
    pub mem_clock: i32,
    pub enc: i32,
    pub dec: i32,
    /// 占用率（核心 / 显存百分比）NVML 调用是否成功；失败对应字段在 UI 走 n/a，不用零值顶替。
    pub util_ok: bool,
    /// 显存 / 功耗 NVML 调用是否成功；失败对应字段在 UI 走 n/a，不用零值顶替。
    pub mem_ok: bool,
    pub power_ok: bool,
}

#[derive(Clone, Default)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub rss: u64,
    pub io_bps: u64,
}

#[derive(Clone, Default)]
pub struct BatteryInfo {
    pub percent: u8,
    pub ac: bool,
    pub charging: bool,
    pub remain_min: u32,
}

#[derive(Clone, Default)]
pub struct Histories {
    pub cpu: Vec<f32>,
    pub mem: Vec<f32>,
    pub gpu: Vec<f32>,
    pub disk_r: Vec<f64>,
    pub disk_w: Vec<f64>,
    pub net_d: Vec<f64>,
    pub net_u: Vec<f64>,
}

fn push<T: Copy>(v: &mut Vec<T>, x: T) {
    if v.len() >= HISTORY {
        v.remove(0);
    }
    v.push(x);
}

/// 关闭/不可用时不补 0：历史为空则跳过该帧，否则沿用上一帧值，避免曲线掉零断崖。
fn push_or_repeat<T: Copy>(v: &mut Vec<T>) {
    if let Some(&last) = v.last() {
        push(v, last);
    }
}

/// 磁盘已用容量：饱和减法，free > total 的异常上报不下溢绕回成超大值。
fn disk_used(total: u64, free: u64) -> u64 {
    total.saturating_sub(free)
}

#[derive(Clone, Default)]
pub struct Metrics {
    pub cpu_total: f32,
    pub cpu_cores: Vec<f32>,
    pub cpu_name: String,
    pub cpu_mhz: u32,
    pub logical_cpus: usize,
    pub mem_total: u64,
    pub mem_used: u64,
    pub mem_avail: u64,
    pub mem_load: f32,
    pub cache: u64,
    pub commit_total: u64,
    pub commit_limit: u64,
    pub disks: Vec<DiskInfo>,
    pub disk_read_bps: u64,
    pub disk_write_bps: u64,
    pub disk_io_ok: bool,
    pub net_down_bps: u64,
    pub net_up_bps: u64,
    pub net_session_down: u64,
    pub net_session_up: u64,
    pub net_if_count: usize,
    pub net_link_bps: u64,
    pub gpu: Option<GpuInfo>,
    pub processes: Vec<ProcInfo>,
    pub proc_count: u32,
    pub thread_count: u32,
    pub handle_count: u32,
    pub uptime_s: u64,
    pub battery: Option<BatteryInfo>,
    pub self_cpu: f32,
    pub self_rss: u64,
    pub sample_ms: f32,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub hist: Histories,
}

// ----------------------------------------------------------------------- NVML ----
mod nvml {
    use super::*;

    #[repr(C)]
    #[derive(Default)]
    struct Util {
        gpu: u32,
        memory: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct MemV2 {
        version: u32,
        pad: u32,
        total: u64,
        reserved: u64,
        free: u64,
        used: u64,
    }
    #[repr(C)]
    #[derive(Default)]
    struct MemV1 {
        total: u64,
        free: u64,
        used: u64,
    }

    type Init = unsafe extern "C" fn() -> i32;
    type Shutdown = unsafe extern "C" fn() -> i32;
    type GetCount = unsafe extern "C" fn(*mut u32) -> i32;
    type GetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
    type GetUtil = unsafe extern "C" fn(*mut c_void, *mut Util) -> i32;
    type GetMemV2 = unsafe extern "C" fn(*mut c_void, *mut MemV2) -> i32;
    type GetMemV1 = unsafe extern "C" fn(*mut c_void, *mut MemV1) -> i32;
    type GetTemp = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;
    type GetU32 = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
    type GetName = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32;
    type GetClock = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;
    type GetCodec = unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32) -> i32;

    unsafe fn sym<T: Copy>(lib: HMODULE, name: &[u8]) -> Option<T> {
        let p = GetProcAddress(lib, name.as_ptr());
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute_copy::<*mut c_void, T>(&p))
        }
    }

    pub struct Nvml {
        lib: HMODULE,
        dev: *mut c_void,
        name: String,
        shutdown: Option<Shutdown>,
        util: Option<GetUtil>,
        mem2: Option<GetMemV2>,
        mem1: Option<GetMemV1>,
        temp: Option<GetTemp>,
        power: Option<GetU32>,
        fan: Option<GetU32>,
        clock: Option<GetClock>,
        enc: Option<GetCodec>,
        dec: Option<GetCodec>,
        pub available: bool,
    }

    impl Nvml {
        pub fn disabled() -> Self {
            Nvml {
                lib: NULL,
                dev: NULL,
                name: String::new(),
                shutdown: None,
                util: None,
                mem2: None,
                mem1: None,
                temp: None,
                power: None,
                fan: None,
                clock: None,
                enc: None,
                dec: None,
                available: false,
            }
        }

        pub fn new() -> Self {
            unsafe {
                let path = wide("nvml.dll");
                let lib = LoadLibraryW(path.as_ptr());
                if lib.is_null() {
                    return Nvml::disabled();
                }
                let init: Option<Init> = sym(lib, b"nvmlInit_v2\0")
                    .or_else(|| sym(lib, b"nvmlInit\0"));
                let Some(init) = init else {
                    FreeLibrary(lib);
                    return Nvml::disabled();
                };
                if init() != 0 {
                    FreeLibrary(lib);
                    return Nvml::disabled();
                }
                let count: Option<GetCount> = sym(lib, b"nvmlDeviceGetCount_v2\0")
                    .or_else(|| sym(lib, b"nvmlDeviceGetCount\0"));
                let handle: Option<GetHandle> = sym(lib, b"nvmlDeviceGetHandleByIndex_v2\0")
                    .or_else(|| sym(lib, b"nvmlDeviceGetHandleByIndex\0"));
                let mut n: u32 = 0;
                if count.is_none() || handle.is_none() || count.unwrap()(&mut n) != 0 || n == 0 {
                    let sd: Option<Shutdown> = sym(lib, b"nvmlShutdown\0");
                    if let Some(sd) = sd { sd(); }
                    FreeLibrary(lib);
                    return Nvml::disabled();
                }
                let mut dev: *mut c_void = NULL;
                if handle.unwrap()(0, &mut dev) != 0 {
                    let sd: Option<Shutdown> = sym(lib, b"nvmlShutdown\0");
                    if let Some(sd) = sd { sd(); }
                    FreeLibrary(lib);
                    return Nvml::disabled();
                }

                let mut name = String::new();
                if let Some(f) = sym::<GetName>(lib, b"nvmlDeviceGetName\0") {
                    let mut buf = [0u8; 128];
                    if f(dev, buf.as_mut_ptr(), 128) == 0 {
                        let end = buf.iter().position(|&b| b == 0).unwrap_or(128);
                        name = String::from_utf8_lossy(&buf[..end]).trim().to_string();
                    }
                }
                if name.is_empty() {
                    name = "NVIDIA GPU".to_string();
                }

                Nvml {
                    lib,
                    dev,
                    name,
                    shutdown: sym(lib, b"nvmlShutdown\0"),
                    util: sym(lib, b"nvmlDeviceGetUtilizationRates\0"),
                    mem2: sym(lib, b"nvmlDeviceGetMemoryInfo_v2\0"),
                    mem1: sym(lib, b"nvmlDeviceGetMemoryInfo\0"),
                    temp: sym(lib, b"nvmlDeviceGetTemperature\0"),
                    power: sym(lib, b"nvmlDeviceGetPowerUsage\0"),
                    fan: sym(lib, b"nvmlDeviceGetFanSpeed\0"),
                    clock: sym(lib, b"nvmlDeviceGetClockInfo\0"),
                    enc: sym(lib, b"nvmlDeviceGetEncoderUtilization\0"),
                    dec: sym(lib, b"nvmlDeviceGetDecoderUtilization\0"),
                    available: true,
                }
            }
        }

        pub fn query(&self) -> Option<GpuInfo> {
            if !self.available {
                return None;
            }
            unsafe {
                let mut g = GpuInfo {
                    name: self.name.clone(),
                    temp: -1,
                    fan: -1,
                    clock: -1,
                    mem_clock: -1,
                    enc: -1,
                    dec: -1,
                    ..Default::default()
                };
                if let Some(f) = self.util {
                    let mut u = Util::default();
                    if f(self.dev, &mut u) == 0 {
                        g.util = u.gpu as i32;
                        g.mem_util = u.memory as i32;
                        g.util_ok = true;
                    }
                }
                // The v1 function is universally available; v2 needs a versioned
                // struct (nvmlMemory_v2_t) and is only used as a fallback.
                let mut got_mem = false;
                if let Some(f) = self.mem1 {
                    let mut m = MemV1::default();
                    if f(self.dev, &mut m) == 0 && m.total > 0 {
                        g.mem_total = m.total;
                        g.mem_used = m.used;
                        g.mem_ok = true;
                        got_mem = true;
                    }
                }
                if !got_mem {
                    if let Some(f) = self.mem2 {
                        let mut m = MemV2 {
                            version: (2u32 << 24) | std::mem::size_of::<MemV2>() as u32,
                            ..MemV2::default()
                        };
                        if f(self.dev, &mut m) == 0 {
                            g.mem_total = m.total;
                            g.mem_used = m.used;
                            g.mem_ok = true;
                        }
                    }
                }
                if let Some(f) = self.temp {
                    let mut t: u32 = 0;
                    if f(self.dev, 0, &mut t) == 0 {
                        g.temp = t as i32;
                    }
                }
                if let Some(f) = self.power {
                    let mut p: u32 = 0;
                    if f(self.dev, &mut p) == 0 {
                        g.power_w = p as f32 / 1000.0;
                        g.power_ok = true;
                    }
                }
                if let Some(f) = self.fan {
                    let mut s: u32 = 0;
                    if f(self.dev, &mut s) == 0 {
                        g.fan = s as i32;
                    }
                }
                if let Some(f) = self.clock {
                    // NVML_CLOCK_SM (1) is the meaningful core clock on modern GPUs;
                    // NVML_CLOCK_GRAPHICS (0) can report 0 while idle.
                    let mut c: u32 = 0;
                    if f(self.dev, 1, &mut c) == 0 && c > 0 {
                        g.clock = c as i32;
                    } else {
                        let mut c: u32 = 0;
                        if f(self.dev, 0, &mut c) == 0 {
                            g.clock = c as i32;
                        }
                    }
                    let mut c: u32 = 0;
                    if f(self.dev, 2, &mut c) == 0 {
                        g.mem_clock = c as i32;
                    }
                }
                if let Some(f) = self.enc {
                    let (mut u, mut period) = (0u32, 0u32);
                    if f(self.dev, &mut u, &mut period) == 0 {
                        g.enc = u as i32;
                    }
                }
                if let Some(f) = self.dec {
                    let (mut u, mut period) = (0u32, 0u32);
                    if f(self.dev, &mut u, &mut period) == 0 {
                        g.dec = u as i32;
                    }
                }
                Some(g)
            }
        }
    }

    impl Drop for Nvml {
        fn drop(&mut self) {
            if self.available {
                unsafe {
                    if let Some(f) = self.shutdown {
                        f();
                    }
                    FreeLibrary(self.lib);
                }
            }
        }
    }
}

// ------------------------------------------------------------------- raw calls ----
type NtQuerySystemInformation = unsafe extern "system" fn(u32, *mut c_void, u32, *mut u32) -> i32;

// 保留基线 b"…\0" 空终止字面量，维持 1.70 基线工具链门槛。
#[allow(clippy::manual_c_str_literals)]
fn query_cpu_perf() -> Option<Vec<SysProcPerf>> {
    unsafe {
        let m = GetModuleHandleW(wide("ntdll.dll").as_ptr());
        if m.is_null() {
            return None;
        }
        let p = GetProcAddress(m, b"NtQuerySystemInformation\0".as_ptr());
        if p.is_null() {
            return None;
        }
        let f: NtQuerySystemInformation = std::mem::transmute_copy(&p);
        let cap = 256;
        let mut buf: Vec<SysProcPerf> = (0..cap).map(|_| z::<SysProcPerf>()).collect();
        let mut needed: u32 = 0;
        let status = f(
            SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION,
            buf.as_mut_ptr() as *mut c_void,
            (cap * std::mem::size_of::<SysProcPerf>()) as u32,
            &mut needed,
        );
        if status != 0 {
            return None;
        }
        let n = (needed as usize) / std::mem::size_of::<SysProcPerf>();
        buf.truncate(n.min(cap));
        Some(buf)
    }
}

fn query_network_totals() -> Option<(Vec<crate::netwrap::NetRow>, usize, u64)> {
    // ((dwIndex, in octets, out octets) per row, active interface count, highest link speed)
    // GetIfTable pads each row beyond sizeof(MIB_IFROW) (860 bytes observed on Win11),
    // so never assume stride == sizeof(MIB_IFROW). Locate rows by their device-name
    // prefix instead; the first 600 bytes of every row match MIB_IFROW exactly.
    unsafe {
        let mut cap: usize = 64 * 1024;
        let mut storage: Vec<u64>;
        let mut len: DWORD;
        loop {
            storage = vec![0u64; cap / 8 + 8];
            len = (storage.len() * 8) as DWORD;
            let rc = GetIfTable(storage.as_mut_ptr() as *mut c_void, &mut len, FALSE);
            if rc == 0 {
                break;
            }
            if rc == ERROR_INSUFFICIENT_BUFFER && len as usize > cap {
                cap = len as usize + 8192;
                if cap > 4 * 1024 * 1024 {
                    return None;
                }
                continue;
            }
            return None;
        }
        let bytes = std::slice::from_raw_parts(storage.as_ptr() as *const u8, len as usize);
        if bytes.len() < 600 {
            return None;
        }
        let mut needle: Vec<u8> = Vec::new();
        for u in r"\DEVICE\TCPIP_".encode_utf16() {
            needle.extend_from_slice(&u.to_le_bytes());
        }
        let row_size = std::mem::size_of::<MIB_IFROW>();
        let mut starts: Vec<usize> = Vec::new();
        let mut i = 0usize;
        while i + needle.len() <= bytes.len() {
            if &bytes[i..i + needle.len()] == needle.as_slice() {
                if i + row_size <= bytes.len() {
                    starts.push(i);
                }
                i += needle.len();
            } else {
                i += 2;
            }
        }
        if starts.is_empty() {
            return None;
        }
        let mut rows: Vec<crate::netwrap::NetRow> = Vec::with_capacity(16);
        let (mut cnt, mut link) = (0usize, 0u64);
        // Windows exposes several aliases per physical NIC with identical counters.
        // Deduplicate by counter pair so traffic is not counted 2-4x.
        let mut seen: Vec<(u32, u32)> = Vec::with_capacity(16);
        for p in starts.iter().take(256) {
            let r = &*(bytes.as_ptr().add(*p) as *const MIB_IFROW);
            if r.dwType == IF_TYPE_SOFTWARE_LOOPBACK
                || r.dwOperStatus != IF_OPER_STATUS_OPERATIONAL
                || r.dwIndex == 0
                || (r.dwType != 6 && r.dwType != 71 && r.dwType != 243)
            {
                continue;
            }
            cnt += 1;
            if (r.dwSpeed as u64) > link {
                link = r.dwSpeed as u64;
            }
            let pair = (r.dwInOctets, r.dwOutOctets);
            if pair != (0, 0) && !seen.contains(&pair) {
                seen.push(pair);
                rows.push((r.dwIndex, r.dwInOctets, r.dwOutOctets));
            }
        }
        Some((rows, cnt, link))
    }
}

struct ProcPrev {
    cpu: u64,
    io: u64,
}

pub struct Sampler {
    prev_cpu: Option<Vec<(u64, u64, u64)>>,
    prev_procs: HashMap<u32, ProcPrev>,
    proc_wall: u64,
    prev_net: Option<Vec<crate::netwrap::NetRow>>, // (dwIndex, in, out)
    prev_net_tick: u64,
    prev_disk: Option<(u64, u64)>,
    prev_disk_tick: u64,
    disk_handles: Vec<HANDLE>,
    disk_tried: bool,
    nvml: nvml::Nvml,
    cpu_name: String,
    cpu_mhz: u32,
    ncpu: usize,
    self_prev: Option<(u64, u64)>,
    cached_procs: Vec<ProcInfo>,
    hist: Histories,
    net_session_down: u64,
    net_session_up: u64,
}

impl Sampler {
    pub fn new(enable_gpu: bool) -> Self {
        unsafe {
            let mut si: SYSTEM_INFO = z();
            GetSystemInfo(&mut si);
            let name = reg_string(
                HKEY_LOCAL_MACHINE,
                r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "ProcessorNameString",
            )
            .unwrap_or_else(|| format!("x64 CPU x{}", si.dwNumberOfProcessors));
            let mhz = reg_dword(
                HKEY_LOCAL_MACHINE,
                r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "~MHz",
            )
            .unwrap_or(0);
            Sampler {
                prev_cpu: None,
                prev_procs: HashMap::new(),
                proc_wall: 0,
                prev_net: None,
                prev_net_tick: 0,
                prev_disk: None,
                prev_disk_tick: 0,
                disk_handles: Vec::new(),
                disk_tried: false,
                nvml: if enable_gpu { nvml::Nvml::new() } else { nvml::Nvml::disabled() },
                cpu_name: name.trim().to_string(),
                cpu_mhz: mhz,
                ncpu: si.dwNumberOfProcessors as usize,
                self_prev: None,
                cached_procs: Vec::new(),
                hist: Histories::default(),
                net_session_down: 0,
                net_session_up: 0,
            }
        }
    }

    pub fn set_gpu(&mut self, on: bool) {
        if on && !self.nvml.available {
            self.nvml = nvml::Nvml::new();
        } else if !on && self.nvml.available {
            self.nvml = nvml::Nvml::disabled();
        }
    }

    fn open_disks(&mut self) {
        if self.disk_tried {
            return;
        }
        self.disk_tried = true;
        unsafe {
            for i in 0..16 {
                let path = wide(&format!(r"\\.\PhysicalDrive{}", i));
                let h = CreateFileW(
                    path.as_ptr(),
                    0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    NULL,
                    OPEN_EXISTING,
                    0,
                    NULL,
                );
                if h.is_null() || h == INVALID_HANDLE_VALUE {
                    continue;
                }
                self.disk_handles.push(h);
            }
        }
    }

    fn disk_totals(&mut self) -> Option<(u64, u64)> {
        self.open_disks();
        if self.disk_handles.is_empty() {
            return None;
        }
        unsafe {
            let (mut rd, mut wr) = (0u64, 0u64);
            let mut any = false;
            for &h in &self.disk_handles {
                let mut out = [0u64; 32];
                let mut ret: DWORD = 0;
                let ok = DeviceIoControl(
                    h,
                    IOCTL_DISK_PERFORMANCE,
                    NULL,
                    0,
                    out.as_mut_ptr() as *mut c_void,
                    (out.len() * 8) as DWORD,
                    &mut ret,
                    NULL,
                );
                if ok != 0 && ret >= 16 {
                    rd = rd.saturating_add(out[0]);
                    wr = wr.saturating_add(out[1]);
                    any = true;
                }
            }
            if any { Some((rd, wr)) } else { None }
        }
    }

    // P12（TOP5 排序文案口径）属本轮明确不做的范围；保留基线 sort_by 降序写法。
    #[allow(clippy::unnecessary_sort_by)]
    fn collect_processes(&mut self, wall: u64) -> Vec<ProcInfo> {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == INVALID_HANDLE_VALUE {
                return Vec::new();
            }
            let mut e: PROCESSENTRY32W = z();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as DWORD;
            let dt_wall = wall.saturating_sub(self.proc_wall).max(1);
            let mut next: HashMap<u32, ProcPrev> = HashMap::with_capacity(self.prev_procs.len() + 32);
            let mut list: Vec<ProcInfo> = Vec::with_capacity(256);
            let mut first = Process32FirstW(snap, &mut e);
            while first != 0 {
                let pid = e.th32ProcessID;
                if pid > 4 {
                    let name = from_wide(&e.szExeFile);
                    let h = OpenProcess(
                        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                        FALSE,
                        pid,
                    );
                    if !h.is_null() {
                        let (mut c, mut x, mut k, mut u) =
                            (z::<FILETIME>(), z::<FILETIME>(), z::<FILETIME>(), z::<FILETIME>());
                        if GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u) != 0 {
                            let cpu_ticks = k.value().saturating_add(u.value());
                            let mut pmc: PROCESS_MEMORY_COUNTERS = z();
                            pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as DWORD;
                            let rss = if GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0 {
                                pmc.WorkingSetSize as u64
                            } else {
                                0
                            };
                            let mut io: IO_COUNTERS = z();
                            let io_total = if GetProcessIoCounters(h, &mut io) != 0 {
                                io.ReadTransferCount.saturating_add(io.WriteTransferCount)
                            } else {
                                0
                            };
                            let (cpu_pct, io_bps) = match self.prev_procs.get(&pid) {
                                Some(p) => {
                                    let dcpu = cpu_ticks.saturating_sub(p.cpu);
                                    let dio = io_total.saturating_sub(p.io);
                                    let denom = (dt_wall as f64) * 10000.0 * (self.ncpu.max(1) as f64);
                                    let c = if denom > 0.0 { (dcpu as f64 / denom * 100.0) as f32 } else { 0.0 };
                                    let b = (dio as f64 * 1000.0 / dt_wall as f64) as u64;
                                    (c.min(999.0), b)
                                }
                                None => (0.0, 0),
                            };
                            next.insert(pid, ProcPrev { cpu: cpu_ticks, io: io_total });
                            list.push(ProcInfo { pid, name, cpu: cpu_pct, rss, io_bps });
                        }
                        CloseHandle(h);
                    }
                }
                first = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
            self.prev_procs = next;
            self.proc_wall = wall;
            let all_zero = list.iter().all(|p| p.cpu < 0.05);
            if all_zero {
                list.sort_by(|a, b| b.rss.cmp(&a.rss));
            } else {
                list.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
            }
            list.truncate(5);
            list
        }
    }

    fn self_usage(&mut self, wall: u64) -> (f32, u64) {
        unsafe {
            let h = GetCurrentProcess();
            let (mut c, mut x, mut k, mut u) =
                (z::<FILETIME>(), z::<FILETIME>(), z::<FILETIME>(), z::<FILETIME>());
            let mut pmc: PROCESS_MEMORY_COUNTERS = z();
            pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as DWORD;
            GetProcessMemoryInfo(h, &mut pmc, pmc.cb);
            if GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u) == 0 {
                return (0.0, pmc.WorkingSetSize as u64);
            }
            let ticks = k.value().saturating_add(u.value());
            let cpu = match self.self_prev {
                Some((pt, pw)) => {
                    let dt = wall.saturating_sub(pw).max(1) as f64;
                    // 分母乘 ncpu，与 TOP5 整机容量归一口径一致，避免多核高负载时被 100% 顶死
                    (ticks.saturating_sub(pt) as f64
                        / (dt * 10000.0 * self.ncpu.max(1) as f64)
                        * 100.0) as f32
                }
                None => 0.0,
            };
            self.self_prev = Some((ticks, wall));
            (cpu.min(100.0), pmc.WorkingSetSize as u64)
        }
    }

    fn collect_disks() -> Vec<DiskInfo> {
        unsafe {
            let mut buf = [0u16; 1024];
            let n = GetLogicalDriveStringsW(1024, buf.as_mut_ptr());
            if n == 0 || n as usize >= buf.len() {
                return Vec::new();
            }
            let mut out = Vec::new();
            let mut i = 0usize;
            while i < n as usize {
                let end = buf[i..n as usize].iter().position(|&c| c == 0).map(|p| i + p).unwrap_or(n as usize);
                if end > i {
                    let root = buf[i..end].to_vec();
                    let root_z = {
                        let mut v = root.clone();
                        v.push(0);
                        v
                    };
                    if GetDriveTypeW(root_z.as_ptr()) == DRIVE_FIXED {
                        let (mut fa, mut total, mut free) = (0u64, 0u64, 0u64);
                        if GetDiskFreeSpaceExW(root_z.as_ptr(), &mut fa, &mut total, &mut free) != 0
                            && total > 0
                        {
                            out.push(DiskInfo {
                                letter: root.first().copied().unwrap_or(b'C' as u16) as u8 as char,
                                used: disk_used(total, free),
                                total,
                                free,
                            });
                        }
                    }
                }
                i = end + 1;
            }
            out
        }
    }

    pub fn sample(&mut self, collect_procs: bool, enable_gpu: bool, enable_disk_io: bool) -> Metrics {
        let started = Instant::now();
        let wall = unsafe { GetTickCount64() };
        let mut m = Metrics {
            cpu_name: self.cpu_name.clone(),
            cpu_mhz: self.cpu_mhz,
            logical_cpus: self.ncpu,
            uptime_s: wall / 1000,
            ..Metrics::default()
        };

        unsafe {
            let mut st: SYSTEMTIME = z();
            GetLocalTime(&mut st);
            m.hour = st.wHour;
            m.minute = st.wMinute;
            m.second = st.wSecond;
        }

        // ---- CPU (per logical processor, kernel time already includes idle) -------
        if let Some(perfs) = query_cpu_perf() {
            let cur: Vec<(u64, u64, u64)> = perfs
                .iter()
                .map(|p| (p.IdleTime as u64, p.KernelTime as u64, p.UserTime as u64))
                .collect();
            let mut sum_idle = 0u64;
            let mut sum_total = 0u64;
            if let Some(prev) = &self.prev_cpu {
                for (i, &(idle, kernel, user)) in cur.iter().enumerate() {
                    let total = kernel.saturating_add(user);
                    let (pi, _, _) = prev.get(i).copied().unwrap_or((idle, 0, 0));
                    let ptotal = prev.get(i).map(|&(_, k, u)| k.saturating_add(u)).unwrap_or(total);
                    let dt = total.saturating_sub(ptotal);
                    let di = idle.saturating_sub(pi);
                    let usage = if dt > 0 {
                        (1.0 - di as f64 / dt as f64).clamp(0.0, 1.0) * 100.0
                    } else {
                        0.0
                    };
                    m.cpu_cores.push(usage as f32);
                    sum_idle += di;
                    sum_total += dt;
                }
                m.cpu_total = if sum_total > 0 {
                    ((1.0 - sum_idle as f64 / sum_total as f64).clamp(0.0, 1.0) * 100.0) as f32
                } else {
                    0.0
                };
            } else {
                m.cpu_cores = vec![0.0; cur.len()];
            }
            self.prev_cpu = Some(cur);
        } else {
            // Fallback: total only, via GetSystemTimes.
            unsafe {
                let (mut i, mut k, mut u) = (z::<FILETIME>(), z::<FILETIME>(), z::<FILETIME>());
                if GetSystemTimes(&mut i, &mut k, &mut u) != 0 {
                    let total = k.value() + u.value();
                    let idle = i.value();
                    let prev = self.prev_cpu.as_ref().and_then(|v| v.first().copied());
                    let usage = match prev {
                        Some((pi, pk, pu)) => {
                            let dt = total.saturating_sub(pk.saturating_add(pu));
                            let di = idle.saturating_sub(pi);
                            if dt > 0 {
                                ((1.0 - di as f64 / dt as f64).clamp(0.0, 1.0) * 100.0) as f32
                            } else {
                                0.0
                            }
                        }
                        None => 0.0,
                    };
                    m.cpu_total = usage;
                    self.prev_cpu = Some(vec![(idle, k.value(), u.value())]);
                }
            }
        }

        // ---- Memory, commit, cache, system counters ------------------------------
        unsafe {
            let mut ms: MEMORYSTATUSEX = z();
            ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as DWORD;
            if GlobalMemoryStatusEx(&mut ms) != 0 {
                m.mem_total = ms.ullTotalPhys;
                m.mem_avail = ms.ullAvailPhys;
                m.mem_used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
                m.mem_load = ms.dwMemoryLoad as f32;
            }
            let mut pi: PERFORMANCE_INFORMATION = z();
            pi.cb = std::mem::size_of::<PERFORMANCE_INFORMATION>() as DWORD;
            if GetPerformanceInfo(&mut pi, pi.cb) != 0 {
                let ps = pi.PageSize as u64;
                m.cache = pi.SystemCache as u64 * ps;
                m.commit_total = pi.CommitTotal as u64 * ps;
                m.commit_limit = pi.CommitLimit as u64 * ps;
                m.proc_count = pi.ProcessCount;
                m.thread_count = pi.ThreadCount;
                m.handle_count = pi.HandleCount;
            }
        }

        // ---- Battery --------------------------------------------------------------
        unsafe {
            let mut ps: SYSTEM_POWER_STATUS = z();
            if GetSystemPowerStatus(&mut ps) != 0
                && ps.BatteryFlag != NO_SYSTEM_BATTERY
                && ps.BatteryLifePercent != 255
            {
                m.battery = Some(BatteryInfo {
                    percent: ps.BatteryLifePercent.min(100),
                    ac: ps.ACLineStatus == 1,
                    charging: ps.BatteryFlag & 8 != 0,
                    remain_min: if ps.BatteryLifeTime == 0xFFFF_FFFF { 0 } else { ps.BatteryLifeTime / 60 },
                });
            }
        }

        // ---- Disks ----------------------------------------------------------------
        m.disks = Self::collect_disks();
        if enable_disk_io {
            if let Some((rd, wr)) = self.disk_totals() {
                if let Some((pr, pw)) = self.prev_disk {
                    let dt = wall.saturating_sub(self.prev_disk_tick).max(1);
                    m.disk_read_bps = rd.saturating_sub(pr).saturating_mul(1000) / dt;
                    m.disk_write_bps = wr.saturating_sub(pw).saturating_mul(1000) / dt;
                }
                m.disk_io_ok = true;
                self.prev_disk = Some((rd, wr));
                self.prev_disk_tick = wall;
            }
        } else {
            self.prev_disk = None;
        }

        // ---- Network --------------------------------------------------------------
        if let Some((rows, cnt, link)) = query_network_totals() {
            let dt = wall.saturating_sub(self.prev_net_tick).max(1);
            // cap：单帧合理性上限，按链路速率折算（链路字节上限 × 1.25 余量）。
            // link 读不到（0）时给 1 MiB/帧 下限，避免 cap 被压成 0 把全部增量误钳 0。
            let frame_bytes = link.saturating_mul(dt) / 1000 / 8;
            let cap = frame_bytes.saturating_mul(5) / 4;
            let cap = cap.max(1 << 20);
            let prev = self.prev_net.as_deref().unwrap_or(&[]);
            let (di, du, stored) = crate::netwrap::net_aggregate(&rows, prev, cap);
            if self.prev_net.is_some() {
                let dd = di.saturating_mul(1000) / dt;
                let du_bps = du.saturating_mul(1000) / dt;
                m.net_down_bps = dd;
                m.net_up_bps = du_bps;
                self.net_session_down = self.net_session_down.saturating_add(di);
                self.net_session_up = self.net_session_up.saturating_add(du);
            }
            m.net_if_count = cnt;
            m.net_link_bps = link;
            self.prev_net = Some(stored);
            self.prev_net_tick = wall;
        }
        m.net_session_down = self.net_session_down;
        m.net_session_up = self.net_session_up;

        // ---- GPU ------------------------------------------------------------------
        if enable_gpu {
            m.gpu = self.nvml.query();
        }

        // ---- Processes ------------------------------------------------------------
        if collect_procs {
            self.cached_procs = self.collect_processes(wall);
        }
        m.processes = self.cached_procs.clone();

        // ---- Self monitoring ------------------------------------------------------
        let (scpu, srss) = self.self_usage(wall);
        m.self_cpu = scpu;
        m.self_rss = srss;

        // ---- History --------------------------------------------------------------
        let h = &mut self.hist;
        push(&mut h.cpu, m.cpu_total);
        push(&mut h.mem, m.mem_load);
        match &m.gpu {
            Some(g) => push(&mut h.gpu, g.util as f32),
            None => {
                // GPU 不可用/关闭时不补 0；历史为空则跳过该帧，否则沿用上一帧值，避免曲线掉零断崖。
                if let Some(&last) = h.gpu.last() {
                    push(&mut h.gpu, last);
                }
            }
        }
        if enable_disk_io {
            push(&mut h.disk_r, m.disk_read_bps as f64);
            push(&mut h.disk_w, m.disk_write_bps as f64);
        } else {
            // 磁盘 I/O 关闭时不补 0；历史为空则跳过该帧，否则沿用上一帧值，避免重开后零值断崖。
            push_or_repeat(&mut h.disk_r);
            push_or_repeat(&mut h.disk_w);
        }
        push(&mut h.net_d, m.net_down_bps as f64);
        push(&mut h.net_u, m.net_up_bps as f64);
        m.hist = h.clone();

        m.sample_ms = started.elapsed().as_secs_f32() * 1000.0;
        m
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        for &h in &self.disk_handles {
            unsafe {
                CloseHandle(h);
            }
        }
    }
}

// ------------------------------------------------------------------ formatting ----
pub fn fmt_bytes(v: u64) -> String {
    const K: f64 = 1024.0;
    let x = v as f64;
    if x >= K * K * K * K {
        format!("{:.2} TB", x / (K * K * K * K))
    } else if x >= K * K * K {
        format!("{:.2} GB", x / (K * K * K))
    } else if x >= K * K {
        format!("{:.1} MB", x / (K * K))
    } else if x >= K {
        format!("{:.1} KB", x / K)
    } else {
        format!("{} B", v)
    }
}

pub fn fmt_rate(bps: u64) -> String {
    format!("{}/s", fmt_bytes(bps))
}

pub fn fmt_uptime(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let mi = (secs % 3600) / 60;
    let s = secs % 60;
    if d > 0 {
        format!("{}天 {:02}:{:02}:{:02}", d, h, mi, s)
    } else {
        format!("{:02}:{:02}:{:02}", h, mi, s)
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    #[test]
    fn push_or_repeat_skips_empty_history() {
        let mut v: Vec<f64> = Vec::new();
        push_or_repeat(&mut v);
        assert!(v.is_empty(), "空历史不应补零");
    }

    #[test]
    fn push_or_repeat_repeats_last_value() {
        let mut v: Vec<f64> = vec![10.0, 20.0];
        push_or_repeat(&mut v);
        assert_eq!(v, vec![10.0, 20.0, 20.0]);
        push_or_repeat(&mut v);
        assert_eq!(v, vec![10.0, 20.0, 20.0, 20.0]);
    }

    #[test]
    fn disk_used_saturates_no_wrap() {
        // 正常口径：used <= total
        assert_eq!(disk_used(100, 30), 70);
        // free == total → 0
        assert_eq!(disk_used(100, 100), 0);
        // free > total → 0，不绕回成超大值
        assert_eq!(disk_used(100, 120), 0);
        assert_eq!(disk_used(0, 100), 0);
    }
}
