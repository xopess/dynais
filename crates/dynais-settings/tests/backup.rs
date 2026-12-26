use dynais_core::config::*;
use std::fs;
#[test]
fn confirmed_v2_restores_layout_themes_and_an_explicit_empty_list() {
    // This integration binary has a single test and its own XDG state.
    let tmp = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_CONFIG_HOME", tmp.path());
    std::env::set_var("XDG_DATA_HOME", tmp.path());
    let cfg = DynaisConfig {
        monitor_follow: "primary".into(),
        visualizer_bars: 25,
        liquid_glass: true,
        ..Default::default()
    };
    let mut layout = CcLayout::default();
    layout.tab_order.swap(0, 1);
    layout.hidden_tiles.push("wifi".into());
    save_cc_layout(&layout);
    save_custom_themes(&[CustomTheme {
        name: "Custom".into(),
        bg: "#111111".into(),
        accent: "#ffaabb".into(),
        text: "#eeeeee".into(),
        opacity: 87,
    }])
    .unwrap();
    let file = create_quick_backup(&cfg, &[], "snapshot").unwrap();
    let second = create_quick_backup(&cfg, &[], "snapshot").unwrap();
    assert!(file != second && file.exists() && second.exists());
    save_custom_themes(&[]).unwrap();
    save_cc_layout(&CcLayout::default());
    save_shortcuts_raw(&default_shortcuts()).unwrap();
    let preview = preview_backup(&file, &DynaisConfig::default()).unwrap();
    assert!(load_custom_themes().is_empty());
    assert_eq!(preview.shortcuts, Some(vec![]));
    assert!(!load_shortcuts_raw().is_empty());
    fs::write(config_dir().join("style.css"), b"keep").unwrap();
    commit_approved(&preview).unwrap();
    assert_eq!(load_config(), cfg);
    assert!(load_shortcuts_raw().is_empty());
    assert_eq!(load_cc_layout(), layout);
    assert_eq!(load_custom_themes()[0].name, "Custom");
    // Startup replays a confirmed journal even if a previous process exited
    // after writing only part of the snapshot.
    save_custom_themes(&[]).unwrap();
    save_cc_layout(&CcLayout::default());
    save_shortcuts_raw(&default_shortcuts()).unwrap();
    let journal = config_dir().join(".restore.pending");
    fs::write(&journal, serde_json::to_vec(&preview).unwrap()).unwrap();
    assert_eq!(load_config(), cfg);
    assert_eq!(load_cc_layout(), layout);
    assert!(load_shortcuts_raw().is_empty());
    assert_eq!(load_custom_themes()[0].name, "Custom");
    assert!(!journal.exists());
    assert!(config_dir().join("style.css").exists());
    let mut raw: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    raw["custom_themes"][0]["bg"] = serde_json::json!("invalid");
    fs::write(&file, raw.to_string()).unwrap();
    assert!(preview_backup(&file, &cfg).is_err());
    fs::write(&file, r#"{"app":"dynais","format_version":1,"config":{}}"#).unwrap();
    let v1 = preview_backup(&file, &cfg).unwrap();
    assert_eq!(v1.cfg.monitor_follow, "primary");
    assert!(v1.custom_themes.is_none() && v1.cc_layout.is_none() && v1.shortcuts.is_none());
}
