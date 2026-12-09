use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::config::home_dir;

pub const CMD_ICON_FALLBACKS: &[(&str, &str)] = &[
    ("google-chrome", "google-chrome"),
    ("chromium", "google-chrome"),
    ("chrome", "google-chrome"),
    ("firefox", "firefox"),
    ("brave", "brave-browser"),
    ("dolphin", "system-file-manager"),
    ("nautilus", "system-file-manager"),
    ("thunar", "system-file-manager"),
    ("nemo", "system-file-manager"),
    ("konsole", "utilities-terminal"),
    ("alacritty", "Alacritty"),
    ("kitty", "kitty"),
    ("foot", "foot"),
    ("discord", "discord"),
    ("steam", "steam"),
    ("code", "code"),
    ("spotify", "spotify-client"),
    ("vlc", "vlc"),
    ("mpv", "mpv"),
    ("elisa", "elisa"),
    ("systemsettings", "preferences-system"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub name_low: String,
    pub generic: String,
    #[serde(default)]
    pub generic_low: String,
    #[serde(default)]
    pub actions: Vec<AppAction>,
    pub keywords: String,
    pub icon: String,
    pub cmd: String,
    pub cmd_low: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppAction {
    pub label: String,
    pub cmd: String,
}

pub fn which_bin(bin_name: &str) -> Option<PathBuf> {
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Option<PathBuf>>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Mutex::default).lock().unwrap();
    if let Some(path) = cache.get(bin_name) { return path.clone(); }
    let path = locate_bin(bin_name);
    if cache.len() >= 1024 { cache.clear(); }
    cache.insert(bin_name.to_owned(), path.clone());
    path
}

fn locate_bin(bin_name: &str) -> Option<PathBuf> {
    if bin_name.is_empty() {
        return None;
    }
    if bin_name.contains('/') {
        let p = PathBuf::from(bin_name);
        if is_executable_file(&p) {
            return Some(p);
        }
        return None;
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let cand = dir.join(bin_name);
            if is_executable_file(&cand) {
                return Some(cand);
            }
        }
    }
    // Also check /usr/sbin and /sbin (Debian/Void/openSUSE often place rfkill there for unprivileged PATH)
    for extra in ["/usr/sbin", "/sbin", "/usr/local/bin", "/usr/bin"] {
        let cand = Path::new(extra).join(bin_name);
        if is_executable_file(&cand) {
            return Some(cand);
        }
    }
    None
}

fn is_executable_file(p: &Path) -> bool {
    if let Ok(meta) = fs::metadata(p) {
        meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
    } else {
        false
    }
}

/// Returns all standard XDG + Flatpak + Snap + NixOS/Guix `.desktop` directories across all Linux distros.
pub fn desktop_app_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let mut push_unique = |p: PathBuf| {
        if p.is_dir() && seen.insert(p.clone()) {
            dirs.push(p);
        }
    };

    if let Some(xdg_data_home) = env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg_data_home);
        if !p.as_os_str().is_empty() {
            push_unique(p.join("applications"));
        }
    }
    let home = home_dir();
    push_unique(home.join(".local/share/applications"));
    push_unique(home.join(".local/share/flatpak/exports/share/applications"));
    push_unique(home.join(".nix-profile/share/applications"));

    if let Some(xdg_dirs) = env::var_os("XDG_DATA_DIRS") {
        for d in env::split_paths(&xdg_dirs) {
            if !d.as_os_str().is_empty() {
                push_unique(d.join("applications"));
            }
        }
    }

    for sys_dir in [
        "/usr/local/share/applications",
        "/usr/share/applications",
        "/var/lib/flatpak/exports/share/applications",
        "/var/lib/snapd/desktop/applications",
        "/run/current-system/sw/share/applications",
    ] {
        push_unique(PathBuf::from(sys_dir));
    }

    dirs
}

pub fn strip_desktop_exec_placeholders(exec_raw: &str) -> String {
    let mut out = String::with_capacity(exec_raw.len());
    let mut chars = exec_raw.trim().chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            if let Some(&nxt) = chars.peek() {
                if matches!(
                    nxt,
                    'f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'i' | 'c' | 'k' | 'v' | 'm'
                ) {
                    chars.next();
                    continue;
                } else if nxt == '%' {
                    chars.next();
                    out.push('%');
                    continue;
                }
            }
        }
        out.push(ch);
    }
    // Collapse trailing/double spaces cleanly
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct DesktopCatalog {
    apps: Arc<[DesktopApp]>,
    file_actions: Vec<(String, Vec<AppAction>)>,
}

struct CachedCatalog {
    checked: Instant,
    directories: Vec<(PathBuf, Option<SystemTime>)>,
    catalog: Arc<DesktopCatalog>,
}

fn desktop_catalog() -> Arc<DesktopCatalog> {
    static CACHE: OnceLock<Mutex<Option<CachedCatalog>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Mutex::default).lock().unwrap();
    if let Some(hit) = cache.as_ref() {
        if hit.checked.elapsed() < Duration::from_secs(2) { return Arc::clone(&hit.catalog); }
    }
    let directories: Vec<_> = desktop_app_dirs().into_iter().map(|dir| {
        let modified = dir.metadata().and_then(|m| m.modified()).ok();
        (dir, modified)
    }).collect();
    if let Some(hit) = cache.as_mut() {
        if hit.directories == directories {
            hit.checked = Instant::now();
            return Arc::clone(&hit.catalog);
        }
    }
    let catalog = Arc::new(read_catalog(&directories));
    *cache = Some(CachedCatalog { checked: Instant::now(), directories, catalog: Arc::clone(&catalog) });
    catalog
}

pub fn shared_desktop_apps() -> Arc<[DesktopApp]> {
    Arc::clone(&desktop_catalog().apps)
}

pub fn scan_desktop_apps() -> Vec<DesktopApp> {
    shared_desktop_apps().to_vec()
}

fn read_catalog(directories: &[(PathBuf, Option<SystemTime>)]) -> DesktopCatalog {
    let mut file_actions = Vec::new();
    let mut apps = Vec::new();
    let mut seen_names = HashSet::new();

    for (dir, _) in directories {
        let Ok(rd) = fs::read_dir(dir) else { continue };
        let mut entries: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("desktop"))
            .collect();
        entries.sort();

        for path in entries {
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let (app, raw_actions) = parse_main_desktop_entry(&path, &content);
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            file_actions.push((stem, raw_actions));
            let Some(app) = app else {
                continue;
            };
            if seen_names.insert(app.name_low.clone()) {
                apps.push(app);
            }
        }
    }

    apps.sort_by(|a, b| a.name_low.cmp(&b.name_low));
    DesktopCatalog { apps: Arc::from(apps), file_actions }
}

fn parse_main_desktop_entry(path: &Path, content: &str) -> (Option<DesktopApp>, Vec<AppAction>) {
    let mut raw_actions = Vec::new();
    let mut in_action = false;
    let mut action_tr = String::new();
    let mut action_en = String::new();
    let mut action_cmd = String::new();
    let flush = |out: &mut Vec<AppAction>, tr: &mut String, en: &mut String, cmd: &mut String| {
        let label = if tr.is_empty() { &*en } else { &*tr };
        if !label.is_empty() && !cmd.is_empty() {
            let label = match label.to_lowercase().as_str() {
                "yeni gizli pencere" => "Yeni Gizli Pencere Aç",
                "yeni pencere" => "Yeni Pencere Aç",
                _ => label,
            };
            out.push(AppAction { label: label.to_string(), cmd: std::mem::take(cmd) });
        }
        tr.clear();
        en.clear();
        cmd.clear();
    };
    let mut in_main = false;
    let mut no_display = false;
    let mut hidden = false;
    let mut name_tr = String::new();
    let mut name_def = String::new();
    let mut generic_tr = String::new();
    let mut generic_def = String::new();
    let mut exec_val = String::new();
    let mut icon_val = String::new();
    let mut keywords = String::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if in_action { flush(&mut raw_actions, &mut action_tr, &mut action_en, &mut action_cmd); }
            in_main = line == "[Desktop Entry]";
            in_action = line.starts_with("[Desktop Action ");
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if in_action {
            match k {
                "Name[tr]" => action_tr = v.into(),
                "Name" => action_en = v.into(),
                "Exec" => action_cmd = strip_desktop_exec_placeholders(v),
                _ => {}
            }
        }
        if !in_main { continue; }
        match k {
            "NoDisplay" if v.eq_ignore_ascii_case("true") => no_display = true,
            "Hidden" if v.eq_ignore_ascii_case("true") => hidden = true,
            "Name[tr]" if name_tr.is_empty() => name_tr = v.to_string(),
            "Name" if name_def.is_empty() => name_def = v.to_string(),
            "GenericName[tr]" | "Comment[tr]" if generic_tr.is_empty() => {
                generic_tr = v.to_string()
            }
            "GenericName" | "Comment" if generic_def.is_empty() => generic_def = v.to_string(),
            "Exec" if exec_val.is_empty() => exec_val = strip_desktop_exec_placeholders(v),
            "Icon" if icon_val.is_empty() => icon_val = v.to_string(),
            "Keywords" if keywords.is_empty() => keywords = v.to_lowercase(),
            _ => {}
        }
    }

    if in_action { flush(&mut raw_actions, &mut action_tr, &mut action_en, &mut action_cmd); }
    if no_display || hidden {
        return (None, raw_actions);
    }
    let name = if !name_tr.is_empty() {
        name_tr
    } else {
        name_def
    };
    if name.is_empty() || exec_val.is_empty() {
        return (None, raw_actions);
    }
    let generic = if !generic_tr.is_empty() {
        generic_tr
    } else {
        generic_def
    };
    let icon = if icon_val.is_empty() {
        "application-x-executable".to_string()
    } else {
        icon_val
    };
    let id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let actions = context_actions(&name, &exec_val, &icon, &raw_actions);
    (Some(DesktopApp {
        id,
        name_low: name.to_lowercase(),
        name,
        generic_low: generic.to_lowercase(),
        generic,
        actions,
        keywords,
        icon,
        cmd_low: exec_val.to_lowercase(),
        cmd: exec_val,
    }), raw_actions)
}

pub fn get_app_context_actions(name: &str, cmd: &str, icon: &str) -> Vec<AppAction> {
    let catalog = desktop_catalog();
    let first_tok = cmd.split_whitespace().next().unwrap_or("");
    let base_bin = Path::new(first_tok)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let icon_low = icon.to_lowercase();
    let raw = catalog.file_actions.iter().find(|(stem, _)| {
        !base_bin.is_empty() && (base_bin == *stem || stem.contains(&base_bin) || icon_low == *stem)
    });
    context_actions(name, cmd, icon, raw.map_or(&[], |(_, actions)| actions.as_slice()))
}

fn context_actions(name: &str, cmd: &str, icon: &str, raw: &[AppAction]) -> Vec<AppAction> {
    let mut actions = Vec::new();
    let mut seen = HashSet::new();
    let mut add_act = |label: &str, exec_cmd: &str| {
        let lbl = label.trim();
        let ex = exec_cmd.trim();
        if lbl.is_empty() || ex.is_empty() {
            return;
        }
        if seen.insert(lbl.to_lowercase()) {
            actions.push(AppAction {
                label: lbl.to_string(),
                cmd: ex.to_string(),
            });
        }
    };

    let first_tok = cmd.split_whitespace().next().unwrap_or("");
    let low_all = format!("{} {} {}", name, cmd, icon).to_lowercase();

    if [
        "chrome", "chromium", "brave", "vivaldi", "opera", "msedge", "thorium",
    ]
    .iter()
    .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        add_act("Yeni Sekme Aç", &format!("{} about:newtab", first_tok));
        add_act("Yeni Pencere Aç", &format!("{} --new-window", first_tok));
        add_act("Yeni Gizli Pencere Aç", &format!("{} --incognito", first_tok));
    } else if ["firefox", "librewolf", "waterfox", "zen", "floorp"]
        .iter()
        .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        add_act(
            "Yeni Sekme Aç",
            &format!("{} --new-tab about:newtab", first_tok),
        );
        add_act("Yeni Pencere Aç", &format!("{} --new-window", first_tok));
        add_act(
            "Yeni Gizli Pencere Aç",
            &format!("{} --private-window", first_tok),
        );
    } else if ["dolphin", "nautilus", "thunar", "nemo", "pcmanfm", "caja"]
        .iter()
        .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        let home = home_dir();
        let mut dl_dir = home.join("İndirilenler");
        if !dl_dir.exists() {
            dl_dir = home.join("Downloads");
        }
        add_act("Yeni Pencere Aç", first_tok);
        add_act(
            "Ev Klasörünü Aç",
            &format!("{} '{}'", first_tok, home.display()),
        );
        if dl_dir.exists() {
            add_act(
                "İndirilenleri Aç",
                &format!("{} '{}'", first_tok, dl_dir.display()),
            );
        }
    } else if ["code", "codium", "antigravity"]
        .iter()
        .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        add_act("Yeni Pencere Aç", &format!("{} --new-window", first_tok));
    }

    for action in raw { add_act(&action.label, &action.cmd); }
    drop(add_act);
    if actions.is_empty() && !cmd.trim().is_empty() {
        actions.push(AppAction {
            label: format!("{} Aç", name),
            cmd: cmd.trim().to_string(),
        });
        actions.push(AppAction {
            label: "Yeni Pencere Aç".to_string(),
            cmd: cmd.trim().to_string(),
        });
    }

    actions.truncate(6);
    actions
}
