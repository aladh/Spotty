use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    for entry in fs::read_dir("core").expect("read Blood package") {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "blood") {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    println!("cargo:rerun-if-changed=core.h");
    println!("cargo:rerun-if-changed=core/package.lock");
    println!("cargo:rerun-if-env-changed=BLOOD_CC");
    let version = Command::new("blood")
        .arg("--version")
        .output()
        .expect("Install Blood 0.0.19 (see Desktop/README.md)");
    assert!(
        version.status.success()
            && String::from_utf8_lossy(&version.stdout).starts_with("blood 0.0.19 "),
        "Expected Blood 0.0.19 (see Desktop/README.md)"
    );
    println!("cargo:rerun-if-env-changed=BLOOD_PKG_CACHE");
    let lock = fs::read("core/package.lock").expect("pinned Blood dependencies");
    let fetch = Command::new("blood")
        .current_dir("core")
        .args(["pkg", "fetch"])
        .status()
        .expect("resolve Blood dependencies");
    assert!(
        fetch.success() && fs::read("core/package.lock").unwrap() == lock,
        "Blood dependencies must resolve without changing core/package.lock"
    );
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let header = dir.join("core.h");
    let mut build = Command::new("blood");
    build
        .current_dir("core")
        .args(["build", "spotty", "--emit", "staticlib", "--emit-header"])
        .arg(&header)
        .arg("-o")
        .arg(dir.join("libspotty_core.a"));
    if env::var("PROFILE").unwrap() == "debug" {
        build.arg("--dev");
    }
    assert!(
        build.status().expect("execute blood build").success(),
        "Blood build failed"
    );
    // Type layout and borrowing must stay in lockstep with src/core.rs.
    assert!(
        fs::read(&header).unwrap() == fs::read("core.h").unwrap(),
        "Blood ABI changed. Check the Rust declarations and regenerate Desktop/core.h"
    );
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=spotty_core");
}
