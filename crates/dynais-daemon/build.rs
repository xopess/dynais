use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_moc() -> PathBuf {
    if let Ok(m) = env::var("QT_MOC") {
        let p = PathBuf::from(&m);
        if p.is_file() {
            return p;
        }
    }
    // 1. Query pkg-config libexecdir (works on Arch, Debian/Ubuntu, Fedora, openSUSE, NixOS, Gentoo, Alpine, Void)
    for var in ["libexecdir", "host_bins", "bindir"] {
        if let Ok(out) = Command::new("pkg-config")
            .args([&format!("--variable={}", var), "Qt6Core"])
            .output()
        {
            if out.status.success() {
                let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !dir.is_empty() {
                    let cand = Path::new(&dir).join("moc");
                    if cand.is_file() {
                        return cand;
                    }
                }
            }
        }
    }
    // 2. Standard Linux distribution fallback paths
    for cand in [
        "/usr/lib/qt6/moc",
        "/usr/lib/qt6/libexec/moc",
        "/usr/lib64/qt6/libexec/moc",
        "/usr/libexec/qt6/moc",
        "/usr/lib/x86_64-linux-gnu/qt6/libexec/moc",
        "/usr/lib/aarch64-linux-gnu/qt6/libexec/moc",
        "/usr/bin/moc-qt6",
        "/usr/bin/moc",
    ] {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from("moc")
}

fn pkg_config_flags(pkgs: &[&str]) -> (Vec<String>, Vec<String>) {
    let cflags_out = Command::new("pkg-config")
        .arg("--cflags")
        .args(pkgs)
        .output()
        .expect("Failed to execute pkg-config --cflags for Qt6 modules");
    if !cflags_out.status.success() {
        panic!(
            "pkg-config could not find Qt6 development headers ({:?}): {}",
            pkgs,
            String::from_utf8_lossy(&cflags_out.stderr)
        );
    }
    let libs_out = Command::new("pkg-config")
        .arg("--libs")
        .args(pkgs)
        .output()
        .expect("Failed to execute pkg-config --libs for Qt6 modules");

    let cflags = String::from_utf8_lossy(&cflags_out.stdout)
        .split_whitespace()
        .map(String::from)
        .collect();
    let libs = String::from_utf8_lossy(&libs_out.stdout)
        .split_whitespace()
        .map(String::from)
        .collect();
    (cflags, libs)
}

fn main() {
    println!("cargo:rerun-if-changed=cpp/bridge_shim.h");
    println!("cargo:rerun-if-changed=cpp/bridge_shim.cpp");
    println!("cargo:rerun-if-changed=cpp/gamescope_input.cpp");
    println!("cargo:rerun-if-changed=qml/main.qml");

    let qt_pkgs = ["Qt6Core", "Qt6Gui", "Qt6Qml", "Qt6Quick", "Qt6DBus"];
    let (cflags, libs) = pkg_config_flags(&qt_pkgs);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let moc_bin = find_moc();
    let moc_out = out_dir.join("moc_bridge_shim.cpp");

    let mut moc_cmd = Command::new(&moc_bin);
    for f in &cflags {
        if f.starts_with("-I") || f.starts_with("-D") {
            moc_cmd.arg(f);
        }
    }
    let st = moc_cmd
        .arg("cpp/bridge_shim.h")
        .arg("-o")
        .arg(&moc_out)
        .status()
        .unwrap_or_else(|e| panic!("Failed to run Qt6 moc ({:?}): {}", moc_bin, e));
    assert!(st.success(), "Qt6 moc failed on cpp/bridge_shim.h");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .flag_if_supported("-std=c++17")
        .flag_if_supported("-O3")
        .flag_if_supported("-fPIC")
        .flag_if_supported("-Wno-unused-parameter")
        .include(&out_dir)
        .include("cpp")
        .file("cpp/bridge_shim.cpp")
        .file("cpp/gamescope_input.cpp");

    for f in &cflags {
        build.flag(f);
    }
    build.compile("dynais_qt_bridge");

    for l in &libs {
        if let Some(dir) = l.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={}", dir);
        } else if let Some(lib) = l.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={}", lib);
        } else {
            println!("cargo:rustc-link-arg={}", l);
        }
    }
}
