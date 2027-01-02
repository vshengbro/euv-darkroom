use super::*;

/// Maps `owner_id` deterministically into `0..SHARD_COUNT` with zero collisions on 16 sequential IDs.
///
/// # Arguments
///
/// - `u64` - Owning project or session identifier.
///
/// # Returns
///
/// - `usize` - Shard index in `0..SHARD_COUNT`.
pub(crate) fn owner_shard_index(owner_id: u64) -> usize {
    let folded: u64 = owner_id ^ (owner_id >> 16) ^ (owner_id >> 32) ^ (owner_id >> 48);
    (folded as usize) & SHARD_MASK
}

/// Acquires a [`Mutex`] lock while recovering cleanly if a prior holder panicked.
///
/// # Arguments
///
/// - `&'a Mutex<T>` - Mutex to acquire.
///
/// # Returns
///
/// - `MutexGuard<'a, T>` - Active lock guard.
pub(crate) fn lock_mutex<'a, T>(mutex: &'a Mutex<T>) -> MutexGuard<'a, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Acquires a shared [`RwLock`] read lock while recovering cleanly if a prior writer panicked.
///
/// # Arguments
///
/// - `&'a RwLock<T>` - Read-write lock to read.
///
/// # Returns
///
/// - `RwLockReadGuard<'a, T>` - Active shared read guard.
pub(crate) fn read_rwlock<'a, T>(lock: &'a RwLock<T>) -> RwLockReadGuard<'a, T> {
    match lock.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Acquires an exclusive [`RwLock`] write lock while recovering cleanly if a prior writer panicked.
///
/// # Arguments
///
/// - `&'a RwLock<T>` - Read-write lock to write.
///
/// # Returns
///
/// - `RwLockWriteGuard<'a, T>` - Active exclusive write guard.
pub(crate) fn write_rwlock<'a, T>(lock: &'a RwLock<T>) -> RwLockWriteGuard<'a, T> {
    match lock.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Atomically adds `delta` to `counter` if `counter + delta <= limit` without integer overflow.
///
/// # Arguments
///
/// - `&AtomicU64` - Atomic usage counter to update.
/// - `u64` - Byte delta to reserve.
/// - `u64` - Maximum permitted ceiling.
///
/// # Returns
///
/// - `Option<u64>` - New counter value on success, or `None` if adding `delta` would exceed `limit`.
pub(crate) fn try_atomic_reserve(counter: &AtomicU64, delta: u64, limit: u64) -> Option<u64> {
    let mut current: u64 = counter.load(atomic::Ordering::Acquire);
    loop {
        let next: u64 = match current.checked_add(delta) {
            Some(sum) if sum <= limit => sum,
            _ => return None,
        };
        match counter.compare_exchange_weak(
            current,
            next,
            atomic::Ordering::AcqRel,
            atomic::Ordering::Acquire,
        ) {
            Ok(_) => return Some(next),
            Err(observed) => current = observed,
        }
    }
}

/// Atomically subtracts up to `delta` from `counter` without underflowing below zero.
///
/// # Arguments
///
/// - `&AtomicU64` - Atomic usage counter to decrement.
/// - `u64` - Requested byte count to release.
///
/// # Returns
///
/// - `u64` - Exact non-negative byte count actually subtracted.
pub(crate) fn atomic_sub_clamped(counter: &AtomicU64, delta: u64) -> u64 {
    if delta == 0 {
        return 0;
    }
    let mut current: u64 = counter.load(atomic::Ordering::Acquire);
    loop {
        let actual: u64 = delta.min(current);
        if actual == 0 {
            return 0;
        }
        let next: u64 = current - actual;
        match counter.compare_exchange_weak(
            current,
            next,
            atomic::Ordering::AcqRel,
            atomic::Ordering::Acquire,
        ) {
            Ok(_) => return actual,
            Err(observed) => current = observed,
        }
    }
}

/// Increments a single-writer atomic counter using a plain relaxed load and store (zero RMW).
///
/// # Arguments
///
/// - `&AtomicU64` - Shard-owned counter written exclusively while holding the shard mutex.
/// - `u64` - Increment amount.
pub(crate) fn single_writer_add(counter: &AtomicU64, delta: u64) {
    let current: u64 = counter.load(atomic::Ordering::Relaxed);
    counter.store(current.saturating_add(delta), atomic::Ordering::Relaxed);
}

/// Builds a bounded Rayon [`ThreadPool`] when multi-threaded execution is supported and requested.
///
/// # Arguments
///
/// - `usize` - Requested bounded worker thread count (`>= 1`).
///
/// # Returns
///
/// - `Option<ThreadPool>` - Dedicated bounded thread pool, or `None` on `wasm32` / single-worker mode.
pub(crate) fn build_thread_pool(workers: usize) -> Option<ThreadPool> {
    if cfg!(target_arch = "wasm32") || workers <= 1 {
        return None;
    }
    ThreadPoolBuilder::new().num_threads(workers).build().ok()
}

/// Checks whether the current OS thread already holds a permit for `scheduler_id`.
///
/// # Arguments
///
/// - `u64` - Scheduler identifier to look up in the thread-local stack.
///
/// # Returns
///
/// - `bool` - `true` when the current thread is already inside a permitted call on this scheduler.
pub(crate) fn is_scheduler_active_on_thread(scheduler_id: u64) -> bool {
    ACTIVE_SCHEDULERS
        .try_with(|cell: &RefCell<Vec<u64>>| match cell.try_borrow() {
            Ok(stack) => stack.contains(&scheduler_id),
            Err(_) => false,
        })
        .unwrap_or(false)
}

/// Records `scheduler_id` as active on the current thread's re-entrancy stack.
///
/// # Arguments
///
/// - `u64` - Scheduler identifier to push.
pub(crate) fn push_active_scheduler(scheduler_id: u64) {
    let _ok: Result<(), AccessError> = ACTIVE_SCHEDULERS.try_with(|cell: &RefCell<Vec<u64>>| {
        if let Ok(mut stack) = cell.try_borrow_mut() {
            stack.push(scheduler_id);
        }
    });
}

/// Removes the most recent occurrence of `scheduler_id` from the current thread's re-entrancy stack.
///
/// # Arguments
///
/// - `u64` - Scheduler identifier to pop.
pub(crate) fn pop_active_scheduler(scheduler_id: u64) {
    let _ok: Result<(), AccessError> = ACTIVE_SCHEDULERS.try_with(|cell: &RefCell<Vec<u64>>| {
        if let Ok(mut stack) = cell.try_borrow_mut()
            && let Some(pos) = stack.iter().rposition(|entry: &u64| *entry == scheduler_id)
        {
            stack.remove(pos);
        }
    });
}
