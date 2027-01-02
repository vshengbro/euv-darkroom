use super::*;

/// Multiply two 3x3 row-major projective matrices `a * b`.
///
/// # Arguments
///
/// - `[f64; 9]` - Left 3x3 matrix.
/// - `[f64; 9]` - Right 3x3 matrix.
///
/// # Returns
///
/// - `[f64; 9]` - Matrix product normalized when `out[8]` is non-zero.
pub(crate) fn mat3_mul_f64(a: [f64; 9], b: [f64; 9]) -> [f64; 9] {
    let mut out: [f64; 9] = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    if out[8].abs() > 1.0e-12 {
        let inv: f64 = 1.0 / out[8];
        for v in &mut out {
            *v *= inv;
        }
    }
    out
}

/// Invert a 3x3 row-major projective matrix.
///
/// # Arguments
///
/// - `[f64; 9]` - Input 3x3 matrix.
///
/// # Returns
///
/// - `Option<[f64; 9]>` - Inverse matrix when nonsingular.
pub(crate) fn mat3_inv_f64(m: [f64; 9]) -> Option<[f64; 9]> {
    let c00: f64 = m[4] * m[8] - m[5] * m[7];
    let c01: f64 = -(m[3] * m[8] - m[5] * m[6]);
    let c02: f64 = m[3] * m[7] - m[4] * m[6];
    let c10: f64 = -(m[1] * m[8] - m[2] * m[7]);
    let c11: f64 = m[0] * m[8] - m[2] * m[6];
    let c12: f64 = -(m[0] * m[7] - m[1] * m[6]);
    let c20: f64 = m[1] * m[5] - m[2] * m[4];
    let c21: f64 = -(m[0] * m[5] - m[2] * m[3]);
    let c22: f64 = m[0] * m[4] - m[1] * m[3];
    let det: f64 = m[0] * c00 + m[1] * c01 + m[2] * c02;
    if det.abs() <= 1.0e-12 || !det.is_finite() {
        return None;
    }
    let inv: f64 = 1.0 / det;
    Some([
        c00 * inv,
        c10 * inv,
        c20 * inv,
        c01 * inv,
        c11 * inv,
        c21 * inv,
        c02 * inv,
        c12 * inv,
        c22 * inv,
    ])
}

/// Project a 2D point `(x, y)` through a 3x3 homography matrix.
///
/// # Arguments
///
/// - `[f64; 9]` - Row-major 3x3 homography.
/// - `f64` - Source X coordinate.
/// - `f64` - Source Y coordinate.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Projected point when homogeneous `w > 1e-6`.
pub(crate) fn apply_homography(h: [f64; 9], x: f64, y: f64) -> Option<(f64, f64)> {
    let w: f64 = h[6] * x + h[7] * y + h[8];
    if w.abs() <= 1.0e-6 || !w.is_finite() {
        return None;
    }
    let px: f64 = (h[0] * x + h[1] * y + h[2]) / w;
    let py: f64 = (h[3] * x + h[4] * y + h[5]) / w;
    if !px.is_finite() || !py.is_finite() {
        return None;
    }
    Some((px, py))
}

/// Warp a source frame onto the requested projection surface (`Planar`, `Cylindrical`, or `Spherical`).
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source linear RGBA32F frame.
/// - `PanoramaProjection` - Target projection surface.
/// - `f32` - Focal length in pixels (`<= 0.0` auto-estimates `0.9 * max(w, h)`).
///
/// # Returns
///
/// - `ProjectedFrame` - Projected frame with pixel-accurate valid mask.
pub(crate) fn project_frame(
    frame: &Rgba32FImage,
    projection: PanoramaProjection,
    focal_px: f32,
) -> ProjectedFrame {
    let (w, h): (u32, u32) = frame.dimensions();
    let n: usize = w as usize * h as usize;
    if projection == PanoramaProjection::Planar {
        let valid: Vec<bool> = frame
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .take(n)
            .map(|px: &[f32; 4]| px[3] > 0.0)
            .collect();
        return ProjectedFrame {
            image: frame.clone(),
            valid,
        };
    }
    let f: f32 = if focal_px.is_finite() && focal_px > 1.0 {
        focal_px
    } else {
        0.9 * w.max(h) as f32
    };
    let cx: f32 = (w as f32 - 1.0) * 0.5;
    let cy: f32 = (h as f32 - 1.0) * 0.5;
    let max_theta: f32 = (cx / f).atan();
    let out_w: u32 = ((2.0 * f * max_theta).ceil() as u32).clamp(1, w);
    let out_h: u32 = h;
    let ocx: f32 = (out_w as f32 - 1.0) * 0.5;
    let ocy: f32 = (out_h as f32 - 1.0) * 0.5;
    let ow: usize = out_w as usize;
    let oh: usize = out_h as usize;
    let max_x: f32 = (w - 1) as f32;
    let max_y: f32 = (h - 1) as f32;
    let mut raw: Vec<f32> = vec![0.0; ow * oh * 4];
    let mut valid: Vec<bool> = vec![false; ow * oh];
    raw.par_chunks_exact_mut(ow * 4)
        .zip(valid.par_chunks_exact_mut(ow))
        .enumerate()
        .for_each(
            |(oy, (dst_row, val_row)): (usize, (&mut [f32], &mut [bool]))| {
                let yc: f32 = oy as f32 - ocy;
                for (ox, valid_slot) in val_row.iter_mut().enumerate() {
                    let xc: f32 = ox as f32 - ocx;
                    let theta: f32 = xc / f;
                    let cos_t: f32 = theta.cos();
                    if cos_t <= 0.15 {
                        continue;
                    }
                    let sx: f32 = f * theta.tan() + cx;
                    let sy: f32 = match projection {
                        PanoramaProjection::Cylindrical => yc / cos_t + cy,
                        PanoramaProjection::Spherical => {
                            let phi: f32 = yc / f;
                            if phi.cos() <= 0.15 {
                                continue;
                            }
                            f * phi.tan() / cos_t + cy
                        }
                        PanoramaProjection::Planar => oy as f32,
                    };
                    if sx >= 0.0 && sx <= max_x && sy >= 0.0 && sy <= max_y {
                        let px: [f32; 4] =
                            Resampler::sample(frame, sx, sy, ResampleFilter::Bicubic, false);
                        let base: usize = ox * 4;
                        dst_row[base..base + 4].copy_from_slice(&px);
                        *valid_slot = px[3] > 0.0;
                    }
                }
            },
        );
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(out_w, out_h, raw).unwrap_or_else(|| frame.clone());
    ProjectedFrame { image, valid }
}

/// Detect grid-distributed Harris corners and extract oriented 8x8 normalized descriptors.
///
/// # Arguments
///
/// - `&ProjectedFrame` - Projected frame and valid mask.
///
/// # Returns
///
/// - `Vec<PanoKeypoint>` - Up to `PANO_MAX_KEYPOINTS` strong spatial keypoints with descriptors.
pub(crate) fn extract_keypoints(pf: &ProjectedFrame) -> Vec<PanoKeypoint> {
    let (orig_w, orig_h): (u32, u32) = pf.image.dimensions();
    let ow: usize = orig_w as usize;
    let oh: usize = orig_h as usize;
    if ow < 20 || oh < 20 {
        return Vec::new();
    }
    let full_luma: Vec<f32> = luma_plane(&pf.image);
    let (luma, valid_s, w, h, scale): (Vec<f32>, Vec<bool>, usize, usize, f32) =
        if ow.max(oh) > 1024 {
            let (ds, nw, nh): (Vec<f32>, usize, usize) = pyramid_downsample(&full_luma, ow, oh);
            let mut v_ds: Vec<bool> = vec![false; nw * nh];
            for y in 0..nh {
                let sy: usize = (y * 2).min(oh - 1);
                for x in 0..nw {
                    let sx: usize = (x * 2).min(ow - 1);
                    v_ds[y * nw + x] = pf.valid[sy * ow + sx];
                }
            }
            (ds, v_ds, nw, nh, 2.0)
        } else {
            (full_luma, pf.valid.clone(), ow, oh, 1.0)
        };
    let n: usize = w * h;
    let mut ix_plane: Vec<f32> = vec![0.0; n];
    let mut iy_plane: Vec<f32> = vec![0.0; n];
    let mut ixx: Vec<f32> = vec![0.0; n];
    let mut iyy: Vec<f32> = vec![0.0; n];
    let mut ixy: Vec<f32> = vec![0.0; n];
    ix_plane
        .par_chunks_exact_mut(w)
        .zip(iy_plane.par_chunks_exact_mut(w))
        .enumerate()
        .for_each(|(y, (gx_r, gy_r)): (usize, (&mut [f32], &mut [f32]))| {
            let ym: usize = y.saturating_sub(1) * w;
            let y0: usize = y * w;
            let yp: usize = (y + 1).min(h - 1) * w;
            for x in 0..w {
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(w - 1);
                gx_r[x] = (luma[ym + xp] + 2.0 * luma[y0 + xp] + luma[yp + xp])
                    - (luma[ym + xm] + 2.0 * luma[y0 + xm] + luma[yp + xm]);
                gy_r[x] = (luma[yp + xm] + 2.0 * luma[yp + x] + luma[yp + xp])
                    - (luma[ym + xm] + 2.0 * luma[ym + x] + luma[ym + xp]);
            }
        });
    ixx.par_iter_mut()
        .zip(iyy.par_iter_mut())
        .zip(ixy.par_iter_mut())
        .enumerate()
        .for_each(
            |(i, ((xx, yy), xy)): (usize, ((&mut f32, &mut f32), &mut f32))| {
                let gx: f32 = ix_plane[i];
                let gy: f32 = iy_plane[i];
                *xx = gx * gx;
                *yy = gy * gy;
                *xy = gx * gy;
            },
        );
    let sxx: Vec<f32> = box_blur_plane(&ixx, w as u32, h as u32, 2);
    let syy: Vec<f32> = box_blur_plane(&iyy, w as u32, h as u32, 2);
    let sxy: Vec<f32> = box_blur_plane(&ixy, w as u32, h as u32, 2);
    let sgx: Vec<f32> = box_blur_plane(&ix_plane, w as u32, h as u32, 5);
    let sgy: Vec<f32> = box_blur_plane(&iy_plane, w as u32, h as u32, 5);
    let mut grad_mag: Vec<f32> = vec![0.0; n];
    grad_mag
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut f32)| {
            *dst = (ix_plane[i] * ix_plane[i] + iy_plane[i] * iy_plane[i]).sqrt();
        });
    let smag: Vec<f32> = box_blur_plane(&grad_mag, w as u32, h as u32, 5);
    let mut resp: Vec<f32> = vec![0.0; n];
    resp.par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut f32)| {
            let det: f32 = sxx[i] * syy[i] - sxy[i] * sxy[i];
            let trace: f32 = sxx[i] + syy[i];
            let r: f32 = det - 0.04 * trace * trace;
            *dst = if r.is_finite() && r > 0.0 { r } else { 0.0 };
        });
    let margin: usize = 9;
    if w <= 2 * margin + 2 || h <= 2 * margin + 2 {
        return Vec::new();
    }
    let cells: usize = 8;
    let mut buckets: Vec<Vec<(usize, usize, f32)>> = vec![Vec::new(); cells * cells];
    for y in margin..h - margin {
        let row: usize = y * w;
        let cy: usize = ((y - margin) * cells / (h - 2 * margin)).min(cells - 1);
        for x in margin..w - margin {
            let r: f32 = resp[row + x];
            if r <= 1.0e-7 {
                continue;
            }
            if !valid_s[(y - margin) * w + (x - margin)]
                || !valid_s[(y - margin) * w + (x + margin)]
                || !valid_s[(y + margin) * w + (x - margin)]
                || !valid_s[(y + margin) * w + (x + margin)]
            {
                continue;
            }
            let mut is_max: bool = true;
            for ny in y - 1..=y + 1 {
                let nr: usize = ny * w;
                for nx in x - 1..=x + 1 {
                    if (nx != x || ny != y) && resp[nr + nx] > r {
                        is_max = false;
                        break;
                    }
                }
                if !is_max {
                    break;
                }
            }
            if is_max {
                let cx: usize = ((x - margin) * cells / (w - 2 * margin)).min(cells - 1);
                buckets[cy * cells + cx].push((x, y, r));
            }
        }
    }
    let per_cell: usize = (PANO_MAX_KEYPOINTS / (cells * cells)).max(4) * 2;
    let mut candidates: Vec<(usize, usize, f32)> = Vec::new();
    for bucket in &mut buckets {
        bucket.sort_unstable_by(|a: &(usize, usize, f32), b: &(usize, usize, f32)| {
            b.2.total_cmp(&a.2)
        });
        candidates.extend(bucket.iter().take(per_cell).copied());
    }
    candidates
        .sort_unstable_by(|a: &(usize, usize, f32), b: &(usize, usize, f32)| b.2.total_cmp(&a.2));
    let mut selected: Vec<(usize, usize, f32)> = Vec::with_capacity(PANO_MAX_KEYPOINTS);
    for cand in candidates {
        if selected.len() >= PANO_MAX_KEYPOINTS {
            break;
        }
        let too_close: bool = selected.iter().any(|&(sx, sy, _): &(usize, usize, f32)| {
            let dx: isize = cand.0 as isize - sx as isize;
            let dy: isize = cand.1 as isize - sy as isize;
            dx * dx + dy * dy < 25
        });
        if !too_close {
            selected.push(cand);
        }
    }
    let mut kps: Vec<PanoKeypoint> = Vec::with_capacity(selected.len());
    for (x, y, _score) in selected {
        let idx: usize = y * w + x;
        let gx: f32 = sgx[idx];
        let gy: f32 = sgy[idx];
        let g_norm: f32 = (gx * gx + gy * gy).sqrt();
        let coherence: f32 = g_norm / smag[idx].max(1.0e-5);
        let (sin_t, cos_t): (f32, f32) = if coherence > 0.45 && g_norm > 1.0e-4 {
            gy.atan2(gx).sin_cos()
        } else {
            (0.0, 1.0)
        };
        let mut desc: [f32; 64] = [0.0; 64];
        let fx0: f32 = x as f32;
        let fy0: f32 = y as f32;
        let mut fine_sum: f32 = 0.0;
        for py in 0..4 {
            let oy: f32 = (py as f32 - 1.5) * 2.0;
            for px in 0..8 {
                let ox: f32 = (px as f32 - 3.5) * 1.75;
                let rx: f32 = fx0 + ox * cos_t - oy * sin_t;
                let ry: f32 = fy0 + ox * sin_t + oy * cos_t;
                let val: f32 = sample_plane_bilinear(&luma, w, h, rx, ry);
                desc[py * 8 + px] = val;
                fine_sum += val;
            }
        }
        let mut wide_sum: f32 = 0.0;
        for py in 0..4 {
            let oy: f32 = (py as f32 - 1.5) * 5.0;
            for px in 0..8 {
                let ox: f32 = (px as f32 - 3.5) * 3.5;
                let rx: f32 = fx0 + ox * cos_t - oy * sin_t;
                let ry: f32 = fy0 + ox * sin_t + oy * cos_t;
                let val: f32 = sample_plane_bilinear(&luma, w, h, rx, ry);
                desc[32 + py * 8 + px] = val;
                wide_sum += val;
            }
        }
        let fine_mean: f32 = fine_sum * (1.0 / 32.0);
        let wide_mean: f32 = wide_sum * (1.0 / 32.0);
        let mut norm2: f32 = 0.0;
        for v in &mut desc[..32] {
            *v -= fine_mean;
            norm2 += *v * *v;
        }
        for v in &mut desc[32..] {
            *v -= wide_mean;
            norm2 += *v * *v;
        }
        if norm2 <= 1.0e-8 {
            continue;
        }
        let inv_n: f32 = 1.0 / norm2.sqrt();
        for v in &mut desc {
            *v *= inv_n;
        }
        kps.push(PanoKeypoint {
            x: fx0 * scale,
            y: fy0 * scale,
            desc,
        });
    }
    kps
}

/// Match descriptors from source frame to destination frame keeping top-2 candidates for RANSAC robustness on repetitive textures.
///
/// # Arguments
///
/// - `&[PanoKeypoint]` - Source frame keypoints.
/// - `&[PanoKeypoint]` - Destination frame keypoints.
///
/// # Returns
///
/// - `Vec<([f64; 2], [f64; 2])>` - Matched coordinate pairs `(src_xy, dst_xy)`.
pub(crate) fn match_keypoints(
    src: &[PanoKeypoint],
    dst: &[PanoKeypoint],
) -> Vec<([f64; 2], [f64; 2])> {
    if src.is_empty() || dst.len() < 2 {
        return Vec::new();
    }
    let scored: Vec<(usize, usize, f32, usize, f32)> = src
        .par_iter()
        .enumerate()
        .map(|(si, sk): (usize, &PanoKeypoint)| {
            let mut best_d: f32 = f32::INFINITY;
            let mut second_d: f32 = f32::INFINITY;
            let mut best_j: usize = 0;
            let mut second_j: usize = 0;
            for (di, dk) in dst.iter().enumerate() {
                let mut d2: f32 = 0.0;
                for k in 0..64 {
                    let diff: f32 = sk.desc[k] - dk.desc[k];
                    d2 += diff * diff;
                }
                if d2 < best_d {
                    second_d = best_d;
                    second_j = best_j;
                    best_d = d2;
                    best_j = di;
                } else if d2 < second_d {
                    second_d = d2;
                    second_j = di;
                }
            }
            (si, best_j, best_d, second_j, second_d)
        })
        .collect();
    let mut pairs: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for &(si, bj, bd, _, sd) in &scored {
        if bd < 0.72 * sd && bd < 0.75 {
            pairs.push((
                [f64::from(src[si].x), f64::from(src[si].y)],
                [f64::from(dst[bj].x), f64::from(dst[bj].y)],
            ));
        }
    }
    if pairs.len() < 16 {
        let mut by_dist: Vec<(usize, usize, f32)> = Vec::with_capacity(scored.len() * 2);
        for &(si, bj, bd, sj, sd) in &scored {
            if bd < 0.55 {
                by_dist.push((si, bj, bd));
            }
            if sd < 0.55 {
                by_dist.push((si, sj, sd));
            }
        }
        by_dist.sort_unstable_by(|a: &(usize, usize, f32), b: &(usize, usize, f32)| {
            a.2.total_cmp(&b.2)
        });
        pairs.clear();
        for (si, di, _) in by_dist.into_iter().take(180) {
            pairs.push((
                [f64::from(src[si].x), f64::from(src[si].y)],
                [f64::from(dst[di].x), f64::from(dst[di].y)],
            ));
        }
    }
    pairs
}

/// Compute Hartley isotropic normalization matrix and its inverse for a set of 2D point correspondences.
///
/// # Arguments
///
/// - `&[([f64; 2], [f64; 2])]` - Point pair slice `(src, dst)`.
/// - `bool` - Normalize destination points when `true`, or source points when `false`.
///
/// # Returns
///
/// - `([f64; 9], [f64; 9])` - Pair `(T, T_inv)` of 3x3 normalization matrices.
fn hartley_normalize(pts: &[([f64; 2], [f64; 2])], use_dst: bool) -> ([f64; 9], [f64; 9]) {
    let mut mx: f64 = 0.0;
    let mut my: f64 = 0.0;
    for &(s, d) in pts {
        let p: [f64; 2] = if use_dst { d } else { s };
        mx += p[0];
        my += p[1];
    }
    let inv_n: f64 = 1.0 / pts.len() as f64;
    mx *= inv_n;
    my *= inv_n;
    let mut dist: f64 = 0.0;
    for &(s, d) in pts {
        let p: [f64; 2] = if use_dst { d } else { s };
        dist += ((p[0] - mx).powi(2) + (p[1] - my).powi(2)).sqrt();
    }
    let mean_d: f64 = (dist * inv_n).max(1.0e-6);
    let sc: f64 = 2.0_f64.sqrt() / mean_d;
    let t: [f64; 9] = [sc, 0.0, -sc * mx, 0.0, sc, -sc * my, 0.0, 0.0, 1.0];
    let inv_sc: f64 = 1.0 / sc;
    let t_inv: [f64; 9] = [inv_sc, 0.0, mx, 0.0, inv_sc, my, 0.0, 0.0, 1.0];
    (t, t_inv)
}

/// Fit a 3x3 homography mapping `src -> dst` via Hartley-normalized DLT least squares.
///
/// # Arguments
///
/// - `&[([f64; 2], [f64; 2])]` - At least four matched point pairs `(src, dst)`.
///
/// # Returns
///
/// - `Option<[f64; 9]>` - Row-major 3x3 homography matrix when well-conditioned.
fn fit_homography_dlt(pairs: &[([f64; 2], [f64; 2])]) -> Option<[f64; 9]> {
    let m: usize = pairs.len();
    if m < 4 {
        return None;
    }
    let (ts, _): ([f64; 9], [f64; 9]) = hartley_normalize(pairs, false);
    let (td, td_inv): ([f64; 9], [f64; 9]) = hartley_normalize(pairs, true);
    let mut ata: Vec<Vec<f64>> = vec![vec![0.0; 8]; 8];
    let mut atb: Vec<f64> = vec![0.0; 8];
    for &(s, d) in pairs {
        let sx: f64 = ts[0] * s[0] + ts[2];
        let sy: f64 = ts[4] * s[1] + ts[5];
        let dx: f64 = td[0] * d[0] + td[2];
        let dy: f64 = td[4] * d[1] + td[5];
        let row1: [f64; 8] = [sx, sy, 1.0, 0.0, 0.0, 0.0, -dx * sx, -dx * sy];
        let row2: [f64; 8] = [0.0, 0.0, 0.0, sx, sy, 1.0, -dy * sx, -dy * sy];
        for i in 0..8 {
            atb[i] += row1[i] * dx + row2[i] * dy;
            for j in 0..8 {
                ata[i][j] += row1[i] * row1[j] + row2[i] * row2[j];
            }
        }
    }
    for (i, row) in ata.iter_mut().enumerate() {
        row[i] += 1.0e-10;
    }
    let sol: Vec<f64> = solve_linear(ata, atb)?;
    let h_norm: [f64; 9] = [
        sol[0], sol[1], sol[2], sol[3], sol[4], sol[5], sol[6], sol[7], 1.0,
    ];
    let h: [f64; 9] = mat3_mul_f64(td_inv, mat3_mul_f64(h_norm, ts));
    let det2: f64 = h[0] * h[4] - h[1] * h[3];
    if !(0.25..=4.0).contains(&det2) {
        return None;
    }
    Some(h)
}

/// Evaluate overlap ZNCC correlation between destination frame and source frame mapped by `h_src_to_dst`.
///
/// # Arguments
///
/// - `&ProjectedFrame` - Destination anchor frame.
/// - `&ProjectedFrame` - Source frame being mapped into destination coordinates.
/// - `[f64; 9]` - Homography mapping `src -> dst`.
///
/// # Returns
///
/// - `(f64, usize)` - Overlap ZNCC score in `[-1, 1]` and valid overlapping sample count.
pub(crate) fn overlap_zncc(
    dst: &ProjectedFrame,
    src: &ProjectedFrame,
    h_src_to_dst: [f64; 9],
) -> (f64, usize) {
    let Some(h_inv) = mat3_inv_f64(h_src_to_dst) else {
        return (-1.0, 0);
    };
    let (dw, dh): (u32, u32) = dst.image.dimensions();
    let (sw, sh): (u32, u32) = src.image.dimensions();
    if dw.min(dh) == 0 || sw.min(sh) < 2 {
        return (-1.0, 0);
    }
    let dwu: usize = dw as usize;
    let swu: usize = sw as usize;
    let shu: usize = sh as usize;
    let d_raw: Vec<f32> = luma_plane(&dst.image);
    let s_raw: Vec<f32> = luma_plane(&src.image);
    let d_blur: Vec<f32> = box_blur_plane(&d_raw, dw, dh, 4);
    let s_blur: Vec<f32> = box_blur_plane(&s_raw, sw, sh, 4);
    let d_luma: Vec<f32> = d_raw
        .iter()
        .zip(d_blur.iter())
        .map(|(&v, &b): (&f32, &f32)| v - b)
        .collect();
    let s_luma: Vec<f32> = s_raw
        .iter()
        .zip(s_blur.iter())
        .map(|(&v, &b): (&f32, &f32)| v - b)
        .collect();
    let step: usize = (dwu.max(dh as usize) / 96).max(1);
    let mut sum_a: f64 = 0.0;
    let mut sum_b: f64 = 0.0;
    let mut sum_aa: f64 = 0.0;
    let mut sum_bb: f64 = 0.0;
    let mut sum_ab: f64 = 0.0;
    let mut cnt: usize = 0;
    let mut y: usize = 0;
    while y < dh as usize {
        let mut x: usize = 0;
        while x < dwu {
            if dst.valid[y * dwu + x]
                && let Some((sx, sy)) = apply_homography(h_inv, x as f64, y as f64)
                && sx >= 0.0
                && sx <= (sw - 1) as f64
                && sy >= 0.0
                && sy <= (sh - 1) as f64
            {
                let sxi: usize = sx.round() as usize;
                let syi: usize = sy.round() as usize;
                if src.valid[syi * swu + sxi] {
                    let a: f64 = f64::from(d_luma[y * dwu + x]);
                    let b: f64 = f64::from(sample_plane_bilinear(
                        &s_luma, swu, shu, sx as f32, sy as f32,
                    ));
                    sum_a += a;
                    sum_b += b;
                    sum_aa += a * a;
                    sum_bb += b * b;
                    sum_ab += a * b;
                    cnt += 1;
                }
            }
            x += step;
        }
        y += step;
    }
    if cnt < 32 {
        return (-1.0, cnt);
    }
    let cf: f64 = cnt as f64;
    let va: f64 = (sum_aa - sum_a * sum_a / cf).max(0.0);
    let vb: f64 = (sum_bb - sum_b * sum_b / cf).max(0.0);
    let denom: f64 = (va * vb).sqrt();
    if denom <= 1.0e-9 {
        return (0.0, cnt);
    }
    ((sum_ab - sum_a * sum_b / cf) / denom, cnt)
}

/// Estimate a fast subpixel translation candidate mapping `src -> dst` via `ImageMath::phase_correlate_subpixel` when both projected frames share dimensions.
///
/// # Arguments
///
/// - `&ProjectedFrame` - Destination anchor frame.
/// - `&ProjectedFrame` - Source neighbor frame.
///
/// # Returns
///
/// - `Option<[f64; 9]>` - Candidate 3x3 translation matrix when phase correlation finds a strong peak.
fn phase_correlate_translation(dst: &ProjectedFrame, src: &ProjectedFrame) -> Option<[f64; 9]> {
    let (dw, dh): (u32, u32) = dst.image.dimensions();
    let (sw, sh): (u32, u32) = src.image.dimensions();
    if dw != sw || dh != sh || dw.min(dh) < 16 {
        return None;
    }
    let d_luma: Vec<f32> = luma_plane(&dst.image);
    let s_luma: Vec<f32> = luma_plane(&src.image);
    let (dx, dy, peak): (f32, f32, f32) =
        ImageMath::phase_correlate_subpixel(&d_luma, &s_luma, dw as usize, dh as usize).ok()?;
    if !dx.is_finite() || !dy.is_finite() || !peak.is_finite() || peak < 0.02 {
        return None;
    }
    Some([
        1.0,
        0.0,
        -f64::from(dx),
        0.0,
        1.0,
        -f64::from(dy),
        0.0,
        0.0,
        1.0,
    ])
}

/// Estimate pairwise transform mapping `src -> dst` via deterministic RANSAC, FFT phase correlation, and verified overlap ZNCC.
///
/// # Arguments
///
/// - `&ProjectedFrame` - Destination frame.
/// - `&ProjectedFrame` - Source frame.
/// - `&[PanoKeypoint]` - Source keypoints.
/// - `&[PanoKeypoint]` - Destination keypoints.
/// - `PanoramaProjection` - Active projection surface (`Planar` fits 3x3 homography; curved projections fit translation).
/// - `f32` - RANSAC inlier pixel threshold.
///
/// # Returns
///
/// - `Result<[f64; 9], String>` - Verified 3x3 transform mapping `src -> dst`, or alignment error.
pub(crate) fn estimate_pairwise_transform(
    dst: &ProjectedFrame,
    src: &ProjectedFrame,
    src_kps: &[PanoKeypoint],
    dst_kps: &[PanoKeypoint],
    projection: PanoramaProjection,
    threshold_px: f32,
) -> Result<[f64; 9], String> {
    let matches: Vec<([f64; 2], [f64; 2])> = match_keypoints(src_kps, dst_kps);
    let thresh2: f64 = f64::from(threshold_px.clamp(0.5, 16.0)).powi(2);
    let candidate: Option<[f64; 9]> = if projection == PanoramaProjection::Planar {
        if matches.len() >= 4 {
            let mut rng: u64 = 0x517c_c1b7_2722_0a95;
            let mut best_inliers: Vec<usize> = Vec::new();
            let n_m: usize = matches.len();
            for _ in 0..PANO_RANSAC_ITERS {
                let mut pick: [usize; 4] = [0; 4];
                let mut k: usize = 0;
                let mut tries: usize = 0;
                while k < 4 && tries < 32 {
                    rng ^= rng << 13;
                    rng ^= rng >> 7;
                    rng ^= rng << 17;
                    let idx: usize = (rng as usize) % n_m;
                    if !pick[..k].contains(&idx) {
                        pick[k] = idx;
                        k += 1;
                    }
                    tries += 1;
                }
                if k < 4 {
                    break;
                }
                let sample: [([f64; 2], [f64; 2]); 4] = [
                    matches[pick[0]],
                    matches[pick[1]],
                    matches[pick[2]],
                    matches[pick[3]],
                ];
                let Some(h) = fit_homography_dlt(&sample) else {
                    continue;
                };
                let mut inliers: Vec<usize> = Vec::new();
                for (mi, &(s, d)) in matches.iter().enumerate() {
                    if let Some((px, py)) = apply_homography(h, s[0], s[1]) {
                        let e2: f64 = (px - d[0]).powi(2) + (py - d[1]).powi(2);
                        if e2 <= thresh2 {
                            inliers.push(mi);
                        }
                    }
                }
                if inliers.len() > best_inliers.len() {
                    best_inliers = inliers;
                    if best_inliers.len() * 5 >= n_m * 4 {
                        break;
                    }
                }
            }
            if best_inliers.len() >= 4 {
                let inlier_pairs: Vec<([f64; 2], [f64; 2])> =
                    best_inliers.iter().map(|&i: &usize| matches[i]).collect();
                fit_homography_dlt(&inlier_pairs)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        let mut clusters: Vec<(f64, f64, usize)> = Vec::new();
        for &(s0, d0) in &matches {
            let tx0: f64 = d0[0] - s0[0];
            let ty0: f64 = d0[1] - s0[1];
            let mut sum_x: f64 = 0.0;
            let mut sum_y: f64 = 0.0;
            let mut count: usize = 0;
            for &(s, d) in &matches {
                let e2: f64 = (s[0] + tx0 - d[0]).powi(2) + (s[1] + ty0 - d[1]).powi(2);
                if e2 <= thresh2 {
                    sum_x += d[0] - s[0];
                    sum_y += d[1] - s[1];
                    count += 1;
                }
            }
            if count >= 3 {
                let mx: f64 = sum_x / count as f64;
                let my: f64 = sum_y / count as f64;
                let duplicate: bool = clusters.iter().any(|&(cx, cy, _): &(f64, f64, usize)| {
                    (cx - mx).powi(2) + (cy - my).powi(2) <= thresh2 * 2.0
                });
                if !duplicate {
                    clusters.push((mx, my, count));
                }
            }
        }
        clusters.sort_unstable_by_key(|a: &(f64, f64, usize)| Reverse(a.2));
        let mut best_h: Option<[f64; 9]> = None;
        let mut best_zncc: f64 = PANO_MIN_ZNCC;
        if let Some(h_pc) = phase_correlate_translation(dst, src) {
            let (z, cnt): (f64, usize) = overlap_zncc(dst, src, h_pc);
            if cnt >= 32 && z > best_zncc {
                best_zncc = z;
                best_h = Some(h_pc);
            }
        }
        for &(tx, ty, _) in clusters.iter().take(12) {
            let h_cand: [f64; 9] = [1.0, 0.0, tx, 0.0, 1.0, ty, 0.0, 0.0, 1.0];
            let (z, cnt): (f64, usize) = overlap_zncc(dst, src, h_cand);
            if cnt >= 32 && z > best_zncc {
                best_zncc = z;
                best_h = Some(h_cand);
            }
        }
        if best_zncc < 0.70
            && let Some(h_zncc) = search_translation_zncc(dst, src)
        {
            let (z, cnt): (f64, usize) = overlap_zncc(dst, src, h_zncc);
            if cnt >= 32 && z > best_zncc {
                best_h = Some(h_zncc);
            }
        }
        return best_h.ok_or_else(|| ERROR_PANO_ALIGN.to_owned());
    };
    if let Some(h) = candidate {
        let (zncc, cnt): (f64, usize) = overlap_zncc(dst, src, h);
        if cnt >= 32 && zncc >= PANO_MIN_ZNCC {
            return Ok(h);
        }
    }
    if let Some(h_pc) = phase_correlate_translation(dst, src) {
        let (zncc, cnt): (f64, usize) = overlap_zncc(dst, src, h_pc);
        if cnt >= 32 && zncc >= PANO_MIN_ZNCC {
            return Ok(h_pc);
        }
    }
    Err(ERROR_PANO_ALIGN.to_owned())
}

/// Coarse-to-fine high-pass ZNCC translation search fallback for curved panorama projections.
///
/// # Arguments
///
/// - `&ProjectedFrame` - Destination anchor frame.
/// - `&ProjectedFrame` - Source neighbor frame.
///
/// # Returns
///
/// - `Option<[f64; 9]>` - Translation matrix mapping `src -> dst` if overlap high-pass ZNCC passes verification.
fn search_translation_zncc(dst: &ProjectedFrame, src: &ProjectedFrame) -> Option<[f64; 9]> {
    let (dw, dh): (u32, u32) = dst.image.dimensions();
    let (sw, sh): (u32, u32) = src.image.dimensions();
    if dw.min(dh).min(sw).min(sh) < 2 {
        return None;
    }
    let dwu: usize = dw as usize;
    let dhu: usize = dh as usize;
    let swu: usize = sw as usize;
    let shu: usize = sh as usize;
    let d_raw: Vec<f32> = luma_plane(&dst.image);
    let s_raw: Vec<f32> = luma_plane(&src.image);
    let d_blur: Vec<f32> = box_blur_plane(&d_raw, dw, dh, 4);
    let s_blur: Vec<f32> = box_blur_plane(&s_raw, sw, sh, 4);
    let d_hp: Vec<f32> = d_raw
        .iter()
        .zip(d_blur.iter())
        .map(|(&v, &b): (&f32, &f32)| v - b)
        .collect();
    let s_hp: Vec<f32> = s_raw
        .iter()
        .zip(s_blur.iter())
        .map(|(&v, &b): (&f32, &f32)| v - b)
        .collect();
    let (d_c, dcw, dch): (Vec<f32>, usize, usize) = pyramid_downsample(&d_hp, dwu, dhu);
    let (s_c, scw, sch): (Vec<f32>, usize, usize) = pyramid_downsample(&s_hp, swu, shu);
    let max_tx: i32 = (dcw as i32 * 3) / 4;
    let max_ty: i32 = (dch as i32 / 5).max(2);
    let step_t: i32 = (dcw as i32 / 36).max(1);
    let mut best_score: f64 = -1.0;
    let mut best_tx: i32 = 0;
    let mut best_ty: i32 = 0;
    let mut ty: i32 = -max_ty;
    while ty <= max_ty {
        let mut tx: i32 = -max_tx;
        while tx <= max_tx {
            let x0: i32 = 1.max(tx);
            let y0: i32 = 1.max(ty);
            let x1: i32 = (dcw as i32 - 1).min(scw as i32 - 1 + tx);
            let y1: i32 = (dch as i32 - 1).min(sch as i32 - 1 + ty);
            if x1 - x0 >= 8 && y1 - y0 >= 8 {
                let mut sum_a: f64 = 0.0;
                let mut sum_b: f64 = 0.0;
                let mut sum_aa: f64 = 0.0;
                let mut sum_bb: f64 = 0.0;
                let mut sum_ab: f64 = 0.0;
                let mut cnt: f64 = 0.0;
                let mut y: i32 = y0;
                while y < y1 {
                    let dr: usize = y as usize * dcw;
                    let sr: usize = (y - ty) as usize * scw;
                    let mut x: i32 = x0;
                    while x < x1 {
                        let a: f64 = f64::from(d_c[dr + x as usize]);
                        let b: f64 = f64::from(s_c[sr + (x - tx) as usize]);
                        sum_a += a;
                        sum_b += b;
                        sum_aa += a * a;
                        sum_bb += b * b;
                        sum_ab += a * b;
                        cnt += 1.0;
                        x += 2;
                    }
                    y += 2;
                }
                if cnt >= 24.0 {
                    let va: f64 = (sum_aa - sum_a * sum_a / cnt).max(0.0);
                    let vb: f64 = (sum_bb - sum_b * sum_b / cnt).max(0.0);
                    let denom: f64 = (va * vb).sqrt();
                    if denom > 1.0e-9 {
                        let score: f64 = (sum_ab - sum_a * sum_b / cnt) / denom;
                        if score > best_score {
                            best_score = score;
                            best_tx = tx;
                            best_ty = ty;
                        }
                    }
                }
            }
            tx += step_t;
        }
        ty += step_t;
    }
    if best_score < PANO_MIN_ZNCC {
        return None;
    }
    let rx0: i32 = best_tx * 2;
    let ry0: i32 = best_ty * 2;
    let refine_r: i32 = (step_t * 2).max(3);
    let mut f_best: f64 = -1.0;
    let mut f_tx: f64 = f64::from(rx0);
    let mut f_ty: f64 = f64::from(ry0);
    for dy in -refine_r..=refine_r {
        for dx in -refine_r..=refine_r {
            let h_cand: [f64; 9] = [
                1.0,
                0.0,
                f64::from(rx0 + dx),
                0.0,
                1.0,
                f64::from(ry0 + dy),
                0.0,
                0.0,
                1.0,
            ];
            let (z, cnt): (f64, usize) = overlap_zncc(dst, src, h_cand);
            if cnt >= 32 && z > f_best {
                f_best = z;
                f_tx = f64::from(rx0 + dx);
                f_ty = f64::from(ry0 + dy);
            }
        }
    }
    if f_best >= 0.40 {
        Some([1.0, 0.0, f_tx, 0.0, 1.0, f_ty, 0.0, 0.0, 1.0])
    } else {
        None
    }
}

/// Compute robust median luminance gain ratio aligning `src` exposure to `dst` on overlapping pixels.
///
/// # Arguments
///
/// - `&ProjectedFrame` - Reference anchor frame.
/// - `&ProjectedFrame` - Neighbor frame to equalize.
/// - `[f64; 9]` - Transform mapping `src -> dst`.
///
/// # Returns
///
/// - `f32` - Clamped multiplicative gain factor in `[0.5, 2.0]`.
pub(crate) fn estimate_exposure_ratio(
    dst: &ProjectedFrame,
    src: &ProjectedFrame,
    h_src_to_dst: [f64; 9],
) -> f32 {
    let Some(h_inv) = mat3_inv_f64(h_src_to_dst) else {
        return 1.0;
    };
    let (dw, dh): (u32, u32) = dst.image.dimensions();
    let (sw, sh): (u32, u32) = src.image.dimensions();
    if dw.min(dh) == 0 || sw.min(sh) < 2 {
        return 1.0;
    }
    let dwu: usize = dw as usize;
    let swu: usize = sw as usize;
    let step: usize = (dwu.max(dh as usize) / 64).max(1);
    let mut ratios: Vec<f32> = Vec::new();
    let mut y: usize = 0;
    while y < dh as usize {
        let mut x: usize = 0;
        while x < dwu {
            if dst.valid[y * dwu + x]
                && let Some((sx, sy)) = apply_homography(h_inv, x as f64, y as f64)
                && sx >= 1.0
                && sx <= (sw - 2) as f64
                && sy >= 1.0
                && sy <= (sh - 2) as f64
            {
                let sxi: usize = sx.round() as usize;
                let syi: usize = sy.round() as usize;
                if src.valid[syi * swu + sxi] {
                    let dp: [f32; 4] = dst.image.get_pixel(x as u32, y as u32).0;
                    let sp: [f32; 4] = src.image.get_pixel(sxi as u32, syi as u32).0;
                    let dl: f32 = ColorMath::luminance([dp[0], dp[1], dp[2]]);
                    let sl: f32 = ColorMath::luminance([sp[0], sp[1], sp[2]]);
                    if dl > 0.02 && sl > 0.02 && dl < 0.95 && sl < 0.95 {
                        ratios.push((dl / sl).clamp(0.4, 2.5));
                    }
                }
            }
            x += step;
        }
        y += step;
    }
    if ratios.len() < 16 {
        return 1.0;
    }
    ImageMath::median_f32(&mut ratios).clamp(0.5, 2.0)
}
