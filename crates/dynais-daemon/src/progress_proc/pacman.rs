// ALPM output is independent of the terminal locale. Ignore earlier transactions.
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Transaction {
    log: Option<BufReader<File>>,
    pending: Vec<u8>,
    changed: Option<bool>,
    pub(crate) completed: bool,
}

impl Transaction {
    pub(crate) fn new() -> Self {
        Self::open(Path::new("/var/log/pacman.log"))
    }

    fn open(path: &Path) -> Self {
        let log = File::open(path).ok().and_then(|mut file| {
            file.seek(SeekFrom::End(0)).ok()?;
            Some(BufReader::new(file))
        });
        Self {
            log,
            ..Self::default()
        }
    }

    pub(crate) fn poll(&mut self, mut package: impl FnMut(&str)) {
        let Some(log) = &mut self.log else { return };
        while let Ok(n) = log.read_until(b'\n', &mut self.pending) {
            if n == 0 || !self.pending.ends_with(b"\n") {
                break;
            }
            if let Some((_, event)) = String::from_utf8_lossy(&self.pending).split_once("] [ALPM] ")
            {
                match event.trim() {
                    "transaction started" => self.changed = Some(false),
                    "transaction completed" => {
                        self.completed |= self.changed.take() == Some(true);
                    }
                    line if self.changed.is_some() => {
                        if let Some((
                            "installed" | "upgraded" | "downgraded" | "reinstalled" | "removed",
                            rest,
                        )) = line.split_once(' ')
                        {
                            if let Some(name) = super::update::package_name(rest) {
                                self.changed = Some(true);
                                package(name);
                            }
                        }
                    }
                    _ => {}
                }
            }
            self.pending.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn cache_and_log_show_recent_packages_and_require_commit() {
        let dir = std::env::temp_dir().join(format!("dynais-pkg-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("pacman.log");
        let mut log = File::create(&path).unwrap();
        writeln!(
            log,
            "[old] [ALPM] upgraded old (1 -> 2)\n[old] [ALPM] transaction completed"
        )
        .unwrap();
        let mut cache = super::super::update::Cache::watch(&dir, 0).unwrap();
        let mut transaction = Transaction::open(&path);
        let mut task = super::super::Task::default();
        for file in [
            "linux-zen-1-2-x86_64_v4.pkg.tar.zst",
            "mesa-2-1-any.pkg.tar.zst",
            "fake-1-1-any.pkg.tar.zst.sig",
            "fake-2-1-any.pkg.tar.zst.part",
        ] {
            File::create(dir.join(file)).unwrap();
        }
        cache.sample(&mut task);
        transaction.poll(|name| super::super::update::show_package(&mut task, "install", name));
        assert_eq!(task.name, "mesa, linux-zen");
        assert_eq!(task.phase, "download");
        assert!(!transaction.completed);
        writeln!(
            log,
            "[now] [ALPM] transaction started\n[now] [ALPM] transaction completed"
        )
        .unwrap();
        cache.sample(&mut task);
        transaction.poll(|name| super::super::update::show_package(&mut task, "install", name));
        assert!(!transaction.completed);
        write!(log, "[now] [ALPM] transaction started\n[now] [ALPM] upgra").unwrap();
        cache.sample(&mut task);
        transaction.poll(|name| super::super::update::show_package(&mut task, "install", name));
        writeln!(log, "ded linux-zen (1 -> 2)").unwrap();
        cache.sample(&mut task);
        transaction.poll(|name| super::super::update::show_package(&mut task, "install", name));
        assert_eq!(task.name, "linux-zen");
        assert_eq!(task.phase, "install");
        assert!(!transaction.completed);
        writeln!(log, "[now] [ALPM] transaction completed").unwrap();
        cache.sample(&mut task);
        transaction.poll(|name| super::super::update::show_package(&mut task, "install", name));
        assert!(transaction.completed);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
