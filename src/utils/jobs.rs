use crate::state::{AppState, JobHandle, WorkerMessage};
use crossbeam_channel::Sender;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub fn spawn_worker<F>(state: &mut AppState, tx: &Sender<WorkerMessage>, task: F)
where
    F: FnOnce(Arc<AtomicBool>, Sender<WorkerMessage>) + Send + 'static,
{
    let cancel_flag = Arc::new(AtomicBool::new(false));
    state.is_busy = true;
    state.progress_fraction = 0.0;
    state.progress_label = "Memulai proses...".to_string();
    state.last_banner = None;
    state.active_job = Some(JobHandle {
        cancel_flag: cancel_flag.clone(),
    });

    let tx_clone = tx.clone();
    std::thread::spawn(move || {
        task(cancel_flag, tx_clone);
    });
}
