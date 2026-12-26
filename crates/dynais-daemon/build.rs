#[path = "../qml_resources.rs"]
mod qml_resources;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

#[path = "../qt_build.rs"]
mod qt_build;
use qt_build::{find_qt_tool, pkg_config_flags};

fn stage_shader(out: &Path, name: &str) {
    println!("cargo:rerun-if-changed=qml/{name}");
    println!("cargo:rerun-if-changed=qml/{name}.qsb");
    let qsb = find_qt_tool("qsb", "QT_QSB");
    let shader = out.join(format!("{name}.qsb"));
    match Command::new(&qsb).arg("--help").output() {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            fs::copy(format!("qml/{name}.qsb"), &shader).expect("stage bundled shader");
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
                    .arg(format!("qml/{name}"))
                    .status()
                    .expect("run Qt qsb")
                    .success(),
                "Qt shader compilation failed"
            );
        }
        Err(err) => panic!("cannot run {qsb:?}: {err}"),
    }
}

fn build_qml_resources(out: &Path) {
    let shaders = ["progress.frag", "weather.frag", "liquid_glass.frag"];
    let mut resources = Vec::new();
    for name in shaders {
        stage_shader(out, name);
        resources.push(format!("{name}.qsb"));
    }
    fs::create_dir_all(out.join("weather")).expect("stage weather textures");
    for name in (0..14).map(|i| format!("{i}.jpg")).chain(["lattice.png".to_string()]) {
        let path = format!("weather/{name}");
        fs::copy(Path::new("qml").join(&path), out.join(&path)).expect("stage weather texture");
        resources.push(path);
    }
    let manifest = qml_resources::stage(
        out,
        "dynais",
        &find_qt_tool("qmlcachegen", "QT_QMLCACHEGEN"),
        &resources.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    fs::write(out.join("dynais_qml.qrc"), manifest).expect("write QML resource manifest");
    let rcc = find_qt_tool("rcc", "QT_RCC");
    let status = Command::new(&rcc)
        .current_dir(out)
        .args([
            "--name",
            "dynais_qml",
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
    println!("cargo:rerun-if-changed=../icon_provider.h");
    println!("cargo:rerun-if-changed=cpp/bridge_shim.h");
    println!("cargo:rerun-if-changed=cpp/bridge_shim.cpp");
    println!("cargo:rerun-if-changed=cpp/gamescope_input.cpp");
    println!("cargo:rerun-if-changed=cpp/display_test_session.cpp");
    println!("cargo:rerun-if-changed=qml/main.qml");

    let qt_pkgs = ["Qt6Core", "Qt6Gui", "Qt6Qml", "Qt6Quick", "Qt6DBus", "Qt6Concurrent", "Qt6Network"];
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
    let xfixes = xcb && has("xcb-xfixes");
    if xfixes {
        let (inc, link) = pkg_config_flags(&["xcb-xfixes"]);
        cflags.extend(inc);
        libs.extend(link);
    }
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
        for name in ["ext-data-control", "wlr-data-control"] {
            println!("cargo:rerun-if-changed=cpp/{name}.xml");
            for (mode, ext) in [("client-header", "h"), ("private-code", "c")] {
                assert!(Command::new("wayland-scanner")
                    .arg(mode).arg(format!("cpp/{name}.xml"))
                    .arg(out_dir.join(format!("{name}.{ext}")))
                    .status().expect("wayland-scanner").success());
            }
        }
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

    for file in ["live_desktop.h", "lyric_strip.cpp", "lyric_strip.h", "live_desktop.cpp", "device_monitor.h", "device_monitor.cpp",
                 "privacy_monitor.h", "privacy_monitor.cpp", "capture_graph.h", "spectrum.h", "spectrum_stream.h", "productivity.h",
                 "shelf.cpp", "clipboard.cpp", "clipboard_source.cpp", "clipboard_source.h",
                 "studio.cpp", "studio.h", "connections.cpp", "tailscale.cpp", "tailscale.h"] {
        println!("cargo:rerun-if-changed=cpp/{file}");
    }
    for name in ["live_desktop", "lyric_strip", "device_monitor", "productivity", "studio", "clipboard_source"] {
        assert!(Command::new(&moc_bin).args(cflags.iter().filter(|f| f.starts_with("-I") || f.starts_with("-D")))
            .arg(format!("cpp/{name}.h")).arg("-o").arg(out_dir.join(format!("moc_{name}.cpp")))
            .status().expect("run Qt moc").success());
    }
    println!("cargo:rerun-if-env-changed=DYNAIS_NO_PIPEWIRE");
    let pw = env::var_os("DYNAIS_NO_PIPEWIRE").is_none() && has("libpipewire-0.3");
    if pw {
        let (inc, _) = pkg_config_flags(&["libpipewire-0.3"]);
        cflags.extend(inc);
    }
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
        .file("cpp/live_desktop.cpp")
        .file("cpp/lyric_strip.cpp")
        .file("cpp/device_monitor.cpp")
        .file("cpp/shelf.cpp")
        .file("cpp/clipboard.cpp")
        .file("cpp/clipboard_source.cpp")
        .file("cpp/connections.cpp")
        .file("cpp/studio.cpp")
        .file(out_dir.join("moc_studio.cpp"))
        .file("cpp/tailscale.cpp")
        .file(out_dir.join("moc_productivity.cpp"))
        .file(out_dir.join("moc_clipboard_source.cpp"))
        .file("cpp/privacy_monitor.cpp")
        .file(out_dir.join("moc_live_desktop.cpp"))
        .file(out_dir.join("moc_lyric_strip.cpp"))
        .file(out_dir.join("moc_device_monitor.cpp"))
        .file("cpp/progress_bus.cpp");
    if xfixes {
        build.define("DYNAIS_CLIP_X11", None);
    }
    if pw {
        build.define("DYNAIS_HAVE_PIPEWIRE", None);
    }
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
            .file(out_dir.join("ext-data-control.c"))
            .file(out_dir.join("wlr-data-control.c"))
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
