//! Offline test double only. No media libraries or GPU calls.
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::windows::io::FromRawHandle,
    path::Path,
};
fn main() {
    let argv: Vec<_> = std::env::args().collect();
    let has = |k: &str| argv.iter().any(|x| x == k);
    let arg = |k: &str| argv[argv.iter().position(|x| x == k).unwrap() + 1].as_str();
    let scores = r#"{"frames":[{"frameNum":0,"metrics":{"vmaf":96}},{"frameNum":1,"metrics":{"vmaf":95}},{"frameNum":2,"metrics":{"vmaf":97}},{"frameNum":3,"metrics":{"vmaf":98}}]}"#;
    if has("-lavfi") {
        assert!(!has("-hwaccel"));
        let g = arg("-lavfi");
        assert!(g.contains("n_subsample=1:"));
        fs::write(g.split("log_path=").last().unwrap(), scores).unwrap();
    } else if has("-vf") {
        let reference = arg("-i") == "ref";
        if reference || has("-hwaccel") {
            assert!(arg("-vf").contains("between(n,1,2)+between(n,5,6)"));
        } else {
            assert!(!arg("-vf").contains("select"));
        }
        std::io::stdout()
            .write_all(&vec![if reference { 17 } else { 33 }; 100000])
            .unwrap();
    } else {
        assert_eq!(arg("--subsample"), "1");
        assert_eq!(arg("-w"), "1920");
        for (k, byte) in [("-r", 17u8), ("-d", 33)] {
            let h = arg(k)
                .strip_prefix("pipehandle:")
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let mut v = Vec::new();
            unsafe { File::from_raw_handle(h as _) }
                .read_to_end(&mut v)
                .unwrap();
            assert!(v.len() == 100000 && v.iter().all(|&x| x == byte));
        }
        if Path::new("oom").exists() {
            std::process::exit(5);
        }
        if Path::new("native").exists() {
            eprintln!("using CPU");
        }
        fs::write(
            arg("-o"),
            if Path::new("bad").exists() {
                "{}"
            } else {
                scores
            },
        )
        .unwrap();
    }
}
