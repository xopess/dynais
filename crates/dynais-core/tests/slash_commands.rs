use dynais_core::{config::*, palette::*};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt};

#[test]
fn only_locally_approved_commands_can_be_restored() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_CONFIG_HOME", dir.path());
    let f = dir.path().join("v2.json");
    let entry = SlashCommand {
        name: "local-1".into(),
        icon: "⭐".into(),
        description: "Çalış #1".into(),
        command: r#"printf '%s' "a#b=\"\\c""#.into(),
        confirm: false,
    };
    let local = DynaisConfig {
        slash_commands: vec![entry.clone()],
        ..Default::default()
    };
    save_config(&local).unwrap();
    assert_eq!(load_config().slash_commands, local.slash_commands);
    assert_eq!(
        fs::metadata(config_toml_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let mut remote = local.clone();
    remote.slash_commands[0].command = "other-script".into();
    remote.confirm_power_commands = false;
    export_backup_to_file(&f, &remote, &[]).unwrap();
    let preview = preview_backup(&f, &local).unwrap();
    let mut expected = remote.slash_commands[0].clone();
    expected.confirm = true;
    assert_eq!(preview.pending_commands.as_deref(), Some(&[expected][..]));
    assert!(!serde_json::to_string(&preview)
        .unwrap()
        .contains("other-script"));
    assert!(preview.cfg.confirm_power_commands);
    assert_eq!(preview.cfg.slash_commands, local.slash_commands);
    assert_eq!(
        import_backup_from_file(&f).unwrap().0.slash_commands,
        local.slash_commands
    );
    commit_approved(&preview).unwrap();
    assert_eq!(load_config().slash_commands, local.slash_commands);
    let mut backup: serde_json::Value = serde_json::from_slice(&fs::read(&f).unwrap()).unwrap();
    for invalid in [json!([entry, entry]), json!("[]"), json!([{"name":"foo"}])] {
        backup["config"]["slash_commands"] = invalid;
        fs::write(&f, backup.to_string()).unwrap();
        assert!(preview_backup(&f, &local).is_err());
    }
    backup["format_version"] = json!(1);
    backup["config"]["slash_commands"] = json!(remote.slash_commands);
    fs::write(&f, backup.to_string()).unwrap();
    let old = preview_backup(&f, &local).unwrap();
    assert!(old.pending_commands.is_none());
    assert_eq!(old.cfg.slash_commands, local.slash_commands);
    for name in ["shutdown", "bt", "X", "a b", "/", "1", ""] {
        assert!(!SlashCommand {
            name: name.into(),
            ..entry.clone()
        }
        .valid());
    }
    for command in ["", " \t", "foo\nbar", "foo\u{202e}"] {
        assert!(!SlashCommand {
            command: command.into(),
            ..entry.clone()
        }
        .valid());
    }
}
