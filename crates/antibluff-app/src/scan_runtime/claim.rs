//! Reentrancy guard: one `run_persisted_session_with` per session id.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

use uuid::Uuid;

/// Session ids a `run_persisted_session_with` is currently driving.
static ACTIVE_RUNS: LazyLock<Mutex<HashSet<Uuid>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// RAII guard for a claimed session id; dropping it releases the claim, even on a panic.
pub(super) struct SessionClaim(Uuid);

impl Drop for SessionClaim {
    /// Take the id back out of the active set so another run can claim the session.
    fn drop(&mut self) {
        if let Ok(mut runs) = ACTIVE_RUNS.lock() {
            runs.remove(&self.0);
        }
    }
}

/// Claim `id` for one runner, or `None` when a runner already holds it.
pub(super) fn claim_session(id: Uuid) -> Option<SessionClaim> {
    let mut runs = ACTIVE_RUNS.lock().ok()?;
    runs.insert(id).then_some(SessionClaim(id))
}
