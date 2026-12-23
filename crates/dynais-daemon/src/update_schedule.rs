//! A single one-shot deadline including suspend time. No periodic wakeups.
use super::*;
use dynais_core::config::{cache_dir, replace_config_file, DynaisConfig};
use std::{os::fd::OwnedFd, sync::OnceLock};

static CHANGE: OnceLock<OwnedFd> = OnceLock::new();

pub fn changed() {
    if let Some(fd) = CHANGE.get() {
        unsafe {
            libc::write(fd.as_raw_fd(), (&1u64 as *const u64).cast(), 8);
        }
    }
}

fn remaining(cfg: &DynaisConfig, last: Option<u64>, now: u64) -> Option<u64> {
    if !cfg.auto_update || cfg.github_repo != DEFAULT_GITHUB_REPO {
        return None;
    }
    let interval = cfg.update_check_interval_hours.clamp(1, 720) as u64 * 3600;
    Some(
        last.filter(|&t| t <= now)
            .map_or(0, |t| interval.saturating_sub(now - t)),
    )
}

pub fn start(eng: Arc<DynaisEngine>) {
    let wake = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    if wake < 0 || CHANGE.set(unsafe { OwnedFd::from_raw_fd(wake) }).is_err() {
        return;
    }
    session_worker(move || {
        let fd = unsafe {
            libc::timerfd_create(libc::CLOCK_BOOTTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK)
        };
        if fd < 0 {
            return;
        }
        let _timer = unsafe { OwnedFd::from_raw_fd(fd) };
        let path = cache_dir().join("last_update_check");
        let mut last = fs::read_to_string(&path)
            .ok()
            .and_then(|s| s.trim().parse().ok());
        loop {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let wait = remaining(&eng.state.state_guard().cfg, last, now);
            if wait == Some(0) {
                // A read-only cache must not cause a busy loop. The helper checks
                // both opt-in and the trusted repository again before networking.
                last = Some(now);
                if fs::create_dir_all(cache_dir())
                    .and_then(|_| replace_config_file(&path, now.to_string().as_bytes()))
                    .is_ok()
                {
                    thread::spawn(|| {
                        if let Ok(exe) = env::current_exe() {
                            let _ = Command::new(exe).arg("--apply-signed-update").status();
                        }
                    });
                }
                continue;
            }
            let mut deadline: libc::itimerspec = unsafe { std::mem::zeroed() };
            deadline.it_value.tv_sec = wait.unwrap_or_default() as _;
            if unsafe { libc::timerfd_settime(fd, 0, &deadline, std::ptr::null_mut()) } != 0 {
                return;
            }
            let mut fds = [boundary::stop_fd(), wake, fd].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
            let n = unsafe { libc::poll(fds.as_mut_ptr(), 3, -1) };
            if n < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            if n < 0 || fds[0].revents != 0 {
                return;
            }
            for ready in &fds[1..] {
                if ready.revents != 0 {
                    let mut events = 0u64;
                    unsafe {
                        libc::read(ready.fd, (&mut events as *mut u64).cast(), 8);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interval_rearms_and_opt_out_disarms() {
        let mut c = DynaisConfig {
            auto_update: true,
            update_check_interval_hours: 2,
            ..Default::default()
        };
        assert_eq!(remaining(&c, None, 10), Some(0));
        assert_eq!(remaining(&c, Some(10), 100), Some(7110));
        c.update_check_interval_hours = 1;
        assert_eq!(remaining(&c, Some(10), 3610), Some(0));
        assert_eq!(remaining(&c, Some(3610), 3610), Some(3600));
        c.auto_update = false;
        assert_eq!(remaining(&c, None, 10), None);
        c.auto_update = true;
        c.github_repo = "other/repo".into();
        assert_eq!(remaining(&c, None, 10), None);
    }
}
