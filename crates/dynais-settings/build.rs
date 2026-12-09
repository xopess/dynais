use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_qt_tool(name: &str, env_key: &str) -> PathBuf {
    if let Ok(m) = env::var(env_key) {
        let p = PathBuf::from(&m);
        if p.is_file() {
            return p;
        }
    }
    // Qt's host tools move between bin and libexec depending on the distribution.
    let find_in = |dir: &str| {
        [
            Path::new(dir).join(name),
            Path::new(dir).join("bin").join(name),
            Path::new(dir).join("libexec").join(name),
        ]
        .into_iter()
        .find(|tool| tool.is_file())
    };
    for var in ["libexecdir", "host_bins", "bindir"] {
        if let Ok(out) = Command::new("pkg-config")
            .args([&format!("--variable={var}"), "Qt6Core"])
            .output()
        {
            let dir = String::from_utf8_lossy(&out.stdout);
            if out.status.success() && !dir.trim().is_empty() {
                if let Some(tool) = find_in(dir.trim()) {
                    return tool;
                }
            }
        }
    }
    for dir in [
        "/usr/lib/qt6",
        "/usr/lib64/qt6",
        "/usr/libexec/qt6",
        "/usr/lib/x86_64-linux-gnu/qt6",
        "/usr/lib/aarch64-linux-gnu/qt6",
    ] {
        if let Some(tool) = find_in(dir) {
            return tool;
        }
    }
    let suffixed = Path::new("/usr/bin").join(format!("{name}-qt6"));
    if suffixed.is_file() {
        return suffixed;
    }
    PathBuf::from(name)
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
    println!("cargo:rerun-if-changed=cpp/settings_shim.h");
    println!("cargo:rerun-if-changed=cpp/settings_shim.cpp");
    println!("cargo:rerun-if-changed=qml/settings.qml");

    let qt_pkgs = ["Qt6Core", "Qt6Gui", "Qt6Widgets", "Qt6Qml", "Qt6Quick"];
    let (cflags, libs) = pkg_config_flags(&qt_pkgs);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let moc_bin = find_qt_tool("moc", "QT_MOC");
    let rcc = find_qt_tool("rcc", "QT_RCC");
    std::fs::copy("qml/settings.qml", out_dir.join("settings.qml")).expect("stage settings.qml");
    std::fs::write(out_dir.join("settings.qrc"),
        r#"<RCC><qresource prefix="/dynais-settings"><file>settings.qml</file></qresource></RCC>"#
    ).expect("write settings resource manifest");
    assert!(Command::new(rcc).current_dir(&out_dir)
        .args(["--name", "dynais_settings", "--no-compress", "-o", "qrc_settings.cpp", "settings.qrc"])
        .status().expect("run Qt6 rcc").success());
    let moc_out = out_dir.join("moc_settings_shim.cpp");

    let mut moc_cmd = Command::new(&moc_bin);
    for f in &cflags {
        if f.starts_with("-I") || f.starts_with("-D") {
            moc_cmd.arg(f);
        }
    }
    let st = moc_cmd
        .arg("cpp/settings_shim.h")
        .arg("-o")
        .arg(&moc_out)
        .status()
        .unwrap_or_else(|e| panic!("Failed to run Qt6 moc ({:?}): {}", moc_bin, e));
    assert!(st.success(), "Qt6 moc failed on cpp/settings_shim.h");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .flag_if_supported("-std=c++17")
        .flag_if_supported("-O3")
        .flag_if_supported("-fPIC")
        .flag_if_supported("-Wno-unused-parameter")
        .include(&out_dir)
        .include("cpp")
        .file("cpp/settings_shim.cpp");

    for f in &cflags {
        build.flag(f);
    }
    build.compile("dynais_settings_qt_bridge");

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
