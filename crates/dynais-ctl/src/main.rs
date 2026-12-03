use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process;
use std::time::Duration;

use dynais_core::config::{
    create_quick_backup, export_backup_to_file, load_config, load_shortcuts_raw, socket_path,
};
use dynais_core::updater::check_github_update;
use dynais_core::APP_VERSION;

fn send_cmd(line: &str) -> Result<String, String> {
    let clean: String = line.chars().filter(|&c| c != '\r' && c != '\n').collect();
    let sock = socket_path();
    let mut stream = UnixStream::connect(&sock)
        .map_err(|e| format!("DynaIS soketine bağlanılamadı ({}): {}", sock.display(), e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream
        .write_all(format!("{}\n", clean).as_bytes())
        .map_err(|e| e.to_string())?;
    let mut buf = [0u8; 1024];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&buf[..n]).trim().to_string())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        println!("Kullanım: dynais-ctl [ping | toggle | search [metin] | open controls|calendar|tasks|apps|notifications | notify <başlık> <mesaj> | show volume|brightness|battery <değer> | backup [dosya] | check-update [owner/repo] | version]");
        process::exit(1);
    }

    let cmd = args[0].to_ascii_lowercase();
    match cmd.as_str() {
        "version" | "--version" | "-v" => {
            println!("dynais-ctl v{}", APP_VERSION);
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
            let q = if args.len() >= 2 { args[1..].join(" ") } else { String::new() };
            let msg = if q.is_empty() { "SEARCH".to_string() } else { format!("SEARCH\t{}", q) };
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
                            info.tag_name, APP_VERSION
                        );
                    } else {
                        println!("Güncel: v{}", APP_VERSION);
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
