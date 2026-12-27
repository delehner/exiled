//! The Windows side of [`crate::collect`]: read-only queries about this process, the
//! WebView2 processes under it, the system's commit and its own TCP sockets. Every query
//! failing leaves its fields `None`; nothing here changes anything.

use std::collections::HashSet;
use std::mem::size_of;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6TABLE_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{
    GetPerformanceInfo, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION, PROCESS_MEMORY_COUNTERS,
    PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetCurrentProcessId, GetGuiResources,
    GetProcessHandleCount, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::Sample;

const MB: u64 = 1024 * 1024;
const WEBVIEW_EXE: &str = "msedgewebview2.exe";
/// `MIB_TCP_STATE_ESTAB`.
const TCP_ESTABLISHED: u32 = 5;

pub fn collect() -> Sample {
    let mut sample = Sample::default();
    // SAFETY: both return a pseudo handle / id of this process; no arguments.
    let (me, pid) = unsafe { (GetCurrentProcess(), GetCurrentProcessId()) };

    let mut handles = 0u32;
    // SAFETY: `handles` is a valid out pointer.
    if unsafe { GetProcessHandleCount(me, &mut handles) } != 0 {
        sample.handles = Some(handles);
    }
    // SAFETY: plain queries of this process's GUI object counts (GDI, USER).
    unsafe {
        sample.gdi = Some(GetGuiResources(me, GR_GDIOBJECTS));
        sample.user = Some(GetGuiResources(me, GR_USEROBJECTS));
    }
    sample.private_mb = private_bytes(me).map(|b| b / MB);
    processes(pid, &mut sample);
    tcp(pid, &mut sample);
    sample.commit_free_mb = commit_free_mb();
    sample.windows_visible = visible_windows(pid);
    sample
}

fn private_bytes(process: HANDLE) -> Option<u64> {
    // SAFETY: a zeroed plain struct with its size field set; the call writes within it.
    let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: `PROCESS_MEMORY_COUNTERS_EX` starts with `PROCESS_MEMORY_COUNTERS`, and `cb`
    // says which of the two it is, as the API documents.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            process,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    (ok != 0).then_some(counters.PrivateUsage as u64)
}

struct Entry {
    pid: u32,
    parent: u32,
    threads: u32,
    webview: bool,
}

fn snapshot() -> Option<Vec<Entry>> {
    // SAFETY: a snapshot of the process list; the handle is closed below.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return None;
    }
    // SAFETY: a zeroed plain struct with `dwSize` set, as the API requires.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut out = Vec::new();
    // SAFETY: `snap` is the snapshot handle and `entry` a valid out struct.
    let mut more = unsafe { Process32FirstW(snap, &mut entry) } != 0;
    while more {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        out.push(Entry {
            pid: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            threads: entry.cntThreads,
            webview: name.eq_ignore_ascii_case(WEBVIEW_EXE),
        });
        // SAFETY: as above.
        more = unsafe { Process32NextW(snap, &mut entry) } != 0;
    }
    // SAFETY: the handle this function opened.
    unsafe { CloseHandle(snap) };
    Some(out)
}

/// This process's thread count and the totals of the WebView2 processes under it (its
/// children and theirs).
fn processes(me: u32, sample: &mut Sample) {
    let Some(all) = snapshot() else {
        return;
    };
    sample.threads = all.iter().find(|e| e.pid == me).map(|e| e.threads);
    let mut tree: HashSet<u32> = HashSet::from([me]);
    loop {
        let before = tree.len();
        for e in &all {
            if tree.contains(&e.parent) {
                tree.insert(e.pid);
            }
        }
        if tree.len() == before {
            break;
        }
    }
    let (mut procs, mut threads, mut bytes) = (0u32, 0u32, 0u64);
    for e in all
        .iter()
        .filter(|e| e.webview && e.pid != me && tree.contains(&e.pid))
    {
        procs += 1;
        threads += e.threads;
        // SAFETY: opens the process with the least right the memory query needs; a refusal
        // just leaves its memory out.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.pid) };
        if !handle.is_null() {
            bytes += private_bytes(handle).unwrap_or(0);
            // SAFETY: the handle opened above.
            unsafe { CloseHandle(handle) };
        }
    }
    sample.webview_procs = Some(procs);
    sample.webview_threads = Some(threads);
    sample.webview_mb = Some(bytes / MB);
}

/// Reads one TCP table (`family`) and adds this process's sockets to the counts.
fn tcp_family(family: u32, pid: u32, established: &mut u32, other: &mut u32) -> Option<()> {
    let mut size = 0u32;
    // SAFETY: a size query: no buffer, `size` is a valid out pointer.
    unsafe {
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            family,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    // Room for the table growing between the two calls.
    let mut buf = vec![0u32; (size as usize).div_ceil(4) + 256];
    size = (buf.len() * 4) as u32;
    // SAFETY: `buf` is `size` bytes, aligned for the table structs (u32).
    let status = unsafe {
        GetExtendedTcpTable(
            buf.as_mut_ptr().cast(),
            &mut size,
            0,
            family,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if status != 0 {
        return None;
    }
    let mut count = |state: u32, owner: u32| {
        if owner == pid {
            if state == TCP_ESTABLISHED {
                *established += 1;
            } else {
                *other += 1;
            }
        }
    };
    if family == u32::from(AF_INET) {
        let table = buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        // SAFETY: the call succeeded, so the buffer holds a table of `dwNumEntries` rows.
        let rows = unsafe {
            std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize)
        };
        rows.iter().for_each(|r| count(r.dwState, r.dwOwningPid));
    } else {
        let table = buf.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>();
        // SAFETY: as above, for the IPv6 table.
        let rows = unsafe {
            std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize)
        };
        rows.iter().for_each(|r| count(r.dwState, r.dwOwningPid));
    }
    Some(())
}

/// Sockets of this process by state (a `TIME_WAIT` socket belongs to no process, so it
/// does not show here).
fn tcp(pid: u32, sample: &mut Sample) {
    let (mut established, mut other) = (0u32, 0u32);
    let v4 = tcp_family(u32::from(AF_INET), pid, &mut established, &mut other);
    let v6 = tcp_family(u32::from(AF_INET6), pid, &mut established, &mut other);
    if v4.is_some() || v6.is_some() {
        sample.tcp_established = Some(established);
        sample.tcp_other = Some(other);
    }
}

fn commit_free_mb() -> Option<u64> {
    // SAFETY: a zeroed plain struct with `cb` set; the call writes within it.
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    info.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
    // SAFETY: `info` is a valid out struct of `cb` bytes.
    if unsafe { GetPerformanceInfo(&mut info, info.cb) } == 0 {
        return None;
    }
    let pages = info.CommitLimit.saturating_sub(info.CommitTotal) as u64;
    Some(pages * info.PageSize as u64 / MB)
}

unsafe extern "system" fn count_visible(
    hwnd: windows_sys::Win32::Foundation::HWND,
    lparam: LPARAM,
) -> i32 {
    // SAFETY: `lparam` is the `(pid, count)` pair `visible_windows` passed, alive for the call.
    let (pid, count) = unsafe { &mut *(lparam as *mut (u32, u32)) };
    let mut owner = 0u32;
    // SAFETY: a window handle from the enumeration; `owner` is a valid out pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
    // SAFETY: as above.
    if owner == *pid && unsafe { IsWindowVisible(hwnd) } != 0 {
        *count += 1;
    }
    1
}

/// Visible top-level windows of this process (the overlay, the launcher and the HUD
/// windows that are on screen), without asking the main thread.
fn visible_windows(pid: u32) -> Option<u32> {
    let mut state = (pid, 0u32);
    // SAFETY: the callback only reads `state` through the pointer, during this call.
    let ok = unsafe {
        EnumWindows(
            Some(count_visible),
            (&mut state as *mut (u32, u32)) as LPARAM,
        )
    };
    (ok != 0).then_some(state.1)
}
