//! Writing the runtime snapshot to `~/.antibluff/state.json`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::runtime::SharedAppState;

/// Serializes writers so two threads never write `state.json` at the same time.
static PERSIST_WRITE: Mutex<()> = Mutex::new(());
/// True while a coalesced background write is still pending.
static PERSIST_QUEUED: AtomicBool = AtomicBool::new(false);

/// Write the in-memory runtime snapshot. Safe to call from any thread; the latest memory wins.
pub fn persist_runtime(state: &SharedAppState) {
    // A poisoned lock must not silently disable write serialization.
    let _write = PERSIST_WRITE.lock().unwrap_or_else(|err| err.into_inner());
    let snapshot = {
        let Ok(guard) = state.lock() else {
            return;
        };
        guard.to_persisted()
    };
    if let Err(err) = snapshot.save() {
        tracing::warn!("could not write state.json: {err:#}");
    }
}

/// Schedule a background runtime snapshot write without blocking the UI thread.
/// Rapid UI state updates coalesce into at most one queued write.
pub fn persist_runtime_async(state: &SharedAppState) {
    if PERSIST_QUEUED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let shared = state.clone();
        std::thread::spawn(move || {
            PERSIST_QUEUED.store(false, Ordering::SeqCst);
            persist_runtime(&shared);
        });
    }
}
