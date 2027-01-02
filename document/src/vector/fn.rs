use super::*;

/// Recursively subdivides a cubic Bezier segment via de Casteljau until flat within `tol_sq`.
///
/// # Arguments
///
/// - `(f32, f32)` - Start anchor `p0`.
/// - `(f32, f32)` - First control point `p1`.
/// - `(f32, f32)` - Second control point `p2`.
/// - `(f32, f32)` - End anchor `p3`.
/// - `f32` - Squared chord tolerance.
/// - `u32` - Remaining recursion depth.
/// - `&mut Vec<(f32, f32)>` - Output vertex accumulator.
fn subdivide_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    tol_sq: f32,
    depth: u32,
    out: &mut Vec<(f32, f32)>,
) {
    let dx: f32 = p3.0 - p0.0;
    let dy: f32 = p3.1 - p0.1;
    let len_sq: f32 = dx * dx + dy * dy;
    let d1: f32 = if len_sq > 1.0e-8 {
        let cross: f32 = (p1.0 - p0.0) * dy - (p1.1 - p0.1) * dx;
        (cross * cross) / len_sq
    } else {
        (p1.0 - p0.0).powi(2) + (p1.1 - p0.1).powi(2)
    };
    let d2: f32 = if len_sq > 1.0e-8 {
        let cross: f32 = (p2.0 - p0.0) * dy - (p2.1 - p0.1) * dx;
        (cross * cross) / len_sq
    } else {
        (p2.0 - p0.0).powi(2) + (p2.1 - p0.1).powi(2)
    };
    if depth == 0 || d1.max(d2) <= tol_sq {
        out.push(p3);
        return;
    }
    let m01: (f32, f32) = ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5);
    let m12: (f32, f32) = ((p1.0 + p2.0) * 0.5, (p1.1 + p2.1) * 0.5);
    let m23: (f32, f32) = ((p2.0 + p3.0) * 0.5, (p2.1 + p3.1) * 0.5);
    let m012: (f32, f32) = ((m01.0 + m12.0) * 0.5, (m01.1 + m12.1) * 0.5);
    let m123: (f32, f32) = ((m12.0 + m23.0) * 0.5, (m12.1 + m23.1) * 0.5);
    let mid: (f32, f32) = ((m012.0 + m123.0) * 0.5, (m012.1 + m123.1) * 0.5);
    subdivide_cubic(p0, m01, m012, mid, tol_sq, depth - 1, out);
    subdivide_cubic(mid, m123, m23, p3, tol_sq, depth - 1, out);
}

/// Flattens a [`VectorPath`] into an ordered polyline within the requested chord tolerance.
///
/// # Arguments
///
/// - `&VectorPath` - Source cubic Bezier path.
/// - `f32` - Chord deviation tolerance in pixels.
///
/// # Returns
///
/// - `Vec<(f32, f32)>` - Flattened vertices.
pub(crate) fn flatten_vector_path(path: &VectorPath, tolerance: f32) -> Vec<(f32, f32)> {
    let nodes: &[BezierNode] = path.get_nodes();
    if nodes.is_empty() {
        return Vec::new();
    }
    let tol: f32 = tolerance.max(0.05);
    let tol_sq: f32 = tol * tol;
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(nodes.len() * 8);
    out.push(nodes[0].get_anchor());
    let seg_count: usize = if path.get_closed() {
        nodes.len()
    } else {
        nodes.len().saturating_sub(1)
    };
    for i in 0..seg_count {
        let a: BezierNode = nodes[i];
        let b: BezierNode = nodes[(i + 1) % nodes.len()];
        subdivide_cubic(
            a.get_anchor(),
            a.get_out_handle(),
            b.get_in_handle(),
            b.get_anchor(),
            tol_sq,
            BEZIER_MAX_SUBDIV_DEPTH,
            &mut out,
        );
    }
    out
}

/// Tests whether a sample point lies inside a flattened closed polygon under non-zero or even-odd rules.
///
/// # Arguments
///
/// - `f32` - Sample X coordinate.
/// - `f32` - Sample Y coordinate.
/// - `&[(f32, f32)]` - Closed polyline vertices.
/// - `bool` - Use even-odd rule when `true`, non-zero winding when `false`.
///
/// # Returns
///
/// - `bool` - `true` when inside the polygon.
fn point_in_polygon(px: f32, py: f32, poly: &[(f32, f32)], even_odd: bool) -> bool {
    let n: usize = poly.len();
    if n < 3 {
        return false;
    }
    let mut winding: i32 = 0;
    let mut crossings: u32 = 0;
    for i in 0..n {
        let a: (f32, f32) = poly[i];
        let b: (f32, f32) = poly[(i + 1) % n];
        if a.1 <= py {
            if b.1 > py {
                let is_left: f32 = (b.0 - a.0) * (py - a.1) - (px - a.0) * (b.1 - a.1);
                if is_left > 0.0 {
                    winding += 1;
                    crossings += 1;
                }
            }
        } else if b.1 <= py {
            let is_left: f32 = (b.0 - a.0) * (py - a.1) - (px - a.0) * (b.1 - a.1);
            if is_left < 0.0 {
                winding -= 1;
                crossings += 1;
            }
        }
    }
    if even_odd {
        !crossings.is_multiple_of(2)
    } else {
        winding != 0
    }
}

/// Computes squared Euclidean distance from point `(px, py)` to line segment `a -> b`.
///
/// # Arguments
///
/// - `f32` - Point X coordinate.
/// - `f32` - Point Y coordinate.
/// - `(f32, f32)` - Segment start.
/// - `(f32, f32)` - Segment end.
///
/// # Returns
///
/// - `f32` - Squared distance in pixels squared.
pub(crate) fn point_segment_dist_sq(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx: f32 = b.0 - a.0;
    let dy: f32 = b.1 - a.1;
    let len_sq: f32 = dx * dx + dy * dy;
    if len_sq <= 1.0e-10 {
        return (px - a.0).powi(2) + (py - a.1).powi(2);
    }
    let t: f32 = (((px - a.0) * dx + (py - a.1) * dy) / len_sq).clamp(0.0, 1.0);
    let qx: f32 = a.0 + dx * t;
    let qy: f32 = a.1 + dy * t;
    (px - qx).powi(2) + (py - qy).powi(2)
}

/// Rasterizes boolean-combined vector subpaths over an arbitrary working rectangle.
///
/// # Arguments
///
/// - `&[(VectorPath, PathBoolOp)]` - Ordered subpaths and boolean operations.
/// - `(u32, u32)` - Global top-left origin `(ox, oy)` of the working rectangle.
/// - `(u32, u32)` - Working rectangle `(width, height)`.
/// - `bool` - Even-odd fill rule flag.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major coverage plane of length `width * height` in `0..=1`.
fn rasterize_compound_mask_offset(
    paths: &[(VectorPath, PathBoolOp)],
    origin: (u32, u32),
    dims: (u32, u32),
    even_odd: bool,
) -> Vec<f32> {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    let mut coverage: Vec<f32> = vec![0.0; w * h];
    if paths.is_empty() || w == 0 || h == 0 {
        return coverage;
    }
    let ox: f32 = origin.0 as f32;
    let oy: f32 = origin.1 as f32;
    let mut flattened: Vec<FlattenedSubpath> = Vec::with_capacity(paths.len());
    let mut min_y_all: f32 = f32::MAX;
    let mut max_y_all: f32 = f32::MIN;
    let mut min_x_all: f32 = f32::MAX;
    let mut max_x_all: f32 = f32::MIN;
    for (path, op) in paths {
        let poly: Vec<(f32, f32)> = flatten_vector_path(path, BEZIER_FLATTEN_TOL);
        if poly.len() < 3 {
            continue;
        }
        let mut bx0: f32 = f32::MAX;
        let mut by0: f32 = f32::MAX;
        let mut bx1: f32 = f32::MIN;
        let mut by1: f32 = f32::MIN;
        for &(x, y) in &poly {
            bx0 = bx0.min(x);
            by0 = by0.min(y);
            bx1 = bx1.max(x);
            by1 = by1.max(y);
        }
        min_x_all = min_x_all.min(bx0 - ox);
        min_y_all = min_y_all.min(by0 - oy);
        max_x_all = max_x_all.max(bx1 - ox);
        max_y_all = max_y_all.max(by1 - oy);
        flattened.push((poly, *op, [bx0, by0, bx1, by1]));
    }
    if flattened.is_empty() {
        return coverage;
    }
    let y0: usize = min_y_all.floor().max(0.0) as usize;
    let y1: usize = (max_y_all.ceil().min(h as f32).max(0.0)) as usize;
    let x0: usize = min_x_all.floor().max(0.0) as usize;
    let x1: usize = (max_x_all.ceil().min(w as f32).max(0.0)) as usize;
    if y0 >= y1 || x0 >= x1 {
        return coverage;
    }
    let sub: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
    coverage[y0 * w..y1 * w]
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(rel_y, row_out): (usize, &mut [f32])| {
            let py: usize = y0 + rel_y;
            let row_top: f32 = oy + py as f32;
            let row_bot: f32 = row_top + 1.0;
            for (rel_x, slot) in row_out[x0..x1].iter_mut().enumerate() {
                let px: usize = x0 + rel_x;
                let col_left: f32 = ox + px as f32;
                let col_right: f32 = col_left + 1.0;
                let mut any_overlap: bool = false;
                for &(_, _, bb) in &flattened {
                    if col_right >= bb[0]
                        && col_left <= bb[2]
                        && row_bot >= bb[1]
                        && row_top <= bb[3]
                    {
                        any_overlap = true;
                        break;
                    }
                }
                if !any_overlap {
                    continue;
                }
                let mut hits: u32 = 0;
                for &sy_off in &sub {
                    let sy: f32 = row_top + sy_off;
                    for &sx_off in &sub {
                        let sx: f32 = col_left + sx_off;
                        let mut acc: bool = false;
                        for (idx, (poly, op, bb)) in flattened.iter().enumerate() {
                            let inside: bool =
                                if sx >= bb[0] && sx <= bb[2] && sy >= bb[1] && sy <= bb[3] {
                                    point_in_polygon(sx, sy, poly, even_odd)
                                } else {
                                    false
                                };
                            acc = if idx == 0 {
                                inside
                            } else {
                                match op {
                                    PathBoolOp::Union => acc || inside,
                                    PathBoolOp::Subtract => acc && !inside,
                                    PathBoolOp::Intersect => acc && inside,
                                    PathBoolOp::Exclude => acc ^ inside,
                                }
                            };
                        }
                        if acc {
                            hits += 1;
                        }
                    }
                }
                *slot = hits as f32 / 16.0;
            }
        });
    coverage
}

/// Rasterizes boolean-combined vector subpaths into a 4x4 supersampled linear coverage plane.
///
/// # Arguments
///
/// - `&[(VectorPath, PathBoolOp)]` - Ordered subpaths and boolean operations.
/// - `(u32, u32)` - Target canvas `(width, height)`.
/// - `bool` - Even-odd fill rule flag.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major coverage plane in `0..=1`.
pub(crate) fn rasterize_compound_mask(
    paths: &[(VectorPath, PathBoolOp)],
    dims: (u32, u32),
    even_odd: bool,
) -> Vec<f32> {
    rasterize_compound_mask_offset(paths, (0, 0), dims, even_odd)
}

/// Rasterizes a [`VectorMask`] over a tiled working rectangle including inversion, feather, and density.
///
/// # Arguments
///
/// - `&VectorMask` - Vector mask specification.
/// - `(u32, u32)` - Global top-left origin `(ox, oy)` of the working rectangle.
/// - `(u32, u32)` - Working rectangle `(width, height)`.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major linear coverage in `0..=1`.
pub(crate) fn rasterize_vector_mask_rect(
    mask: &VectorMask,
    origin: (u32, u32),
    dims: (u32, u32),
) -> Vec<f32> {
    let mut plane: Vec<f32> =
        rasterize_compound_mask_offset(mask.get_paths(), origin, dims, mask.get_even_odd());
    if mask.get_inverted() {
        plane.par_iter_mut().for_each(|v: &mut f32| {
            *v = 1.0 - *v;
        });
    }
    let feather: f32 = mask.get_feather();
    if feather > 0.0 {
        plane = fast_blur_plane(&plane, dims, feather);
    }
    let density: f32 = mask.get_density();
    if density < 1.0 {
        let base: f32 = 1.0 - density;
        plane.par_iter_mut().for_each(|v: &mut f32| {
            *v = (base + *v * density).clamp(0.0, 1.0);
        });
    }
    plane
}

/// Rasterizes an anti-aliased stroke coverage plane along one or more vector paths.
///
/// # Arguments
///
/// - `&[&VectorPath]` - Paths to stroke.
/// - `(u32, u32)` - Target canvas `(width, height)`.
/// - `f32` - Stroke diameter in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major stroke coverage in `0..=1`.
pub(crate) fn rasterize_stroke_mask(
    paths: &[&VectorPath],
    dims: (u32, u32),
    stroke_width: f32,
) -> Vec<f32> {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    let mut coverage: Vec<f32> = vec![0.0; w * h];
    if paths.is_empty() || stroke_width <= 0.0 || w == 0 || h == 0 {
        return coverage;
    }
    let half_w: f32 = stroke_width * 0.5;
    let pad: f32 = half_w + 1.5;
    let mut segs: Vec<StrokeSegBounds> = Vec::new();
    let mut min_x: f32 = f32::MAX;
    let mut min_y: f32 = f32::MAX;
    let mut max_x: f32 = f32::MIN;
    let mut max_y: f32 = f32::MIN;
    for path in paths {
        let poly: Vec<(f32, f32)> = flatten_vector_path(path, BEZIER_FLATTEN_TOL);
        if poly.len() < 2 {
            continue;
        }
        let seg_count: usize = if path.get_closed() {
            poly.len()
        } else {
            poly.len() - 1
        };
        for i in 0..seg_count {
            let a: (f32, f32) = poly[i];
            let b: (f32, f32) = poly[(i + 1) % poly.len()];
            let bb: [f32; 4] = [
                a.0.min(b.0) - pad,
                a.1.min(b.1) - pad,
                a.0.max(b.0) + pad,
                a.1.max(b.1) + pad,
            ];
            min_x = min_x.min(bb[0]);
            min_y = min_y.min(bb[1]);
            max_x = max_x.max(bb[2]);
            max_y = max_y.max(bb[3]);
            segs.push((a, b, bb));
        }
    }
    if segs.is_empty() {
        return coverage;
    }
    let y0: usize = min_y.floor().max(0.0) as usize;
    let y1: usize = (max_y.ceil().min(h as f32).max(0.0)) as usize;
    let x0: usize = min_x.floor().max(0.0) as usize;
    let x1: usize = (max_x.ceil().min(w as f32).max(0.0)) as usize;
    if y0 >= y1 || x0 >= x1 {
        return coverage;
    }
    let inner: f32 = (half_w - 0.5).max(0.0);
    let outer: f32 = half_w + 0.5;
    let span: f32 = (outer - inner).max(1.0e-5);
    coverage[y0 * w..y1 * w]
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(rel_y, row_out): (usize, &mut [f32])| {
            let py: f32 = (y0 + rel_y) as f32 + 0.5;
            let row_segs: Vec<RowStrokeSeg> = segs
                .iter()
                .filter(|(_, _, bb): &&StrokeSegBounds| py >= bb[1] && py <= bb[3])
                .map(|&(a, b, bb): &StrokeSegBounds| (a, b, bb[0], bb[2]))
                .collect();
            if row_segs.is_empty() {
                return;
            }
            for (rel_x, slot) in row_out[x0..x1].iter_mut().enumerate() {
                let px: f32 = (x0 + rel_x) as f32 + 0.5;
                let mut best_sq: f32 = outer * outer + 1.0;
                for &(a, b, sx0, sx1) in &row_segs {
                    if px < sx0 || px > sx1 {
                        continue;
                    }
                    let d_sq: f32 = point_segment_dist_sq(px, py, a, b);
                    if d_sq < best_sq {
                        best_sq = d_sq;
                    }
                }
                let dist: f32 = best_sq.sqrt();
                if dist < outer {
                    let t: f32 = ((outer - dist) / span).clamp(0.0, 1.0);
                    *slot = t * t * (3.0 - 2.0 * t);
                }
            }
        });
    coverage
}

/// Rasterizes a [`ShapeLayer`] fill and stroke into a straight-alpha RGBA32F image.
///
/// # Arguments
///
/// - `&ShapeLayer` - Shape configuration.
/// - `(u32, u32)` - Target document `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Rendered shape layer image.
pub(crate) fn rasterize_shape_layer(shape: &ShapeLayer, dims: (u32, u32)) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(dims.0, dims.1, Rgba([0.0; 4]));
    if dims.0 == 0 || dims.1 == 0 {
        return img;
    }
    let fill_cov: Option<Vec<f32>> = shape
        .get_fill_color()
        .map(|_: [f32; 4]| rasterize_compound_mask(shape.get_paths(), dims, shape.get_even_odd()));
    let stroke_cov: Option<Vec<f32>> =
        if shape.get_stroke_color().is_some() && shape.get_stroke_width() > 0.0 {
            let refs: Vec<&VectorPath> = shape
                .get_paths()
                .iter()
                .map(|(p, _): &(VectorPath, PathBoolOp)| p)
                .collect();
            Some(rasterize_stroke_mask(&refs, dims, shape.get_stroke_width()))
        } else {
            None
        };
    let fill_col: Option<[f32; 4]> = shape.get_fill_color();
    let stroke_col: Option<[f32; 4]> = shape.get_stroke_color();
    let w: usize = dims.0 as usize;
    img.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let row_off: usize = y * w;
            for (x, px) in row.iter_mut().enumerate() {
                let idx: usize = row_off + x;
                let mut acc: [f32; 4] = [0.0; 4];
                if let (Some(fc), Some(fcov)) = (fill_col, fill_cov.as_ref()) {
                    let a: f32 = fc[3] * fcov[idx];
                    if a > 0.0 {
                        acc = [fc[0], fc[1], fc[2], a];
                    }
                }
                if let (Some(sc), Some(scov)) = (stroke_col, stroke_cov.as_ref()) {
                    let a: f32 = sc[3] * scov[idx];
                    if a > 0.0 {
                        acc = BlendMode::Normal.composite_pixel(
                            acc,
                            [sc[0], sc[1], sc[2], a],
                            x as u32,
                            y as u32,
                        );
                    }
                }
                *px = acc;
            }
        });
    img
}

/// Rasterizes a [`VectorMask`] into a linear coverage plane including inversion, feather, and density.
///
/// # Arguments
///
/// - `&VectorMask` - Vector mask specification.
/// - `(u32, u32)` - Target `(width, height)`.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major linear coverage in `0..=1`.
pub(crate) fn rasterize_vector_mask(mask: &VectorMask, dims: (u32, u32)) -> Vec<f32> {
    let mut plane: Vec<f32> = rasterize_compound_mask(mask.get_paths(), dims, mask.get_even_odd());
    if mask.get_inverted() {
        plane.par_iter_mut().for_each(|v: &mut f32| {
            *v = 1.0 - *v;
        });
    }
    let feather: f32 = mask.get_feather();
    if feather > 0.0 {
        plane = fast_blur_plane(&plane, dims, feather);
    }
    let density: f32 = mask.get_density();
    if density < 1.0 {
        let base: f32 = 1.0 - density;
        plane.par_iter_mut().for_each(|v: &mut f32| {
            *v = (base + *v * density).clamp(0.0, 1.0);
        });
    }
    plane
}

/// Strokes a [`VectorPath`] onto the active layer respecting selection and pixel/alpha locks.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&VectorPath` - Vector path to stroke.
/// - `f32` - Stroke thickness in pixels (`0 < w <= 256`).
/// - `[f32; 4]` - Linear RGBA stroke color.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_stroke_path(
    state: &mut State,
    path: &VectorPath,
    stroke_width: f32,
    color: [f32; 4],
) -> Result<(), String> {
    path.validate()?;
    validate_color(color)?;
    if !stroke_width.is_finite() || stroke_width <= 0.0 || stroke_width > MAX_SHAPE_STROKE_WIDTH {
        return Err(ERROR_STROKE_PATH_PARAMS.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dims: (u32, u32) = state.dimensions();
    let cov: Vec<f32> = rasterize_stroke_mask(&[path], dims, stroke_width);
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let w: usize = dims.0 as usize;
    let img: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    img.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let row_off: usize = y * w;
            for (x, px) in row.iter_mut().enumerate() {
                let idx: usize = row_off + x;
                let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| s[idx]);
                let eff: f32 = cov[idx] * color[3] * sel;
                if eff <= 0.0 {
                    continue;
                }
                let orig_a: f32 = px[3];
                *px = BlendMode::Normal.composite_pixel(
                    *px,
                    [color[0], color[1], color[2], eff],
                    x as u32,
                    y as u32,
                );
                if lock_alpha {
                    px[3] = orig_a;
                }
            }
        });
    Ok(())
}

/// Converts a closed [`VectorPath`] into a supersampled soft selection merged with `op`.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&VectorPath` - Source path.
/// - `SelectionOp` - Combination mode against any existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_path_to_selection(
    state: &mut State,
    path: &VectorPath,
    op: SelectionOp,
) -> Result<(), String> {
    path.validate()?;
    let dims: (u32, u32) = state.dimensions();
    let cov: Vec<f32> = rasterize_compound_mask(&[(path.clone(), PathBoolOp::Union)], dims, false);
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), cov, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}
