#[path = "../qml_resources.rs"]
mod qml_resources;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

#[path = "../qt_build.rs"]
mod qt_build;
use qt_build::{find_qt_tool, pkg_config_flags};

fn build_qml_resources(out: &Path) {
    println!("cargo:rerun-if-changed=qml/progress.frag");
    let qsb = find_qt_tool("qsb", "QT_QSB");
    let shader = out.join("progress.frag.qsb");
    match Command::new(&qsb).arg("--help").output() {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            fs::copy("qml/progress.frag.qsb", &shader).expect("stage bundled shader");
        }
        Ok(info) => {
            let help = String::from_utf8_lossy(&info.stdout);
            let mut cmd = Command::new(&qsb);
            if help.contains("--qt6") {
                cmd.arg("--qt6");
            } else {
                cmd.args(["--glsl", "100 es,120,150", "--hlsl", "50", "--msl", "12"]);
            }
            if help.contains("--qsbversion") {
                cmd.args(["--qsbversion", "64"]);
            }
            assert!(
                cmd.arg("-o")
                    .arg(shader)
                    .arg("qml/progress.frag")
                    .status()
                    .expect("run Qt qsb")
                    .success(),
                "Qt shader compilation failed"
            );
        }
        Err(err) => panic!("cannot run {qsb:?}: {err}"),
    }
    let manifest = qml_resources::stage(
        out,
        "dynais",
        &find_qt_tool("qmlcachegen", "QT_QMLCACHEGEN"),
        &["progress.frag.qsb"],
    );
    fs::write(out.join("dynais_qml.qrc"), manifest).expect("write QML resource manifest");
    let rcc = find_qt_tool("rcc", "QT_RCC");
    let status = Command::new(&rcc)
        .current_dir(out)
        .args([
            "--name",
            "dynais_qml",
            "--no-compress",
            "dynais_qml.qrc",
            "-o",
            "qrc_dynais.cpp",
        ])
        .status()
        .unwrap_or_else(|e| panic!("Failed to run Qt 6 rcc ({rcc:?}): {e}"));
    assert!(status.success(), "Qt 6 rcc failed on DynaIS QML resources");
}

fn main() {
    qt_build::track_environment();
    println!("cargo:rerun-if-changed=../bridge_lifetime.h");
    println!("cargo:rerun-if-changed=cpp/bridge_shim.h");
    println!("cargo:rerun-if-changed=cpp/bridge_shim.cpp");
    println!("cargo:rerun-if-changed=cpp/gamescope_input.cpp");
    println!("cargo:rerun-if-changed=cpp/display_test_session.cpp");
    println!("cargo:rerun-if-changed=qml/main.qml");
    println!("cargo:rerun-if-changed=qml/progress.frag.qsb");

    let qt_pkgs = ["Qt6Core", "Qt6Gui", "Qt6Qml", "Qt6Quick", "Qt6DBus"];
    let (mut cflags, mut libs) = pkg_config_flags(&qt_pkgs);
    println!("cargo:rerun-if-env-changed=DYNAIS_NO_X11");
    println!("cargo:rerun-if-env-changed=DYNAIS_NO_GIO");
    let has = |name: &str| {
        qt_build::pkg_config()
            .args(["--exists", name])
            .status()
            .is_ok_and(|s| s.success())
    };
    let x11 = env::var_os("DYNAIS_NO_X11").is_none();
    let xcb = x11 && has("xcb");
    let gamescope = x11 && has("x11") && has("xfixes");
    if xcb {
        let (inc, link) = pkg_config_flags(&["xcb"]);
        cflags.extend(inc);
        libs.extend(link);
    }
    if gamescope {
        let (inc, link) = pkg_config_flags(&["x11", "xfixes"]);
        cflags.extend(inc);
        libs.extend(link);
    }
    let gio = env::var_os("DYNAIS_NO_GIO").is_none()
        && qt_build::pkg_config()
            .args(["--exists", "gio-2.0"])
            .status()
            .is_ok_and(|s| s.success());
    if gio {
        let (includes, flags) = pkg_config_flags(&["gio-2.0"]);
        cflags.extend(includes);
        libs.extend(flags);
    }
    println!("cargo:rerun-if-changed=cpp/progress_bus.cpp");
    println!("cargo:rerun-if-changed=cpp/x11_fullscreen.cpp");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    // X11-only builds don't need the Wayland SDK.
    let wayland = ["Qt6WaylandClient", "wayland-client"];
    let with_order = qt_build::pkg_config()
        .arg("--exists")
        .args(wayland)
        .status()
        .is_ok_and(|status| status.success())
        && Command::new("wayland-scanner")
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success());
    if with_order {
        let (flags, links) = pkg_config_flags(&wayland);
        cflags.extend_from_slice(&flags);
        libs.extend(links);
        for (mode, file) in [
            ("client-header", "output-order-client.h"),
            ("private-code", "output-order.c"),
        ] {
            let status = Command::new("wayland-scanner")
                .args([mode, "cpp/kde-output-order-v1.xml"])
                .arg(out_dir.join(file))
                .status()
                .expect("wayland-scanner");
            assert!(
                status.success(),
                "Cannot generate the KDE output-order client"
            );
        }
    }
    println!("cargo:rerun-if-changed=cpp/output_order.h");
    println!("cargo:rerun-if-changed=cpp/kde-output-order-v1.xml");
    build_qml_resources(&out_dir);
    let moc_bin = find_qt_tool("moc", "QT_MOC");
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
        .flag_if_supported("-fPIC")
        .flag_if_supported("-Wno-unused-parameter")
        .include(&out_dir)
        .include("cpp")
        .file("cpp/bridge_shim.cpp")
        .file("cpp/display_test_session.cpp")
        .file("cpp/gamescope_input.cpp")
        .file("cpp/x11_fullscreen.cpp")
        .file("cpp/progress_bus.cpp");
    if with_order {
        build.define("DYNAIS_HAVE_OUTPUT_ORDER", None);
    }
    if xcb {
        build.define("DYNAIS_HAVE_XCB", None);
    }
    if gamescope {
        build.define("DYNAIS_HAVE_XLIB", None);
    }
    if gio {
        build.define("DYNAIS_HAVE_GIO", None);
    }

    for f in &cflags {
        build.flag(f);
    }
    build.compile("dynais_qt_bridge");
    if with_order {
        let mut protocol = cc::Build::new();
        for flag in &cflags {
            protocol.flag(flag);
        }
        protocol
            .file(out_dir.join("output-order.c"))
            .compile("dynais_output_order");
    }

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
