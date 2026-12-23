use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub fn pkg_config() -> Command {
    Command::new(env::var_os("PKG_CONFIG").unwrap_or_else(|| "pkg-config".into()))
}

pub fn track_environment() {
    println!("cargo:rerun-if-changed=../qt_build.rs");
    for key in [
        "PKG_CONFIG",
        "PKG_CONFIG_PATH",
        "PKG_CONFIG_LIBDIR",
        "PKG_CONFIG_SYSROOT_DIR",
        "PKG_CONFIG_ALLOW_SYSTEM_CFLAGS",
        "PKG_CONFIG_ALLOW_SYSTEM_LIBS",
        "PKG_CONFIG_ALLOW_CROSS",
        "PKG_CONFIG_SYSTEM_INCLUDE_PATH",
        "PKG_CONFIG_SYSTEM_LIBRARY_PATH",
        "PATH",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    for (key, _) in env::vars_os() {
        if let Some(key) = key.to_str().filter(|k| {
            k.starts_with("PKG_CONFIG_")
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }) {
            println!("cargo:rerun-if-env-changed={key}");
        }
    }
}

pub fn pkg_config_flags(pkgs: &[&str]) -> (Vec<String>, Vec<String>) {
    let flags = |mode: &str| {
        let out = pkg_config()
            .arg(mode)
            .args(pkgs)
            .output()
            .expect("run pkg-config");
        assert!(
            out.status.success(),
            "pkg-config {mode} {pkgs:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let raw = std::str::from_utf8(&out.stdout).expect("pkg-config must return UTF-8");
        let parsed = shlex::split(raw).expect("invalid quoting in pkg-config flags");
        assert!(
            parsed.iter().all(|arg| !arg.contains(['\n', '\r', '\0'])),
            "invalid pkg-config argument"
        );
        parsed
    };
    (flags("--cflags"), flags("--libs"))
}

pub fn find_qt_tool(name: &str, env_key: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={env_key}");
    if let Some(m) = env::var_os(env_key).filter(|m| !m.is_empty()) {
        let p = PathBuf::from(m);
        return p.canonicalize().unwrap_or(p);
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
        if let Ok(out) = pkg_config()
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
