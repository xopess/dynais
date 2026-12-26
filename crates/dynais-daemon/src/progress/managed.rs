//! Control channels exist only for jobs created inside the daemon. Monitored
//! processes, launcher events and PackageKit records can never acquire one.
use super::{Entries, Entry, Event, Task, INPUT};
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Pause,
    Resume,
    Cancel,
    Retry,
    Restart,
    Confirm,
    Dismiss,
}

fn next() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(super) fn dispatch(entry: &mut Entry, ticket: u32, action: &str) {
    if entry.task.ticket != Some(ticket) {
        return;
    }
    let command = match (entry.task.control, action) {
        ("running", "pause") => Action::Pause,
        ("paused", "resume") => Action::Resume,
        ("running" | "paused", "cancel") => Action::Cancel,
        ("failed", "retry") => Action::Retry,
        ("restart", "restart") => Action::Restart,
        ("confirm", "confirm") => Action::Confirm,
        ("failed" | "restart" | "confirm", "dismiss") => Action::Dismiss,
        _ => return,
    };
    if let Some(tx) = entry.controller.take() {
        let _ = tx.try_send(command);
    }
}

pub(super) fn publish(
    jobs: &mut Entries,
    task: Task,
    controller: Option<mpsc::SyncSender<Action>>,
    now: Instant,
) {
    let entry = jobs.entry(task.key.clone()).or_insert_with(|| {
        let mut e = Entry::new(task.key.clone(), &task.kind, &task.phase, now);
        e.confirmed = true;
        e.visible = now;
        e
    });
    if task.ticket != entry.task.ticket {
        entry.controller = controller;
    }
    entry.expires = match (task.control, task.phase.as_str()) {
        ("", "completed" | "cancelled") => Some(now + super::RESULT_TIME),
        ("", "failed") => Some(now + Duration::from_secs(8)),
        ("", "ended") => Some(now),
        _ => None,
    };
    entry.task = task;
}

pub(crate) struct Job {
    pub task: Task,
    tx: Option<mpsc::SyncSender<Event>>,
    rx: Option<mpsc::Receiver<Action>>,
}
impl Job {
    pub fn new(kind: &str) -> Self {
        Self {
            task: Task {
                key: format!("managed:{}", next()),
                kind: kind.into(),
                ..Task::default()
            },
            tx: INPUT.get().cloned(),
            rx: None,
        }
    }

    fn send(&self, controller: Option<mpsc::SyncSender<Action>>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Event::Publish(Box::new(self.task.clone()), controller));
        }
    }
    #[cfg(test)]
    pub(super) fn test_channel(&mut self) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::sync_channel(32);
        self.tx = Some(tx);
        rx
    }
    pub fn report(&self) {
        self.send(None);
    }

    // Rotate the receiver at every boundary. A late click cannot migrate from
    // the download to installation, or from one retry to the next.
    pub fn stage(&mut self, phase: &'static str, control: &'static str) {
        self.task.phase = phase.into();
        self.task.control = control;
        self.task.ticket = None;
        self.rx = None;
        let sender = if !control.is_empty() {
            let (tx, rx) = mpsc::sync_channel(1);
            self.rx = Some(rx);
            self.task.ticket = Some(next());
            Some(tx)
        } else {
            None
        };
        self.send(sender);
    }

    pub fn wait(&self, timeout: Duration) -> Option<Action> {
        let Some(rx) = &self.rx else {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return None;
        };
        match rx.recv_timeout(timeout) {
            Ok(a) => Some(a),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => Some(Action::Cancel),
        }
    }

    pub fn finish(&mut self, phase: &'static str) {
        self.task.rate = None;
        self.task.eta = None;
        if phase == "completed" {
            self.task.percent = Some(100.);
        }
        self.stage(phase, "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Only the unprivileged fixture is reachable. No call to sudo, Flatpak
    // or a real package manager is made during this test.
    #[test]
    fn download_interrupt_can_resume_or_cancel_but_apply_is_read_only() {
        use crate::distro_update::{run_package_steps, DistroUpdatePlan, Outcome};
        use std::{fs, os::unix::fs::PermissionsExt};
        for cancel in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let helper = dir.path().join("fixture");
            fs::write(
                &helper,
                r#"#!/bin/sh
case " $* " in
    *" --download-only "*)
        printf 'fetch\n' >> "$0.calls"
        printf 'Get:1 https://mirror stable/main amd64 test-package amd64 1.0 [1 kB]\n'
        if [ ! -f "$0.once" ];then
            : > "$0.once"
            exec sleep 8
        fi ;;
    *" full-upgrade "*)
        printf 'apply\n' >> "$0.calls"
        printf 'Setting up test-package (1.0)\n'
        sleep 0.4 ;;
esac
"#,
            )
            .unwrap();
            fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
            let plan = DistroUpdatePlan {
                distro_label: "Test".into(),
                manager: "apt-get",
                args: vec!["full-upgrade".into()],
                program: helper.display().to_string(),
                needs_sudo: false,
            };
            let mut job = Job::new("update");
            let events = job.test_channel();
            let worker = std::thread::spawn(move || run_package_steps(&plan, "", &mut job));
            let mut active = None;
            let mut requested = false;
            let mut paused = false;
            let mut applied = false;
            while let Ok(Event::Publish(t, sender)) = events.recv_timeout(Duration::from_secs(5)) {
                if sender.is_some() {
                    active = sender;
                }
                if t.phase == "download" && t.name.contains("test-package") && !requested {
                    active.take().unwrap().send(Action::Pause).unwrap();
                    requested = true;
                } else if t.phase == "paused" {
                    assert!(requested);
                    paused = true;
                    active
                        .take()
                        .unwrap()
                        .send(if cancel {
                            Action::Cancel
                        } else {
                            Action::Resume
                        })
                        .unwrap();
                } else if t.phase == "install" {
                    assert!(t.ticket.is_none() && t.control.is_empty());
                    applied = true;
                }
            }
            let outcome = worker.join().unwrap().unwrap();
            assert!(requested && paused);
            let calls = fs::read_to_string(helper.with_extension("calls")).unwrap();
            if cancel {
                assert_eq!(outcome, Outcome::Cancelled);
                assert_eq!(calls, "fetch\n");
            } else {
                assert!(applied);
                assert_eq!(outcome, Outcome::Completed(true));
                assert_eq!(calls, "fetch\nfetch\napply\n");
            }
        }
    }

    #[test]
    fn only_current_stage_can_accept_a_single_action() {
        let (tx, rx) = mpsc::sync_channel(8);
        let mut job = Job::new("update");
        job.tx = Some(tx);
        let mut jobs = Entries::new();
        let key = job.task.key.clone();
        let receive = |jobs: &mut Entries| {
            let Event::Publish(t, c) = rx.recv().unwrap() else {
                panic!()
            };
            publish(jobs, *t, c, Instant::now());
        };
        job.stage("download", "running");
        receive(&mut jobs);
        let ticket = job.task.ticket.unwrap();
        let e = jobs.get_mut(&key).unwrap();
        dispatch(e, ticket, "confirm");
        assert_eq!(job.wait(Duration::ZERO), None);
        dispatch(e, ticket, "pause");
        dispatch(e, ticket, "cancel");
        assert_eq!(job.wait(Duration::ZERO), Some(Action::Pause));
        job.stage("paused", "paused");
        receive(&mut jobs);
        dispatch(jobs.get_mut(&key).unwrap(), ticket, "cancel");
        assert_eq!(job.wait(Duration::ZERO), None);
        job.stage("install", "");
        receive(&mut jobs);
        assert!(jobs[&key].controller.is_none());
        assert!(jobs[&key].task.ticket.is_none());
    }
}
