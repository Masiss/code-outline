//! Cooperative, cloneable cancellation token for bounded parse and analysis
//! work. Consumers poll it at bounded intervals and surface an explicit
//! `Cancelled` status or error; no partial result replaces committed state.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
    polls: Arc<AtomicUsize>,
    cancel_after_polls: Arc<AtomicUsize>,
}

impl CancelToken {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Deterministic cancellation after a bounded number of polls (for
    /// verification harnesses and cooperative cancellation tests).
    #[must_use]
    pub fn new_after_polls(polls: usize) -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            polls: Arc::new(AtomicUsize::new(0)),
            cancel_after_polls: Arc::new(AtomicUsize::new(polls)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        let target = self.cancel_after_polls.load(Ordering::Relaxed);
        if target > 0 && self.polls.fetch_add(1, Ordering::Relaxed) + 1 >= target {
            self.cancelled.store(true, Ordering::Release);
        }
        self.cancelled.load(Ordering::Acquire)
    }
}
