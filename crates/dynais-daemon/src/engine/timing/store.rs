//! Save transitions, never ticks. Use elapsed boot time within a boot even
//! across suspend or clock edits. Only a new boot needs the wall clock.
use super::*;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: u64 = 16 * 1024;
const MAX_WATCH: u64 = 100 * 366 * 24 * 60 * MINUTE;

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u8,
    boot: String,
    tick: u64,
    wall: u64,
    timers: Timing,
}

fn path() -> Option<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".local/state"))
        })?;
    Some(base.join("dynais/timers.json"))
}
fn boot() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .trim()
        .into()
}
fn wall() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl Snapshot {
    fn resume(mut self, id: &str, now: u64, clock: u64) -> Option<Timing> {
        let t = &mut self.timers;
        if self.version != 1
            || self.boot.len() > 64
            || t.selected >= KEYS.len()
            || t.laps.len() > 100
            || t.round > 10_000_000
            || !(1000..=86_400_000).contains(&t.counters[0].duration)
            || t.counters[1].duration
                != (if !t.rest {
                    25
                } else if t.round.is_multiple_of(4) {
                    15
                } else {
                    5
                }) * MINUTE
            || t.counters[2].duration != 0
        {
            return None;
        }
        let gap = if !id.is_empty() && self.boot == id {
            now.checked_sub(self.tick)?
        } else {
            clock.saturating_sub(self.wall)
        };
        for c in &mut t.counters {
            let max = if c.duration == 0 {
                MAX_WATCH
            } else {
                c.duration
            };
            if c.elapsed > max || c.start.is_some_and(|start| start > self.tick || c.finished) {
                return None;
            }
            if let Some(start) = c.start {
                c.elapsed = c
                    .elapsed
                    .saturating_add(self.tick - start)
                    .saturating_add(gap)
                    .min(max);
                // A due countdown keeps a nonzero, already-due timerfd deadline.
                // Normal wake handling emits its completion and persists it once.
                c.start = Some(now.max(1));
            }
        }
        let mut prev = None;
        for &(n, total, split) in &t.laps {
            if n == 0
                || n > u32::MAX as u64
                || split == 0
                || split > total
                || total > t.counters[2].elapsed
                || prev.is_some_and(|(seq, last)| n != seq + 1 || total - split != last)
            {
                return None;
            }
            prev = Some((n, total));
        }
        Some(self.timers)
    }

    fn read(file: &Path) -> Option<Self> {
        let input = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(file)
            .ok()?;
        let m = input.metadata().ok()?;
        if !m.is_file()
            || m.uid() != unsafe { libc::geteuid() }
            || m.len() > LIMIT
            || m.mode() & 0o077 != 0
        {
            return None;
        }
        let mut data = Vec::new();
        input.take(LIMIT + 1).read_to_end(&mut data).ok()?;
        if data.len() > LIMIT as usize {
            return None;
        }
        serde_json::from_slice(&data).ok()
    }

    fn write(&self, file: &Path) -> io::Result<()> {
        let dir = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let metadata = fs::symlink_metadata(dir)?;
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o022 != 0
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        dynais_core::config::replace_config_file(file, &serde_json::to_vec(self)?)
    }
}

pub(super) fn queue(timers: &Timing, tick: u64) {
    if cfg!(test) {
        return;
    }
    let timers = timers.clone();
    let wall = wall();
    WRITES.run(move || {
        let Some(file) = path() else { return };
        let saved = Snapshot {
            version: 1,
            tick,
            wall,
            boot: boot(),
            timers,
        };
        if let Err(e) = saved.write(&file) {
            eprintln!("Cannot save timer state: {e}");
        }
    });
}

impl DynaisEngine {
    pub(crate) fn restore_timing(&self) {
        let mut timers = path()
            .and_then(|file| Snapshot::read(&file))
            .and_then(|s| s.resume(&boot(), boot_ms(), wall()))
            .unwrap_or_default();
        timers.wav = sound::configured();
        let selected = KEYS[timers.selected];
        let primary = timers
            .keys()
            .find(|k| *k == selected)
            .or_else(|| timers.keys().next());
        let mut st = self.state.state_guard();
        st.timing = timers;
        if let Some(primary) = primary {
            st.primary_task_key = primary.into();
            st.mode = st.resting_mode();
            st.update_secondary_bubble_info();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Snapshot {
        let mut timers = Timing::default();
        timers.action("countdown", 10, 100);
        timers.action("startTab", 1, 200);
        timers.action("toggle", 0, 1000);
        timers.action("startTab", 2, 300);
        timers.action("lap", 0, 800);
        Snapshot {
            version: 1,
            tick: 1100,
            wall: 20000,
            boot: "one".into(),
            timers,
        }
    }

    #[test]
    fn same_boot_ignores_wall_changes_and_keeps_laps_and_pause() {
        let t = sample().resume("one", 3100, 900_000).unwrap();
        assert_eq!(t.counters[0].deadline(), Some(10100));
        assert_eq!(t.counters[1].elapsed_at(4200), 800);
        assert_eq!(t.counters[2].elapsed_at(4200), 3900);
        assert_eq!(t.laps, [(1, 500, 500)]);
        assert_eq!(t.selected, 2);
    }

    #[test]
    fn new_boot_resumes_running_only_and_expires_once() {
        let mut t = sample().resume("two", 400, 30000).unwrap();
        assert_eq!(t.counters[0].deadline(), Some(400));
        assert_eq!(t.expire(401), [0]);
        assert!(t.expire(402).is_empty());
        assert_eq!(t.counters[1].elapsed_at(1000), 800);
        assert_eq!(t.counters[2].elapsed_at(600), 11000);
        let t = sample().resume("two", 400, 10).unwrap();
        assert_eq!(t.counters[2].elapsed_at(400), 800);
    }

    #[test]
    fn offline_focus_counts_once_and_waits_for_break() {
        let mut s = sample();
        s.timers.action("startTab", 1, 1050);
        let mut t = s.resume("two", 100, 2_000_000).unwrap();
        assert_eq!(t.expire(100), [0, 1]);
        assert!(t.expire(10000000).is_empty());
        assert!(t.rest);
        assert_eq!(t.round, 1);
        assert_eq!(t.counters[1].duration, 5 * MINUTE);
        assert!(t.counters[1].start.is_none());
    }

    #[test]
    fn private_state_rejects_invalid_or_untrusted_input() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("dynais/timers.json");
        sample().write(&f).unwrap();
        assert_eq!(fs::metadata(&f).unwrap().mode() & 0o777, 0o600);
        assert_eq!(
            Snapshot::read(&f)
                .unwrap()
                .resume("one", 1100, 20000)
                .unwrap()
                .laps
                .len(),
            1
        );
        let link = d.path().join("alias");
        std::os::unix::fs::symlink(&f, &link).unwrap();
        assert!(Snapshot::read(&link).is_none());
        fs::write(&f, b"{").unwrap();
        assert!(Snapshot::read(&f).is_none());
        fs::write(&f, vec![b' '; LIMIT as usize + 1]).unwrap();
        assert!(Snapshot::read(&f).is_none());
        let mut s = sample();
        s.timers.selected = 3;
        assert!(s.resume("one", 1300, 1).is_none());
        let mut s = sample();
        s.timers.laps.push((u64::MAX, 10, 0));
        assert!(s.resume("one", 1300, 1).is_none());
        let mut s = sample();
        s.timers.counters[1].elapsed = u64::MAX;
        assert!(s.resume("one", 1300, 1).is_none());
    }
}
