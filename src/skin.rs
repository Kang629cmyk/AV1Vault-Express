use super::*;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize};
use Ordering::Relaxed as R;
/// Client height in 96-dpi units; below the progress bar only the version line.
pub const CLIENT_H: i32 = 644;
pub const THEME: usize = 111;
pub const COLOR: usize = 112;
const THEMES: [&str; 3] = ["system", "light", "dark"];
const COLORS: [&str; 5] = ["blue", "teal", "violet", "rose", "amber"];
static STYLE: AtomicUsize = AtomicUsize::new(2);
static ACC: AtomicUsize = AtomicUsize::new(1);
static DARK: AtomicBool = AtomicBool::new(false);
static MODE: AtomicUsize = AtomicUsize::new(1);
static DPI: AtomicI32 = AtomicI32::new(96);
static LOG_BRUSH: AtomicUsize = AtomicUsize::new(0);
static PROG: AtomicU32 = AtomicU32::new(0);
static CURRENT: Mutex<String> = Mutex::new(String::new());
static STAGE: Mutex<String> = Mutex::new(String::new());
/// Batch position and file name of the film being processed ("" when idle).
pub fn current(index: usize, total: usize, name: &str) {
    *CURRENT.lock().unwrap() = if name.is_empty() { String::new() } else { format!("{index}/{total}\u{2002}·\u{2002}{name}") };
}
/// One line above the progress bar: batch position, stage, then the file name (cut first when long).
static SCORING: Mutex<Option<(&'static str, u32)>> = Mutex::new(None);
pub fn scoring(label: &'static str, color: u32) { *SCORING.lock().unwrap() = Some((label, color)); }
fn status_line() -> String {
    let mut stage = STAGE.lock().unwrap().clone();
    if let Some((label,_)) = *SCORING.lock().unwrap() { stage = format!("{label} · {stage}"); }
    let cur = CURRENT.lock().unwrap().clone();
    if stage.is_empty() { return t(K::Idle).into(); }
    match cur.split_once('\u{2002}') {
        Some((pos, rest)) if BUSY.load(R) => format!("{pos}\u{2002}·\u{2002}{stage}\u{2002}{rest}"),
        _ => stage,
    }
}
pub fn progress(p: f64) {
    PROG.store((p.clamp(0., 100.) * 10.) as u32, R);
}
pub fn select(m: Mode) {
    MODE.store(Mode::all().iter().position(|x| *x == m).unwrap_or(1), R);
}
pub fn theme() -> &'static str {
    THEMES[STYLE.load(R)]
}
pub fn accent() -> &'static str {
    COLORS[ACC.load(R)]
}
pub fn init(dpi: i32, mode: Mode) {
    DPI.store(dpi, R);
    select(mode);
    if let Some(v) = std::fs::read(settings_path())
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        STYLE.store(THEMES.iter().position(|x| v["theme"] == *x).unwrap_or(2), R);
        ACC.store(
            COLORS.iter().position(|x| v["accent"] == *x).unwrap_or(1),
            R,
        );
    }
}
#[repr(C)]
struct Draw {
    kind: u32,
    id: u32,
    item: u32,
    action: u32,
    state: u32,
    h: HWND,
    dc: HANDLE,
    r: RECT,
    data: usize,
}
#[repr(C)]
struct Paint {
    dc: HANDLE,
    erase: i32,
    r: RECT,
    restore: i32,
    update: i32,
    bytes: [u8; 32],
}
#[link(name = "user32")]
extern "system" {
    fn BeginPaint(h: HWND, p: *mut Paint) -> HANDLE;
    fn EndPaint(h: HWND, p: *const Paint) -> i32;
    fn GetClientRect(h: HWND, r: *mut RECT) -> i32;
    fn GetWindowRect(h: HWND, r: *mut RECT) -> i32;
    fn FillRect(dc: HANDLE, r: *const RECT, b: HANDLE) -> i32;
    fn DrawTextW(dc: HANDLE, s: *const u16, n: i32, r: *mut RECT, f: u32) -> i32;

    fn RedrawWindow(h: HWND, r: *const RECT, region: HANDLE, flags: u32) -> i32;
    fn GetDlgItem(h: HWND, id: i32) -> HWND;
    fn CreatePopupMenu() -> HANDLE;
    fn DestroyMenu(h: HANDLE) -> i32;
    fn AppendMenuW(h: HANDLE, f: u32, id: usize, s: *const u16) -> i32;
    fn TrackPopupMenu(
        h: HANDLE,
        flags: u32,
        x: i32,
        y: i32,
        r: i32,
        w: HWND,
        rect: *const RECT,
    ) -> i32;
    fn GetWindowTextW(h: HWND, s: *mut u16, n: i32) -> i32;
    fn DrawFocusRect(dc: HANDLE, r: *const RECT) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(c: u32) -> HANDLE;
    fn DeleteObject(o: HANDLE) -> i32;
    fn SelectObject(dc: HANDLE, o: HANDLE) -> HANDLE;
    fn GetStockObject(i: i32) -> HANDLE;
    fn SetTextColor(dc: HANDLE, c: u32) -> u32;
    fn SetBkMode(dc: HANDLE, i: i32) -> i32;
    fn SetBkColor(dc: HANDLE, c: u32) -> u32;
    fn RoundRect(dc: HANDLE, x: i32, y: i32, x2: i32, y2: i32, w: i32, h: i32) -> i32;
    fn CreateCompatibleDC(dc: HANDLE) -> HANDLE;
    fn CreateCompatibleBitmap(dc: HANDLE, w: i32, h: i32) -> HANDLE;
    fn DeleteDC(dc: HANDLE) -> i32;
    fn CreateDIBSection(dc: HANDLE, info: *const BitmapInfo, usage: u32, bits: *mut *mut u8, section: HANDLE, offset: u32) -> HANDLE;
    fn BitBlt(
        dc: HANDLE,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: HANDLE,
        a: i32,
        b: i32,
        op: u32,
    ) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        k: usize,
        path: *const u16,
        name: *const u16,
        f: u32,
        kind: *mut u32,
        data: *mut u32,
        size: *mut u32,
    ) -> i32;
}
#[link(name = "msimg32")]
extern "system" {
    fn AlphaBlend(dc: HANDLE, x: i32, y: i32, w: i32, h: i32, src: HANDLE, sx: i32, sy: i32, sw: i32, sh: i32, f: u32) -> i32;
}
#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    important: u32,
    colors: u32,
}
/// 月影幽蘭 signature, pre-scaled for 100 / 125 / 150 / 200 % (tools/watermark.ps1): u32 width, u32 height,
/// then top-down premultiplied BGRA. Embedded, so the program never reads brand files at run time.
const SIGNATURES: [&[u8]; 4] = [
    include_bytes!("../assets/brand/moon-jade-watermark-96.bgra"),
    include_bytes!("../assets/brand/moon-jade-watermark-120.bgra"),
    include_bytes!("../assets/brand/moon-jade-watermark-144.bgra"),
    include_bytes!("../assets/brand/moon-jade-watermark-192.bgra"),
];
// Match Factory Trainer's 308 x 98 logical box, Uniform fit and 0.15 opacity.
const SIGNATURE_H: i32 = 98;
const SIGNATURE_W: i32 = 308;
const SIGNATURE_ALPHA: u32 = (255 * 15 + 50) / 100;
// Above the progress bar (y 596), behind the FPS figure. The source keeps ~6.5 % transparent margin
// below the strokes, so the visible logo ends about 8 px above the bar.
const WATERMARK_TOP: i32 = 596 - SIGNATURE_H + 2;
/// Draws the signature with its right edge at `right` and top at `top` (device pixels), always in its own
/// jade colours: it ignores the accent colour and the theme.
unsafe fn signature(dc: HANDLE, right: i32, top: i32) {
    let want = s(SIGNATURE_H);
    let dims = |b: &[u8]| {
        let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as i32;
        (n(0), n(4))
    };
    // Exact size for the current scale, else the smallest larger one (shrinking blurs less than growing).
    let raw = SIGNATURES
        .iter()
        .copied()
        .find(|b| dims(b).1 >= want)
        .unwrap_or(SIGNATURES[3]);
    let (w, h) = dims(raw);
    let info = BitmapInfo {
        size: 40,
        width: w,
        height: -h,
        planes: 1,
        bits: 32,
        compression: 0,
        image_size: 0,
        xppm: 0,
        yppm: 0,
        used: 0,
        important: 0,
        colors: 0,
    };
    let mut bits: *mut u8 = std::ptr::null_mut();
    let bmp = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        return;
    }
    std::ptr::copy_nonoverlapping(raw[8..].as_ptr(), bits, (w * h * 4) as usize);
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, bmp);
    let dw = w * want / h;
    let left = right - (s(SIGNATURE_W) + dw) / 2;
    // Apply global opacity once, preserving each pixel's premultiplied alpha.
    let blend = 0x0100_0000 | (SIGNATURE_ALPHA << 16);
    AlphaBlend(dc, left, top, dw, want, src, 0, 0, w, h, blend);
    SelectObject(src, old);
    DeleteDC(src);
    DeleteObject(bmp);
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(h: HWND, a: u32, v: *const i32, size: u32) -> i32;
}
fn s(n: i32) -> i32 {
    n * DPI.load(R) / 96
}
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
fn tr(a: &'static str, b: &'static str, c: &'static str) -> &'static str {
    [a, b, c][i18n::get() as usize]
}
fn themes() -> [&'static str; 3] {
    [
        tr("跟隨系統", "跟随系统", "System"),
        tr("淺色", "浅色", "Light"),
        tr("深色", "深色", "Dark"),
    ]
}
fn colors() -> [&'static str; 5] {
    [
        tr("海洋藍", "海洋蓝", "Ocean"),
        tr("湖水綠", "湖水绿", "Teal"),
        tr("電競紫", "电竞紫", "Violet"),
        tr("玫瑰紅", "玫瑰红", "Rose"),
        tr("橘黃色", "橘黄色", "Amber"),
    ]
}
struct Palette {
    bg: u32,
    panel: u32,
    ink: u32,
    sub: u32,
    line: u32,
    accent: u32,
    tint: u32,
}
fn palette() -> Palette {
    let i = ACC.load(R);
    if DARK.load(R) {
        Palette {
            bg: 0x191b20,
            panel: 0x24272e,
            ink: 0xf3f6ff,
            sub: 0xabb8ce,
            line: 0x41464f,
            // Teal (the default) is the 月影幽蘭 brand colour #38D9B0 on dark backgrounds.
            accent: [0x7fb6ff, 0x38d9b0, 0xbba1ff, 0xff93ae, 0xffbc71][i],
            tint: [0x1b304d, 0x153935, 0x302648, 0x432536, 0x3c3022][i],
        }
    } else {
        Palette {
            bg: 0xf4f6fa,
            panel: 0xffffff,
            ink: 0x182338,
            sub: 0x53647b,
            line: 0xd9e0eb,
            accent: [0x185dcc, 0x007666, 0x6941cc, 0xb72555, 0xa44a05][i],
            tint: [0xe7f0ff, 0xdff6f1, 0xefeafe, 0xffe9f0, 0xffefdc][i],
        }
    }
}
pub unsafe fn refresh(h: HWND) {
    let mut light = 1;
    RegGetValueW(
        0x80000001u32 as i32 as usize,
        wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
        wide("AppsUseLightTheme").as_ptr(),
        16,
        std::ptr::null_mut(),
        &mut light,
        &mut 4,
    );
    let dark = match STYLE.load(R) {
        0 => light == 0,
        2 => true,
        _ => false,
    };
    DARK.store(dark, R);
    let old = LOG_BRUSH.swap(CreateSolidBrush(rgb(palette().panel)) as usize, R);
    if old != 0 {
        DeleteObject(old as HANDLE);
    }
    DwmSetWindowAttribute(h, 20, &(dark as i32), 4);
    redraw(h);
}
pub unsafe fn redraw(h: HWND) {
    RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), 0x81);
}
pub unsafe fn menu(h: HWND, id: usize) {
    let (entries, idx) = match id {
        THEME => (themes().to_vec(), STYLE.load(R)),
        COLOR => (colors().to_vec(), ACC.load(R)),
        _ => (i18n::NAMES.to_vec(), i18n::get() as usize),
    };
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(GetDlgItem(h, id as i32), &mut r);
    let m = CreatePopupMenu();
    for (i, label) in entries.iter().enumerate() {
        AppendMenuW(m, if i == idx { 8 } else { 0 }, i + 1, wide(label).as_ptr());
    }
    let j = TrackPopupMenu(m, 0x182, r.left, r.bottom, 0, h, std::ptr::null()) - 1;
    DestroyMenu(m);
    if j < 0 {
        return;
    }
    match id {
        THEME => STYLE.store(j as usize, R),
        COLOR => ACC.store(j as usize, R),
        _ => i18n::set(j as u8),
    }
    UI.with(|u| {
        if let Some(ui) = u.borrow().as_ref() {
            save_settings(i18n::get(), ui.mode);
            apply_language(ui)
        }
    });
    refresh(h);
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: s(x),
        top: s(y),
        right: s(x + w),
        bottom: s(y + h),
    }
}
struct Canvas(HANDLE);
impl Canvas {
    unsafe fn boxy(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        let b = CreateSolidBrush(rgb(c));
        let p = SelectObject(self.0, GetStockObject(8));
        let old = SelectObject(self.0, b);
        RoundRect(
            self.0,
            s(x),
            s(y),
            s(x + w) + 1,
            s(y + h) + 1,
            s(r * 2),
            s(r * 2),
        );
        SelectObject(self.0, old);
        SelectObject(self.0, p);
        DeleteObject(b);
    }
    unsafe fn txt(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        label: &str,
        size: i32,
        weight: i32,
        c: u32,
        align: u32,
    ) {
        let face = if weight == 0 {
            "Segoe MDL2 Assets"
        } else {
            match i18n::get() {
                0 => "Microsoft JhengHei UI",
                1 => "Microsoft YaHei UI",
                _ => "Segoe UI",
            }
        };
        let font = CreateFontW(
            -s(size),
            0,
            0,
            0,
            if weight == 0 { 400 } else { weight },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(face).as_ptr(),
        );
        let old = SelectObject(self.0, font);
        SetTextColor(self.0, rgb(c));
        SetBkMode(self.0, 1);
        DrawTextW(
            self.0,
            wide(label).as_ptr(),
            -1,
            &mut rect(x, y, w, h),
            0x8824 | align,
        );
        SelectObject(self.0, old);
        DeleteObject(font);
    }
}
pub fn modes() -> [&'static str; 4] {
    [
        tr("僅壓縮", "仅压缩", "Compress only"),
        tr("補幀＋壓縮", "补帧＋压缩", "Interpolate"),
        tr("升頻＋壓縮", "放大＋压缩", "Upscale"),
        tr(
            "補幀＋升頻＋壓縮",
            "补帧＋放大＋压缩",
            "Interpolate + upscale",
        ),
    ]
}
pub fn drop_text() -> &'static str {
    tr(
        "拖曳影片或資料夾到這裡",
        "拖入视频或文件夹",
        "Drop videos or folders here",
    )
}
pub unsafe fn log_color(dc: HANDLE) -> isize {
    let p = palette();
    SetBkColor(dc, rgb(p.panel));
    SetTextColor(dc, rgb(p.sub));
    LOG_BRUSH.load(R) as isize
}
pub unsafe fn paint(h: HWND) {
    let mut ps: Paint = std::mem::zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
    let old = SelectObject(mem, bmp);
    let g = Canvas(mem);
    let p = palette();
    let bg = CreateSolidBrush(rgb(p.bg));
    FillRect(mem, &r, bg);
    DeleteObject(bg);
    g.boxy(24, 20, 40, 40, 11, p.accent);
    g.txt(24, 20, 40, 40, "\u{e768}", 20, 0, p.panel, 1);
    g.txt(76, 16, 250, 45, "AV1Vault Express", 22, 700, p.ink, 0);
    g.txt(
        24,
        76,
        300,
        24,
        tr("處理模式", "处理模式", "Processing mode"),
        15,
        700,
        p.ink,
        0,
    );

    if DETAILS.load(R) {
        g.boxy(24, 272, 712, 238, 14, p.panel);
        g.txt(40,282,686,28,"AV1 NVENC     /     Auto CQ     /     VMAF 93     /     P5 91     /     FRUC     /     RTX VSR",14,600,p.accent,0);
    } else {
        g.boxy(24, 272, 712, 238, 14, p.panel);
        let edge = if BUSY.load(R) { p.accent } else { p.sub };
        for n in 0..68 {
            for y in [272, 509] {
                g.boxy(42 + n * 10, y, 5, 1, 0, edge);
            }
        }
        for n in 0..21 {
            for x in [24, 735] {
                g.boxy(x, 288 + n * 10, 1, 5, 0, edge);
            }
        }
        g.txt(24, 303, 712, 40, "\u{e898}", 34, 0, p.accent, 1);
        g.txt(24, 351, 712, 32, drop_text(), 21, 700, p.ink, 1);
        g.txt(
            24,
            387,
            712,
            24,
            tr(
                "放開即開始，成品存入原檔旁的 AV1Vault-Express 資料夾",
                "松开即开始，成品存入原文件旁的 AV1Vault-Express 文件夹",
                "Release to convert into an AV1Vault-Express folder beside each original",
            ),
            14,
            400,
            p.sub,
            1,
        );
    }
    // Background layer only: keep the progress bar, FPS and labels unobscured.
    signature(mem, s(736 - 4), s(WATERMARK_TOP));
    let v = PROG.load(R) as i32;
    let fps = FPS.load(R);
    let speed = if fps > 0 {
        format!("{:.1} FPS", fps as f64 / 10.)
    } else {
        "— FPS".into()
    };
    let c = if BUSY.load(R) { p.accent } else { p.sub };
    let status_color = SCORING.lock().unwrap().map(|s| s.1).unwrap_or(p.sub);
    g.txt(24, 524, 712, 24, &status_line(), 13, 400, status_color, 0);
    g.txt(24, 556, 200, 30, &format!("{}%", v / 10), 18, 700, c, 0);
    g.txt(536, 556, 200, 30, &speed, 18, 700, c, 2);
    g.boxy(24, 596, 712, 8, 4, p.line);
    if v > 0 {
        g.boxy(24, 596, (712 * v / 1000).max(8), 8, 4, p.accent);
    }
    g.txt(24, 612, 300, 20, concat!("v", env!("CARGO_PKG_VERSION")), 13, 400, p.sub, 0);
    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, 0x00cc0020);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(h, &ps);
}

pub unsafe fn button(lp: isize) {
    let d = &*(lp as *const Draw);
    let id = d.id as usize;
    let g = Canvas(d.dc);
    let p = palette();
    let b = CreateSolidBrush(rgb(p.bg));
    FillRect(d.dc, &d.r, b);
    DeleteObject(b);
    let pressed = d.state & 1 != 0;
    let disabled = d.state & 4 != 0;
    let w = (d.r.right * 96 + DPI.load(R) / 2) / DPI.load(R);
    let h = (d.r.bottom * 96 + DPI.load(R) / 2) / DPI.load(R);
    let focus = d.state & 16 != 0 && d.state & 512 == 0;
    if (101..105).contains(&id) {
        let i = id - 101;
        let on = MODE.load(R) == i;
        let sub = [
            tr(
                "保留原始解析度與幀率",
                "保留原始分辨率和帧率",
                "Keep resolution and frame rate",
            ),
            tr(
                "低於 60 fps 時自動補幀",
                "低于 60 fps 时自动补帧",
                "Smooth motion below 60 fps",
            ),
            tr(
                "解析度放大 2 倍，最高 4K",
                "分辨率放大 2 倍，最高 4K",
                "Double resolution, up to 4K",
            ),
            tr(
                "自動補幀並放大至最高 4K",
                "自动补帧并放大至最高 4K",
                "Up to 60 fps and 4K",
            ),
        ][i];
        g.boxy(
            0,
            0,
            w,
            h,
            12,
            if on || pressed { p.accent } else { p.line },
        );
        let k = if on { 2 } else { 1 };
        g.boxy(
            k,
            k,
            w - 2 * k,
            h - 2 * k,
            12 - k,
            if on || pressed { p.tint } else { p.panel },
        );
        g.txt(
            12,
            0,
            38,
            h,
            ["\u{e799}", "\u{e916}", "\u{e740}", "\u{e7f4}"][i],
            22,
            0,
            if on { p.accent } else { p.sub },
            1,
        );
        g.txt(
            58,
            10,
            w - 94,
            25,
            modes()[i],
            16,
            700,
            if on { p.accent } else { p.ink },
            0,
        );
        g.txt(58, 35, w - 70, 24, sub, 13, 400, p.sub, 0);
        if on {
            g.txt(w - 37, 0, 28, h, "\u{e73e}", 17, 0, p.accent, 1);
        }
    } else if id == 132 {
        g.boxy(0, 0, w, h, 10, if pressed { p.sub } else { p.accent });
        g.txt(0, 0, w, h, choose(), 15, 700, p.panel, 1);
    } else if id == 130 {
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(d.h, buf.as_mut_ptr(), 512);
        g.boxy(1, 16, 8, 8, 4, p.accent);
        g.txt(
            17,
            0,
            w - 17,
            h,
            &String::from_utf16_lossy(&buf[..len as usize]),
            14,
            600,
            p.ink,
            0,
        );
    } else {
        let (icon, label) = match id {
            131 => ("\u{e713}", detail_label()),
            THEME => ("\u{e793}", themes()[STYLE.load(R)]),
            COLOR => ("\u{e790}", colors()[ACC.load(R)]),
            ID_LANG => ("\u{e774}", i18n::NAMES[i18n::get() as usize]),
            ID_STOP => ("\u{e71a}", t(K::Stop)),
            _ => ("\u{e838}", t(K::OpenOut)),
        };
        let c = if disabled { p.sub } else { p.ink };
        g.boxy(0, 0, w, h, 9, p.line);
        g.boxy(
            1,
            1,
            w - 2,
            h - 2,
            8,
            if pressed {
                p.tint
            } else if disabled {
                p.bg
            } else {
                p.panel
            },
        );
        g.txt(
            7,
            0,
            24,
            h,
            icon,
            15,
            0,
            if id == COLOR { p.accent } else { c },
            1,
        );
        let menu = id < 120;
        g.txt(
            32,
            0,
            w - if menu { 54 } else { 36 },
            h,
            label,
            14,
            600,
            c,
            1,
        );
        if menu {
            g.txt(w - 23, 0, 19, h, "\u{e70d}", 10, 0, p.sub, 1);
        }
    }
    if focus {
        DrawFocusRect(d.dc, &rect(4, 4, w - 8, h - 8));
    }
}
pub fn names() -> [&'static str; 3] {
    [
        themes()[STYLE.load(R)],
        colors()[ACC.load(R)],
        i18n::NAMES[i18n::get() as usize],
    ]
}

static DETAILS: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static FPS: AtomicU32 = AtomicU32::new(0);
pub fn choose() -> &'static str {
    tr("選擇影片並開始", "选择视频并开始", "Select videos to start")
}
pub fn detail_label() -> &'static str {
    if DETAILS.load(R) {
        tr("收起", "收起", "Hide")
    } else {
        tr("詳細資訊", "详细信息", "Details")
    }
}
pub fn report(s: &str, p: f64) {
    *SCORING.lock().unwrap() = None;
    let fps = s
        .split_once(" fps")
        .and_then(|(a, _)| {
            a.rsplit(|c: char| !c.is_ascii_digit() && c != '.')
                .next()?
                .parse::<f64>()
                .ok()
        })
        .unwrap_or(0.);
    FPS.store((fps * 10.) as u32, R);
    BUSY.store(p >= 0., R);
    // Stage without the per-frame counter: "GPU 處理中：120／300 張，85 fps（CQ 35）" -> "GPU 處理中（CQ 35）";
    // the speed is shown on the right, and the line stays short.
    let stage = match (s.find('：').or(s.find(": ")), s.rfind('（').or(s.rfind(" ("))) {
        (Some(a), Some(b)) if FPS.load(R) > 0 && b > a => format!("{}{}", &s[..a], &s[b..]),
        _ => s.to_string(),
    };
    *STAGE.lock().unwrap() = stage;
    if p == -1. || p == -4. {
        progress(100.);
    } else if p < 0. {
        progress(0.);
    } else if p >= 0. {
        progress(p)
    }
}
pub unsafe fn toggle(h: HWND, ui: &Ui) {
    let details = !DETAILS.fetch_xor(true, R);
    ShowWindow(GetDlgItem(h, 132), (!details) as i32 * 5);
    for c in [ui.log, ui.status, ui.open] {
        ShowWindow(c, details as i32 * 5);
    }
    set_text(GetDlgItem(h, 131), detail_label());
    redraw(h);
}
pub unsafe fn labels(h: HWND) {
    set_text(GetDlgItem(h, 131), detail_label());
    set_text(GetDlgItem(h, 132), choose());
}
#[repr(C)]
struct Ofn {
    size: u32,
    owner: HWND,
    instance: HANDLE,
    filter: *const u16,
    custom: *mut u16,
    custom_size: u32,
    index: u32,
    file: *mut u16,
    cap: u32,
    title: *mut u16,
    title_cap: u32,
    dir: *const u16,
    caption: *const u16,
    flags: u32,
    offset: u16,
    ext: u16,
    default_ext: *const u16,
    data: isize,
    hook: usize,
    template: *const u16,
    reserved: usize,
    extra: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(f: *mut Ofn) -> i32;
}
pub unsafe fn browse(h: HWND) {
    use std::os::windows::ffi::OsStringExt;
    let mut b = vec![0u16; 65536];
    let mut f: Ofn = std::mem::zeroed();
    let filter=wide("Video\0*.mp4;*.mkv;*.mov;*.avi;*.webm;*.m4v;*.ts;*.m2ts;*.wmv;*.flv;*.mpg;*.mpeg\0*.*\0*.*\0");
    f.size = std::mem::size_of::<Ofn>() as u32;
    f.owner = h;
    f.file = b.as_mut_ptr();
    f.cap = b.len() as u32;
    f.filter = filter.as_ptr();
    f.flags = 0x8120c;
    if GetOpenFileNameW(&mut f) == 0 {
        return;
    }
    let mut items = b
        .split(|x| *x == 0)
        .take_while(|a| !a.is_empty())
        .map(|a| PathBuf::from(std::ffi::OsString::from_wide(a)));
    if let Some(base) = items.next() {
        let mut paths: Vec<_> = items.map(|x| base.join(x)).collect();
        if paths.is_empty() {
            paths.push(base);
        }
        UI.with(|u| {
            if let Some(ui) = u.borrow().as_ref() {
                start(ui, paths);
            }
        });
    }
}

pub unsafe fn show_details(h: HWND, ui: &Ui) {
    if !DETAILS.load(R) {
        toggle(h, ui);
    }
}
