use super::*;

fn solid_rgba_frame(width: u32, height: u32, rgba: [f32; 4]) -> Arc<Rgba32FImage> {
    Arc::new(Rgba32FImage::from_pixel(width, height, Rgba(rgba)))
}

fn gradient_rgba_frame(width: u32, height: u32, seed: f32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let fx: f32 = x as f32 / width.max(1) as f32;
            let fy: f32 = y as f32 / height.max(1) as f32;
            let r: f32 = (0.1 + 0.7 * fx + 0.05 * seed).clamp(0.0, 1.0);
            let g: f32 = (0.15 + 0.65 * fy + 0.03 * seed).clamp(0.0, 1.0);
            let b: f32 = (0.2 + 0.5 * (1.0 - fx) + 0.02 * seed).clamp(0.0, 1.0);
            img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    img
}

fn assert_frames_bit_exact(actual: &Rgba32FImage, expected: &Rgba32FImage) {
    assert_eq!(actual.dimensions(), expected.dimensions());
    let a: &[f32] = actual.as_raw();
    let e: &[f32] = expected.as_raw();
    assert_eq!(a.len(), e.len());
    for (idx, (&va, &ve)) in a.iter().zip(e.iter()).enumerate() {
        assert_eq!(
            va.to_bits(),
            ve.to_bits(),
            "pixel mismatch at raw index {idx}: actual={va} expected={ve}"
        );
    }
}

#[test]
fn workspace_cache_sharding_byte_accounting_epoch_and_evict_project() {
    let frame_bytes: usize = 32 * 32 * 4 * 4;
    let cache: VideoWorkspaceCache = VideoWorkspaceCache::new(frame_bytes * 10, frame_bytes * 6);
    assert_eq!(cache.shard_count(), 16);
    assert_eq!(cache.used_bytes(), 0);
    assert_eq!(cache.entry_count(), 0);
    assert_eq!(cache.hits(), 0);
    assert_eq!(cache.misses(), 0);

    assert!(cache.get(1, 0, 100).is_none());
    assert_eq!(cache.misses(), 1);

    let f1: Arc<Rgba32FImage> = solid_rgba_frame(32, 32, [0.2, 0.4, 0.6, 1.0]);
    let f2: Arc<Rgba32FImage> = solid_rgba_frame(32, 32, [0.8, 0.3, 0.1, 1.0]);
    let f3: Arc<Rgba32FImage> = solid_rgba_frame(32, 32, [0.1, 0.9, 0.2, 1.0]);

    assert!(cache.insert(1, 0, 100, Arc::clone(&f1)));
    assert!(cache.insert(1, 1, 100, Arc::clone(&f2)));
    assert!(cache.insert(2, 0, 100, Arc::clone(&f3)));

    assert_eq!(cache.used_bytes(), frame_bytes * 3);
    assert_eq!(cache.entry_count(), 3);
    assert_eq!(cache.project_bytes(1), frame_bytes * 2);
    assert_eq!(cache.project_bytes(2), frame_bytes);

    let h1: Arc<Rgba32FImage> = cache.get(1, 0, 100).unwrap();
    let h2: Arc<Rgba32FImage> = cache.get(1, 1, 100).unwrap();
    let h3: Arc<Rgba32FImage> = cache.get(2, 0, 100).unwrap();
    assert!(Arc::ptr_eq(&h1, &f1));
    assert!(Arc::ptr_eq(&h2, &f2));
    assert!(Arc::ptr_eq(&h3, &f3));
    assert_eq!(cache.hits(), 3);

    let replacement: Arc<Rgba32FImage> = solid_rgba_frame(32, 32, [0.5, 0.5, 0.5, 1.0]);
    assert!(cache.insert(1, 1, 100, Arc::clone(&replacement)));
    assert_eq!(cache.used_bytes(), frame_bytes * 3);
    assert_eq!(cache.project_bytes(1), frame_bytes * 2);
    assert!(Arc::ptr_eq(&cache.get(1, 1, 100).unwrap(), &replacement));

    let stale_evicted: usize = cache.evict_project_before_epoch(1, 1);
    assert_eq!(stale_evicted, 1);
    assert!(cache.get(1, 0, 100).is_none());
    assert!(cache.get(1, 1, 100).is_some());
    assert_eq!(cache.project_bytes(1), frame_bytes);
    assert_eq!(cache.used_bytes(), frame_bytes * 2);

    let evicted_p1: usize = cache.evict_project(1);
    assert_eq!(evicted_p1, 1);
    assert_eq!(cache.project_bytes(1), 0);
    assert_eq!(cache.project_bytes(2), frame_bytes);
    assert_eq!(cache.used_bytes(), frame_bytes);
    assert!(cache.get(2, 0, 100).is_some());

    let st: WorkspaceCacheStats = cache.stats();
    assert_eq!(st.get_used_bytes(), frame_bytes);
    assert_eq!(st.get_entry_count(), 1);
    assert_eq!(st.get_hits(), 6);
    assert_eq!(st.get_misses(), 2);
    assert_eq!(st.get_max_bytes(), frame_bytes * 10);
    assert_eq!(st.get_max_project_bytes(), frame_bytes * 6);

    cache.clear();
    assert_eq!(cache.used_bytes(), 0);
    assert_eq!(cache.entry_count(), 0);
    assert_eq!(cache.project_bytes(2), 0);
    assert_eq!(cache.hits(), 0);
    assert_eq!(cache.misses(), 0);
}

#[test]
fn workspace_cache_fair_per_project_quota_prevents_noisy_neighbor_eviction() {
    let frame_bytes: usize = 32 * 32 * 4 * 4;
    for max_project_mult in [6usize, 16usize] {
        let cache: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(
            frame_bytes * 16,
            frame_bytes * max_project_mult,
        ));
        let proj_b: u64 = 200;
        let proj_a: u64 = 100;
        for i in 0..4u64 {
            let f: Arc<Rgba32FImage> =
                solid_rgba_frame(32, 32, [0.1 * (i as f32 + 1.0), 0.7, 0.2, 1.0]);
            assert!(cache.insert(proj_b, 0, i * 33, f));
        }
        assert_eq!(cache.project_bytes(proj_b), frame_bytes * 4);

        let mut handles: Vec<JoinHandle<()>> = Vec::new();
        for tid in 0..4u64 {
            let c: Arc<VideoWorkspaceCache> = Arc::clone(&cache);
            handles.push(thread::spawn(move || {
                for step in 0..24u64 {
                    let ts: u64 = tid * 1000 + step * 33;
                    let f: Arc<Rgba32FImage> =
                        solid_rgba_frame(32, 32, [0.9, (step as f32) * 0.01, 0.1, 1.0]);
                    let _: bool = c.insert(proj_a, 0, ts, f);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        assert!(cache.used_bytes() <= frame_bytes * 16);
        assert!(cache.project_bytes(proj_a) <= frame_bytes * max_project_mult);
        assert_eq!(cache.project_bytes(proj_b), frame_bytes * 4);
        for i in 0..4u64 {
            assert!(
                cache.get(proj_b, 0, i * 33).is_some(),
                "noisy neighbor evicted project B frame {i} (max_project_mult={max_project_mult})"
            );
        }
    }
}

#[test]
fn workspace_cache_edge_cases_and_16_thread_concurrent_stress() {
    let frame_bytes: usize = 16 * 16 * 4 * 4;
    let zero_cache: VideoWorkspaceCache = VideoWorkspaceCache::new(0, 0);
    assert!(!zero_cache.insert(1, 0, 0, solid_rgba_frame(16, 16, [1.0, 0.0, 0.0, 1.0])));
    assert_eq!(zero_cache.used_bytes(), 0);
    assert_eq!(zero_cache.entry_count(), 0);

    let default_cache: VideoWorkspaceCache = VideoWorkspaceCache::default();
    assert!(!default_cache.insert(1, 0, 0, Arc::new(Rgba32FImage::new(0, 0))));
    assert_eq!(default_cache.entry_count(), 0);

    let tiny_cache: VideoWorkspaceCache =
        VideoWorkspaceCache::new(frame_bytes * 2, frame_bytes * 8);
    assert_eq!(tiny_cache.stats().get_max_project_bytes(), frame_bytes * 2);
    let tight_cache: VideoWorkspaceCache = VideoWorkspaceCache::new(frame_bytes * 2, frame_bytes);
    assert!(tight_cache.insert(1, 0, 10, solid_rgba_frame(16, 16, [0.2, 0.2, 0.2, 1.0])));
    let huge: Arc<Rgba32FImage> = solid_rgba_frame(64, 64, [0.9, 0.9, 0.9, 1.0]);
    assert!(!tight_cache.insert(2, 0, 10, huge));
    assert!(tight_cache.get(1, 0, 10).is_some());
    assert_eq!(tight_cache.used_bytes(), frame_bytes);

    let max_bytes: usize = frame_bytes * 64;
    let max_proj: usize = frame_bytes * 24;
    let stress_cache: Arc<VideoWorkspaceCache> =
        Arc::new(VideoWorkspaceCache::new(max_bytes, max_proj));
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for tid in 0..16u64 {
        let c: Arc<VideoWorkspaceCache> = Arc::clone(&stress_cache);
        handles.push(thread::spawn(move || {
            let pid: u64 = (tid % 4) + 1;
            for step in 0..120u64 {
                let epoch: u64 = step / 40;
                let ts: u64 = ((tid * 7 + step) % 48) * 33;
                let frame: Arc<Rgba32FImage> = solid_rgba_frame(
                    16,
                    16,
                    [pid as f32 * 0.2, (step % 10) as f32 * 0.1, 0.5, 1.0],
                );
                let _: bool = c.insert(pid, epoch, ts, frame);
                let _: Option<Arc<Rgba32FImage>> = c.get(pid, epoch, ts);
                if step % 37 == 0 {
                    let _: usize = c.evict_project_before_epoch(pid, epoch);
                }
                assert!(c.used_bytes() <= max_bytes);
                assert!(c.project_bytes(pid) <= max_proj);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }

    let sum_projects: usize = (1..=4u64)
        .map(|pid: u64| stress_cache.project_bytes(pid))
        .sum();
    assert_eq!(sum_projects, stress_cache.used_bytes());
    assert!(stress_cache.used_bytes() <= max_bytes);
    for pid in 1..=4u64 {
        let _: usize = stress_cache.evict_project(pid);
    }
    assert_eq!(stress_cache.used_bytes(), 0);
    assert_eq!(stress_cache.entry_count(), 0);
}

#[test]
fn video_session_shared_cache_attach_invalidation_clone_and_standalone_compat() {
    let mut standalone: VideoSession =
        VideoSession::new(TimelineProject::new("Standalone".to_string(), 32, 24, 30.0));
    let t0: u64 = standalone.get_project().get_video_tracks()[0].get_id();
    let _: u64 = standalone
        .add_video_clip(
            t0,
            VideoClip::with_kind(
                0,
                "Base".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.25, 0.5, 0.75, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    let s1: Arc<Rgba32FImage> = standalone.render_frame_cached_at(0.5).unwrap();
    let s2: Arc<Rgba32FImage> = standalone.render_frame_cached_at(0.5).unwrap();
    assert!(Arc::ptr_eq(&s1, &s2));
    assert_eq!(standalone.get_render_cache().get_hits(), 1);

    let frame_bytes: usize = 32 * 24 * 4 * 4;
    let shared: Arc<VideoWorkspaceCache> =
        Arc::new(VideoWorkspaceCache::new(frame_bytes * 16, frame_bytes * 8));

    let mut sess_a: VideoSession =
        VideoSession::new(TimelineProject::new("ProjA".to_string(), 32, 24, 30.0));
    let ta: u64 = sess_a.get_project().get_video_tracks()[0].get_id();
    let clip_a: u64 = sess_a
        .add_video_clip(
            ta,
            VideoClip::with_kind(
                0,
                "Red".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.8, 0.1, 0.1, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    sess_a.attach_shared_cache(Arc::clone(&shared));

    let mut sess_b: VideoSession = sess_a.clone();
    assert_ne!(sess_a.get_project_id(), sess_b.get_project_id());
    assert!(sess_b.try_get_shared_cache().is_some());

    let fa1: Arc<Rgba32FImage> = sess_a.render_frame_cached_at(0.5).unwrap();
    let fa2: Arc<Rgba32FImage> = sess_a.render_frame_cached_at(0.5).unwrap();
    assert!(Arc::ptr_eq(&fa1, &fa2));
    assert_eq!(shared.project_bytes(sess_a.get_project_id()), frame_bytes);
    assert!(
        shared
            .get(sess_a.get_project_id(), sess_a.get_cache_epoch(), 500)
            .is_some()
    );

    let fb1: Arc<Rgba32FImage> = sess_b.render_frame_cached_at(0.5).unwrap();
    assert_eq!(shared.project_bytes(sess_b.get_project_id()), frame_bytes);
    assert_eq!(shared.used_bytes(), frame_bytes * 2);

    let epoch_before: u64 = sess_a.get_cache_epoch();
    sess_a
        .mutate_clip(clip_a, |c: &mut VideoClip| {
            c.set_kind(ClipKind::SolidColor {
                rgba: [0.1, 0.9, 0.1, 1.0],
            });
        })
        .unwrap();
    assert!(sess_a.get_cache_epoch() > epoch_before);
    assert_eq!(shared.project_bytes(sess_a.get_project_id()), 0);
    assert_eq!(shared.project_bytes(sess_b.get_project_id()), frame_bytes);

    let fa3: Arc<Rgba32FImage> = sess_a.render_frame_cached_at(0.5).unwrap();
    assert!(fa3.get_pixel(16, 12).0[1] > 0.85);
    assert!(fb1.get_pixel(16, 12).0[0] > 0.75);
    let fb2: Arc<Rgba32FImage> = sess_b.render_frame_cached_at(0.5).unwrap();
    assert!(Arc::ptr_eq(&fb1, &fb2));

    sess_a.detach_shared_cache();
    assert!(sess_a.try_get_shared_cache().is_none());
    assert_eq!(shared.project_bytes(sess_a.get_project_id()), 0);
    assert_eq!(shared.project_bytes(sess_b.get_project_id()), frame_bytes);
}

#[test]
fn render_frames_parallel_and_render_timelines_parallel_bit_exact_and_edge_cases() {
    let mut sessions: Vec<VideoSession> = Vec::new();
    let shared: Arc<VideoWorkspaceCache> =
        Arc::new(VideoWorkspaceCache::new(32 * 1024 * 1024, 8 * 1024 * 1024));
    let cube_lut: String =
        "TITLE \"TestWarm\"\nLUT_3D_SIZE 2\n0.0 0.0 0.0\n1.0 0.0 0.0\n0.0 0.9 0.0\n1.0 0.9 0.0\n0.0 0.0 0.8\n1.0 0.0 0.8\n0.0 0.9 0.8\n1.0 0.9 0.8\n"
            .to_string();

    for idx in 0..4usize {
        let mut sess: VideoSession = VideoSession::new(TimelineProject::new(
            format!("MultiProj{idx}"),
            48,
            32,
            24.0,
        ));
        let mut frames: Vec<Rgba32FImage> = Vec::new();
        for f in 0..24u32 {
            frames.push(gradient_rgba_frame(48, 32, (idx * 24 + f as usize) as f32));
        }
        sess.register_memory_source("seq".to_string(), frames);
        let tid: u64 = sess.get_project().get_video_tracks()[0].get_id();
        let mut clip: VideoClip = VideoClip::with_kind(
            0,
            "Clip".to_string(),
            ClipKind::MemoryFrames {
                source_id: "seq".to_string(),
                fps: 24.0,
            },
            0.0,
            0.0,
            1.0,
        );
        clip.get_mut_grade()
            .get_mut_adjustments()
            .set_exposure((idx as f32 - 1.5) * 0.25);
        if idx % 2 == 1 {
            clip.get_mut_grade().set_lut_cube(Some(cube_lut.clone()));
        }
        clip.set_keyframe(
            AnimParam::Opacity,
            ScalarKeyframe::new(0.0, 0.5, KeyframeInterp::Linear),
        );
        clip.set_keyframe(
            AnimParam::Opacity,
            ScalarKeyframe::new(1.0, 1.0, KeyframeInterp::Linear),
        );
        if idx == 2 {
            clip.get_mut_effects()
                .push(VideoEffect::GaussianBlur { radius: 2.0 });
        }
        let _: u64 = sess.add_video_clip(tid, clip).unwrap();
        sess.attach_shared_cache(Arc::clone(&shared));
        sessions.push(sess);
    }

    assert!(sessions[0].render_frames_parallel(&[]).unwrap().is_empty());
    assert!(
        VideoSession::render_timelines_parallel(&[])
            .unwrap()
            .is_empty()
    );
    assert!(sessions[0].render_frames_parallel(&[f64::NAN]).is_err());
    assert!(sessions[0].render_frames_parallel(&[-0.25]).is_err());
    assert!(VideoSession::render_timelines_parallel(&[(&sessions[0], -1.0)]).is_err());

    let timestamps: Vec<f64> = vec![0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875];
    let mut expected_single: Vec<Rgba32FImage> = Vec::new();
    for &t in &timestamps {
        expected_single.push(sessions[1].render_frame_at(t).unwrap());
    }
    let parallel_single: Vec<Rgba32FImage> =
        sessions[1].render_frames_parallel(&timestamps).unwrap();
    assert_eq!(parallel_single.len(), expected_single.len());
    for (act, exp) in parallel_single.iter().zip(expected_single.iter()) {
        assert_frames_bit_exact(act, exp);
    }

    let hits_before: u64 = shared.hits();
    let misses_before: u64 = shared.misses();
    let parallel_cached: Vec<Rgba32FImage> =
        sessions[1].render_frames_parallel(&timestamps).unwrap();
    assert_eq!(shared.hits(), hits_before + timestamps.len() as u64);
    assert_eq!(shared.misses(), misses_before);
    for (act, exp) in parallel_cached.iter().zip(expected_single.iter()) {
        assert_frames_bit_exact(act, exp);
    }

    let mut expected_multi: Vec<Rgba32FImage> = Vec::new();
    let req_times: [f64; 4] = [0.1, 0.3, 0.5, 0.7];
    for (idx, &t) in req_times.iter().enumerate() {
        expected_multi.push(sessions[idx].render_frame_at(t).unwrap());
    }
    let requests: Vec<(&VideoSession, f64)> = vec![
        (&sessions[0], req_times[0]),
        (&sessions[1], req_times[1]),
        (&sessions[2], req_times[2]),
        (&sessions[3], req_times[3]),
    ];
    let parallel_multi: Vec<Rgba32FImage> =
        VideoSession::render_timelines_parallel(&requests).unwrap();
    assert_eq!(parallel_multi.len(), 4);
    for (act, exp) in parallel_multi.iter().zip(expected_multi.iter()) {
        assert_frames_bit_exact(act, exp);
    }
    for sess in &sessions {
        assert!(shared.project_bytes(sess.get_project_id()) > 0);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn streaming_decoder_pool_canonical_key_lease_return_bounds_eviction_and_concurrent_scrub() {
    let media: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media).exists() {
        return;
    }
    let alias_media: String =
        "/Users/vshengbro/Movies/euv-gta-ride-20261226/./ride.mp4".to_string();

    let pool_zero_clamp: StreamingDecoderPool = StreamingDecoderPool::new(0);
    assert_eq!(pool_zero_clamp.get_max_decoders(), 1);
    assert!(
        pool_zero_clamp
            .lease("/nonexistent_wave7_video.mp4", 64, 64, 30.0, 0.0)
            .is_err()
    );
    assert_eq!(pool_zero_clamp.active_leases(), 0);

    let pool: Arc<StreamingDecoderPool> = Arc::new(StreamingDecoderPool::new(2));
    assert_eq!(pool.get_max_decoders(), 2);
    assert_eq!(pool.idle_count(), 0);
    assert_eq!(pool.active_leases(), 0);

    let f0: Arc<Rgba32FImage> = pool.decode_frame(media, 0.0, 30.0, 320, 180).unwrap();
    assert_eq!(f0.dimensions(), (320, 180));
    assert_eq!(pool.total_spawns(), 1);
    assert_eq!(pool.idle_count(), 1);
    assert_eq!(pool.active_leases(), 0);

    let f1: Arc<Rgba32FImage> = pool
        .decode_frame(&alias_media, 1.0 / 30.0, 30.0, 320, 180)
        .unwrap();
    assert_eq!(f1.dimensions(), (320, 180));
    assert_eq!(pool.total_spawns(), 1);
    assert!(pool.total_reuses() >= 1);
    assert_eq!(pool.idle_count(), 1);

    let d1: StreamingDecoder = pool.lease(media, 320, 180, 30.0, 0.1).unwrap();
    let d2: StreamingDecoder = pool.lease(media, 320, 180, 30.0, 2.0).unwrap();
    let d3: StreamingDecoder = pool.lease(media, 320, 180, 30.0, 4.0).unwrap();
    assert_eq!(pool.active_leases(), 3);
    drop(d3);
    assert_eq!(pool.active_leases(), 2);
    pool.release(d1);
    pool.release(d2);
    assert_eq!(pool.active_leases(), 0);
    assert!(pool.idle_count() <= 2);

    let extra: StreamingDecoder = pool.lease(media, 640, 360, 30.0, 0.0).unwrap();
    pool.release(extra);
    assert!(pool.idle_count() <= 2);
    assert!(pool.total_evictions() >= 1);

    let evicted_keep: usize = pool.evict_idle(1);
    assert!(evicted_keep >= 1);
    assert_eq!(pool.idle_count(), 1);

    let evicted_age: usize = pool.evict_idle_older_than(0);
    assert_eq!(evicted_age, 1);
    assert_eq!(pool.idle_count(), 0);

    let _: Arc<Rgba32FImage> = pool.decode_frame(media, 0.5, 30.0, 320, 180).unwrap();
    assert_eq!(pool.idle_count(), 1);
    let closed: usize = pool.close_all();
    assert_eq!(closed, 1);
    assert_eq!(pool.idle_count(), 0);

    let concurrent_pool: Arc<StreamingDecoderPool> = Arc::new(StreamingDecoderPool::new(3));
    let decoded_ok: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for tid in 0..8usize {
        let p: Arc<StreamingDecoderPool> = Arc::clone(&concurrent_pool);
        let ok_cnt: Arc<AtomicUsize> = Arc::clone(&decoded_ok);
        handles.push(thread::spawn(move || {
            let base: f64 = (tid as f64) * 1.5;
            for step in 0..4usize {
                let t: f64 = base + (step as f64) / 30.0;
                let frame: Arc<Rgba32FImage> = p.decode_frame(media, t, 30.0, 320, 180).unwrap();
                assert_eq!(frame.dimensions(), (320, 180));
                let _: usize = ok_cnt.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(decoded_ok.load(Ordering::Relaxed), 32);
    assert_eq!(concurrent_pool.active_leases(), 0);
    assert!(concurrent_pool.idle_count() <= 3);
    assert!(concurrent_pool.peak_active_leases() <= 3);
    assert!(concurrent_pool.total_reuses() > 0);
    let _: usize = concurrent_pool.close_all();
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn benchmark_wave7_multiproj_4_projects_1080p_ride_mp4_pool_reuse_and_parallel_render() {
    let media: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media).exists() {
        return;
    }
    let shared_cache: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(
        512 * 1024 * 1024,
        160 * 1024 * 1024,
    ));
    let shared_pool: Arc<StreamingDecoderPool> = Arc::new(StreamingDecoderPool::new(4));

    let mut sessions: Vec<VideoSession> = Vec::new();
    let starts: [f64; 4] = [0.0, 3.0, 6.0, 9.0];
    let exposures: [f32; 4] = [0.0, 0.35, -0.25, 0.15];
    for idx in 0..4usize {
        let mut sess: VideoSession = VideoSession::new(TimelineProject::new(
            format!("RideProj{idx}"),
            1920,
            1080,
            30.0,
        ));
        let tid: u64 = sess.get_project().get_video_tracks()[0].get_id();
        let mut clip: VideoClip = VideoClip::from_video(
            0,
            format!("Ride{idx}"),
            media.to_string(),
            0.0,
            starts[idx],
            starts[idx] + 5.0,
        );
        clip.get_mut_grade()
            .get_mut_adjustments()
            .set_exposure(exposures[idx]);
        let _: u64 = sess.add_video_clip(tid, clip).unwrap();
        sess.attach_shared_cache(Arc::clone(&shared_cache));
        sess.attach_stream_pool(Arc::clone(&shared_pool));
        sessions.push(sess);
    }

    let ticks: usize = 10;
    let t_par: Instant = Instant::now();
    for tick in 0..ticks {
        let t: f64 = tick as f64 / 30.0;
        let reqs: Vec<(&VideoSession, f64)> = vec![
            (&sessions[0], t),
            (&sessions[1], t),
            (&sessions[2], t),
            (&sessions[3], t),
        ];
        let frames: Vec<Rgba32FImage> = VideoSession::render_timelines_parallel(&reqs).unwrap();
        assert_eq!(frames.len(), 4);
        for frame in &frames {
            assert_eq!(frame.dimensions(), (1920, 1080));
        }
    }
    let par_ms: f64 = t_par.elapsed().as_secs_f64() * 1000.0;
    let total_frames: usize = ticks * 4;
    let par_fps: f64 = total_frames as f64 / (par_ms / 1000.0).max(1.0e-6);
    let seq_phase_spawns: u64 = shared_pool.total_spawns();
    let seq_phase_reuses: u64 = shared_pool.total_reuses();

    assert_eq!(seq_phase_spawns, 4);
    assert_eq!(seq_phase_reuses, (total_frames - 4) as u64);
    assert!(shared_pool.idle_count() <= 4);
    assert_eq!(shared_pool.active_leases(), 0);
    assert!(shared_pool.peak_active_leases() <= 4);
    assert!(shared_cache.used_bytes() <= 512 * 1024 * 1024);
    for sess in &sessions {
        assert!(shared_cache.project_bytes(sess.get_project_id()) <= 160 * 1024 * 1024);
    }

    let hot_start_tick: usize = ticks - 4;
    let hot_frames: usize = (ticks - hot_start_tick) * 4;
    let hits_before: u64 = shared_cache.hits();
    let t_hot: Instant = Instant::now();
    for tick in hot_start_tick..ticks {
        let t: f64 = tick as f64 / 30.0;
        let reqs: Vec<(&VideoSession, f64)> = vec![
            (&sessions[0], t),
            (&sessions[1], t),
            (&sessions[2], t),
            (&sessions[3], t),
        ];
        let frames: Vec<Rgba32FImage> = VideoSession::render_timelines_parallel(&reqs).unwrap();
        assert_eq!(frames.len(), 4);
    }
    let hot_ms: f64 = t_hot.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(shared_cache.hits() - hits_before, hot_frames as u64);

    let scrub_times: Vec<f64> = vec![0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5];
    let t_strip: Instant = Instant::now();
    let strip: Vec<Rgba32FImage> = sessions[0].render_frames_parallel(&scrub_times).unwrap();
    let strip_ms: f64 = t_strip.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(strip.len(), scrub_times.len());

    let p0: u64 = sessions[0].get_project_id();
    let p1: u64 = sessions[1].get_project_id();
    assert!(shared_cache.project_bytes(p0) > 0);
    assert!(shared_cache.project_bytes(p1) > 0);
    let evicted: usize = sessions[0].evict_shared_cache();
    assert!(evicted > 0);
    assert_eq!(shared_cache.project_bytes(p0), 0);
    assert!(shared_cache.project_bytes(p1) > 0);

    let st: WorkspaceCacheStats = shared_cache.stats();
    println!(
        "[WAVE7_BENCH] 4-proj 1080p ({total_frames} frames): cold_par={par_ms:.2}ms ({par_fps:.1}fps), seq_spawns={seq_phase_spawns}, seq_reuses={seq_phase_reuses}, hot_cache_{hot_frames}={hot_ms:.2}ms ({:.3}ms/frame), filmstrip_8={strip_ms:.2}ms, pool_spawns={}, pool_reuses={}, pool_peak={}, cache_hits={}, cache_used_mb={:.1}",
        hot_ms / hot_frames as f64,
        shared_pool.total_spawns(),
        shared_pool.total_reuses(),
        shared_pool.peak_active_leases(),
        st.get_hits(),
        st.get_used_bytes() as f64 / (1024.0 * 1024.0),
    );
    let _: usize = shared_pool.close_all();
}

#[test]
fn video_session_drop_and_attach_swap_evict_shared_cache_without_orphan_poisoning() {
    let frame_bytes: usize = 32 * 24 * 4 * 4;
    let cap: usize = frame_bytes * 20;
    let shared: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(cap, cap));

    for i in 0..10u32 {
        let mut s: VideoSession =
            VideoSession::new(TimelineProject::new(format!("TempDrop{i}"), 32, 24, 30.0));
        let tid: u64 = s.get_project().get_video_tracks()[0].get_id();
        let _: u64 = s
            .add_video_clip(
                tid,
                VideoClip::with_kind(
                    0,
                    "C".to_string(),
                    ClipKind::SolidColor {
                        rgba: [0.1 * (i as f32 + 1.0), 0.3, 0.5, 1.0],
                    },
                    0.0,
                    0.0,
                    2.0,
                ),
            )
            .unwrap();
        s.attach_shared_cache(Arc::clone(&shared));
        let _: Arc<Rgba32FImage> = s.render_frame_cached_at(0.1).unwrap();
    }

    assert_eq!(shared.used_bytes(), 0);
    assert_eq!(shared.entry_count(), 0);

    let mut live: VideoSession =
        VideoSession::new(TimelineProject::new("Live".to_string(), 32, 24, 30.0));
    let tid: u64 = live.get_project().get_video_tracks()[0].get_id();
    let _: u64 = live
        .add_video_clip(
            tid,
            VideoClip::with_kind(
                0,
                "LiveClip".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.4, 0.6, 0.8, 1.0],
                },
                0.0,
                0.0,
                5.0,
            ),
        )
        .unwrap();
    live.attach_shared_cache(Arc::clone(&shared));
    for step in 0..40u32 {
        let t: f64 = f64::from(step) * 0.05;
        let _: Arc<Rgba32FImage> = live.render_frame_cached_at(t).unwrap();
    }
    assert_eq!(shared.entry_count(), 20);
    assert_eq!(shared.project_bytes(live.get_project_id()), cap);

    let c1: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(cap, cap));
    let c2: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(cap, cap));
    live.attach_shared_cache(Arc::clone(&c1));
    assert_eq!(shared.used_bytes(), 0);
    let _: Arc<Rgba32FImage> = live.render_frame_cached_at(0.1).unwrap();
    let _: Arc<Rgba32FImage> = live.render_frame_cached_at(0.2).unwrap();
    assert_eq!(c1.entry_count(), 2);
    live.attach_shared_cache(Arc::clone(&c2));
    assert_eq!(c1.used_bytes(), 0);
    assert_eq!(c1.entry_count(), 0);
    let _: Arc<Rgba32FImage> = live.render_frame_cached_at(0.3).unwrap();
    assert_eq!(c2.entry_count(), 1);
    drop(live);
    assert_eq!(c2.used_bytes(), 0);
    assert_eq!(c2.entry_count(), 0);
}

#[test]
fn workspace_cache_concurrent_insert_clear_evict_never_underflows_entry_count() {
    let frame_bytes: usize = 8 * 8 * 4 * 4;
    let max_entries_budget: usize = 32;
    let max_bytes: usize = frame_bytes * max_entries_budget;
    let cache: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(max_bytes, max_bytes));
    let done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let bad_observations: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));

    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for tid in 0..8u64 {
        let c: Arc<VideoWorkspaceCache> = Arc::clone(&cache);
        let d: Arc<AtomicUsize> = Arc::clone(&done);
        handles.push(thread::spawn(move || {
            let pid: u64 = (tid % 4) + 1;
            let frame: Arc<Rgba32FImage> = solid_rgba_frame(8, 8, [0.5, 0.2, 0.8, 1.0]);
            for step in 0..4_000u64 {
                let ts: u64 = ((tid * 13 + step) % 16) * 33;
                let _: bool = c.insert(pid, 0, ts, Arc::clone(&frame));
            }
            let _: usize = d.fetch_add(1, Ordering::Release);
        }));
    }
    for tid in 0..4u64 {
        let c: Arc<VideoWorkspaceCache> = Arc::clone(&cache);
        let d: Arc<AtomicUsize> = Arc::clone(&done);
        handles.push(thread::spawn(move || {
            let mut iter: u64 = 0;
            while d.load(Ordering::Acquire) < 8 {
                if (tid + iter).is_multiple_of(2) {
                    c.clear();
                } else {
                    let _: usize = c.evict_project(((tid + iter) % 4) + 1);
                }
                iter += 1;
            }
        }));
    }
    for _ in 0..4usize {
        let c: Arc<VideoWorkspaceCache> = Arc::clone(&cache);
        let d: Arc<AtomicUsize> = Arc::clone(&done);
        let bad: Arc<AtomicUsize> = Arc::clone(&bad_observations);
        handles.push(thread::spawn(move || {
            while d.load(Ordering::Acquire) < 8 {
                let count: usize = c.entry_count();
                if count > max_entries_budget + 16 {
                    let _: usize = bad.fetch_add(1, Ordering::Relaxed);
                }
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(bad_observations.load(Ordering::Relaxed), 0);
    cache.clear();
    assert_eq!(cache.entry_count(), 0);
    assert_eq!(cache.used_bytes(), 0);
}

#[test]
fn workspace_cache_evicts_over_256_small_frames_to_admit_valid_large_frame() {
    let cap: usize = 557_056;
    let cache: VideoWorkspaceCache = VideoWorkspaceCache::new(cap, cap);
    for idx in 0..400u64 {
        let small: Arc<Rgba32FImage> = solid_rgba_frame(8, 8, [0.1, 0.2, 0.3, 1.0]);
        assert!(cache.insert(1, 0, idx * 10, small));
    }
    assert_eq!(cache.entry_count(), 400);
    assert_eq!(cache.used_bytes(), 400 * 1024);

    let large: Arc<Rgba32FImage> = solid_rgba_frame(256, 128, [0.9, 0.5, 0.1, 1.0]);
    assert!(cache.insert(1, 0, 99_999, Arc::clone(&large)));
    assert!(cache.used_bytes() <= cap);
    let fetched: Arc<Rgba32FImage> = cache.get(1, 0, 99_999).unwrap();
    assert!(Arc::ptr_eq(&fetched, &large));

    let churn_cache: VideoWorkspaceCache = VideoWorkspaceCache::new(16 * 1024, 8 * 1024);
    let tile: Arc<Rgba32FImage> = solid_rgba_frame(8, 8, [0.3, 0.6, 0.9, 1.0]);
    for pid in 1..=2_000u64 {
        assert!(churn_cache.insert(pid, 0, 0, Arc::clone(&tile)));
    }
    assert_eq!(churn_cache.entry_count(), 16);
    assert_eq!(churn_cache.used_bytes(), 16 * 1024);
    let live_sum: usize = (1..=2_000u64)
        .map(|pid: u64| churn_cache.project_bytes(pid))
        .sum();
    assert_eq!(live_sum, 16 * 1024);
}

#[test]
fn workspace_cache_concurrent_evict_project_never_leaks_project_bytes() {
    let tight: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(4 * 1024, 4 * 1024));
    let done: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for tid in 0..4u64 {
        let c: Arc<VideoWorkspaceCache> = Arc::clone(&tight);
        let d: Arc<AtomicUsize> = Arc::clone(&done);
        handles.push(thread::spawn(move || {
            let tile: Arc<Rgba32FImage> = solid_rgba_frame(8, 8, [0.4, 0.5, 0.6, 1.0]);
            for step in 0..2_000u64 {
                let pid: u64 = ((tid + step) % 8) + 1;
                let _: bool = c.insert(pid, 0, (step % 4) * 33, Arc::clone(&tile));
            }
            let _: usize = d.fetch_add(1, Ordering::Release);
        }));
    }
    for tid in 0..4u64 {
        let c: Arc<VideoWorkspaceCache> = Arc::clone(&tight);
        let d: Arc<AtomicUsize> = Arc::clone(&done);
        handles.push(thread::spawn(move || {
            let mut step: u64 = 0;
            while d.load(Ordering::Acquire) < 4 {
                let pid: u64 = ((tid + step) % 8) + 1;
                let _: usize = c.evict_project(pid);
                step += 1;
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    tight.clear();
    assert_eq!(tight.used_bytes(), 0);
    assert_eq!(tight.entry_count(), 0);
    let leaked_tight: usize = (1..=8u64).map(|pid: u64| tight.project_bytes(pid)).sum();
    assert_eq!(leaked_tight, 0);

    let fresh: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(64 * 1024, 64 * 1024));
    let f1: Arc<VideoWorkspaceCache> = Arc::clone(&fresh);
    let h_ins: JoinHandle<()> = thread::spawn(move || {
        let tile: Arc<Rgba32FImage> = solid_rgba_frame(8, 8, [0.2, 0.7, 0.3, 1.0]);
        for pid in 1..=2_000u64 {
            let _: bool = f1.insert(pid, 0, 100, Arc::clone(&tile));
        }
    });
    let f2: Arc<VideoWorkspaceCache> = Arc::clone(&fresh);
    let h_ev: JoinHandle<()> = thread::spawn(move || {
        for pid in 1..=2_000u64 {
            let _: usize = f2.evict_project(pid);
        }
    });
    h_ins.join().unwrap();
    h_ev.join().unwrap();
    fresh.clear();
    assert_eq!(fresh.used_bytes(), 0);
    assert_eq!(fresh.entry_count(), 0);
    let leaked_fresh: usize = (1..=2_000u64)
        .map(|pid: u64| fresh.project_bytes(pid))
        .sum();
    assert_eq!(leaked_fresh, 0);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn streaming_decoder_pool_cross_pool_release_no_deadlock_and_preserves_origin_spawns() {
    let media: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media).exists() {
        return;
    }
    let pa: Arc<StreamingDecoderPool> = Arc::new(StreamingDecoderPool::new(4));
    let pb: Arc<StreamingDecoderPool> = Arc::new(StreamingDecoderPool::new(4));

    let mut dec_a: StreamingDecoder = pa.lease(media, 160, 90, 30.0, 0.0).unwrap();
    let _: Rgba32FImage = dec_a.decode_at(2.0).unwrap();
    assert_eq!(dec_a.get_spawn_count(), 2);
    pb.release(dec_a);
    assert_eq!(pa.total_spawns(), 2);
    assert_eq!(pb.total_spawns(), 0);
    assert_eq!(pa.active_leases(), 0);
    assert_eq!(pb.active_leases(), 0);
    let _: usize = pa.close_all();
    let _: usize = pb.close_all();

    let warm_a: StreamingDecoder = pa.lease(media, 160, 90, 30.0, 0.0).unwrap();
    pa.release(warm_a);
    let warm_b: StreamingDecoder = pb.lease(media, 160, 90, 30.0, 0.0).unwrap();
    pb.release(warm_b);

    let pa_1: Arc<StreamingDecoderPool> = Arc::clone(&pa);
    let pb_1: Arc<StreamingDecoderPool> = Arc::clone(&pb);
    let h1: JoinHandle<()> = thread::spawn(move || {
        for _ in 0..250usize {
            let d: StreamingDecoder = pa_1.lease(media, 160, 90, 30.0, 0.0).unwrap();
            pb_1.release(d);
        }
    });
    let pa_2: Arc<StreamingDecoderPool> = Arc::clone(&pa);
    let pb_2: Arc<StreamingDecoderPool> = Arc::clone(&pb);
    let h2: JoinHandle<()> = thread::spawn(move || {
        for _ in 0..250usize {
            let d: StreamingDecoder = pb_2.lease(media, 160, 90, 30.0, 0.0).unwrap();
            pa_2.release(d);
        }
    });
    h1.join().unwrap();
    h2.join().unwrap();
    assert_eq!(pa.active_leases(), 0);
    assert_eq!(pb.active_leases(), 0);
    let _: usize = pa.close_all();
    let _: usize = pb.close_all();
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn streaming_decoder_pool_bounds_active_plus_idle_and_reuses_native_zero_dims() {
    let media: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media).exists() {
        return;
    }
    let pool_one: StreamingDecoderPool = StreamingDecoderPool::new(1);
    let d1: StreamingDecoder = pool_one.lease(media, 160, 90, 30.0, 0.0).unwrap();
    let d2: StreamingDecoder = pool_one.lease(media, 160, 90, 30.0, 1.0).unwrap();
    assert_eq!(pool_one.active_leases(), 2);
    pool_one.release(d1);
    assert_eq!(pool_one.active_leases(), 1);
    assert_eq!(pool_one.idle_count(), 0);
    assert!(pool_one.active_leases() + pool_one.idle_count() <= 1);
    pool_one.release(d2);
    assert_eq!(pool_one.active_leases(), 0);
    assert_eq!(pool_one.idle_count(), 1);
    let _: usize = pool_one.close_all();

    let native_pool: StreamingDecoderPool = StreamingDecoderPool::new(2);
    let f0: Arc<Rgba32FImage> = native_pool.decode_frame(media, 0.0, 30.0, 0, 0).unwrap();
    assert_eq!(f0.dimensions(), (1920, 1080));
    let f1: Arc<Rgba32FImage> = native_pool
        .decode_frame(media, 1.0 / 30.0, 30.0, 0, 0)
        .unwrap();
    assert_eq!(f1.dimensions(), (1920, 1080));
    assert_eq!(native_pool.total_spawns(), 1);
    assert!(native_pool.total_reuses() >= 1);
    assert_eq!(native_pool.idle_count(), 1);
    let _: usize = native_pool.close_all();
}
