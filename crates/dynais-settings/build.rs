#[path = "../qml_resources.rs"]
mod qml_resources;
use std::env;
use std::path::PathBuf;
use std::process::Command;

#[path = "../qt_build.rs"]
mod qt_build;
use qt_build::{find_qt_tool, pkg_config_flags};

fn main() {
    qt_build::track_environment();
    println!("cargo:rerun-if-changed=../bridge_lifetime.h");
    println!("cargo:rerun-if-changed=../icon_provider.h");
    println!("cargo:rerun-if-changed=cpp/settings_shim.h");
    println!("cargo:rerun-if-changed=cpp/settings_shim.cpp");
    println!("cargo:rerun-if-changed=qml/settings.qml");

    let qt_pkgs = ["Qt6Core", "Qt6Gui", "Qt6Widgets", "Qt6Qml", "Qt6Quick"];
    let (cflags, libs) = pkg_config_flags(&qt_pkgs);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let moc_bin = find_qt_tool("moc", "QT_MOC");
    let rcc = find_qt_tool("rcc", "QT_RCC");
    let manifest = qml_resources::stage(
        &out_dir,
        "dynais-settings",
        &find_qt_tool("qmlcachegen", "QT_QMLCACHEGEN"),
        &[],
    );
    std::fs::write(out_dir.join("settings.qrc"), manifest)
        .expect("write settings resource manifest");
    assert!(Command::new(rcc)
        .current_dir(&out_dir)
        .args([
            "--name",
            "dynais_settings",
            "-o",
            "qrc_settings.cpp",
            "settings.qrc"
        ])
        .status()
        .expect("run Qt6 rcc")
        .success());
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
