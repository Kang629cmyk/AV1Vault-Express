//! Per-film scoring session. All executable files are optional and pinned at build time.
use super::*;
use std::os::windows::io::RawHandle;
use std::time::Duration;

const MARGIN: f64 = 0.005;
const PINS: &str = include_str!("vmaf-stream.json");

fn runtime_issues(root: &Path) -> Value {
    let pins: std::collections::BTreeMap<String, String> =
        serde_json::from_str(PINS).expect("embedded hashes");
    let mut issues = std::collections::BTreeMap::<&str, Vec<String>>::new();
    for (name, sha) in pins {
        let kind = match file_sha256(&root.join(&name)) {
            Ok(hash) if hash == sha => continue,
            Ok(_) => "corrupt",
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
            Err(_) => "unreadable",
        };
        issues.entry(kind).or_default().push(name);
    }
    json!(issues)
}
fn diagnostic(err: &[u8]) -> Option<&'static str> {
    let msg = String::from_utf8_lossy(err).to_ascii_lowercase();
    if [
        "cuda_error_out_of_memory",
        "cuda out of memory",
        "cudaerrormemoryallocation",
    ]
    .iter()
    .any(|s| msg.contains(s))
    {
        Some("oom")
    } else if [
        "cuda_error_insufficient_driver",
        "cuda_error_system_driver_mismatch",
        "cuda_error_no_binary_for_gpu",
        "cuda_error_unsupported_ptx_version",
        "cuda driver version is insufficient",
        "cuda_error_no_device",
    ]
    .iter()
    .any(|s| msg.contains(s))
    {
        Some("driver")
    } else if msg.contains("using cpu") {
        Some("native_cpu")
    } else {
        None
    }
}

pub(super) fn parse(log: &Path, count: i64) -> R<HashMap<i64, f64>> {
    let data: Value = serde_json::from_slice(&std::fs::read(log)?).map_err(|_| "invalid_json")?;
    let rows = data["frames"].as_array().ok_or("missing_frames")?;
    if rows.len() as i64 != count {
        return Err("incomplete_frames".into());
    }
    rows.iter()
        .enumerate()
        .map(|(idx, row)| {
            if row["frameNum"].as_i64() != Some(idx as i64) {
                return Err("frame_order".into());
            }
            let score = row["metrics"]["vmaf"]
                .as_f64()
                .filter(|v| v.is_finite())
                .ok_or("invalid_score")?;
            Ok((idx as i64, score))
        })
        .collect()
}

pub(super) struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Process {
    fn wait(&mut self, ctx: &Ctx, until: Instant, fail: &'static str) -> R<()> {
        loop {
            ctx.check()?;
            if let Some(status) = self.0.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(fail.into())
                };
            }
            if Instant::now() >= until {
                return Err("timeout".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn SetHandleInformation(handle: RawHandle, mask: u32, flags: u32) -> i32;
}

// Only mark the two read ends inheritable for the duration of the scorer spawn.
// Drop parent copies before waiting, including on spawn errors.
fn launch(
    ctx: &Ctx,
    root: &Path,
    a: &mut Process,
    b: &mut Process,
    tail: Vec<OsString>,
    err: Stdio,
) -> R<Process> {
    let reader = |p: &mut Process| p.0.stdout.take().ok_or(Err::Msg("no_pipe".into()));
    let left = reader(a)?;
    let right = reader(b)?;
    let mut cmd = args![root.join("vmaf.exe")];
    for (flag, pipe) in [("-r", &left), ("-d", &right)] {
        let h = pipe.as_raw_handle();
        if unsafe { SetHandleInformation(h, 1, 1) } == 0 {
            return Err("pipe_inherit".into());
        }
        cmd.extend(args![flag, format!("pipehandle:{}", h as usize)]);
    }
    cmd.extend(tail);
    ctx.spawn(&cmd, Some(root), Stdio::null(), Stdio::null(), err)
        .map(Process)
}

pub(super) struct Session {
    root: PathBuf,
    disabled: Option<String>,
    files: Value,
    pub calls: Vec<Value>,
}
impl Session {
    pub fn new(ctx: &Ctx) -> Self {
        let root = ctx.env.root.join("bin/vmaf-stream");
        let files = runtime_issues(&root);
        let disabled =
            if std::env::var("AV1VAULT_VMAF").is_ok_and(|s| s.eq_ignore_ascii_case("cpu")) {
                Some("cpu_requested".into())
            } else if files != json!({}) {
                Some("runtime_files".into())
            } else {
                None
            };
        Self {
            root,
            disabled,
            files,
            calls: vec![],
        }
    }

    fn decide(
        &mut self,
        gpu: R<Vec<Stat>>,
        cpu: impl FnOnce() -> R<Vec<Stat>>,
        stage: &str,
        start: Instant,
    ) -> R<Vec<Stat>> {
        let (stats, reason) = match gpu {
            Err(Err::Cancelled) => return Err(Err::Cancelled),
            Err(Err::Msg(msg)) => {
                let reason = self
                    .disabled
                    .get_or_insert_with(|| match msg.as_str() {
                        "oom" | "driver" | "cuda_process" | "decoder" | "timeout"
                        | "invalid_json" | "incomplete_frames" | "invalid_score"
                        | "frame_order" | "missing_frames" | "native_cpu" | "pipe_inherit" => {
                            msg.clone()
                        }
                        _ => "stream_error".to_string(),
                    })
                    .clone();
                (cpu()?, Some(reason))
            }
            Ok(v)
                if v.iter().any(|s| {
                    (s.mean - TARGET_VMAF).abs() <= MARGIN + 1e-10
                        || (s.p5 - TARGET_P5).abs() <= MARGIN + 1e-10
                }) =>
            {
                (cpu()?, Some("near_threshold".to_string()))
            }
            Ok(v) => (v, None),
        };
        self.calls.push(
            json!({"stage":stage,"backend":if reason.is_some(){"cpu"}else{"cuda_stream"},
            "reason":reason,"files":self.files,"subsample":1,"seconds":start.elapsed().as_secs_f64()}),
        );
        Ok(stats)
    }

    pub fn score(
        &mut self,
        ctx: &Ctx,
        folder: &Path,
        test: &Path,
        reference: &Path,
        ranges: &[(i64, i64)],
        model: &str,
        size: (i64, i64),
        final_check: bool,
    ) -> R<Vec<Stat>> {
        ctx.check()?;
        let start = Instant::now();
        let scored = ranges[0].1 - ranges[0].0;
        let n = ranges.len();
        let count = scored * n as i64;
        let tr = if final_check { None } else { Some(ranges) };
        let gpu = (|| {
            if self.disabled.is_some() {
                return Err("disabled".into());
            }
            (ctx.emit)(Ev::Scoring(String::new(), Value::Null));
            let decode = |path: &Path, rs: Option<&[(i64, i64)]>| -> R<Process> {
                let pick = rs
                    .map(|r| format!("select='{}',", ranges_expr(r)))
                    .unwrap_or_default();
                let vf = format!("{pick}setpts=N/(25*TB),format=yuv420p10le");
                let mut cmd = args![&ctx.env.ffmpeg, "-hide_banner", "-nostdin", "-v", "error"];
                if !final_check {
                    cmd.extend(args!["-hwaccel", "cuda"]);
                }
                cmd.extend(args![
                    "-i",
                    path,
                    "-map",
                    "0:v:0",
                    "-vf",
                    vf,
                    "-fps_mode",
                    "passthrough",
                    "-f",
                    "rawvideo",
                    "pipe:1"
                ]);
                ctx.spawn(&cmd, None, Stdio::null(), Stdio::piped(), Stdio::null())
                    .map(Process)
            };
            let log = Temp(folder.join(format!("gpu-{}.json", rand_hex())));
            let err = Temp(log.0.with_extension("stderr"));
            let mut a = decode(reference, Some(ranges))?;
            let mut b = decode(test, tr)?;
            let tail = args![
                "-w",
                size.0.to_string(),
                "-h",
                size.1.to_string(),
                "-p",
                "420",
                "-b",
                "10",
                "-m",
                format!("path={model}.json"),
                "--subsample",
                "1",
                "--json",
                "-o",
                &log.0
            ];
            let mut scorer = launch(
                ctx,
                &self.root,
                &mut a,
                &mut b,
                tail,
                std::fs::File::create(&err.0)?.into(),
            )?;
            let until = start + Duration::from_secs((count as u64 * 2).max(120));
            let result = scorer.wait(ctx, until, "cuda_process");
            if matches!(result, Err(Err::Cancelled)) {
                return result.map(|_| Vec::new());
            }
            if let Some(reason) = diagnostic(&std::fs::read(&err.0)?) {
                return Err(reason.into());
            }
            result?;
            let end = Instant::now() + Duration::from_secs(5);
            a.wait(ctx, end, "decoder")?;
            b.wait(ctx, end, "decoder")?;
            per_segment(&parse(&log.0, count)?, scored, n)
        })();
        ctx.check()?;
        let reason = match &gpu {
            Err(Err::Msg(m)) => self.disabled.clone().unwrap_or_else(|| m.clone()),
            _ => "near_threshold".to_string(),
        };
        let files = self.files.clone();
        self.decide(
            gpu,
            || {
                ctx.check()?;
                (ctx.emit)(Ev::Scoring(reason, files));
                per_segment(
                    &cpu_vmaf(ctx, folder, test, reference, tr, ranges, model, count)?,
                    scored,
                    n,
                )
            },
            if final_check { "final" } else { "search" },
            start,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn explicit_cuda_errors_only() {
        assert_eq!(diagnostic(b"CUDA_ERROR_OUT_OF_MEMORY"), Some("oom"));
        assert_eq!(diagnostic(b"CUDA_ERROR_NO_BINARY_FOR_GPU"), Some("driver"));
        assert_eq!(diagnostic(b"using CPU"), Some("native_cpu"));
        assert_eq!(diagnostic(b"unclassified failure"), None);
    }
    fn session(root: PathBuf) -> Session {
        Session {
            root,
            disabled: None,
            files: json!({}),
            calls: vec![],
        }
    }
    #[test]
    fn guards_both_gates_without_latching() {
        let mut s = session(PathBuf::new());
        for (mean, p5) in [(92.995, 92.), (93.005, 92.), (95., 90.995), (95., 91.005)] {
            let v = Stat {
                mean,
                p5,
                min: 90.,
                frames: 4,
            };
            let r = s
                .decide(
                    Ok(vec![v]),
                    || Ok(vec![stats(&[97.])]),
                    "search",
                    Instant::now(),
                )
                .unwrap();
            assert_eq!(r[0].mean, 97.);
            assert!(s.disabled.is_none());
            assert_eq!(s.calls.last().unwrap()["reason"], "near_threshold");
        }
    }
    #[test]
    fn cancellation_never_restarts_scoring() {
        let mut s = session(PathBuf::new());
        assert!(matches!(
            s.decide(Err(Err::Cancelled), || panic!(), "final", Instant::now()),
            Err(Err::Cancelled)
        ));
    }
    #[test]
    fn failure_of_both_backends_is_an_error() {
        let mut s = session(PathBuf::new());
        assert!(s
            .decide(
                Err("timeout".into()),
                || Err("cpu failure".into()),
                "search",
                Instant::now()
            )
            .is_err());
        assert!(s.calls.is_empty());
    }
    #[test]
    fn incomplete_duplicate_and_invalid_logs_fail() {
        let log = Temp(std::env::temp_dir().join(format!("mock-{}.json", rand_hex())));
        for raw in [
            "{}",
            r#"{"frames":[{"frameNum":0,"metrics":{"vmaf":99}}]}"#,
            r#"{"frames":[{"frameNum":0,"metrics":{"vmaf":99}},{"frameNum":0,"metrics":{"vmaf":99}}]}"#,
            r#"{"frames":[{"frameNum":0,"metrics":{"vmaf":99}},{"frameNum":1,"metrics":{"vmaf":null}}]}"#,
        ] {
            fs::write(&log.0, raw).unwrap();
            assert!(parse(&log.0, 2).is_err());
        }
    }
    #[test]
    fn windows_stream_and_cpu_fallback() {
        let root = std::env::temp_dir().join(format!("express-test-{}", rand_hex()));
        fs::create_dir(&root).unwrap();
        let exe = root.join("vmaf.exe");
        assert!(Command::new("rustc")
            .args(["--edition=2021", "tools/mock_vmaf.rs", "-o"])
            .arg(&exe)
            .status()
            .unwrap()
            .success());
        let env = Env {
            ffmpeg: exe,
            ffprobe: PathBuf::new(),
            nvencc: PathBuf::new(),
            data: root.clone(),
            root: root.clone(),
        };
        let ctx = Ctx::new(env, Arc::new(AtomicBool::new(false)), Box::new(|_| {}));
        assert_eq!(
            runtime_issues(&root)["missing"].as_array().unwrap().len(),
            6
        );
        assert_eq!(runtime_issues(&root)["corrupt"], json!(["vmaf.exe"]));
        let run = |s: &mut Session, final_check| {
            s.score(
                &ctx,
                &root,
                Path::new("dist"),
                Path::new("ref"),
                &[(1, 3), (5, 7)],
                "vmaf_v0.6.1neg",
                (1920, 1080),
                final_check,
            )
            .unwrap()
        };
        let mut s = session(root.clone());
        for f in [false, true] {
            assert_eq!(run(&mut s, f).len(), 2);
            assert_eq!(
                s.calls.last().unwrap()["backend"],
                "cuda_stream",
                "{:?}",
                s.calls
            );
        }
        for (flag, reason) in [
            ("oom", "cuda_process"),
            ("native", "native_cpu"),
            ("bad", "missing_frames"),
        ] {
            let mut s = session(root.clone());
            fs::write(root.join(flag), "").unwrap();
            assert_eq!(run(&mut s, false).len(), 2);
            fs::remove_file(root.join(flag)).unwrap();
            assert_eq!(s.calls[0]["reason"], reason);
            run(&mut s, true);
            assert_eq!(s.calls[1]["backend"], "cpu");
        }
        drop(ctx);
        assert!(fs::read_dir(&root).unwrap().all(|p| !matches!(
            p.unwrap().path().extension().and_then(|e| e.to_str()),
            Some("json" | "stderr")
        )));
        fs::remove_dir_all(root).unwrap();
    }
}
