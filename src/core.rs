//! Conversion core: NVDEC -> [NVIDIA FRUC] -> [RTX VSR] -> AV1 NVENC, with a sampled VMAF search,
//! full-decode verification and skip of finished files. Port of AV1Vault-Studio express mode with
//! every setting fixed to the fastest defaults.
//!
//! Quality: the CQ is the largest one whose sample spans all reach VMAF 93 (mean) and 91 (P5). The
//! spans go through the SAME processing twice (lossless reference vs AV1), so VMAF measures the
//! compression loss only. The previous film's CQ is only where the search starts: every answer is
//! bracketed by a measured pass and a measured failure at CQ+1.
//! Only a verified full encode can be reused. Retry at lower CQ if its samples miss the gates.
//!
//! VR (side-by-side / top-bottom): each eye is cropped and interpolated / upscaled on its own, then
//! the eyes are stacked again, so motion search and scaling never mix the two eyes.
//!
//! Extension point (RIFE add-on, later): any renderer that writes Y4M to stdout can be a `Producer`;
//! the encode side already reads Y4M from a pipe.

use crate::i18n::{t, tf, K};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const OUT_FOLDER: &str = "AV1Vault-Express";
const OUTPUT_REVISION: i64 = 1;
const TARGET_VMAF: f64 = 93.0;
const TARGET_P5: f64 = 91.0;
const CQ_MIN: i64 = 18;
const CQ_MAX: i64 = 45;
const PRESET: &str = "p4";
const VSR_QUALITY: i64 = 2;
const SAMPLES: i64 = 3;
const SAMPLE_SECONDS: f64 = 1.0;
const CONTEXT: i64 = 4;
const TARGET_FPS: i64 = 60;
const NO_WINDOW: u32 = 0x0800_0000;
pub const VIDEO_EXT: &[&str] = &["mp4", "mkv", "mov", "avi", "wmv", "flv", "webm", "m4v", "ts", "m2ts", "mts", "mpg", "mpeg", "3gp", "vob", "ogv"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Compress, Interp, Upscale, Both }
impl Mode {
    pub fn all() -> [Mode; 4] { [Mode::Compress, Mode::Interp, Mode::Upscale, Mode::Both] }
    pub fn id(self) -> &'static str { match self { Mode::Compress => "compress", Mode::Interp => "interp", Mode::Upscale => "upscale", Mode::Both => "both" } }
    pub fn from_id(s: &str) -> Option<Mode> { Mode::all().into_iter().find(|m| m.id() == s) }
    fn interp(self) -> bool { matches!(self, Mode::Interp | Mode::Both) }
    fn upscale(self) -> bool { matches!(self, Mode::Upscale | Mode::Both) }
}

pub enum Ev { Scoring(String, Value), Log(String), Status(String, f64), Output(PathBuf) }

#[derive(Debug)]
pub enum Err { Cancelled, Msg(String) }
pub type R<T> = Result<T, Err>;
impl From<String> for Err { fn from(s: String) -> Self { Err::Msg(s) } }
impl From<&str> for Err { fn from(s: &str) -> Self { Err::Msg(s.into()) } }
impl From<std::io::Error> for Err { fn from(e: std::io::Error) -> Self { Err::Msg(e.to_string()) } }
impl std::fmt::Display for Err {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { Err::Cancelled => write!(f, "{}", t(K::Stopped)), Err::Msg(m) => write!(f, "{m}") }
    }
}

// ---------------------------------------------------------------- rationals

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Q { pub n: i64, pub d: i64 }
fn gcd(a: i64, b: i64) -> i64 { let (mut a, mut b) = (a.abs(), b.abs()); while b != 0 { let t = a % b; a = b; b = t; } a.max(1) }
impl Q {
    pub fn new(n: i64, d: i64) -> Q { let s = if d < 0 { -1 } else { 1 }; let g = gcd(n, d); Q { n: s * n / g, d: s * d / g } }
    pub fn int(n: i64) -> Q { Q { n, d: 1 } }
    pub fn parse(s: &str) -> Option<Q> {
        match s.split_once('/') {
            Some((a, b)) => { let (a, b): (i64, i64) = (a.trim().parse().ok()?, b.trim().parse().ok()?); if b == 0 { None } else { Some(Q::new(a, b)) } }
            None => { let f: f64 = s.trim().parse().ok()?; Some(Q::new((f * 1000.0).round() as i64, 1000)) }
        }
    }
    pub fn f(self) -> f64 { self.n as f64 / self.d as f64 }
    pub fn mul(self, o: Q) -> Q { Q::new(self.n * o.n, self.d * o.d) }
    pub fn div(self, o: Q) -> Q { Q::new(self.n * o.d, self.d * o.n) }
    pub fn gt(self, o: Q) -> bool { (self.n as i128) * (o.d as i128) > (o.n as i128) * (self.d as i128) }
    pub fn floor(self) -> i64 { self.n.div_euclid(self.d) }
    pub fn ceil(self) -> i64 { -((-self.n).div_euclid(self.d)) }
    pub fn s(self) -> String { format!("{}/{}", self.n, self.d) }
}

/// Never decimate; prefer an exact whole multiple of the source (30->60, 23.976->47.952, 25->50).
/// A source within 1% of the target keeps its rate; one too close for 2x (45, 50) goes to the target.
pub fn auto_rate(src: Q, target: Q) -> Q {
    if !target.mul(Q::int(99)).gt(src.mul(Q::int(100))) { return src; }
    let m = target.div(src).floor();
    if m >= 2 { src.mul(Q::int(m)) } else { target }
}

// ---------------------------------------------------------------- environment

pub struct Env { pub root: PathBuf, pub nvencc: PathBuf, pub ffmpeg: PathBuf, pub ffprobe: PathBuf, pub data: PathBuf }

impl Env {
    pub fn locate() -> Env {
        let root = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."));
        let bin = root.join("bin");
        let mut data = root.join("data");
        if std::fs::create_dir_all(&data).is_err() || std::fs::write(data.join(".write-test"), b"").is_err() {
            data = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("AV1Vault-Express");
            let _ = std::fs::create_dir_all(&data);
        }
        let _ = std::fs::remove_file(data.join(".write-test"));
        Env { nvencc: bin.join("NVEncC").join("NVEncC64.exe"), ffmpeg: bin.join("ffmpeg.exe"), ffprobe: bin.join("ffprobe.exe"), root, data }
    }
}

/// Every packaged file must match SHA256SUMS.txt; its hash identifies the runtime in reports.
pub fn verify_package(env: &Env) -> R<String> {
    static DONE: OnceLock<Result<String, String>> = OnceLock::new();
    DONE.get_or_init(|| {
        let list = env.root.join("SHA256SUMS.txt");
        let text = std::fs::read_to_string(&list).map_err(|_| tf(K::Missing, &[&"SHA256SUMS.txt"]))?;
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let (hash, name) = line.split_once(char::is_whitespace).ok_or_else(|| tf(K::Corrupt, &[&"SHA256SUMS.txt"]))?;
            let name = name.trim().trim_start_matches('*').trim_start_matches("./");
            let path = env.root.join(name.replace('/', "\\"));
            if !path.is_file() { return Err(tf(K::Missing, &[&name])); }
            if file_sha256(&path).map_err(|e| e.to_string())? != hash.to_ascii_lowercase() { return Err(tf(K::Corrupt, &[&name])); }
        }
        file_sha256(&list).map_err(|e| e.to_string())
    }).clone().map_err(Err::Msg)
}

pub fn file_sha256(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 8 << 20];
    loop { let n = f.read(&mut buf)?; if n == 0 { break; } h.update(&buf[..n]); }
    Ok(format!("{:x}", h.finalize()))
}

// ---------------------------------------------------------------- processes

/// All child processes live in one job object: cancel kills them, and they die with this program.
pub struct Ctx { pub env: Env, pub cancel: Arc<AtomicBool>, job: usize, pub emit: Box<dyn Fn(Ev) + Send + Sync> }

impl Ctx {
    pub fn new(env: Env, cancel: Arc<AtomicBool>, emit: Box<dyn Fn(Ev) + Send + Sync>) -> Ctx {
        let job = unsafe {
            let j = crate::ffi::CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut info = crate::ffi::JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.Basic.LimitFlags = 0x2000; // KILL_ON_JOB_CLOSE
            crate::ffi::SetInformationJobObject(j, 9, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32);
            j as usize
        };
        JOBS.lock().unwrap().push(job);
        Ctx { env, cancel, job, emit }
    }
    pub fn kill_all(&self) { unsafe { crate::ffi::TerminateJobObject(self.job as _, 1); } }
    fn check(&self) -> R<()> { if self.cancel.load(Ordering::Relaxed) { Err(Err::Cancelled) } else { Ok(()) } }
    fn log(&self, s: String) { (self.emit)(Ev::Log(s)) }
    fn status(&self, s: String, pct: f64) { (self.emit)(Ev::Status(s, pct)) }

    fn spawn(&self, args: &[OsString], cwd: Option<&Path>, stdin: Stdio, stdout: Stdio, stderr: Stdio) -> R<Child> {
        self.check()?;
        let mut c = Command::new(&args[0]);
        c.args(&args[1..]).stdin(stdin).stdout(stdout).stderr(stderr).creation_flags(NO_WINDOW);
        if let Some(d) = cwd { c.current_dir(d); }
        let child = c.spawn().map_err(|e| format!("{}: {e}", Path::new(&args[0]).display()))?;
        unsafe { crate::ffi::AssignProcessToJobObject(self.job as _, child.as_raw_handle() as _); }
        if self.cancel.load(Ordering::Relaxed) { self.kill_all(); return Err(Err::Cancelled); }
        Ok(child)
    }

    /// Run to completion; returns (stdout, stderr).
    fn run(&self, args: &[OsString], cwd: Option<&Path>) -> R<(String, String)> {
        let mut child = self.spawn(args, cwd, Stdio::null(), Stdio::piped(), Stdio::piped())?;
        let mut so = child.stdout.take().unwrap();
        let mut se = child.stderr.take().unwrap();
        let th = std::thread::spawn(move || { let mut v = Vec::new(); let _ = se.read_to_end(&mut v); v });
        let mut out = Vec::new();
        let _ = so.read_to_end(&mut out);
        let err = th.join().unwrap_or_default();
        let st = child.wait()?;
        self.check()?;
        let err = String::from_utf8_lossy(&err).into_owned();
        if !st.success() { return Err(Err::Msg(format!("{} ({}): {}", exe_name(&args[0]), st.code().unwrap_or(-1), tail(&err, 6)))); }
        Ok((String::from_utf8_lossy(&out).into_owned(), err))
    }
}

static JOBS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// Stop button / window close: kill every running child process now.
pub fn kill_registered() { for j in JOBS.lock().unwrap().iter() { unsafe { crate::ffi::TerminateJobObject(*j as _, 1); } } }

impl Drop for Ctx {
    fn drop(&mut self) {
        JOBS.lock().unwrap().retain(|j| *j != self.job);
        unsafe { crate::ffi::CloseHandle(self.job as _); }
    }
}

fn exe_name(p: &OsStr) -> String { Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }
fn tail(s: &str, n: usize) -> String { let v: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect(); v[v.len().saturating_sub(n)..].join(" | ") }
fn o<S: AsRef<OsStr>>(s: S) -> OsString { s.as_ref().to_os_string() }
macro_rules! args { ($($x:expr),* $(,)?) => { vec![$(o($x)),*] }; }

// ---------------------------------------------------------------- probing

fn probe(ctx: &Ctx, p: &Path) -> R<Value> {
    let (out, _) = ctx.run(&args![&ctx.env.ffprobe, "-v", "error", "-show_streams", "-show_format", "-show_chapters", "-of", "json", p], None)?;
    serde_json::from_str(&out).map_err(|e| Err::Msg(format!("ffprobe: {e}")))
}
fn packet_count(ctx: &Ctx, p: &Path) -> R<i64> {
    let (out, _) = ctx.run(&args![&ctx.env.ffprobe, "-v", "error", "-select_streams", "v:0", "-count_packets", "-show_entries",
                                 "stream=nb_read_packets", "-of", "csv=p=0", p], None)?;
    out.lines().next().and_then(|l| l.trim().parse().ok()).ok_or_else(|| Err::Msg("ffprobe: packet count".into()))
}
fn streams(meta: &Value) -> Vec<Value> { meta["streams"].as_array().cloned().unwrap_or_default() }

/// NVIDIA GPU with an AV1 encoder (RTX 40 or newer).
pub fn check_gpu(ctx: &Ctx) -> R<()> {
    let (out, err) = ctx.run(&args![&ctx.env.nvencc, "--check-features"], None).map_err(|_| Err::Msg(t(K::NoAv1).into()))?;
    if (out + &err).lines().any(|l| l.trim_start().starts_with("Codec: AV1")) { Ok(()) } else { Err(Err::Msg(t(K::NoAv1).into())) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Layout { D2, Sbs, Tb }
impl Layout { fn id(self) -> &'static str { match self { Layout::D2 => "2d", Layout::Sbs => "sbs", Layout::Tb => "tb" } } }

/// Stereo packing from metadata or a filename hint; otherwise 2D (same rules as AV1Vault-Studio).
fn detect_layout(meta: &Value, video: &Value, path: &Path) -> (Layout, &'static str) {
    let mut values = Vec::new();
    for tags in [&video["tags"], &meta["format"]["tags"]] {
        if let Some(m) = tags.as_object() {
            for (k, v) in m { if k.eq_ignore_ascii_case("stereo_mode") { values.push(v.as_str().unwrap_or("").to_lowercase().replace(' ', "_")); } }
        }
    }
    for side in video["side_data_list"].as_array().into_iter().flatten() {
        let ty: String = side["side_data_type"].as_str().unwrap_or("").to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if ty == "stereo3d" { values.push(side["type"].as_str().unwrap_or("").to_lowercase().replace(' ', "_")); }
    }
    for v in &values {
        if ["left_right", "right_left", "side_by_side", "side_by_side_(quincunx_subsampling)"].contains(&v.as_str()) { return (Layout::Sbs, "metadata"); }
        if ["top_bottom", "bottom_top", "top_and_bottom"].contains(&v.as_str()) { return (Layout::Tb, "metadata"); }
        if v == "mono" || v == "2d" { return (Layout::D2, "metadata"); }
    }
    let name = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let word = |w: &str| {
        name.match_indices(w).any(|(i, _)| {
            let before = name[..i].chars().last().map_or(true, |c| !c.is_ascii_alphabetic());
            let after = name[i + w.len()..].chars().next().map_or(true, |c| !c.is_ascii_alphabetic());
            before && after
        })
    };
    if name.contains("sbs") { return (Layout::Sbs, "filename"); }
    if word("ou") || word("tb") || word("tab") || name.contains("top_bottom") || name.contains("上下式") { return (Layout::Tb, "filename"); }
    (Layout::D2, "assumed_2d")
}

// A non-keyframe cut may start with a discarded keyframe used only to
// reconstruct visible pictures. Both NVEncC readers can skip the entire GOP.
fn has_preroll(packets: &Value) -> bool {
    packets["packets"].as_array().is_some_and(|ps| ps.iter().any(|p|
        p["flags"].as_str().is_some_and(|flags| flags.contains('D'))))
}

fn detect_preroll(ctx: &Ctx, src: &Path) -> R<bool> {
    let (out, _) = ctx.run(&args![&ctx.env.ffprobe, "-v", "error", "-select_streams", "V:0",
        "-read_intervals", "%+#16", "-show_entries", "packet=flags", "-of", "json", src], None)?;
    let packets: Value = serde_json::from_str(&out).map_err(|e| format!("ffprobe flags: {e}"))?;
    Ok(has_preroll(&packets))
}

// A stream-copy cut can include a partial reorder queue in the declared
// duration. Never add frames or relax the decoded output count.
fn plausible_span(delta: f64, b_frames: bool) -> bool {
    delta >= -1.01 && delta <= if b_frames { 2.01 } else { 1.01 }
}

// Seek inside the gap before the target. Remuxing millisecond timestamps
// into a finer MP4 time base can put frame n just before n / fps.
fn sample_seek(frame: i64, rate: Q) -> f64 {
    (frame as f64 - 0.5).max(0.0) / rate.f()
}

fn visible_count(ctx: &Ctx, src: &Path, job: &Job) -> R<i64> {
    let (out, errors) = ctx.run(&args![&ctx.env.ffprobe, "-v", "error", "-select_streams", "V:0",
        "-count_frames", "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0", src], None)?;
    let n = out.trim().parse::<i64>().unwrap_or(0);
    let duration = job.video["duration"].as_str().and_then(|x| x.parse::<f64>().ok());
    if n <= 0 || !errors.trim().is_empty() ||
        duration.is_some_and(|d| d > 0.0 && !plausible_span(d * job.rate.f() - n as f64, job.video["has_b_frames"].as_i64().unwrap_or(0) > 0)) {
        return Err(t(K::CutError).into());
    }
    Ok(n)
}

struct Job {
    preroll: bool,
    video: Value, w: i64, h: i64, rate: Q, layout: Layout, layout_basis: &'static str,
    out_w: i64, out_h: i64, eye_out: (i64, i64), upscale: bool, hdr: bool,
}

/// 2x, never above 4K (long side 3840, short side 2160); for VR the whole packed frame counts.
fn upscale_factor(w: i64, h: i64) -> f64 {
    let (long, short) = (w.max(h) as f64, w.min(h) as f64);
    2.0f64.min(3840.0 / long).min(2160.0 / short)
}
fn even(x: f64) -> i64 { ((x / 2.0).round() as i64 * 2).max(2) }

fn plan_job(ctx: &Ctx, meta: &Value, path: &Path, mode: Mode) -> R<Option<Job>> {
    let video = match streams(meta).into_iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0) {
        Some(v) => v, None => { ctx.log(t(K::NoVideoStream).into()); return Ok(None); }
    };
    let (w, h) = (video["width"].as_i64().unwrap_or(0), video["height"].as_i64().unwrap_or(0));
    let rate = Q::parse(video["r_frame_rate"].as_str().unwrap_or("0/1")).filter(|q| q.n > 0).ok_or("frame rate")?;
    let avg = Q::parse(video["avg_frame_rate"].as_str().unwrap_or("0/1")).unwrap_or(Q::int(0));
    if avg.n > 0 && (avg.f() - rate.f()).abs() > rate.f() / 1000.0 { ctx.log(t(K::Vfr).into()); return Ok(None); }
    let (mut layout, mut basis) = detect_layout(meta, &video, path);
    if (layout == Layout::Sbs && w % 4 != 0) || (layout == Layout::Tb && h % 4 != 0) { layout = Layout::D2; basis = "odd_size_as_2d"; }
    let hdr = matches!(video["color_transfer"].as_str(), Some("smpte2084" | "arib-std-b67"));
    let factor = if mode.upscale() { upscale_factor(w, h) } else { 1.0 };
    let upscale = factor > 1.01;
    if mode.upscale() && !upscale { ctx.log(t(K::Already4k).into()); }
    let (eye_w, eye_h) = match layout { Layout::Sbs => (w / 2, h), Layout::Tb => (w, h / 2), Layout::D2 => (w, h) };
    let eye_out = if upscale { (even(eye_w as f64 * factor), even(eye_h as f64 * factor)) } else { (eye_w, eye_h) };
    let (out_w, out_h) = match layout { Layout::Sbs => (eye_out.0 * 2, eye_out.1), Layout::Tb => (eye_out.0, eye_out.1 * 2), Layout::D2 => eye_out };
    Ok(Some(Job { preroll: false, video, w, h, rate, layout, layout_basis: basis, out_w, out_h, eye_out, upscale, hdr }))
}

struct Tl { rate: Q, mult: Q, interp: bool, expected: Option<i64>, ideal: i64 }

fn timeline(ctx: Option<&Ctx>, job: &Job, mode: Mode, count: i64) -> Tl {
    let mut rate = job.rate;
    if mode.interp() {
        let target = auto_rate(job.rate, Q::int(TARGET_FPS));
        if target.gt(job.rate) {
            if job.hdr { if let Some(c) = ctx { c.log(t(K::Hdr).into()); } } else { rate = target; }
        } else if let Some(c) = ctx { c.log(t(K::Already60).into()); }
    }
    let mult = rate.div(job.rate);
    let interp = rate != job.rate;
    // NVIDIA FRUC never extrapolates past the last source frame: an exact 2x yields 2n-1 frames.
    let expected = if !interp { Some(count) } else if mult == Q::int(2) { Some(2 * count - 1) } else { None };
    Tl { rate, mult, interp, expected, ideal: Q::int(count).mul(mult).ceil() }
}

// ---------------------------------------------------------------- NVEncC passes

fn vpp(job: &Job, tl: &Tl, dims: (i64, i64)) -> Vec<OsString> {
    let mut a = Vec::new();
    if job.upscale { a.extend(args!["--vpp-resize", format!("algo=ngx-vsr,vsr-quality={VSR_QUALITY}"), "--output-res", format!("{}x{}", dims.0, dims.1)]); }
    if tl.interp { a.extend(args!["--vpp-fruc", if tl.mult == Q::int(2) { "double".to_string() } else { format!("fps={}/{}", tl.rate.n, tl.rate.d) }]); }
    a
}

const COLOR_OK: &[&str] = &["bt709", "smpte170m", "bt470bg", "smpte240m", "bt2020nc", "bt2020c", "fcc", "bt470m", "smpte2084",
    "arib-std-b67", "linear", "smpte428", "bt2020-10", "bt2020-12", "bt2020", "iec61966-2-1"];

/// avsw/avhw read the source tags ("auto"); a Y4M pipe carries none, so pass the source's own.
fn color_args(video: Option<&Value>) -> Vec<OsString> {
    let Some(v) = video else { return args!["--colormatrix", "auto", "--colorprim", "auto", "--transfer", "auto", "--colorrange", "auto"] };
    let mut a = Vec::new();
    for (flag, key) in [("--colormatrix", "color_space"), ("--colorprim", "color_primaries"), ("--transfer", "color_transfer")] {
        if let Some(x) = v[key].as_str().filter(|x| COLOR_OK.contains(x)) { a.extend(args![flag, x]); }
    }
    match v["color_range"].as_str() { Some("tv") => a.extend(args!["--colorrange", "limited"]), Some("pc") => a.extend(args!["--colorrange", "full"]), _ => {} }
    a
}

fn encode_tail(q: i64, out: &Path, depth: i64) -> Vec<OsString> {
    // NVEncC's VBR defaults to an 8 Mbps ceiling, which caps 4K quality whatever the CQ; lift it.
    // Measured: 800000 makes NVENC ignore the CQ on some small sizes (540p: same file at CQ 30/45/63);
    // 400000 keeps the CQ working from 240p to 4K with the same sizes as before.
    args!["-c", "av1", "--preset", PRESET, "--output-depth", depth.to_string(), "--vbr", "0", "--vbr-quality", q.to_string(), "--max-bitrate", "400000", "-o", out]
}
fn reference_tail(out: &Path, depth: i64) -> Vec<OsString> {
    // The reference must use the encode's output depth: NVEncC's processing differs between them.
    args!["-c", "hevc", "--lossless", "--output-depth", depth.to_string(), "-o", out]
}

/// Read NVEncC's stderr; report "N frames: X fps" progress; keep the last lines for errors.
fn pump(stderr: impl Read, progress: &mut dyn FnMut(i64, f64)) -> Vec<String> {
    let mut r = BufReader::new(stderr);
    let mut keep: Vec<String> = Vec::new();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        // NVEncC ends progress lines with \r; split on both.
        let mut byte = [0u8; 1];
        loop {
            match r.read(&mut byte) { Ok(1) => { if byte[0] == b'\r' || byte[0] == b'\n' { break; } buf.push(byte[0]); } _ => { if buf.is_empty() { return keep; } break; } }
        }
        let line = String::from_utf8_lossy(&buf).into_owned();
        if line.trim().is_empty() { continue; }
        if let Some(i) = line.find(" frames: ") {
            let n = line[..i].rsplit(|c: char| !c.is_ascii_digit()).next().and_then(|x| x.parse().ok());
            let fps = line[i + 9..].split_whitespace().next().and_then(|x| x.parse().ok());
            if let (Some(n), Some(f)) = (n, fps) { progress(n, f); continue; }
        }
        keep.push(line);
        if keep.len() > 40 { keep.remove(0); }
    }
}

// The input pipe carries only decoded pictures. Never pass hidden preroll
// packets to NVEncC, and do not materialize an entire lossless movie on disk.
struct InputPipe(Child);
impl InputPipe {
    fn finish(&mut self, ctx: &Ctx) -> R<()> {
        let status = self.0.wait()?;
        ctx.check()?;
        if !status.success() { return Err(t(K::CutError).into()); }
        Ok(())
    }
}
impl Drop for InputPipe {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn source_input(ctx: &Ctx, job: &Job, src: &Path, dec: &str, pipes: &mut Vec<InputPipe>) -> R<(Vec<OsString>, Stdio)> {
    let mut a = args![&ctx.env.nvencc, "--log-level", "info"];
    if dec != "--y4m" {
        a.extend(args![dec, "-i", src]);
        return Ok((a, Stdio::null()));
    }
    let pix = match job.video["pix_fmt"].as_str() {
        Some("yuv420p10le") => "yuv420p10le",
        Some("yuv420p" | "yuvj420p") => "yuv420p",
        _ => return Err(t(K::CutError).into()),
    };
    let cmd = args![&ctx.env.ffmpeg, "-hide_banner", "-nostdin", "-v", "error", "-xerror",
        "-noautorotate", "-i", src, "-map", "0:V:0", "-an", "-sn", "-dn",
        "-fps_mode", "passthrough", "-pix_fmt", pix, "-strict", "-1",
        "-f", "yuv4mpegpipe", "pipe:1"];
    let mut decoder = InputPipe(ctx.spawn(&cmd, None, Stdio::null(), Stdio::piped(), Stdio::null())?);
    let stdin = Stdio::from(decoder.0.stdout.take().unwrap());
    pipes.push(decoder);
    a.extend(args![dec, "-i", "-"]);
    Ok((a, stdin))
}

/// One full pass of the processing chain over `src` into `tail` (encode or lossless reference).
fn process(ctx: &Ctx, job: &Job, tl: &Tl, src: &Path, tail_args: &[OsString], hw_decode: bool, progress: &mut dyn FnMut(i64, f64)) -> R<()> {
    let decoders: &[&str] = if hw_decode && job.preroll { &["--y4m"] } else if hw_decode { &["--avhw", "--avsw"] } else { &["--avsw"] };
    let depth = if tl.interp { 8 } else { 10 };
    for (i, dec) in decoders.iter().enumerate() {
        let last = i + 1 == decoders.len();
        let r = if job.layout == Layout::D2 { pass_2d(ctx, job, tl, src, dec, tail_args, progress) } else { pass_eyes(ctx, job, tl, src, dec, depth, tail_args, progress) };
        match r { Err(Err::Msg(m)) if !last => { let _ = m; continue; } other => return other }
    }
    Ok(())
}

fn pass_2d(ctx: &Ctx, job: &Job, tl: &Tl, src: &Path, dec: &str, tail_args: &[OsString], progress: &mut dyn FnMut(i64, f64)) -> R<()> {
    let mut pipes = Vec::new();
    let (mut a, stdin) = source_input(ctx, job, src, dec, &mut pipes)?;
    a.extend(vpp(job, tl, (job.out_w, job.out_h)));
    a.extend(color_args((dec == "--y4m").then_some(&job.video)));
    a.extend_from_slice(tail_args);
    let mut child = ctx.spawn(&a, None, stdin, Stdio::null(), Stdio::piped())?;
    let log = pump(child.stderr.take().unwrap(), progress);
    let st = child.wait()?;
    ctx.check()?;
    for pipe in &mut pipes { pipe.finish(ctx)?; }
    if !st.success() { return Err(Err::Msg(format!("NVEncC: {}", log[log.len().saturating_sub(6)..].join(" | ")))); }
    Ok(())
}

struct Y4m { w: usize, h: usize, bps: usize, header: String }
fn y4m_header(r: &mut impl BufRead) -> R<Y4m> {
    let mut line = String::new();
    r.read_line(&mut line)?;
    if !line.starts_with("YUV4MPEG2") { return Err("Y4M header".into()); }
    let mut y = Y4m { w: 0, h: 0, bps: 1, header: line.trim_end().to_string() };
    for tok in line.split_whitespace() {
        if let Some(v) = tok.strip_prefix('W') { y.w = v.parse().unwrap_or(0); }
        if let Some(v) = tok.strip_prefix('H') { y.h = v.parse().unwrap_or(0); }
        if let Some(v) = tok.strip_prefix('C') { if !v.starts_with("420") { return Err(format!("Y4M colorspace {v}").into()); } if v.contains("p1") { y.bps = 2; } }
    }
    Ok(y)
}
/// false at end of stream.
fn y4m_frame(r: &mut impl BufRead, buf: &mut [u8]) -> R<bool> {
    let mut line = Vec::new();
    if r.read_until(b'\n', &mut line)? == 0 { return Ok(false); }
    if !line.starts_with(b"FRAME") { return Err("Y4M frame".into()); }
    r.read_exact(buf)?;
    Ok(true)
}

/// VR: each eye cropped and processed by its own NVEncC (Y4M on stdout), stacked here, encoded by a third.
#[allow(clippy::too_many_arguments)]
fn pass_eyes(ctx: &Ctx, job: &Job, tl: &Tl, src: &Path, dec: &str, depth: i64, tail_args: &[OsString], progress: &mut dyn FnMut(i64, f64)) -> R<()> {
    let (w, h) = (job.w, job.h);
    let crops = match job.layout { Layout::Sbs => [format!("0,0,{},0", w / 2), format!("{},0,0,0", w / 2)], _ => [format!("0,0,0,{}", h / 2), format!("0,{},0,0", h / 2)] };
    let mut eyes = Vec::new();
    let tails: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut pipes = Vec::new();
    for crop in &crops {
        let (mut a, stdin) = source_input(ctx, job, src, dec, &mut pipes)?;
        a.extend(args!["--crop", crop]);
        a.extend(vpp(job, tl, job.eye_out));
        a.extend(args!["-c", "raw", "--output-depth", depth.to_string(), "-o", "-"]);
        let mut c = ctx.spawn(&a, None, stdin, Stdio::piped(), Stdio::piped())?;
        let se = c.stderr.take().unwrap();
        let tails2 = tails.clone();
        std::thread::spawn(move || { let mut s = String::new(); let _ = BufReader::new(se).read_to_string(&mut s); tails2.lock().unwrap().push(tail(&s, 3)); });
        eyes.push(c);
    }
    let mut enc_args = args![&ctx.env.nvencc, "--log-level", "info", "--y4m", "-i", "-"];
    enc_args.extend(color_args(Some(&job.video)));
    enc_args.extend_from_slice(tail_args);
    let mut enc = ctx.spawn(&enc_args, None, Stdio::piped(), Stdio::null(), Stdio::piped())?;
    let stdin = enc.stdin.take().unwrap();
    let a_out = eyes[0].stdout.take().unwrap();
    let b_out = eyes[1].stdout.take().unwrap();
    let sbs = job.layout == Layout::Sbs;
    let stacker = std::thread::spawn(move || -> R<i64> {
        let (mut a, mut b) = (BufReader::with_capacity(1 << 22, a_out), BufReader::with_capacity(1 << 22, b_out));
        let mut w_out = BufWriter::with_capacity(1 << 22, stdin);
        let (ha, hb) = (y4m_header(&mut a)?, y4m_header(&mut b)?);
        if (ha.w, ha.h, ha.bps) != (hb.w, hb.h, hb.bps) { return Err("eye size mismatch".into()); }
        let (ew, eh, bps) = (ha.w, ha.h, ha.bps);
        let (ow, oh) = if sbs { (ew * 2, eh) } else { (ew, eh * 2) };
        let header: Vec<String> = ha.header.split_whitespace().map(|tok| {
            if tok.starts_with('W') { format!("W{ow}") } else if tok.starts_with('H') { format!("H{oh}") } else { tok.to_string() }
        }).collect();
        writeln!(w_out, "{}", header.join(" "))?;
        let planes = [(ew, eh), (ew / 2, eh / 2), (ew / 2, eh / 2)];
        let size: usize = planes.iter().map(|(pw, ph)| pw * ph * bps).sum();
        let (mut fa, mut fb, mut out) = (vec![0u8; size], vec![0u8; size], vec![0u8; size * 2]);
        let mut frames = 0i64;
        loop {
            let (ga, gb) = (y4m_frame(&mut a, &mut fa)?, y4m_frame(&mut b, &mut fb)?);
            if !ga && !gb { break; }
            if ga != gb { return Err("eye frame count mismatch".into()); }
            let (mut off_in, mut off_out) = (0usize, 0usize);
            for (pw, ph) in planes {
                let row = pw * bps;
                if sbs {
                    for y in 0..ph {
                        out[off_out + y * 2 * row..off_out + y * 2 * row + row].copy_from_slice(&fa[off_in + y * row..off_in + (y + 1) * row]);
                        out[off_out + y * 2 * row + row..off_out + (y + 1) * 2 * row].copy_from_slice(&fb[off_in + y * row..off_in + (y + 1) * row]);
                    }
                } else {
                    out[off_out..off_out + row * ph].copy_from_slice(&fa[off_in..off_in + row * ph]);
                    out[off_out + row * ph..off_out + 2 * row * ph].copy_from_slice(&fb[off_in..off_in + row * ph]);
                }
                off_in += row * ph;
                off_out += 2 * row * ph;
            }
            w_out.write_all(b"FRAME\n")?;
            w_out.write_all(&out)?;
            frames += 1;
        }
        w_out.flush()?;
        Ok(frames)
    });
    let log = pump(enc.stderr.take().unwrap(), progress);
    let stacked = stacker.join().map_err(|_| Err::Msg("stacker panicked".into()))?;
    let st_enc = enc.wait()?;
    let eye_ok = eyes.iter_mut().all(|c| c.wait().map(|s| s.success()).unwrap_or(false));
    ctx.check()?;
    for pipe in &mut pipes { pipe.finish(ctx)?; }
    if !eye_ok { return Err(Err::Msg(format!("NVEncC (eye): {}", tails.lock().unwrap().join(" | ")))); }
    stacked?;
    if !st_enc.success() { return Err(Err::Msg(format!("NVEncC: {}", log[log.len().saturating_sub(6)..].join(" | ")))); }
    Ok(())
}

// ---------------------------------------------------------------- quality

struct Samples { starts: Vec<i64>, seg: i64, seg_out: i64, skip: i64, scored: i64 }

/// Segment = CONTEXT frames of temporal context + the scored span. Starts and lengths are multiples
/// of the rate multiplier's denominator, so every segment starts on an exact output frame both in
/// the concatenated sample clip and in the full film.
fn sample_plan(count: i64, mult: Q, src_rate: Q) -> R<Samples> {
    let step = mult.d;
    let mut seg = CONTEXT + 8.max((SAMPLE_SECONDS * src_rate.f()).round() as i64);
    seg += (-seg).rem_euclid(step);
    if seg >= count { let s = count - count % step; seg = if s > 0 { s } else { count }; }
    let usable = count - seg;
    let mut starts: Vec<i64> = Vec::new();
    for i in 0..SAMPLES {
        let mut s = if usable > 0 { usable * (i + 1) / (SAMPLES + 1) } else { 0 };
        s -= s % step;
        if starts.last().map_or(true, |&l| s > l) { starts.push(s); }
    }
    let seg_out = Q::int(seg).mul(mult).floor();
    let skip = Q::int(CONTEXT).mul(mult).ceil();
    // Drop the frames that interpolate across the join to the next segment (and FRUC's missing last).
    let scored = seg_out - skip - mult.ceil();
    if scored < 4 { return Err(Err::Msg(t(K::TooShort).into())); }
    Ok(Samples { starts, seg, seg_out, skip, scored })
}

fn ranges_expr(r: &[(i64, i64)]) -> String { r.iter().map(|(a, b)| format!("between(n,{a},{})", b - 1)).collect::<Vec<_>>().join("+") }

/// select emits each frame once even if it matches multiple spans. Short films
/// can have overlapping ranges, so concatenate independent trims in sample order.
fn final_pick(ranges: &[(i64, i64)], download: &str) -> String {
    if !ranges.windows(2).any(|r| r[0].1 > r[1].0) {
        return format!("select='{}',setpts=N/(25*TB){download}", ranges_expr(ranges));
    }
    let n = ranges.len();
    let mut graph = format!("split={n}");
    for i in 0..n { graph.push_str(&format!("[r{i}]")); }
    for (i, (a, b)) in ranges.iter().enumerate() {
        graph.push_str(&format!(";[r{i}]trim=start_frame={a}:end_frame={b}{download},setpts=PTS-STARTPTS[s{i}]"));
    }
    graph.push(';');
    for i in 0..n { graph.push_str(&format!("[s{i}]")); }
    format!("{graph}concat=n={n}:v=1:a=0,setpts=N/(25*TB)")
}

/// Per-frame VMAF on the selected output frames; ranges are [first, end) frame indices.
#[path="vmaf_stream.rs"]
mod vmaf_stream;

fn cpu_vmaf(ctx: &Ctx, folder: &Path, test: &Path, refp: &Path, tr: Option<&[(i64, i64)]>, rr: &[(i64, i64)], model: &str, count: i64) -> R<HashMap<i64, f64>> {
    let log = format!("vmaf-{}.json", rand_hex());
    let side = |i: usize, r: Option<&[(i64, i64)]>| {
        let pick = r.map(|r| format!("select='{}',", ranges_expr(r))).unwrap_or_default();
        format!("[{i}:v]{pick}setpts=N/(25*TB),format=yuv420p10le")
    };
    let graph = format!("{}[a];{}[b];[a][b]libvmaf=model=version={model}:n_threads=8:n_subsample=1:log_fmt=json:log_path={log}", side(0, tr), side(1, Some(rr)));
    let path = vmaf_stream::Temp(folder.join(&log));
    let a = args![&ctx.env.ffmpeg, "-hide_banner", "-nostdin", "-v", "error", "-i", test, "-i", refp, "-lavfi", &graph, "-f", "null", "-"];
    ctx.run(&a, Some(folder))?;
    vmaf_stream::parse(&path.0, count)
}

#[derive(Clone)]
struct Stat { mean: f64, p5: f64, min: f64, frames: usize }
fn stats(v: &[f64]) -> Stat {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((s.len() as f64 * 0.05).ceil() as usize).max(1) - 1;
    Stat { mean: v.iter().sum::<f64>() / v.len() as f64, p5: s[i], min: s[0], frames: v.len() }
}
fn per_segment(scores: &HashMap<i64, f64>, scored: i64, n: usize) -> R<Vec<Stat>> {
    let mut out = Vec::new();
    let mut total = 0;
    for i in 0..n as i64 {
        let v: Vec<f64> = scores.iter().filter(|(k, _)| i * scored <= **k && **k < (i + 1) * scored).map(|(_, v)| *v).collect();
        if v.is_empty() { return Err("sample spans not aligned".into()); }
        total += v.len();
        out.push(stats(&v));
    }
    if total != scores.len() { return Err("VMAF frame count does not match the sample spans".into()); }
    Ok(out)
}
fn passes(s: &[Stat]) -> bool { s.iter().all(|c| c.mean >= TARGET_VMAF && c.p5 >= TARGET_P5) }
fn stat_json(s: &Stat) -> Value { json!({"mean": s.mean, "p5": s.p5, "min": s.min, "frames": s.frames}) }

/// Largest CQ in [lo, hi] whose sample spans all pass, always bracketed by measurements: the chosen
/// CQ measured passing and CQ+1 measured failing (or CQ = hi). `hint` only decides where to start.
pub fn find_cq(trial: &mut dyn FnMut(i64) -> R<bool>, lo: i64, hi: i64, hint: Option<i64>) -> R<(Option<i64>, String)> {
    let mut res: HashMap<i64, bool> = HashMap::new();
    let mut test = |q: i64, res: &mut HashMap<i64, bool>| -> R<bool> {
        if let Some(&v) = res.get(&q) { return Ok(v); }
        let v = trial(q)?;
        res.insert(q, v);
        Ok(v)
    };
    let mut budget = 10usize;
    let (mut pass, mut fail) = (lo - 1, hi + 1);
    let mut method = "full".to_string();
    if let Some(h) = hint.filter(|h| (lo..=hi).contains(h)) {
        method = "warm_start".into();
        let mut step = 1;
        if test(h, &mut res)? {
            pass = h;
            while pass < hi && res.len() < budget {
                let q = hi.min(pass + step);
                if test(q, &mut res)? { pass = q; step *= 2; } else { fail = q; break; }
            }
        } else {
            fail = h;
            while fail > lo && res.len() < budget {
                let q = lo.max(fail - step);
                if test(q, &mut res)? { pass = q; break; }
                fail = q;
                step *= 2;
            }
        }
    }
    for round in 0..2 {
        while fail - pass > 1 && res.len() < budget {
            let mid = (pass + fail).div_euclid(2);
            if test(mid, &mut res)? { pass = mid; } else { fail = mid; }
        }
        if fail - pass <= 1 { break; }
        if round == 0 { method += "+full_fallback"; budget = res.len() + 8; }
    }
    if pass < lo { return Ok((None, method)); }
    if !(pass == hi || res.get(&(pass + 1)) == Some(&false)) { return Err("CQ search could not bracket the answer".into()); }
    Ok((Some(pass), method))
}

fn hints_path(ctx: &Ctx) -> PathBuf { ctx.env.data.join("cq-hints.json") }
fn load_hint(ctx: &Ctx, key: &str) -> Option<i64> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(hints_path(ctx)).ok()?).ok()?;
    v[key].as_i64()
}
fn save_hint(ctx: &Ctx, key: &str, q: i64) {
    let mut v: Value = std::fs::read_to_string(hints_path(ctx)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    v[key] = json!(q);
    let _ = write_atomic(&hints_path(ctx), serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
}

fn write_atomic(p: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = p.with_extension(format!("tmp-{}", rand_hex()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, p)
}
fn rand_hex() -> String {
    let mut h = Sha256::new();
    h.update(format!("{:?}{}{:?}", SystemTime::now(), std::process::id(), std::thread::current().id()));
    format!("{:x}", h.finalize())[..10].to_string()
}
fn mtime_ns(m: &std::fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0) }
pub fn human(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 { format!("{:.2} GB", b / 1e9) } else { format!("{:.1} MB", b / 1e6) }
}

// ---------------------------------------------------------------- one film

const MAX_RETRIES: usize = 2;

fn retry_cq(q: i64, retries: usize, passed: bool) -> Option<i64> {
    if passed || q <= CQ_MIN || retries >= MAX_RETRIES { None } else { Some(q - 1) }
}

/// What an earlier report for these exact settings lets this run do with the film.
#[derive(Debug, PartialEq)]
enum Prior { Verified, BelowTarget, Redo }

fn prior_outcome(report: &Value, effective: &Value) -> Prior {
    if report["effective"] != *effective { return Prior::Redo; }
    if report["status"] == "completed" && report["quality_audit"]["final_samples_pass"] == true { return Prior::Verified; }
    // Same version and settings: retrying again would repeat the same encodes, so keep the last result.
    // v1.0.0 never wrote "quality_failed"; its below-target results are redone.
    if report["status"] == "quality_failed" && report["version"] == env!("CARGO_PKG_VERSION")
        && report["quality_audit"]["sample_seek"] == "midpoint"
        && report["quality_audit"]["final_samples_pass"] == false {
        return Prior::BelowTarget;
    }
    Prior::Redo
}

fn report_id(effective: &Value) -> String {
    format!("{:x}", Sha256::digest(effective.to_string()))[..16].to_string()
}

// v1.0.0 included the UI executable in the manifest hash. Reconstruct that exact
// manifest only for a verified package with the same remaining files.
fn legacy_runtime(manifest: &str) -> Option<String> {
    const OLD: &str = "ee77a30aea7f6738cb029d118a8ff63807e7cfe287e1e7ea5bdd6f595d694f5c";
    let mut old = String::new();
    for line in manifest.lines() {
        if line.ends_with(" *AV1Vault-Express.exe") {
            old.push_str("26c587d629d0e13c4c7e665316ef61473d5327b124f8cfd9405e2e09241becb6 *AV1Vault-Express.exe");
        } else {
            old.push_str(line);
        }
        old.push('\n');
    }
    (format!("{:x}", Sha256::digest(old)) == OLD).then(|| OLD.to_owned())
}

pub enum Outcome { Done, Skipped, BelowTarget, Failed }

pub fn convert(ctx: &Ctx, source: &Path, mode: Mode, runtime_hash: &str) -> Outcome {
    match convert_inner(ctx, source, mode, runtime_hash) {
        Ok(o) => o,
        Err(Err::Cancelled) => Outcome::Failed,
        Err(Err::Msg(m)) => { ctx.log(tf(K::Failed, &[&source.file_name().unwrap_or_default().to_string_lossy(), &m])); Outcome::Failed }
    }
}

fn convert_inner(ctx: &Ctx, source: &Path, mode: Mode, runtime_hash: &str) -> R<Outcome> {
    let started = Instant::now();
    let source = std::fs::canonicalize(source)?;
    let src_meta = std::fs::metadata(&source)?;
    let stem = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let out_dir = source.parent().ok_or("no parent folder")?.join(OUT_FOLDER);
    let report_dir = out_dir.join(".reports");
    std::fs::create_dir_all(&report_dir)?;

    let meta = probe(ctx, &source)?;
    let Some(mut job) = plan_job(ctx, &meta, &source, mode)? else { return Ok(Outcome::Skipped) };
    job.preroll = detect_preroll(ctx, &source)?;
    let tl0 = timeline(None, &job, mode, 1);
    let depth = if tl0.interp { 8 } else { 10 }; // FRUC works in 8-bit; 10-bit output makes near-duplicate frames
    let model = if job.out_h > 1440 { "vmaf_4k_v0.6.1" } else { "vmaf_v0.6.1neg" };

    // Skip on what the output depends on (not on the mode button): source, runtime, size, rate, engine.
    let mut effective = json!({
        "source": source.to_string_lossy(), "source_size": src_meta.len(), "source_mtime_ns": mtime_ns(&src_meta),
        "runtime": runtime_hash, "output_revision": OUTPUT_REVISION, "out": [job.out_w, job.out_h],
        "upscaler": if job.upscale { json!(format!("RTX VSR Q{VSR_QUALITY}")) } else { Value::Null },
        "rate": tl0.rate.s(), "interpolation": if tl0.interp { json!("fruc") } else { Value::Null }, "layout": job.layout.id(),
        "search_subsample": 1, "gates": [TARGET_VMAF, TARGET_P5], "cq_range": [CQ_MIN, CQ_MAX], "preset": PRESET, "samples": [SAMPLES, SAMPLE_SECONDS],
    });
    if job.preroll { effective["source_decode"] = json!("ffmpeg_visible_y4m_v1"); }
    let report_for = |e: &Value| report_dir.join(format!("{stem}.{}.json", report_id(e)));
    let report_path = report_for(&effective);
    let mut expected = effective.clone();
    let mut prior = report_path.clone();
    // A current failed report takes precedence over any legacy success.
    if !prior.exists() {
        if let Some(old) = std::fs::read_to_string(ctx.env.root.join("SHA256SUMS.txt")).ok()
            .and_then(|text| legacy_runtime(&text)) {
            expected["runtime"] = json!(old);
            prior = report_for(&expected);
        }
    }
    if let Ok(prev) = std::fs::read_to_string(prior) {
        if let Ok(p) = serde_json::from_str::<Value>(&prev) {
            let out = PathBuf::from(p["output"].as_str().unwrap_or(""));
            let prior = prior_outcome(&p, &expected);
            if prior != Prior::Redo {
                if let Ok(m) = std::fs::metadata(&out) {
                    if m.is_file() && json!(m.len()) == p["output_bytes"] && json!(mtime_ns(&m)) == p["output_mtime_ns"] {
                        let name = out.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        if prior == Prior::BelowTarget {
                            ctx.log(tf(K::SkippedBelow, &[&name, &p["encoder"]["cq"]]));
                            return Ok(Outcome::BelowTarget);
                        }
                        ctx.log(tf(K::Skipped, &[&name]));
                        return Ok(Outcome::Skipped);
                    }
                }
            }
        }
    }

    let count = if job.preroll {
        ctx.log(t(K::CutDecode).into());
        visible_count(ctx, &source, &job)?
    } else { packet_count(ctx, &source)? };
    let tl = timeline(Some(ctx), &job, mode, count);
    if job.layout != Layout::D2 {
        ctx.log(tf(K::Vr, &[&if job.layout == Layout::Sbs { t(K::Eyes).to_string() } else { "Top-Bottom".into() }, &job.layout_basis]));
    }
    ctx.log(tf(K::Plan, &[&job.w, &job.h, &format!("{:.3}", job.rate.f()).trim_end_matches('0').trim_end_matches('.'),
                          &job.out_w, &job.out_h, &format!("{:.3}", tl.rate.f()).trim_end_matches('0').trim_end_matches('.')]));

    let work = out_dir.join(format!(".work-{}", rand_hex()));
    std::fs::create_dir_all(&work)?;
    let result = run_film(ctx, &source, &meta, &job, &tl, count, depth, model, &work, &out_dir, &stem, &effective, &report_path, started, &src_meta);
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[allow(clippy::too_many_arguments)]
fn run_film(ctx: &Ctx, source: &Path, meta: &Value, job: &Job, tl: &Tl, count: i64, depth: i64, model: &str, work: &Path, out_dir: &Path,
            stem: &str, effective: &Value, report_path: &Path, started: Instant, src_meta: &std::fs::Metadata) -> R<Outcome> {
    let mut times = serde_json::Map::new();
    let sp = sample_plan(count, tl.mult, job.rate)?;
    let n = sp.starts.len();
    let clip_ranges: Vec<(i64, i64)> = (0..n as i64).map(|i| (i * sp.seg_out + sp.skip, i * sp.seg_out + sp.skip + sp.scored)).collect();
    let film_ranges: Vec<(i64, i64)> = sp.starts.iter().map(|&s| { let a = Q::int(s).mul(tl.mult).floor() + sp.skip; (a, a + sp.scored) }).collect();

    // 1. One lossless clip of every sample segment, and its lossless processed reference.
    let t0 = Instant::now();
    ctx.status(t(K::Prepare).into(), 2.0);
    let (clip, refp) = (work.join("samples.mkv"), work.join("reference.mkv"));
    let mut a = args![&ctx.env.ffmpeg, "-hide_banner", "-nostdin", "-v", "error"];
    let mut chain = Vec::new();
    for (i, s) in sp.starts.iter().enumerate() {
        a.extend(args!["-ss", format!("{:.6}", sample_seek(*s, job.rate)), "-i", source]);
        chain.push(format!("[{i}:v:0]trim=end_frame={},setpts=PTS-STARTPTS[v{i}]", sp.seg));
    }
    let graph = format!("{};{}concat=n={n}:v=1:a=0,setpts=N*{}/{}/TB[v]", chain.join(";"), (0..n).map(|i| format!("[v{i}]")).collect::<String>(), job.rate.d, job.rate.n);
    a.extend(args!["-filter_complex", graph, "-map", "[v]", "-an", "-sn", "-dn", "-c:v", "ffv1", "-level", "3", "-slices", "16", "-threads", "4", "-fps_mode", "passthrough", &clip]);
    ctx.run(&a, None)?;
    let clip_frames = packet_count(ctx, &clip)?;
    if clip_frames != n as i64 * sp.seg { return Err(format!("sample clip has {clip_frames} frames, expected {}", n as i64 * sp.seg).into()); }
    process(ctx, job, tl, &clip, &reference_tail(&refp, depth), false, &mut |_, _| {})?;
    times.insert("sample_prepare".into(), json!(t0.elapsed().as_secs_f64()));

    // 2. Score every frame within each sample span, in search and final verification.
    let mut scoring = vmaf_stream::Session::new(ctx);
    let t0 = Instant::now();
    let key = format!("{}x{}|{}|{}|{}|{}|{}|{}|{}", job.out_w, job.out_h, if tl.interp { "fruc" } else { "none" }, if job.upscale { VSR_QUALITY } else { 0 },
                      depth, model, TARGET_VMAF, TARGET_P5, PRESET);
    let key = format!("{key}|subsample=1");
    let hint = load_hint(ctx, &key);
    let mut trials: Vec<Value> = Vec::new();
    let mut trial = |q: i64| -> R<bool> {
        let hint_txt = hint.map(|h| tf(K::Start, &[&h])).unwrap_or_default();
        ctx.status(tf(K::TryCq, &[&q, &(trials.len() + 1), &hint_txt]), (8 + 3 * trials.len() as i64).min(24) as f64);
        let test = work.join(format!("trial-q{q}.mkv"));
        process(ctx, job, tl, &clip, &encode_tail(q, &test, depth), false, &mut |_, _| {})?;
        let segs = scoring.score(ctx, work, &test, &refp, &clip_ranges, model, (job.out_w, job.out_h), false)?;
        let size = std::fs::metadata(&test).map(|m| m.len()).unwrap_or(0);
        let _ = std::fs::remove_file(&test);
        let ok = passes(&segs);
        trials.push(json!({"cq": q, "passes": ok, "sample_bytes": size, "clips": segs.iter().map(stat_json).collect::<Vec<_>>(), "subsample": 1}));
        Ok(ok)
    };
    let (best, method) = find_cq(&mut trial, CQ_MIN, CQ_MAX, hint)?;
    // Guard: a higher CQ must give a smaller file. Equal sizes mean the encoder ignored the CQ.
    let mut sizes: Vec<(i64, u64)> = trials.iter().map(|t| (t["cq"].as_i64().unwrap_or(0), t["sample_bytes"].as_u64().unwrap_or(0))).collect();
    sizes.sort();
    if sizes.windows(2).any(|w| w[1].1 >= w[0].1) { return Err("the encoder did not respond to CQ (file size did not drop as CQ rose)".into()); }
    let (q, note) = match best {
        Some(b) => (b, "largest CQ whose sample spans all pass"),
        None => { ctx.log(t(K::LowQuality).into()); (CQ_MIN, "even the lowest CQ missed the gates") }
    };
    times.insert("quality_search".into(), json!(t0.elapsed().as_secs_f64()));

    let selected = q;
    let mut q = selected;
    let mut attempts = Vec::new();
    let mut totals = [0.0; 3];
    let (partial, base, ext, packets, decoded, decode_path, sync, sha, clips, mean, scored_frames, final_ok) = loop {
        ctx.check()?;
        let retry = attempts.len();
        let prefix = if retry == 0 { String::new() } else {
            let message = tf(K::Retry, &[&retry, &MAX_RETRIES]);
            ctx.log(format!("{message} · CQ {q}"));
            format!("{message} · ")
        };
        // Re-estimate the remaining work only when an additional pass becomes necessary.
        let status = |message: String, pct: f64| {
            let pct = 25.0 + (75.0 * retry as f64 + pct - 25.0) / (retry + 1) as f64;
            ctx.status(format!("{prefix}{message}"), pct);
        };
        status(tf(K::Gpu, &[&0, &tl.expected.unwrap_or(tl.ideal), &"0.0", &q]), 25.0);
        // 3. Full pass.
        let t0 = Instant::now();
        let video = work.join("video.mkv");
        let total = tl.expected.unwrap_or(tl.ideal);
        process(ctx, job, tl, source, &encode_tail(q, &video, depth), true, &mut |f, fps| {
            status(tf(K::Gpu, &[&f, &total, &format!("{fps:.1}"), &q]), 25.0 + 60.0 * (f as f64 / total.max(1) as f64).min(1.0));
        })?;
        let encode_s = t0.elapsed().as_secs_f64();

        // 4. Mux: copy every audio / subtitle / chapter stream and container metadata from the source.
        let t0 = Instant::now();
        status(t(K::Mux).into(), 86.0);
        let mut tags = vec![if job.upscale { format!("{}p", job.out_h) } else { "Original".into() },
                            format!("{}fps", format!("{:.3}", tl.rate.f()).trim_end_matches('0').trim_end_matches('.'))];
        if tl.interp { tags.push("FRUC".into()); }
        if job.upscale { tags.push(format!("VSRq{VSR_QUALITY}")); }
        let has_subs = streams(meta).iter().any(|s| s["codec_type"] == "subtitle");
        let base = format!("{stem}.{}.AV1", tags.join("."));
        let exts: &[&str] = if has_subs { &["mkv"] } else { &["mp4", "mkv"] };
        let mut chosen = None;
        for (i, ext) in exts.iter().enumerate() {
            let partial = work.join(format!("mux.{ext}.partial"));
            let mut a = args![&ctx.env.ffmpeg, "-hide_banner", "-nostdin", "-v", "error", "-y", "-i", &video, "-i", source,
                              "-map", "0:v:0", "-map", "1:a?", "-map", "1:s?", "-map_chapters", "1", "-map_metadata", "1", "-c", "copy"];
            if *ext == "mp4" { a.extend(args!["-movflags", "+faststart"]); }
            a.extend(args!["-f", if *ext == "mp4" { "mp4" } else { "matroska" }, &partial]);
            match ctx.run(&a, None) {
                Ok(_) => { chosen = Some((partial, *ext)); break; }
                Err(Err::Msg(m)) if i + 1 < exts.len() => { let _ = std::fs::remove_file(&partial); let _ = m; }
                Err(e) => { let _ = std::fs::remove_file(&partial); return Err(e); }
            }
        }
        let (partial, ext) = chosen.ok_or("mux")?;
        let mux_s = t0.elapsed().as_secs_f64();

        // 5. Verification: full GPU decode + frame count, streams, size/codec, length, sampled VMAF, SHA-256.
        let t0 = Instant::now();
        status(t(K::Verify).into(), 88.0);
        // Return all verification errors through one path so even an early probe,
        // decode or scoring error preserves the rejected file. Never preserve on cancel.
        let picked = work.join("final-samples.mkv");
        let mut verify = || -> R<_> {
            let out_meta = probe(ctx, &partial)?;
            let packets = packet_count(ctx, &partial)?;
            let down = format!(",hwdownload,format={}", if depth == 8 { "nv12" } else { "p010le" });
            let mut decoded = None;
            let mut decode_path = "cuda";
            for (hw, pick) in [(true, final_pick(&film_ranges, &down)), (false, final_pick(&film_ranges, ""))] {
                let mut a = args![&ctx.env.ffmpeg, "-hide_banner", "-nostdin", "-v", "error", "-stats"];
                if hw { a.extend(args!["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"]); }
                a.extend(args!["-i", &partial, "-filter_complex", format!("[0:v:0]split=2[x][y];[y]{pick}[s]"), "-map", "[x]", "-f", "null", "-",
                               "-map", "[s]", "-c:v", "ffv1", "-level", "3", "-slices", "16", "-threads", "4", "-fps_mode", "passthrough", "-y", &picked]);
                match ctx.run(&a, None) {
                    Ok((_, err)) => { decoded = err.rsplit("frame=").next().and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse::<i64>().ok()); break; }
                    Err(Err::Msg(m)) if hw => { decode_path = "cpu"; let _ = m; }
                    Err(e) => return Err(e),
                }
            }
            let mut problems: Vec<String> = Vec::new();
            if decoded != Some(packets) { problems.push(format!("decoded {decoded:?} frames, packets {packets}")); }
            match tl.expected {
                Some(e) if packets != e => problems.push(format!("frames {packets}, expected {e}")),
                None if !(tl.ideal - tl.mult.ceil() <= packets && packets <= tl.ideal) => problems.push(format!("frames {packets}, expected {}–{}", tl.ideal - tl.mult.ceil(), tl.ideal)),
                _ => {}
            }
            let av = |m: &Value| streams(m).into_iter().filter(|s| s["codec_type"] == "audio" || s["codec_type"] == "subtitle").map(|s| s["codec_name"].clone()).collect::<Vec<_>>();
            if av(meta) != av(&out_meta) { problems.push("audio/subtitle streams differ from the source".into()); }
            let ov = streams(&out_meta).into_iter().find(|s| s["codec_type"] == "video").unwrap_or_default();
            if (ov["width"].as_i64(), ov["height"].as_i64()) != (Some(job.out_w), Some(job.out_h)) || ov["codec_name"] != "av1" { problems.push("output size or codec does not match".into()); }
            let v_dur = packets as f64 / tl.rate.f();
            let src_dur = count as f64 / job.rate.f();
            if (v_dur - src_dur).abs() > 2.0 / tl.rate.f() + 1e-6 { problems.push(format!("video length {v_dur:.3}s vs source {src_dur:.3}s")); }
            let mut sync = Vec::new();
            for s in streams(&out_meta).iter().filter(|s| s["codec_type"] == "audio") {
                let d = s["duration"].as_str().or(out_meta["format"]["duration"].as_str()).and_then(|x| x.parse::<f64>().ok());
                if let Some(d) = d { sync.push(json!({"stream": s["index"], "audio_seconds": d, "video_seconds": v_dur, "difference": d - v_dur})); }
            }
            if packet_count(ctx, &picked)? != n as i64 * sp.scored { problems.push("sampled frame count of the output does not match".into()); }
            if !problems.is_empty() { return Err(problems.join("; ").into()); }
            let finals = scoring.score(ctx, work, &picked, &refp, &clip_ranges, model, (job.out_w, job.out_h), true)?;
            if finals.len() != n || finals.iter().any(|c| c.frames != sp.scored as usize) {
                return Err("incomplete final VMAF coverage".into());
            }
            Ok((packets, decoded, decode_path, sync, finals))
        };
        let (packets, decoded, decode_path, sync, finals) = match verify() {
            Ok(v) => v,
            Err(Err::Cancelled) => return Err(Err::Cancelled),
            Err(Err::Msg(reason)) => {
                ctx.check()?;
                let mut kept = out_dir.join(format!("{base}.{ext}.partial"));
                let mut k = 2;
                while kept.exists() { kept = out_dir.join(format!("{base} ({k}).{ext}.partial")); k += 1; }
                return Err(match std::fs::rename(&partial, &kept) {
                    Ok(()) => format!("verification failed (kept {}): {reason}", kept.display()),
                    Err(e) => format!("verification failed: {reason}. Could not keep {}: {e}", kept.display()),
                }.into());
            }
        };
        let final_ok = passes(&finals);
        let scored_frames: usize = finals.iter().map(|c| c.frames).sum();
        let mean = finals.iter().map(|c| c.mean * c.frames as f64).sum::<f64>() / scored_frames.max(1) as f64;
        ctx.check()?;
        let sha = file_sha256(&partial)?;
        let verify_s = t0.elapsed().as_secs_f64();
        ctx.check()?;
        let clips = finals.iter().zip(&film_ranges).map(|(c, r)| {
            let mut v = stat_json(c);
            v["output_frames"] = json!([r.0, r.1]);
            v
        }).collect::<Vec<_>>();
        totals[0] += encode_s;
        totals[1] += mux_s;
        totals[2] += verify_s;
        attempts.push(json!({
            "cq": q, "reason": if retry == 0 { "search" } else { "previous_samples_below_target" },
            "clips": clips, "mean": mean, "passed": final_ok,
            "seconds": {"encode": encode_s, "mux": mux_s, "verify": verify_s, "total": encode_s + mux_s + verify_s}
        }));
        if let Some(next) = retry_cq(q, retry, final_ok) {
            // Only disposable intermediates in this job's private directory.
            for path in [&video, &picked, &partial] { std::fs::remove_file(path)?; }
            q = next;
            continue;
        }
        break (partial, base, ext, packets, decoded, decode_path, sync, sha, clips, mean, scored_frames, final_ok);
    };
    for (name, seconds) in ["encode", "mux", "verify"].into_iter().zip(totals) {
        times.insert(name.into(), json!(seconds));
    }

    // Publish: never overwrite anything, never the source.
    let mut fin = out_dir.join(format!("{base}.{ext}"));
    let mut k = 2;
    while fin.exists() || fin == source { fin = out_dir.join(format!("{base} ({k}).{ext}")); k += 1; }
    ctx.check()?;
    std::fs::rename(&partial, &fin)?;
    let fm = std::fs::metadata(&fin)?;
    let total_s = started.elapsed().as_secs_f64();
    let report = json!({
        "status": if final_ok { "completed" } else { "quality_failed" }, "tool": "AV1Vault-Express", "version": env!("CARGO_PKG_VERSION"), "effective": effective,
        "output": fin.to_string_lossy(), "source": source.to_string_lossy(), "output_bytes": fm.len(), "output_mtime_ns": mtime_ns(&fm),
        "output_sha256": sha, "source_bytes": src_meta.len(), "layout": job.layout.id(), "layout_basis": job.layout_basis,
        "source_frames": count, "source_rate": job.rate.s(), "output_frames": packets, "output_rate": tl.rate.s(),
        "resolution": {"source": [job.w, job.h], "output": [job.out_w, job.out_h], "upscaler": effective["upscaler"]},
        "interpolation": {"engine": if tl.interp { "fruc" } else { "none" }, "per_eye": job.layout != Layout::D2, "expected_frames": tl.expected, "ideal_frames": tl.ideal},
        "encoder": {"codec": "av1_nvenc", "preset": PRESET, "cq": q, "cq_selection": if selected != q { "lowered after final sample check" } else { note }, "bit_depth": depth,
                    "cq_search": {"subsample": 1, "scoring": "every_frame", "selected_cq": selected, "method": method, "start": hint, "trials": trials.len()}},
        "quality_audit": {"sample_seek": "midpoint", "status": "sampled", "model": model, "gates": {"mean": TARGET_VMAF, "p5": TARGET_P5}, "search_trials": trials, "vmaf_calls": scoring.calls,
                          "attempts": attempts, "final_output_clips": clips,
                          "final_samples_pass": final_ok, "scored_frames": scored_frames, "total_frames": packets,
                          "coverage": scored_frames as f64 / packets as f64, "mean": mean,
                          "scope": "sampled spans only; not a per-frame audit"},
        "verification": {"decoded_frames": decoded, "decode_path": decode_path, "packets": packets, "av_sync": sync, "sha256": sha},
        "seconds": {"total": total_s, "detail": times},
    });
    write_atomic(report_path, serde_json::to_string_pretty(&report).unwrap_or_default().as_bytes())?;
    if !crate::archive_inbox::send("report", &report) {
        ctx.log("AV1Vault archive inbox unavailable. Original report retained.".into());
    }
    if fm.len() > src_meta.len() {
        ctx.log(tf(K::Larger, &[&human(src_meta.len()), &human(fm.len())]));
    }
    if !final_ok {
        let message = tf(K::BelowTarget, &[&fin.file_name().unwrap_or_default().to_string_lossy(), &q]);
        ctx.status(message.clone(), 100.0);
        ctx.log(message);
        (ctx.emit)(Ev::Output(out_dir.to_path_buf()));
        return Ok(Outcome::BelowTarget);
    }
    save_hint(ctx, &key, q);
    ctx.log(tf(K::Done, &[&fin.file_name().unwrap_or_default().to_string_lossy(), &q, &format!("{mean:.2}"), &format!("{total_s:.0}"),
                          &human(src_meta.len()), &human(fm.len())]));
    (ctx.emit)(Ev::Output(out_dir.to_path_buf()));
    Ok(Outcome::Done)
}

// ---------------------------------------------------------------- batch

/// Expand dropped files and folders into video files (recursively), skipping our own output folders.
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(p: &Path, out: &mut Vec<PathBuf>) {
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == OUT_FOLDER) { return; }
            let mut entries: Vec<PathBuf> = std::fs::read_dir(p).map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
            entries.sort();
            for e in entries { walk(&e, out); }
        } else if p.extension().is_some_and(|e| VIDEO_EXT.contains(&e.to_string_lossy().to_lowercase().as_str()))
            && !p.components().any(|c| c.as_os_str() == OUT_FOLDER) {
            out.push(p.to_path_buf());
        }
    }
    let mut out = Vec::new();
    for p in paths { walk(p, &mut out); }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_samples_keep_overlapping_frames() {
        let p = sample_plan(60, Q::int(1), Q::int(30)).unwrap();
        let spans: Vec<_> = p.starts.iter().map(|s| (s + p.skip, s + p.skip + p.scored)).collect();
        assert_eq!(spans, [(10, 39), (17, 46), (23, 52)]);
        let graph = final_pick(&spans, ",hwdownload,format=p010le");
        assert_eq!(graph.matches("hwdownload").count(), 3);
        assert!(graph.contains("concat=n=3"));
        assert!(final_pick(&[(1, 5), (5, 9)], "").starts_with("select="));
    }

    #[test]
    fn retry_floor_and_limit() {
        assert_eq!(retry_cq(CQ_MIN, 0, false), None);
        assert_eq!(retry_cq(CQ_MIN + 1, 0, false), Some(CQ_MIN));
        assert_eq!(retry_cq(36, 0, true), None);
        assert_eq!(retry_cq(36, 0, false), Some(35));
        assert_eq!(retry_cq(35, 1, false), Some(34));
        assert_eq!(retry_cq(34, 2, false), None);
        assert_eq!(retry_cq(35, 1, true), None);
    }

    #[test]
    fn skip_requires_verified_samples() {
        let settings = json!({"rate": "60"});
        let mut report = json!({"version":"1.0.0", "status":"completed", "effective":settings, "quality_audit":{}});
        assert_eq!(prior_outcome(&report, &settings), Prior::Redo);
        report["quality_audit"]["final_samples_pass"] = json!(false);
        assert_eq!(prior_outcome(&report, &settings), Prior::Redo);
        report["quality_audit"]["final_samples_pass"] = json!(true);
        assert_eq!(prior_outcome(&report, &settings), Prior::Verified);
        assert_eq!(prior_outcome(&report, &json!({"rate":"30"})), Prior::Redo);
        assert!(legacy_runtime("changed *bin/ffmpeg.exe").is_none());
    }

    #[test]
    fn below_target_needs_explicit_failed_audit() {
        let settings = json!({"rate":"60"});
        let mut r = json!({"status":"quality_failed", "version":env!("CARGO_PKG_VERSION"), "effective":settings});
        assert_eq!(prior_outcome(&r, &settings), Prior::Redo);
        for value in [json!(null), json!("false"), json!(true)] {
            r["quality_audit"] = json!({"final_samples_pass":value});
            assert_eq!(prior_outcome(&r, &settings), Prior::Redo);
        }
    }

    #[test]
    fn below_target_skipped_only_for_same_version_and_settings() {
        let settings = json!({"rate": "60"});
        let mut report = json!({"version": env!("CARGO_PKG_VERSION"), "status": "quality_failed", "effective": settings,
                                "quality_audit": {"final_samples_pass": false}});
        assert_eq!(prior_outcome(&report, &settings), Prior::Redo);
        report["quality_audit"]["sample_seek"] = json!("midpoint");
        assert_eq!(prior_outcome(&report, &settings), Prior::BelowTarget);
        assert_eq!(prior_outcome(&report, &json!({"rate": "30"})), Prior::Redo);
        report["version"] = json!("1.0.0");
        assert_eq!(prior_outcome(&report, &settings), Prior::Redo);
        report["version"] = json!(env!("CARGO_PKG_VERSION"));
        report["status"] = json!("failed");
        assert_eq!(prior_outcome(&report, &settings), Prior::Redo);
    }

    use super::*;
    #[test]
    fn sample_timing_and_b_tail() {
        assert_eq!(sample_seek(0, Q::int(30)), 0.0);
        let s = sample_seek(151, Q::int(30));
        assert!(s > 5.0 && s < 5.033);
        assert!(plausible_span(2.0, true));
        assert!(!plausible_span(2.0, false));
        assert!(!plausible_span(-2.0, true));
        assert!(!plausible_span(3.0, true));
    }

    #[test]
    fn cut_preroll_flags() {
        assert!(has_preroll(&json!({"packets":[{"flags":"KD_"},{"flags":"___"}]})));
        assert!(has_preroll(&json!({"packets":[{"flags":"K__"},{"flags":"_D_"}]})));
        assert!(!has_preroll(&json!({"packets":[{"flags":"K__"},{"flags":"___"}]})));
        assert!(!has_preroll(&json!({})));
    }

    #[test]
    fn cq_search_exhaustive() {
        for answer in CQ_MIN - 1..=CQ_MAX {
            for hint in [None, Some(CQ_MIN), Some(CQ_MAX), Some(31), Some(36), Some(answer), Some(answer + 1), Some(answer - 1), Some(99)] {
                let mut calls = Vec::new();
                let mut tr = |q: i64| -> R<bool> { calls.push(q); Ok(q <= answer) };
                let (got, _) = find_cq(&mut tr, CQ_MIN, CQ_MAX, hint).unwrap();
                let expect = if answer >= CQ_MIN { Some(answer) } else { None };
                assert_eq!(got, expect, "answer {answer} hint {hint:?} calls {calls:?}");
                if let Some(g) = got { assert!(calls.contains(&g)); if g < CQ_MAX { assert!(calls.contains(&(g + 1))); } } else { assert!(calls.contains(&CQ_MIN)); }
            }
        }
        let mut calls = 0;
        let mut tr = |q: i64| -> R<bool> { calls += 1; Ok(q <= 36) };
        assert_eq!(find_cq(&mut tr, CQ_MIN, CQ_MAX, Some(36)).unwrap().0, Some(36));
        assert_eq!(calls, 2);
    }
    #[test]
    fn rates() {
        let r = |a, b| auto_rate(Q::new(a, b), Q::int(60));
        assert_eq!(r(30, 1), Q::int(60));
        assert_eq!(r(30000, 1001), Q::new(60000, 1001));
        assert_eq!(r(24000, 1001), Q::new(48000, 1001));
        assert_eq!(r(25, 1), Q::int(50));
        assert_eq!(r(45, 1), Q::int(60));
        assert_eq!(r(301, 10), Q::int(60));
        assert_eq!(r(60000, 1001), Q::new(60000, 1001));
        assert_eq!(r(120, 1), Q::int(120));
    }
    #[test]
    fn upscale_rule() {
        assert_eq!(upscale_factor(1920, 1080), 2.0);
        assert_eq!(upscale_factor(960, 540), 2.0);
        assert_eq!(upscale_factor(3840, 2160), 1.0);
        assert!((upscale_factor(2560, 1440) - 1.5).abs() < 1e-9);
        assert!((upscale_factor(2880, 1440) - 3840.0 / 2880.0).abs() < 1e-9);
        assert_eq!(upscale_factor(1080, 1920), 2.0);
    }
}
