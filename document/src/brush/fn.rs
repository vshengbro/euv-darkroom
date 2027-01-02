use super::*;

/// Deterministic SplitMix64 generator step for brush scatter and dynamics jitter.
///
/// # Arguments
///
/// - `&mut u64` - Mutable PRNG state.
///
/// # Returns
///
/// - `f32` - Uniform float in `[0, 1)`.
fn brush_rand_unit(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z: u64 = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    ((z >> 40) as f32) * (1.0 / 16_777_216.0)
}

/// Computes the Dodge/Burn luminance weight for a given [`TonalRange`].
///
/// # Arguments
///
/// - `TonalRange` - Target tonal band.
/// - `f32` - Linear pixel luminance.
///
/// # Returns
///
/// - `f32` - Smooth tonal response weight in `0..=1`.
fn tonal_range_weight(range: TonalRange, lum: f32) -> f32 {
    let l: f32 = lum.clamp(0.0, 1.0);
    match range {
        TonalRange::Shadows => (1.0 - l) * (1.0 - l),
        TonalRange::Midtones => (4.0 * l * (1.0 - l)).clamp(0.0, 1.0),
        TonalRange::Highlights => l * l,
    }
}

/// Evaluates elliptical rotated brush tip falloff at pixel center `(px, py)`.
///
/// # Arguments
///
/// - `&BrushDab` - Dab geometry and hardness.
/// - `f32` - Pixel center X coordinate.
/// - `f32` - Pixel center Y coordinate.
///
/// # Returns
///
/// - `f32` - Tip coverage weight in `0..=1`.
fn eval_dab_falloff(dab: &BrushDab, px: f32, py: f32) -> f32 {
    let dx: f32 = px - dab.cx;
    let dy: f32 = py - dab.cy;
    let rx: f32 = dx * dab.cos_a + dy * dab.sin_a;
    let ry: f32 = (-dx * dab.sin_a + dy * dab.cos_a) * dab.inv_roundness;
    let dist_norm: f32 = (rx * rx + ry * ry).sqrt() / dab.radius.max(0.25);
    brush_falloff(dist_norm, dab.hardness)
}

/// Generates spaced, scattered, jittered brush dabs along a stroke polyline.
///
/// # Arguments
///
/// - `&[(f32, f32)]` - Input polyline vertices.
/// - `&BrushPreset` - Brush dynamics and tip preset.
///
/// # Returns
///
/// - `Vec<BrushDab>` - Ordered brush dab list bounded by `MAX_BRUSH_DABS`.
fn generate_stroke_dabs(points: &[(f32, f32)], preset: &BrushPreset) -> Vec<BrushDab> {
    let base_r: f32 = preset.get_radius();
    let step: f32 = (2.0 * base_r * preset.get_spacing()).max(0.5);
    let ang_rad: f32 = preset.get_angle_deg().to_radians();
    let cos_a: f32 = ang_rad.cos();
    let sin_a: f32 = ang_rad.sin();
    let inv_rnd: f32 = 1.0 / preset.get_roundness().clamp(MIN_BRUSH_ROUNDNESS, 1.0);
    let hardness: f32 = preset.get_hardness();
    let scatter_amt: f32 = preset.get_scatter() * base_r;
    let size_j: f32 = preset.get_size_jitter();
    let op_j: f32 = preset.get_opacity_jitter();
    let flow_j: f32 = preset.get_flow_jitter();
    let base_op: f32 = preset.get_opacity();
    let base_flow: f32 = preset.get_flow();
    let mut rng: u64 = preset.get_seed().wrapping_add(0x1234_5678_9abc_def0);
    let mut dabs: Vec<BrushDab> = Vec::new();
    let push_dab: &mut dyn FnMut(f32, f32, f32, f32) -> bool =
        &mut |x: f32, y: f32, nx: f32, ny: f32| -> bool {
            if dabs.len() >= MAX_BRUSH_DABS {
                return false;
            }
            let sc_off: f32 = if scatter_amt > 0.0 {
                (brush_rand_unit(&mut rng) * 2.0 - 1.0) * scatter_amt
            } else {
                0.0
            };
            let r_scale: f32 = 1.0 - size_j * brush_rand_unit(&mut rng);
            let op_scale: f32 = 1.0 - op_j * brush_rand_unit(&mut rng);
            let fl_scale: f32 = 1.0 - flow_j * brush_rand_unit(&mut rng);
            dabs.push(BrushDab {
                cx: x + nx * sc_off,
                cy: y + ny * sc_off,
                radius: (base_r * r_scale).max(0.5),
                cos_a,
                sin_a,
                inv_roundness: inv_rnd,
                hardness,
                flow: (base_flow * fl_scale).clamp(0.0, 1.0),
                opacity: (base_op * op_scale).clamp(0.0, 1.0),
            });
            true
        };
    push_dab(points[0].0, points[0].1, 0.0, 1.0);
    let mut carry: f32 = 0.0;
    for pair in points.windows(2) {
        let a: (f32, f32) = pair[0];
        let b: (f32, f32) = pair[1];
        let dx: f32 = b.0 - a.0;
        let dy: f32 = b.1 - a.1;
        let seg_len: f32 = (dx * dx + dy * dy).sqrt();
        if seg_len <= 1.0e-5 {
            continue;
        }
        let inv_len: f32 = 1.0 / seg_len;
        let nx: f32 = -dy * inv_len;
        let ny: f32 = dx * inv_len;
        let mut dist: f32 = step - carry;
        while dist <= seg_len {
            let t: f32 = dist * inv_len;
            if !push_dab(a.0 + dx * t, a.1 + dy * t, nx, ny) {
                break;
            }
            dist += step;
        }
        carry = seg_len - (dist - step);
    }
    dabs
}

/// Evaluates tiled stroke coverage in parallel over 64x64 tiles for a slice of dabs.
///
/// # Arguments
///
/// - `&[BrushDab]` - Stroke dabs.
/// - `(u32, u32)` - Document `(width, height)`.
///
/// # Returns
///
/// - `(usize, usize, usize, usize, Vec<f32>)` - Bounding box `(x0, y0, x1, y1)` and local coverage plane.
fn render_dabs_tiled(
    dabs: &[BrushDab],
    dims: (u32, u32),
) -> (usize, usize, usize, usize, Vec<f32>) {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    let mut min_x: f32 = f32::MAX;
    let mut min_y: f32 = f32::MAX;
    let mut max_x: f32 = f32::MIN;
    let mut max_y: f32 = f32::MIN;
    for dab in dabs {
        let pad: f32 = dab.radius + 1.5;
        min_x = min_x.min(dab.cx - pad);
        min_y = min_y.min(dab.cy - pad);
        max_x = max_x.max(dab.cx + pad);
        max_y = max_y.max(dab.cy + pad);
    }
    let x0: usize = min_x.floor().max(0.0) as usize;
    let y0: usize = min_y.floor().max(0.0) as usize;
    let x1: usize = (max_x.ceil().min(w as f32).max(0.0)) as usize;
    let y1: usize = (max_y.ceil().min(h as f32).max(0.0)) as usize;
    if x0 >= x1 || y0 >= y1 {
        return (0, 0, 0, 0, Vec::new());
    }
    let bw: usize = x1 - x0;
    let bh: usize = y1 - y0;
    let tx_cnt: usize = bw.div_ceil(BRUSH_TILE_SIZE);
    let ty_cnt: usize = bh.div_ceil(BRUSH_TILE_SIZE);
    let mut tile_dabs: Vec<Vec<usize>> = vec![Vec::new(); tx_cnt * ty_cnt];
    for (di, dab) in dabs.iter().enumerate() {
        let pad: f32 = dab.radius + 1.5;
        let dx0: usize = (dab.cx - pad).floor().max(x0 as f32) as usize;
        let dy0: usize = (dab.cy - pad).floor().max(y0 as f32) as usize;
        let dx1: usize = (dab.cx + pad).ceil().min(x1 as f32).max(x0 as f32) as usize;
        let dy1: usize = (dab.cy + pad).ceil().min(y1 as f32).max(y0 as f32) as usize;
        if dx0 >= dx1 || dy0 >= dy1 {
            continue;
        }
        let tx0: usize = (dx0 - x0) / BRUSH_TILE_SIZE;
        let tx1: usize = (dx1 - x0 - 1) / BRUSH_TILE_SIZE;
        let ty0: usize = (dy0 - y0) / BRUSH_TILE_SIZE;
        let ty1: usize = (dy1 - y0 - 1) / BRUSH_TILE_SIZE;
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                tile_dabs[ty * tx_cnt + tx].push(di);
            }
        }
    }
    let tile_results: Vec<(usize, usize, usize, usize, Vec<f32>)> = tile_dabs
        .par_iter()
        .enumerate()
        .filter(|(_, list): &(usize, &Vec<usize>)| !list.is_empty())
        .map(|(tidx, list): (usize, &Vec<usize>)| {
            let tx: usize = tidx % tx_cnt;
            let ty: usize = tidx / tx_cnt;
            let lx0: usize = tx * BRUSH_TILE_SIZE;
            let ly0: usize = ty * BRUSH_TILE_SIZE;
            let tw: usize = (bw - lx0).min(BRUSH_TILE_SIZE);
            let th: usize = (bh - ly0).min(BRUSH_TILE_SIZE);
            let mut buf: Vec<f32> = vec![0.0; tw * th];
            for &di in list {
                let dab: BrushDab = dabs[di];
                let pad: f32 = dab.radius + 1.5;
                let gx0: usize = (dab.cx - pad).floor().max((x0 + lx0) as f32) as usize;
                let gy0: usize = (dab.cy - pad).floor().max((y0 + ly0) as f32) as usize;
                let gx1: usize = (dab.cx + pad)
                    .ceil()
                    .min((x0 + lx0 + tw) as f32)
                    .max((x0 + lx0) as f32) as usize;
                let gy1: usize = (dab.cy + pad)
                    .ceil()
                    .min((y0 + ly0 + th) as f32)
                    .max((y0 + ly0) as f32) as usize;
                for gy in gy0..gy1 {
                    let py: f32 = gy as f32 + 0.5;
                    let row_off: usize = (gy - (y0 + ly0)) * tw;
                    for gx in gx0..gx1 {
                        let fall: f32 = eval_dab_falloff(&dab, gx as f32 + 0.5, py);
                        if fall <= 0.0 {
                            continue;
                        }
                        let dep: f32 = fall * dab.flow;
                        let slot: &mut f32 = &mut buf[row_off + (gx - (x0 + lx0))];
                        let next: f32 = *slot + (1.0 - *slot) * dep;
                        *slot = next.min(dab.opacity.max(*slot));
                    }
                }
            }
            (lx0, ly0, tw, th, buf)
        })
        .collect();
    let mut cov: Vec<f32> = vec![0.0; bw * bh];
    for (lx0, ly0, tw, th, buf) in tile_results {
        for r in 0..th {
            let dst_off: usize = (ly0 + r) * bw + lx0;
            cov[dst_off..dst_off + tw].copy_from_slice(&buf[r * tw..(r + 1) * tw]);
        }
    }
    (x0, y0, x1, y1, cov)
}

/// Executes a commercial preset-driven brush stroke using parallel 64x64 tile rasterization.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Stroke polyline vertices.
/// - `[f32; 4]` - Linear RGBA paint color.
/// - `&BrushPreset` - Tip geometry, dynamics, blend mode, and tonal range preset.
/// - `RetouchBrush` - Brush tool mode (Brush, Eraser, Dodge, Burn, Mask, Reveal, Sponge).
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_preset_brush_stroke(
    state: &mut State,
    points: &[(f32, f32)],
    color: [f32; 4],
    preset: &BrushPreset,
    tool: RetouchBrush,
) -> Result<(), String> {
    preset.validate()?;
    validate_color(color)?;
    if points.is_empty()
        || points.len() > MAX_STROKE_POINTS
        || points
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
    {
        return Err(ERROR_RETOUCH_PATH.to_owned());
    }
    let active: usize = state.get_active();
    if !matches!(tool, RetouchBrush::Mask | RetouchBrush::Reveal)
        && state.get_layers()[active].get_lock_pixels()
    {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    if matches!(
        tool,
        RetouchBrush::Smudge | RetouchBrush::Blur | RetouchBrush::Sharpen
    ) {
        return apply_retouch_stroke(
            state,
            points,
            preset.get_radius(),
            preset.get_hardness(),
            preset.get_flow(),
            color,
            tool,
        );
    }
    let dims: (u32, u32) = state.dimensions();
    let dabs: Vec<BrushDab> = generate_stroke_dabs(points, preset);
    let (x0, y0, x1, y1, cov): (usize, usize, usize, usize, Vec<f32>) =
        render_dabs_tiled(&dabs, dims);
    if cov.is_empty() {
        return Ok(());
    }
    let bw: usize = x1 - x0;
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    if matches!(tool, RetouchBrush::Mask | RetouchBrush::Reveal) {
        let reveal: bool = tool == RetouchBrush::Reveal;
        let layer: &mut Layer = &mut state.get_mut_layers()[active];
        if reveal && layer.mask.is_none() {
            return Ok(());
        }
        let mask_arc: &mut Arc<[f32]> = layer.mask.get_or_insert_with(|| vec![1.0; w * h].into());
        let mask_slice: &mut [f32] = Arc::make_mut(mask_arc);
        for gy in y0..y1 {
            let row_cov: &[f32] = &cov[(gy - y0) * bw..(gy - y0 + 1) * bw];
            for gx in x0..x1 {
                let idx: usize = gy * w + gx;
                let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| s[idx]);
                let eff: f32 = (row_cov[gx - x0] * color[3] * sel).clamp(0.0, 1.0);
                if eff <= 0.0 {
                    continue;
                }
                mask_slice[idx] = if reveal {
                    mask_slice[idx] + (1.0 - mask_slice[idx]) * eff
                } else {
                    mask_slice[idx] * (1.0 - eff)
                };
            }
        }
        layer.set_mask_enabled(true);
        return Ok(());
    }
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let mode: BlendMode = preset.get_blend().to_core_mode();
    let tonal: TonalRange = preset.get_tonal_range();
    let img: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    img.as_mut().as_chunks_mut::<4>().0[y0 * w..y1 * w]
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(rel_y, row): (usize, &mut [[f32; 4]])| {
            let gy: usize = y0 + rel_y;
            let row_cov: &[f32] = &cov[rel_y * bw..(rel_y + 1) * bw];
            for (rel_x, px) in row[x0..x1].iter_mut().enumerate() {
                let gx: usize = x0 + rel_x;
                let sel: f32 = selection
                    .as_ref()
                    .map_or(1.0, |s: &Arc<[f32]>| s[gy * w + gx]);
                let eff: f32 = (row_cov[rel_x] * sel).clamp(0.0, 1.0);
                if eff <= 0.0 {
                    continue;
                }
                let orig_a: f32 = px[3];
                match tool {
                    RetouchBrush::Brush => {
                        let sa: f32 = (color[3] * eff).clamp(0.0, 1.0);
                        *px = mode.composite_pixel(
                            *px,
                            [color[0], color[1], color[2], sa],
                            gx as u32,
                            gy as u32,
                        );
                        if lock_alpha {
                            px[3] = orig_a;
                        }
                    }
                    RetouchBrush::Eraser => {
                        if !lock_alpha {
                            px[3] = (px[3] * (1.0 - eff * color[3])).clamp(0.0, 1.0);
                        }
                    }
                    RetouchBrush::Dodge => {
                        let lum: f32 = ColorMath::luminance([px[0], px[1], px[2]]);
                        let tw: f32 = tonal_range_weight(tonal, lum);
                        let amt: f32 = eff * color[3] * tw;
                        let gain: f32 = 1.0 / (1.0 - 0.45 * amt).max(0.1);
                        for ch in px.iter_mut().take(3) {
                            *ch = *ch * gain + 0.04 * amt;
                        }
                    }
                    RetouchBrush::Burn => {
                        let lum: f32 = ColorMath::luminance([px[0], px[1], px[2]]);
                        let tw: f32 = tonal_range_weight(tonal, lum);
                        let gain: f32 = (1.0 - 0.45 * eff * color[3] * tw).max(0.0);
                        for ch in px.iter_mut().take(3) {
                            *ch *= gain;
                        }
                    }
                    RetouchBrush::SpongeSaturate | RetouchBrush::SpongeDesaturate => {
                        let lum: f32 = ColorMath::luminance([px[0], px[1], px[2]]);
                        let delta: f32 = if tool == RetouchBrush::SpongeSaturate {
                            1.0 + 0.6 * eff * color[3]
                        } else {
                            (1.0 - 0.6 * eff * color[3]).max(0.0)
                        };
                        for ch in px.iter_mut().take(3) {
                            *ch = lum + (*ch - lum) * delta;
                        }
                    }
                    RetouchBrush::Blur
                    | RetouchBrush::Sharpen
                    | RetouchBrush::Smudge
                    | RetouchBrush::Mask
                    | RetouchBrush::Reveal => {}
                }
            }
        });
    Ok(())
}

/// Fills pixels matching a seed pixel within `tolerance` via Paint Bucket (contiguous or global).
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(u32, u32)` - Seed coordinate `(x, y)`.
/// - `[f32; 4]` - Fill linear RGBA color.
/// - `f32` - Per-channel linear tolerance in `0..=1`.
/// - `bool` - Restrict fill to 4-connected region when `true`.
/// - `f32` - Fill opacity in `0..=1`.
/// - `Blend` - Fill blend mode (non-`PassThrough`).
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_flood_fill(
    state: &mut State,
    seed: (u32, u32),
    color: [f32; 4],
    tolerance: f32,
    contiguous: bool,
    opacity: f32,
    blend: Blend,
) -> Result<(), String> {
    let (w, h): (u32, u32) = state.dimensions();
    validate_color(color)?;
    if seed.0 >= w
        || seed.1 >= h
        || !tolerance.is_finite()
        || !(0.0..=1.0).contains(&tolerance)
        || !opacity.is_finite()
        || !(0.0..=1.0).contains(&opacity)
        || blend == Blend::PassThrough
    {
        return Err(ERROR_FLOOD_FILL_PARAMS.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let w_usize: usize = w as usize;
    let h_usize: usize = h as usize;
    let src_raw: Vec<f32> = state.get_layers()[active].source_image().as_raw().to_vec();
    let src_px: &[[f32; 4]] = src_raw.as_chunks::<4>().0;
    let clean_px: &(dyn Fn([f32; 4]) -> [f32; 4] + Sync) = &|p: [f32; 4]| -> [f32; 4] {
        [
            if p[0].is_finite() { p[0] } else { 0.0 },
            if p[1].is_finite() { p[1] } else { 0.0 },
            if p[2].is_finite() { p[2] } else { 0.0 },
            if p[3].is_finite() { p[3] } else { 0.0 },
        ]
    };
    let seed_px: [f32; 4] = clean_px(src_px[seed.1 as usize * w_usize + seed.0 as usize]);
    let matches_seed: &(dyn Fn([f32; 4]) -> bool + Sync) = &|p: [f32; 4]| -> bool {
        let cp: [f32; 4] = clean_px(p);
        (cp[0] - seed_px[0]).abs() <= tolerance
            && (cp[1] - seed_px[1]).abs() <= tolerance
            && (cp[2] - seed_px[2]).abs() <= tolerance
            && (cp[3] - seed_px[3]).abs() <= tolerance
    };
    let mut mask: Vec<u8> = vec![0; w_usize * h_usize];
    if contiguous {
        let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
        let sx: usize = seed.0 as usize;
        let sy: usize = seed.1 as usize;
        mask[sy * w_usize + sx] = 1;
        queue.push_back((sx, sy));
        while let Some((x, y)) = queue.pop_front() {
            if x > 0 {
                let ni: usize = y * w_usize + x - 1;
                if mask[ni] == 0 && matches_seed(src_px[ni]) {
                    mask[ni] = 1;
                    queue.push_back((x - 1, y));
                }
            }
            if x + 1 < w_usize {
                let ni: usize = y * w_usize + x + 1;
                if mask[ni] == 0 && matches_seed(src_px[ni]) {
                    mask[ni] = 1;
                    queue.push_back((x + 1, y));
                }
            }
            if y > 0 {
                let ni: usize = (y - 1) * w_usize + x;
                if mask[ni] == 0 && matches_seed(src_px[ni]) {
                    mask[ni] = 1;
                    queue.push_back((x, y - 1));
                }
            }
            if y + 1 < h_usize {
                let ni: usize = (y + 1) * w_usize + x;
                if mask[ni] == 0 && matches_seed(src_px[ni]) {
                    mask[ni] = 1;
                    queue.push_back((x, y + 1));
                }
            }
        }
    } else {
        mask.par_iter_mut()
            .enumerate()
            .for_each(|(i, slot): (usize, &mut u8)| {
                if matches_seed(src_px[i]) {
                    *slot = 1;
                }
            });
    }
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let mode: BlendMode = blend.to_core_mode();
    let img: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    img.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w_usize)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let row_off: usize = y * w_usize;
            for (x, px) in row.iter_mut().enumerate() {
                let idx: usize = row_off + x;
                if mask[idx] == 0 {
                    continue;
                }
                let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| s[idx]);
                let eff: f32 = (color[3] * opacity * sel).clamp(0.0, 1.0);
                if eff <= 0.0 {
                    continue;
                }
                let orig_a: f32 = px[3];
                *px = mode.composite_pixel(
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

/// Applies a wet paint-reservoir Mixer Brush stroke transporting and blending canvas pigment.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Stroke polyline vertices.
/// - `&MixerBrushConfig` - Mixer brush tip, wetness, load, mix, and pickup color.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_mixer_brush(
    state: &mut State,
    points: &[(f32, f32)],
    cfg: &MixerBrushConfig,
) -> Result<(), String> {
    cfg.validate()?;
    if points.is_empty()
        || points.len() > MAX_STROKE_POINTS
        || points
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
    {
        return Err(ERROR_RETOUCH_PATH.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dims: (u32, u32) = state.dimensions();
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    let preset: BrushPreset = cfg.get_preset();
    let dabs: Vec<BrushDab> = generate_stroke_dabs(points, &preset);
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let mode: BlendMode = preset.get_blend().to_core_mode();
    let wetness: f32 = cfg.get_wetness();
    let load: f32 = cfg.get_load();
    let mix: f32 = cfg.get_mix();
    let pickup: [f32; 4] = cfg.get_pickup_color();
    let mut reservoir: [f32; 4] = pickup;
    let img: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for (dab_idx, dab) in dabs.iter().enumerate() {
        let pad: f32 = dab.radius + 1.5;
        let x0: usize = (dab.cx - pad).floor().max(0.0) as usize;
        let y0: usize = (dab.cy - pad).floor().max(0.0) as usize;
        let x1: usize = (dab.cx + pad).ceil().min(w as f32).max(0.0) as usize;
        let y1: usize = (dab.cy + pad).ceil().min(h as f32).max(0.0) as usize;
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let mut sum: [f64; 4] = [0.0; 4];
        let mut w_sum: f64 = 0.0;
        for gy in y0..y1 {
            let py: f32 = gy as f32 + 0.5;
            for gx in x0..x1 {
                let fall: f32 = eval_dab_falloff(dab, gx as f32 + 0.5, py);
                if fall <= 0.0 {
                    continue;
                }
                let p: [f32; 4] = img.get_pixel(gx as u32, gy as u32).0;
                let wt: f64 = f64::from(fall);
                for c in 0..4 {
                    let v: f32 = if p[c].is_finite() { p[c] } else { 0.0 };
                    sum[c] += f64::from(v) * wt;
                }
                w_sum += wt;
            }
        }
        if w_sum > 0.0 && wetness > 0.0 {
            let canvas_avg: [f32; 4] = [
                (sum[0] / w_sum) as f32,
                (sum[1] / w_sum) as f32,
                (sum[2] / w_sum) as f32,
                (sum[3] / w_sum) as f32,
            ];
            let pick_w: f32 = if dab_idx == 0 {
                wetness
            } else {
                (wetness * 0.55).clamp(0.0, 1.0)
            };
            for c in 0..4 {
                reservoir[c] = reservoir[c] + (canvas_avg[c] - reservoir[c]) * pick_w;
            }
        }
        let refill: f32 = load * mix * 0.25;
        for c in 0..4 {
            reservoir[c] = reservoir[c] + (pickup[c] - reservoir[c]) * refill;
        }
        for gy in y0..y1 {
            let py: f32 = gy as f32 + 0.5;
            for gx in x0..x1 {
                let fall: f32 = eval_dab_falloff(dab, gx as f32 + 0.5, py);
                if fall <= 0.0 {
                    continue;
                }
                let sel: f32 = selection
                    .as_ref()
                    .map_or(1.0, |s: &Arc<[f32]>| s[gy * w + gx]);
                let eff: f32 = (fall * dab.flow * dab.opacity * reservoir[3] * sel).clamp(0.0, 1.0);
                if eff <= 0.0 {
                    continue;
                }
                let px: &mut [f32; 4] = &mut img.get_pixel_mut(gx as u32, gy as u32).0;
                let orig_a: f32 = px[3];
                *px = mode.composite_pixel(
                    *px,
                    [reservoir[0], reservoir[1], reservoir[2], eff],
                    gx as u32,
                    gy as u32,
                );
                if lock_alpha {
                    px[3] = orig_a;
                }
            }
        }
    }
    Ok(())
}

/// Stamps a repeating RGBA tile pattern through a preset brush stroke in parallel.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Stroke polyline vertices.
/// - `&BrushPreset` - Brush preset controlling dab geometry and blend mode.
/// - `(u32, u32)` - Pattern tile `(width, height)`.
/// - `&[[f32; 4]]` - Pattern tile RGBA pixels of length `tile_w * tile_h`.
/// - `f32` - Pattern tile scale factor (`0.05..=32`).
/// - `(f32, f32)` - Pattern pixel phase offset `(ox, oy)`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_pattern_stamp(
    state: &mut State,
    points: &[(f32, f32)],
    preset: &BrushPreset,
    tile_dims: (u32, u32),
    tile_pixels: &[[f32; 4]],
    scale: f32,
    offset: (f32, f32),
) -> Result<(), String> {
    let (tile_w, tile_h): (u32, u32) = tile_dims;
    preset.validate()?;
    if points.is_empty()
        || points.len() > MAX_STROKE_POINTS
        || points
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
        || tile_w == 0
        || tile_h == 0
        || tile_pixels.len() != tile_w as usize * tile_h as usize
        || !scale.is_finite()
        || !(0.05..=32.0).contains(&scale)
        || !offset.0.is_finite()
        || !offset.1.is_finite()
    {
        return Err(ERROR_PATTERN_STAMP_PARAMS.to_owned());
    }
    for &p in tile_pixels {
        validate_color(p)?;
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dims: (u32, u32) = state.dimensions();
    let dabs: Vec<BrushDab> = generate_stroke_dabs(points, preset);
    let (x0, y0, x1, y1, cov): (usize, usize, usize, usize, Vec<f32>) =
        render_dabs_tiled(&dabs, dims);
    if cov.is_empty() {
        return Ok(());
    }
    let bw: usize = x1 - x0;
    let w: usize = dims.0 as usize;
    let tw: usize = tile_w as usize;
    let th: usize = tile_h as usize;
    let inv_scale: f32 = 1.0 / scale;
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let mode: BlendMode = preset.get_blend().to_core_mode();
    let img: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    img.as_mut().as_chunks_mut::<4>().0[y0 * w..y1 * w]
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(rel_y, row): (usize, &mut [[f32; 4]])| {
            let gy: usize = y0 + rel_y;
            let row_cov: &[f32] = &cov[rel_y * bw..(rel_y + 1) * bw];
            let ty: usize = ((gy as f32 - offset.1) * inv_scale)
                .floor()
                .rem_euclid(th as f32) as usize
                % th;
            for (rel_x, px) in row[x0..x1].iter_mut().enumerate() {
                let gx: usize = x0 + rel_x;
                let sel: f32 = selection
                    .as_ref()
                    .map_or(1.0, |s: &Arc<[f32]>| s[gy * w + gx]);
                let mask_w: f32 = (row_cov[rel_x] * sel).clamp(0.0, 1.0);
                if mask_w <= 0.0 {
                    continue;
                }
                let tx: usize = ((gx as f32 - offset.0) * inv_scale)
                    .floor()
                    .rem_euclid(tw as f32) as usize
                    % tw;
                let pat: [f32; 4] = tile_pixels[ty * tw + tx];
                let sa: f32 = (pat[3] * mask_w).clamp(0.0, 1.0);
                if sa <= 0.0 {
                    continue;
                }
                let orig_a: f32 = px[3];
                *px = mode.composite_pixel(*px, [pat[0], pat[1], pat[2], sa], gx as u32, gy as u32);
                if lock_alpha {
                    px[3] = orig_a;
                }
            }
        });
    Ok(())
}
