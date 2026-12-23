use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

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
    static CACHE: OnceLock<Mutex<std::collections::HashMap<String, Option<PathBuf>>>> =
        OnceLock::new();
    let mut cache = CACHE
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|mut e| {
            **e.get_mut() = Default::default();
            e.into_inner()
        });
    if let Some(path) = cache.get(bin_name) {
        return path.clone();
    }
    let path = locate_bin(bin_name);
    if cache.len() >= 1024 {
        cache.clear();
    }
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

    let home = home_dir();
    let user_data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    push_unique(user_data.join("applications"));
    push_unique(user_data.join("flatpak/exports/share/applications"));
    push_unique(home.join(".nix-profile/share/applications"));

    if let Some(xdg_dirs) = env::var_os("XDG_DATA_DIRS") {
        for d in env::split_paths(&xdg_dirs) {
            if d.is_absolute() {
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
    out.trim().to_owned()
}

struct DesktopCatalog {
    apps: Arc<[DesktopApp]>,
    downloads: PathBuf,
}

struct CachedCatalog {
    checked: Instant,
    language: String,
    directories: Vec<(PathBuf, Option<SystemTime>)>,
    catalog: Arc<DesktopCatalog>,
}

fn desktop_catalog(lang: &str) -> Arc<DesktopCatalog> {
    static CACHE: OnceLock<Mutex<Option<CachedCatalog>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|mut e| {
            **e.get_mut() = Default::default();
            e.into_inner()
        });
    if let Some(hit) = cache.as_ref() {
        if hit.language == lang && hit.checked.elapsed() < Duration::from_secs(2) {
            return Arc::clone(&hit.catalog);
        }
    }
    let mut directories: Vec<_> = desktop_app_dirs()
        .into_iter()
        .map(|dir| {
            let modified = dir.metadata().and_then(|m| m.modified()).ok();
            (dir, modified)
        })
        .collect();
    let user_dirs = crate::config::config_dir().with_file_name("user-dirs.dirs");
    directories.push((
        user_dirs.clone(),
        user_dirs.metadata().and_then(|m| m.modified()).ok(),
    ));
    if let Some(hit) = cache.as_mut() {
        if hit.language == lang && hit.directories == directories {
            hit.checked = Instant::now();
            return Arc::clone(&hit.catalog);
        }
    }
    let catalog = Arc::new(read_catalog(
        &directories[..directories.len() - 1],
        lang,
        &user_dirs,
    ));
    *cache = Some(CachedCatalog {
        language: lang.to_owned(),
        checked: Instant::now(),
        directories,
        catalog: Arc::clone(&catalog),
    });
    catalog
}

pub fn shared_desktop_apps(lang: &str) -> Arc<[DesktopApp]> {
    Arc::clone(&desktop_catalog(lang).apps)
}

pub fn scan_desktop_apps() -> Vec<DesktopApp> {
    shared_desktop_apps(&crate::config::load_config().language).to_vec()
}

fn downloads(home: &Path, text: &str) -> PathBuf {
    for line in text.lines() {
        let Some((key, raw)) = line.trim().split_once('=') else {
            continue;
        };
        if key.trim() != "XDG_DOWNLOAD_DIR" {
            continue;
        }
        let Some(words) = shlex::split(raw.trim()) else {
            continue;
        };
        let [path] = words.as_slice() else { continue };
        for var in ["$HOME/", "${HOME}/"] {
            if let Some(rel) = path.strip_prefix(var) {
                return home.join(rel.trim_start_matches('/'));
            }
        }
        if path == "$HOME" || path == "${HOME}" {
            return home.into();
        }
        if Path::new(path).is_absolute() {
            return path.into();
        }
    }
    home.join("Downloads")
}

type Labels = BTreeMap<String, String>;

fn desktop_files(root: &Path, dir: &Path, files: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if e.file_type().is_ok_and(|ft| ft.is_dir()) {
            desktop_files(root, &path, files);
        } else if path.extension().is_some_and(|s| s == "desktop") && path.is_file() {
            if let Some(rel) = path
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .and_then(|name| name.strip_suffix(".desktop"))
            {
                files.push((rel.replace('/', "-"), path));
            }
        }
    }
}

fn read_catalog(
    directories: &[(PathBuf, Option<SystemTime>)],
    lang: &str,
    user_dirs: &Path,
) -> DesktopCatalog {
    let mut apps = Vec::new();
    let mut ids = HashSet::new();
    let tr = crate::i18n::shared_translations(lang);
    let downloads = downloads(
        &home_dir(),
        &fs::read_to_string(user_dirs).unwrap_or_default(),
    );
    for (dir, _) in directories {
        let mut files = Vec::new();
        desktop_files(dir, dir, &mut files);
        files.sort();
        for (id, path) in files {
            // Reserve the ID before checking visibility. A Hidden entry is a tombstone.
            if !ids.insert(id.clone()) {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some(app) = parse_entry(id, &content, lang, &tr, &downloads) {
                apps.push(app);
            }
        }
    }
    apps.sort_by(|a, b| a.name_low.cmp(&b.name_low).then_with(|| a.id.cmp(&b.id)));
    DesktopCatalog {
        apps: apps.into(),
        downloads,
    }
}

fn parse_entry(
    id: String,
    content: &str,
    lang: &str,
    tr: &Labels,
    dl: &Path,
) -> Option<DesktopApp> {
    let mut main = HashMap::new();
    let mut actions = Vec::new();
    let mut section = None;
    for line in content.lines().map(str::trim) {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            section = if line == "[Desktop Entry]" {
                Some(&mut main)
            } else if line.starts_with("[Desktop Action ") {
                actions.push(HashMap::new());
                actions.last_mut()
            } else {
                None
            };
        } else if let (Some(fields), Some((k, v))) = (section.as_deref_mut(), line.split_once('='))
        {
            fields.entry(k.trim()).or_insert(v.trim());
        }
    }
    if ["Hidden", "NoDisplay"].iter().any(|key| {
        main.get(key)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }) || main.get("Type").is_some_and(|t| *t != "Application")
    {
        return None;
    }
    let locale = lang.split('.').next()?.replace('-', "_");
    let base = locale.split(['_', '@']).next()?;
    let local = |map: &HashMap<&str, &str>, key: &str| {
        map.get(format!("{key}[{locale}]").as_str())
            .or_else(|| map.get(format!("{key}[{base}]").as_str()))
            .or_else(|| map.get(key))
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    let name = local(&main, "Name");
    let cmd = strip_desktop_exec_placeholders(main.get("Exec")?);
    if name.is_empty() || cmd.is_empty() {
        return None;
    }
    let mut generic = local(&main, "GenericName");
    if generic.is_empty() {
        generic = local(&main, "Comment");
    }
    let keywords = local(&main, "Keywords").to_lowercase();
    let icon = main
        .get("Icon")
        .copied()
        .filter(|s| !s.is_empty())
        .unwrap_or("application-x-executable")
        .to_owned();
    let raw = actions
        .iter()
        .filter_map(|entry| {
            Some(AppAction {
                label: local(entry, "Name"),
                cmd: strip_desktop_exec_placeholders(entry.get("Exec")?),
            })
        })
        .collect::<Vec<_>>();
    let actions = context_actions(&name, &cmd, &icon, &raw, tr, dl);
    Some(DesktopApp {
        id,
        name_low: name.to_lowercase(),
        name,
        generic_low: generic.to_lowercase(),
        generic,
        actions,
        keywords,
        icon,
        cmd_low: cmd.to_lowercase(),
        cmd,
    })
}

// Preserve quoted path components when classifying search commands and shortcuts.
fn executable_index(words: &[String]) -> Option<usize> {
    let bin = |i: usize| Path::new(words.get(i)?).file_name()?.to_str();
    let mut i = 0;
    if bin(i)? == "env" {
        i += 1;
    }
    while let Some(word) = words.get(i) {
        if matches!(word.as_str(), "-u" | "--unset" | "-C" | "--chdir") {
            i += 2;
            continue;
        }
        if word.starts_with('-') || word.split_once('=').is_some_and(|(k, _)| !k.contains('/')) {
            i += 1;
            continue;
        }
        break;
    }
    words.get(i).map(|_| i)
}

pub fn executable_path(cmd: &str) -> Option<String> {
    let mut words = shlex::split(cmd)?;
    let i = executable_index(&words)?;
    Some(words.swap_remove(i))
}

pub fn application_id(cmd: &str) -> Option<String> {
    launch_prefix(cmd).map(|(id, _)| id)
}

// Identify the actual executable or Flatpak ID and preserve its launch prefix.
fn launch_prefix(cmd: &str) -> Option<(String, String)> {
    let words = shlex::split(cmd)?;
    let bin = |i: usize| Path::new(words.get(i)?).file_name()?.to_str();
    let mut i = executable_index(&words)?;
    if bin(i)? == "flatpak" {
        i += 1;
        while words.get(i)?.starts_with('-') {
            i += 1;
        }
        if words.get(i)? != "run" {
            return None;
        }
        i += 1;
        while let Some(flag) = words.get(i) {
            if !flag.starts_with('-') {
                break;
            }
            i += if matches!(
                flag.as_str(),
                "--command"
                    | "--branch"
                    | "--arch"
                    | "--env"
                    | "--filesystem"
                    | "--runtime"
                    | "--cwd"
                    | "--socket"
            ) {
                2
            } else {
                1
            };
        }
    }
    let id = bin(i)?.to_lowercase();
    Some((
        id,
        shlex::try_join(words[..=i].iter().map(String::as_str)).ok()?,
    ))
}

pub fn get_app_context_actions(name: &str, cmd: &str, icon: &str, lang: &str) -> Vec<AppAction> {
    let catalog = desktop_catalog(lang);
    let id = application_id(cmd).unwrap_or_default();
    if let Some(app) = catalog.apps.iter().find(|a| a.cmd == cmd).or_else(|| {
        catalog
            .apps
            .iter()
            .find(|a| a.id.eq_ignore_ascii_case(&id) || a.id.eq_ignore_ascii_case(icon))
    }) {
        if app.cmd == cmd {
            return app.actions.clone();
        }
        return context_actions(
            name,
            cmd,
            icon,
            &app.actions,
            &crate::i18n::shared_translations(lang),
            &catalog.downloads,
        );
    }
    context_actions(
        name,
        cmd,
        icon,
        &[],
        &crate::i18n::shared_translations(lang),
        &catalog.downloads,
    )
}

fn context_actions(
    name: &str,
    cmd: &str,
    icon: &str,
    raw: &[AppAction],
    tr: &Labels,
    dl_dir: &Path,
) -> Vec<AppAction> {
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

    let (id, prefix) = launch_prefix(cmd).unwrap_or_default();
    let first_tok = prefix.as_str();
    let low_all = format!("{id} {icon}").to_lowercase();

    if [
        "chrome", "chromium", "brave", "vivaldi", "opera", "msedge", "thorium",
    ]
    .iter()
    .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        add_act(&tr["new_tab"], &format!("{} about:newtab", first_tok));
        add_act(&tr["new_window"], &format!("{} --new-window", first_tok));
        add_act(&tr["new_incognito"], &format!("{} --incognito", first_tok));
    } else if ["firefox", "librewolf", "waterfox", "zen", "floorp"]
        .iter()
        .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        add_act(
            &tr["new_tab"],
            &format!("{} --new-tab about:newtab", first_tok),
        );
        add_act(&tr["new_window"], &format!("{} --new-window", first_tok));
        add_act(
            &tr["new_incognito"],
            &format!("{} --private-window", first_tok),
        );
    } else if ["dolphin", "nautilus", "thunar", "nemo", "pcmanfm", "caja"]
        .iter()
        .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        let home = home_dir();
        add_act(&tr["new_window"], first_tok);
        add_act(
            &tr["open_home"],
            &format!(
                "{} {}",
                first_tok,
                shlex::try_quote(&home.to_string_lossy()).unwrap_or_default()
            ),
        );
        if dl_dir.exists() {
            add_act(
                &tr["open_downloads"],
                &format!(
                    "{} {}",
                    first_tok,
                    shlex::try_quote(&dl_dir.to_string_lossy()).unwrap_or_default()
                ),
            );
        }
    } else if ["code", "codium", "antigravity"]
        .iter()
        .any(|b| low_all.contains(b))
        && !first_tok.is_empty()
    {
        add_act(&tr["new_window"], &format!("{} --new-window", first_tok));
    }

    for action in raw {
        add_act(&action.label, &action.cmd);
    }
    drop(add_act);
    if actions.is_empty() && !cmd.trim().is_empty() {
        actions.push(AppAction {
            label: tr["open_app"].replace("{app}", name),
            cmd: cmd.trim().to_string(),
        });
        actions.push(AppAction {
            label: tr["new_window"].clone(),
            cmd: cmd.trim().to_string(),
        });
    }

    actions.truncate(6);
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_id_masks_and_locale_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let sys = tmp.path().join("system");
        let user = tmp.path().join("user");
        fs::create_dir_all(sys.join("vendor")).unwrap();
        fs::create_dir(&user).unwrap();
        let content="[Desktop Entry]\nName=Browser\nName[tr]=Tarayıcı\nName[de]=Browser DE\nGenericName[de]=Web\nExec=app %U\n[Desktop Action edit]\nName=Edit\nName[de]=Bearbeiten\nExec=app --edit";
        for file in ["a", "b", "c", "vendor/d"] {
            fs::write(sys.join(format!("{file}.desktop")), content).unwrap();
        }
        fs::write(
            user.join("vendor-d.desktop"),
            "[Desktop Entry]\nHidden=true",
        )
        .unwrap();
        fs::write(user.join("b.desktop"), "[Desktop Entry]\nNoDisplay=true").unwrap();
        let dirs = [(user, None), (sys, None)];
        let apps = read_catalog(&dirs, "de_DE", tmp.path()).apps;
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(apps[0].name, "Browser DE");
        assert_eq!(apps[0].generic, "Web");
        assert_eq!(apps[0].actions[0].label, "Bearbeiten");
        assert_eq!(
            read_catalog(&dirs, "fr", tmp.path()).apps[0].name,
            "Browser"
        );
    }
    #[test]
    fn launchers_and_downloads_are_literal() {
        let cmd = r#"env FOO="X Y" /usr/bin/flatpak run --branch=stable --command firefox org.mozilla.firefox @@u %U @@"#;
        assert_eq!(
            executable_path(r#"env A="one two" "/path with spaces/app" -f"#).as_deref(),
            Some("/path with spaces/app")
        );
        assert_eq!(executable_path(cmd).as_deref(), Some("/usr/bin/flatpak"));
        assert_eq!(application_id(cmd).as_deref(), Some("org.mozilla.firefox"));
        let (id, prefix) = launch_prefix(cmd).unwrap();
        assert_eq!(id, "org.mozilla.firefox");
        assert_eq!(
            shlex::split(&prefix).unwrap(),
            [
                "env",
                "FOO=X Y",
                "/usr/bin/flatpak",
                "run",
                "--branch=stable",
                "--command",
                "firefox",
                "org.mozilla.firefox"
            ]
        );
        assert_eq!(
            launch_prefix(r#""/opt/App Dir/firefox" --name test"#)
                .unwrap()
                .0,
            "firefox"
        );
        let path = downloads(Path::new("/tmp/me"), r#"XDG_DOWNLOAD_DIR="$HOME/My Files""#);
        assert_eq!(path, Path::new("/tmp/me/My Files"));
        let actions = context_actions(
            "Firefox",
            cmd,
            "",
            &[],
            &crate::i18n::get_translations("de"),
            &path,
        );
        assert_eq!(actions[0].label, "Neuer Tab");
        assert!(actions[0]
            .cmd
            .ends_with("org.mozilla.firefox --new-tab about:newtab"));
    }
}
