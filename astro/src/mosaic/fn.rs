use super::*;

/// Registers overlapping starfield panels and stitches them with feathered gradient blending.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Nonempty slice of overlapping linear starfield panels.
/// - `&MosaicOptions` - Feather width, background matching, star match threshold and resampler.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Stitched linear mosaic image or validation/registration error.
pub(crate) fn stitch_mosaic(
    panels: &[&Rgba32FImage],
    options: &MosaicOptions,
) -> Result<Rgba32FImage, String> {
    if panels.is_empty() {
        return Err(String::from(EMPTY_PANELS_ERROR));
    }
    let feather_px: f32 = options.get_feather_px();
    if !feather_px.is_finite() || !(4.0..=512.0).contains(&feather_px) {
        return Err(String::from(FEATHER_ERROR));
    }
    let min_matches: usize = options.get_min_star_matches();
    if !(3..=64).contains(&min_matches) {
        return Err(String::from(MIN_MATCHES_ERROR));
    }
    for panel in panels {
        let (w, h): (u32, u32) = panel.dimensions();
        if w < 2 || h < 2 {
            return Err(String::from(PANEL_SIZE_ERROR));
        }
        let len: usize = w as usize * h as usize * 4;
        if !panel.as_raw()[..len].iter().all(|v: &f32| v.is_finite()) {
            return Err(String::from(PANEL_FINITE_ERROR));
        }
    }
    if panels.len() == 1 {
        return Ok(panels[0].clone());
    }
    let panel_features: Vec<(Vec<registration::Star>, Vec<registration::StarTriangle>)> = panels
        .par_iter()
        .map(|panel: &&Rgba32FImage| {
            let stars: Vec<registration::Star> =
                registration::detect_stars_limit(panel, MOSAIC_STAR_LIMIT);
            let tris: Vec<registration::StarTriangle> =
                registration::build_star_triangles(&stars, MOSAIC_TRI_STARS, MOSAIC_TRI_KNN);
            (stars, tris)
        })
        .collect();
    let n: usize = panels.len();
    let mut pair_indices: Vec<(usize, usize)> = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            pair_indices.push((i, j));
        }
    }
    let links: Vec<PanelLink> = pair_indices
        .par_iter()
        .filter_map(|&(i, j): &(usize, usize)| {
            let (wi, hi): (u32, u32) = panels[i].dimensions();
            let cx: f32 = wi as f32 * 0.5;
            let cy: f32 = hi as f32 * 0.5;
            let (offset, inliers): (Offset, usize) = registration::match_star_sets(
                &panel_features[i].0,
                &panel_features[i].1,
                &panel_features[j].0,
                (cx, cy),
                (min_matches, MOSAIC_STAR_LIMIT),
                (MOSAIC_TRI_STARS, MOSAIC_TRI_KNN),
            )?;
            let transform: Rigid2D = rigid_from_offset(offset, f64::from(cx), f64::from(cy));
            Some(PanelLink {
                from: i,
                to: j,
                transform,
                inliers,
            })
        })
        .collect();
    let (global_to_panel, order): (Vec<Rigid2D>, Vec<usize>) = solve_spanning_tree(n, &links)?;
    let (min_x, min_y, out_w, out_h): (f64, f64, u32, u32) =
        mosaic_canvas_bounds(panels, &global_to_panel)?;
    let shifted_g2p: Vec<Rigid2D> = global_to_panel
        .iter()
        .map(|&t: &Rigid2D| {
            let shift: Rigid2D = Rigid2D {
                cos: 1.0,
                sin: 0.0,
                tx: min_x,
                ty: min_y,
            };
            compose_rigid(t, shift)
        })
        .collect();
    let gradients: Vec<GradientPlane> = if options.get_match_background() {
        fit_panel_gradients(panels, &shifted_g2p, &order, out_w, out_h)
    } else {
        vec![zero_gradient(); n]
    };
    let mut output: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let stride: usize = out_w as usize * 4;
    let resample: ResampleFilter = options.get_resample();
    let inv_feather: f32 = 1.0 / feather_px;
    let dims: Vec<(f32, f32)> = panels
        .iter()
        .map(|p: &&Rgba32FImage| (p.width() as f32, p.height() as f32))
        .collect();
    output.as_mut().par_chunks_mut(stride).enumerate().for_each(
        |(y, out_row): (usize, &mut [f32])| {
            let gy: f64 = y as f64 + 0.5;
            for x in 0..out_w as usize {
                let gx: f64 = x as f64 + 0.5;
                let mut sum_rgb: [f64; 3] = [0.0; 3];
                let mut sum_w: f64 = 0.0;
                let mut max_alpha: f32 = 0.0;
                for p_idx in 0..n {
                    let t: Rigid2D = shifted_g2p[p_idx];
                    let px_c: f64 = t.cos * gx - t.sin * gy + t.tx;
                    let py_c: f64 = t.sin * gx + t.cos * gy + t.ty;
                    let (pw, ph): (f32, f32) = dims[p_idx];
                    let lx: f32 = (px_c - 0.5) as f32;
                    let ly: f32 = (py_c - 0.5) as f32;
                    let out_x: bool = lx < 0.0 || lx > pw - 1.0;
                    let out_y: bool = ly < 0.0 || ly > ph - 1.0;
                    if out_x || out_y {
                        continue;
                    }
                    let sampled: [f32; 4] = sample_panel(panels[p_idx], lx, ly, resample);
                    if sampled[3] <= 0.0 {
                        continue;
                    }
                    let edge: f32 = lx.min(pw - 1.0 - lx).min(ly).min(ph - 1.0 - ly).max(0.0);
                    let u: f32 = (edge * inv_feather).clamp(0.0, 1.0);
                    let smooth: f32 = u * u * (3.0 - 2.0 * u);
                    let weight: f64 = f64::from(smooth.max(1.0e-4) * sampled[3].clamp(0.0, 1.0));
                    let grad: GradientPlane = gradients[p_idx];
                    let nx: f32 = lx / pw.max(1.0);
                    let ny: f32 = ly / ph.max(1.0);
                    for ch in 0..3 {
                        let delta: f32 =
                            grad.slope_x[ch] * nx + grad.slope_y[ch] * ny + grad.offset[ch];
                        sum_rgb[ch] += f64::from((sampled[ch] + delta).max(0.0)) * weight;
                    }
                    sum_w += weight;
                    max_alpha = max_alpha.max(sampled[3]);
                }
                let base: usize = x * 4;
                if sum_w > 0.0 {
                    out_row[base] = (sum_rgb[0] / sum_w) as f32;
                    out_row[base + 1] = (sum_rgb[1] / sum_w) as f32;
                    out_row[base + 2] = (sum_rgb[2] / sum_w) as f32;
                    out_row[base + 3] = max_alpha.clamp(0.0, 1.0);
                } else {
                    out_row[base] = 0.0;
                    out_row[base + 1] = 0.0;
                    out_row[base + 2] = 0.0;
                    out_row[base + 3] = 0.0;
                }
            }
        },
    );
    Ok(output)
}

/// Converts a pivoted [`Offset`] transform into a homogeneous 2D rigid transform.
///
/// # Arguments
///
/// - `Offset` - Pivoted rotation and translation mapping source to target coordinates.
/// - `f64` - Pivot column.
/// - `f64` - Pivot row.
///
/// # Returns
///
/// - `Rigid2D` - Equivalent origin-based 2D rigid transform.
fn rigid_from_offset(offset: Offset, cx: f64, cy: f64) -> Rigid2D {
    let (sin, cos): (f64, f64) = f64::from(offset.get_rotation()).sin_cos();
    let tx: f64 = cx - (cos * cx - sin * cy) + f64::from(offset.get_dx());
    let ty: f64 = cy - (sin * cx + cos * cy) + f64::from(offset.get_dy());
    Rigid2D { cos, sin, tx, ty }
}

/// Composes two 2D rigid transforms as `second(first(p))`.
///
/// # Arguments
///
/// - `Rigid2D` - Outer transform applied second.
/// - `Rigid2D` - Inner transform applied first.
///
/// # Returns
///
/// - `Rigid2D` - Composed 2D rigid transform.
fn compose_rigid(second: Rigid2D, first: Rigid2D) -> Rigid2D {
    let cos: f64 = second.cos * first.cos - second.sin * first.sin;
    let sin: f64 = second.sin * first.cos + second.cos * first.sin;
    let tx: f64 = second.cos * first.tx - second.sin * first.ty + second.tx;
    let ty: f64 = second.sin * first.tx + second.cos * first.ty + second.ty;
    Rigid2D { cos, sin, tx, ty }
}

/// Inverts a 2D rigid transform.
///
/// # Arguments
///
/// - `Rigid2D` - Forward 2D rigid transform.
///
/// # Returns
///
/// - `Rigid2D` - Exact inverse 2D rigid transform.
fn invert_rigid(t: Rigid2D) -> Rigid2D {
    let cos: f64 = t.cos;
    let sin: f64 = -t.sin;
    let tx: f64 = -(cos * t.tx - sin * t.ty);
    let ty: f64 = -(sin * t.tx + cos * t.ty);
    Rigid2D { cos, sin, tx, ty }
}

/// Connects all panels to panel zero via a maximum-inlier spanning tree.
///
/// # Arguments
///
/// - `usize` - Total panel count.
/// - `&[PanelLink]` - Discovered pairwise overlap registrations.
///
/// # Returns
///
/// - `Result<(Vec<Rigid2D>, Vec<usize>), String>` - Per-panel global-to-panel transforms and attachment order.
fn solve_spanning_tree(
    panel_count: usize,
    links: &[PanelLink],
) -> Result<(Vec<Rigid2D>, Vec<usize>), String> {
    let identity: Rigid2D = Rigid2D {
        cos: 1.0,
        sin: 0.0,
        tx: 0.0,
        ty: 0.0,
    };
    let mut visited: Vec<bool> = vec![false; panel_count];
    let mut g2p: Vec<Rigid2D> = vec![identity; panel_count];
    let mut order: Vec<usize> = Vec::with_capacity(panel_count);
    visited[0] = true;
    order.push(0);
    while order.len() < panel_count {
        let mut best_inliers: usize = 0;
        let mut best_next: Option<(usize, Rigid2D)> = None;
        for link in links {
            if visited[link.from] && !visited[link.to] && link.inliers > best_inliers {
                best_inliers = link.inliers;
                best_next = Some((link.to, compose_rigid(link.transform, g2p[link.from])));
            } else if visited[link.to] && !visited[link.from] && link.inliers > best_inliers {
                best_inliers = link.inliers;
                let inv: Rigid2D = invert_rigid(link.transform);
                best_next = Some((link.from, compose_rigid(inv, g2p[link.to])));
            }
        }
        match best_next {
            Some((node, transform)) => {
                visited[node] = true;
                g2p[node] = transform;
                order.push(node);
            }
            None => return Err(String::from(DISCONNECTED_ERROR)),
        }
    }
    Ok((g2p, order))
}

/// Computes the global bounding box enclosing all transformed panels.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input panels.
/// - `&[Rigid2D]` - Per-panel global-to-panel transforms.
///
/// # Returns
///
/// - `Result<(f64, f64, u32, u32), String>` - `(min_x, min_y, width, height)` or canvas limit error.
fn mosaic_canvas_bounds(
    panels: &[&Rgba32FImage],
    g2p: &[Rigid2D],
) -> Result<(f64, f64, u32, u32), String> {
    let mut min_x: f64 = f64::INFINITY;
    let mut min_y: f64 = f64::INFINITY;
    let mut max_x: f64 = f64::NEG_INFINITY;
    let mut max_y: f64 = f64::NEG_INFINITY;
    for (idx, panel) in panels.iter().enumerate() {
        let p2g: Rigid2D = invert_rigid(g2p[idx]);
        let w: f64 = f64::from(panel.width());
        let h: f64 = f64::from(panel.height());
        for (cx, cy) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] {
            let gx: f64 = p2g.cos * cx - p2g.sin * cy + p2g.tx;
            let gy: f64 = p2g.sin * cx + p2g.cos * cy + p2g.ty;
            min_x = min_x.min(gx);
            min_y = min_y.min(gy);
            max_x = max_x.max(gx);
            max_y = max_y.max(gy);
        }
    }
    let ox: f64 = min_x.floor();
    let oy: f64 = min_y.floor();
    let out_w: u32 = (max_x.ceil() - ox).max(1.0) as u32;
    let out_h: u32 = (max_y.ceil() - oy).max(1.0) as u32;
    if u64::from(out_w) * u64::from(out_h) > MAX_MOSAIC_PIXELS {
        return Err(String::from(CANVAS_LIMIT_ERROR));
    }
    Ok((ox, oy, out_w, out_h))
}

/// Returns a zero linear gradient correction plane.
///
/// # Returns
///
/// - `GradientPlane` - Identity zero correction.
fn zero_gradient() -> GradientPlane {
    GradientPlane {
        slope_x: [0.0; 3],
        slope_y: [0.0; 3],
        offset: [0.0; 3],
    }
}

/// Fits regularized linear background gradient corrections along spanning-tree overlaps.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input panels.
/// - `&[Rigid2D]` - Canvas-shifted global-to-panel transforms.
/// - `&[usize]` - Spanning-tree panel attachment order starting at panel zero.
/// - `u32` - Output canvas width.
/// - `u32` - Output canvas height.
///
/// # Returns
///
/// - `Vec<GradientPlane>` - Per-panel additive linear sky correction planes.
fn fit_panel_gradients(
    panels: &[&Rgba32FImage],
    g2p: &[Rigid2D],
    order: &[usize],
    out_w: u32,
    out_h: u32,
) -> Vec<GradientPlane> {
    let n: usize = panels.len();
    let mut planes: Vec<GradientPlane> = vec![zero_gradient(); n];
    let mut anchored: Vec<usize> = Vec::with_capacity(n);
    anchored.push(order[0]);
    for &panel_idx in &order[1..] {
        let panel: &Rgba32FImage = panels[panel_idx];
        let (pw, ph): (u32, u32) = panel.dimensions();
        let p2g: Rigid2D = invert_rigid(g2p[panel_idx]);
        let area: usize = pw as usize * ph as usize;
        let step: usize = (area / OVERLAP_SAMPLES).max(1);
        let mut samples: [Vec<(f64, f64, f64)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut ord: usize = 0;
        while ord < area {
            let py: u32 = (ord / pw as usize) as u32;
            let px: u32 = (ord % pw as usize) as u32;
            let p_val: [f32; 4] = panel.get_pixel(px, py).0;
            if p_val[3] > 0.5 {
                let lx: f64 = f64::from(px) + 0.5;
                let ly: f64 = f64::from(py) + 0.5;
                let gx: f64 = p2g.cos * lx - p2g.sin * ly + p2g.tx;
                let gy: f64 = p2g.sin * lx + p2g.cos * ly + p2g.ty;
                if gx >= 0.0 && gy >= 0.0 && gx < f64::from(out_w) && gy < f64::from(out_h) {
                    for &anc_idx in &anchored {
                        let t_a: Rigid2D = g2p[anc_idx];
                        let ax: f32 = (t_a.cos * gx - t_a.sin * gy + t_a.tx - 0.5) as f32;
                        let ay: f32 = (t_a.sin * gx + t_a.cos * gy + t_a.ty - 0.5) as f32;
                        let (aw, ah): (u32, u32) = panels[anc_idx].dimensions();
                        if ax >= 0.0 && ay >= 0.0 && ax <= aw as f32 - 1.0 && ay <= ah as f32 - 1.0
                        {
                            let a_val: [f32; 4] =
                                sample_panel(panels[anc_idx], ax, ay, ResampleFilter::Bilinear);
                            if a_val[3] > 0.5 {
                                let anc_g: GradientPlane = planes[anc_idx];
                                let anx: f32 = ax / aw as f32;
                                let any: f32 = ay / ah as f32;
                                let u: f64 = f64::from(px) / f64::from(pw);
                                let v: f64 = f64::from(py) / f64::from(ph);
                                for ch in 0..3 {
                                    let target_ref: f64 = f64::from(
                                        a_val[ch]
                                            + anc_g.slope_x[ch] * anx
                                            + anc_g.slope_y[ch] * any
                                            + anc_g.offset[ch],
                                    );
                                    samples[ch].push((u, v, target_ref - f64::from(p_val[ch])));
                                }
                                break;
                            }
                        }
                    }
                }
            }
            ord += step;
        }
        let mut plane: GradientPlane = zero_gradient();
        for ch in 0..3 {
            let (sx, sy, off): (f64, f64, f64) = fit_robust_plane(&samples[ch]);
            plane.slope_x[ch] = sx as f32;
            plane.slope_y[ch] = sy as f32;
            plane.offset[ch] = off as f32;
        }
        planes[panel_idx] = plane;
        anchored.push(panel_idx);
    }
    planes
}

/// Solves a ridge-regularized robust 2D plane `a*u + b*v + d ≈ diff` rejecting star outliers.
///
/// # Arguments
///
/// - `&[(f64, f64, f64)]` - Overlap samples `(u, v, diff)`.
///
/// # Returns
///
/// - `(f64, f64, f64)` - Fitted `(slope_x, slope_y, offset)`.
fn fit_robust_plane(samples: &[(f64, f64, f64)]) -> (f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut diffs: Vec<f64> = samples.iter().map(|s: &(f64, f64, f64)| s.2).collect();
    let med: f64 = combine::median(&mut diffs);
    for v in &mut diffs {
        *v = (*v - med).abs();
    }
    let sig: f64 = (combine::median(&mut diffs) * MAD_TO_SIGMA).max(1.0e-4);
    let limit: f64 = 2.5 * sig;
    let inliers: Vec<(f64, f64, f64)> = samples
        .iter()
        .copied()
        .filter(|s: &(f64, f64, f64)| (s.2 - med).abs() <= limit)
        .collect();
    if inliers.len() < 6 {
        return (0.0, 0.0, med);
    }
    let n: f64 = inliers.len() as f64;
    let reg: f64 = RIDGE_LAMBDA * n;
    let mut m: [[f64; 3]; 3] = [[0.0; 3]; 3];
    let mut rhs: [f64; 3] = [0.0; 3];
    for &(u, v, d) in &inliers {
        let row: [f64; 3] = [u, v, 1.0];
        for r in 0..3 {
            rhs[r] += row[r] * d;
            for c in 0..3 {
                m[r][c] += row[r] * row[c];
            }
        }
    }
    m[0][0] += reg;
    m[1][1] += reg;
    solve_3x3(m, rhs).unwrap_or((0.0, 0.0, med))
}

/// Solves a 3x3 linear system using partial-pivot Gaussian elimination.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Coefficient matrix.
/// - `[f64; 3]` - Right-hand side vector.
///
/// # Returns
///
/// - `Option<(f64, f64, f64)>` - Solution vector or `None` if singular.
fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<(f64, f64, f64)> {
    for col in 0..3 {
        let mut pivot: usize = col;
        let mut max_val: f64 = a[col][col].abs();
        for (row, vals) in a.iter().enumerate().skip(col + 1) {
            let v: f64 = vals[col].abs();
            if v > max_val {
                max_val = v;
                pivot = row;
            }
        }
        if max_val < 1.0e-12 {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let diag: f64 = a[col][col];
        for row in (col + 1)..3 {
            let factor: f64 = a[row][col] / diag;
            for k in col..3 {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x: [f64; 3] = [0.0; 3];
    for i in (0..3).rev() {
        let mut sum: f64 = b[i];
        for j in (i + 1)..3 {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    Some((x[0], x[1], x[2]))
}

/// Samples one mosaic panel using fast bilinear or the requested resample kernel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source panel image.
/// - `f32` - Continuous column index.
/// - `f32` - Continuous row index.
/// - `ResampleFilter` - Selected resampling filter.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight RGBA pixel.
fn sample_panel(panel: &Rgba32FImage, x: f32, y: f32, filter: ResampleFilter) -> [f32; 4] {
    if filter != ResampleFilter::Bilinear {
        return Resampler::sample(panel, x, y, filter, false);
    }
    let (w, h): (u32, u32) = panel.dimensions();
    let w_usize: usize = w as usize;
    let pixels: &[[f32; 4]] = panel.as_raw().as_chunks::<4>().0;
    let x0: usize = (x.floor() as usize).min(w_usize - 1);
    let y0: usize = (y.floor() as usize).min(h as usize - 1);
    let x1: usize = (x0 + 1).min(w_usize - 1);
    let y1: usize = (y0 + 1).min(h as usize - 1);
    let fx: f32 = (x - x0 as f32).clamp(0.0, 1.0);
    let fy: f32 = (y - y0 as f32).clamp(0.0, 1.0);
    let inv_x: f32 = 1.0 - fx;
    let inv_y: f32 = 1.0 - fy;
    let p00: [f32; 4] = pixels[y0 * w_usize + x0];
    let p10: [f32; 4] = pixels[y0 * w_usize + x1];
    let p01: [f32; 4] = pixels[y1 * w_usize + x0];
    let p11: [f32; 4] = pixels[y1 * w_usize + x1];
    let w00: f32 = inv_x * inv_y * p00[3].clamp(0.0, 1.0);
    let w10: f32 = fx * inv_y * p10[3].clamp(0.0, 1.0);
    let w01: f32 = inv_x * fy * p01[3].clamp(0.0, 1.0);
    let w11: f32 = fx * fy * p11[3].clamp(0.0, 1.0);
    let alpha: f32 = w00 + w10 + w01 + w11;
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let inv_a: f32 = 1.0 / alpha;
    [
        (p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11) * inv_a,
        (p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11) * inv_a,
        (p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11) * inv_a,
        alpha,
    ]
}
