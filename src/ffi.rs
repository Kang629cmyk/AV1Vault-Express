//! The few Win32 calls the program needs, declared directly (no binding crate).
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms, dead_code)]
use std::ffi::c_void;

pub type HWND = *mut c_void;
pub type HANDLE = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
pub struct WNDCLASSW {
    pub style: u32, pub lpfnWndProc: Option<WNDPROC>, pub cbClsExtra: i32, pub cbWndExtra: i32,
    pub hInstance: HANDLE, pub hIcon: HANDLE, pub hCursor: HANDLE, pub hbrBackground: HANDLE,
    pub lpszMenuName: *const u16, pub lpszClassName: *const u16,
}
#[repr(C)] pub struct POINT { pub x: i32, pub y: i32 }
#[repr(C)] pub struct MSG { pub hwnd: HWND, pub message: u32, pub wParam: WPARAM, pub lParam: LPARAM, pub time: u32, pub pt: POINT, pub private: u32 }
#[repr(C)] pub struct RECT { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
#[repr(C)] pub struct INITCOMMONCONTROLSEX { pub dwSize: u32, pub dwICC: u32 }
#[repr(C)] #[derive(Default)]
pub struct JOBOBJECT_BASIC_LIMIT_INFORMATION {
    pub PerProcessUserTimeLimit: i64, pub PerJobUserTimeLimit: i64, pub LimitFlags: u32,
    pub MinimumWorkingSetSize: usize, pub MaximumWorkingSetSize: usize, pub ActiveProcessLimit: u32,
    pub Affinity: usize, pub PriorityClass: u32, pub SchedulingClass: u32,
}
#[repr(C)] #[derive(Default)] pub struct IO_COUNTERS { pub a: [u64; 6] }
#[repr(C)] #[derive(Default)]
pub struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
    pub Basic: JOBOBJECT_BASIC_LIMIT_INFORMATION, pub Io: IO_COUNTERS, pub ProcessMemoryLimit: usize,
    pub JobMemoryLimit: usize, pub PeakProcessMemoryUsed: usize, pub PeakJobMemoryUsed: usize,
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const WNDCLASSW) -> u16;
    pub fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
                           parent: HWND, menu: HANDLE, inst: HANDLE, param: *const c_void) -> HWND;
    pub fn DefWindowProcW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn GetMessageW(m: *mut MSG, h: HWND, a: u32, b: u32) -> i32;
    pub fn IsDialogMessageW(h: HWND, m: *mut MSG) -> i32;
    pub fn TranslateMessage(m: *const MSG) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(code: i32);
    pub fn PostMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> i32;
    pub fn SendMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn SetWindowTextW(h: HWND, s: *const u16) -> i32;
    pub fn LoadCursorW(inst: HANDLE, name: *const u16) -> HANDLE;
    pub fn LoadIconW(inst: HANDLE, name: *const u16) -> HANDLE;
    pub fn LoadImageW(inst: HANDLE, name: *const u16, kind: u32, cx: i32, cy: i32, flags: u32) -> HANDLE;
    pub fn GetSystemMetrics(i: i32) -> i32;
    pub fn AdjustWindowRectEx(r: *mut RECT, style: u32, menu: i32, ex: u32) -> i32;
    pub fn ShowWindow(h: HWND, cmd: i32) -> i32;
    pub fn EnableWindow(h: HWND, enable: i32) -> i32;
    pub fn ChangeWindowMessageFilterEx(h: HWND, m: u32, action: u32, p: *mut c_void) -> i32;
    pub fn MessageBoxW(h: HWND, text: *const u16, cap: *const u16, t: u32) -> i32;
    pub fn GetSysColorBrush(i: i32) -> HANDLE;
    pub fn GetDC(h: HWND) -> HANDLE;
    pub fn ReleaseDC(h: HWND, dc: HANDLE) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, it: u32, ul: u32, so: u32, cs: u32, op: u32,
                       cp: u32, q: u32, pf: u32, face: *const u16) -> HANDLE;
    pub fn GetDeviceCaps(dc: HANDLE, i: i32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    pub fn DragAcceptFiles(h: HWND, accept: i32);
    pub fn DragQueryFileW(d: HANDLE, i: u32, buf: *mut u16, n: u32) -> u32;
    pub fn DragFinish(d: HANDLE);
    pub fn ShellExecuteW(h: HWND, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> HANDLE;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> HANDLE;
    pub fn CreateJobObjectW(sa: *const c_void, name: *const u16) -> HANDLE;
    pub fn SetInformationJobObject(job: HANDLE, class: i32, info: *const c_void, len: u32) -> i32;
    pub fn AssignProcessToJobObject(job: HANDLE, process: HANDLE) -> i32;
    pub fn TerminateJobObject(job: HANDLE, code: u32) -> i32;
    pub fn GetUserDefaultUILanguage() -> u16;
    pub fn CloseHandle(h: HANDLE) -> i32;
}
#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(p: *const INITCOMMONCONTROLSEX) -> i32;
}

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
