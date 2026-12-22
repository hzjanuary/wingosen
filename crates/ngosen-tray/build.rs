include!("../../tools/build/versioninfo.rs");

fn main() {
    versioninfo("Ngó Sen", false);
    icon();
}

/// The program's icon, which Task Manager and the startup apps list show.
fn icon() {
    println!("cargo:rerun-if-changed=../../settings/ngosen.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap();
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let (rc, obj) = (format!("{out}/icon.rc"), format!("{out}/icon.o"));
    std::fs::write(&rc, format!("1 ICON \"{here}/../../settings/ngosen.ico\"\n")).unwrap();
    // The tray program is built for 64-bit Windows only (tools/build/build.sh).
    let windres = "x86_64-w64-mingw32-windres";
    // A type check elsewhere (no llvm-mingw) goes on without it, as versioninfo() does.
    let required = std::env::var("WINGOSEN_VERSIONINFO").as_deref() == Ok("required");
    if !required && std::process::Command::new(windres).arg("--version").output().is_err() {
        println!("cargo:warning=no icon: {windres} not found");
        return;
    }
    let done =
        std::process::Command::new(windres).args(["-i", &rc, "-o", &obj]).status().expect("windres from llvm-mingw");
    assert!(done.success(), "windres failed on {rc}");
    println!("cargo:rustc-link-arg-bins={obj}");
}
