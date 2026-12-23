//! Preview, restore and restart share the same FIFO as the debounced writes.
use super::{daemon_request, DynaisConfig};
use dynais_core::{boundary::StateLock, config::save_config_revision};
use std::{
    sync::{mpsc, Mutex},
    thread,
};

type Job = Box<dyn FnOnce() + Send>;

pub(crate) struct Writer {
    tx: mpsc::Sender<Option<Job>>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Writer {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Option<Job>>();
        let worker = thread::spawn(move || {
            while let Ok(Some(run)) = rx.recv() {
                run();
            }
        });
        Self {
            tx,
            worker: Mutex::new(Some(worker)),
        }
    }

    pub fn save(&self, cfg: &DynaisConfig, preview: Option<String>) {
        let cfg = cfg.clone();
        self.after_saves(move || {
            let result = save_config_revision(&cfg).and_then(|id| {
                if let Some(cmd) = preview {
                    daemon_request(&format!("PREVIEW\t{id}\t{}", cmd.trim_end_matches('\n')))?;
                }
                Ok(())
            });
            if let Err(e) = result {
                eprintln!("DynaIS settings save/preview failed: {e}");
            }
        });
    }

    pub fn after_saves(&self, run: impl FnOnce() + Send + 'static) {
        let _ = self.tx.send(Some(Box::new(run)));
    }
    // Called after app.exec(), outside Qt callbacks.
    pub fn finish(&self) {
        let _ = self.tx.send(None);
        if let Some(worker) = self.worker.state_guard().take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shutdown_drains_preview_and_restore_barriers_in_order() {
        let writer = Writer::new();
        let (tx, rx) = mpsc::channel();
        for n in 0..12 {
            let tx = tx.clone();
            writer.after_saves(move || tx.send(n).unwrap());
        }
        writer.finish();
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            (0..12).collect::<Vec<_>>()
        );
    }
}
