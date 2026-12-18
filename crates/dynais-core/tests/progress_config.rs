use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::time::{SystemTime, UNIX_EPOCH};

use dynais_core::config::{
    config_toml_path, export_backup_to_file, import_backup_from_file, load_config, save_config,
    DynaisConfig,
};
use serde_json::json;

// A separate integration-test process keeps the cached config directory isolated.
#[test]
fn progress_settings_survive_toml_and_backups() {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("dynais-progress-{}-{nonce}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    std::env::set_var("XDG_CONFIG_HOME", &dir);

    let defaults = DynaisConfig::default();
    let check_defaults = |cfg: DynaisConfig| {
        assert_eq!(cfg.progress_effect, "gradient");
        assert_eq!(cfg.progress_edge_effect, "none");
        assert_eq!(cfg.progress_color_mode, "theme");
        assert_eq!(cfg.progress_custom_color, "#89b4fa");
        assert_eq!(cfg.idle_mode, "hidden");
    };
    let toml = config_toml_path();
    fs::create_dir_all(toml.parent().unwrap()).unwrap();
    fs::write(&toml, "idle_mode = \"hidden\"\n").unwrap();
    check_defaults(load_config());

    let backup = dir.join("backup.json");
    let mut legacy = json!({"app": "dynais", "config": {"idle_mode": "hidden"}});
    fs::write(&backup, legacy.to_string()).unwrap();
    check_defaults(import_backup_from_file(&backup).unwrap().0);

    for (key, invalid) in [
        ("progress_effect", "unknown"),
        ("progress_edge_effect", "invalid"),
        ("progress_color_mode", "invalid"),
        ("progress_custom_color", "red"),
    ] {
        legacy["config"][key] = json!(invalid);
    }
    fs::write(&backup, legacy.to_string()).unwrap();
    check_defaults(import_backup_from_file(&backup).unwrap().0);
    fs::write(&toml, "idle_mode = \"hidden\"\nprogress_effect = \"invalid\"\nprogress_color_mode = \"invalid\"\nprogress_custom_color = \"red\"\n").unwrap();
    check_defaults(load_config());

    for (effect, edge) in [("gradient", "none"), ("wave", "orbit"), ("shimmer", "neon"),
                           ("neon", "spectrum"), ("particles", "orbit"), ("none", "neon")] {
        let cfg = DynaisConfig {
            progress_effect: effect.into(),
            progress_edge_effect: edge.into(),
            progress_color_mode: "custom".into(),
            progress_custom_color: "#33aAcc".into(),
            ..defaults.clone()
        };
        save_config(&cfg).unwrap();
        assert_eq!(load_config(), cfg);
        export_backup_to_file(&backup, &cfg, &[]).unwrap();
        assert_eq!(import_backup_from_file(&backup).unwrap().0, cfg);
    }
    fs::remove_dir_all(dir).unwrap();
}
