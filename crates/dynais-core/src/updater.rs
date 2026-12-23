use crate::config::{
    bin_dir, create_quick_backup, load_config, socket_path, DynaisConfig, Shortcut,
};
use crate::security::{self, is_valid_repo_slug, Purpose};
use crate::{ipc, APP_VERSION, DEFAULT_GITHUB_REPO};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const BINARIES: [&str; 3] = ["dynais", "dynais-settings", "dynais-ctl"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub repo: String,
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub tag_name: String,
    pub body: String,
    pub assets: Vec<ReleaseAsset>,
}

pub fn parse_semver(ver_str: &str) -> (u32, u32, u32) {
    let clean = ver_str.trim().trim_start_matches(['v', 'V']);
    let mut nums = [0u32; 3];
    let mut idx = 0usize;
    for part in clean.split(|c: char| !c.is_ascii_digit()) {
        if !part.is_empty() && idx < 3 {
            nums[idx] = part.parse().unwrap_or(0);
            idx += 1;
        }
    }
    (nums[0], nums[1], nums[2])
}

fn github_https_get(url: &str, secs: u64, limit: usize) -> Result<Vec<u8>, String> {
    security::fetch(url, Purpose::Github, Duration::from_secs(secs), limit)
}

pub fn check_github_update(repo_slug: &str, current_version: &str) -> Result<ReleaseInfo, String> {
    let mut slug = if repo_slug.trim().is_empty() {
        DEFAULT_GITHUB_REPO.to_string()
    } else {
        repo_slug.trim().trim_matches('/').to_string()
    };
    if let Some(rest) = slug.strip_prefix("https://github.com/") {
        slug = rest.trim_matches('/').to_string();
    }
    if let Some(rest) = slug.strip_suffix(".git") {
        slug = rest.to_string();
    }
    if !is_valid_repo_slug(&slug) {
        return Err("Invalid GitHub repository format (expected owner/repo)".to_string());
    }

    let api_url = format!("https://api.github.com/repos/{}/releases/latest", slug);
    let raw = github_https_get(&api_url, 8, 2 * 1024 * 1024)?;
    let rel: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;

    let tag_name = rel
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if tag_name.is_empty() {
        return Err("No release tag found on GitHub".to_string());
    }

    let has_update = version(&tag_name)? > version(current_version)?;
    let mut assets = Vec::new();
    if let Some(arr) = rel.get("assets").and_then(|v| v.as_array()) {
        for a in arr {
            if let (Some(name), Some(url)) = (
                a.get("name").and_then(|v| v.as_str()),
                a.get("browser_download_url").and_then(|v| v.as_str()),
            ) {
                assets.push(ReleaseAsset {
                    name: name.to_string(),
                    url: url.to_string(),
                    size: a.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
                });
            }
        }
    }

    Ok(ReleaseInfo {
        repo: slug,
        has_update,
        current_version: current_version.to_string(),
        latest_version: tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag_name,
        body: rel
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        assets,
    })
}

const UNSIGNED:&str="Bu sürüm imzasız. Güvenliğiniz için kurulum durduruldu. İmzalı bir sürüm seçin. / Unsigned release. Installation blocked.";
const NO_KEY:&str="Bu derlemede güvenilir yayın anahtarı yok. Paket yöneticinizi veya doğrulanmış kurulum dosyasını kullanın. / No pinned release key.";
const MAX: u64 = 45 * 1024 * 1024;
fn version(v: &str) -> Result<semver::Version, String> {
    semver::Version::parse(v.strip_prefix('v').unwrap_or(v))
        .map_err(|_| "Invalid release version".into())
}
pub fn target() -> String {
    let libc = if cfg!(target_env = "gnu") {
        "gnu"
    } else if cfg!(target_env = "musl") {
        "musl"
    } else {
        "unknown"
    };
    format!("{}-unknown-linux-{libc}", std::env::consts::ARCH)
}
fn asset<'a>(r: &'a ReleaseInfo, name: &str) -> Result<&'a ReleaseAsset, String> {
    let mut found = r.assets.iter().filter(|a| a.name == name);
    let first = found
        .next()
        .ok_or_else(|| format!("Missing release asset {name}"))?;
    if found.next().is_some() {
        return Err("Duplicate release asset".into());
    }
    Ok(first)
}
fn names() -> (String, String) {
    let m = format!("dynais-{}.json", target());
    (m.clone(), format!("{m}.sig"))
}
pub fn installation_policy(r: &ReleaseInfo) -> Result<(), String> {
    let (m, s) = names();
    if !r.assets.iter().any(|a| a.name.ends_with(".json.sig")) {
        return Err(UNSIGNED.into());
    }
    if asset(r, &m).is_err() || asset(r, &s).is_err() {
        return Err(format!(
            "Uyumlu imzalı paket bulunamadı / No signed package for {}",
            target()
        ));
    }
    if r.repo != DEFAULT_GITHUB_REPO || !is_valid_repo_slug(&r.repo) {
        return Err("Untrusted release repository".into());
    }
    if option_env!("DYNAIS_RELEASE_KEY").is_none() {
        return Err(NO_KEY.into());
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    repo: String,
    version: String,
    target: String,
    files: [Entry; 3],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    size: u64,
    sha256: String,
}

fn verify_manifest(raw: &[u8], sig: &[u8], key: &[u8], tag: &str) -> Result<Manifest, String> {
    use ring::signature::{UnparsedPublicKey, ED25519};
    UnparsedPublicKey::new(&ED25519, key)
        .verify(raw, sig)
        .map_err(|_| "Geçersiz güncelleme imzası / Invalid release signature")?;
    let m: Manifest = serde_json::from_slice(raw).map_err(|_| "Invalid release manifest")?;
    let ver = version(&m.version)?;
    if m.repo != DEFAULT_GITHUB_REPO
        || m.version != tag
        || ver.cmp_precedence(&version(APP_VERSION)?).is_le()
        || !ver.pre.is_empty()
        || !ver.build.is_empty()
        || m.target != target()
        || m.target.ends_with("unknown")
        || !matches!(std::env::consts::ARCH, "x86_64" | "aarch64")
    {
        return Err("Release metadata mismatch".into());
    }
    for (f, expected) in m.files.iter().zip(BINARIES) {
        if f.name != expected
            || f.size == 0
            || f.size > MAX
            || f.sha256.len() != 64
            || !f.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Invalid asset metadata".into());
        }
    }
    Ok(m)
}
fn key_bytes(hex: &str) -> Result<[u8; 32], String> {
    let mut key = [0; 32];
    if !hex.is_ascii() || hex.len() != 64 {
        return Err(NO_KEY.into());
    }
    for (i, b) in key.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| NO_KEY)?;
    }
    Ok(key)
}
fn io_err(e: std::io::Error) -> String {
    e.to_string()
}
fn store(r: impl Read, entry: &Entry, dir: &Path) -> Result<(), String> {
    let f = dir.join(&entry.name);
    let mut out = fs::File::create_new(&f).map_err(io_err)?;
    let mut input = r.take(entry.size + 1);
    let mut digest = Sha256::new();
    let mut buf = [0; 32768];
    let mut size = 0;
    loop {
        let n = input.read(&mut buf).map_err(io_err)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        digest.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(io_err)?;
    }
    if size != entry.size || format!("{:x}", digest.finalize()) != entry.sha256 {
        return Err("Release size or SHA-256 mismatch".into());
    }
    out.set_permissions(fs::Permissions::from_mode(0o755))
        .map_err(io_err)?;
    out.sync_all().map_err(io_err)?;
    drop(out);
    check_elf(&f)
}
fn check_elf(p: &Path) -> Result<(), String> {
    let mut header = [0u8; 4096];
    let n = fs::File::open(p)
        .map_err(io_err)?
        .read(&mut header)
        .map_err(io_err)?;
    let machine = if cfg!(target_arch = "x86_64") {
        62
    } else {
        183
    };
    let loader = if cfg!(target_env = "musl") {
        b"ld-musl-".as_slice()
    } else {
        b"ld-linux-".as_slice()
    };
    if n < 64
        || !header.starts_with(b"\x7fELF\x02\x01")
        || u16::from_le_bytes([header[18], header[19]]) != machine
        || !header[..n].windows(loader.len()).any(|s| s == loader)
    {
        return Err("Incompatible ELF machine or libc".into());
    }
    Ok(())
}
fn sync_dir(p: &Path) -> std::io::Result<()> {
    fs::File::open(p)?.sync_all()
}
fn switch_link(dest: &Path, target: &Path) -> std::io::Result<()> {
    let dir = dest.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let tmp = tempfile::tempdir_in(dir)?;
    let link = tmp.path().join("link");
    symlink(target, &link)?;
    fs::rename(link, dest)?;
    sync_dir(dir)
}
// Convert regular user-installed files to stable launch paths. During first
// migration both forms resolve to the original bytes, including after a crash.
fn bootstrap(bin: &Path, root: &Path) -> std::io::Result<PathBuf> {
    let current = root.join("current");
    if !current.exists() {
        let old = tempfile::Builder::new()
            .prefix("previous-")
            .tempdir_in(root)?;
        for name in BINARIES {
            fs::copy(bin.join(name), old.path().join(name))?;
            fs::File::open(old.path().join(name))?.sync_all()?;
        }
        sync_dir(old.path())?;
        switch_link(&current, &old.keep())?;
    }
    let previous = current.canonicalize()?;
    if previous.parent() != Some(root) {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    for name in BINARIES {
        let dest = bin.join(name);
        if fs::read_link(&dest).ok().as_deref() != Some(&current.join(name)) {
            if fs::metadata(&dest)?.len() != fs::metadata(previous.join(name))?.len()
                || fs::read(&dest)? != fs::read(previous.join(name))?
            {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            switch_link(&dest, &current.join(name))?;
        }
    }
    Ok(previous)
}
fn healthy(expected: &str, old: &str) -> bool {
    let until = Instant::now() + Duration::from_secs(12);
    while Instant::now() < until {
        if let Ok(reply) = ipc::request(&socket_path(), "VERSION") {
            if reply != old && reply.split_once(' ').is_some_and(|(v, _)| v == expected) {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}
pub fn install_github_update(
    r: &ReleaseInfo,
    cfg: &DynaisConfig,
    shortcuts: &[Shortcut],
    automatic: bool,
) -> Result<PathBuf, String> {
    installation_policy(r)?;
    let key = key_bytes(option_env!("DYNAIS_RELEASE_KEY").unwrap_or(""))?;
    let (m, s) = names();
    let raw = github_https_get(&asset(r, &m)?.url, 8, 65536)?;
    let sig = github_https_get(&asset(r, &s)?.url, 8, 64)?;
    let verified = verify_manifest(&raw, &sig, &key, &r.tag_name)?;
    let bin = bin_dir().canonicalize().map_err(io_err)?;
    let exe = std::env::current_exe().map_err(io_err)?;
    if exe.starts_with("/nix/store")
        || !BINARIES
            .iter()
            .any(|name| bin.join(name).canonicalize().ok().as_ref() == Some(&exe))
    {
        return Err("Use the package manager for this installation".into());
    }
    let root = bin.join(".dynais-releases");
    fs::create_dir_all(&root).map_err(io_err)?;
    if root.canonicalize().map_err(io_err)? != root {
        return Err("Invalid update directory".into());
    }
    let _lock = ipc::lock(&root.join("install.lock")).map_err(io_err)?;
    let stage = tempfile::Builder::new()
        .prefix("release-")
        .tempdir_in(&root)
        .map_err(io_err)?;
    for f in &verified.files {
        let a = asset(r, &format!("{}-{}", f.name, verified.target))?;
        if a.size != f.size {
            return Err("Release file length mismatch".into());
        }
        let resp = security::response(&a.url, Purpose::Github, Duration::from_secs(30), f.size)?;
        store(resp.into_reader(), f, stage.path())?;
    }
    sync_dir(stage.path()).map_err(io_err)?;
    let now = load_config();
    if crate::boundary::failed()
        || now.github_repo != cfg.github_repo
        || (automatic && !now.auto_update)
    {
        return Err("Update policy changed".into());
    }
    let backup = create_quick_backup(&now, shortcuts, "pre_update")?;
    let old =
        ipc::request(&socket_path(), "VERSION").map_err(|_| "Start DynaIS before updating")?;
    if old.split_whitespace().next() != Some(APP_VERSION) {
        return Err("Restart settings to match daemon version".into());
    }
    let previous = bootstrap(&bin, &root).map_err(io_err)?;
    let link = root.join("current");
    let newdir = stage.keep();
    let restart = || ipc::request(&socket_path(), "RESTART").is_ok_and(|s| s == "OK");
    activate(
        &link,
        &previous,
        &newdir,
        || restart() && healthy(verified.version.trim_start_matches('v'), &old),
        || {
            if !restart() {
                let _ = std::process::Command::new(bin.join("dynais")).spawn();
            }
        },
    )?;
    Ok(backup)
}

fn activate(
    link: &Path,
    previous: &Path,
    next: &Path,
    verify: impl FnOnce() -> bool,
    recover: impl FnOnce(),
) -> Result<(), String> {
    if switch_link(link, next).is_ok() && verify() {
        return Ok(());
    }
    switch_link(link, previous).map_err(io_err)?;
    recover();
    Err("New daemon did not become ready. Previous release restored.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn manifest_must_be_signed_and_target_bound() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
        let files =
            BINARIES.map(|name| serde_json::json!({"name":name,"size":12,"sha256":"0".repeat(64)}));
        let bytes=serde_json::to_vec(&serde_json::json!({"repo":DEFAULT_GITHUB_REPO,"version":"v99.0.0","target":target(),"files":files})).unwrap();
        let sig = pair.sign(&bytes);
        let key = pair.public_key().as_ref();
        assert!(verify_manifest(&bytes, sig.as_ref(), key, "v99.0.0").is_ok());
        assert!(verify_manifest(&bytes, sig.as_ref(), key, "v98.0.0").is_err());
        assert!(verify_manifest(&bytes, &[], key, "v99.0.0").is_err());
        let mut changed = bytes;
        changed.push(b' ');
        assert!(verify_manifest(&changed, sig.as_ref(), key, "v99.0.0").is_err());
    }
    #[test]
    fn migration_is_recoverable() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join(".dynais-releases");
        fs::create_dir(&root).unwrap();
        for name in BINARIES {
            fs::write(t.path().join(name), name).unwrap();
        }
        let old = bootstrap(t.path(), &root).unwrap();
        assert_eq!(bootstrap(t.path(), &root).unwrap(), old);
        for name in BINARIES {
            assert_eq!(fs::read_to_string(t.path().join(name)).unwrap(), name);
        }
    }

    #[test]
    fn unsigned_release_fails_before_key_or_network() {
        let r = ReleaseInfo {
            repo: DEFAULT_GITHUB_REPO.into(),
            has_update: true,
            current_version: APP_VERSION.into(),
            latest_version: "99.0.0".into(),
            tag_name: "v99.0.0".into(),
            body: String::new(),
            assets: vec![],
        };
        assert_eq!(installation_policy(&r), Err(UNSIGNED.into()));
    }
    #[test]
    fn health_failure_restores_all_launchers() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path();
        let root = bin.join(".dynais-releases");
        fs::create_dir(&root).unwrap();
        for name in BINARIES {
            fs::write(bin.join(name), b"before").unwrap();
        }
        let old = bootstrap(bin, &root).unwrap();
        let next = tempfile::tempdir_in(&root).unwrap();
        for name in BINARIES {
            fs::write(next.path().join(name), b"after").unwrap();
        }
        let check = |bytes: &[u8]| {
            for name in BINARIES {
                assert_eq!(fs::read(bin.join(name)).unwrap(), bytes);
            }
        };
        assert!(activate(
            &root.join("current"),
            &old,
            next.path(),
            || {
                check(b"after");
                false
            },
            || check(b"before")
        )
        .is_err());
        check(b"before");
    }
    #[test]
    fn signed_artifacts_match_openssl() {
        // Optional fixture for packaging CI. Unit tests above need no external tools.
        let Some(d) = std::env::var_os("DYNAIS_TEST_RELEASE_DIR") else {
            return;
        };
        let d = PathBuf::from(d);
        let key = key_bytes(std::env::var("DYNAIS_TEST_RELEASE_PUB").unwrap().trim()).unwrap();
        let (m, s) = names();
        let raw = fs::read(d.join(m)).unwrap();
        let sig = fs::read(d.join(s)).unwrap();
        let manifest = verify_manifest(&raw, &sig, &key, "v99.0.0").unwrap();
        let scratch = tempfile::tempdir().unwrap();
        for f in manifest.files {
            let data = fs::read(d.join(format!("{}-{}", f.name, manifest.target))).unwrap();
            store(&data[..], &f, scratch.path()).unwrap();
            let short = tempfile::tempdir().unwrap();
            assert!(store(&data[..data.len() - 1], &f, short.path()).is_err());
            let long = tempfile::tempdir().unwrap();
            assert!(store(data.as_slice().chain(&b"!"[..]), &f, long.path()).is_err());
            let wrong = tempfile::tempdir().unwrap();
            let mut data = data;
            data[10] ^= 1;
            assert!(store(&data[..], &f, wrong.path()).is_err());
        }
    }
}
