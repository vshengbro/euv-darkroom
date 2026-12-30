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
/// `Result<Vec<TrackPoint>, String>` - Tracked points per frame.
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
        let (dx, dy, conf): (f32, f32, f32) = match_patch_ncc(
            &lumas[i - 1],
            &lumas[i],
            (w as usize, h as usize),
            (cur_x.round() as i32, cur_y.round() as i32, pw, ph),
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

/// Stabilizes camera translation shake across a frame sequence.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Input video frames.
/// - `usize` - Smoothing window half-width in frames.
/// - `i32` - Search radius in pixels.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - Stabilized frames.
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
    let (w, h): (u32, u32) = frames[0].dimensions();
    let patch: TrackPatch = TrackPatch {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
        search_radius: search_radius.clamp(2, 48),
    };
    let points: Vec<TrackPoint> = track_patch_sequence(frames, DEFAULT_FPS, 0.0, &patch)?;
    let n: usize = points.len();
    let rad: usize = smooth_radius.max(1);
    let mut smooth_dx: Vec<f32> = vec![0.0; n];
    let mut smooth_dy: Vec<f32> = vec![0.0; n];
    for i in 0..n {
        let lo: usize = i.saturating_sub(rad);
        let hi: usize = (i + rad).min(n - 1);
        let cnt: f32 = (hi - lo + 1) as f32;
        let mut sx: f32 = 0.0;
        let mut sy: f32 = 0.0;
        for pt in &points[lo..=hi] {
            sx += pt.get_dx();
            sy += pt.get_dy();
        }
        smooth_dx[i] = sx / cnt;
        smooth_dy[i] = sy / cnt;
    }
    Ok(frames
        .par_iter()
        .enumerate()
        .map(|(i, frame): (usize, &Rgba32FImage)| {
            let corr_x: f32 = (points[i].get_dx() - smooth_dx[i]) * w as f32;
            let corr_y: f32 = (points[i].get_dy() - smooth_dy[i]) * h as f32;
            if corr_x.abs() < 1.0e-3 && corr_y.abs() < 1.0e-3 {
                return frame.clone();
            }
            let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
            let stride: usize = w as usize * 4;
            out.as_mut().par_chunks_mut(stride).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    for x in 0..w as usize {
                        let px: [f32; 4] = Resampler::sample(
                            frame,
                            x as f32 + corr_x,
                            y as f32 + corr_y,
                            ResampleFilter::Bilinear,
                            true,
                        );
                        row[x * 4..x * 4 + 4].copy_from_slice(&px);
                    }
                },
            );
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
/// `Vec<f32>` - Row-major luminance samples.
fn frame_luma(frame: &Rgba32FImage) -> Vec<f32> {
    frame
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p: &[f32; 4]| ColorMath::luminance([p[0], p[1], p[2]]))
        .collect()
}

/// Finds the subpixel displacement of a template patch between two luminance planes via NCC.
///
/// # Arguments
/// - `&[f32]` - Previous frame luminance.
/// - `&[f32]` - Current frame luminance.
/// - `(usize, usize)` - Frame `(width, height)`.
/// - `(i32, i32, usize, usize)` - Template `(px, py, pw, ph)`.
/// - `i32` - Search radius in pixels.
///
/// # Returns
/// `(f32, f32, f32)` - Subpixel `(dx, dy)` and peak NCC confidence.
fn match_patch_ncc(
    prev: &[f32],
    curr: &[f32],
    dims: (usize, usize),
    patch: (i32, i32, usize, usize),
    search: i32,
) -> (f32, f32, f32) {
    let (width, height): (usize, usize) = dims;
    let (px, py, pw, ph): (i32, i32, usize, usize) = patch;
    let stride: usize = ((pw.max(ph)) / 16).max(1);
    let coords: Vec<(i32, i32)> = (-search..=search)
        .flat_map(|dy: i32| (-search..=search).map(move |dx: i32| (dx, dy)))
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
            || (f64::NEG_INFINITY, 0, 0),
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
/// `f64` - Correlation score in `-1..=1`, or `-1.0` when overlap is insufficient.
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
/// `f32` - Subpixel offset in `-0.5..=0.5`.
fn parabolic_peak(left: f64, center: f64, right: f64) -> f32 {
    let denom: f64 = left - 2.0 * center + right;
    if denom >= -TRACK_EPSILON {
        0.0
    } else {
        (0.5 * (left - right) / denom).clamp(-0.5, 0.5) as f32
    }
}
