//! Observe only new package archives. The directories can be unreadable under sudo.
use super::{package_name, show_package, Task};
use crate::progress_proc::Watch;
use std::collections::HashMap;
use std::fs;
use std::os::fd::AsRawFd;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};

pub(super) fn rpm_name(stem: &str) -> Option<&str> {
    // name-version-release.arch, with an optional epoch in the version.
    let mut parts = stem.rsplitn(3, '-');
    let release = parts.next()?;
    let version = parts.next()?;
    let name = parts.next()?;
    (!release.is_empty() && version.as_bytes().first()?.is_ascii_digit()).then_some(name)
}

pub(super) fn versioned_name(stem: &str) -> Option<&str> {
    let (i, _) = stem
        .rmatch_indices('-')
        .find(|(i, _)| stem.as_bytes().get(i + 1).is_some_and(u8::is_ascii_digit))?;
    Some(&stem[..i])
}

pub(super) fn pacman_name(stem: &str) -> Option<&str> {
    let (pkg, _) = stem.rsplit_once('-')?;
    pkg.rsplitn(3, '-').nth(2)
}

pub(super) fn archive_name(file: &str) -> Option<&str> {
    let name = if let Some((stem, ext)) = file.split_once(".pkg.tar") {
        if ext.contains(".sig") || ext.ends_with(".part") {
            return None;
        }
        pacman_name(stem)?
    } else if let Some(stem) = file
        .strip_suffix(".deb")
        .or_else(|| file.strip_suffix(".snap"))
    {
        stem.split_once('_')?.0
    } else if let Some(stem) = file.strip_suffix(".rpm") {
        rpm_name(stem)?
    } else if let Some(stem) = file.strip_suffix(".xbps") {
        versioned_name(stem)?
    } else if let Some(stem) = file.strip_suffix(".apk") {
        let stem = stem.rsplit_once("-r")?.0;
        versioned_name(stem)?
    } else {
        file.strip_suffix(".eopkg")?.rsplitn(5, '-').nth(4)?
    };
    package_name(name).filter(|n| *n == name)
}

pub(crate) struct Cache {
    fd: OwnedFd,
    directories: HashMap<i32, (PathBuf, u8)>,
}

impl Cache {
    pub(super) fn new(command: &str) -> Option<Self> {
        let (path, depth) = match command {
            "pacman" | "yay" | "paru" => ("/var/cache/pacman/pkg", 0),
            "apt" | "apt-get" | "aptitude" | "nala" => ("/var/cache/apt/archives", 1),
            "dnf5" => ("/var/cache/libdnf5", 2),
            "dnf" | "dnf4" | "dnf-3" | "microdnf" => ("/var/cache/dnf", 2),
            "yum" => ("/var/cache/yum", 4),
            "zypper" => ("/var/cache/zypp/packages", 3),
            "apk" => ("/var/cache/apk", 0),
            "xbps-install" => ("/var/cache/xbps", 0),
            "eopkg" => ("/var/cache/eopkg/packages", 0),
            "snap" => ("/var/lib/snapd/snaps", 0),
            "flatpak" => return Self::flatpak(),
            "nixos-rebuild" => ("/nix/store", 0),
            _ => return None,
        };
        let mut cache = Self::watch(Path::new(path), depth);
        if matches!(command, "dnf" | "yum" | "dnf5") {
            for alt in ["/var/cache/libdnf5", "/var/cache/dnf"] {
                if alt == path {
                    continue;
                }
                if let Some(watcher) = &mut cache {
                    watcher.add(Path::new(alt), 2);
                } else {
                    cache = Self::watch(Path::new(alt), 2);
                }
            }
        }
        cache
    }

    fn flatpak() -> Option<Self> {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| dynais_core::config::home_dir().join(".local/share"));
        let mut cache = Self::empty()?;
        for root in [PathBuf::from("/var/lib/flatpak"), data.join("flatpak")] {
            for kind in ["app", "runtime"] {
                cache.add(&root.join(kind), 3);
            }
        }
        (!cache.directories.is_empty()).then_some(cache)
    }

    fn empty() -> Option<Self> {
        let raw = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if raw < 0 {
            return None;
        }
        Some(Self {
            fd: unsafe { OwnedFd::from_raw_fd(raw) },
            directories: HashMap::new(),
        })
    }

    pub(crate) fn watch(path: &Path, depth: u8) -> Option<Self> {
        let mut cache = Self::empty()?;
        cache.add(path, depth);
        (!cache.directories.is_empty()).then_some(cache)
    }

    fn add(&mut self, path: &Path, depth: u8) {
        if self.directories.len() >= 256 {
            return;
        }
        let mask = libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_ONLYDIR;
        let Some(wd) = Watch::add(&self.fd, path, mask) else {
            return;
        };
        self.directories.insert(wd, (path.to_owned(), depth));
        if depth == 0 {
            return;
        }
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten().take(512) {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                self.add(&entry.path(), depth - 1);
            }
        }
    }

    pub(crate) fn sample(&mut self, task: &mut Task) {
        let mut buf = [0u8; 16384];
        for _ in 0..16 {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            let mut data = &buf[..n as usize];
            let header = std::mem::size_of::<libc::inotify_event>();
            while data.len() >= header {
                let ev = unsafe { data.as_ptr().cast::<libc::inotify_event>().read_unaligned() };
                let end = header + ev.len as usize;
                if end > data.len() {
                    break;
                }
                let raw = data[header..end]
                    .split(|b| *b == 0)
                    .next()
                    .unwrap_or_default();
                data = &data[end..];
                let Ok(file) = std::str::from_utf8(raw) else {
                    continue;
                };
                if ev.mask & libc::IN_IGNORED != 0 {
                    self.directories.remove(&ev.wd);
                } else if task.manager.as_deref() == Some("flatpak") && file == "active" {
                    // Deployment: app/<id>/<arch>/<branch>/active.
                    if let Some((parent, 0)) = self.directories.get(&ev.wd) {
                        if let Some(id) = parent
                            .ancestors()
                            .nth(2)
                            .and_then(Path::file_name)
                            .and_then(|s| s.to_str())
                        {
                            show_package(task, "install", id);
                        }
                    }
                } else if task.manager.as_deref() == Some("nixos-rebuild") {
                    if let Some(name) = nix_name(file) {
                        show_package(task, "download", name);
                    }
                } else if ev.mask & libc::IN_ISDIR != 0 {
                    if task.phase == "update" && file.starts_with("download-") {
                        task.phase = "download".into();
                    }
                    if let Some((parent, depth)) = self.directories.get(&ev.wd) {
                        if *depth > 0 {
                            self.add(&parent.join(file), *depth - 1);
                        }
                    }
                } else if task.phase != "install"
                    && ev.mask & (libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE) != 0
                {
                    if let Some(name) = archive_name(file) {
                        show_package(task, "download", name);
                    }
                }
            }
        }
    }
}

pub(super) fn nix_name(path: &str) -> Option<&str> {
    let (hash, name) = path.trim_start_matches("/nix/store/").split_once('-')?;
    if hash.len() != 32 || !hash.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    package_name(name.trim_end_matches(".drv"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archives_keep_hyphenated_names_and_ignore_signatures() {
        for (file, name) in [
            ("linux-image-amd64_6.1-1_amd64.deb", "linux-image-amd64"),
            ("kernel-core-6.11.1-300.fc41.x86_64.rpm", "kernel-core"),
            ("linux-firmware-2024.01_1.x86_64.xbps", "linux-firmware"),
            ("lib-foo-1.2-r3.abcdef01.apk", "lib-foo"),
            ("test-tools-1.2-3-1-x86_64.eopkg", "test-tools"),
            ("hello-world_11.snap", "hello-world"),
        ] {
            assert_eq!(archive_name(file), Some(name), "{file}");
        }
        assert_eq!(archive_name("abc-1-2.x86_64.rpm.part"), None);
        assert_eq!(archive_name("abc-1-2-any.pkg.tar.zst.sig"), None);
    }
}
