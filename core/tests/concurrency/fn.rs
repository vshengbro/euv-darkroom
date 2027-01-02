use super::*;

#[test]
fn sharded_owner_cache_enforces_exact_lru_overwrite_and_zero_capacity_edges() {
    let cache: ShardedOwnerCache<String, u64> = ShardedOwnerCache::new(300, 300);
    assert_eq!(cache.shard_count(), 16);
    assert_eq!(cache.max_total_bytes(), 300);
    assert_eq!(cache.max_owner_bytes(), 300);
    assert!(cache.is_empty());
    assert!(cache.insert(1, String::from("a"), 10, 100));
    assert!(cache.insert(1, String::from("b"), 20, 100));
    assert!(cache.insert(1, String::from("c"), 30, 100));
    assert_eq!(cache.used_bytes(), 300);
    assert_eq!(cache.owner_bytes(1), 300);
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.get(1, &String::from("a")), Some(10));
    assert!(cache.insert(1, String::from("d"), 40, 100));
    assert_eq!(cache.get(1, &String::from("b")), None);
    assert_eq!(cache.get(1, &String::from("a")), Some(10));
    assert_eq!(cache.get(1, &String::from("c")), Some(30));
    assert_eq!(cache.get(1, &String::from("d")), Some(40));
    assert_eq!(cache.evictions(), 1);
    assert_eq!(cache.hits(), 4);
    assert_eq!(cache.misses(), 1);
    assert_eq!(cache.used_bytes(), 300);
    assert_eq!(cache.owner_bytes(1), 300);
    assert!(cache.insert(1, String::from("a"), 11, 40));
    assert_eq!(cache.get(1, &String::from("a")), Some(11));
    assert_eq!(cache.used_bytes(), 240);
    assert_eq!(cache.owner_bytes(1), 240);
    assert!(cache.insert(1, String::from("a"), 12, 180));
    assert_eq!(cache.get(1, &String::from("c")), None);
    assert_eq!(cache.get(1, &String::from("a")), Some(12));
    assert_eq!(cache.get(1, &String::from("d")), Some(40));
    assert_eq!(cache.used_bytes(), 280);
    assert_eq!(cache.owner_bytes(1), 280);
    assert!(!cache.insert(1, String::from("a"), 99, 500));
    assert_eq!(cache.get(1, &String::from("a")), None);
    assert_eq!(cache.used_bytes(), 100);
    assert_eq!(cache.owner_bytes(1), 100);
    assert_eq!(cache.remove(1, &String::from("d")), Some(40));
    assert_eq!(cache.used_bytes(), 0);
    assert_eq!(cache.owner_bytes(1), 0);
    assert!(cache.is_empty());
    let zero_total: ShardedOwnerCache<u32, u32> = ShardedOwnerCache::new(0, 100);
    assert!(!zero_total.insert(1, 1, 1, 0));
    assert!(!zero_total.insert(1, 2, 2, 10));
    assert!(zero_total.is_empty());
    let zero_owner: ShardedOwnerCache<u32, u32> = ShardedOwnerCache::new(100, 0);
    assert!(!zero_owner.insert(1, 1, 1, 0));
    assert!(zero_owner.is_empty());
    let clamped: ShardedOwnerCache<u32, u32> = ShardedOwnerCache::new(100, 500);
    assert_eq!(clamped.max_owner_bytes(), 100);
    assert!(clamped.insert(7, 1, 42, 0));
    assert_eq!(clamped.get(7, &1), Some(42));
    assert_eq!(clamped.used_bytes(), 0);
    assert_eq!(clamped.evict_owner(7), 1);
    assert!(clamped.is_empty());
    let max_cap: ShardedOwnerCache<u32, u32> = ShardedOwnerCache::new(u64::MAX, u64::MAX);
    assert!(max_cap.insert(1, 1, 1, 10));
    assert!(max_cap.insert(1, 2, 2, u64::MAX));
    assert_eq!(max_cap.used_bytes(), u64::MAX);
    assert_eq!(max_cap.get(1, &1), None);
    assert_eq!(max_cap.get(1, &2), Some(2));
    let calls: AtomicUsize = AtomicUsize::new(0);
    let computed_a: u64 = cache.get_or_insert_with(2, String::from("reentrant"), || {
        calls.fetch_add(1, atomic::Ordering::SeqCst);
        let nested: bool = cache.insert(2, String::from("inner"), 77, 50);
        assert!(nested);
        (88, 60)
    });
    let computed_b: u64 = cache.get_or_insert_with(2, String::from("reentrant"), || {
        calls.fetch_add(1, atomic::Ordering::SeqCst);
        (99, 60)
    });
    assert_eq!(computed_a, 88);
    assert_eq!(computed_b, 88);
    assert_eq!(calls.load(atomic::Ordering::SeqCst), 1);
    assert_eq!(cache.owner_bytes(2), 110);
    assert!(cache.contains_key(2, &String::from("inner")));
    assert_eq!(cache.evict_owner(2), 2);
    assert_eq!(cache.owner_bytes(2), 0);
    assert_eq!(cache.used_bytes(), 0);
    assert!(cache.insert(3, String::from("x"), 1, 50));
    assert!(cache.insert(4, String::from("y"), 2, 60));
    cache.clear();
    assert_eq!(cache.used_bytes(), 0);
    assert_eq!(cache.owner_bytes(3), 0);
    assert_eq!(cache.owner_bytes(4), 0);
    assert!(cache.is_empty());
    let stats: CacheStats = cache.stats();
    assert_eq!(stats.get_shard_count(), 16);
    assert_eq!(stats.get_used_bytes(), 0);
    assert_eq!(stats.get_entry_count(), 0);
    assert!(stats.hit_rate() > 0.0 && stats.hit_rate() <= 1.0);
    assert_eq!(CacheStats::default().hit_rate(), 0.0);
}

#[test]
fn sharded_owner_cache_guarantees_zero_cross_owner_eviction_under_quota_fairness() {
    let strict_cache: ShardedOwnerCache<u64, u64> = ShardedOwnerCache::new(16_000, 4_000);
    for k in 0..40_u64 {
        assert!(strict_cache.insert(2, k, k * 10, 100));
    }
    assert_eq!(strict_cache.owner_bytes(2), 4_000);
    for k in 0..2_000_u64 {
        assert!(strict_cache.insert(1, k, k, 100));
    }
    for k in 0..40_u64 {
        assert_eq!(strict_cache.get(2, &k), Some(k * 10));
    }
    assert_eq!(strict_cache.owner_bytes(2), 4_000);
    assert!(strict_cache.owner_bytes(1) <= 4_000);
    assert_eq!(
        strict_cache.used_bytes(),
        strict_cache.owner_bytes(1) + strict_cache.owner_bytes(2)
    );
    assert!(strict_cache.used_bytes() <= 16_000);
    let overcommit: ShardedOwnerCache<u64, u64> = ShardedOwnerCache::new(10_000, 8_000);
    for k in 0..20_u64 {
        assert!(overcommit.insert(2, k, k + 1_000, 100));
    }
    assert_eq!(overcommit.owner_bytes(2), 2_000);
    for k in 0..1_000_u64 {
        assert!(overcommit.insert(1, k, k, 250));
    }
    for k in 0..20_u64 {
        assert_eq!(overcommit.get(2, &k), Some(k + 1_000));
    }
    assert_eq!(overcommit.owner_bytes(2), 2_000);
    assert!(overcommit.owner_bytes(1) <= 8_000);
    assert!(overcommit.used_bytes() <= 10_000);
    let multi: ShardedOwnerCache<u64, u64> = ShardedOwnerCache::new(10_000, 5_000);
    for k in 0..45_u64 {
        assert!(multi.insert(10, k, k, 100));
        assert!(multi.insert(20, k, k, 100));
    }
    for k in 0..5_u64 {
        assert!(multi.insert(40, k, k + 99, 100));
    }
    assert_eq!(multi.used_bytes(), 9_500);
    for k in 0..25_u64 {
        assert!(multi.insert(30, k, k + 500, 100));
    }
    for k in 0..5_u64 {
        assert_eq!(multi.get(40, &k), Some(k + 99));
    }
    assert_eq!(multi.owner_bytes(40), 500);
    assert_eq!(multi.owner_bytes(30), 2_500);
    assert!(multi.used_bytes() <= 10_000);
    assert_eq!(
        multi.used_bytes(),
        multi.owner_bytes(10)
            + multi.owner_bytes(20)
            + multi.owner_bytes(30)
            + multi.owner_bytes(40)
    );
    let tiny_to_big: ShardedOwnerCache<u64, u64> = ShardedOwnerCache::new(2_000, 2_000);
    for k in 0..1_000_u64 {
        assert!(tiny_to_big.insert(1, k, k, 1));
        assert!(tiny_to_big.insert(2, k, k, 1));
    }
    assert_eq!(tiny_to_big.used_bytes(), 2_000);
    assert!(tiny_to_big.insert(3, 9_999, 777, 1_000));
    assert_eq!(tiny_to_big.get(3, &9_999), Some(777));
    assert_eq!(tiny_to_big.owner_bytes(3), 1_000);
    assert!(tiny_to_big.used_bytes() <= 2_000);
    assert_eq!(
        tiny_to_big.used_bytes(),
        tiny_to_big.owner_bytes(1) + tiny_to_big.owner_bytes(2) + tiny_to_big.owner_bytes(3)
    );
}

#[test]
fn sharded_owner_cache_multithread_stress_preserves_exact_accounting_and_zero_deadlocks() {
    let cache: Arc<ShardedOwnerCache<u64, u64>> = Arc::new(ShardedOwnerCache::new(32_768, 4_096));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(16);
    for tid in 0..16_u64 {
        let shared: Arc<ShardedOwnerCache<u64, u64>> = Arc::clone(&cache);
        let handle: JoinHandle<()> = thread::spawn(move || {
            let mut state: u64 = tid.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
            for step in 0..1_500_u64 {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let owner_id: u64 = if step % 7 == 0 { tid % 4 } else { tid };
                let key: u64 = (state >> 16) % 64;
                let size: u64 = ((state >> 24) % 512) + 1;
                match step % 10 {
                    0..=4 => {
                        let _inserted: bool = shared.insert(owner_id, key, step, size);
                    }
                    5..=7 => {
                        let _val: Option<u64> = shared.get(owner_id, &key);
                    }
                    8 => {
                        let _removed: Option<u64> = shared.remove(owner_id, &key);
                    }
                    _ => {
                        if step % 150 == 9 {
                            let _purged: usize = shared.evict_owner(tid);
                        } else if tid == 0 && step % 500 == 19 {
                            shared.clear();
                        } else {
                            let _val: u64 = shared.get_or_insert_with(owner_id, key, || (step, 64));
                        }
                    }
                }
                assert!(shared.used_bytes() <= 32_768);
                assert!(shared.owner_bytes(owner_id) <= 4_096);
            }
        });
        handles.push(handle);
    }
    for handle in handles {
        assert!(handle.join().is_ok());
    }
    let mut sum_owners: u64 = 0;
    let mut sum_entries: usize = 0;
    for owner_id in 0..16_u64 {
        let ob: u64 = cache.owner_bytes(owner_id);
        assert!(ob <= 4_096);
        sum_owners = sum_owners.saturating_add(ob);
        sum_entries = sum_entries.saturating_add(cache.owner_entry_count(owner_id));
    }
    assert_eq!(sum_owners, cache.used_bytes());
    assert_eq!(sum_entries, cache.len());
    assert!(cache.used_bytes() <= 32_768);
    for owner_id in 0..16_u64 {
        let _purged: usize = cache.evict_owner(owner_id);
    }
    assert_eq!(cache.used_bytes(), 0);
    assert_eq!(cache.len(), 0);
    assert_eq!(cache.active_owner_count(), 0);
}

#[test]
fn memory_budget_enforces_caps_overrelease_safety_and_raii_drop_under_contention() {
    let zero_budget: MemoryBudget = MemoryBudget::new(0);
    assert_eq!(zero_budget.pressure_ratio(), 1.0);
    assert!(!zero_budget.try_reserve(1, 1));
    assert!(zero_budget.try_reserve(1, 0));
    let budget: Arc<MemoryBudget> = Arc::new(MemoryBudget::new(2_000));
    assert_eq!(budget.max_bytes(), 2_000);
    assert_eq!(budget.used_bytes(), 0);
    assert_eq!(budget.available_bytes(), 2_000);
    assert_eq!(budget.pressure_ratio(), 0.0);
    assert!(budget.try_reserve(1, 200));
    assert!(budget.try_reserve(2, 1_000));
    assert_eq!(budget.used_bytes(), 1_200);
    assert_eq!(budget.available_bytes(), 800);
    assert!((budget.pressure_ratio() - 0.6).abs() < 1e-12);
    assert!(!budget.try_reserve(1, 801));
    assert!(!budget.try_reserve(1, u64::MAX));
    let released_clamped: u64 = budget.release(1, 9_999);
    assert_eq!(released_clamped, 200);
    assert_eq!(budget.owner_usage(1), 0);
    assert_eq!(budget.owner_usage(2), 1_000);
    assert_eq!(budget.used_bytes(), 1_000);
    {
        let guard: Option<MemoryReservation<'_>> = budget.try_reserve_guard(3, 600);
        assert!(guard.is_some());
        if let Some(res) = guard {
            assert_eq!(res.owner_id(), 3);
            assert_eq!(res.bytes(), 600);
            assert_eq!(budget.used_bytes(), 1_600);
            assert_eq!(budget.peak_bytes(), 1_600);
        }
    }
    assert_eq!(budget.owner_usage(3), 0);
    assert_eq!(budget.used_bytes(), 1_000);
    let raw_guard: Option<MemoryReservation<'_>> = budget.try_reserve_guard(3, 250);
    let raw_bytes: u64 = raw_guard.map_or(0, MemoryReservation::into_raw);
    assert_eq!(raw_bytes, 250);
    assert_eq!(budget.owner_usage(3), 250);
    assert_eq!(budget.release(3, 250), 250);
    assert_eq!(budget.owner_usage(3), 0);
    let budget_panic: Arc<MemoryBudget> = Arc::clone(&budget);
    let panic_res: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(move || {
        let _guard: Option<MemoryReservation<'_>> = budget_panic.try_reserve_guard(4, 500);
        assert_eq!(budget_panic.owner_usage(4), 500);
        panic!("intentional unwind test");
    }));
    assert!(panic_res.is_err());
    assert_eq!(budget.owner_usage(4), 0);
    assert_eq!(budget.used_bytes(), 1_000);
    assert_eq!(budget.release_owner(2), 1_000);
    assert_eq!(budget.used_bytes(), 0);
    let stress: Arc<MemoryBudget> = Arc::new(MemoryBudget::new(8_192));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(16);
    for tid in 0..16_u64 {
        let shared: Arc<MemoryBudget> = Arc::clone(&stress);
        let handle: JoinHandle<()> = thread::spawn(move || {
            for iter in 0..1_000_u64 {
                let req: u64 = ((tid * 131 + iter * 17) % 1_024) + 1;
                if let Some(_guard) = shared.try_reserve_guard(tid, req) {
                    assert!(shared.used_bytes() <= 8_192);
                }
                if shared.try_reserve(tid, 256) {
                    assert!(shared.used_bytes() <= 8_192);
                    let freed: u64 = shared.release(tid, 256);
                    assert_eq!(freed, 256);
                }
                if iter % 200 == 0 {
                    let _extra: u64 = shared.release(tid, 0);
                }
            }
        });
        handles.push(handle);
    }
    for handle in handles {
        assert!(handle.join().is_ok());
    }
    let stats: MemoryBudgetStats = stress.stats();
    assert_eq!(stats.get_used_bytes(), 0);
    assert!(stats.get_peak_bytes() <= 8_192);
    assert!(stats.get_peak_bytes() > 0);
    assert_eq!(stats.get_active_owners(), 0);
    assert!(stats.get_reservations() > 0);
}

#[test]
fn parallel_scheduler_bounds_concurrency_handles_reentrancy_and_recovers_from_panics() {
    let clamped: ParallelScheduler = ParallelScheduler::new(0, 0);
    assert_eq!(clamped.max_workers(), 1);
    assert_eq!(clamped.max_concurrent_jobs(), 1);
    let rec: ParallelScheduler = ParallelScheduler::recommended();
    assert!(rec.max_workers() >= 1);
    assert!(rec.max_concurrent_jobs() >= 1);
    let scheduler: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(4, 2));
    let in_flight: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let peak_seen: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(12);
    for idx in 0..12_usize {
        let sched: Arc<ParallelScheduler> = Arc::clone(&scheduler);
        let active: Arc<AtomicUsize> = Arc::clone(&in_flight);
        let peak: Arc<AtomicUsize> = Arc::clone(&peak_seen);
        let handle: JoinHandle<usize> = thread::spawn(move || {
            sched.run_bounded(move || {
                let now: usize = active.fetch_add(1, atomic::Ordering::SeqCst) + 1;
                peak.fetch_max(now, atomic::Ordering::SeqCst);
                let mut acc: usize = idx;
                for i in 0..20_000_usize {
                    acc = acc.wrapping_add(i.wrapping_mul(3));
                }
                active.fetch_sub(1, atomic::Ordering::SeqCst);
                acc
            })
        });
        handles.push(handle);
    }
    for handle in handles {
        assert!(handle.join().is_ok());
    }
    assert!(peak_seen.load(atomic::Ordering::SeqCst) <= 2);
    assert_eq!(scheduler.active_jobs(), 0);
    let stats: SchedulerStats = scheduler.stats();
    assert!(stats.get_peak_active_jobs() <= 2);
    assert_eq!(stats.get_completed_jobs(), 12);
    let gate_sched: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(2, 1));
    let entered: Arc<Barrier> = Arc::new(Barrier::new(2));
    let release: Arc<Barrier> = Arc::new(Barrier::new(2));
    let gs_clone: Arc<ParallelScheduler> = Arc::clone(&gate_sched);
    let ent_clone: Arc<Barrier> = Arc::clone(&entered);
    let rel_clone: Arc<Barrier> = Arc::clone(&release);
    let holder: JoinHandle<usize> = thread::spawn(move || {
        gs_clone.run_bounded(move || {
            ent_clone.wait();
            rel_clone.wait();
            7
        })
    });
    entered.wait();
    let rejected: Option<usize> = gate_sched.try_run_bounded(|| 99);
    assert_eq!(rejected, None);
    assert_eq!(gate_sched.stats().get_rejected_jobs(), 1);
    release.wait();
    assert_eq!(holder.join().ok(), Some(7));
    assert_eq!(gate_sched.try_run_bounded(|| 42), Some(42));
    let nested_single: usize = clamped.run_bounded(|| {
        clamped.run_bounded(|| {
            let mapped: Vec<usize> = clamped.map_slice_bounded(&[1, 2, 3, 4], |v: &usize| v * 10);
            mapped.into_iter().sum()
        })
    });
    assert_eq!(nested_single, 100);
    let nested_pool: usize = gate_sched.run_bounded(|| {
        gate_sched.run_bounded(|| {
            let mapped: Vec<usize> = gate_sched.map_bounded(vec![2, 4, 6], |v: usize| v * v);
            mapped.into_iter().sum()
        })
    });
    assert_eq!(nested_pool, 56);
    let big_input: Vec<u32> = (0..2_000_u32).collect();
    let mapped_owned: Vec<u64> =
        scheduler.map_bounded(big_input.clone(), |x: u32| u64::from(x) * u64::from(x) + 1);
    let mapped_slice: Vec<u64> =
        scheduler.map_slice_bounded(&big_input, |x: &u32| u64::from(*x) * u64::from(*x) + 1);
    let expected: Vec<u64> = big_input
        .iter()
        .map(|x: &u32| u64::from(*x) * u64::from(*x) + 1)
        .collect();
    assert_eq!(mapped_owned, expected);
    assert_eq!(mapped_slice, expected);
    assert!(
        scheduler
            .map_bounded(Vec::<u32>::new(), |x: u32| x)
            .is_empty()
    );
    let panic_sched: Arc<ParallelScheduler> = Arc::clone(&gate_sched);
    let caught: Result<usize, Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(move || {
        panic_sched.run_bounded(|| -> usize {
            panic!("intentional job panic");
        })
    }));
    assert!(caught.is_err());
    assert_eq!(gate_sched.active_jobs(), 0);
    assert_eq!(gate_sched.run_bounded(|| 123), 123);
    let budget: MemoryBudget = MemoryBudget::new(1_000);
    assert_eq!(scheduler.run_with_budget(&budget, 5, 1_500, || 10), None);
    assert_eq!(
        scheduler.run_with_budget(&budget, 5, 600, || {
            assert_eq!(budget.owner_usage(5), 600);
            77
        }),
        Some(77)
    );
    assert_eq!(budget.owner_usage(5), 0);
    assert_eq!(budget.used_bytes(), 0);
    let single_worker: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(1, 1));
    let sw_active: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let sw_peak: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut sw_handles: Vec<JoinHandle<Vec<u32>>> = Vec::with_capacity(6);
    for _ in 0..6_usize {
        let sched: Arc<ParallelScheduler> = Arc::clone(&single_worker);
        let act: Arc<AtomicUsize> = Arc::clone(&sw_active);
        let pk: Arc<AtomicUsize> = Arc::clone(&sw_peak);
        let h: JoinHandle<Vec<u32>> = thread::spawn(move || {
            sched.map_bounded(vec![1_u32, 2, 3, 4], move |v: u32| {
                let now: usize = act.fetch_add(1, atomic::Ordering::SeqCst) + 1;
                pk.fetch_max(now, atomic::Ordering::SeqCst);
                let mut s: u32 = v;
                for i in 0..2_000_u32 {
                    s = s.wrapping_add(i);
                }
                act.fetch_sub(1, atomic::Ordering::SeqCst);
                s
            })
        });
        sw_handles.push(h);
    }
    for h in sw_handles {
        assert!(h.join().is_ok());
    }
    assert_eq!(sw_peak.load(atomic::Ordering::SeqCst), 1);
    assert_eq!(single_worker.stats().get_completed_jobs(), 6);
}

#[test]
fn sharded_owner_cache_contention_benchmark_scales_over_4x_vs_single_mutex() {
    let threads: usize = 12;
    let ops_per_thread: usize = if cfg!(debug_assertions) {
        4_000
    } else {
        80_000
    };
    let keys_per_owner: u64 = 128;
    let global_cap: u64 = 4_096 * 1_024;
    let owner_cap: u64 = 256 * 1_024;
    let sharded: Arc<ShardedOwnerCache<u64, Arc<[u64; 8]>>> =
        Arc::new(ShardedOwnerCache::new(global_cap, owner_cap));
    type GlobalMutexCache = Arc<Mutex<HashMap<(u64, u64), Arc<[u64; 8]>>>>;
    let global_mutex: GlobalMutexCache = Arc::new(Mutex::new(HashMap::with_capacity(2_048)));
    for t in 0..threads as u64 {
        let payload: Arc<[u64; 8]> = Arc::new([t; 8]);
        for k in 0..keys_per_owner {
            let _ok: bool = sharded.insert(t, k, Arc::clone(&payload), 64);
            if let Ok(mut guard) = global_mutex.lock() {
                guard.insert((t, k), Arc::clone(&payload));
            }
        }
    }
    let mutex_barrier: Arc<Barrier> = Arc::new(Barrier::new(threads + 1));
    let mut mutex_handles: Vec<JoinHandle<u64>> = Vec::with_capacity(threads);
    for t in 0..threads as u64 {
        let shared: GlobalMutexCache = Arc::clone(&global_mutex);
        let gate: Arc<Barrier> = Arc::clone(&mutex_barrier);
        let payload: Arc<[u64; 8]> = Arc::new([t + 1; 8]);
        let handle: JoinHandle<u64> = thread::spawn(move || {
            gate.wait();
            let mut acc: u64 = 0;
            let mut rng: u64 = t.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(7);
            for step in 0..ops_per_thread {
                rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let key: u64 = (rng >> 20) % keys_per_owner;
                if let Ok(mut guard) = shared.lock() {
                    if step % 10 == 0 {
                        guard.insert((t, key), Arc::clone(&payload));
                    } else if let Some(val) = guard.get(&(t, key)) {
                        acc = acc.wrapping_add(val[0]);
                    }
                }
            }
            acc
        });
        mutex_handles.push(handle);
    }
    mutex_barrier.wait();
    let start_mutex: Instant = Instant::now();
    let mut mutex_acc: u64 = 0;
    for handle in mutex_handles {
        mutex_acc = mutex_acc.wrapping_add(handle.join().unwrap_or(0));
    }
    let mutex_ms: f64 = start_mutex.elapsed().as_secs_f64() * 1_000.0;
    let sharded_barrier: Arc<Barrier> = Arc::new(Barrier::new(threads + 1));
    let mut sharded_handles: Vec<JoinHandle<u64>> = Vec::with_capacity(threads);
    for t in 0..threads as u64 {
        let shared: Arc<ShardedOwnerCache<u64, Arc<[u64; 8]>>> = Arc::clone(&sharded);
        let gate: Arc<Barrier> = Arc::clone(&sharded_barrier);
        let payload: Arc<[u64; 8]> = Arc::new([t + 1; 8]);
        let handle: JoinHandle<u64> = thread::spawn(move || {
            gate.wait();
            let mut acc: u64 = 0;
            let mut rng: u64 = t.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(7);
            for step in 0..ops_per_thread {
                rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let key: u64 = (rng >> 20) % keys_per_owner;
                if step % 10 == 0 {
                    let _ok: bool = shared.insert(t, key, Arc::clone(&payload), 64);
                } else if let Some(val) = shared.get(t, &key) {
                    acc = acc.wrapping_add(val[0]);
                }
            }
            acc
        });
        sharded_handles.push(handle);
    }
    sharded_barrier.wait();
    let start_sharded: Instant = Instant::now();
    let mut sharded_acc: u64 = 0;
    for handle in sharded_handles {
        sharded_acc = sharded_acc.wrapping_add(handle.join().unwrap_or(0));
    }
    let sharded_ms: f64 = start_sharded.elapsed().as_secs_f64() * 1_000.0;
    let speedup: f64 = mutex_ms / sharded_ms.max(1e-6);
    black_box((mutex_acc, sharded_acc));
    println!(
        "[bench:concurrency-w7] {} threads x {} ops | single_mutex={:.2}ms sharded_16={:.2}ms speedup={:.2}x hits={} used={}B",
        threads,
        ops_per_thread,
        mutex_ms,
        sharded_ms,
        speedup,
        sharded.hits(),
        sharded.used_bytes()
    );
    let mut exact_sum: u64 = 0;
    for t in 0..threads as u64 {
        exact_sum = exact_sum.saturating_add(sharded.owner_bytes(t));
    }
    assert_eq!(exact_sum, sharded.used_bytes());
    assert_eq!(sharded.hits(), (threads * ops_per_thread * 9 / 10) as u64);
    if !cfg!(debug_assertions) && env::var("DARKROOM_PERF_ASSERT").is_ok() {
        assert!(
            speedup > 4.0,
            "expected >4.0x multi-thread speedup vs single global Mutex, got {:.2}x (mutex={:.2}ms, sharded={:.2}ms)",
            speedup,
            mutex_ms,
            sharded_ms
        );
    }
    let churn_threads: usize = 16;
    let churn_ops: usize = if cfg!(debug_assertions) {
        2_000
    } else {
        40_000
    };
    let churn_cache: Arc<ShardedOwnerCache<u64, u64>> =
        Arc::new(ShardedOwnerCache::new(16 * 4_096, 4_096));
    let churn_barrier: Arc<Barrier> = Arc::new(Barrier::new(churn_threads + 1));
    let mut churn_handles: Vec<JoinHandle<()>> = Vec::with_capacity(churn_threads);
    for t in 0..churn_threads as u64 {
        let shared: Arc<ShardedOwnerCache<u64, u64>> = Arc::clone(&churn_cache);
        let gate: Arc<Barrier> = Arc::clone(&churn_barrier);
        let handle: JoinHandle<()> = thread::spawn(move || {
            gate.wait();
            for step in 0..churn_ops as u64 {
                let _ok: bool = shared.insert(t, step, step.wrapping_mul(3), 128);
                let _hit: Option<u64> = shared.get(t, &step);
            }
        });
        churn_handles.push(handle);
    }
    churn_barrier.wait();
    let start_churn: Instant = Instant::now();
    for handle in churn_handles {
        assert!(handle.join().is_ok());
    }
    let churn_ms: f64 = start_churn.elapsed().as_secs_f64() * 1_000.0;
    let mut churn_sum: u64 = 0;
    for t in 0..churn_threads as u64 {
        let ob: u64 = churn_cache.owner_bytes(t);
        assert_eq!(ob, 4_096);
        churn_sum = churn_sum.saturating_add(ob);
    }
    assert_eq!(churn_sum, churn_cache.used_bytes());
    assert_eq!(churn_cache.used_bytes(), 16 * 4_096);
    println!(
        "[bench:concurrency-w7-churn] {} threads x {} insert+get evict-churn | elapsed={:.2}ms evictions={} used={}B",
        churn_threads,
        churn_ops,
        churn_ms,
        churn_cache.evictions(),
        churn_cache.used_bytes()
    );
}

#[test]
fn memory_budget_reclaim_has_zero_leak_under_same_owner_contention() {
    let iters: usize = if cfg!(debug_assertions) {
        15_000
    } else {
        80_000
    };
    let budget: Arc<MemoryBudget> = Arc::new(MemoryBudget::new(1_000_000));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8_usize {
        let shared: Arc<MemoryBudget> = Arc::clone(&budget);
        let handle: JoinHandle<()> = thread::spawn(move || {
            for _ in 0..iters {
                assert!(shared.try_reserve(0, 64));
                assert_eq!(shared.release(0, 64), 64);
            }
        });
        handles.push(handle);
    }
    for handle in handles {
        assert!(handle.join().is_ok());
    }
    assert_eq!(budget.owner_usage(0), 0);
    assert_eq!(budget.used_bytes(), 0);
    assert_eq!(budget.stats().get_active_owners(), 0);
    let tight: Arc<MemoryBudget> = Arc::new(MemoryBudget::new(4_096));
    let tight_iters: usize = if cfg!(debug_assertions) {
        5_000
    } else {
        30_000
    };
    let mut tight_handles: Vec<JoinHandle<()>> = Vec::with_capacity(16);
    for tid in 0..16_u64 {
        let shared: Arc<MemoryBudget> = Arc::clone(&tight);
        let handle: JoinHandle<()> = thread::spawn(move || {
            let owner: u64 = tid % 4;
            for step in 0..tight_iters {
                if let Some(_guard) = shared.try_reserve_guard(owner, 128) {
                    assert!(shared.used_bytes() <= 4_096);
                }
                if shared.try_reserve(owner, 64) {
                    let _freed: u64 = shared.release(owner, 64);
                }
                if step % 1_000 == 999 {
                    let _purged: u64 = shared.release_owner(owner);
                }
            }
        });
        tight_handles.push(handle);
    }
    for handle in tight_handles {
        assert!(handle.join().is_ok());
    }
    for owner in 0..4_u64 {
        let _purged: u64 = tight.release_owner(owner);
        assert_eq!(tight.owner_usage(owner), 0);
    }
    assert_eq!(tight.used_bytes(), 0);
    assert_eq!(tight.stats().get_active_owners(), 0);
}

#[test]
fn sharded_owner_cache_reclaims_evicted_transient_owners_without_quadratic_slowdown() {
    let cache: ShardedOwnerCache<u64, u64> = ShardedOwnerCache::new(1_024, 512);
    let batch_size: u64 = if cfg!(debug_assertions) { 1_000 } else { 5_000 };
    let batches: u64 = 6;
    let mut batch_ms: Vec<f64> = Vec::with_capacity(batches as usize);
    for b in 0..batches {
        let start_id: u64 = b * batch_size;
        let end_id: u64 = start_id + batch_size;
        let t0: Instant = Instant::now();
        for oid in start_id..end_id {
            assert!(cache.insert(oid, 1, oid, 64));
        }
        batch_ms.push(t0.elapsed().as_secs_f64() * 1_000.0);
    }
    assert!(cache.used_bytes() <= 1_024);
    assert!(cache.active_owner_count() <= 16);
    assert!(cache.len() <= 16);
    let total_owners: u64 = batch_size * batches;
    let mut live_sum: u64 = 0;
    for oid in 0..total_owners {
        live_sum = live_sum.saturating_add(cache.owner_bytes(oid));
    }
    assert_eq!(live_sum, cache.used_bytes());
    let t_scan: Instant = Instant::now();
    for _ in 0..1_000_usize {
        assert!(black_box(cache.active_owner_count()) <= 16);
    }
    let scan_ms: f64 = t_scan.elapsed().as_secs_f64() * 1_000.0;
    let first_ms: f64 = batch_ms[0];
    let last_ms: f64 = batch_ms[(batches - 1) as usize];
    println!(
        "[bench:concurrency-w7-transient] {} transient owners | batch0={:.2}ms batch5={:.2}ms 1000x_active_scan={:.2}ms",
        total_owners, first_ms, last_ms, scan_ms
    );
    if !cfg!(debug_assertions) {
        assert!(
            last_ms <= first_ms * 4.0 + 15.0,
            "transient owner eviction degraded super-linearly: batch0={first_ms:.2}ms batch5={last_ms:.2}ms"
        );
        assert!(
            scan_ms < 20.0,
            "zombie owner_tables entries slowed 1000x active_owner_count to {scan_ms:.2}ms"
        );
    }
    cache.clear();
    assert_eq!(cache.used_bytes(), 0);
    assert_eq!(cache.len(), 0);
    assert_eq!(cache.active_owner_count(), 0);
}

#[test]
fn parallel_scheduler_nested_dual_schedulers_never_deadlock_or_leak_tls() {
    let s1: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(2, 1));
    let s2: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(2, 1));
    let try_res: Option<usize> = s1.run_bounded(|| s2.run_bounded(|| s1.try_run_bounded(|| 42)));
    assert_eq!(try_res, Some(42));
    assert_eq!(s1.stats().get_rejected_jobs(), 0);
    assert_eq!(s1.active_jobs(), 0);
    assert_eq!(s2.active_jobs(), 0);
    type DualOutcome = (usize, Vec<usize>, Vec<usize>);
    let (tx, rx): (mpsc::Sender<DualOutcome>, mpsc::Receiver<DualOutcome>) = mpsc::channel();
    let s1_bg: Arc<ParallelScheduler> = Arc::clone(&s1);
    let s2_bg: Arc<ParallelScheduler> = Arc::clone(&s2);
    let worker: JoinHandle<()> = thread::spawn(move || {
        let nested_val: usize =
            s1_bg.run_bounded(|| s2_bg.run_bounded(|| s1_bg.run_bounded(|| 42)));
        let mapped_slice: Vec<usize> = s1_bg.run_bounded(|| {
            s2_bg.map_slice_bounded(&[1_usize, 2, 3, 4], |x: &usize| {
                let v: usize = *x;
                s1_bg.run_bounded(move || v * 2)
            })
        });
        let mapped_owned: Vec<usize> = s1_bg.run_bounded(|| {
            s2_bg.map_bounded(vec![1_usize, 2, 3, 4], |x: usize| {
                s1_bg.run_bounded(move || x * 3)
            })
        });
        let _sent: Result<(), mpsc::SendError<DualOutcome>> =
            tx.send((nested_val, mapped_slice, mapped_owned));
    });
    let outcome: DualOutcome = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("dual-scheduler nested execution deadlocked");
    assert!(worker.join().is_ok());
    assert_eq!(outcome.0, 42);
    assert_eq!(outcome.1, vec![2, 4, 6, 8]);
    assert_eq!(outcome.2, vec![3, 6, 9, 12]);
    assert_eq!(s1.active_jobs(), 0);
    assert_eq!(s2.active_jobs(), 0);
    let entered: Arc<Barrier> = Arc::new(Barrier::new(2));
    let release: Arc<Barrier> = Arc::new(Barrier::new(2));
    let s1_hold: Arc<ParallelScheduler> = Arc::clone(&s1);
    let ent_c: Arc<Barrier> = Arc::clone(&entered);
    let rel_c: Arc<Barrier> = Arc::clone(&release);
    let holder: JoinHandle<()> = thread::spawn(move || {
        s1_hold.run_bounded(move || {
            ent_c.wait();
            rel_c.wait();
        });
    });
    entered.wait();
    let stale_check: Option<usize> = s2.run_bounded(|| s1.try_run_bounded(|| 99));
    assert_eq!(stale_check, None);
    release.wait();
    assert!(holder.join().is_ok());
    assert_eq!(s1.active_jobs(), 0);
    assert_eq!(s2.active_jobs(), 0);
    let s1_panic: Arc<ParallelScheduler> = Arc::clone(&s1);
    let s2_panic: Arc<ParallelScheduler> = Arc::clone(&s2);
    let unwound: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(move || {
        s1_panic.run_bounded(|| {
            s2_panic.run_bounded(|| {
                panic!("nested scheduler unwind");
            });
        });
    }));
    assert!(unwound.is_err());
    assert_eq!(s1.active_jobs(), 0);
    assert_eq!(s2.active_jobs(), 0);
    let stress_s1: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(4, 2));
    let stress_s2: Arc<ParallelScheduler> = Arc::new(ParallelScheduler::new(2, 1));
    let (stx, srx): (mpsc::Sender<usize>, mpsc::Receiver<usize>) = mpsc::channel();
    let mut stress_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for tid in 0..8_usize {
        let a: Arc<ParallelScheduler> = Arc::clone(&stress_s1);
        let b: Arc<ParallelScheduler> = Arc::clone(&stress_s2);
        let tx_c: mpsc::Sender<usize> = stx.clone();
        let h: JoinHandle<()> = thread::spawn(move || {
            let mut total: usize = 0;
            for iter in 0..16_usize {
                let slice: [usize; 4] =
                    [tid + iter, tid + iter + 1, tid + iter + 2, tid + iter + 3];
                let part: Vec<usize> = a.run_bounded(|| {
                    b.run_bounded(|| {
                        a.map_slice_bounded(&slice, |v: &usize| {
                            let val: usize = *v;
                            b.run_bounded(move || val * 2)
                        })
                    })
                });
                total = total.saturating_add(part.into_iter().sum::<usize>());
            }
            let _ok: Result<(), mpsc::SendError<usize>> = tx_c.send(total);
        });
        stress_handles.push(h);
    }
    drop(stx);
    for _ in 0..8_usize {
        assert!(srx.recv_timeout(Duration::from_secs(5)).is_ok());
    }
    for h in stress_handles {
        assert!(h.join().is_ok());
    }
    assert_eq!(stress_s1.active_jobs(), 0);
    assert_eq!(stress_s2.active_jobs(), 0);
}
