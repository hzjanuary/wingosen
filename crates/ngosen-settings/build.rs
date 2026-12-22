include!("../../tools/build/versioninfo.rs");

fn main() {
    versioninfo("Ngó Sen – Cài đặt", false);
    resources();
}

/// The manifest (sharp text at any scale, the current common controls) and the icon.
fn resources() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../../settings/ngosen.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap();
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let (rc, obj) = (format!("{out}/window.rc"), format!("{out}/window.o"));
    std::fs::write(&rc, format!("1 24 \"{here}/app.manifest\"\n1 ICON \"{here}/../../settings/ngosen.ico\"\n"))
        .unwrap();
    let windres = "x86_64-w64-mingw32-windres";
    // A type check elsewhere (no llvm-mingw) goes on without them, as versioninfo() does.
    let required = std::env::var("WINGOSEN_VERSIONINFO").as_deref() == Ok("required");
    if !required && std::process::Command::new(windres).arg("--version").output().is_err() {
        println!("cargo:warning=no manifest or icon: {windres} not found");
        return;
    }
    let done =
        std::process::Command::new(windres).args(["-i", &rc, "-o", &obj]).status().expect("windres from llvm-mingw");
    assert!(done.success(), "windres failed on {rc}");
    println!("cargo:rustc-link-arg-bins={obj}");
}
