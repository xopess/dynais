mod watch;
mod widgets;
use std::env;
use std::path::Path;
use std::process;

use dynais_core::config::{
    create_quick_backup, export_backup_to_file, load_config, load_shortcuts_raw, socket_path,
};
use dynais_core::updater::check_github_update;
use dynais_core::{APP_DISPLAY_VERSION, APP_VERSION};

fn send_cmd(line: &str) -> Result<String, String> {
    dynais_core::ipc::request(&socket_path(), line).map_err(|e| format!("DynaIS IPC: {e}"))
}

const USAGE:&str="dynais-ctl ping | toggle | restart | search [text] | open controls|calendar|tasks|apps|notifications|widgets
dynais-ctl notify <title> <message> | show volume|brightness|battery <value> [charging|discharging]
dynais-ctl progress-preview | dnd-glow [#RRGGBB [#RRGGBB]]
dynais-ctl backup [file] | check-update [owner/repo] | install-update | version
dynais-ctl watch -- <program> [args...]
dynais-ctl activity create --title TEXT [--subtitle TEXT] [--badge TEXT] [--progress PCT|none] [--ttl SECONDS] [--icon NAME] [--color #RRGGBB]
dynais-ctl activity update|finish ID [options] | remove ID | list
dynais-ctl widget help";

fn control_message(cmd: &str, args: &[String]) -> Option<String> {
    match cmd {
        "restart" if args.is_empty() => Some("RESTART".into()),
        "progress-preview" if args.is_empty() => Some("PROGRESS_PREVIEW".into()),
        "dnd-glow"
            if args.len() <= 2
                && args
                    .iter()
                    .all(|color| dynais_core::security::is_valid_hex_color(color)) =>
        {
            let mut line = String::from("DND_GLOW");
            for color in args {
                line.push('\t');
                line.push_str(color.trim());
            }
            Some(line)
        }
        _ => None,
    }
}

// The installer must outlive the daemon restart to verify health and roll back.
fn install_update() -> Result<String, String> {
    let cfg = load_config();
    if cfg.github_repo != dynais_core::DEFAULT_GITHUB_REPO {
        return Err("Only the official signed DynaIS release channel supports installation".into());
    }
    if option_env!("DYNAIS_RELEASE_KEY").is_none() {
        return Err(
            "No pinned release key. Use a trusted manual upgrade or the package manager.".into(),
        );
    }
    if send_cmd("VERSION")?.split_whitespace().next() != Some(APP_VERSION) {
        return Err("Daemon and dynais-ctl versions differ".into());
    }
    let release = check_github_update(&cfg.github_repo, APP_VERSION)?;
    if !release.has_update {
        return Ok(format!("{APP_DISPLAY_VERSION} is current"));
    }
    dynais_core::updater::installation_policy(&release)?;
    dynais_core::updater::install_github_update(&release, &cfg, &load_shortcuts_raw(), false)?;
    Ok(format!("Installed DynaIS {}", release.tag_name))
}

fn main() {
    let mut raw = env::args_os().skip(1);
    if raw.next().is_some_and(|s| s.eq_ignore_ascii_case("watch")) {
        let mut argv = raw.peekable();
        if argv.peek().is_some_and(|v| v == "--") { argv.next(); }
        if let Some(program) = argv.next() {
            watch::run(program, argv);
        }
        eprintln!("{USAGE}");
        process::exit(2);
    }
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|v| !dynais_core::ipc::field_ok(v)) {
        eprintln!("Geçersiz IPC alanı");
        process::exit(2);
    }
    if args.is_empty() {
        eprintln!("{USAGE}");
        process::exit(1);
    }

    let cmd = args[0].to_ascii_lowercase();
    match cmd.as_str() {
        "--help" | "-h" | "help" => println!("{USAGE}"),
        "activity" | "widget" => {
            let fields: Vec<_> = args[1..].iter().map(String::as_str).collect();
            if cmd == "widget" {
                if let Err(error) = widgets::run(&fields) {
                    eprintln!("{error}");
                    process::exit(1);
                }
                return;
            }
            let Some(line) = dynais_core::activity::command(&fields) else {
                eprintln!("Unknown activity or missing permission. {USAGE}");
                process::exit(2);
            };
            match send_cmd(&line) {
                Ok(reply) if fields == ["list"] || dynais_core::activity::valid_id(&reply) => println!("{reply}"),
                Ok(reply) if reply == "OK" => {}
                _ => {
                    eprintln!("Activity request failed. Check the daemon, activity ID and capacity.");
                    process::exit(1);
                }
            }
        }
        "install-update" if args.len() == 1 => match install_update() {
            Ok(message) => println!("{message}"),
            Err(error) => {
                eprintln!("{error}");
                process::exit(1);
            }
        },
        "restart" | "progress-preview" | "dnd-glow" => {
            let Some(line) = control_message(&cmd, &args[1..]) else {
                eprintln!("{USAGE}");
                process::exit(2);
            };
            match send_cmd(&line) {
                Ok(reply) if reply == "OK" => {}
                Ok(_) => {
                    eprintln!("Unexpected daemon response");
                    process::exit(1);
                }
                Err(error) => {
                    eprintln!("{error}");
                    process::exit(1);
                }
            }
        }
        "version" | "--version" | "-v" => {
            println!("dynais-ctl {}", APP_DISPLAY_VERSION);
        }
        "ping" => match send_cmd("PING") {
            Ok(resp) => println!("{}", resp),
            Err(e) => {
                eprintln!("{}", e);
                process::exit(1);
            }
        },
        "toggle" => {
            if let Err(e) = send_cmd("TOGGLE") {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
        "search" => {
            let q = if args.len() >= 2 {
                args[1..].join(" ")
            } else {
                String::new()
            };
            let msg = if q.is_empty() {
                "SEARCH".to_string()
            } else {
                format!("SEARCH\t{}", q)
            };
            if let Err(e) = send_cmd(&msg) {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
        "open" if args.len() >= 2 => {
            let tab = args[1].to_ascii_lowercase();
            if let Err(e) = send_cmd(&format!("OPEN_TAB\t{}", tab)) {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
        "notify" if args.len() >= 3 => {
            if let Err(e) = send_cmd(&format!("NOTIFY\t{}\t{}", args[1], args[2])) {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
        "show" if args.len() >= 3 => {
            let sub = args[1].to_ascii_lowercase();
            let res = match sub.as_str() {
                "volume" => send_cmd(&format!("VOLUME\t{}", args[2])),
                "brightness" => send_cmd(&format!("BRIGHTNESS\t{}", args[2])),
                "battery" => {
                    let st = if args.len() >= 4 {
                        args[3].as_str()
                    } else {
                        "charging"
                    };
                    send_cmd(&format!("BATTERY\t{}\t{}", args[2], st))
                }
                _ => Err(format!("Bilinmeyen alt komut: {}", sub)),
            };
            if let Err(e) = res {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
        "backup" => {
            let cfg = load_config();
            let sc = load_shortcuts_raw();
            let res = if args.len() >= 2 {
                export_backup_to_file(Path::new(&args[1]), &cfg, &sc)
            } else {
                create_quick_backup(&cfg, &sc, "cli")
            };
            match res {
                Ok(out) => println!("Yedek kaydedildi: {}", out.display()),
                Err(e) => {
                    eprintln!("Yedekleme hatası: {}", e);
                    process::exit(1);
                }
            }
        }
        "check-update" => {
            let slug = if args.len() >= 2 {
                args[1].as_str()
            } else {
                dynais_core::DEFAULT_GITHUB_REPO
            };
            match check_github_update(slug, APP_VERSION) {
                Ok(info) => {
                    if info.has_update {
                        println!(
                            "Yeni sürüm mevcut: {} (kurulu: v{})",
                            info.tag_name, APP_DISPLAY_VERSION
                        );
                    } else {
                        println!("Güncel: {}", APP_DISPLAY_VERSION);
                    }
                }
                Err(e) => {
                    eprintln!("Güncelleme denetimi hatası: {}", e);
                    process::exit(1);
                }
            }
        }
        _ => {
            eprintln!("Geçersiz komut veya eksik parametre. 'dynais-ctl' yazarak kullanımı görün.");
            process::exit(1);
        }
    }
}

#[test]
fn reject_protocol_separators() {
    for v in ["a\tb", "a\rb", "a\nb", "a\0b"] {
        assert!(!dynais_core::ipc::field_ok(v));
    }
}

#[test]
fn previews_validate_fields_and_arity() {
    assert_eq!(control_message("restart", &[]).as_deref(), Some("RESTART"));
    assert_eq!(
        control_message("progress-preview", &[]).as_deref(),
        Some("PROGRESS_PREVIEW")
    );
    assert_eq!(
        control_message("dnd-glow", &[]).as_deref(),
        Some("DND_GLOW")
    );
    assert_eq!(
        control_message("dnd-glow", &["#aBCd00".into(), "#000000".into()]).as_deref(),
        Some("DND_GLOW\t#aBCd00\t#000000")
    );
    for cmd in ["dnd-glow", "restart", "progress-preview", "install-update"] {
        assert!(control_message(cmd, &["bad".into()]).is_none());
    }
}
