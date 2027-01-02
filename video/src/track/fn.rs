use super::*;

/// Tracks a normalized patch across consecutive frames using coarse-to-fine NCC.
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
    let valid_patch: bool = patch.get_width() > 0.01
        && patch.get_height() > 0.01
        && patch.get_x() >= 0.0
        && patch.get_y() >= 0.0;
    if !valid_patch {
        return Err(ERR_TRACK_PATCH.to_string());
    }
    let (w, h): (u32, u32) = frames[0].dimensions();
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
    let mut points: Vec<TrackPoint> = Vec::with_capacity(frames.len());
    points.push(TrackPoint {
        time_sec: start_sec,
        dx: 0.0,
        dy: 0.0,
        confidence: 1.0,
    });
    for i in 1..frames.len() {
        let (dx, dy, conf): (f32, f32, f32) = match_patch_ncc_offset(
            &lumas[i - 1],
            &lumas[i],
            (w as usize, h as usize),
            (cur_x.round() as i32, cur_y.round() as i32, pw, ph),
            (0, 0),
            search,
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

/// Estimates 4-DOF similarity motion from two pre-extracted luminance planes via two-stage 4-quadrant NCC + Procrustes fit.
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
    let search: i32 = search_radius.clamp(2, 48);
    let cpw: usize = (w / 2).max(8);
    let cph: usize = (h / 2).max(8);
    let cpx: i32 = ((w - cpw) / 2) as i32;
    let cpy: i32 = ((h - cph) / 2) as i32;
    let (base_dx, base_dy, base_conf): (f32, f32, f32) =
        match_patch_ncc_offset(prev, curr, dims, (cpx, cpy, cpw, cph), (0, 0), search);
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
    let mut pairs: Vec<(f64, f64, f64, f64, f64)> = Vec::with_capacity(4);
    for &(px, py) in &quads {
        let (dx, dy, conf): (f32, f32, f32) =
            match_patch_ncc_offset(prev, curr, dims, (px, py, qw, qh), init_shift, search);
        if conf > STAB_MIN_CONFIDENCE {
            let ux: f64 = f64::from(px) + qw as f64 * 0.5 - cx;
            let uy: f64 = f64::from(py) + qh as f64 * 0.5 - cy;
            let vx: f64 = ux + f64::from(dx);
            let vy: f64 = uy + f64::from(dy);
            pairs.push((ux, uy, vx, vy, f64::from(conf.clamp(0.0, 1.0))));
        }
    }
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

/// Stabilizes camera translation, rotation and scale shake across a frame sequence via 4-DOF trajectory smoothing.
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
    if frames.is_empty() {
        return Err(ERR_TRACK_EMPTY.to_string());
    }
    if frames.len() == 1 {
        return Ok(vec![frames[0].clone()]);
    }
    let (w_u32, h_u32): (u32, u32) = frames[0].dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w < 16 || h < 16 {
        return Ok(frames.to_vec());
    }
    let lumas: Vec<Vec<f32>> = frames.par_iter().map(frame_luma).collect();
    let n: usize = frames.len();
    let mut cum_tx: Vec<f64> = vec![0.0; n];
    let mut cum_ty: Vec<f64> = vec![0.0; n];
    let mut cum_rot: Vec<f64> = vec![0.0; n];
    let mut cum_lns: Vec<f64> = vec![0.0; n];
    for i in 1..n {
        let m: Motion4Dof = estimate_4dof_luma(&lumas[i - 1], &lumas[i], (w, h), search_radius);
        let (sin_d, cos_d): (f64, f64) = f64::from(m.get_rotation_deg()).to_radians().sin_cos();
        let sc: f64 = f64::from(m.get_scale()).max(0.1);
        let ptx: f64 = cum_tx[i - 1];
        let pty: f64 = cum_ty[i - 1];
        cum_tx[i] = sc * (cos_d * ptx - sin_d * pty) + f64::from(m.get_tx());
        cum_ty[i] = sc * (sin_d * ptx + cos_d * pty) + f64::from(m.get_ty());
        cum_rot[i] = cum_rot[i - 1] + f64::from(m.get_rotation_deg());
        cum_lns[i] = cum_lns[i - 1] + sc.ln();
    }
    let rad: usize = smooth_radius.max(1);
    let mut sm_tx: Vec<f64> = vec![0.0; n];
    let mut sm_ty: Vec<f64> = vec![0.0; n];
    let mut sm_rot: Vec<f64> = vec![0.0; n];
    let mut sm_lns: Vec<f64> = vec![0.0; n];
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
        sm_tx[i] = ax * inv_cnt;
        sm_ty[i] = ay * inv_cnt;
        sm_rot[i] = ar * inv_cnt;
        sm_lns[i] = als * inv_cnt;
    }
    let cx: f32 = w as f32 * 0.5;
    let cy: f32 = h as f32 * 0.5;
    Ok(frames
        .par_iter()
        .enumerate()
        .map(|(i, frame): (usize, &Rgba32FImage)| {
            let d_tx: f32 = (cum_tx[i] - sm_tx[i]) as f32;
            let d_ty: f32 = (cum_ty[i] - sm_ty[i]) as f32;
            let d_rot: f32 = (cum_rot[i] - sm_rot[i]) as f32;
            let d_scale: f32 = (cum_lns[i] - sm_lns[i]).exp().clamp(0.5, 2.0) as f32;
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

/// Computes Rec.709 luminance plane for fast NCC correlation.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear frame.
///
/// # Returns
/// - `Vec<f32>` - Row-major luminance samples.
fn frame_luma(frame: &Rgba32FImage) -> Vec<f32> {
    frame
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p: &[f32; 4]| ColorMath::luminance([p[0], p[1], p[2]]))
        .collect()
}

/// Finds the subpixel displacement of a template patch between two luminance planes around an initial shift hint.
///
/// # Arguments
/// - `&[f32]` - Previous frame luminance.
/// - `&[f32]` - Current frame luminance.
/// - `(usize, usize)` - Frame `(width, height)`.
/// - `(i32, i32, usize, usize)` - Template `(px, py, pw, ph)`.
/// - `(i32, i32)` - Initial coarse shift hint `(init_dx, init_dy)`.
/// - `i32` - Search radius in pixels around the hint.
///
/// # Returns
/// - `(f32, f32, f32)` - Subpixel `(dx, dy)` and peak NCC confidence.
fn match_patch_ncc_offset(
    prev: &[f32],
    curr: &[f32],
    dims: (usize, usize),
    patch: (i32, i32, usize, usize),
    init_shift: (i32, i32),
    search: i32,
) -> (f32, f32, f32) {
    let (width, height): (usize, usize) = dims;
    let (px, py, pw, ph): (i32, i32, usize, usize) = patch;
    let (ix, iy): (i32, i32) = init_shift;
    let stride: usize = ((pw.max(ph)) / 16).max(1);
    let coords: Vec<(i32, i32)> = (-search..=search)
        .flat_map(|dy: i32| (-search..=search).map(move |dx: i32| (ix + dx, iy + dy)))
        .collect();
    let best: (f64, i32, i32) = coords
        .par_iter()
        .map(|&(dx, dy): &(i32, i32)| {
            let s: f64 = ncc_score(
                prev,
                curr,
                (width, height),
                (px, py, pw, ph),
                (dx, dy),
                stride,
            );
            (s, dx, dy)
        })
        .reduce(
            || (f64::NEG_INFINITY, ix, iy),
            |a: (f64, i32, i32), b: (f64, i32, i32)| if b.0 > a.0 { b } else { a },
        );
    if !best.0.is_finite() || best.0 < 0.1 {
        return (0.0, 0.0, 0.0);
    }
    let sc: f64 = ncc_score(
        prev,
        curr,
        (width, height),
        (px, py, pw, ph),
        (best.1, best.2),
        1,
    );
    let sl: f64 = ncc_score(
        prev,
        curr,
        (width, height),
        (px, py, pw, ph),
        (best.1 - 1, best.2),
        1,
    );
    let sr: f64 = ncc_score(
        prev,
        curr,
        (width, height),
        (px, py, pw, ph),
        (best.1 + 1, best.2),
        1,
    );
    let su: f64 = ncc_score(
        prev,
        curr,
        (width, height),
        (px, py, pw, ph),
        (best.1, best.2 - 1),
        1,
    );
    let sd: f64 = ncc_score(
        prev,
        curr,
        (width, height),
        (px, py, pw, ph),
        (best.1, best.2 + 1),
        1,
    );
    let fx: f32 = parabolic_peak(sl, sc, sr);
    let fy: f32 = parabolic_peak(su, sc, sd);
    (
        best.1 as f32 + fx,
        best.2 as f32 + fy,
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

/// Estimates a bounded subpixel peak offset from three consecutive samples.
///
/// # Arguments
/// - `f64` - Left sample.
/// - `f64` - Center peak sample.
/// - `f64` - Right sample.
///
/// # Returns
/// - `f32` - Subpixel offset in `-0.5..=0.5`.
fn parabolic_peak(left: f64, center: f64, right: f64) -> f32 {
    let denom: f64 = left - 2.0 * center + right;
    if denom >= -TRACK_EPSILON {
        0.0
    } else {
        (0.5 * (left - right) / denom).clamp(-0.5, 0.5) as f32
    }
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
