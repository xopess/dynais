use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tar::Archive;

use crate::config::{bin_dir, create_quick_backup, DynaisConfig, Shortcut};
use crate::security::{is_trusted_github_https_url, is_valid_repo_slug};
use crate::{APP_VERSION, DEFAULT_GITHUB_REPO};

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
    pub tarball_url: String,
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

fn github_https_get(url: &str, timeout_secs: u64, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut current_url = url.to_string();
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(timeout_secs))
        .build();

    for _ in 0..6 {
        if !is_trusted_github_https_url(&current_url) {
            return Err(format!("Untrusted update URL host: {}", current_url));
        }
        let resp = agent
            .get(&current_url)
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", &format!("DynaIS-Updater/{}", APP_VERSION))
            .call();

        match resp {
            Ok(r) => {
                let status = r.status();
                if (300..400).contains(&status) {
                    if let Some(loc) = r.header("Location") {
                        current_url = loc.to_string();
                        continue;
                    }
                    return Err("Redirect missing Location header".to_string());
                }
                let mut buf = Vec::new();
                r.into_reader()
                    .take(max_bytes as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| e.to_string())?;
                return Ok(buf);
            }
            Err(ureq::Error::Status(code, r)) if (300..400).contains(&code) => {
                if let Some(loc) = r.header("Location") {
                    current_url = loc.to_string();
                    continue;
                }
                return Err(format!("HTTP redirect error {}", code));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Too many HTTP redirects".to_string())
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

    let has_update = parse_semver(&tag_name) > parse_semver(current_version);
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
        tarball_url: rel
            .get("tarball_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn atomic_install_file(src: &Path, dest: &Path, mode: u32) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = fs::read(src).map_err(|e| e.to_string())?;
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    let fname = dest.file_name().and_then(|s| s.to_str()).unwrap_or("bin");
    let tmp = parent.join(format!(".{}_upd_{}", fname, std::process::id()));
    fs::write(&tmp, &data).map_err(|e| e.to_string())?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(mode));
    fs::rename(&tmp, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

fn safe_extract_tar_gz(tar_bytes: &[u8], dest_dir: &Path) -> Result<(), String> {
    let gz = GzDecoder::new(tar_bytes);
    let mut archive = Archive::new(gz);
    let canon_dest = dest_dir.canonicalize().map_err(|e| e.to_string())?;

    for entry_res in archive.entries().map_err(|e| e.to_string())? {
        let entry = entry_res.map_err(|e| e.to_string())?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let size = entry.header().size().map_err(|e| e.to_string())?;
        if size > 50 * 1024 * 1024 {
            return Err("File inside release archive exceeds size limit".to_string());
        }
        let rel = entry.path().map_err(|e| e.to_string())?.into_owned();
        if rel.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir)) {
            return Err("Blocked path traversal in release archive".to_string());
        }
        let out_path = canon_dest.join(&rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut content = Vec::new();
        entry
            .take(50 * 1024 * 1024)
            .read_to_end(&mut content)
            .map_err(|e| e.to_string())?;
        fs::write(&out_path, &content).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn find_file_recursive(dir: &Path, name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() && p.file_name().and_then(|s| s.to_str()) == Some(name) {
            return Some(p);
        } else if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, name) {
                return Some(found);
            }
        }
    }
    None
}

pub fn install_github_update(
    release_info: &ReleaseInfo,
    current_cfg: &DynaisConfig,
    current_shortcuts: &[Shortcut],
) -> Result<PathBuf, String> {
    let backup_path = create_quick_backup(current_cfg, current_shortcuts, "pre_update")?;

    let mut asset_map: HashMap<&str, &str> = HashMap::new();
    for a in &release_info.assets {
        asset_map.insert(a.name.as_str(), a.url.as_str());
    }

    let mut sha_map: HashMap<String, String> = HashMap::new();
    for sum_name in ["SHA256SUMS", "sha256sums.txt"] {
        if let Some(&sum_url) = asset_map.get(sum_name) {
            if let Ok(sum_bytes) = github_https_get(sum_url, 8, 65536) {
                let sum_txt = String::from_utf8_lossy(&sum_bytes);
                for line in sum_txt.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 && parts[0].len() == 64 && parts[0].chars().all(|c| c.is_ascii_hexdigit()) {
                        let fname = parts[1].trim_start_matches(['*', '.', '/']);
                        sha_map.insert(fname.to_string(), parts[0].to_ascii_lowercase());
                    }
                }
            }
            break;
        }
    }

    let stage_dir = std::env::temp_dir().join(format!("dynais_upd_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage_dir);
    fs::create_dir_all(&stage_dir).map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        let direct_bins = ["dynais", "dynais-settings", "dynais-ctl"];
        let mut found_direct = false;
        for bname in direct_bins {
            if let Some(&url) = asset_map.get(bname) {
                let data = github_https_get(url, 25, 45 * 1024 * 1024)?;
                if let Some(expected) = sha_map.get(bname) {
                    if &sha256_hex(&data) != expected {
                        return Err(format!("SHA256 mismatch for {}", bname));
                    }
                }
                fs::write(stage_dir.join(bname), &data).map_err(|e| e.to_string())?;
                found_direct = true;
            }
        }

        if !found_direct {
            let mut tar_name = "";
            let mut tar_url = "";
            for a in &release_info.assets {
                if a.name.ends_with(".tar.gz") || a.name.ends_with(".tgz") {
                    tar_name = &a.name;
                    tar_url = &a.url;
                    break;
                }
            }
            if tar_url.is_empty() {
                tar_url = &release_info.tarball_url;
            }
            if tar_url.is_empty() {
                return Err("No installable assets found in GitHub release".to_string());
            }
            let tar_bytes = github_https_get(tar_url, 30, 50 * 1024 * 1024)?;
            if !tar_name.is_empty() {
                if let Some(expected) = sha_map.get(tar_name) {
                    if &sha256_hex(&tar_bytes) != expected {
                        return Err(format!("SHA256 mismatch for {}", tar_name));
                    }
                }
            }
            safe_extract_tar_gz(&tar_bytes, &stage_dir)?;
        }

        // If archive contains Cargo.toml and no prebuilt binaries, build with cargo --release
        let has_prebuilt = find_file_recursive(&stage_dir, "dynais").is_some();
        if !has_prebuilt {
            if let Some(cargo_toml) = find_file_recursive(&stage_dir, "Cargo.toml") {
                if let Some(proj_dir) = cargo_toml.parent() {
                    let st = Command::new("cargo")
                        .args(["build", "--release"])
                        .current_dir(proj_dir)
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map_err(|e| e.to_string())?;
                    if !st.success() {
                        return Err("Failed to build Rust binaries from release source".to_string());
                    }
                }
            }
        }

        let bdir = bin_dir();
        let mut installed_any = false;
        for bname in direct_bins {
            if let Some(src_p) = find_file_recursive(&stage_dir, bname) {
                atomic_install_file(&src_p, &bdir.join(bname), 0o755)?;
                installed_any = true;
            }
        }
        if !installed_any {
            return Err("Release archive did not contain dynais binaries".to_string());
        }
        Ok(())
    })();

    let _ = fs::remove_dir_all(&stage_dir);
    result?;

    let _ = Command::new("systemctl")
        .args(["--user", "restart", "dynais.service"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    Ok(backup_path)
}
