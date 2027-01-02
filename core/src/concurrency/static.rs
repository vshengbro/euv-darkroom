use super::*;

/// Monotonic process-wide identifier generator for [`ParallelScheduler`] instances.
pub(crate) static NEXT_SCHEDULER_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    pub(crate) static ACTIVE_SCHEDULERS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}
