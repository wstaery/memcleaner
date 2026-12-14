//! Windows 原生内存接口封装。
//!
//! 与 WMC（WinMemoryCleaner）保持同一套系统调用：
//! `NtSetSystemInformation` 的 SystemMemoryListInformation(0x50) 五个命令，
//! 外加 SystemFileCacheInformation(0x15)、SystemCombinePhysicalMemoryInformation(0x82)、
//! SystemRegistryReconciliationInformation(0x9B) 与卷缓存的 FSCTL_DISCARD_VOLUME_CACHE。
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::ptr;

pub type HANDLE = *mut c_void;
type BOOL = i32;

// ---------- 结构体 ----------

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct MEMORYSTATUSEX {
    pub dwLength: u32,
    pub dwMemoryLoad: u32,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct PERFORMANCE_INFORMATION {
    pub cb: u32,
    pub CommitTotal: usize,
    pub CommitLimit: usize,
    pub CommitPeak: usize,
    pub PhysicalTotal: usize,
    pub PhysicalAvailable: usize,
    pub SystemCache: usize,
    pub KernelTotal: usize,
    pub KernelPaged: usize,
    pub KernelNonpaged: usize,
    pub PageSize: usize,
    pub HandleCount: u32,
    pub ProcessCount: u32,
    pub ThreadCount: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct LUID {
    pub LowPart: u32,
    pub HighPart: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LUID_AND_ATTRIBUTES {
    pub Luid: LUID,
    pub Attributes: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TOKEN_PRIVILEGES {
    pub PrivilegeCount: u32,
    pub Privileges: [LUID_AND_ATTRIBUTES; 1],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

/// SYSTEM_FILECACHE_INFORMATION（x64 布局，9 个 i64）
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SystemFileCacheInformation {
    current_size: i64,
    peak_size: i64,
    page_fault_count: i64,
    minimum_working_set: i64,
    maximum_working_set: i64,
    current_size_including_transition: i64,
    peak_size_including_transition: i64,
    transition_repurpose_count: i64,
    flags: i64,
}

/// MEMORY_COMBINE_INFORMATION_EX
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct MemoryCombineInformationEx {
    handle: usize,
    pages_combined: usize,
    flags: i64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PROCESS_MEMORY_COUNTERS {
    cb: u32,
    PageFaultCount: u32,
    PeakWorkingSetSize: usize,
    WorkingSetSize: usize,
    QuotaPeakPagedPoolUsage: usize,
    QuotaPagedPoolUsage: usize,
    QuotaPeakNonPagedPoolUsage: usize,
    QuotaNonPagedPoolUsage: usize,
    PagefileUsage: usize,
    PeakPagefileUsage: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    hwnd: HANDLE,
    message: u32,
    wParam: usize,
    lParam: isize,
    time: u32,
    pt: POINT,
    lPrivate: u32,
}

type WndProc = unsafe extern "system" fn(HANDLE, u32, usize, isize) -> isize;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: u32,
    style: u32,
    lpfnWndProc: Option<WndProc>,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HANDLE,
    hIcon: HANDLE,
    hCursor: HANDLE,
    hbrBackground: HANDLE,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: HANDLE,
}

#[repr(C)]
struct NOTIFYICONDATAW {
    cbSize: u32,
    hWnd: HANDLE,
    uID: u32,
    uFlags: u32,
    uCallbackMessage: u32,
    hIcon: HANDLE,
    szTip: [u16; 128],
    dwState: u32,
    dwStateMask: u32,
    szInfo: [u16; 256],
    uTimeoutOrVersion: u32,
    szInfoTitle: [u16; 64],
    dwInfoFlags: u32,
    guidItem: [u8; 16],
    hBalloonIcon: HANDLE,
}

// ---------- 导入 ----------

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> HANDLE;
    fn GetCurrentProcessId() -> u32;
    fn GlobalMemoryStatusEx(buffer: *mut MEMORYSTATUSEX) -> BOOL;
    fn GetSystemMetrics(index: i32) -> i32;
    fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    fn CloseHandle(handle: HANDLE) -> BOOL;
    fn OpenProcessToken(process: HANDLE, access: u32, token: *mut HANDLE) -> BOOL;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: *const c_void,
        disposition: u32,
        flags: u32,
        template: HANDLE,
    ) -> HANDLE;
    fn DeviceIoControl(
        device: HANDLE,
        code: u32,
        in_buf: *mut c_void,
        in_len: u32,
        out_buf: *mut c_void,
        out_len: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
    ) -> BOOL;
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn SetProcessWorkingSetSize(process: HANDLE, min: usize, max: usize) -> BOOL;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut LUID) -> BOOL;
    fn AdjustTokenPrivileges(
        token: HANDLE,
        disable_all: BOOL,
        new_state: *mut TOKEN_PRIVILEGES,
        buffer_len: u32,
        previous: *mut c_void,
        return_len: *mut u32,
    ) -> BOOL;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetSystemInformation(class: u32, info: *mut c_void, len: u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn WindowFromPoint(point: POINT) -> HANDLE;
    fn GetForegroundWindow() -> HANDLE;
    fn GetWindowRect(window: HANDLE, rect: *mut RECT) -> BOOL;
    fn OpenClipboard(owner: HANDLE) -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EnumWindows(
        callback: Option<unsafe extern "system" fn(HANDLE, isize) -> BOOL>,
        lparam: isize,
    ) -> BOOL;
    fn GetWindowThreadProcessId(window: HANDLE, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: HANDLE) -> BOOL;
    fn SendMessageW(window: HANDLE, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn CreateIconFromResourceEx(
        bits: *const u8,
        size: u32,
        icon: BOOL,
        version: u32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> HANDLE;
    fn SetClassLongPtrW(window: HANDLE, index: i32, value: isize) -> isize;
    fn ShowWindow(window: HANDLE, cmd: i32) -> BOOL;
    fn SetForegroundWindow(window: HANDLE) -> BOOL;
    fn SetWindowPos(
        window: HANDLE,
        insert_after: HANDLE,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> BOOL;
    fn GetCursorPos(point: *mut POINT) -> BOOL;
    fn CreatePopupMenu() -> HANDLE;
    fn AppendMenuW(menu: HANDLE, flags: u32, id: usize, text: *const u16) -> BOOL;
    fn TrackPopupMenu(
        menu: HANDLE,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        window: HANDLE,
        rect: *const c_void,
    ) -> BOOL;
    fn DestroyMenu(menu: HANDLE) -> BOOL;
    fn RegisterClassExW(class: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HANDLE,
        menu: HANDLE,
        instance: HANDLE,
        param: *mut c_void,
    ) -> HANDLE;
    fn DefWindowProcW(window: HANDLE, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn GetMessageW(msg: *mut MSG, window: HANDLE, min: u32, max: u32) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> isize;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(window: HANDLE) -> BOOL;
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, win_ini: u32) -> BOOL;
    fn IsZoomed(window: HANDLE) -> BOOL;
    fn IsIconic(window: HANDLE) -> BOOL;
    fn IsWindow(window: HANDLE) -> BOOL;
    fn BringWindowToTop(window: HANDLE) -> BOOL;
    fn GetWindowTextW(window: HANDLE, buffer: *mut u16, max: i32) -> i32;
    fn ShowWindowAsync(window: HANDLE, cmd: i32) -> BOOL;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NOTIFYICONDATAW) -> BOOL;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        key: usize,
        sub: *const u16,
        options: u32,
        access: u32,
        result: *mut usize,
    ) -> i32;
    fn RegSetValueExW(
        key: usize,
        value: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        bytes: u32,
    ) -> i32;
    fn RegDeleteValueW(key: usize, value: *const u16) -> i32;
    fn RegQueryValueExW(
        key: usize,
        value: *const u16,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        bytes: *mut u32,
    ) -> i32;
    fn RegCloseKey(key: usize) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HANDLE;
}

#[link(name = "psapi")]
unsafe extern "system" {
    fn GetPerformanceInfo(info: *mut PERFORMANCE_INFORMATION, cb: u32) -> BOOL;
    fn EmptyWorkingSet(process: HANDLE) -> BOOL;
    fn EnumProcesses(pids: *mut u32, cb: u32, needed: *mut u32) -> BOOL;
    fn GetProcessMemoryInfo(process: HANDLE, counters: *mut PROCESS_MEMORY_COUNTERS, cb: u32)
    -> BOOL;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin() -> BOOL;
}

// ---------- 常量 ----------

const SICI_SYSTEM_MEMORY_LIST: u32 = 0x50;
const SICI_SYSTEM_FILE_CACHE: u32 = 0x15;
const SICI_COMBINE_PHYSICAL_MEMORY: u32 = 0x82;
const SICI_REGISTRY_RECONCILIATION: u32 = 0x9B;

const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;
const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

const FSCTL_DISCARD_VOLUME_CACHE: u32 = 0x0009_0054;

const PROCESS_SET_QUOTA: u32 = 0x0100;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;

const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
const TOKEN_QUERY: u32 = 0x0008;
const SE_PRIVILEGE_ENABLED: u32 = 0x0002;

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

const STATUS_PRIVILEGE_NOT_HELD: i32 = 0xC000_0061u32 as i32;
const STATUS_ACCESS_DENIED: i32 = 0xC000_0022u32 as i32;
const STATUS_INVALID_PARAMETER: i32 = 0xC000_000Du32 as i32;
const STATUS_NOT_IMPLEMENTED: i32 = 0xC000_0002u32 as i32;

// ---------- 工具 ----------

fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

fn status_message(status: i32) -> String {
    match status {
        STATUS_PRIVILEGE_NOT_HELD => "缺少特权，请以管理员身份运行".to_string(),
        STATUS_ACCESS_DENIED => "拒绝访问，请以管理员身份运行".to_string(),
        STATUS_INVALID_PARAMETER | STATUS_NOT_IMPLEMENTED => {
            "当前 Windows 版本不支持该操作".to_string()
        }
        _ => format!("NTSTATUS 0x{:08X}", status as u32),
    }
}

fn nt_call(class: u32, info: *mut c_void, len: u32) -> Result<(), String> {
    let status = unsafe { NtSetSystemInformation(class, info, len) };
    if status >= 0 {
        Ok(())
    } else {
        Err(status_message(status))
    }
}

// ---------- 权限 ----------

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn enable_privilege(name: &str) -> Result<(), String> {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)
            == 0
        {
            return Err("OpenProcessToken 失败".into());
        }

        let mut luid = LUID::default();
        let name_w = wide(name);
        let ok = LookupPrivilegeValueW(ptr::null(), name_w.as_ptr(), &mut luid);
        if ok == 0 {
            CloseHandle(token);
            return Err(format!("找不到特权 {name}"));
        }

        let mut state = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let adjusted = AdjustTokenPrivileges(
            token,
            0,
            &mut state,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
        );
        let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        CloseHandle(token);

        if adjusted == 0 || err == 1300 {
            return Err(format!("{name} 不可用（需要管理员权限）"));
        }
        Ok(())
    }
}

fn with_privilege<T>(name: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    enable_privilege(name)?;
    f()
}

// ---------- 统计 ----------

#[derive(Clone, Copy, Default, Debug)]
pub struct MemStats {
    pub total: u64,
    pub avail: u64,
    pub load: u32,
    pub cache: u64,
    pub commit: u64,
    pub commit_limit: u64,
}

impl MemStats {
    /// 空闲百分比（100 - 使用率）
    pub fn free_pct(&self) -> f64 {
        (100.0 - self.load as f64).max(0.0)
    }
}

pub fn stats() -> MemStats {
    let mut out = MemStats::default();
    unsafe {
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut ms) != 0 {
            out.total = ms.ullTotalPhys;
            out.avail = ms.ullAvailPhys;
            out.load = ms.dwMemoryLoad;
        }

        let mut pi = PERFORMANCE_INFORMATION {
            cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        if GetPerformanceInfo(&mut pi, pi.cb) != 0 {
            let page = if pi.PageSize == 0 { 4096 } else { pi.PageSize };
            out.cache = (pi.SystemCache * page) as u64;
            out.commit = (pi.CommitTotal * page) as u64;
            out.commit_limit = (pi.CommitLimit * page) as u64;
        }
    }
    out
}

// ---------- 八个内存区域 ----------

/// SystemMemoryListInformation：清空所有工作集（内核一条命令完成，WMC 默认路径）
pub fn empty_working_sets() -> Result<String, String> {
    let direct = with_privilege("SeProfileSingleProcessPrivilege", || {
        let mut cmd = MEMORY_EMPTY_WORKING_SETS;
        nt_call(
            SICI_SYSTEM_MEMORY_LIST,
            &mut cmd as *mut u32 as *mut c_void,
            4,
        )
    });
    if direct.is_ok() {
        return Ok("全系统工作集已清空".into());
    }

    // 回退：逐进程 EmptyWorkingSet
    match trim_all_processes() {
        Ok(n) if n > 0 => Ok(format!("逐进程清理 {n} 个进程")),
        Ok(_) => Err(direct.unwrap_err()),
        Err(e) => Err(e),
    }
}

fn trim_all_processes() -> Result<usize, String> {
    let _ = enable_privilege("SeDebugPrivilege");
    let mut pids = vec![0u32; 4096];
    let mut needed = 0u32;
    let cb = (pids.len() * 4) as u32;
    let ok = unsafe { EnumProcesses(pids.as_mut_ptr(), cb, &mut needed) };
    if ok == 0 {
        return Err("EnumProcesses 失败".into());
    }
    let count = (needed / 4) as usize;
    let mut done = 0usize;
    for &pid in pids.iter().take(count) {
        if pid == 0 {
            continue;
        }
        let h = unsafe {
            OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, 0, pid)
        };
        if h.is_null() {
            continue;
        }
        let trimmed = unsafe { EmptyWorkingSet(h) };
        unsafe { CloseHandle(h) };
        if trimmed != 0 {
            done += 1;
        }
    }
    Ok(done)
}

/// 清空备用列表（整份）
pub fn purge_standby_list() -> Result<String, String> {
    with_privilege("SeProfileSingleProcessPrivilege", || {
        let mut cmd = MEMORY_PURGE_STANDBY_LIST;
        nt_call(
            SICI_SYSTEM_MEMORY_LIST,
            &mut cmd as *mut u32 as *mut c_void,
            4,
        )
    })
    .map(|_| "备用列表已清空".into())
}

/// 只清低优先级备用列表
pub fn purge_standby_list_low() -> Result<String, String> {
    with_privilege("SeProfileSingleProcessPrivilege", || {
        let mut cmd = MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST;
        nt_call(
            SICI_SYSTEM_MEMORY_LIST,
            &mut cmd as *mut u32 as *mut c_void,
            4,
        )
    })
    .map(|_| "低优先级备用列表已清空".into())
}

/// 把已修改页写回磁盘
pub fn flush_modified_list() -> Result<String, String> {
    with_privilege("SeProfileSingleProcessPrivilege", || {
        let mut cmd = MEMORY_FLUSH_MODIFIED_LIST;
        nt_call(
            SICI_SYSTEM_MEMORY_LIST,
            &mut cmd as *mut u32 as *mut c_void,
            4,
        )
    })
    .map(|_| "已修改页已写回磁盘".into())
}

/// 系统文件缓存（工作集置 -1）
pub fn empty_system_file_cache() -> Result<String, String> {
    with_privilege("SeIncreaseQuotaPrivilege", || {
        let mut info = SystemFileCacheInformation {
            minimum_working_set: -1,
            maximum_working_set: -1,
            ..Default::default()
        };
        nt_call(
            SICI_SYSTEM_FILE_CACHE,
            &mut info as *mut _ as *mut c_void,
            std::mem::size_of::<SystemFileCacheInformation>() as u32,
        )
    })
    .map(|_| "系统文件缓存已回收".into())
}

/// 组合页列表（Windows 8+）
pub fn combine_page_list() -> Result<String, String> {
    with_privilege("SeProfileSingleProcessPrivilege", || {
        let mut info = MemoryCombineInformationEx::default();
        nt_call(
            SICI_COMBINE_PHYSICAL_MEMORY,
            &mut info as *mut _ as *mut c_void,
            std::mem::size_of::<MemoryCombineInformationEx>() as u32,
        )
    })
    .map(|_| "组合页列表已回收".into())
}

/// 注册表缓存（Windows 8.1+）
pub fn flush_registry_cache() -> Result<String, String> {
    nt_call(SICI_REGISTRY_RECONCILIATION, ptr::null_mut(), 0)
        .map(|_| "注册表缓存已刷新".into())
}

/// 各固定卷的已修改文件缓存
pub fn flush_volume_cache() -> Result<String, String> {
    let mask = unsafe { GetLogicalDrives() };
    let mut done = 0u32;
    let mut last_err = String::new();

    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{letter}:\\");
        let root_w = wide(&root);
        // DRIVE_FIXED = 3
        if unsafe { GetDriveTypeW(root_w.as_ptr()) } != 3 {
            continue;
        }

        let dev = format!("\\\\.\\{letter}:");
        let dev_w = wide(&dev);
        let h = unsafe {
            CreateFileW(
                dev_w.as_ptr(),
                0x8000_0000 | 0x4000_0000, // GENERIC_READ | GENERIC_WRITE
                0x0000_0001 | 0x0000_0002, // FILE_SHARE_READ | FILE_SHARE_WRITE
                ptr::null(),
                3, // OPEN_EXISTING
                0,
                ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            last_err = format!("无法打开 {letter}: 卷");
            continue;
        }

        let mut returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                h,
                FSCTL_DISCARD_VOLUME_CACHE,
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                0,
                &mut returned,
                ptr::null_mut(),
            )
        };
        unsafe { CloseHandle(h) };
        if ok != 0 {
            done += 1;
        } else {
            last_err = format!("{letter}: 卷刷新失败");
        }
    }

    if done > 0 {
        Ok(format!("{done} 个固定卷的缓存已刷新"))
    } else if last_err.is_empty() {
        Err("没有找到固定磁盘".into())
    } else {
        Err(last_err)
    }
}

// ---------- 软媒特性 ----------

/// 前台全屏检测（与软媒内存整理相同的三点判定）
pub fn foreground_is_fullscreen() -> bool {
    unsafe {
        let sw = GetSystemMetrics(0); // SM_CXSCREEN
        let sh = GetSystemMetrics(1); // SM_CYSCREEN
        if sw <= 2 || sh <= 2 {
            return false;
        }

        // 三个角落落在同一个窗口上，基本可以确定有全屏窗口
        let a = WindowFromPoint(POINT { x: 1, y: 1 });
        let b = WindowFromPoint(POINT { x: sw - 1, y: 1 });
        let c = WindowFromPoint(POINT { x: 1, y: sh - 1 });
        let same_window = !a.is_null() && a == b && b == c;

        let fg = GetForegroundWindow();
        if fg.is_null() {
            return same_window;
        }
        let mut rect = RECT::default();
        if GetWindowRect(fg, &mut rect) == 0 {
            return same_window;
        }
        let covers = (rect.right - rect.left) >= sw && (rect.bottom - rect.top) >= sh;
        covers || same_window
    }
}

/// 清空剪贴板（软媒的“整理内存时自动清空剪贴板”）
pub fn clear_clipboard() -> Result<(), String> {
    unsafe {
        if OpenClipboard(ptr::null_mut()) == 0 {
            return Err("剪贴板被其它程序占用".into());
        }
        let ok = EmptyClipboard();
        CloseClipboard();
        if ok == 0 {
            Err("清空剪贴板失败".into())
        } else {
            Ok(())
        }
    }
}

// ---------- 图标 ----------

const WM_SETICON: u32 = 0x0080;
const GCLP_HICON: i32 = -14;
const GCLP_HICONSM: i32 = -34;

static FOUND_WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// 主窗口句柄缓存：窗口隐藏后 IsWindowVisible 为 0，必须靠缓存才能再找回来
static MAIN_WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
const MAIN_TITLE: &str = "MemCleaner";

unsafe extern "system" fn find_window_cb(hwnd: HANDLE, _lparam: isize) -> BOOL {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != GetCurrentProcessId() || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        if rect.right - rect.left >= 300 && rect.bottom - rect.top >= 200 {
            FOUND_WINDOW.store(hwnd as isize, std::sync::atomic::Ordering::SeqCst);
            return 0;
        }
        1
    }
}

/// 从 ICO 字节里取出最接近 `want` 尺寸的那张图，生成 HICON
unsafe fn icon_from_ico(ico: &[u8], want: u32) -> Option<HANDLE> {
    if ico.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut best: Option<(u32, u32, u32)> = None; // (边长, 数据长度, 偏移)

    for i in 0..count {
        let e = 6 + i * 16;
        if e + 16 > ico.len() {
            break;
        }
        let w = if ico[e] == 0 { 256 } else { ico[e] as u32 };
        let h = if ico[e + 1] == 0 { 256 } else { ico[e + 1] as u32 };
        let size = w.min(h);
        let bytes = u32::from_le_bytes([ico[e + 8], ico[e + 9], ico[e + 10], ico[e + 11]]);
        let offset = u32::from_le_bytes([ico[e + 12], ico[e + 13], ico[e + 14], ico[e + 15]]);
        if offset as usize + bytes as usize > ico.len() {
            continue;
        }
        let better = match best {
            None => true,
            Some((cur, _, _)) => {
                // 优先接近目标尺寸；大图标取最大
                let cur_d = cur.abs_diff(want);
                let new_d = size.abs_diff(want);
                new_d < cur_d || (new_d == cur_d && size > cur)
            }
        };
        if better {
            best = Some((size, bytes, offset));
        }
    }

    let (size, bytes, offset) = best?;
    let ptr = unsafe { ico.as_ptr().add(offset as usize) };
    // dwVersion = 0x00030000：支持 PNG 压缩的图标资源（Vista+）
    let handle = unsafe {
        CreateIconFromResourceEx(ptr, bytes, 1, 0x0003_0000, size as i32, size as i32, 0)
    };
    if handle.is_null() {
        None
    } else {
        Some(handle)
    }
}

/// 等窗口创建后设置标题栏/任务栏图标（exe 文件图标由打包脚本另外写入）
pub fn apply_window_icon(ico: &'static [u8]) {
    std::thread::spawn(move || {
        let (small, big) = unsafe { (icon_from_ico(ico, 32), icon_from_ico(ico, 256)) };
        if small.is_none() && big.is_none() {
            return;
        }

        // 找到窗口后连续设置几次，避免被框架后续初始化覆盖
        let mut applied = 0;
        for _ in 0..120 {
            let hwnd = find_own_window();
            if !hwnd.is_null() {
                unsafe {
                    if let Some(h) = small {
                        // ICON_SMALL(0) / ICON_SMALL2(2)：标题栏与任务栏小图标
                        SendMessageW(hwnd, WM_SETICON, 0, h as isize);
                        SendMessageW(hwnd, WM_SETICON, 2, h as isize);
                        // 窗口类图标也要改，任务栏在部分场景读的是类图标
                        SetClassLongPtrW(hwnd, GCLP_HICONSM, h as isize);
                    }
                    if let Some(h) = big {
                        SendMessageW(hwnd, WM_SETICON, 1, h as isize);
                        SetClassLongPtrW(hwnd, GCLP_HICON, h as isize);
                    }
                }
                applied += 1;
                if applied >= 4 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(700));
            } else {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    });
}

fn find_own_window() -> HANDLE {
    // 优先用缓存的主窗口：隐藏到托盘后窗口不可见，按 IsWindowVisible 扫描是找不到的
    let cached = MAIN_WINDOW.load(std::sync::atomic::Ordering::SeqCst) as HANDLE;
    if !cached.is_null() && unsafe { IsWindow(cached) } != 0 {
        return cached;
    }
    MAIN_WINDOW.store(0, std::sync::atomic::Ordering::SeqCst);
    FOUND_WINDOW.store(0, std::sync::atomic::Ordering::SeqCst);
    unsafe { EnumWindows(Some(find_window_cb), 0) };
    FOUND_WINDOW.load(std::sync::atomic::Ordering::SeqCst) as HANDLE
}

unsafe extern "system" fn find_main_window_cb(hwnd: HANDLE, _lparam: isize) -> BOOL {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != GetCurrentProcessId() {
            return 1;
        }
        // 不看可见性：隐藏到托盘的窗口同样要能找到
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        if rect.right - rect.left < 300 || rect.bottom - rect.top < 200 {
            return 1;
        }
        let mut buf = [0u16; 64];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), 64);
        if n <= 0 {
            return 1;
        }
        if String::from_utf16_lossy(&buf[..n as usize]) == MAIN_TITLE {
            MAIN_WINDOW.store(hwnd as isize, std::sync::atomic::Ordering::SeqCst);
            return 0;
        }
        1
    }
}

/// 取主窗口句柄（隐藏状态下也能拿到），并写入缓存
fn main_window() -> HANDLE {
    let cached = MAIN_WINDOW.load(std::sync::atomic::Ordering::SeqCst) as HANDLE;
    if !cached.is_null() && unsafe { IsWindow(cached) } != 0 {
        return cached;
    }
    MAIN_WINDOW.store(0, std::sync::atomic::Ordering::SeqCst);
    unsafe { EnumWindows(Some(find_main_window_cb), 0) };
    MAIN_WINDOW.load(std::sync::atomic::Ordering::SeqCst) as HANDLE
}

/// 自身工作集（用于状态栏展示）
pub fn self_working_set() -> u64 {
    unsafe {
        let pid = GetCurrentProcessId();
        let h = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
        if h.is_null() {
            return 0;
        }
        let mut c = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        let ok = GetProcessMemoryInfo(h, &mut c, c.cb);
        CloseHandle(h);
        if ok == 0 {
            0
        } else {
            c.WorkingSetSize as u64
        }
    }
}

// ---------- 窗口控制 / 托盘 / 开机自启 ----------

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const HWND_TOPMOST: isize = -1;
const HWND_NOTOPMOST: isize = -2;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_NOZORDER: u32 = 0x0004;

const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const WM_TRAYICON: u32 = 0x8001; // WM_APP + 1
const WM_NULL: u32 = 0;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const MF_STRING: u32 = 0;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const TPM_NONOTIFY: u32 = 0x0080;

const HKEY_CURRENT_USER: usize = 0x8000_0001;
const KEY_SET_VALUE: u32 = 0x0002;
const KEY_QUERY_VALUE: u32 = 0x0001;
const REG_SZ: u32 = 1;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "MemCleaner";

static TRAY_CMD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static TRAY_WND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// 置顶/取消置顶
pub fn set_always_on_top(on: bool) {
    let hwnd = find_own_window();
    if hwnd.is_null() {
        return;
    }
    unsafe {
        SetWindowPos(
            hwnd,
            if on { HWND_TOPMOST as HANDLE } else { HWND_NOTOPMOST as HANDLE },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn hide_main_window() {
    let hwnd = main_window();
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// 从托盘恢复主窗口（隐藏/最小化都能还原）
pub fn show_main_window() {
    let hwnd = main_window();
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        // 已隐藏的窗口 ShowWindow(SW_SHOW) 才能重新出现
        ShowWindow(hwnd, SW_SHOW);
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

/// 托盘线程里直接激活窗口，避免等下一次 tick 才出现（跨线程只改可见性，安全）
pub fn wake_main_window() {
    let hwnd = main_window();
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        ShowWindowAsync(hwnd, SW_SHOW);
    }
}

/// 取出托盘命令：0=无 1=显示窗口 2=立即整理 3=退出
pub fn take_tray_command() -> i32 {
    TRAY_CMD.swap(0, std::sync::atomic::Ordering::SeqCst)
}

pub fn post_tray_command(cmd: i32) {
    TRAY_CMD.store(cmd, std::sync::atomic::Ordering::SeqCst);
}

unsafe fn show_tray_menu(hwnd: HANDLE) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let items = [("显示主界面", 1usize), ("立即整理", 2), ("退出", 3)];
        for (text, id) in items {
            let w = wide(text);
            AppendMenuW(menu, MF_STRING, id, w.as_ptr());
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(menu);
        // 经典怪癖：不补这条消息菜单关不掉
        SendMessageW(hwnd, WM_NULL, 0, 0);
        if cmd > 0 {
            if cmd == 1 {
                wake_main_window();
            }
            TRAY_CMD.store(cmd as i32, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

unsafe extern "system" fn tray_wndproc(hwnd: HANDLE, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == WM_TRAYICON {
        let event = (lparam as u32) & 0xFFFF;
        match event {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                // 先让窗口立刻可见，再交给 UI 线程补焦点/重绘
                wake_main_window();
                TRAY_CMD.store(1, std::sync::atomic::Ordering::SeqCst);
            }
            WM_RBUTTONUP => unsafe {
                show_tray_menu(hwnd);
            },
            _ => {}
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 在后台线程创建托盘图标（消息循环独立，不干扰 GPUI）
pub fn start_tray(ico: &'static [u8]) {
    std::thread::spawn(move || unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class_name = wide("MemCleanerTrayWnd");
        let icon = icon_from_ico(ico, 32).unwrap_or(std::ptr::null_mut());

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(tray_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon,
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon,
        };
        RegisterClassExW(&wc);

        let title = wide("MemCleanerTray");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        TRAY_WND.store(hwnd as isize, std::sync::atomic::Ordering::SeqCst);

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = icon;
        for (i, ch) in "MemCleaner 内存整理".encode_utf16().take(127).enumerate() {
            nid.szTip[i] = ch;
        }
        Shell_NotifyIconW(NIM_ADD, &mut nid);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn remove_tray() {
    let hwnd = TRAY_WND.load(std::sync::atomic::Ordering::SeqCst) as HANDLE;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &mut nid);
        PostQuitMessage(0);
        DestroyWindow(hwnd);
    }
}

pub fn autostart_enabled() -> bool {
    unsafe {
        let mut key: usize = 0;
        let sub = wide(RUN_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) != 0 {
            return false;
        }
        let name = wide(APP_NAME);
        let mut buf = vec![0u16; 512];
        let mut bytes = (buf.len() * 2) as u32;
        let mut kind = 0u32;
        let r = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            buf.as_mut_ptr() as *mut u8,
            &mut bytes,
        );
        RegCloseKey(key);
        r == 0
    }
}

pub fn set_autostart(enable: bool) -> Result<(), String> {
    unsafe {
        let mut key: usize = 0;
        let sub = wide(RUN_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
            return Err("无法打开注册表 Run 键".into());
        }
        let name = wide(APP_NAME);
        let res = if enable {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let data = wide(&format!("\"{}\"", exe.display()));
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(key, name.as_ptr())
        };
        RegCloseKey(key);
        if res == 0 {
            Ok(())
        } else {
            Err(format!("注册表操作失败（{res}）"))
        }
    }
}

static CLOSE_TO_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_close_to_tray(value: bool) {
    CLOSE_TO_TRAY.store(value, std::sync::atomic::Ordering::SeqCst);
}

pub fn close_to_tray_mode() -> bool {
    CLOSE_TO_TRAY.load(std::sync::atomic::Ordering::SeqCst)
}

/// 启动一段时间后裁剪一次自身工作集（GPUI 首帧会缓存较多纹理）
pub fn trim_self_once(delay_secs: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(delay_secs));
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    });
}

// ---------- 最大化 / 还原 ----------

const SW_MAXIMIZE: i32 = 3;
const SW_RESTORE: i32 = 9;

/// 最大化 / 还原。走系统 ShowWindowAsync，GPUI 才会收到 WM_SIZE 并重排内容
pub fn toggle_maximize() {
    let hwnd = find_own_window();
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if IsZoomed(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        } else {
            ShowWindowAsync(hwnd, SW_MAXIMIZE);
        }
    }
}
