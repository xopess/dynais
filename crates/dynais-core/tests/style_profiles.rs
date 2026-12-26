use dynais_core::config::{
    commit_approved, export_backup_to_file, load_cc_layout_for, preview_backup, update_cc_profile,
    CcLayout, CcProfile, DynaisConfig,
};
use serde_json::{json, Value};
use std::fs;

const STYLES: [&str; 5] = ["classic", "hyper", "one", "win11", "win10"];

#[test]
fn profile_changes_reset_and_restore_are_local() {
    // One integration-test process, one isolated XDG home.
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_CONFIG_HOME", dir.path());
    std::env::set_var("XDG_DATA_HOME", dir.path());
    let mut cfg = DynaisConfig::default();
    let backup = dir.path().join("v2.json");
    let mut expected = CcLayout::default();
    for (i, key) in STYLES.iter().enumerate() {
        cfg.island_style = key.to_string();
        let mut changed = CcProfile::for_style(key);
        changed.tab_order.rotate_left(i + 1);
        changed.controls_tiles.swap(1, 2);
        changed.apps_tiles.swap(0, 1);
        changed.hidden_tiles.push("wifi".into());
        changed.controls_sections.rotate_left(1);
        changed.controls_hidden.push("volume".into());
        changed.apps_sections.reverse();
        changed.apps_hidden.push("shortcuts".into());
        changed.shortcut_size = "large".into();
        changed.controls_tile_style = "compact".into();
        changed.apps_tile_style = "large".into();
        changed.show_tile_labels = !changed.show_tile_labels;
        changed.show_shortcut_labels = false;
        changed.shortcut_order = vec![2, 0, 1];
        changed.shortcut_toggles = vec![1];
        assert_eq!(changed.shortcut_indices(4), [2, 0, 1, 3]);
        update_cc_profile(&cfg, |p| *p = changed.clone()).unwrap();
        *expected.profile_mut(key) = changed;
        assert_eq!(load_cc_layout_for(&cfg), expected);
    }
    export_backup_to_file(&backup, &cfg, &[]).unwrap();
    let full = expected.clone();
    for key in STYLES {
        cfg.island_style = key.into();
        update_cc_profile(&cfg, |p| *p = CcProfile::for_style(key)).unwrap();
        expected.reset_for_style(key);
        assert_eq!(load_cc_layout_for(&cfg), expected);
    }
    assert_eq!(expected, CcLayout::default());
    let preview = preview_backup(&backup, &cfg).unwrap();
    commit_approved(&preview).unwrap();
    assert_eq!(load_cc_layout_for(&cfg), full);
    let mut value: Value = serde_json::from_slice(&fs::read(&backup).unwrap()).unwrap();
    let original = value.clone();
    // Older v2 exports predate some tiles, including in non-classic profiles.
    for style in STYLES.into_iter().skip(1) {
        for grid in ["controls_tiles", "apps_tiles"] {
            value["cc_layout"]["profiles"][style][grid]
                .as_array_mut()
                .unwrap()
                .retain(|id| id != "vpn");
        }
    }
    fs::write(&backup, value.to_string()).unwrap();
    let upgraded = preview_backup(&backup, &cfg).unwrap().cc_layout.unwrap();
    for style in STYLES {
        let page = upgraded.profile(style);
        assert_eq!(
            page.controls_tiles
                .iter()
                .chain(&page.apps_tiles)
                .filter(|id| *id == "vpn")
                .count(),
            1
        );
    }
    value = original.clone();
    for (key, bad) in [
        ("hidden_tiles", json!(["wifi", "wifi"])),
        ("tab_order", json!(["unknown"])),
        ("apps_tile_style", json!("unbounded")),
        ("shortcut_order", json!([0, 0, 1])),
        ("show_tile_labels", json!(42)),
    ] {
        value["cc_layout"]["profiles"]["one"][key] = bad;
        fs::write(&backup, value.to_string()).unwrap();
        assert!(preview_backup(&backup, &cfg).is_err(), "{key}");
        value = original.clone();
    }
    value["cc_layout"]["profiles"]["unrecognized"] = json!(CcProfile::default());
    fs::write(&backup, value.to_string()).unwrap();
    assert!(preview_backup(&backup, &cfg).is_err());

    // Pre-profile v2 layouts stored labels in config and only tile sizes by style.
    let mut old = json!(CcProfile::default());
    for field in [
        "show_tile_labels",
        "show_shortcut_labels",
        "shortcut_order",
        "shortcut_toggles",
    ] {
        old.as_object_mut().unwrap().remove(field);
    }
    old["style_tile_sizes"] = json!({"one":{"controls":"large","apps":"compact"}});
    old["controls_tiles"].as_array_mut().unwrap().swap(1, 2);
    old["hidden_tiles"] = json!(["dnd"]);
    old["shortcut_order"] = json!([1, 0]);
    old["shortcut_toggles"] = json!([1]);
    let legacy = json!({"app":"dynais","format_version":2,"cc_layout":old,
        "config":{"show_cc_tile_labels":false,"show_shortcut_labels":false}});
    fs::write(&backup, legacy.to_string()).unwrap();
    let imported = preview_backup(&backup, &cfg).unwrap();
    let layout = imported.cc_layout.as_ref().unwrap();
    assert_eq!(layout.tile_sizes("one"), ("large", "compact"));
    for style in STYLES {
        let profile = layout.profile(style);
        assert_eq!(profile.controls_tiles[1], "dnd");
        assert_eq!(profile.hidden_tiles, ["dnd"]);
        assert_eq!(profile.shortcut_order, [1, 0]);
        assert_eq!(profile.shortcut_toggles, [1]);
        assert!(!profile.show_tile_labels && !profile.show_shortcut_labels);
    }
    commit_approved(&imported).unwrap();
    assert_eq!(&load_cc_layout_for(&cfg), layout);
    update_cc_profile(&cfg, |p| p.hidden_tiles.clear()).unwrap();
    assert_eq!(
        load_cc_layout_for(&cfg).profile("one").hidden_tiles,
        ["dnd"]
    );
}

#[test]
fn classic_palette_and_navigation_stay_local() {
    let mut cfg = DynaisConfig {
        island_style: "classic".into(),
        ..DynaisConfig::default()
    };
    let defaults = cfg.clone();
    cfg.set_icon_navigation(true);
    assert!(cfg.icon_navigation());
    assert!(!cfg.navigation_for("one"));
    cfg.set_active_opacity(-1.0);
    assert_eq!(cfg.active_opacity(), 0.2);
    cfg.set_active_opacity(f64::NAN);
    assert_eq!(cfg.active_opacity(), 0.2);
    cfg.set_active_opacity(2.0);
    assert_eq!(cfg.active_opacity(), 1.0);
    cfg.set_palette(["#ffffff".into(), "#111111".into(), "#333333".into()]);
    cfg.reset_palette();
    assert_eq!(cfg.bg_color, defaults.bg_color);
    assert_eq!(cfg.accent_color, defaults.accent_color);
    assert_eq!(cfg.text_color, defaults.text_color);
    assert_eq!(cfg.active_opacity(), defaults.active_opacity());
}

#[test]
fn bidi_controls_are_rejected_in_shortcuts() {
    for c in ['\u{061c}', '\u{200e}', '\u{200f}', '\u{202e}', '\u{2066}'] {
        assert!(!dynais_core::config::valid_shortcut(
            "name",
            "icon",
            &format!("abc{c}def")
        ));
    }
    assert!(dynais_core::config::valid_shortcut(
        "الساعة",
        "clock",
        "clock"
    ));
}
