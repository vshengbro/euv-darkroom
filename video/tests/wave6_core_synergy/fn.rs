use super::*;

fn synth_textured_frame(
    w: u32,
    h: u32,
    shift_x: f32,
    shift_y: f32,
    gain: f32,
    bias: f32,
) -> Rgba32FImage {
    Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let sx: f32 = x as f32 - shift_x;
        let sy: f32 = y as f32 - shift_y;
        let g1: f32 =
            (-((sx - w as f32 * 0.35).powi(2) + (sy - h as f32 * 0.40).powi(2)) / 64.0).exp();
        let g2: f32 =
            (-((sx - w as f32 * 0.68).powi(2) + (sy - h as f32 * 0.62).powi(2)) / 80.0).exp();
        let wave: f32 = 0.25 * (sx * 0.19).sin() * (sy * 0.17).cos()
            + 0.15 * ((sx + sy) * 0.11).cos()
            + 0.10 * ((sx - 0.7 * sy) * 0.27).sin();
        let base: f32 = (0.35 + 0.55 * g1 + 0.50 * g2 + wave).clamp(0.02, 1.0);
        let v: f32 = (base * gain + bias).max(0.0);
        Rgba([v, v * 0.95, v * 0.9, 1.0])
    })
}

fn synth_warped_similarity(
    base: &Rgba32FImage,
    tx: f32,
    ty: f32,
    rot_deg: f32,
    scale: f32,
    gain: f32,
    bias: f32,
) -> Rgba32FImage {
    let (w, h): (u32, u32) = base.dimensions();
    let cx: f32 = w as f32 * 0.5;
    let cy: f32 = h as f32 * 0.5;
    let (sin_r, cos_r): (f32, f32) = (-rot_deg).to_radians().sin_cos();
    let inv_s: f32 = 1.0 / scale;
    let max_x: f32 = (w - 1) as f32;
    let max_y: f32 = (h - 1) as f32;
    Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let dx: f32 = x as f32 - cx - tx;
        let dy: f32 = y as f32 - cy - ty;
        let sx: f32 = ((cos_r * dx - sin_r * dy) * inv_s + cx).clamp(0.0, max_x);
        let sy: f32 = ((sin_r * dx + cos_r * dy) * inv_s + cy).clamp(0.0, max_y);
        let x0: u32 = (sx.floor() as u32).min(w - 2);
        let y0: u32 = (sy.floor() as u32).min(h - 2);
        let fx: f32 = sx - x0 as f32;
        let fy: f32 = sy - y0 as f32;
        let p00: f32 = base.get_pixel(x0, y0).0[0];
        let p10: f32 = base.get_pixel(x0 + 1, y0).0[0];
        let p01: f32 = base.get_pixel(x0, y0 + 1).0[0];
        let p11: f32 = base.get_pixel(x0 + 1, y0 + 1).0[0];
        let v: f32 =
            (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy;
        let lit: f32 = (v * gain + bias).max(0.0);
        Rgba([lit, lit, lit, 1.0])
    })
}

fn hash_noise(x: u32, y: u32, c: u32) -> f32 {
    let mut h: u32 = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(c.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h as f32 / u32::MAX as f32) * 2.0 - 1.0
}

#[test]
fn fft_phase_correlate_tracker_hits_subpixel_accuracy_under_illumination_change() {
    let w: u32 = 160;
    let h: u32 = 160;
    let true_dx: f32 = 3.35;
    let true_dy: f32 = -2.65;
    let frame0: Rgba32FImage = synth_textured_frame(w, h, 0.0, 0.0, 1.0, 0.0);
    let frame1: Rgba32FImage = synth_textured_frame(w, h, true_dx, true_dy, 2.2, 0.25);
    let mut patch: TrackPatch = TrackPatch::default();
    patch
        .set_x(0.20)
        .set_y(0.20)
        .set_width(0.60)
        .set_height(0.60)
        .set_search_radius(16);
    let pt: TrackPoint = VideoTracker::track_region(&frame0, &frame1, &patch).unwrap();
    let est_dx: f32 = pt.get_dx() * w as f32;
    let est_dy: f32 = pt.get_dy() * h as f32;
    assert!(
        (est_dx - true_dx).abs() < 0.05 && (est_dy - true_dy).abs() < 0.05,
        "expected ({true_dx}, {true_dy}) within 0.05px, got ({est_dx:.4}, {est_dy:.4}) conf={:.3}",
        pt.get_confidence()
    );
    assert!(pt.get_confidence() > 0.7);
    let frame2: Rgba32FImage = synth_textured_frame(w, h, true_dx * 2.0, true_dy * 2.0, 0.65, 0.12);
    let seq: Vec<TrackPoint> =
        VideoTracker::track_sequence(&[frame0.clone(), frame1.clone(), frame2], 30.0, 0.0, &patch)
            .unwrap();
    assert_eq!(seq.len(), 3);
    let seq_dx2: f32 = seq[2].get_dx() * w as f32;
    let seq_dy2: f32 = seq[2].get_dy() * h as f32;
    assert!(
        (seq_dx2 - true_dx * 2.0).abs() < 0.12 && (seq_dy2 - true_dy * 2.0).abs() < 0.12,
        "seq drift too large: ({seq_dx2:.4}, {seq_dy2:.4})"
    );
    let lit_4dof: Rgba32FImage = synth_warped_similarity(&frame0, 3.25, -2.5, 3.0, 1.04, 1.9, 0.20);
    let m4: Motion4Dof = VideoTracker::estimate_4dof_motion(&frame0, &lit_4dof, 12);
    assert!(
        (m4.get_tx() - 3.25).abs() < 0.35 && (m4.get_ty() + 2.5).abs() < 0.35,
        "4-DOF tx/ty mismatch under flicker: {m4:?}"
    );
    assert!(
        (m4.get_rotation_deg() - 3.0).abs() < 0.8 && (m4.get_scale() - 1.04).abs() < 0.02,
        "4-DOF rot/scale mismatch under flicker: {m4:?}"
    );
    let shaky: Vec<Rgba32FImage> = vec![
        frame0.clone(),
        synth_warped_similarity(&frame0, 4.0, -3.0, 2.5, 1.03, 1.5, 0.1),
        synth_warped_similarity(&frame0, -4.0, 3.0, -2.5, 0.97, 0.8, 0.05),
        frame0.clone(),
    ];
    let traj: Vec<Motion4Dof> = VideoTracker::estimate_stabilization(&shaky, 2, 12).unwrap();
    assert_eq!(traj.len(), 4);
    assert!(traj[1].get_tx().abs() > 1.5);
    assert!(traj[1].get_rotation_deg().abs() > 0.8);
}

#[test]
fn chroma_key_van_herk_cc_despeckle_and_guided_hair_matte_work_accurately() {
    let scene: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        let in_subject: bool = (40..88).contains(&x) && (40..88).contains(&y);
        let in_pinhole: bool = (62..64).contains(&x) && (62..64).contains(&y);
        let in_marker: bool = (10..13).contains(&x) && (10..13).contains(&y);
        if in_subject && !in_pinhole {
            Rgba([0.85, 0.20, 0.15, 1.0])
        } else if in_marker {
            Rgba([0.95, 0.15, 0.15, 1.0])
        } else {
            Rgba([0.0, 1.0, 0.0, 1.0])
        }
    });
    let keyed: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.20,
        softness: 0.05,
        spill_suppress: 0.9,
        choke_px: 0.0,
        feather_px: 0.0,
    }
    .apply(&scene);
    assert_eq!(
        keyed.get_pixel(11, 11).0[3],
        0.0,
        "isolated 3x3 tracking marker on green screen must be despeckled"
    );
    assert!(
        keyed.get_pixel(63, 63).0[3] > 0.95,
        "isolated 2x2 interior green pinhole inside foreground must be filled"
    );
    assert!(keyed.get_pixel(50, 50).0[3] > 0.95);
    assert_eq!(keyed.get_pixel(4, 4).0[3], 0.0);
    let choked: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.20,
        softness: 0.05,
        spill_suppress: 0.9,
        choke_px: 3.0,
        feather_px: 0.0,
    }
    .apply(&scene);
    let expanded: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.20,
        softness: 0.05,
        spill_suppress: 0.9,
        choke_px: -3.0,
        feather_px: 0.0,
    }
    .apply(&scene);
    let fg_base: usize = keyed.pixels().filter(|p: &&Rgba<f32>| p.0[3] > 0.5).count();
    let fg_choked: usize = choked
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[3] > 0.5)
        .count();
    let fg_expanded: usize = expanded
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[3] > 0.5)
        .count();
    assert!(fg_choked < fg_base && fg_base < fg_expanded);
    let guided: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.20,
        softness: 0.04,
        spill_suppress: 0.9,
        choke_px: 0.0,
        feather_px: 4.0,
    }
    .apply(&scene);
    let edge_in: f32 = guided.get_pixel(41, 64).0[3];
    let edge_out: f32 = guided.get_pixel(38, 64).0[3];
    assert!(
        edge_in - edge_out > 0.65,
        "guided filter must preserve sharp high-contrast subject edge: in={edge_in:.3} out={edge_out:.3}"
    );
}

#[test]
fn skin_beauty_denoise_smooths_skin_preserves_edges_protects_non_skin_and_roundtrips_dcut() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(96, 64, |x: u32, y: u32| {
        let nr: f32 = hash_noise(x, y, 0) * 0.045;
        let ng: f32 = hash_noise(x, y, 1) * 0.045;
        let nb: f32 = hash_noise(x, y, 2) * 0.045;
        if x < 48 {
            if (20..28).contains(&x) && (24..32).contains(&y) {
                Rgba([0.04, 0.03, 0.03, 1.0])
            } else {
                Rgba([
                    (0.55 + nr).clamp(0.0, 1.0),
                    (0.32 + ng).clamp(0.0, 1.0),
                    (0.22 + nb).clamp(0.0, 1.0),
                    1.0,
                ])
            }
        } else {
            Rgba([
                (0.15 + nr).clamp(0.0, 1.0),
                (0.35 + ng).clamp(0.0, 1.0),
                (0.85 + nb).clamp(0.0, 1.0),
                1.0,
            ])
        }
    });
    let id_out: Rgba32FImage = VideoEffect::SkinBeautyDenoise {
        strength: 0.0,
        spatial_sigma: 6.0,
        range_sigma: 0.12,
        skin_protect: 0.0,
    }
    .apply(&img);
    for (&a, &b) in img.as_raw().iter().zip(id_out.as_raw().iter()) {
        assert!((a - b).abs() < 1.0e-6);
    }
    let skin_only: Rgba32FImage = VideoEffect::SkinBeautyDenoise {
        strength: 0.9,
        spatial_sigma: 6.0,
        range_sigma: 0.15,
        skin_protect: 1.0,
    }
    .apply(&img);
    let mut raw_skin_var: f64 = 0.0;
    let mut out_skin_var: f64 = 0.0;
    let mut cnt_skin: usize = 0;
    for y in 4..20u32 {
        for x in 4..44u32 {
            let dr_in: f64 = f64::from(img.get_pixel(x, y).0[0] - 0.55);
            let dr_out: f64 = f64::from(skin_only.get_pixel(x, y).0[0] - 0.55);
            raw_skin_var += dr_in * dr_in;
            out_skin_var += dr_out * dr_out;
            cnt_skin += 1;
        }
    }
    assert!(
        out_skin_var < raw_skin_var * 0.45,
        "skin variance must drop >55%: raw={:.6} out={:.6} n={cnt_skin}",
        raw_skin_var / cnt_skin as f64,
        out_skin_var / cnt_skin as f64
    );
    let eye_r: f32 = skin_only.get_pixel(24, 28).0[0];
    assert!(
        eye_r < 0.10,
        "dark eye edge must stay sharp, got {eye_r:.4}"
    );
    let mut max_blue_diff: f32 = 0.0;
    for y in 4..60u32 {
        for x in 56..92u32 {
            let a: [f32; 4] = img.get_pixel(x, y).0;
            let b: [f32; 4] = skin_only.get_pixel(x, y).0;
            for c in 0..3 {
                max_blue_diff = max_blue_diff.max((a[c] - b[c]).abs());
            }
        }
    }
    assert!(
        max_blue_diff < 1.0e-3,
        "skin_protect=1.0 must leave blue sky untouched, got diff={max_blue_diff:.5}"
    );
    let mut proj: TimelineProject =
        TimelineProject::new("BeautyDcut".to_string(), 1920, 1080, 30.0);
    let cid: u64 = proj.allocate_id();
    let mut clip: VideoClip = VideoClip::from_video(
        cid,
        "Face".to_string(),
        "/tmp/face.mp4".to_string(),
        0.0,
        0.0,
        2.0,
    );
    clip.add_effect(VideoEffect::SkinBeautyDenoise {
        strength: 0.75,
        spatial_sigma: 8.0,
        range_sigma: 0.12,
        skin_protect: 0.85,
    });
    proj.get_mut_video_tracks()[0].get_mut_clips().push(clip);
    let dcut: String = proj.to_legacy_dcut();
    assert!(dcut.contains("effect=skin_beauty@"));
    let restored: TimelineProject = TimelineProject::from_legacy_dcut(&dcut).unwrap();
    let fx: &[VideoEffect] = restored.get_video_tracks()[0].get_clips()[0].get_effects();
    assert_eq!(fx.len(), 1);
    match &fx[0] {
        VideoEffect::SkinBeautyDenoise {
            strength,
            spatial_sigma,
            range_sigma,
            skin_protect,
        } => {
            assert!((strength - 0.75).abs() < 1.0e-3);
            assert!((spatial_sigma - 8.0).abs() < 1.0e-3);
            assert!((range_sigma - 0.12).abs() < 1.0e-3);
            assert!((skin_protect - 0.85).abs() < 1.0e-3);
        }
        other => panic!("unexpected effect: {other:?}"),
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn ride_mp4_1080p_wave6_fft_stabilizer_chroma_and_skin_beauty_benchmarks() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    let f0: Rgba32FImage =
        VideoIo::decode_frame_from_file(media_path, 2.0, Some((1920, 1080))).unwrap();
    let f1: Rgba32FImage =
        VideoIo::decode_frame_from_file(media_path, 2.04, Some((1920, 1080))).unwrap();
    let f2: Rgba32FImage =
        VideoIo::decode_frame_from_file(media_path, 2.08, Some((1920, 1080))).unwrap();
    let t_m4: Instant = Instant::now();
    let m4: Motion4Dof = VideoTracker::estimate_4dof_motion(&f0, &f1, 24);
    let m4_ms: f64 = t_m4.elapsed().as_secs_f64() * 1000.0;
    assert!(m4.get_tx().is_finite() && m4.get_ty().is_finite());
    let t_traj: Instant = Instant::now();
    let traj: Vec<Motion4Dof> =
        VideoTracker::estimate_stabilization(&[f0.clone(), f1, f2], 1, 24).unwrap();
    let traj_ms: f64 = t_traj.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(traj.len(), 3);
    let t_ck: Instant = Instant::now();
    let out_ck: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.18,
        softness: 0.10,
        spill_suppress: 0.85,
        choke_px: 2.0,
        feather_px: 3.0,
    }
    .apply(&f0);
    let ck_ms: f64 = t_ck.elapsed().as_secs_f64() * 1000.0;
    let t_sb: Instant = Instant::now();
    let out_sb: Rgba32FImage = VideoEffect::SkinBeautyDenoise {
        strength: 0.75,
        spatial_sigma: 8.0,
        range_sigma: 0.12,
        skin_protect: 0.65,
    }
    .apply(&f0);
    let sb_ms: f64 = t_sb.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_ck.dimensions(), (1920, 1080));
    assert_eq!(out_sb.dimensions(), (1920, 1080));
    assert!(out_ck.as_raw().iter().all(|v: &f32| v.is_finite()));
    assert!(out_sb.as_raw().iter().all(|v: &f32| v.is_finite()));
    println!(
        "[W6 BENCH ride.mp4 1080p] FFT4DofPair={m4_ms:.2}ms ({:.1}fps) | StabTraj3f={traj_ms:.2}ms | ChromaKeyCore={ck_ms:.2}ms ({:.1}fps) | SkinBeautyDenoise={sb_ms:.2}ms ({:.1}fps)",
        1000.0 / m4_ms.max(0.001),
        1000.0 / ck_ms.max(0.001),
        1000.0 / sb_ms.max(0.001),
    );
}
