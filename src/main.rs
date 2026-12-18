//! AV1Vault Express: drop videos or folders, get AV1 files. No install, no Python.
#![windows_subsystem = "windows"]

mod archive_inbox;
mod core;
mod ffi;
mod i18n;
mod skin;
mod vmaf_notice;

use crate::core::{Ctx, Env, Ev, Mode, Outcome};
use crate::ffi::*;
use crate::i18n::{t, tf, K};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- settings

fn settings_path() -> PathBuf {
    Env::locate().data.join("settings.json")
}
fn load_settings() -> (u8, Mode) {
    let v: Value = std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(json!({}));
    let lang = v["lang"]
        .as_str()
        .and_then(|c| i18n::CODES.iter().position(|x| *x == c))
        .map(|i| i as u8)
        .unwrap_or_else(i18n::system_default);
    (
        lang,
        v["mode"]
            .as_str()
            .and_then(Mode::from_id)
            .unwrap_or(Mode::Interp),
    )
}
fn save_settings(lang: u8, mode: Mode) {
    let _ = std::fs::write(settings_path(), serde_json::to_string_pretty(&json!({"lang": i18n::CODES[lang as usize], "mode": mode.id(),"theme":skin::theme(),"accent":skin::accent()})).unwrap());
}

// ---------------------------------------------------------------- batch worker (shared by GUI and CLI)

struct Batch {
    queue: Mutex<VecDeque<(PathBuf, Mode)>>,
    running: AtomicBool,
    cancel: Arc<AtomicBool>,
}

fn worker(batch: Arc<Batch>, emit: Arc<dyn Fn(Ev) + Send + Sync>) -> (usize, usize, usize, usize) {
    let emit2 = emit.clone();
    let ctx = Ctx::new(
        Env::locate(),
        batch.cancel.clone(),
        Box::new(move |e| emit2(e)),
    );
    let (mut done, mut skipped, mut below, mut failed) = (0, 0, 0, 0);
    emit(Ev::Status(t(K::Preflight).into(), 0.0));
    let pre = (|| -> core::R<String> {
        for p in [&ctx.env.nvencc, &ctx.env.ffmpeg, &ctx.env.ffprobe] {
            if !p.is_file() {
                return Err(core::Err::Msg(tf(K::Missing, &[&p.display()])));
            }
        }
        let h = core::verify_package(&ctx.env)?;
        core::check_gpu(&ctx)?;
        Ok(h)
    })();
    let runtime = match pre {
        Ok(h) => h,
        Err(e) => {
            emit(Ev::Log(e.to_string()));
            let mut q = batch.queue.lock().unwrap();
            failed += q.len();
            q.clear();
            batch.running.store(false, Ordering::SeqCst);
            emit(Ev::Status(e.to_string(), -2.));
            archive_inbox::batch(0, 0, 0, failed, false);
            return (0, 0, 0, failed);
        }
    };
    let mut index = 0;
    loop {
        let item = {
            let mut q = batch.queue.lock().unwrap();
            match q.pop_front() {
                Some(x) => x,
                None => {
                    batch.running.store(false, Ordering::SeqCst);
                    break;
                }
            }
        };
        if batch.cancel.load(Ordering::SeqCst) {
            failed += 1;
            continue;
        }
        index += 1;
        let remaining = batch.queue.lock().unwrap().len();
        emit(Ev::Log(tf(
            K::FileHead,
            &[&index, &(index + remaining), &item.0.display()],
        )));
        skin::current(index, index + remaining, &item.0.file_name().unwrap_or_default().to_string_lossy());
        match core::convert(&ctx, &item.0, item.1, &runtime) {
            Outcome::Done => done += 1,
            Outcome::Skipped => skipped += 1,
            Outcome::BelowTarget => below += 1,
            Outcome::Failed => failed += 1,
        }
    }
    skin::current(0, 0, "");
    if batch.cancel.load(Ordering::SeqCst) {
        emit(Ev::Log(t(K::Stopped).into()));
    }
    if !archive_inbox::batch(done, skipped, below, failed, batch.cancel.load(Ordering::SeqCst)) {
        emit(Ev::Log("AV1Vault archive inbox unavailable.".into()));
    }
    emit(Ev::Log(tf(K::BatchDone, &[&done, &skipped, &below, &failed])));
    let value = if batch.cancel.load(Ordering::SeqCst) {
        -3.0
    } else if failed > 0 {
        -2.0
    } else if below > 0 {
        -4.0 // finished, but some results are below the quality target
    } else {
        -1.0
    };
    emit(Ev::Status(
        tf(K::BatchDone, &[&done, &skipped, &below, &failed]),
        value,
    ));
    (done, skipped, below, failed)
}

/// Queue dropped paths; start the worker if it is idle. Returns false when nothing was found.
fn enqueue(
    batch: &Arc<Batch>,
    paths: &[PathBuf],
    mode: Mode,
    emit: Arc<dyn Fn(Ev) + Send + Sync>,
) -> bool {
    let files = core::expand(paths);
    if files.is_empty() {
        emit(Ev::Log(tf(
            K::NoVideoFound,
            &[&paths
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")],
        )));
        return false;
    }
    emit(Ev::Log(tf(K::Added, &[&files.len()])));
    let mut q = batch.queue.lock().unwrap();
    q.extend(files.into_iter().map(|f| (f, mode)));
    if !batch.running.swap(true, Ordering::SeqCst) {
        batch.cancel.store(false, Ordering::SeqCst);
        let b = batch.clone();
        std::thread::spawn(move || {
            worker(b, emit);
        });
    } else {
        emit(Ev::Log(t(K::Busy).into()));
    }
    true
}

// ---------------------------------------------------------------- CLI (for tests and scripting)

fn cli(args: Vec<String>) -> i32 {
    let mut mode = load_settings().1;
    let mut paths = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--mode" => mode = it.next().and_then(|m| Mode::from_id(&m)).unwrap_or(mode),
            "--lang" => {
                if let Some(l) = it.next() {
                    if let Some(i) = i18n::CODES.iter().position(|c| *c == l) {
                        i18n::set(i as u8)
                    }
                }
            }
            _ => paths.push(PathBuf::from(a)),
        }
    }
    let batch = Arc::new(Batch {
        queue: Mutex::default(),
        running: AtomicBool::new(false),
        cancel: Arc::default(),
    });
    let emit: Arc<dyn Fn(Ev) + Send + Sync> = Arc::new(|e| match e {
        Ev::Log(s) => println!("{s}"),
        Ev::Scoring(reason, files) => {
            println!("{}", vmaf_notice::label(&reason).0);
            if let Some(text) = vmaf_notice::warning(&reason, &files) {
                if vmaf_notice::first(&reason) { eprintln!("{text}"); }
            }
        }
        Ev::Status(s, p) => {
            if p >= 0.0 {
                println!("  .. {s}")
            }
        }
        Ev::Output(_) => {}
    });
    let files = core::expand(&paths);
    if files.is_empty() {
        println!("{}", tf(K::NoVideoFound, &[&""]));
        return 2;
    }
    batch
        .queue
        .lock()
        .unwrap()
        .extend(files.into_iter().map(|f| (f, mode)));
    batch.running.store(true, Ordering::SeqCst);
    let (_, _, below, failed) = worker(batch, emit);
    if failed > 0 || below > 0 {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------- window

const ID_MODE: usize = 101; // 101..=104
const ID_LANG: usize = 110;
const ID_STOP: usize = 120;
const ID_OPEN: usize = 121;
const WM_APP_EVENT: u32 = 0x8001;

struct Ui {
    hwnd: HWND,
    radios: [HWND; 4],
    menus: [HWND; 3],
    status: HWND,
    log: HWND,
    stop: HWND,
    open: HWND,
    rx: Receiver<Ev>,
    tx: Sender<Ev>,
    batch: Arc<Batch>,
    mode: Mode,
    last_out: Option<PathBuf>,
    log_file: PathBuf,
}
thread_local! { static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; }

fn set_text(h: HWND, s: &str) {
    let w = wide(&s.replace('\n', "\r\n"));
    unsafe {
        SetWindowTextW(h, w.as_ptr());
    }
}

fn apply_language(ui: &Ui) {
    unsafe {
        skin::labels(ui.hwnd);
    }
    set_text(ui.hwnd, "AV1Vault Express");
    for (h, k) in ui.radios.iter().zip(skin::modes()) {
        set_text(*h, k);
    }
    for (h, k) in ui.menus.iter().zip(skin::names()) {
        set_text(*h, k);
    }
    set_text(ui.stop, t(K::Stop));
    set_text(ui.open, t(K::OpenOut));
    if !ui.batch.running.load(Ordering::SeqCst) {
        set_text(ui.status, t(K::Idle));
    }
}

fn emitter(hwnd: HWND, tx: Sender<Ev>) -> Arc<dyn Fn(Ev) + Send + Sync> {
    let h = hwnd as usize;
    let tx = Mutex::new(tx);
    Arc::new(move |e| {
        let _ = tx.lock().unwrap().send(e);
        unsafe {
            PostMessageW(h as HWND, WM_APP_EVENT, 0, 0);
        }
    })
}

fn append_log(ui: &Ui, s: &str) {
    let line = format!("{s}\r\n");
    let w = wide(&line.replace("\r\n", "\n").replace('\n', "\r\n"));
    unsafe {
        let len = 0x7fff_ffff;
        SendMessageW(ui.log, 0x00B1, len, len as isize); // EM_SETSEL to the end
        SendMessageW(ui.log, 0x00C2, 0, w.as_ptr() as isize); // EM_REPLACESEL
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&ui.log_file)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "{secs} {s}");
    }
}

fn start(ui: &Ui, paths: Vec<PathBuf>) {
    if !enqueue(&ui.batch, &paths, ui.mode, emitter(ui.hwnd, ui.tx.clone())) {
        unsafe {
            skin::show_details(ui.hwnd, ui);
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        0x14 => 1,
        0xf => {
            skin::paint(hwnd);
            0
        }
        0x2b => {
            skin::button(lp);
            1
        }
        0x138 | 0x133 => skin::log_color(wp as HANDLE),
        0x1a | 0x31a => {
            skin::refresh(hwnd);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        0x0233 => {
            // WM_DROPFILES
            let drop = wp as HANDLE;
            let n = DragQueryFileW(drop, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
            let mut paths = Vec::new();
            for i in 0..n {
                let len = DragQueryFileW(drop, i, std::ptr::null_mut(), 0);
                let mut buf = vec![0u16; len as usize + 1];
                DragQueryFileW(drop, i, buf.as_mut_ptr(), len + 1);
                use std::os::windows::ffi::OsStringExt;
                paths.push(PathBuf::from(std::ffi::OsString::from_wide(
                    &buf[..len as usize],
                )));
            }
            DragFinish(drop);
            UI.with(|u| {
                if let Some(ui) = u.borrow().as_ref() {
                    start(ui, paths)
                }
            });
            0
        }
        0x0111 => {
            // WM_COMMAND
            let id = wp & 0xffff;
            let code = (wp >> 16) & 0xffff;
            if code != 0 {
                return 0;
            }
            if id == 132 {
                skin::browse(hwnd);
                return 0;
            }
            if id == 131 {
                UI.with(|u| {
                    if let Some(ui) = u.borrow().as_ref() {
                        skin::toggle(hwnd, ui);
                    }
                });
                return 0;
            }
            if matches!(id, ID_LANG | skin::THEME | skin::COLOR) {
                skin::menu(hwnd, id);
                return 0;
            }
            UI.with(|u| {
                let mut b = u.borrow_mut();
                let Some(ui) = b.as_mut() else { return };
                match id {
                    i if (ID_MODE..ID_MODE + 4).contains(&i) && code == 0 => {
                        ui.mode = Mode::all()[i - ID_MODE];
                        skin::select(ui.mode);
                        save_settings(i18n::get(), ui.mode);
                        skin::redraw(hwnd);
                    }
                    ID_STOP if code == 0 => {
                        if ui.batch.running.load(Ordering::SeqCst) {
                            ui.batch.cancel.store(true, Ordering::SeqCst);
                            ui.batch.queue.lock().unwrap().clear();
                            set_text(ui.status, t(K::Stopping));
                            KILL.with(|k| {
                                if let Some(f) = k.borrow().as_ref() {
                                    f()
                                }
                            });
                        }
                    }
                    ID_OPEN if code == 0 => {
                        if let Some(p) = &ui.last_out {
                            let w = wide(&p.display().to_string());
                            let op = wide("open");
                            ShellExecuteW(
                                hwnd,
                                op.as_ptr(),
                                w.as_ptr(),
                                std::ptr::null(),
                                std::ptr::null(),
                                1,
                            );
                        }
                    }
                    _ => {}
                }
            });
            0
        }
        WM_APP_EVENT => {
            let mut notices = Vec::new();
            UI.with(|u| {
                let mut b = u.borrow_mut();
                let Some(ui) = b.as_mut() else { return };
                while let Ok(e) = ui.rx.try_recv() {
                    match e {
                        Ev::Log(s) => append_log(ui, &s),
                        Ev::Scoring(reason, files) => {
                            let (label, color) = vmaf_notice::label(&reason);
                            skin::scoring(label, color);
                            skin::redraw(hwnd);
                            if let Some(text) = vmaf_notice::warning(&reason, &files) {
                                if vmaf_notice::first(&reason) {
                                    append_log(ui, &text);
                                    notices.push((text, reason == "runtime_files"));
                                }
                            }
                        }
                        Ev::Status(s, p) => {
                            set_text(ui.status, &s);
                            skin::report(&s, p);
                            if p == -2.0 || p == -4.0 {
                                skin::show_details(hwnd, ui);
                            }
                            skin::redraw(hwnd);
                        }
                        Ev::Output(p) => {
                            ui.last_out = Some(p);
                            EnableWindow(ui.open, 1);
                        }
                    }
                }
                let running = ui.batch.running.load(Ordering::SeqCst);
                ShowWindow(ui.stop, if running { 5 } else { 0 });
                EnableWindow(ui.stop, running as i32);
            });
            for (body, repair) in notices { vmaf_notice::show(hwnd, &body, repair); }
            0
        }
        0x0002 => {
            // WM_DESTROY
            UI.with(|u| {
                if let Some(ui) = u.borrow().as_ref() {
                    ui.batch.cancel.store(true, Ordering::SeqCst);
                }
            });
            KILL.with(|k| {
                if let Some(f) = k.borrow().as_ref() {
                    f()
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

thread_local! { static KILL: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) }; }

fn gui(initial: Vec<PathBuf>) {
    let (lang, mode) = load_settings();
    i18n::set(lang);
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: 8,
            dwICC: 0x0000_00FF,
        };
        InitCommonControlsEx(&icc);
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide("AV1VaultExpress");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: LoadIconW(inst, 1 as *const u16), // assets/brand/moon-jade.ico (express.rc)
            hCursor: LoadCursorW(std::ptr::null_mut(), 32512 as *const u16),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let dc = GetDC(std::ptr::null_mut());
        let dpi = GetDeviceCaps(dc, 90).max(96); // LOGPIXELSY
        ReleaseDC(std::ptr::null_mut(), dc);
        skin::init(dpi, mode);
        let s = |v: i32| v * dpi / 96;
        let style = 0x00C0_0000 | 0x0008_0000 | 0x0002_0000; // WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
        let mut r = RECT {
            left: 0,
            top: 0,
            right: s(760),
            bottom: s(skin::CLIENT_H),
        };
        AdjustWindowRectEx(&mut r, style, 0, 0x10); // WS_EX_ACCEPTFILES
        let title = wide("AV1Vault Express");
        let hwnd = CreateWindowExW(
            0x10,
            class.as_ptr(),
            title.as_ptr(),
            style | 0x02000000,
            0x8000_0000u32 as i32,
            0,
            r.right - r.left,
            r.bottom - r.top,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        // Title bar and taskbar: load each size from the icon group instead of letting Windows shrink the big one.
        for (kind, cx, cy) in [(0usize, 49, 50), (1, 11, 12)] {
            // ICON_SMALL / ICON_BIG with SM_CXSMICON / SM_CXICON (and the CY pair)
            let icon = LoadImageW(inst, 1 as *const u16, 1, GetSystemMetrics(cx), GetSystemMetrics(cy), 0);
            if !icon.is_null() {
                SendMessageW(hwnd, 0x0080, kind, icon as isize); // WM_SETICON
            }
        }
        // Allow drops from a non-elevated Explorer when this runs elevated.
        for m in [0x0233u32, 0x004A, 0x0049] {
            ChangeWindowMessageFilterEx(hwnd, m, 1, std::ptr::null_mut());
        }
        DragAcceptFiles(hwnd, 1);
        let face = wide("Microsoft JhengHei UI");
        let font = CreateFontW(-s(15), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let mk = |cls: &str, st: u32, ex: u32, x: i32, y: i32, w: i32, h: i32, id: usize| -> HWND {
            let c = wide(cls);
            let empty = wide("");
            let ctl = CreateWindowExW(
                ex,
                c.as_ptr(),
                empty.as_ptr(),
                0x4000_0000 | 0x1000_0000 | st,
                s(x),
                s(y),
                s(w),
                s(h),
                hwnd,
                id as HANDLE,
                inst,
                std::ptr::null(),
            );
            SendMessageW(ctl, 0x0030, font as usize, 1); // WM_SETFONT
            ctl
        };
        let btn = |id, x, y, w, h| mk("BUTTON", 0x1000b, 0, x, y, w, h, id);
        let menus = [
            btn(skin::THEME, 326, 21, 134, 38),
            btn(skin::COLOR, 470, 21, 120, 38),
            btn(ID_LANG, 600, 21, 136, 38),
        ];
        let radios = std::array::from_fn(|i| {
            btn(
                101 + i,
                24 + 364 * (i as i32 % 2),
                108 + 80 * (i as i32 / 2),
                348,
                70,
            )
        });
        let status = mk("BUTTON", 11 | 0x08000000, 0, 40, 456, 490, 40, 130);
        let log = mk(
            "EDIT",
            0x0004 | 0x0800 | 0x0040 | 0x00200000 | 0x10000,
            0,
            40,
            318,
            680,
            128,
            0,
        );
        SendMessageW(log, 0x00C5, 0, 0);
        let stop = btn(ID_STOP, 330, 552, 100, 36);
        btn(131, 608, 72, 128, 30);
        btn(132, 276, 431, 208, 44);
        let open = btn(ID_OPEN, 539, 456, 181, 40);
        for ctl in [stop, status, log, open] {
            ShowWindow(ctl, 0);
        }
        EnableWindow(stop, 0);
        EnableWindow(open, 0);
        let (tx, rx) = channel();
        let batch = Arc::new(Batch {
            queue: Mutex::default(),
            running: AtomicBool::new(false),
            cancel: Arc::default(),
        });
        let env = Env::locate();
        let ui = Ui {
            hwnd,
            menus,
            radios,
            status,
            log,
            stop,
            open,
            rx,
            tx,
            batch: batch.clone(),
            mode,
            last_out: None,
            log_file: env.data.join("express.log"),
        };
        apply_language(&ui);
        // Stop (and closing the window) terminates the job object holding every child process.
        UI.with(|u| *u.borrow_mut() = Some(ui));
        KILL.with(|k| {
            *k.borrow_mut() = Some(Box::new(move || {
                core::kill_registered();
            }))
        });
        skin::refresh(hwnd);
        ShowWindow(hwnd, 1);
        if !initial.is_empty() {
            UI.with(|u| {
                if let Some(ui) = u.borrow().as_ref() {
                    start(ui, initial)
                }
            });
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &mut msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--cli") {
        std::process::exit(cli(args[1..].to_vec()));
    }
    // Files dropped on the program icon start right away with the remembered mode.
    gui(args.into_iter().map(PathBuf::from).collect());
}
