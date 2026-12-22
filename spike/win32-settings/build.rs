use std::{env, fs, process::Command};
fn main() {
    let out = env::var("OUT_DIR").unwrap();
    let rc = format!("{out}/app.rc");
    fs::write(&rc, format!("1 24 \"{0}/app.manifest\"\n1 ICON \"{0}/ngosen.ico\"\n", env::var("CARGO_MANIFEST_DIR").unwrap())).unwrap();
    let ok = Command::new("x86_64-w64-mingw32-windres").args([&rc, "-O", "coff", "-o", &format!("{out}/app.o")]).status().unwrap().success();
    assert!(ok);
    println!("cargo:rustc-link-arg-bins={out}/app.o");
    println!("cargo:rerun-if-changed=app.manifest");
}
