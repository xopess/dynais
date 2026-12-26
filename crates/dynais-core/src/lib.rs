pub mod activity;
pub mod ipc;
pub mod boundary;
pub mod calendar;
pub mod config;
pub mod convert;
pub mod desktop;
pub mod fonts;
pub mod hardware;
pub mod i18n;
pub mod math;
pub mod palette;
pub mod security;
pub mod lyrics;
pub mod updater;
pub mod widgets;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Human-facing release label. IPC, backups and update checks use SemVer.
pub const APP_DISPLAY_VERSION: &str = "DynaIS Horizon Beta 1";
pub const DEFAULT_GITHUB_REPO: &str = "xopess/dynais";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_math_evaluator() {
        assert_eq!(math::safe_eval_math("12 + 34 * 2"), Some(80.0));
        assert_eq!(math::safe_eval_math("(100 - 25) / 3"), Some(25.0));
        assert_eq!(math::safe_eval_math("-5 + 12.5"), Some(7.5));
        assert_eq!(math::safe_eval_math("17 % 5"), Some(2.0));
        assert_eq!(math::safe_eval_math("10 / 0"), None);
        assert_eq!(math::safe_eval_math("2 ** 64"), None);
        assert_eq!(math::safe_eval_math("42"), None);
        assert_eq!(math::format_math_value(80.0), "80");
        assert_eq!(math::format_math_value(7.25), "7.25");
    }

    #[test]
    fn test_calendar_formatting_and_grid() {
        assert_eq!(calendar::format_cal_time_input("1230"), "12:30");
        assert_eq!(calendar::format_cal_time_input("9"), "09:00");
        assert_eq!(calendar::format_cal_time_input("945"), "09:45");
        assert_eq!(calendar::format_cal_time_input("2999"), "23:59");
        assert_eq!(calendar::format_cal_time_input(""), "");

        let evs = vec![calendar::CalendarEvent {
            id: 1,
            date: "2026-11-29".into(),
            time: "14:30".into(),
            title: "Rust Port".into(),
            done: false,
            remind_before_min: 15,
            reminded: false,
            schedule: Default::default(),
        }];
        let days = calendar::build_cal_days(2026, 11, "2026-11-29", &evs);
        assert_eq!(days.len(), 42);
        let sel = days
            .iter()
            .find(|d| d.get("dateStr").and_then(|v| v.as_str()) == Some("2026-11-29"))
            .expect("Selected date must be in 42-day grid");
        assert_eq!(sel.get("isSelected").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(sel.get("eventCount").and_then(|v| v.as_i64()), Some(1));
    }

    #[test]
    fn test_40_languages_i18n() {
        assert_eq!(i18n::LANGUAGES.len(), 40);
        for &(code, _) in i18n::LANGUAGES {
            let map = i18n::get_translations(code);
            assert!(map.contains_key("task_manager"));
            assert!(map.contains_key("win_title"));
            assert!(map.contains_key("cal_title"));
        }
    }

    #[test]
    fn test_security_and_semver() {
        assert!(!security::is_safe_public_http_url("http://127.0.0.1:8080/a.png"));
        assert!(!security::is_safe_public_http_url("http://localhost/a.png"));
        assert!(!security::is_safe_public_http_url("file:///etc/passwd"));
        assert!(security::is_trusted_github_https_url(
            "https://api.github.com/repos/xopess/dynais/releases/latest"
        ));
        assert!(!security::is_trusted_github_https_url(
            "http://api.github.com/repos/xopess/dynais"
        ));
        assert!(!security::is_trusted_github_https_url("https://evil.example.com/x"));
        assert!(updater::parse_semver("v2.2.0") > updater::parse_semver("2.1.0"));
    }

    #[test]
    fn test_legacy_media_effects_are_migrated() {
        for (stored, expected) in [
            ("prism", "aurora"),
            ("ripple", "orbit"),
            ("pulse", "spectrum"),
            ("wave", "wave"),
            ("none", "none"),
        ] {
            assert_eq!(config::normalize_media_effect(stored), Some(expected));
            let backup_config = serde_json::json!({"media_effect": stored});
            assert_eq!(
                config::validate_and_sanitize_config(&backup_config).media_effect,
                expected
            );
        }
    }

    #[test]
    fn test_backup_export_and_import_validation() {
        let tmp = std::env::temp_dir().join(format!("dynais_rust_test_bkp_{}.json", std::process::id()));
        let cfg = config::DynaisConfig {
            scale_pct: 115, default_cc_tab: "tasks".into(), ..Default::default()
        };
        let sc = config::default_shortcuts();
        config::export_backup_to_file(&tmp, &cfg, &sc).expect("export backup");
        let current = config::DynaisConfig {
            auto_update: false,
            github_repo: "local/test".into(),
            ..Default::default()
        };
        let preview = config::preview_backup(&tmp, &current).expect("import backup");
        let loaded_cfg = preview.cfg;
        let loaded_sc = preview.shortcuts.unwrap();
        assert!(!loaded_cfg.auto_update);
        assert_eq!(loaded_cfg.github_repo, "local/test");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(loaded_cfg.scale_pct, 115);
        assert_eq!(loaded_cfg.default_cc_tab, "tasks");
        assert!(!loaded_sc.is_empty());
    }
}
