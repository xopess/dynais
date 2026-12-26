//! Copies explicitly started from the shelf. The target file is published
//! only after a complete, synced copy; never replay someone else's argv.
use super::{Action, Job};
use dynais_core::boundary::StateLock;
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::PathBuf,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

struct Copy {
    source: PathBuf,
    target: PathBuf,
    source_id: String,
    target_id: String,
}

fn identity(m: &fs::Metadata) -> String {
    format!("{}:{}", m.dev(), m.ino())
}
fn stamp(m: &fs::Metadata) -> (u64, i64, i64, i64, i64) {
    (
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec(),
    )
}

static WORKERS: Mutex<Vec<thread::JoinHandle<()>>> = Mutex::new(Vec::new());
pub(super) fn stop() {
    for worker in std::mem::take(&mut *WORKERS.state_guard()) {
        let _ = worker.join();
    }
}

pub(crate) fn copy_from_shelf(
    source: String,
    target: String,
    source_id: String,
    target_id: String,
) {
    let mut workers = WORKERS.state_guard();
    workers.retain(|w| !w.is_finished());
    if workers.len() >= 4 {
        return;
    }
    let request = Copy {
        source: source.into(),
        target: target.into(),
        source_id,
        target_id,
    };
    workers.push(thread::spawn(move || {
        request.run(&mut Job::new("transfer"))
    }));
}

impl Copy {
    fn run(&self, job: &mut Job) {
        let t = &mut job.task;
        t.name = self
            .source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        t.destination = Some(self.target.to_string_lossy().into_owned());
        loop {
            match self.attempt(job) {
                Ok(true) => {
                    job.finish("completed");
                    return;
                }
                Ok(false) => {
                    job.finish("cancelled");
                    return;
                }
                Err(e) => {
                    job.task.rate = None;
                    job.task.eta = None;
                    job.task.reported_title = Some(
                        if e.kind() == io::ErrorKind::AlreadyExists {
                            "progress_exists"
                        } else {
                            "progress_failed"
                        }
                        .into(),
                    );
                    job.stage("failed", "failed");
                    if job.wait(Duration::from_secs(60)) != Some(Action::Retry) {
                        job.finish("ended");
                        return;
                    }
                }
            }
        }
    }

    fn attempt(&self, job: &mut Job) -> io::Result<bool> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
        if !self.source.is_absolute() || !self.target.is_absolute() {
            return Err(invalid());
        }
        let mut input = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(&self.source)?;
        let dir = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&self.target)?;
        let meta = input.metadata()?;
        let parent = dir.metadata()?;
        if !meta.is_file()
            || identity(&meta) != self.source_id
            || identity(&parent) != self.target_id
            || (parent.mode() & 0o002 != 0 && parent.mode() & 0o1000 == 0)
        {
            return Err(invalid());
        }

        // Keep the verified directory pinned even if an ancestor is renamed.
        let folder = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        let dest = folder.join(self.source.file_name().ok_or_else(invalid)?);
        if dest.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let mut tmp = tempfile::Builder::new()
            .prefix(".dynais-")
            .tempfile_in(&folder)?;
        let total = meta.len();
        job.task.reported_title = None;
        job.task.total_bytes = Some(total);
        job.task.done_bytes = Some(0);
        job.task.percent = Some(0.);
        job.stage("copy", "running");
        if !copy_data(job, &mut input, &mut tmp, total)? {
            return Ok(false);
        }
        job.task.rate = None;
        job.task.eta = None;
        job.stage("flushing", "");
        tmp.as_file().sync_all()?;
        if stamp(&input.metadata()?) != stamp(&meta)
            || identity(&fs::symlink_metadata(&self.target)?) != self.target_id
            || identity(&fs::symlink_metadata(&self.source)?) != self.source_id
        {
            return Err(invalid());
        }
        tmp.persist_noclobber(dest).map_err(|e| e.error)?;
        Ok(true)
    }
}

// Keep the cancellable stream separate from final sync and publication.
fn copy_data(
    job: &mut Job,
    input: &mut impl Read,
    output: &mut impl Write,
    total: u64,
) -> io::Result<bool> {
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0;
    let mut last = Instant::now();
    let mut baseline = 0;
    loop {
        match job.wait(Duration::ZERO) {
            Some(Action::Pause) => {
                job.task.rate = None;
                job.task.eta = None;
                job.stage("paused", "paused");
                if job.wait(Duration::from_secs(24 * 3600)) != Some(Action::Resume) {
                    return Ok(false);
                }
                job.stage("copy", "running");
                last = Instant::now();
                baseline = done;
            }
            Some(_) => return Ok(false),
            None => {}
        }
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > total {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        output.write_all(&buf[..n])?;
        job.task.done_bytes = Some(done);
        job.task.percent = Some(100. * done as f64 / total as f64);
        if last.elapsed() >= Duration::from_millis(200) {
            let rate = (done - baseline) as f64 / last.elapsed().as_secs_f64();
            job.task.rate = Some(rate);
            job.task.eta = Some(((total - done) as f64 / rate).ceil() as u64);
            job.report();
            last = Instant::now();
            baseline = done;
        }
    }
    if done != total {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::fs::symlink, path::Path};
    fn request(file: &Path, dir: &Path) -> Copy {
        Copy {
            source: file.into(),
            target: dir.into(),
            source_id: identity(&file.metadata().unwrap()),
            target_id: identity(&dir.metadata().unwrap()),
        }
    }
    #[test]
    fn pause_blocks_writes_until_resume_or_cancel() {
        use crate::progress::Event;
        for resume in [true, false] {
            let mut job = Job::new("transfer");
            let events = job.test_channel();
            job.stage("copy", "running");
            let Event::Publish(_, Some(control)) = events.recv().unwrap() else {
                panic!()
            };
            control.send(Action::Pause).unwrap();
            let data = vec![42u8; 300_000];
            let mut output = Vec::new();
            thread::scope(|scope| {
                let worker = scope.spawn(|| {
                    copy_data(
                        &mut job,
                        &mut data.as_slice(),
                        &mut output,
                        data.len() as u64,
                    )
                });
                let Event::Publish(t, Some(control)) =
                    events.recv_timeout(Duration::from_secs(2)).unwrap()
                else {
                    panic!()
                };
                assert_eq!(t.phase, "paused");
                assert!(!worker.is_finished());
                control
                    .send(if resume {
                        Action::Resume
                    } else {
                        Action::Cancel
                    })
                    .unwrap();
                assert_eq!(worker.join().unwrap().unwrap(), resume);
            });
            if resume {
                assert_eq!(output, data);
            } else {
                assert!(output.is_empty());
            }
        }
    }
    #[test]
    fn changed_length_cannot_reach_publication() {
        let mut job = Job::new("transfer");
        for total in [2, 4] {
            assert!(copy_data(&mut job, &mut &b"abc"[..], &mut Vec::new(), total).is_err());
        }
    }

    #[test]
    fn copy_is_bound_to_both_files_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a.txt");
        let dir = tmp.path().join("out");
        fs::create_dir(&dir).unwrap();
        fs::write(&file, b"first").unwrap();
        let c = request(&file, &dir);
        let mut job = Job::new("transfer");
        let _events = job.test_channel();
        assert!(c.attempt(&mut job).unwrap());
        fs::write(&file, b"second").unwrap();
        assert_eq!(
            c.attempt(&mut job).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(dir.join("a.txt")).unwrap(), b"first");
        fs::rename(&dir, tmp.path().join("old")).unwrap();
        fs::create_dir(&dir).unwrap();
        assert!(c.attempt(&mut job).is_err());
        let c = request(&file, &dir);
        fs::rename(&file, tmp.path().join("input")).unwrap();
        symlink(tmp.path().join("input"), &file).unwrap();
        assert!(c.attempt(&mut job).is_err());
        assert_eq!(dir.read_dir().unwrap().count(), 0);
    }
}
