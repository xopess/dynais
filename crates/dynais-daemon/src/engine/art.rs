//! Cover files are immutable. Use mtime for recency even on noatime mounts.
use super::*;
use std::{os::unix::fs::OpenOptionsExt, time::SystemTime};
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 256;
static CLEANUP: Mutex<()> = Mutex::new(());

pub(super) fn maintain(dir: &Path, hit: Option<&Path>) {
    let _guard = CLEANUP.state_guard();
    if let Some(hit) = hit {
        if hit.parent() != Some(dir) {
            return;
        }
        if let Ok(file) = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(hit)
        {
            if file.metadata().is_ok_and(|m| m.is_file()) {
                let _ = file.set_modified(SystemTime::now());
            }
        }
    }
    prune(dir, hit, MAX_BYTES, MAX_FILES);
}

fn prune(dir: &Path, hit: Option<&Path>, max_bytes: u64, max_files: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut bytes = 0u64;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .file_name()
            .is_some_and(|n| n.as_encoded_bytes().starts_with(b"cover_"))
        {
            continue;
        }
        let Ok(m) = entry.metadata() else { continue };
        if !m.is_file() {
            continue;
        }
        bytes = bytes.saturating_add(m.len());
        files.push((
            Some(path.as_path()) == hit,
            m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            path,
            m.len(),
        ));
    }
    let mut count = files.len();
    if count <= max_files && bytes <= max_bytes {
        return;
    }
    files.sort_unstable();
    for (_, _, path, len) in files {
        if count <= max_files && bytes <= max_bytes {
            break;
        }
        if fs::remove_file(path).is_ok() {
            count -= 1;
            bytes = bytes.saturating_sub(len);
        }
    }
}

#[test]
fn limits_bytes_and_count_without_following_links() {
    let dir = env::temp_dir().join(format!("dynais-art-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let a = dir.join("cover_a.jpg");
    let b = dir.join("cover_b.png");
    let link = dir.join("cover_symlink");
    fs::write(&a, [1; 3]).unwrap();
    fs::write(&b, [2; 5]).unwrap();
    std::os::unix::fs::symlink(&a, &link).unwrap();
    prune(&dir, Some(&a), 100, 1);
    assert!(a.exists() && !b.exists() && link.is_symlink());
    fs::write(&b, [2; 5]).unwrap();
    prune(&dir, Some(&b), 5, 10);
    assert!(!a.exists() && b.exists() && link.is_symlink());
    fs::remove_dir_all(dir).unwrap();
}
