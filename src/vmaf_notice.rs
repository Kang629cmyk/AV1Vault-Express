//! Non-modal notices. The worker never waits for the user or opens a URL.
use crate::{ffi::*, i18n};
use serde_json::Value;
use std::{
    ptr::{null, null_mut},
    sync::{Mutex, OnceLock},
};
const URL: &str = "https://github.com/Kang629cmyk/AV1Vault-Express/releases/latest";
fn tr(k: &str) -> &'static str {
    static TEXT: OnceLock<Value> = OnceLock::new();
    TEXT.get_or_init(|| serde_json::from_str(include_str!("vmaf_notice.json")).unwrap())[k]
        [i18n::get() as usize]
        .as_str()
        .unwrap()
}
pub fn label(reason: &str) -> (&'static str, u32) {
    match reason {
        "" => (tr("gpu"), 0x198c62),
        "cpu_requested" | "near_threshold" => (tr(reason), 0x398adb),
        _ => (tr("cpu"), 0xde8722),
    }
}
pub fn warning(reason: &str, files: &Value) -> Option<String> {
    if matches!(reason, "" | "cpu_requested" | "near_threshold") {
        return None;
    }
    let mut lines = vec![];
    for k in ["missing", "corrupt", "unreadable"] {
        if let Some(names) = files[k].as_array() {
            lines.push(format!(
                "{}\r\n{}",
                tr(k),
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    if lines.is_empty() {
        lines.push(format!(
            "{}\r\n{}",
            tr(match reason {
                "oom" | "driver" | "timeout" => reason,
                _ => "generic",
            }),
            reason
        ));
    } else {
        lines.push(tr("repair").into());
    }
    lines.push(tr("effect").into());
    Some(lines.join("\r\n\r\n"))
}
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn first(reason: &str) -> bool {
    let mut seen = SEEN.lock().unwrap();
    if seen.iter().any(|x| x == reason) {
        return false;
    }
    seen.push(reason.to_string());
    true
}

#[link(name = "user32")]
extern "system" {
    fn DestroyWindow(h: HWND) -> i32;
    fn GetDpiForWindow(h: HWND) -> u32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(id: i32) -> HANDLE;
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == 0x111 && w >> 16 == 0 {
        match w & 65535 {
            101 => {
                if ShellExecuteW(
                    h,
                    wide("open").as_ptr(),
                    wide(URL).as_ptr(),
                    null(),
                    null(),
                    1,
                ) as isize
                    <= 32
                {
                    MessageBoxW(
                        h,
                        wide(&format!("{}\r\n{URL}", tr("error"))).as_ptr(),
                        wide("AV1Vault Express").as_ptr(),
                        0x30,
                    );
                }
            }
            102 => {
                DestroyWindow(h);
            }
            _ => {}
        }
        return 0;
    }
    DefWindowProcW(h, m, w, l)
}

pub unsafe fn show(parent: HWND, body: &str, repair: bool) {
    let name = wide("AV1VaultScoringNotice");
    let inst = GetModuleHandleW(null());
    let class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: LoadIconW(inst, 1 as *const u16),
        hCursor: LoadCursorW(null_mut(), 32512 as *const u16),
        hbrBackground: 16 as HANDLE,
        lpszMenuName: null(),
        lpszClassName: name.as_ptr(),
    };
    RegisterClassW(&class);
    let dpi = GetDpiForWindow(parent).max(96) as i32;
    let px = |x: i32| x * dpi / 96;
    let width = px(520).min(GetSystemMetrics(0) - 20);
    let height = px(if repair { 386 } else { 266 }).min(GetSystemMetrics(1) - 70);
    let h = CreateWindowExW(
        0,
        name.as_ptr(),
        wide(tr("title")).as_ptr(),
        0x00c80000,
        (GetSystemMetrics(0) - width) / 2,
        (GetSystemMetrics(1) - height) / 2,
        width,
        height,
        parent,
        null_mut(),
        inst,
        null_mut(),
    );
    if h.is_null() {
        return;
    }
    let child = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, t: i32, id: usize| {
        let c = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            0x50000000 | style,
            x,
            y,
            w,
            t,
            h,
            id as _,
            inst,
            null_mut(),
        );
        SendMessageW(c, 0x30, GetStockObject(17) as usize, 1);
    };
    child(
        "EDIT",
        body,
        0x00200804,
        px(18),
        px(16),
        width - px(48),
        height - px(124),
        0,
    );
    if repair {
        child(
            "BUTTON",
            tr("download"),
            0x10000,
            px(18),
            height - px(92),
            px(164),
            px(34),
            101,
        );
    }
    child(
        "BUTTON",
        tr("keep"),
        0x10001,
        width - px(222),
        height - px(92),
        px(192),
        px(34),
        102,
    );
    ShowWindow(h, 4);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_and_once() {
        for k in ["", "near_threshold", "cpu_requested"] {
            assert!(warning(k, &Value::Null).is_none());
        }
        assert!(first("test_once"));
        assert!(!first("test_once"));
        for k in ["oom", "driver", "cuda_process", "timeout"] {
            assert!(warning(k, &Value::Null).unwrap().contains(k));
        }
    }
    #[test]
    fn lists_all_files() {
        let text=warning("runtime_files",&serde_json::json!({"missing":["one.dll","two.exe"],"corrupt":["three.dll"],"unreadable":["model.json"]})).unwrap();
        for f in ["one.dll", "two.exe", "three.dll", "model.json"] {
            assert!(text.contains(f));
        }
    }
}
