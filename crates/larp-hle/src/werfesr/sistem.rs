//! WERFESR: a line every 10 s about the PC while the game runs, for the launcher's log analysis:
//! free RAM, the game's resident memory and its page faults, CPU use of the whole PC and of the
//! game, and the other programs that use the most CPU and the most RAM at that moment. Reading only;
//! `LARP_SYSTEM_LOG=0` turns it off. A frame that stalls with all its own parts short is the title
//! waiting: these lines tell whether RAM (paging) or another program's CPU use was behind it.

use std::time::Duration;

#[repr(C)]
struct MemoryStatus {
    length: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page: u64,
    avail_page: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn ticks(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }
}

#[repr(C)]
#[derive(Default)]
struct MemoryCounters {
    cb: u32,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    quota_peak_paged: usize,
    quota_paged: usize,
    quota_peak_nonpaged: usize,
    quota_nonpaged: usize,
    pagefile: usize,
    peak_pagefile: usize,
}

#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap_id: usize,
    module_id: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    exe: [u16; 260],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GetCurrentProcess() -> isize;
    fn GetCurrentProcessId() -> u32;
    fn GetProcessTimes(process: isize, create: *mut FileTime, exit: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn K32GetProcessMemoryInfo(process: isize, counters: *mut MemoryCounters, cb: u32) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn CloseHandle(handle: isize) -> i32;
}

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const TH32CS_SNAPPROCESS: u32 = 0x2;
const INVALID: isize = -1;

pub fn start() {
    if std::env::var("LARP_SYSTEM_LOG").is_ok_and(|v| v.trim() == "0") {
        return;
    }
    let _ = std::thread::Builder::new().name("werfesr-sistem".into()).spawn(run);
}

/// CPU time (kernel + user, 100 ns) and working set of the process `pid`, if it can be opened.
fn process_sample(pid: u32) -> Option<(u64, usize)> {
    // SAFETY: a query-only handle, closed again; out structs of the layouts the calls fill.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h == 0 {
            return None;
        }
        let (mut c, mut e, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
        let mut m = MemoryCounters { cb: size_of::<MemoryCounters>() as u32, ..Default::default() };
        let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
        let ws = if K32GetProcessMemoryInfo(h, &mut m, m.cb) != 0 { m.working_set } else { 0 };
        CloseHandle(h);
        ok.then(|| (k.ticks() + u.ticks(), ws))
    }
}

/// Every other process: pid -> (name, CPU time, working set).
fn others() -> std::collections::HashMap<u32, (String, u64, usize)> {
    let mut out = std::collections::HashMap::new();
    // SAFETY: a process snapshot walked with an entry of its layout (size set), closed again.
    unsafe {
        let me = GetCurrentProcessId();
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID || snap == 0 {
            return out;
        }
        let mut e: ProcessEntry = std::mem::zeroed();
        e.size = size_of::<ProcessEntry>() as u32;
        let mut more = Process32FirstW(snap, &mut e) != 0;
        while more {
            if e.pid != 0 && e.pid != me {
                let len = e.exe.iter().position(|&c| c == 0).unwrap_or(e.exe.len());
                let name = String::from_utf16_lossy(&e.exe[..len]);
                if let Some((cpu, ws)) = process_sample(e.pid) {
                    out.insert(e.pid, (name, cpu, ws));
                }
            }
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

fn system_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default());
    // SAFETY: three out structs of the layout the call fills.
    unsafe { GetSystemTimes(&mut i, &mut k, &mut u) };
    // Kernel time includes idle time.
    (i.ticks(), k.ticks() + u.ticks())
}

fn run() {
    let period = Duration::from_secs(10);
    let mut last_sys = system_times();
    let mut last_others = others();
    let mut last_self = process_sample_self();
    loop {
        std::thread::sleep(period);
        let sys = system_times();
        let now_others = others();
        let me = process_sample_self();
        let busy_total = sys.1.saturating_sub(last_sys.1).max(1);
        let idle = sys.0.saturating_sub(last_sys.0);
        let pc_cpu = 100.0 * (busy_total.saturating_sub(idle)) as f64 / busy_total as f64;
        let game_cpu = 100.0 * me.0.saturating_sub(last_self.0) as f64 / busy_total as f64;
        let faults = me.2.saturating_sub(last_self.2);
        // The busiest other program over the period, and the biggest in RAM now.
        let mut busiest = (String::new(), 0.0f64);
        let mut biggest = (String::new(), 0usize);
        for (pid, (name, cpu, ws)) in &now_others {
            if let Some((_, before, _)) = last_others.get(pid) {
                let pct = 100.0 * cpu.saturating_sub(*before) as f64 / busy_total as f64;
                if pct > busiest.1 {
                    busiest = (name.clone(), pct);
                }
            }
            if *ws > biggest.1 {
                biggest = (name.clone(), *ws);
            }
        }
        let mut status = MemoryStatus { length: size_of::<MemoryStatus>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virtual: 0, avail_virtual: 0, avail_extended: 0 };
        // SAFETY: a struct of the layout the call fills, with its length set.
        unsafe { GlobalMemoryStatusEx(&mut status) };
        tracing::info!(
            free_ram_mb = status.avail_phys >> 20,
            game_ram_mb = me.1 >> 20,
            game_page_faults = faults,
            pc_cpu = format_args!("{pc_cpu:.0}"),
            game_cpu = format_args!("{game_cpu:.0}"),
            busiest = %busiest.0,
            busiest_cpu = format_args!("{:.0}", busiest.1),
            biggest = %biggest.0,
            biggest_ram_mb = biggest.1 >> 20,
            "system: PC state over the last 10 s (LARP_SYSTEM_LOG)"
        );
        last_sys = sys;
        last_others = now_others;
        last_self = me;
    }
}

/// This process: CPU time, working set, page faults.
fn process_sample_self() -> (u64, usize, u64) {
    // SAFETY: our own pseudo-handle; out structs of the layouts the calls fill.
    unsafe {
        let h = GetCurrentProcess();
        let (mut c, mut e, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
        GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
        let mut m = MemoryCounters { cb: size_of::<MemoryCounters>() as u32, ..Default::default() };
        K32GetProcessMemoryInfo(h, &mut m, m.cb);
        (k.ticks() + u.ticks(), m.working_set, u64::from(m.page_faults))
    }
}
