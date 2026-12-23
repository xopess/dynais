//! FIFO workers sleep on recv and never wait for the GUI. Persist owned
//! snapshots in mutation order, independently of slow desktop lookups.
use super::*;
use std::sync::mpsc;
type Job = Box<dyn FnOnce() + Send>;
pub(super) struct Queue {
    tx: mpsc::Sender<Option<Job>>,
    join: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Queue {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Option<Job>>();
        let join = thread::spawn(move || {
            while let Ok(Some(job)) = rx.recv() {
                dynais_core::boundary::callback(job);
            }
        });
        Self {
            tx,
            join: Mutex::new(Some(join)),
        }
    }
    pub(super) fn run(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.tx.send(Some(Box::new(job)));
    }
    fn finish(&self) {
        let _ = self.tx.send(None);
        if let Some(join) = self.join.state_guard().take() {
            let _ = join.join();
        }
    }
}
pub(super) struct Worker(OnceLock<Queue>);
impl Worker {
    pub(super) fn run(&self, job: impl FnOnce() + Send + 'static) {
        self.0.get_or_init(Queue::new).run(job);
    }
}
pub(super) static DESKTOP: Worker = Worker(OnceLock::new());
pub(super) static WRITES: Worker = Worker(OnceLock::new());
pub(super) static SEARCH: Worker = Worker(OnceLock::new());
pub(crate) fn finish() {
    for worker in [&SEARCH, &DESKTOP, &WRITES] {
        if let Some(q) = worker.0.get() {
            q.finish();
        }
    }
}
pub(super) fn persist<T: Clone + Send + 'static>(
    snapshot: &T,
    save: impl FnOnce(&T) + Send + 'static,
) {
    let snapshot = snapshot.clone();
    WRITES.run(move || save(&snapshot));
}

impl DynaisEngine {
    pub(super) fn sample_metrics(&self) {
        let mut prev = {
            let st = self.state.state_guard();
            if st.mode != "control_center" {
                return;
            }
            st.prev_cpu
        };
        let metrics = read_sys_metrics(&mut prev);
        let mut st = self.state.state_guard();
        st.prev_cpu = prev;
        if st.mode != "control_center" || metrics == (st.cpu_pct, st.ram_pct) {
            return;
        }
        (st.cpu_pct, st.ram_pct) = metrics;
        drop(st);
        self.emit_groups(SIG_SYSTEM, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_drains_in_order() {
        let queue = Queue::new();
        let (tx, rx) = mpsc::channel();
        for n in 0..20 {
            let tx = tx.clone();
            queue.run(move || tx.send(n).unwrap());
        }
        queue.finish();
        assert!(rx.try_iter().eq(0..20));
    }
}
