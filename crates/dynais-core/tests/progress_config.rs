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
            timer_centiseconds: true,
            timer_sound: true,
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
    // v4.1 exported all seven original tiles and neither timer preference.
    use dynais_core::config::{load_cc_layout, preview_backup, save_cc_layout, CcLayout};
    let mut old = serde_json::to_value(CcLayout::default()).unwrap();
    old["apps_tiles"].as_array_mut().unwrap().retain(|v| !["timer", "clipboard", "vpn", "kdeconnect"].contains(&v.as_str().unwrap()));
    let mut data = json!({"app":"dynais","format_version":2,"config":{},"cc_layout":old});
    fs::write(&backup, data.to_string()).unwrap();
    let preview = preview_backup(&backup, &defaults).unwrap();
    assert!(!preview.cfg.timer_centiseconds && !preview.cfg.timer_sound);
    let mut layout = preview.cc_layout.unwrap();
    assert_eq!(layout, CcLayout::default());
    layout.apps_tiles.retain(|s| s != "timer");
    layout.controls_tiles.insert(0, "timer".into());
    layout.hidden_tiles.push("timer".into());
    save_cc_layout(&layout);
    assert_eq!(load_cc_layout(), layout);
    export_backup_to_file(&backup, &defaults, &[]).unwrap();
    assert_eq!(preview_backup(&backup, &defaults).unwrap().cc_layout, Some(layout));
    data["cc_layout"]["apps_tiles"][0] = json!("untrusted");
    fs::write(&backup, data.to_string()).unwrap();
    assert!(preview_backup(&backup, &defaults).is_err());
    let mut custom = CcLayout::default();
    for tile in ["clipboard", "vpn", "kdeconnect"] {
        custom.apps_tiles.retain(|s| s != tile);
        custom.controls_tiles.insert(0, tile.into());
        custom.hidden_tiles.push(tile.into());
    }
    save_cc_layout(&custom);
    assert_eq!(load_cc_layout(), custom);
    export_backup_to_file(&backup, &defaults, &[]).unwrap();
    assert_eq!(preview_backup(&backup, &defaults).unwrap().cc_layout.as_ref(), Some(&custom));
    let mut prior = serde_json::to_value(&custom).unwrap();
    prior["controls_tiles"].as_array_mut().unwrap().insert(1, json!("widgets"));
    prior["hidden_tiles"].as_array_mut().unwrap().push(json!("widgets"));
    for profile in prior["profiles"].as_object_mut().unwrap().values_mut() {
        profile["apps_tiles"].as_array_mut().unwrap().push(json!("widgets"));
    }
    fs::write(toml.parent().unwrap().join("cc_layout.json"), prior.to_string()).unwrap();
    assert_eq!(load_cc_layout(), custom);
    data["cc_layout"] = prior;
    fs::write(&backup, data.to_string()).unwrap();
    assert_eq!(preview_backup(&backup, &defaults).unwrap().cc_layout, Some(custom));
    let granted = DynaisConfig {
        clipboard_history: true, clipboard_persist: true, ..defaults.clone()
    };
    save_config(&granted).unwrap();
    assert_eq!(load_config(), granted);
    export_backup_to_file(&backup, &granted, &[]).unwrap();
    let untrusted = preview_backup(&backup, &defaults).unwrap();
    assert!(!untrusted.cfg.clipboard_history && !untrusted.cfg.clipboard_persist);
    let approved = preview_backup(&backup, &granted).unwrap();
    assert!(approved.cfg.clipboard_history && approved.cfg.clipboard_persist);
    // Widgets are local grants. A v2 layout can restore the tile but never its data.
    std::env::set_var("XDG_DATA_HOME",dir.join("data"));
    let private = dir.join("data/dynais/widgets/test");
    fs::create_dir_all(&private).unwrap();
    fs::write(private.join("test.json"), "test-only-private-token").unwrap();
    export_backup_to_file(&backup, &granted, &[]).unwrap();
    assert!(!fs::read_to_string(&backup).unwrap().contains("test-only-private-token"));
    let mut untrusted: serde_json::Value = serde_json::from_slice(&fs::read(&backup).unwrap()).unwrap();
    untrusted["widgets"] = json!({"test":"injected"});
    fs::write(&backup, untrusted.to_string()).unwrap();
    let _ = import_backup_from_file(&backup);
    assert_eq!(fs::read_to_string(private.join("test.json")).unwrap(), "test-only-private-token");
    fs::remove_dir_all(dir).unwrap();
}
