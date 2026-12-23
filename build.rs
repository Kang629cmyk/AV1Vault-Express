fn main() {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let m = dir.join("app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", m.display());
    println!("cargo:rerun-if-changed=app.manifest");

    // Icon and version block (File Properties > Details), compiled with the Windows SDK rc.exe that
    // build.cmd puts on PATH through vcvars64. The .res is handed straight to the linker.
    let brand = dir.join("assets").join("brand");
    for f in ["express.rc", "moon-jade.ico"] {
        println!("cargo:rerun-if-changed={}", brand.join(f).display());
    }
    let ver = |k: &str| std::env::var(k).unwrap();
    let (major, minor, patch) = (ver("CARGO_PKG_VERSION_MAJOR"), ver("CARGO_PKG_VERSION_MINOR"), ver("CARGO_PKG_VERSION_PATCH"));
    let full = ver("CARGO_PKG_VERSION");
    let res = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("express.res");
    let status = std::process::Command::new("rc.exe")
        .current_dir(&brand)
        .args(["/nologo", &format!("/dEXPRESS_VER_MAJOR={major}"), &format!("/dEXPRESS_VER_MINOR={minor}"),
               &format!("/dEXPRESS_VER_PATCH={patch}"), &format!("/dEXPRESS_VER_STR=\"{full}\"")])
        .arg("/fo").arg(&res).arg("express.rc")
        .status()
        .expect("rc.exe not found: build with build.cmd (Visual Studio C++ Build Tools and Windows SDK)");
    assert!(status.success(), "rc.exe failed on assets/brand/express.rc");
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
