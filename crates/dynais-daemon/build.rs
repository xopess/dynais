use std::{env, fs};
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

fn x11_qml(source: &str) -> String {
    let mut fallback = source.replace("import org.kde.layershell 1.0 as LayerShell\n", "");
    let mut out_lines = Vec::new();
    let mut skipping_kb_block = false;
    for line in fallback.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("LayerShell.Window.keyboardInteractivity:") {
            skipping_kb_block = true;
            continue;
        }
        if skipping_kb_block {
            if trimmed.starts_with("LayerShell.Window.scope:") {
                skipping_kb_block = false;
            }
            continue;
        }
        if trimmed.starts_with("LayerShell.Window.") {
            continue;
        }
        out_lines.push(line);
    }
    fallback = out_lines.join("\n") + "\n";
    fallback.replace(
        "flags: Qt.FramelessWindowHint",
        "x: Bridge.screenGeomX + Math.round((Bridge.screenGeomW - width) / 2)\n    y: Bridge.screenGeomY + (Bridge.fullscreenActive ? 0 : Bridge.screenTopInset)\n    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.BypassWindowManagerHint | (Bridge.fullscreenActive ? Qt.WindowDoesNotAcceptFocus : 0) | (Bridge.gamePointerGrabbed ? Qt.WindowTransparentForInput : 0)",
    )
}

fn build_qml_resources(out: &Path) {
    let source = fs::read_to_string("qml/main.qml").expect("Failed to read main QML");
    fs::copy("qml/progress.frag.qsb", out.join("progress.frag.qsb")).expect("Failed to stage progress shader");
    fs::write(out.join("main.qml"), &source).expect("Failed to stage main QML");
    fs::write(out.join("fallback.qml"), x11_qml(&source)).expect("Failed to stage X11 QML");
    fs::write(
        out.join("dynais_qml.qrc"),
        r#"<RCC><qresource prefix="/dynais">
    <file>main.qml</file>
    <file>fallback.qml</file>
    <file>progress.frag.qsb</file>
</qresource></RCC>"#,
    )
    .expect("Failed to write the QML resource manifest");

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
    println!("cargo:rerun-if-changed=qml/progress.frag.qsb");
    println!("cargo:rerun-if-env-changed=QT_MOC");
    println!("cargo:rerun-if-env-changed=QT_RCC");

    let qt_pkgs = ["Qt6Core", "Qt6Gui", "Qt6Qml", "Qt6Quick", "Qt6DBus", "xcb"];
    let (mut cflags, mut libs) = pkg_config_flags(&qt_pkgs);
    let gio = Command::new("pkg-config").args(["--exists", "gio-2.0"]).status().is_ok_and(|s| s.success());
    if gio {
        let (includes, flags) = pkg_config_flags(&["gio-2.0"]);
        cflags.extend(includes);
        libs.extend(flags);
    }
    println!("cargo:rerun-if-changed=cpp/progress_bus.cpp");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    // X11-only builds don't need the Wayland SDK.
    let wayland = ["Qt6WaylandClient", "wayland-client"];
    let with_order = Command::new("pkg-config").arg("--exists").args(wayland)
        .status().is_ok_and(|status| status.success()) &&
        Command::new("wayland-scanner").arg("--version").output().is_ok_and(|out| out.status.success());
    if with_order {
        let (flags, links) = pkg_config_flags(&wayland);
        cflags.extend_from_slice(&flags);
        libs.extend(links);
        for (mode, file) in [("client-header", "output-order-client.h"), ("private-code", "output-order.c")] {
            let status = Command::new("wayland-scanner").args([mode, "cpp/kde-output-order-v1.xml"])
                .arg(out_dir.join(file)).status().expect("wayland-scanner");
            assert!(status.success(), "Cannot generate the KDE output-order client");
        }
        let mut protocol = cc::Build::new();
        for flag in flags { protocol.flag(&flag); }
        protocol.file(out_dir.join("output-order.c")).compile("dynais_output_order");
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
        .flag_if_supported("-O3")
        .flag_if_supported("-fPIC")
        .flag_if_supported("-Wno-unused-parameter")
        .include(&out_dir)
        .include("cpp")
        .file("cpp/bridge_shim.cpp")
        .file("cpp/gamescope_input.cpp")
        .file("cpp/progress_bus.cpp");
    if with_order { build.define("DYNAIS_HAVE_OUTPUT_ORDER", None); }
    if gio { build.define("DYNAIS_HAVE_GIO", None); }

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
