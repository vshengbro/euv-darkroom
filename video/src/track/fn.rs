use super::*;

/// Validates that a normalized tracking patch has finite positive dimensions inside frame bounds.
///
/// # Arguments
/// - `&TrackPatch` - Candidate tracking patch specification.
///
/// # Returns
/// - `bool` - True when the patch geometry is finite and usable.
fn is_valid_patch(patch: &TrackPatch) -> bool {
    let x: f32 = patch.get_x();
    let y: f32 = patch.get_y();
    let pw: f32 = patch.get_width();
    let ph: f32 = patch.get_height();
    x.is_finite()
        && y.is_finite()
        && pw.is_finite()
        && ph.is_finite()
        && pw > 0.01
        && ph > 0.01
        && x >= 0.0
        && y >= 0.0
}

/// Tracks a normalized target region between two frames using illumination-invariant FFT phase correlation.
///
/// # Arguments
/// - `&Rgba32FImage` - Earlier reference frame.
/// - `&Rgba32FImage` - Subsequent target frame of matching dimensions.
/// - `&TrackPatch` - Normalized target patch geometry and search radius.
///
/// # Returns
/// - `Result<TrackPoint, String>` - Subpixel normalized displacement and NCC verification confidence.
pub(crate) fn track_region_pair(
    prev: &Rgba32FImage,
    curr: &Rgba32FImage,
    patch: &TrackPatch,
) -> Result<TrackPoint, String> {
    let (w, h): (u32, u32) = prev.dimensions();
    if w == 0 || h == 0 || curr.dimensions() != (w, h) {
        return Err(ERR_TRACK_DIMS.to_string());
    }
    if !is_valid_patch(patch) {
        return Err(ERR_TRACK_PATCH.to_string());
    }
    let prev_luma: Vec<f32> = frame_luma(prev);
    let curr_luma: Vec<f32> = frame_luma(curr);
    let px: i32 = (patch.get_x() * w as f32).round() as i32;
    let py: i32 = (patch.get_y() * h as f32).round() as i32;
    let pw: usize = (patch.get_width() * w as f32).round().max(4.0) as usize;
    let ph: usize = (patch.get_height() * h as f32).round().max(4.0) as usize;
    let search: i32 = patch.get_search_radius().clamp(2, 64);
    let pad: usize = (search / 2).clamp(0, 16) as usize;
    let (dx, dy, conf): (f32, f32, f32) = match_patch_fft_offset(
        &prev_luma,
        &curr_luma,
        (w as usize, h as usize),
        (px, py, pw, ph),
        (0, 0),
        (search, pad),
    );
    Ok(TrackPoint {
        time_sec: 0.0,
        dx: dx / w.max(1) as f32,
        dy: dy / h.max(1) as f32,
        confidence: conf,
    })
}

/// Tracks a normalized patch across consecutive frames using subpixel FFT phase correlation.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Input frames.
/// - `f64` - Sequence frame rate.
/// - `f64` - Start timestamp in seconds.
/// - `&TrackPatch` - Initial patch geometry and search radius.
///
/// # Returns
/// - `Result<Vec<TrackPoint>, String>` - Tracked points per frame.
pub(crate) fn track_patch_sequence(
    frames: &[Rgba32FImage],
    fps: f64,
    start_sec: f64,
    patch: &TrackPatch,
) -> Result<Vec<TrackPoint>, String> {
    if frames.is_empty() {
        return Err(ERR_TRACK_EMPTY.to_string());
    }
    if !is_valid_patch(patch) {
        return Err(ERR_TRACK_PATCH.to_string());
    }
    let (w, h): (u32, u32) = frames[0].dimensions();
    if w == 0 || h == 0 {
        return Err(ERR_TRACK_DIMS.to_string());
    }
    let rate: f64 = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        DEFAULT_FPS
    };
    let lumas: Vec<Vec<f32>> = frames.par_iter().map(frame_luma).collect();
    let mut cur_x: f32 = patch.get_x() * w as f32;
    let mut cur_y: f32 = patch.get_y() * h as f32;
    let init_x: f32 = cur_x;
    let init_y: f32 = cur_y;
    let pw: usize = (patch.get_width() * w as f32).round().max(4.0) as usize;
    let ph: usize = (patch.get_height() * h as f32).round().max(4.0) as usize;
    let search: i32 = patch.get_search_radius().clamp(2, 64);
    let pad: usize = (search / 2).clamp(0, 16) as usize;
    let mut points: Vec<TrackPoint> = Vec::with_capacity(frames.len());
    points.push(TrackPoint {
        time_sec: start_sec,
        dx: 0.0,
        dy: 0.0,
        confidence: 1.0,
    });
    for i in 1..frames.len() {
        if frames[i].dimensions() != (w, h) {
            return Err(ERR_TRACK_DIMS.to_string());
        }
        let (dx, dy, conf): (f32, f32, f32) = match_patch_fft_offset(
            &lumas[i - 1],
            &lumas[i],
            (w as usize, h as usize),
            (cur_x.round() as i32, cur_y.round() as i32, pw, ph),
            (0, 0),
            (search, pad),
        );
        cur_x = (cur_x + dx).clamp(0.0, (w as f32 - pw as f32).max(0.0));
        cur_y = (cur_y + dy).clamp(0.0, (h as f32 - ph as f32).max(0.0));
        points.push(TrackPoint {
            time_sec: start_sec + i as f64 / rate,
            dx: (cur_x - init_x) / w.max(1) as f32,
            dy: (cur_y - init_y) / h.max(1) as f32,
            confidence: conf,
        });
    }
    Ok(points)
}

/// Estimates 4-DOF similarity motion (translation, rotation and scale) between two RGBA32F frames.
///
/// # Arguments
/// - `&Rgba32FImage` - Earlier frame.
/// - `&Rgba32FImage` - Later frame.
/// - `i32` - Search radius in pixels.
///
/// # Returns
/// - `Motion4Dof` - Estimated similarity transform.
pub(crate) fn estimate_4dof_pair(
    prev: &Rgba32FImage,
    curr: &Rgba32FImage,
    search_radius: i32,
) -> Motion4Dof {
    let (w, h): (u32, u32) = prev.dimensions();
    if w.min(h) < 16 || curr.dimensions() != (w, h) {
        return Motion4Dof::default();
    }
    let prev_luma: Vec<f32> = frame_luma(prev);
    let curr_luma: Vec<f32> = frame_luma(curr);
    estimate_4dof_luma(
        &prev_luma,
        &curr_luma,
        (w as usize, h as usize),
        search_radius,
    )
}

/// Estimates 4-DOF similarity motion from two pre-extracted luminance planes via two-stage FFT phase correlation + Procrustes fit.
///
/// # Arguments
/// - `&[f32]` - Previous frame luminance plane.
/// - `&[f32]` - Current frame luminance plane.
/// - `(usize, usize)` - Frame `(width, height)`.
/// - `i32` - Inter-frame search radius in pixels.
///
/// # Returns
/// - `Motion4Dof` - Estimated similarity transform from `prev` to `curr`.
fn estimate_4dof_luma(
    prev: &[f32],
    curr: &[f32],
    dims: (usize, usize),
    search_radius: i32,
) -> Motion4Dof {
    let (w, h): (usize, usize) = dims;
    let search: i32 = search_radius.clamp(2, 64);
    let cpw: usize = (w * 3 / 4).max(8).min(w);
    let cph: usize = (h * 3 / 4).max(8).min(h);
    let cpx: i32 = ((w - cpw) / 2) as i32;
    let cpy: i32 = ((h - cph) / 2) as i32;
    let (base_dx, base_dy, base_conf): (f32, f32, f32) =
        match_patch_fft_offset(prev, curr, dims, (cpx, cpy, cpw, cph), (0, 0), (search, 0));
    let init_shift: (i32, i32) = if base_conf > STAB_MIN_CONFIDENCE {
        (base_dx.round() as i32, base_dy.round() as i32)
    } else {
        (0, 0)
    };
    let qw: usize = ((w as f32 * STAB_QUAD_SIZE_FRAC).round() as usize).clamp(8, w / 2);
    let qh: usize = ((h as f32 * STAB_QUAD_SIZE_FRAC).round() as usize).clamp(8, h / 2);
    let qx0: i32 = (w as f32 * 0.15).round() as i32;
    let qx1: i32 = ((w as f32 * 0.85).round() as i32 - qw as i32).max(qx0);
    let qy0: i32 = (h as f32 * 0.15).round() as i32;
    let qy1: i32 = ((h as f32 * 0.85).round() as i32 - qh as i32).max(qy0);
    let quads: [(i32, i32); 4] = [(qx0, qy0), (qx1, qy0), (qx0, qy1), (qx1, qy1)];
    let cx: f64 = w as f64 * 0.5;
    let cy: f64 = h as f64 * 0.5;
    let pairs: Vec<(f64, f64, f64, f64, f64)> = quads
        .par_iter()
        .filter_map(|&(px, py): &(i32, i32)| {
            let (dx, dy, conf): (f32, f32, f32) =
                match_patch_fft_offset(prev, curr, dims, (px, py, qw, qh), init_shift, (search, 0));
            if conf > STAB_MIN_CONFIDENCE {
                let ux: f64 = f64::from(px) + qw as f64 * 0.5 - cx;
                let uy: f64 = f64::from(py) + qh as f64 * 0.5 - cy;
                let vx: f64 = ux + f64::from(dx);
                let vy: f64 = uy + f64::from(dy);
                Some((ux, uy, vx, vy, f64::from(conf.clamp(0.0, 1.0))))
            } else {
                None
            }
        })
        .collect();
    if pairs.len() < 2 {
        return Motion4Dof {
            tx: base_dx,
            ty: base_dy,
            rotation_deg: 0.0,
            scale: 1.0,
            confidence: base_conf.clamp(0.0, 1.0),
        };
    }
    let mut w_sum: f64 = 0.0;
    let mut mu_x: f64 = 0.0;
    let mut mu_y: f64 = 0.0;
    let mut mv_x: f64 = 0.0;
    let mut mv_y: f64 = 0.0;
    for &(ux, uy, vx, vy, wt) in &pairs {
        w_sum += wt;
        mu_x += wt * ux;
        mu_y += wt * uy;
        mv_x += wt * vx;
        mv_y += wt * vy;
    }
    if w_sum <= TRACK_EPSILON {
        return Motion4Dof::default();
    }
    mu_x /= w_sum;
    mu_y /= w_sum;
    mv_x /= w_sum;
    mv_y /= w_sum;
    let mut denom: f64 = 0.0;
    let mut num_a: f64 = 0.0;
    let mut num_b: f64 = 0.0;
    for &(ux, uy, vx, vy, wt) in &pairs {
        let dux: f64 = ux - mu_x;
        let duy: f64 = uy - mu_y;
        let dvx: f64 = vx - mv_x;
        let dvy: f64 = vy - mv_y;
        denom += wt * (dux * dux + duy * duy);
        num_a += wt * (dux * dvx + duy * dvy);
        num_b += wt * (dux * dvy - duy * dvx);
    }
    if denom <= TRACK_EPSILON {
        return Motion4Dof {
            tx: (mv_x - mu_x) as f32,
            ty: (mv_y - mu_y) as f32,
            rotation_deg: 0.0,
            scale: 1.0,
            confidence: (w_sum / pairs.len() as f64).clamp(0.0, 1.0) as f32,
        };
    }
    let a: f64 = num_a / denom;
    let b: f64 = num_b / denom;
    let tx: f64 = mv_x - (a * mu_x - b * mu_y);
    let ty: f64 = mv_y - (b * mu_x + a * mu_y);
    let scale: f32 = a
        .hypot(b)
        .clamp(f64::from(STAB_MIN_SCALE), f64::from(STAB_MAX_SCALE)) as f32;
    let rot_deg: f32 =
        b.atan2(a)
            .to_degrees()
            .clamp(-f64::from(STAB_MAX_ROT_DEG), f64::from(STAB_MAX_ROT_DEG)) as f32;
    Motion4Dof {
        tx: tx as f32,
        ty: ty as f32,
        rotation_deg: rot_deg,
        scale,
        confidence: (w_sum / pairs.len() as f64).clamp(0.0, 1.0) as f32,
    }
}

/// Estimates per-frame 4-DOF stabilization compensation transforms across a frame sequence in parallel.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Input unstable video frames.
/// - `usize` - Temporal smoothing window half-width in frames.
/// - `i32` - Inter-frame search radius in pixels.
///
/// # Returns
/// - `Result<Vec<Motion4Dof>, String>` - Per-frame stabilization compensation transforms.
pub(crate) fn estimate_stabilization_trajectory(
    frames: &[Rgba32FImage],
    smooth_radius: usize,
    search_radius: i32,
) -> Result<Vec<Motion4Dof>, String> {
    if frames.is_empty() {
        return Err(ERR_TRACK_EMPTY.to_string());
    }
    let n: usize = frames.len();
    if n == 1 {
        return Ok(vec![Motion4Dof::default()]);
    }
    let (w_u32, h_u32): (u32, u32) = frames[0].dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w < 16 || h < 16 {
        return Ok(vec![Motion4Dof::default(); n]);
    }
    let lumas: Vec<Vec<f32>> = frames.par_iter().map(frame_luma).collect();
    let step_motions: Vec<Motion4Dof> = (1..n)
        .into_par_iter()
        .map(|i: usize| {
            if frames[i].dimensions() == (w_u32, h_u32) {
                estimate_4dof_luma(&lumas[i - 1], &lumas[i], (w, h), search_radius)
            } else {
                Motion4Dof::default()
            }
        })
        .collect();
    let mut cum_tx: Vec<f64> = vec![0.0; n];
    let mut cum_ty: Vec<f64> = vec![0.0; n];
    let mut cum_rot: Vec<f64> = vec![0.0; n];
    let mut cum_lns: Vec<f64> = vec![0.0; n];
    let mut confs: Vec<f32> = vec![1.0; n];
    for (idx, m) in step_motions.iter().enumerate() {
        let i: usize = idx + 1;
        let (sin_d, cos_d): (f64, f64) = f64::from(m.get_rotation_deg()).to_radians().sin_cos();
        let sc: f64 = f64::from(m.get_scale()).max(0.1);
        let ptx: f64 = cum_tx[i - 1];
        let pty: f64 = cum_ty[i - 1];
        cum_tx[i] = sc * (cos_d * ptx - sin_d * pty) + f64::from(m.get_tx());
        cum_ty[i] = sc * (sin_d * ptx + cos_d * pty) + f64::from(m.get_ty());
        cum_rot[i] = cum_rot[i - 1] + f64::from(m.get_rotation_deg());
        cum_lns[i] = cum_lns[i - 1] + sc.ln();
        confs[i] = m.get_confidence();
    }
    let rad: usize = smooth_radius.max(1);
    let mut trajectory: Vec<Motion4Dof> = Vec::with_capacity(n);
    for i in 0..n {
        let lo: usize = i.saturating_sub(rad);
        let hi: usize = (i + rad).min(n - 1);
        let inv_cnt: f64 = 1.0 / (hi - lo + 1) as f64;
        let mut ax: f64 = 0.0;
        let mut ay: f64 = 0.0;
        let mut ar: f64 = 0.0;
        let mut als: f64 = 0.0;
        for j in lo..=hi {
            ax += cum_tx[j];
            ay += cum_ty[j];
            ar += cum_rot[j];
            als += cum_lns[j];
        }
        let d_tx: f32 = (cum_tx[i] - ax * inv_cnt) as f32;
        let d_ty: f32 = (cum_ty[i] - ay * inv_cnt) as f32;
        let d_rot: f32 = (cum_rot[i] - ar * inv_cnt) as f32;
        let d_scale: f32 = (cum_lns[i] - als * inv_cnt).exp().clamp(0.5, 2.0) as f32;
        trajectory.push(Motion4Dof {
            tx: d_tx,
            ty: d_ty,
            rotation_deg: d_rot,
            scale: d_scale,
            confidence: confs[i],
        });
    }
    Ok(trajectory)
}

/// Stabilizes camera translation, rotation and scale shake across a frame sequence via FFT 4-DOF trajectory smoothing.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Input video frames.
/// - `usize` - Smoothing window half-width in frames.
/// - `i32` - Search radius in pixels.
///
/// # Returns
/// - `Result<Vec<Rgba32FImage>, String>` - Stabilized frames.
pub(crate) fn stabilize_frames(
    frames: &[Rgba32FImage],
    smooth_radius: usize,
    search_radius: i32,
) -> Result<Vec<Rgba32FImage>, String> {
    let trajectory: Vec<Motion4Dof> =
        estimate_stabilization_trajectory(frames, smooth_radius, search_radius)?;
    if frames.len() <= 1 {
        return Ok(frames.to_vec());
    }
    let (w_u32, h_u32): (u32, u32) = frames[0].dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w < 16 || h < 16 {
        return Ok(frames.to_vec());
    }
    let cx: f32 = w as f32 * 0.5;
    let cy: f32 = h as f32 * 0.5;
    Ok(frames
        .par_iter()
        .enumerate()
        .map(|(i, frame): (usize, &Rgba32FImage)| {
            if frame.dimensions() != (w_u32, h_u32) {
                return frame.clone();
            }
            let comp: Motion4Dof = trajectory[i];
            let d_tx: f32 = comp.get_tx();
            let d_ty: f32 = comp.get_ty();
            let d_rot: f32 = comp.get_rotation_deg();
            let d_scale: f32 = comp.get_scale();
            let tiny_shift: bool = d_tx.abs() < 1.0e-3 && d_ty.abs() < 1.0e-3;
            let tiny_rs: bool = d_rot.abs() < 1.0e-3 && (d_scale - 1.0).abs() < 1.0e-4;
            if tiny_shift && tiny_rs {
                return frame.clone();
            }
            let (sin_r, cos_r): (f32, f32) = d_rot.to_radians().sin_cos();
            let m00: f32 = d_scale * cos_r;
            let m01: f32 = -d_scale * sin_r;
            let m10: f32 = d_scale * sin_r;
            let m11: f32 = d_scale * cos_r;
            let ox: f32 = cx + d_tx;
            let oy: f32 = cy + d_ty;
            let src_px: &[[f32; 4]] = frame.as_raw().as_chunks::<4>().0;
            let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
            let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
            out_px
                .par_chunks_mut(w)
                .enumerate()
                .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
                    let dy: f32 = y as f32 - cy;
                    let base_x: f32 = m01 * dy + ox - m00 * cx;
                    let base_y: f32 = m11 * dy + oy - m10 * cx;
                    for (x, slot) in row.iter_mut().enumerate() {
                        let fx: f32 = x as f32;
                        let sx: f32 = base_x + m00 * fx;
                        let sy: f32 = base_y + m10 * fx;
                        *slot = sample_bilinear_clamped(src_px, w, h, sx, sy);
                    }
                });
            out
        })
        .collect())
}

/// Computes sanitized Rec.709 luminance plane for FFT phase correlation and tracking.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear frame.
///
/// # Returns
/// - `Vec<f32>` - Row-major finite luminance samples.
fn frame_luma(frame: &Rgba32FImage) -> Vec<f32> {
    let (w, h): (u32, u32) = frame.dimensions();
    let count: usize = w as usize * h as usize;
    if count == 0 {
        return Vec::new();
    }
    let px: &[[f32; 4]] = &frame.as_raw().as_chunks::<4>().0[..count];
    if count >= 65_536 {
        let mut out: Vec<f32> = vec![0.0; count];
        let row_len: usize = w as usize;
        out.par_chunks_mut(row_len)
            .zip(px.par_chunks(row_len))
            .for_each(|(d_row, s_row): (&mut [f32], &[[f32; 4]])| {
                for (dst, &raw) in d_row.iter_mut().zip(s_row.iter()) {
                    let p: [f32; 4] = sanitize_pixel(raw);
                    *dst = ColorMath::luminance([p[0], p[1], p[2]]);
                }
            });
        out
    } else {
        px.iter()
            .map(|&raw: &[f32; 4]| {
                let p: [f32; 4] = sanitize_pixel(raw);
                ColorMath::luminance([p[0], p[1], p[2]])
            })
            .collect()
    }
}

/// Extracts a box-downsampled rectangular luminance crop and computes its sample standard deviation.
///
/// # Arguments
/// - `&[f32]` - Full-frame luminance plane.
/// - `(usize, usize)` - Full-frame `(width, height)`.
/// - `(usize, usize, usize, usize)` - Source rectangle `(x0, y0, width, height)`.
/// - `usize` - Integer decimation step (`>= 1`).
///
/// # Returns
/// - `(Vec<f32>, usize, usize, f64)` - Extracted plane, output `(ew, eh)` and standard deviation.
fn extract_luma_crop(
    plane: &[f32],
    dims: (usize, usize),
    rect: (usize, usize, usize, usize),
    step: usize,
) -> (Vec<f32>, usize, usize, f64) {
    let (w, _h): (usize, usize) = dims;
    let (x0, y0, rw, rh): (usize, usize, usize, usize) = rect;
    let ds: usize = step.max(1);
    let ew: usize = (rw / ds).max(1);
    let eh: usize = (rh / ds).max(1);
    let mut out: Vec<f32> = Vec::with_capacity(ew * eh);
    let mut sum: f64 = 0.0;
    let mut sum_sq: f64 = 0.0;
    if ds == 1 {
        for dy in 0..eh {
            let row_off: usize = (y0 + dy) * w + x0;
            let slice: &[f32] = &plane[row_off..row_off + ew];
            for &v in slice {
                let vd: f64 = f64::from(v);
                sum += vd;
                sum_sq += vd * vd;
                out.push(v);
            }
        }
    } else {
        let inv_area: f32 = 1.0 / (ds * ds) as f32;
        for dy in 0..eh {
            let sy_base: usize = y0 + dy * ds;
            for dx in 0..ew {
                let sx_base: usize = x0 + dx * ds;
                let mut acc: f32 = 0.0;
                for ky in 0..ds {
                    let row_off: usize = (sy_base + ky) * w + sx_base;
                    for kx in 0..ds {
                        acc += plane[row_off + kx];
                    }
                }
                let avg: f32 = acc * inv_area;
                let vd: f64 = f64::from(avg);
                sum += vd;
                sum_sq += vd * vd;
                out.push(avg);
            }
        }
    }
    let n: f64 = out.len().max(1) as f64;
    let mean: f64 = sum / n;
    let var: f64 = (sum_sq / n - mean * mean).max(0.0);
    (out, ew, eh, var.sqrt())
}

/// Finds the subpixel displacement of a patch between two luminance planes using `ImageMath::phase_correlate_subpixel`.
///
/// # Arguments
/// - `&[f32]` - Previous frame luminance.
/// - `&[f32]` - Current frame luminance.
/// - `(usize, usize)` - Frame `(width, height)`.
/// - `(i32, i32, usize, usize)` - Template `(px, py, pw, ph)`.
/// - `(i32, i32)` - Initial coarse shift hint `(init_dx, init_dy)`.
/// - `(i32, usize)` - Tuple `(search_radius, context_pad_px)`.
///
/// # Returns
/// - `(f32, f32, f32)` - Subpixel `(dx, dy)` and normalized cross-correlation confidence.
fn match_patch_fft_offset(
    prev: &[f32],
    curr: &[f32],
    dims: (usize, usize),
    patch: (i32, i32, usize, usize),
    init_shift: (i32, i32),
    search_pad: (i32, usize),
) -> (f32, f32, f32) {
    let (w, h): (usize, usize) = dims;
    let (px, py, pw, ph): (i32, i32, usize, usize) = patch;
    let (ix, iy): (i32, i32) = init_shift;
    let (search, pad): (i32, usize) = search_pad;
    let min_x: i32 = 0.max(-ix);
    let min_y: i32 = 0.max(-iy);
    let max_x: i32 = (w as i32).min(w as i32 - ix);
    let max_y: i32 = (h as i32).min(h as i32 - iy);
    if max_x <= min_x || max_y <= min_y {
        return (0.0, 0.0, 0.0);
    }
    let pad_i: i32 = pad as i32;
    let x0: i32 = (px - pad_i).clamp(min_x, max_x);
    let y0: i32 = (py - pad_i).clamp(min_y, max_y);
    let x1: i32 = (px + pw as i32 + pad_i).clamp(x0, max_x);
    let y1: i32 = (py + ph as i32 + pad_i).clamp(y0, max_y);
    let ww: usize = (x1 - x0) as usize;
    let wh: usize = (y1 - y0) as usize;
    if ww < FFT_MIN_PATCH_DIM || wh < FFT_MIN_PATCH_DIM {
        return (0.0, 0.0, 0.0);
    }
    let ds: usize = if ww.max(wh) > FFT_MAX_WINDOW_DIM {
        (ww.max(wh) / FFT_MAX_WINDOW_DIM).max(2)
    } else {
        1
    };
    let (ref_crop, ew, eh, std_r): (Vec<f32>, usize, usize, f64) =
        extract_luma_crop(prev, dims, (x0 as usize, y0 as usize, ww, wh), ds);
    let (tgt_crop, _, _, std_t): (Vec<f32>, usize, usize, f64) = extract_luma_crop(
        curr,
        dims,
        ((x0 + ix) as usize, (y0 + iy) as usize, ww, wh),
        ds,
    );
    if std_r <= FFT_MIN_STD
        || std_t <= FFT_MIN_STD
        || ew < FFT_MIN_PATCH_DIM
        || eh < FFT_MIN_PATCH_DIM
    {
        return (0.0, 0.0, 0.0);
    }
    let Ok((rdx, rdy, _peak)) = ImageMath::phase_correlate_subpixel(&ref_crop, &tgt_crop, ew, eh)
    else {
        return (0.0, 0.0, 0.0);
    };
    let mut rel_dx: f32 = rdx * ds as f32;
    let mut rel_dy: f32 = rdy * ds as f32;
    let max_shift: f32 = search as f32 + ds as f32 + 1.0;
    if !rel_dx.is_finite()
        || !rel_dy.is_finite()
        || rel_dx.abs() > max_shift
        || rel_dy.abs() > max_shift
    {
        return (0.0, 0.0, 0.0);
    }
    if ds > 1 {
        let fine_ix: i32 = ix + rel_dx.round() as i32;
        let fine_iy: i32 = iy + rel_dy.round() as i32;
        let f_min_x: i32 = 0.max(-fine_ix);
        let f_min_y: i32 = 0.max(-fine_iy);
        let f_max_x: i32 = (w as i32).min(w as i32 - fine_ix);
        let f_max_y: i32 = (h as i32).min(h as i32 - fine_iy);
        let cx_p: i32 = x0 + ww as i32 / 2;
        let cy_p: i32 = y0 + wh as i32 / 2;
        let half_w: i32 = (FFT_REFINE_WINDOW as i32 / 2).min(ww as i32 / 2);
        let half_h: i32 = (FFT_REFINE_WINDOW as i32 / 2).min(wh as i32 / 2);
        let fx0: i32 = (cx_p - half_w).clamp(f_min_x, f_max_x);
        let fy0: i32 = (cy_p - half_h).clamp(f_min_y, f_max_y);
        let fx1: i32 = (cx_p + half_w).clamp(fx0, f_max_x);
        let fy1: i32 = (cy_p + half_h).clamp(fy0, f_max_y);
        let fw: usize = (fx1 - fx0) as usize;
        let fh: usize = (fy1 - fy0) as usize;
        if fw >= 16 && fh >= 16 {
            let (fr, few, feh, fstd_r): (Vec<f32>, usize, usize, f64) =
                extract_luma_crop(prev, dims, (fx0 as usize, fy0 as usize, fw, fh), 1);
            let (ft, _, _, fstd_t): (Vec<f32>, usize, usize, f64) = extract_luma_crop(
                curr,
                dims,
                ((fx0 + fine_ix) as usize, (fy0 + fine_iy) as usize, fw, fh),
                1,
            );
            if fstd_r > FFT_MIN_STD
                && fstd_t > FFT_MIN_STD
                && let Ok((sdx, sdy, _)) = ImageMath::phase_correlate_subpixel(&fr, &ft, few, feh)
                && sdx.is_finite()
                && sdy.is_finite()
                && sdx.abs() <= ds as f32 + 1.0
                && sdy.abs() <= ds as f32 + 1.0
            {
                rel_dx = rel_dx.round() + sdx;
                rel_dy = rel_dy.round() + sdy;
            }
        }
    }
    if rel_dx.abs() > search as f32 + 1.0 || rel_dy.abs() > search as f32 + 1.0 {
        return (0.0, 0.0, 0.0);
    }
    let total_dx: f32 = ix as f32 + rel_dx;
    let total_dy: f32 = iy as f32 + rel_dy;
    let ncc_stride: usize = ((pw.max(ph)) / 24).max(1);
    let cand_x: i32 = total_dx.round() as i32;
    let cand_y: i32 = total_dy.round() as i32;
    let conf_c: f64 = ncc_score(prev, curr, dims, patch, (cand_x, cand_y), ncc_stride);
    let conf_l: f64 = ncc_score(prev, curr, dims, patch, (cand_x - 1, cand_y), ncc_stride);
    let conf_r: f64 = ncc_score(prev, curr, dims, patch, (cand_x + 1, cand_y), ncc_stride);
    let conf_u: f64 = ncc_score(prev, curr, dims, patch, (cand_x, cand_y - 1), ncc_stride);
    let conf_d: f64 = ncc_score(prev, curr, dims, patch, (cand_x, cand_y + 1), ncc_stride);
    let fft_is_local_max: bool = conf_c.is_finite()
        && conf_c >= 0.35
        && conf_c >= conf_l - 1.0e-4
        && conf_c >= conf_r - 1.0e-4
        && conf_c >= conf_u - 1.0e-4
        && conf_c >= conf_d - 1.0e-4;
    if fft_is_local_max {
        return (total_dx, total_dy, conf_c.clamp(-1.0, 1.0) as f32);
    }
    let mut best_x: i32 = cand_x;
    let mut best_y: i32 = cand_y;
    let mut best_s: f64 = if conf_c.is_finite() {
        conf_c
    } else {
        f64::NEG_INFINITY
    };
    let origin_s: f64 = ncc_score(prev, curr, dims, patch, (ix, iy), ncc_stride);
    if origin_s.is_finite() && origin_s > best_s {
        best_s = origin_s;
        best_x = ix;
        best_y = iy;
    }
    let lo_x: i32 = ix - search;
    let hi_x: i32 = ix + search;
    let lo_y: i32 = iy - search;
    let hi_y: i32 = iy + search;
    for step in [4_i32, 2, 1] {
        if step > search {
            continue;
        }
        for _ in 0..8 {
            let mut improved: bool = false;
            let cur_x: i32 = best_x;
            let cur_y: i32 = best_y;
            for oy in [-step, 0, step] {
                for ox in [-step, 0, step] {
                    if ox == 0 && oy == 0 {
                        continue;
                    }
                    let nx: i32 = (cur_x + ox).clamp(lo_x, hi_x);
                    let ny: i32 = (cur_y + oy).clamp(lo_y, hi_y);
                    let sc: f64 = ncc_score(prev, curr, dims, patch, (nx, ny), ncc_stride);
                    if sc.is_finite() && sc > best_s + 1.0e-6 {
                        best_s = sc;
                        best_x = nx;
                        best_y = ny;
                        improved = true;
                    }
                }
            }
            if !improved {
                break;
            }
        }
    }
    if !best_s.is_finite() || best_s < 0.1 {
        return (0.0, 0.0, 0.0);
    }
    let sc: f64 = ncc_score(prev, curr, dims, patch, (best_x, best_y), 1);
    let sl: f64 = ncc_score(prev, curr, dims, patch, (best_x - 1, best_y), 1);
    let sr: f64 = ncc_score(prev, curr, dims, patch, (best_x + 1, best_y), 1);
    let su: f64 = ncc_score(prev, curr, dims, patch, (best_x, best_y - 1), 1);
    let sd: f64 = ncc_score(prev, curr, dims, patch, (best_x, best_y + 1), 1);
    let denom_x: f64 = sl - 2.0 * sc + sr;
    let denom_y: f64 = su - 2.0 * sc + sd;
    let fx: f32 = if denom_x < -TRACK_EPSILON {
        (0.5 * (sl - sr) / denom_x).clamp(-0.5, 0.5) as f32
    } else {
        0.0
    };
    let fy: f32 = if denom_y < -TRACK_EPSILON {
        (0.5 * (su - sd) / denom_y).clamp(-0.5, 0.5) as f32
    } else {
        0.0
    };
    (
        best_x as f32 + fx,
        best_y as f32 + fy,
        sc.clamp(-1.0, 1.0) as f32,
    )
}

/// Computes normalized cross-correlation at one integer candidate shift.
///
/// # Arguments
/// - `&[f32]` - Previous frame luminance.
/// - `&[f32]` - Current frame luminance.
/// - `(usize, usize)` - Frame `(width, height)`.
/// - `(i32, i32, usize, usize)` - Patch `(px, py, pw, ph)`.
/// - `(i32, i32)` - Candidate shift `(dx, dy)`.
/// - `usize` - Subsampling stride.
///
/// # Returns
/// - `f64` - Correlation score in `-1..=1`, or `-1.0` when overlap is insufficient.
fn ncc_score(
    prev: &[f32],
    curr: &[f32],
    dims: (usize, usize),
    patch: (i32, i32, usize, usize),
    shift: (i32, i32),
    stride: usize,
) -> f64 {
    let (w, h): (usize, usize) = dims;
    let (px, py, pw, ph): (i32, i32, usize, usize) = patch;
    let (dx, dy): (i32, i32) = shift;
    let mut sa: f64 = 0.0;
    let mut sb: f64 = 0.0;
    let mut saa: f64 = 0.0;
    let mut sbb: f64 = 0.0;
    let mut sab: f64 = 0.0;
    let mut n: f64 = 0.0;
    let mut ry: usize = 0;
    while ry < ph {
        let ay: i32 = py + ry as i32;
        let by: i32 = ay + dy;
        if ay >= 0 && by >= 0 && (ay as usize) < h && (by as usize) < h {
            let a_row: usize = ay as usize * w;
            let b_row: usize = by as usize * w;
            let mut rx: usize = 0;
            while rx < pw {
                let ax: i32 = px + rx as i32;
                let bx: i32 = ax + dx;
                if ax >= 0 && bx >= 0 && (ax as usize) < w && (bx as usize) < w {
                    let va: f64 = f64::from(prev[a_row + ax as usize]);
                    let vb: f64 = f64::from(curr[b_row + bx as usize]);
                    sa += va;
                    sb += vb;
                    saa += va * va;
                    sbb += vb * vb;
                    sab += va * vb;
                    n += 1.0;
                }
                rx += stride;
            }
        }
        ry += stride;
    }
    if n < 4.0 {
        return -1.0;
    }
    let va: f64 = saa - sa * sa / n;
    let vb: f64 = sbb - sb * sb / n;
    if va <= TRACK_EPSILON || vb <= TRACK_EPSILON {
        return -1.0;
    }
    (sab - sa * sb / n) / (va * vb).sqrt()
}

/// Extracts a compact normalized RGB+luma histogram and 4x4 spatial luminance signature for one frame.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear RGBA32F input frame.
///
/// # Returns
/// - `([f32; 64], [f32; 16])` - Concatenated 4x16 normalized histograms and 16-cell mean luminance grid.
fn frame_scene_signature(frame: &Rgba32FImage) -> ([f32; 64], [f32; 16]) {
    let mut hist: [f32; 64] = [0.0; 64];
    let mut grid: [f32; 16] = [0.0; 16];
    let mut grid_cnt: [u32; 16] = [0; 16];
    let (w_u32, h_u32): (u32, u32) = frame.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 {
        return (hist, grid);
    }
    let px: &[[f32; 4]] = frame.as_raw().as_chunks::<4>().0;
    let step_x: usize = (w / 128).max(1);
    let step_y: usize = (h / 128).max(1);
    let max_bin: f32 = (SCENE_HIST_BINS - 1) as f32;
    let mut total: f32 = 0.0;
    let mut y: usize = 0;
    while y < h {
        let gy: usize = ((y * SCENE_GRID_DIM) / h).min(SCENE_GRID_DIM - 1);
        let row_off: usize = y * w;
        let mut x: usize = 0;
        while x < w {
            let p: [f32; 4] = sanitize_pixel(px[row_off + x]);
            let r: f32 = p[0].clamp(0.0, 1.0);
            let g: f32 = p[1].clamp(0.0, 1.0);
            let b: f32 = p[2].clamp(0.0, 1.0);
            let luma: f32 = ColorMath::luminance([r, g, b]).clamp(0.0, 1.0);
            let br: usize = (r * max_bin).round() as usize;
            let bg: usize = (g * max_bin).round() as usize;
            let bb: usize = (b * max_bin).round() as usize;
            let bl: usize = (luma * max_bin).round() as usize;
            hist[br] += 1.0;
            hist[SCENE_HIST_BINS + bg] += 1.0;
            hist[SCENE_HIST_BINS * 2 + bb] += 1.0;
            hist[SCENE_HIST_BINS * 3 + bl] += 1.0;
            let gx: usize = ((x * SCENE_GRID_DIM) / w).min(SCENE_GRID_DIM - 1);
            let gi: usize = gy * SCENE_GRID_DIM + gx;
            grid[gi] += luma;
            grid_cnt[gi] += 1;
            total += 1.0;
            x += step_x;
        }
        y += step_y;
    }
    if total > 0.0 {
        let inv: f32 = 1.0 / total;
        for h_val in &mut hist {
            *h_val *= inv;
        }
    }
    for i in 0..16 {
        if grid_cnt[i] > 0 {
            grid[i] /= grid_cnt[i] as f32;
        }
    }
    (hist, grid)
}

/// Detects scene-cut boundaries across consecutive video frames using parallel histogram and spatial-grid comparison.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Ordered input frames.
/// - `f64` - Sequence frame rate in frames per second.
/// - `f32` - Normalized cut dissimilarity threshold in `0..=1`.
///
/// # Returns
/// - `Vec<SceneCut>` - Detected scene transitions sorted by ascending frame index.
pub(crate) fn detect_scene_cuts_impl(
    frames: &[Rgba32FImage],
    fps: f64,
    threshold: f32,
) -> Vec<SceneCut> {
    if frames.len() < 2 {
        return Vec::new();
    }
    let rate: f64 = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        DEFAULT_FPS
    };
    let thresh: f32 = if threshold.is_finite() {
        threshold.clamp(0.0, 1.0)
    } else {
        DEFAULT_SCENE_THRESHOLD
    };
    let sigs: Vec<([f32; 64], [f32; 16])> = frames.par_iter().map(frame_scene_signature).collect();
    let mut cuts: Vec<SceneCut> = Vec::new();
    for i in 1..sigs.len() {
        let (h0, g0): &([f32; 64], [f32; 16]) = &sigs[i - 1];
        let (h1, g1): &([f32; 64], [f32; 16]) = &sigs[i];
        let mut h_l1: f32 = 0.0;
        for k in 0..64 {
            h_l1 += (h0[k] - h1[k]).abs();
        }
        let hist_diff: f32 = (h_l1 / 8.0).clamp(0.0, 1.0);
        let mut g_l1: f32 = 0.0;
        for k in 0..16 {
            g_l1 += (g0[k] - g1[k]).abs();
        }
        let grid_diff: f32 = (g_l1 / 16.0).clamp(0.0, 1.0);
        let score: f32 = (0.65 * hist_diff + 0.35 * grid_diff).clamp(0.0, 1.0);
        if score >= thresh {
            cuts.push(SceneCut {
                time_sec: i as f64 / rate,
                frame_index: i,
                score,
            });
        }
    }
    cuts
}
