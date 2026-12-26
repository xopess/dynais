// Shared by both Qt bridges. The original sources remain available to Qt
// when a distribution ships the runtime and rcc without qmlcachegen.
use std::{fs, path::Path, process::Command};

pub fn stage(out: &Path, prefix: &str, cachegen: &Path, extra: &[&str]) -> String {
    println!("cargo:rerun-if-changed=../qml_resources.rs");
    println!("cargo:rerun-if-changed=qml");
    println!("cargo:rerun-if-env-changed=QT_QMLCACHEGEN");
    let mut names = Vec::new();
    println!("cargo:rerun-if-changed=../shared-qml");
    for entry in fs::read_dir("qml")
        .expect("read QML directory")
        .chain(fs::read_dir("../shared-qml").expect("read shared QML directory"))
    {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().expect("UTF-8 QML filename");
        if !name.ends_with(".qml") {
            continue;
        }
        fs::copy(entry.path(), out.join(&name)).expect("stage QML");
        names.push(name);
    }
    names.extend(extra.iter().map(|s| s.to_string()));
    names.sort();
    let mut manifest = format!("<RCC><qresource prefix=\"/{prefix}\">\n");
    let mut include = String::new();
    let mut paths = Vec::new();
    let compile = Command::new(cachegen)
        .arg("--help")
        .output()
        .is_ok_and(|o| {
            let help = String::from_utf8_lossy(&o.stdout);
            o.status.success()
                && help.contains("--resource-name")
                && help.contains("--only-bytecode")
        });
    for name in names {
        manifest.push_str(&format!("<file>{name}</file>\n"));
        if !compile || !name.ends_with(".qml") {
            continue;
        }
        let resource = format!("/{prefix}/{name}");
        let cpp = format!("{name}.cpp");
        let ok = Command::new(cachegen)
            .current_dir(out)
            .args([
                "--only-bytecode",
                "--resource-path",
                &resource,
                "-o",
                &cpp,
                &name,
            ])
            .status()
            .expect("run Qt6 qmlcachegen");
        assert!(ok.success(), "qmlcachegen failed for {resource}");
        paths.push(resource);
        include.push_str(&format!("#include \"{cpp}\"\n"));
    }
    if compile {
        let ok = Command::new(cachegen)
            .current_dir(out)
            .args([
                "--resource-name",
                "dynais_bytecode",
                "-o",
                "qmlcache_loader.cpp",
            ])
            .args(paths)
            .status()
            .expect("generate QML cache registry");
        assert!(ok.success(), "QML cache loader failed");
        include.push_str("#include \"qmlcache_loader.cpp\"\n");
    }
    fs::write(out.join("dynais_bytecode.h"), include).expect("write QML cache includes");
    manifest.push_str("</qresource></RCC>");
    manifest
}
