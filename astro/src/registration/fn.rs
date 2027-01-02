use super::*;

/// Validate and measure every input once, then consume the ranked indices.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Frames in original order.
/// - `&StackOptions` - Registration, selection and combination settings.
/// - `Option<&[f32]>` - Optional weights for scoring in original pixel coordinates.
/// - `Option<&[bool]>` - Optional manual picks in original frame order.
/// - `F` - Output builder receiving ranked picks, global offsets and quality scores.
///
/// # Returns
///
/// - `Result<StackResult<T>, String>` - Requested output with per-input diagnostics.
pub(crate) fn evaluate_stack<T, F>(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
    selection: Option<&[f32]>,
    picks: Option<&[bool]>,
    finish: F,
) -> Result<StackResult<T>, String>
where
    F: FnOnce(&[usize], &[Offset], &[f32]) -> T,
{
    validate(frames)?;
    if let Some(picks) = picks {
        if picks.len() != frames.len() {
            return Err(String::from(PICKS_LENGTH_ERROR));
        }
        if !picks.iter().any(|picked: &bool| *picked) {
            return Err(String::from(NO_PICKS_ERROR));
        }
    }
    if !options.get_keep().is_finite() || !(0.0..=1.0).contains(&options.get_keep()) {
        return Err(String::from(KEEP_ERROR));
    }
    if options.get_grid_size() == 0 || options.get_grid_size() > 16 {
        return Err(String::from(GRID_ERROR));
    }
    let kappa_valid: bool = options.get_kappa_low().is_finite()
        && options.get_kappa_high().is_finite()
        && (0.5..=10.0).contains(&options.get_kappa_low())
        && (0.5..=10.0).contains(&options.get_kappa_high());
    if !kappa_valid {
        return Err(String::from(KAPPA_ERROR));
    }
    let mode: Registration = options.get_registration();
    if mode != Registration::None && is_blank(frames[0]) {
        return Err(String::from(BLANK_ERROR));
    }
    let mut decisions: Vec<FrameDecision> = vec![FrameDecision::BelowCut; frames.len()];
    let mut selected: Vec<usize> = Vec::with_capacity(frames.len());
    for (index, frame) in frames.iter().enumerate() {
        if mode != Registration::None && index != 0 && is_blank(frame) {
            decisions[index] = FrameDecision::Blank;
            if picks.is_some_and(|picks: &[bool]| picks[index]) {
                return Err(String::from(PICKED_BLANK_ERROR));
            }
            continue;
        }
        if picks.is_some_and(|picks: &[bool]| !picks[index]) {
            decisions[index] = FrameDecision::Excluded;
            continue;
        }
        selected.push(index);
    }
    let quality: Vec<f32> = quality_scores(frames, &decisions, selection)?;
    selected.sort_by(|left: &usize, right: &usize| quality[*right].total_cmp(&quality[*left]));
    if picks.is_none() {
        let count: usize = (selected.len() as f32 * options.get_keep()).ceil() as usize;
        selected.truncate(count.max(1));
    }
    for &index in &selected {
        decisions[index] = FrameDecision::Used;
    }
    let ref_model: RefModel = build_ref_model(frames[0], mode);
    let offsets: Vec<Offset> = frames
        .par_iter()
        .enumerate()
        .map(|(index, frame): (usize, &&Rgba32FImage)| {
            if index == 0 || decisions[index] == FrameDecision::Blank {
                return Offset::default();
            }
            global_offset_with_model(
                frames[0].dimensions(),
                &ref_model,
                frame,
                options.get_search_radius(),
            )
        })
        .collect();
    Ok(StackResult {
        image: finish(&selected, &offsets, &quality),
        used: selected.len(),
        rejected: frames.len() - selected.len(),
        quality,
        decisions,
        offsets,
    })
}

/// Validates, registers, quality-selects and combines input frames.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames in original order.
/// - `&StackOptions` - Registration, selection and combination settings.
/// - `Option<&[f32]>` - Optional weights for scoring in original pixel coordinates.
/// - `Option<&[bool]>` - Optional manual picks in original frame order.
///
/// # Returns
///
/// - `Result<StackResult, String>` - Combined frame and per-input diagnostics.
pub(crate) fn stack_frames(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
    selection: Option<&[f32]>,
    picks: Option<&[bool]>,
) -> Result<StackResult, String> {
    evaluate_stack(
        frames,
        options,
        selection,
        picks,
        |selected: &[usize], offsets: &[Offset], quality: &[f32]| {
            render_stack(frames, options, selected, offsets, quality)
        },
    )
}

/// Validates, registers, quality-selects and combines frames while emitting low and high rejection maps.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames in original order.
/// - `&StackOptions` - Registration, selection and combination settings.
///
/// # Returns
///
/// - `Result<(StackResult, Rgba32FImage, Rgba32FImage), String>` - Stack result plus low and high rejection fraction maps.
pub(crate) fn stack_frames_with_rejection_maps(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
) -> Result<(StackResult, Rgba32FImage, Rgba32FImage), String> {
    let evaluated: StackResult<(Rgba32FImage, Rgba32FImage, Rgba32FImage)> = evaluate_stack(
        frames,
        options,
        None,
        None,
        |selected: &[usize], offsets: &[Offset], quality: &[f32]| {
            render_stack_with_maps(frames, options, selected, offsets, quality)
        },
    )?;
    let StackResult {
        image: (combined, low_map, high_map),
        used,
        rejected,
        quality,
        decisions,
        offsets,
    }: StackResult<(Rgba32FImage, Rgba32FImage, Rgba32FImage)> = evaluated;
    Ok((
        StackResult {
            image: combined,
            used,
            rejected,
            quality,
            decisions,
            offsets,
        },
        low_map,
        high_map,
    ))
}

/// Computes global offsets for every frame against frame zero.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Validated frames in original order.
/// - `Registration` - Registration model.
/// - `usize` - Search radius for surface correlation.
///
/// # Returns
///
/// - `Result<Vec<Offset>, String>` - Measured offsets in input order.
pub(crate) fn measure_global_offsets(
    frames: &[&Rgba32FImage],
    mode: Registration,
    search_radius: usize,
) -> Result<Vec<Offset>, String> {
    validate(frames)?;
    if mode != Registration::None && is_blank(frames[0]) {
        return Err(String::from(BLANK_ERROR));
    }
    let ref_model: RefModel = build_ref_model(frames[0], mode);
    Ok(frames
        .par_iter()
        .enumerate()
        .map(|(index, frame): (usize, &&Rgba32FImage)| {
            if index == 0 || mode == Registration::None || is_blank(frame) {
                return Offset::default();
            }
            global_offset_with_model(frames[0].dimensions(), &ref_model, frame, search_radius)
        })
        .collect())
}

/// Validates frames and returns their common dimensions.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames.
///
/// # Returns
///
/// - `Result<(u32, u32), String>` - Validated width and height or an error.
pub(crate) fn validate_frames(frames: &[&Rgba32FImage]) -> Result<(u32, u32), String> {
    validate(frames)
}

/// Computes per-frame sky normalization parameters relative to frame zero.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Validated frames.
/// - `SkyNormalization` - Normalization policy.
///
/// # Returns
///
/// - `Vec<([f32; 3], [f32; 3])>` - Per-frame `(slope, offset)` adjustments.
pub(crate) fn compute_sky_adjustments(
    frames: &[&Rgba32FImage],
    mode: SkyNormalization,
) -> Vec<([f32; 3], [f32; 3])> {
    if mode == SkyNormalization::None || frames.len() <= 1 {
        return vec![([1.0; 3], [0.0; 3]); frames.len()];
    }
    let ref_sky: [f64; 3] = estimate_sky_rgb(frames[0]);
    frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            if idx == 0 {
                return ([1.0; 3], [0.0; 3]);
            }
            let sky: [f64; 3] = estimate_sky_rgb(frame);
            let mut slope: [f32; 3] = [1.0; 3];
            let mut offset: [f32; 3] = [0.0; 3];
            for ch in 0..3 {
                match mode {
                    SkyNormalization::None => {}
                    SkyNormalization::Additive => {
                        offset[ch] = (ref_sky[ch] - sky[ch]) as f32;
                    }
                    SkyNormalization::Multiplicative => {
                        if sky[ch].abs() > f64::from(EPSILON) {
                            slope[ch] = (ref_sky[ch] / sky[ch]).clamp(0.1, 10.0) as f32;
                        }
                    }
                }
            }
            (slope, offset)
        })
        .collect()
}

/// Refine local motion only for retained frames and combine in stable quality order.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Validated frames in original order.
/// - `&StackOptions` - Alignment grid and combination settings.
/// - `&[usize]` - Indices of retained frames, ordered by quality.
/// - `&[Offset]` - Global transforms in original order, including excluded frames.
/// - `&[f32]` - Per-frame relative quality scores in original order.
///
/// # Returns
///
/// - `Rgba32FImage` - Full-size registered stack.
fn render_stack(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
    selected: &[usize],
    offsets: &[Offset],
    quality: &[f32],
) -> Rgba32FImage {
    let (width, height): (u32, u32) = frames[0].dimensions();
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let no_norm: bool = options.get_sky_norm() == SkyNormalization::None;
    let is_identity: bool = options.get_registration() == Registration::None;
    if options.get_combine() == Combine::Mean && is_identity && no_norm {
        let planes: Vec<&[[f32; 4]]> = selected
            .iter()
            .map(|&i: &usize| frames[i].as_raw().as_chunks::<4>().0)
            .collect();
        output
            .as_mut()
            .as_chunks_mut::<4>()
            .0
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, pixel): (usize, &mut [f32; 4])| {
                *pixel = combine::mean(planes.iter().map(|plane: &&[[f32; 4]]| plane[i])).0;
            });
        return output;
    }
    let w_usize: usize = width as usize;
    let count_px: usize = w_usize * height as usize;
    let refine: bool = options.get_local()
        && matches!(
            options.get_registration(),
            Registration::Planet | Registration::Surface
        );
    let ref_texture: Option<Vec<f32>> = if refine {
        Some(texture(frames[0]))
    } else {
        None
    };
    let sky_adjust: Vec<FrameAdjust> = build_frame_adjustments(frames, options, selected, offsets);
    let refs: Vec<StackRef<'_>> = selected
        .par_iter()
        .enumerate()
        .map(|(sel_idx, &index): (usize, &usize)| {
            let global: Offset = offsets[index];
            let grid: Vec<GridPoint> = if refine && index != 0 {
                match &ref_texture {
                    Some(tex) => local_grid_with_ref(tex, frames[index], global, options),
                    None => Vec::new(),
                }
            } else {
                Vec::new()
            };
            let plane: &[[f32; 4]] = &frames[index].as_raw().as_chunks::<4>().0[..count_px];
            StackRef {
                frame: frames[index],
                plane,
                field: Field::new(global, grid, options.get_grid_size(), width, height),
                adjust: sky_adjust[sel_idx],
                weight: f64::from(quality[index]).max(0.05),
            }
        })
        .collect();
    let num_frames: usize = refs.len();
    let apply_adj: bool = !no_norm || options.get_combine() == Combine::LinearFit;
    let filter: ResampleFilter = options.get_resample();
    let kappa_low: f64 = f64::from(options.get_kappa_low());
    let kappa_high: f64 = f64::from(options.get_kappa_high());
    let combine_mode: Combine = options.get_combine();
    let tile_w: usize = 64;
    let out_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count_px];
    out_px
        .par_chunks_exact_mut(w_usize)
        .enumerate()
        .for_each_init(
            || TileWorkspace {
                tile_samples: vec![[0.0; 4]; tile_w * num_frames],
                samples: Vec::with_capacity(num_frames),
                weights: Vec::with_capacity(num_frames),
                values: Vec::with_capacity(num_frames * 2),
            },
            |ws: &mut TileWorkspace, (y, row): (usize, &mut [[f32; 4]])| {
                let row_off: usize = y * w_usize;
                let mut x0: usize = 0;
                while x0 < w_usize {
                    let len: usize = tile_w.min(w_usize - x0);
                    if is_identity {
                        for (f_idx, item) in refs.iter().enumerate() {
                            let src_slice: &[[f32; 4]] =
                                &item.plane[row_off + x0..row_off + x0 + len];
                            if apply_adj {
                                let adj: FrameAdjust = item.adjust;
                                for (lx, &raw_p) in src_slice.iter().enumerate() {
                                    let mut p: [f32; 4] = raw_p;
                                    if p[3] > 0.0 {
                                        p[0] = p[0] * adj.slope[0] + adj.offset[0];
                                        p[1] = p[1] * adj.slope[1] + adj.offset[1];
                                        p[2] = p[2] * adj.slope[2] + adj.offset[2];
                                    }
                                    ws.tile_samples[lx * num_frames + f_idx] = p;
                                }
                            } else {
                                for (lx, &raw_p) in src_slice.iter().enumerate() {
                                    ws.tile_samples[lx * num_frames + f_idx] = raw_p;
                                }
                            }
                        }
                    } else {
                        for (f_idx, item) in refs.iter().enumerate() {
                            let adj: FrameAdjust = item.adjust;
                            for lx in 0..len {
                                let mut p: [f32; 4] = mapped(
                                    item.frame,
                                    &item.field,
                                    (x0 + lx) as u32,
                                    y as u32,
                                    filter,
                                );
                                if apply_adj && p[3] > 0.0 {
                                    p[0] = p[0] * adj.slope[0] + adj.offset[0];
                                    p[1] = p[1] * adj.slope[1] + adj.offset[1];
                                    p[2] = p[2] * adj.slope[2] + adj.offset[2];
                                }
                                ws.tile_samples[lx * num_frames + f_idx] = p;
                            }
                        }
                    }
                    for lx in 0..len {
                        let base: usize = lx * num_frames;
                        ws.samples.clear();
                        ws.samples
                            .extend_from_slice(&ws.tile_samples[base..base + num_frames]);
                        ws.weights.clear();
                        for item in &refs {
                            ws.weights.push(item.weight);
                        }
                        row[x0 + lx] = combine::pixel(
                            &mut ws.samples,
                            &mut ws.weights,
                            &mut ws.values,
                            combine_mode,
                            kappa_low,
                            kappa_high,
                        )
                        .0;
                    }
                    x0 += len;
                }
            },
        );
    output
}

/// Renders the combined stack together with per-pixel low and high rejection fraction maps.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Validated frames in original order.
/// - `&StackOptions` - Alignment grid and combination settings.
/// - `&[usize]` - Indices of retained frames, ordered by quality.
/// - `&[Offset]` - Global transforms in original order, including excluded frames.
/// - `&[f32]` - Per-frame relative quality scores in original order.
///
/// # Returns
///
/// - `(Rgba32FImage, Rgba32FImage, Rgba32FImage)` - Combined stack, low rejection map and high rejection map.
fn render_stack_with_maps(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
    selected: &[usize],
    offsets: &[Offset],
    quality: &[f32],
) -> (Rgba32FImage, Rgba32FImage, Rgba32FImage) {
    let (width, height): (u32, u32) = frames[0].dimensions();
    let w_usize: usize = width as usize;
    let count_px: usize = w_usize * height as usize;
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let mut low_map: Rgba32FImage = Rgba32FImage::new(width, height);
    let mut high_map: Rgba32FImage = Rgba32FImage::new(width, height);
    let no_norm: bool = options.get_sky_norm() == SkyNormalization::None;
    let is_identity: bool = options.get_registration() == Registration::None;
    let refine: bool = options.get_local()
        && matches!(
            options.get_registration(),
            Registration::Planet | Registration::Surface
        );
    let ref_texture: Option<Vec<f32>> = if refine {
        Some(texture(frames[0]))
    } else {
        None
    };
    let sky_adjust: Vec<FrameAdjust> = build_frame_adjustments(frames, options, selected, offsets);
    let refs: Vec<StackRef<'_>> = selected
        .par_iter()
        .enumerate()
        .map(|(sel_idx, &index): (usize, &usize)| {
            let global: Offset = offsets[index];
            let grid: Vec<GridPoint> = if refine && index != 0 {
                match &ref_texture {
                    Some(tex) => local_grid_with_ref(tex, frames[index], global, options),
                    None => Vec::new(),
                }
            } else {
                Vec::new()
            };
            let plane: &[[f32; 4]] = &frames[index].as_raw().as_chunks::<4>().0[..count_px];
            StackRef {
                frame: frames[index],
                plane,
                field: Field::new(global, grid, options.get_grid_size(), width, height),
                adjust: sky_adjust[sel_idx],
                weight: f64::from(quality[index]).max(0.05),
            }
        })
        .collect();
    let num_frames: usize = refs.len();
    let apply_adj: bool = !no_norm || options.get_combine() == Combine::LinearFit;
    let filter: ResampleFilter = options.get_resample();
    let kappa_low: f64 = f64::from(options.get_kappa_low());
    let kappa_high: f64 = f64::from(options.get_kappa_high());
    let combine_mode: Combine = options.get_combine();
    let tile_w: usize = 64;
    let out_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count_px];
    let lo_px: &mut [[f32; 4]] = &mut low_map.as_mut().as_chunks_mut::<4>().0[..count_px];
    let hi_px: &mut [[f32; 4]] = &mut high_map.as_mut().as_chunks_mut::<4>().0[..count_px];
    out_px
        .par_chunks_exact_mut(w_usize)
        .zip(lo_px.par_chunks_exact_mut(w_usize))
        .zip(hi_px.par_chunks_exact_mut(w_usize))
        .enumerate()
        .for_each_init(
            || TileWorkspace {
                tile_samples: vec![[0.0; 4]; tile_w * num_frames],
                samples: Vec::with_capacity(num_frames),
                weights: Vec::with_capacity(num_frames),
                values: Vec::with_capacity(num_frames * 2),
            },
            |ws: &mut TileWorkspace,
             (y, ((out_row, lo_row), hi_row)): (usize, MapRowTriple<'_>)| {
                let row_off: usize = y * w_usize;
                let mut x0: usize = 0;
                while x0 < w_usize {
                    let len: usize = tile_w.min(w_usize - x0);
                    if is_identity {
                        for (f_idx, item) in refs.iter().enumerate() {
                            let src_slice: &[[f32; 4]] =
                                &item.plane[row_off + x0..row_off + x0 + len];
                            if apply_adj {
                                let adj: FrameAdjust = item.adjust;
                                for (lx, &raw_p) in src_slice.iter().enumerate() {
                                    let mut p: [f32; 4] = raw_p;
                                    if p[3] > 0.0 {
                                        p[0] = p[0] * adj.slope[0] + adj.offset[0];
                                        p[1] = p[1] * adj.slope[1] + adj.offset[1];
                                        p[2] = p[2] * adj.slope[2] + adj.offset[2];
                                    }
                                    ws.tile_samples[lx * num_frames + f_idx] = p;
                                }
                            } else {
                                for (lx, &raw_p) in src_slice.iter().enumerate() {
                                    ws.tile_samples[lx * num_frames + f_idx] = raw_p;
                                }
                            }
                        }
                    } else {
                        for (f_idx, item) in refs.iter().enumerate() {
                            let adj: FrameAdjust = item.adjust;
                            for lx in 0..len {
                                let mut p: [f32; 4] = mapped(
                                    item.frame,
                                    &item.field,
                                    (x0 + lx) as u32,
                                    y as u32,
                                    filter,
                                );
                                if apply_adj && p[3] > 0.0 {
                                    p[0] = p[0] * adj.slope[0] + adj.offset[0];
                                    p[1] = p[1] * adj.slope[1] + adj.offset[1];
                                    p[2] = p[2] * adj.slope[2] + adj.offset[2];
                                }
                                ws.tile_samples[lx * num_frames + f_idx] = p;
                            }
                        }
                    }
                    for lx in 0..len {
                        let base: usize = lx * num_frames;
                        ws.samples.clear();
                        ws.samples
                            .extend_from_slice(&ws.tile_samples[base..base + num_frames]);
                        ws.weights.clear();
                        for item in &refs {
                            ws.weights.push(item.weight);
                        }
                        let (combined, lo_r, hi_r): (Rgba<f32>, [f32; 4], [f32; 4]) =
                            combine::pixel_with_rejections(
                                &mut ws.samples,
                                &mut ws.weights,
                                &mut ws.values,
                                combine_mode,
                                kappa_low,
                                kappa_high,
                            );
                        out_row[x0 + lx] = combined.0;
                        lo_row[x0 + lx] = lo_r;
                        hi_row[x0 + lx] = hi_r;
                    }
                    x0 += len;
                }
            },
        );
    (output, low_map, high_map)
}

/// Computes per-selected-frame radiometric adjustments for sky normalization or LinearFit.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames.
/// - `&StackOptions` - Stack configuration.
/// - `&[usize]` - Retained frame indices.
/// - `&[Offset]` - Global registration offsets.
///
/// # Returns
///
/// - `Vec<FrameAdjust>` - Linear gain and offset per selected frame.
fn build_frame_adjustments(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
    selected: &[usize],
    offsets: &[Offset],
) -> Vec<FrameAdjust> {
    let identity: FrameAdjust = FrameAdjust {
        slope: [1.0; 3],
        offset: [0.0; 3],
    };
    if selected.len() <= 1 {
        return vec![identity; selected.len()];
    }
    if options.get_combine() == Combine::LinearFit {
        let ref_frame: &Rgba32FImage = frames[0];
        let ref_offset: Offset = offsets[0];
        return selected
            .par_iter()
            .map(|&frame_idx: &usize| {
                if frame_idx == 0 {
                    return identity;
                }
                linear_fit_frame(ref_frame, ref_offset, frames[frame_idx], offsets[frame_idx])
            })
            .collect();
    }
    if options.get_sky_norm() == SkyNormalization::None {
        return vec![identity; selected.len()];
    }
    let ref_sky: [f64; 3] = estimate_sky_rgb(frames[0]);
    selected
        .par_iter()
        .map(|&frame_idx: &usize| {
            if frame_idx == 0 {
                return identity;
            }
            let sky: [f64; 3] = estimate_sky_rgb(frames[frame_idx]);
            let mut adj: FrameAdjust = identity;
            for ch in 0..3 {
                match options.get_sky_norm() {
                    SkyNormalization::None => {}
                    SkyNormalization::Additive => {
                        adj.offset[ch] = (ref_sky[ch] - sky[ch]) as f32;
                    }
                    SkyNormalization::Multiplicative => {
                        if sky[ch].abs() > f64::from(EPSILON) {
                            adj.slope[ch] = (ref_sky[ch] / sky[ch]).clamp(0.1, 10.0) as f32;
                        }
                    }
                }
            }
            adj
        })
        .collect()
}

/// Estimates per-channel sky background median using stratified visible samples.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear frame.
///
/// # Returns
///
/// - `[f64; 3]` - Per-channel sky median.
fn estimate_sky_rgb(image: &Rgba32FImage) -> [f64; 3] {
    let total: usize = image.width() as usize * image.height() as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total];
    let step: usize = (total / SKY_SAMPLES).max(1);
    let mut channels: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut idx: usize = 0;
    while idx < total {
        let p: [f32; 4] = pixels[idx];
        if p[3] > 0.5 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
            channels[0].push(f64::from(p[0]));
            channels[1].push(f64::from(p[1]));
            channels[2].push(f64::from(p[2]));
        }
        idx += step;
    }
    let mut sky: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        if !channels[ch].is_empty() {
            sky[ch] = combine::median(&mut channels[ch]);
        }
    }
    sky
}

/// Fits a per-channel linear transform `ref ≈ slope * frame + offset` via sampled regression.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference frame.
/// - `Offset` - Reference global offset.
/// - `&Rgba32FImage` - Target frame to normalize.
/// - `Offset` - Target global offset.
///
/// # Returns
///
/// - `FrameAdjust` - Fitted slope and intercept per RGB channel.
fn linear_fit_frame(
    reference: &Rgba32FImage,
    ref_offset: Offset,
    frame: &Rgba32FImage,
    frame_offset: Offset,
) -> FrameAdjust {
    let (width, height): (u32, u32) = reference.dimensions();
    let total: usize = width as usize * height as usize;
    let step: usize = (total / SKY_SAMPLES).max(1);
    let ref_field: Field = Field::new(ref_offset, Vec::new(), DEFAULT_GRID, width, height);
    let tgt_field: Field = Field::new(frame_offset, Vec::new(), DEFAULT_GRID, width, height);
    let mut pairs: [Vec<(f64, f64)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut idx: usize = 0;
    while idx < total {
        let x: u32 = (idx % width as usize) as u32;
        let y: u32 = (idx / width as usize) as u32;
        let r: [f32; 4] = mapped(reference, &ref_field, x, y, ResampleFilter::Bilinear);
        let t: [f32; 4] = mapped(frame, &tgt_field, x, y, ResampleFilter::Bilinear);
        if r[3] > 0.5 && t[3] > 0.5 {
            for ch in 0..3 {
                pairs[ch].push((f64::from(t[ch]), f64::from(r[ch])));
            }
        }
        idx += step;
    }
    let mut adj: FrameAdjust = FrameAdjust {
        slope: [1.0; 3],
        offset: [0.0; 3],
    };
    if pairs[0].len() < 4 {
        return adj;
    }
    for ch in 0..3 {
        let mut xs: Vec<f64> = pairs[ch].iter().map(|&(x, _): &(f64, f64)| x).collect();
        let mut ys: Vec<f64> = pairs[ch].iter().map(|&(_, y): &(f64, f64)| y).collect();
        let med_x: f64 = combine::median(&mut xs);
        let med_y: f64 = combine::median(&mut ys);
        for v in &mut xs {
            *v = (*v - med_x).abs();
        }
        for v in &mut ys {
            *v = (*v - med_y).abs();
        }
        let mad_x: f64 = combine::median(&mut xs) * 1.4826;
        let mad_y: f64 = combine::median(&mut ys) * 1.4826;
        let s0: f64 = if mad_x > 1.0e-6 {
            (mad_y / mad_x).clamp(0.1, 10.0)
        } else {
            1.0
        };
        let b0: f64 = med_y - s0 * med_x;
        let mut res: Vec<f64> = pairs[ch]
            .iter()
            .map(|&(x, y): &(f64, f64)| (y - (s0 * x + b0)).abs())
            .collect();
        let res_mad: f64 = combine::median(&mut res) * 1.4826;
        let limit: f64 = (3.5 * res_mad).max(1.0e-3);
        let mut sx: f64 = 0.0;
        let mut sy: f64 = 0.0;
        let mut sxx: f64 = 0.0;
        let mut sxy: f64 = 0.0;
        let mut cnt: f64 = 0.0;
        for &(xv, yv) in &pairs[ch] {
            if (yv - (s0 * xv + b0)).abs() <= limit {
                sx += xv;
                sy += yv;
                sxx += xv * xv;
                sxy += xv * yv;
                cnt += 1.0;
            }
        }
        if cnt < 4.0 {
            adj.slope[ch] = s0 as f32;
            adj.offset[ch] = b0 as f32;
            continue;
        }
        let mean_x: f64 = sx / cnt;
        let mean_y: f64 = sy / cnt;
        let var_x: f64 = sxx - cnt * mean_x * mean_x;
        let cov: f64 = sxy - cnt * mean_x * mean_y;
        let slope: f64 = if var_x > 1.0e-9 {
            (cov / var_x).clamp(0.1, 10.0)
        } else {
            1.0
        };
        let intercept: f64 = mean_y - slope * mean_x;
        adj.slope[ch] = slope as f32;
        adj.offset[ch] = intercept as f32;
    }
    adj
}

/// Registers every frame to the reference coordinate system.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames.
/// - `Registration` - Registration model.
///
/// # Returns
///
/// - `Result<Vec<Rgba32FImage>, String>` - Aligned images in input order.
pub(crate) fn align_frames(
    frames: &[&Rgba32FImage],
    mode: Registration,
) -> Result<Vec<Rgba32FImage>, String> {
    let (width, height): (u32, u32) = validate(frames)?;
    if mode != Registration::None && is_blank(frames[0]) {
        return Err(String::from(BLANK_ERROR));
    }
    let radius: usize = StackOptions::default().get_search_radius();
    let ref_model: RefModel = build_ref_model(frames[0], mode);
    Ok(frames
        .par_iter()
        .enumerate()
        .map(|(index, frame): (usize, &&Rgba32FImage)| {
            if index == 0 || mode == Registration::None {
                return (*frame).clone();
            }
            let field: Field = Field::new(
                global_offset_with_model((width, height), &ref_model, frame, radius),
                Vec::new(),
                DEFAULT_GRID,
                width,
                height,
            );
            warp(frame, &field, width, height, ResampleFilter::Bilinear)
        })
        .collect())
}

/// Warps a single frame using a global offset and chosen resample kernel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source frame.
/// - `Offset` - Global offset from reference to source coordinates.
/// - `ResampleFilter` - Resampling kernel.
///
/// # Returns
///
/// - `Rgba32FImage` - Warped image with identical dimensions.
pub(crate) fn warp_global(
    frame: &Rgba32FImage,
    offset: Offset,
    filter: ResampleFilter,
) -> Rgba32FImage {
    let (width, height): (u32, u32) = frame.dimensions();
    let field: Field = Field::new(offset, Vec::new(), DEFAULT_GRID, width, height);
    warp(frame, &field, width, height, filter)
}

/// Precomputes the reference-frame registration features once across all target frames.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference frame.
/// - `Registration` - Registration model.
///
/// # Returns
///
/// - `RefModel` - Cached reference features.
fn build_ref_model(reference: &Rgba32FImage, mode: Registration) -> RefModel {
    match mode {
        Registration::None => RefModel::None,
        Registration::Planet => RefModel::Planet(
            planet_center_and_radius(reference).map(|(x, y, _): (f32, f32, f32)| (x, y)),
        ),
        Registration::Stars => {
            let stars: Vec<Star> = detect_stars_limit(reference, STAR_LIMIT);
            let tris: Vec<StarTriangle> = build_star_triangles(&stars, TRI_MAX_STARS, TRI_KNN);
            RefModel::Stars(stars, tris)
        }
        Registration::Surface => RefModel::Surface(texture(reference)),
    }
}

/// Measure the whole-frame transform using precomputed reference features.
///
/// # Arguments
///
/// - `(u32, u32)` - Reference frame dimensions.
/// - `&RefModel` - Precomputed reference features.
/// - `&Rgba32FImage` - Frame to measure.
/// - `usize` - Surface search radius in pixels.
///
/// # Returns
///
/// - `Offset` - Reference-to-input displacement and rotation.
fn global_offset_with_model(
    dims: (u32, u32),
    ref_model: &RefModel,
    frame: &Rgba32FImage,
    radius: usize,
) -> Offset {
    match ref_model {
        RefModel::None => Offset::default(),
        RefModel::Planet(ref_center) => match (planet_center_and_radius(frame), *ref_center) {
            (Some((fx, fy, _)), Some((rx, ry))) => Offset {
                dx: fx - rx,
                dy: fy - ry,
                rotation: 0.0,
            },
            _ => Offset::default(),
        },
        RefModel::Stars(refs, ref_tris) => star_offset_with_refs(refs, ref_tris, dims, frame),
        RefModel::Surface(ref_texture) => surface_global_with_ref(ref_texture, dims, frame, radius),
    }
}

/// Validates frame count, dimensions and finite pixel values.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames.
///
/// # Returns
///
/// - `Result<(u32, u32), String>` - Validated width and height.
fn validate(frames: &[&Rgba32FImage]) -> Result<(u32, u32), String> {
    if frames.is_empty() {
        return Err(String::from(EMPTY_ERROR));
    }
    let dimensions: (u32, u32) = frames[0].dimensions();
    if dimensions.0 < 2 || dimensions.1 < 2 {
        return Err(String::from(SIZE_ERROR));
    }
    let len: usize = dimensions.0 as usize * dimensions.1 as usize * 4;
    for frame in frames {
        if frame.dimensions() != dimensions {
            return Err(String::from(DIMENSION_ERROR));
        }
        if frame.as_raw()[..len]
            .chunks(VALIDATION_BLOCK)
            .any(|block: &[f32]| {
                !block
                    .iter()
                    .fold(true, |valid: bool, value: &f32| valid & value.is_finite())
            })
        {
            return Err(String::from(FINITE_ERROR));
        }
    }
    Ok(dimensions)
}

/// Computes alpha-weighted linear Rec. 709 luma from one RGBA pixel.
///
/// # Arguments
///
/// - `Rgba<f32>` - Source pixel.
///
/// # Returns
///
/// - `f32` - Alpha-weighted luminance.
fn luma(pixel: Rgba<f32>) -> f32 {
    pixel.0[3] * (pixel.0[0] * 0.2126 + pixel.0[1] * 0.7152 + pixel.0[2] * 0.0722)
}

/// Reports whether an image has negligible luma variation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
///
/// # Returns
///
/// - `bool` - True when luminance variation is below epsilon.
fn is_blank(image: &Rgba32FImage) -> bool {
    let mut minimum: f32 = f32::INFINITY;
    let mut maximum: f32 = f32::NEG_INFINITY;
    for pixel in image.pixels() {
        let value: f32 = luma(*pixel);
        minimum = minimum.min(value);
        maximum = maximum.max(value);
        if maximum - minimum >= EPSILON {
            return false;
        }
    }
    true
}

/// Normalize detail scores once for both frame ranking and the report.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Validated input images.
/// - `&[FrameDecision]` - Eligibility decisions before ranking.
/// - `Option<&[f32]>` - Optional fixed source selection.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Relative scores, or an unusable selection error.
fn quality_scores(
    frames: &[&Rgba32FImage],
    decisions: &[FrameDecision],
    selection: Option<&[f32]>,
) -> Result<Vec<f32>, String> {
    let raw: Vec<f64> = if let Some(weights) = selection {
        let width: usize = frames[0].width() as usize;
        let length: usize = width * frames[0].height() as usize;
        let valid: bool =
            weights.len() == length && weights.iter().all(|v: &f32| (0.0..=1.0).contains(v));
        if !valid {
            return Err(SELECTION_ERROR.into());
        }
        let Some(first) = weights.iter().position(|weight: &f32| *weight > 0.0) else {
            return Err(NO_DETAIL_ERROR.into());
        };
        let last: usize = weights
            .iter()
            .rposition(|weight: &f32| *weight > 0.0)
            .unwrap_or(first);
        frames
            .par_iter()
            .zip(decisions)
            .map(|(frame, decision): (&&Rgba32FImage, &FrameDecision)| {
                if *decision == FrameDecision::Blank {
                    0.0
                } else {
                    selected_detail(frame, weights, first, last)
                }
            })
            .collect()
    } else {
        frames
            .par_iter()
            .with_min_len(2)
            .map(|frame: &&Rgba32FImage| sharpness(frame))
            .collect()
    };
    let maximum: f64 = raw.iter().copied().fold(0.0_f64, f64::max);
    if selection.is_some() && maximum == 0.0 {
        return Err(NO_DETAIL_ERROR.into());
    }
    if selection.is_none() && maximum <= f64::from(EPSILON) {
        return Ok(vec![0.0; frames.len()]);
    }
    Ok(raw
        .into_iter()
        .map(|value: f64| (value / maximum) as f32)
        .collect())
}

/// Accumulate gradients strictly inside the mask without counting mask boundaries.
///
/// # Arguments
///
/// - `&Rgba32FImage` - One validated source.
/// - `&[f32]` - Coverage in source order, shared by the sequence.
/// - `usize` - First selected source index.
/// - `usize` - Last selected source index, inclusive.
///
/// # Returns
///
/// - `f64` - Sum of weighted gradient magnitudes on the common support.
fn selected_detail(image: &Rgba32FImage, weights: &[f32], first: usize, last: usize) -> f64 {
    let width: usize = image.width() as usize;
    let mut sum: f64 = 0.0;
    for (relative, &weight) in weights[first..=last].iter().enumerate() {
        let index: usize = first + relative;
        if weight == 0.0 {
            continue;
        }
        let x: u32 = (index % width) as u32;
        let y: u32 = (index / width) as u32;
        let center: Rgba<f32> = *image.get_pixel(x, y);
        let value: f64 = brightness(center);
        let [dx, dy]: [f64; 2] = [(x + 1, y, index + 1), (x, y + 1, index + width)].map(
            |(col, row, next): (u32, u32, usize)| {
                if col >= image.width() || row >= image.height() || weights[next] == 0.0 {
                    return 0.0;
                }
                let other: Rgba<f32> = *image.get_pixel(col, row);
                let opacity: f64 = f64::from(center[3].min(other[3]).clamp(0.0, 1.0));
                (brightness(other) - value) * opacity * f64::from(weight.min(weights[next]))
            },
        );
        sum += (dx * dx + dy * dy).sqrt();
    }
    sum
}

/// Compute straight linear luminance before differencing HDR neighbors.
///
/// # Arguments
///
/// - `Rgba<f32>` - Linear source pixel.
///
/// # Returns
///
/// - `f64` - Luminance without coverage or clipping.
fn brightness(pixel: Rgba<f32>) -> f64 {
    let [r, g, b, _]: [f64; 4] = pixel.0.map(f64::from);
    r * 0.2126 + g * 0.7152 + b * 0.0722
}

/// Evaluate luma before squaring large scene-linear gradient components.
///
/// # Arguments
///
/// - `[f32; 4]` - Source pixel with straight alpha.
///
/// # Returns
///
/// - `f64` - Alpha-weighted brightness for ranking.
fn quality_luma(pixel: [f32; 4]) -> f64 {
    f64::from(pixel[3].clamp(0.0, 1.0)) * brightness(Rgba(pixel))
}

/// Measure linear gradient magnitude with a small luminance-energy term.
///
/// # Arguments
///
/// - `&Rgba32FImage` - One validated source frame.
///
/// # Returns
///
/// - `f64` - Sharpness before normalization against the rest of the sequence.
fn sharpness(image: &Rgba32FImage) -> f64 {
    let width: usize = image.width() as usize;
    let total: usize = width * image.height() as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total];
    let mut gradient: f64 = 0.0;
    let mut energy: f64 = 0.0;
    let magnitude: fn(f64, f64, f64) -> f64 = |value: f64, right: f64, below: f64| {
        let dx: f64 = right - value;
        let dy: f64 = below - value;
        (dx * dx + dy * dy).sqrt()
    };
    if total <= QUALITY_SAMPLES {
        for (y, row) in pixels.chunks_exact(width).enumerate() {
            let start: usize = ((y + 1) * width).min(total - width);
            let mut value: f64 = quality_luma(row[0]);
            for (x, &lower) in pixels[start..start + width].iter().enumerate() {
                let right: f64 = quality_luma(row[(x + 1).min(width - 1)]);
                gradient += magnitude(value, right, quality_luma(lower));
                energy += value.abs();
                value = right;
            }
        }
    } else {
        let stride: usize = total.div_ceil(QUALITY_SAMPLES);
        for (bin, start) in (0..total).step_by(stride).enumerate() {
            let area: usize = stride.min(total - start);
            let index: usize = start + (mix64(bin as u64) % area as u64) as usize;
            let right: usize = if (index + 1).is_multiple_of(width) {
                index
            } else {
                index + 1
            };
            let below: usize = if index < total - width {
                index + width
            } else {
                index
            };
            let value: f64 = quality_luma(pixels[index]);
            gradient += magnitude(
                value,
                quality_luma(pixels[right]),
                quality_luma(pixels[below]),
            ) * area as f64;
            energy += value.abs() * area as f64;
        }
    }
    gradient / total as f64 + energy / total as f64 * 0.002
}

/// Estimates a compact planetary disc centroid and scale-invariant radius.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Planetary frame.
///
/// # Returns
///
/// - `Option<(f32, f32, f32)>` - Disc center `(cx, cy)` and effective radius in pixels.
pub(crate) fn planet_center_and_radius(image: &Rgba32FImage) -> Option<(f32, f32, f32)> {
    let (width, height): (u32, u32) = image.dimensions();
    let mut minimum: f32 = f32::INFINITY;
    let mut maximum: f32 = f32::NEG_INFINITY;
    for pixel in image.pixels() {
        let value: f32 = luma(*pixel);
        minimum = minimum.min(value);
        maximum = maximum.max(value);
    }
    let span: f64 = f64::from(maximum) - f64::from(minimum);
    if !span.is_finite() || span < f64::from(EPSILON) {
        return None;
    }
    let threshold: f32 = minimum + (maximum - minimum) * 0.15;
    let mut cx: f32 = width as f32 * 0.5;
    let mut cy: f32 = height as f32 * 0.5;
    let mut radius: f32 = width.min(height) as f32 * 0.5;
    for _ in 0..4 {
        let mut weight: f64 = 0.0;
        let mut mx: f64 = 0.0;
        let mut my: f64 = 0.0;
        let aperture_sq: f32 = (radius * 1.8).powi(2);
        for y in 0..height {
            for x in 0..width {
                let dx: f32 = x as f32 + 0.5 - cx;
                let dy: f32 = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy > aperture_sq {
                    continue;
                }
                let value: f32 = luma(*image.get_pixel(x, y));
                if value >= threshold {
                    let w: f64 = (f64::from(value) - f64::from(minimum)) / span;
                    weight += w;
                    mx += w * (f64::from(x) + 0.5);
                    my += w * (f64::from(y) + 0.5);
                }
            }
        }
        if weight <= f64::from(EPSILON) {
            return None;
        }
        cx = (mx / weight) as f32;
        cy = (my / weight) as f32;
        let mut variance: f64 = 0.0;
        let mut var_weight: f64 = 0.0;
        for y in 0..height {
            for x in 0..width {
                let dx: f32 = x as f32 + 0.5 - cx;
                let dy: f32 = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy > aperture_sq {
                    continue;
                }
                let value: f32 = luma(*image.get_pixel(x, y));
                if value >= threshold {
                    let w: f64 = (f64::from(value) - f64::from(minimum)) / span;
                    let r2: f64 = f64::from(dx * dx + dy * dy);
                    variance += w * r2;
                    var_weight += w;
                }
            }
        }
        if var_weight <= f64::from(EPSILON) {
            return None;
        }
        radius = ((variance / var_weight * 2.0).sqrt() as f32).max(1.0);
    }
    Some((cx, cy, radius))
}

/// Builds a high-pass luma texture image for correlation in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear frame.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major high-pass luma texture.
fn texture(image: &Rgba32FImage) -> Vec<f32> {
    let (width, height): (u32, u32) = image.dimensions();
    let w_usize: usize = width as usize;
    let mut output: Vec<f32> = vec![0.0; w_usize * height as usize];
    output
        .par_chunks_mut(w_usize)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let y_i64: i64 = y as i64;
            for (x, slot) in row.iter_mut().enumerate() {
                let x_i64: i64 = x as i64;
                let mut mean: f32 = 0.0;
                for oy in -1_i64..=1 {
                    let sy: u32 = (y_i64 + oy).clamp(0, height as i64 - 1) as u32;
                    for ox in -1_i64..=1 {
                        let sx: u32 = (x_i64 + ox).clamp(0, width as i64 - 1) as u32;
                        mean += luma(*image.get_pixel(sx, sy));
                    }
                }
                *slot = luma(*image.get_pixel(x as u32, y as u32)) - mean / 9.0;
            }
        });
    output
}

/// Computes normalized cross-correlation at one candidate displacement.
///
/// # Arguments
///
/// - `&Patch<'_>` - Reference and target textures.
/// - `f32` - Center column.
/// - `f32` - Center row.
/// - `f32` - Horizontal shift.
/// - `f32` - Vertical shift.
/// - `i32` - Patch half-width.
/// - `i32` - Sampling stride.
///
/// # Returns
///
/// - `Option<f32>` - Normalized cross-correlation score.
fn correlate(
    patch: &Patch<'_>,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    radius: i32,
    stride: i32,
) -> Option<f32> {
    let reference: &[f32] = patch.reference;
    let target: &[f32] = patch.target;
    let width: u32 = patch.width;
    let height: u32 = patch.height;
    let w_usize: usize = width as usize;
    let w_limit: f32 = width as f32 - 1.0;
    let h_limit: f32 = height as f32 - 1.0;
    let x_base: i32 = x.floor() as i32;
    let y_base: i32 = y.floor() as i32;
    let mut sum_a: f64 = 0.0;
    let mut sum_b: f64 = 0.0;
    let mut sum_aa: f64 = 0.0;
    let mut sum_bb: f64 = 0.0;
    let mut sum_ab: f64 = 0.0;
    let mut count: usize = 0;
    let mut ry: i32 = -radius;
    while ry <= radius {
        let ry0: i32 = y_base + ry;
        let sy: f32 = y + ry as f32 + dy;
        if ry0 >= 0 && ry0 < height as i32 && sy >= 0.0 && sy < h_limit {
            let iy: usize = sy.floor() as usize;
            let ty: f32 = sy - iy as f32;
            let inv_ty: f32 = 1.0 - ty;
            let ref_row: usize = ry0 as usize * w_usize;
            let tgt_top: usize = iy * w_usize;
            let tgt_bot: usize = tgt_top + w_usize;
            let mut rx: i32 = -radius;
            while rx <= radius {
                let rx0: i32 = x_base + rx;
                let sx: f32 = x + rx as f32 + dx;
                if rx0 >= 0 && rx0 < width as i32 && sx >= 0.0 && sx < w_limit {
                    let ix: usize = sx.floor() as usize;
                    let tx: f32 = sx - ix as f32;
                    let inv_tx: f32 = 1.0 - tx;
                    let top: f32 = target[tgt_top + ix] * inv_tx + target[tgt_top + ix + 1] * tx;
                    let bot: f32 = target[tgt_bot + ix] * inv_tx + target[tgt_bot + ix + 1] * tx;
                    let a: f64 = f64::from(reference[ref_row + rx0 as usize]);
                    let b: f64 = f64::from(top * inv_ty + bot * ty);
                    sum_a += a;
                    sum_b += b;
                    sum_aa += a * a;
                    sum_bb += b * b;
                    sum_ab += a * b;
                    count += 1;
                }
                rx += stride;
            }
        }
        ry += stride;
    }
    if count < 16 {
        return None;
    }
    let inv_n: f64 = 1.0 / count as f64;
    let aa: f64 = sum_aa - sum_a * sum_a * inv_n;
    let bb: f64 = sum_bb - sum_b * sum_b * inv_n;
    let ab: f64 = sum_ab - sum_a * sum_b * inv_n;
    if aa < f64::from(EPSILON) || bb < f64::from(EPSILON) {
        return None;
    }
    Some((ab / (aa * bb).sqrt()) as f32)
}

/// Fits a parabolic subpixel extremum to three samples.
///
/// # Arguments
///
/// - `f32` - Previous sample.
/// - `f32` - Center sample.
/// - `f32` - Next sample.
///
/// # Returns
///
/// - `f32` - Bounded subpixel offset in `-1..=1`.
fn parabolic(previous: f32, current: f32, next: f32) -> f32 {
    let denominator: f32 = previous - 2.0 * current + next;
    if denominator.abs() < EPSILON {
        0.0
    } else {
        (0.5 * (previous - next) / denominator).clamp(-1.0, 1.0)
    }
}

/// Estimates global texture displacement using a precomputed reference texture.
///
/// # Arguments
///
/// - `&[f32]` - Precomputed reference texture.
/// - `(u32, u32)` - Frame dimensions.
/// - `&Rgba32FImage` - Target frame.
/// - `usize` - Search radius in pixels.
///
/// # Returns
///
/// - `Offset` - Global translation estimate.
fn surface_global_with_ref(
    ref_texture: &[f32],
    dims: (u32, u32),
    frame: &Rgba32FImage,
    search: usize,
) -> Offset {
    let (width, height): (u32, u32) = dims;
    let target: Vec<f32> = texture(frame);
    let patch: Patch<'_> = Patch {
        reference: ref_texture,
        target: &target,
        width,
        height,
    };
    let center_x: f32 = width as f32 * 0.5;
    let center_y: f32 = height as f32 * 0.5;
    let radius: i32 = (TILE_RADIUS * 2).min(width.min(height) as i32 / 4);
    let search: i32 = search.min(width.min(height) as usize / 4) as i32;
    let mut best: (f32, f32, f32) = (f32::NEG_INFINITY, 0.0, 0.0);
    let mut dy: i32 = -search;
    while dy <= search {
        let mut dx: i32 = -search;
        while dx <= search {
            let score: f32 = correlate(&patch, center_x, center_y, dx as f32, dy as f32, radius, 2)
                .unwrap_or(-1.0);
            if score > best.0 {
                best = (score, dx as f32, dy as f32);
            }
            dx += 1;
        }
        dy += 1;
    }
    if best.0 < 0.1 {
        return Offset::default();
    }
    let sx: f32 =
        correlate(&patch, center_x, center_y, best.1 - 1.0, best.2, radius, 1).unwrap_or(best.0);
    let sc: f32 =
        correlate(&patch, center_x, center_y, best.1, best.2, radius, 1).unwrap_or(best.0);
    let sr: f32 =
        correlate(&patch, center_x, center_y, best.1 + 1.0, best.2, radius, 1).unwrap_or(best.0);
    let su: f32 =
        correlate(&patch, center_x, center_y, best.1, best.2 - 1.0, radius, 1).unwrap_or(best.0);
    let sd: f32 =
        correlate(&patch, center_x, center_y, best.1, best.2 + 1.0, radius, 1).unwrap_or(best.0);
    Offset {
        dx: best.1 + parabolic(sx, sc, sr),
        dy: best.2 + parabolic(su, sc, sd),
        rotation: 0.0,
    }
}

/// Refines texture displacement over a regular image grid using a cached reference texture.
///
/// # Arguments
///
/// - `&[f32]` - Precomputed reference texture.
/// - `&Rgba32FImage` - Target frame.
/// - `Offset` - Global offset estimate.
/// - `&StackOptions` - Grid and search settings.
///
/// # Returns
///
/// - `Vec<GridPoint>` - Refined local displacement grid.
fn local_grid_with_ref(
    ref_texture: &[f32],
    frame: &Rgba32FImage,
    global: Offset,
    options: &StackOptions,
) -> Vec<GridPoint> {
    let (width, height): (u32, u32) = frame.dimensions();
    let target: Vec<f32> = texture(frame);
    let patch: Patch<'_> = Patch {
        reference: ref_texture,
        target: &target,
        width,
        height,
    };
    let size: usize = options.get_grid_size();
    let radius: i32 = TILE_RADIUS.min(width.min(height) as i32 / 8);
    let mut points: Vec<GridPoint> = Vec::with_capacity(size * size);
    for gy in 0..size {
        for gx in 0..size {
            let x: f32 = width as f32 * (gx as f32 + 0.5) / size as f32;
            let y: f32 = height as f32 * (gy as f32 + 0.5) / size as f32;
            let score: f32 =
                correlate(&patch, x, y, global.dx, global.dy, radius, 2).unwrap_or(0.0);
            points.push(GridPoint {
                x,
                y,
                dx: global.dx,
                dy: global.dy,
                confidence: score.max(0.0),
            });
        }
    }
    let full_search: i32 = options
        .get_search_radius()
        .min(width.min(height) as usize / 8) as i32;
    let max_drift: f32 = (full_search.max(1) * 2) as f32;
    for pass in 0..2 {
        let previous: Vec<GridPoint> = points
            .iter()
            .map(|point: &GridPoint| GridPoint {
                x: point.x,
                y: point.y,
                dx: point.dx,
                dy: point.dy,
                confidence: point.confidence,
            })
            .collect();
        let search: i32 = if pass == 0 {
            full_search
        } else {
            (full_search / 2).max(2).min(full_search.max(1))
        };
        for gy in 0..size {
            for gx in 0..size {
                let index: usize = gy * size + gx;
                let x: f32 = points[index].x;
                let y: f32 = points[index].y;
                let base_x: f32 = if pass == 0 {
                    global.dx
                } else {
                    previous[index].dx.round()
                };
                let base_y: f32 = if pass == 0 {
                    global.dy
                } else {
                    previous[index].dy.round()
                };
                let mut best: (f32, f32, f32) =
                    (points[index].confidence, points[index].dx, points[index].dy);
                let mut dy: i32 = -search;
                while dy <= search {
                    let mut dx: i32 = -search;
                    while dx <= search {
                        let candidate_x: f32 = (base_x + dx as f32)
                            .clamp(global.dx - max_drift, global.dx + max_drift);
                        let candidate_y: f32 = (base_y + dy as f32)
                            .clamp(global.dy - max_drift, global.dy + max_drift);
                        let value: f32 =
                            correlate(&patch, x, y, candidate_x, candidate_y, radius, 2)
                                .unwrap_or(-1.0);
                        if value > best.0 {
                            best = (value, candidate_x, candidate_y);
                        }
                        dx += 1;
                    }
                    dy += 1;
                }
                if best.0 > 0.2 {
                    let center_score: f32 =
                        correlate(&patch, x, y, best.1, best.2, radius, 1).unwrap_or(best.0);
                    let left: f32 = correlate(&patch, x, y, best.1 - 1.0, best.2, radius, 1)
                        .unwrap_or(center_score);
                    let right: f32 = correlate(&patch, x, y, best.1 + 1.0, best.2, radius, 1)
                        .unwrap_or(center_score);
                    let up: f32 = correlate(&patch, x, y, best.1, best.2 - 1.0, radius, 1)
                        .unwrap_or(center_score);
                    let down: f32 = correlate(&patch, x, y, best.1, best.2 + 1.0, radius, 1)
                        .unwrap_or(center_score);
                    best.1 += parabolic(left, center_score, right);
                    best.2 += parabolic(up, center_score, down);
                    best.0 = center_score;
                }
                let mut neighbors: Vec<f32> = Vec::new();
                for ny in gy.saturating_sub(1)..=(gy + 1).min(size - 1) {
                    for nx in gx.saturating_sub(1)..=(gx + 1).min(size - 1) {
                        neighbors.push(previous[ny * size + nx].dx);
                    }
                }
                neighbors.sort_by(f32::total_cmp);
                let median_x: f32 = neighbors[neighbors.len() / 2];
                neighbors.clear();
                for ny in gy.saturating_sub(1)..=(gy + 1).min(size - 1) {
                    for nx in gx.saturating_sub(1)..=(gx + 1).min(size - 1) {
                        neighbors.push(previous[ny * size + nx].dy);
                    }
                }
                neighbors.sort_by(f32::total_cmp);
                let median_y: f32 = neighbors[neighbors.len() / 2];
                let weight: f32 = if best.0 > 0.35 { 0.8 } else { 0.2 };
                let mut dx: f32 = best.1 * weight + median_x * (1.0 - weight);
                let mut dy: f32 = best.2 * weight + median_y * (1.0 - weight);
                if pass > 0 {
                    dx = dx * 0.7 + previous[index].dx * 0.3;
                    dy = dy * 0.7 + previous[index].dy * 0.3;
                }
                points[index] = GridPoint {
                    x,
                    y,
                    dx,
                    dy,
                    confidence: best.0.max(0.0),
                };
            }
        }
    }
    for point in &mut points {
        if point.confidence < 0.35 {
            point.dx = global.dx;
            point.dy = global.dy;
            point.confidence = 0.1;
        }
    }
    let mut xs: Vec<f32> = points.iter().map(|point: &GridPoint| point.dx).collect();
    let mut ys: Vec<f32> = points.iter().map(|point: &GridPoint| point.dy).collect();
    xs.sort_by(f32::total_cmp);
    ys.sort_by(f32::total_cmp);
    let median_x: f32 = xs[xs.len() / 2];
    let median_y: f32 = ys[ys.len() / 2];
    let consistent: bool = points.iter().all(|point: &GridPoint| {
        (point.dx - median_x).abs() < 0.25 && (point.dy - median_y).abs() < 0.25
    });
    if consistent {
        for point in &mut points {
            point.dx = global.dx;
            point.dy = global.dy;
            point.confidence = 1.0;
        }
    }
    points
}

/// Interpolates confidence weight for one grid location.
///
/// # Arguments
///
/// - `&GridPoint` - Local grid node.
///
/// # Returns
///
/// - `f32` - Clamped node confidence weight.
fn point_weight(point: &GridPoint) -> f32 {
    point.confidence.max(0.05)
}

/// Bilinearly interpolates local displacement at one image point.
///
/// # Arguments
///
/// - `&Field` - Registration field.
/// - `f32` - Pixel center X.
/// - `f32` - Pixel center Y.
///
/// # Returns
///
/// - `Offset` - Residual local displacement beyond global offset.
fn interpolate(field: &Field, x: f32, y: f32) -> Offset {
    let size: usize = field.size;
    let gx: f32 = (x / (field.grid[0].x * 2.0) - 0.5).clamp(0.0, size as f32 - 1.0);
    let gy: f32 = (y / (field.grid[0].y * 2.0) - 0.5).clamp(0.0, size as f32 - 1.0);
    let x0: usize = gx.floor() as usize;
    let y0: usize = gy.floor() as usize;
    let x1: usize = (x0 + 1).min(size - 1);
    let y1: usize = (y0 + 1).min(size - 1);
    let tx: f32 = gx - x0 as f32;
    let ty: f32 = gy - y0 as f32;
    let p00: &GridPoint = &field.grid[y0 * size + x0];
    let p10: &GridPoint = &field.grid[y0 * size + x1];
    let p01: &GridPoint = &field.grid[y1 * size + x0];
    let p11: &GridPoint = &field.grid[y1 * size + x1];
    let total: f32 = point_weight(p00) * (1.0 - tx) * (1.0 - ty)
        + point_weight(p10) * tx * (1.0 - ty)
        + point_weight(p01) * (1.0 - tx) * ty
        + point_weight(p11) * tx * ty;
    let dx: f32 = (p00.dx * point_weight(p00) * (1.0 - tx) * (1.0 - ty)
        + p10.dx * point_weight(p10) * tx * (1.0 - ty)
        + p01.dx * point_weight(p01) * (1.0 - tx) * ty
        + p11.dx * point_weight(p11) * tx * ty)
        / total;
    let dy: f32 = (p00.dy * point_weight(p00) * (1.0 - tx) * (1.0 - ty)
        + p10.dy * point_weight(p10) * tx * (1.0 - ty)
        + p01.dy * point_weight(p01) * (1.0 - tx) * ty
        + p11.dy * point_weight(p11) * tx * ty)
        / total;
    Offset {
        dx: dx - field.global.dx,
        dy: dy - field.global.dy,
        rotation: 0.0,
    }
}

/// Samples one input frame with alpha-premultiplied bilinear interpolation and transparent borders.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source frame.
/// - `f32` - Source column in index space.
/// - `f32` - Source row in index space.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight RGBA sample.
fn sample(image: &Rgba32FImage, x: f32, y: f32) -> [f32; 4] {
    let (width, height): (u32, u32) = image.dimensions();
    if !x.is_finite() || !y.is_finite() {
        return [0.0; 4];
    }
    let w_usize: usize = width as usize;
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let left: f32 = x.floor();
    let top: f32 = y.floor();
    let fx: f64 = f64::from(x) - f64::from(left);
    let fy: f64 = f64::from(y) - f64::from(top);
    if fx == 0.0
        && fy == 0.0
        && left >= 0.0
        && top >= 0.0
        && left < width as f32
        && top < height as f32
    {
        return pixels[top as usize * w_usize + left as usize];
    }
    let mut output: [f64; 4] = [0.0; 4];
    for row in 0..2 {
        let sy: f32 = top + row as f32;
        if sy < 0.0 || sy >= height as f32 {
            continue;
        }
        let iy: usize = sy as usize;
        let row_base: usize = iy * w_usize;
        let wy: f64 = if row == 0 { 1.0 - fy } else { fy };
        for column in 0..2 {
            let sx: f32 = left + column as f32;
            if sx < 0.0 || sx >= width as f32 {
                continue;
            }
            let ix: usize = sx as usize;
            let wx: f64 = if column == 0 { 1.0 - fx } else { fx };
            let pixel: [f32; 4] = pixels[row_base + ix];
            let weight: f64 = wx * wy * f64::from(pixel[3].clamp(0.0, 1.0));
            output[0] += f64::from(pixel[0]) * weight;
            output[1] += f64::from(pixel[1]) * weight;
            output[2] += f64::from(pixel[2]) * weight;
            output[3] += weight;
        }
    }
    if output[3] <= 0.0 {
        return [0.0; 4];
    }
    let inv_a: f64 = 1.0 / output[3];
    [
        (output[0] * inv_a) as f32,
        (output[1] * inv_a) as f32,
        (output[2] * inv_a) as f32,
        output[3] as f32,
    ]
}

/// Apply displacement at pixel centres and sample in zero-based index space.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source frame.
/// - `&Field` - Registering transform.
/// - `u32` - Output column.
/// - `u32` - Output row.
/// - `ResampleFilter` - Resampling kernel.
///
/// # Returns
///
/// - `[f32; 4]` - Straight RGBA at the mapped location.
fn mapped(frame: &Rgba32FImage, field: &Field, x: u32, y: u32, filter: ResampleFilter) -> [f32; 4] {
    if field.is_identity {
        return frame.get_pixel(x, y).0;
    }
    let offset: Offset = field.global;
    let mut sx: f32 = x as f32 + offset.dx;
    let mut sy: f32 = y as f32 + offset.dy;
    if field.has_rot {
        let rx: f32 = x as f32 + 0.5 - field.half_w;
        let ry: f32 = y as f32 + 0.5 - field.half_h;
        sx += field.cos_rot * rx - field.sin_rot * ry - rx;
        sy += field.sin_rot * rx + field.cos_rot * ry - ry;
    }
    if !field.grid.is_empty() {
        let local: Offset = interpolate(field, x as f32 + 0.5, y as f32 + 0.5);
        sx += local.dx;
        sy += local.dy;
    }
    if filter == ResampleFilter::Bilinear {
        sample(frame, sx, sy)
    } else {
        Resampler::sample(frame, sx, sy, filter, false)
    }
}

/// Resamples one frame into reference coordinates in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source frame.
/// - `&Field` - Registration field.
/// - `u32` - Output width.
/// - `u32` - Output height.
/// - `ResampleFilter` - Resampling kernel.
///
/// # Returns
///
/// - `Rgba32FImage` - Warped image.
fn warp(
    frame: &Rgba32FImage,
    field: &Field,
    width: u32,
    height: u32,
    filter: ResampleFilter,
) -> Rgba32FImage {
    if field.is_identity {
        return frame.clone();
    }
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let stride: usize = width as usize * 4;
    output
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            for x in 0..width as usize {
                let p: [f32; 4] = mapped(frame, field, x as u32, y as u32, filter);
                row[x * 4..x * 4 + 4].copy_from_slice(&p);
            }
        });
    output
}

/// Detects and refines local brightness maxima as star candidates in pixel-center coordinates.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source frame.
/// - `usize` - Maximum number of brightest stars retained.
///
/// # Returns
///
/// - `Vec<Star>` - Strongest detected stars sorted by descending brightness.
pub(crate) fn detect_stars_limit(image: &Rgba32FImage, limit: usize) -> Vec<Star> {
    let (width, height): (u32, u32) = image.dimensions();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let total: usize = w * h;
    let too_small: bool = w < 3 || h < 3;
    if too_small || limit == 0 {
        return Vec::new();
    }
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total];
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let mut luma_plane: Vec<f32> = vec![0.0; total];
    let (sum, sum_sq): (f64, f64) = luma_plane
        .par_chunks_mut(chunk)
        .enumerate()
        .map(|(si, out_blk): (usize, &mut [f32])| {
            let start: usize = si * chunk;
            let src_blk: &[[f32; 4]] = &pixels[start..start + out_blk.len()];
            let mut s: f64 = 0.0;
            let mut s2: f64 = 0.0;
            for i in 0..out_blk.len() {
                let p: [f32; 4] = src_blk[i];
                let ok: bool =
                    p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
                let v: f32 = if ok && p[3] > 0.0 {
                    p[3] * (p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722)
                } else {
                    0.0
                };
                out_blk[i] = v;
                let vf: f64 = f64::from(v);
                s += vf;
                s2 += vf * vf;
            }
            (s, s2)
        })
        .reduce(
            || (0.0_f64, 0.0_f64),
            |a: (f64, f64), b: (f64, f64)| (a.0 + b.0, a.1 + b.1),
        );
    let total_f64: f64 = total as f64;
    let mean_f64: f64 = sum / total_f64;
    let variance: f64 = (sum_sq / total_f64 - mean_f64 * mean_f64).max(0.0);
    let mean: f32 = mean_f64 as f32;
    let threshold: f32 = (mean_f64 + 5.0 * variance.sqrt()) as f32;
    if !threshold.is_finite() {
        return Vec::new();
    }
    let y_start: usize = 1;
    let y_end: usize = h - 1;
    let scan_rows: usize = y_end - y_start;
    let row_strip: usize = (scan_rows / 16).clamp(8, 64);
    let strip_count: usize = scan_rows.div_ceil(row_strip);
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let mut stars: Vec<Star> = (0..strip_count)
        .into_par_iter()
        .map(|si: usize| {
            let mut local_stars: Vec<Star> = Vec::new();
            let r0: usize = y_start + si * row_strip;
            let r1: usize = (r0 + row_strip).min(y_end);
            let x_limit: usize = w - 1;
            for y in r0..r1 {
                let row_base: usize = y * w;
                let row: &[f32] = &luma_plane[row_base..row_base + w];
                let mut x: usize = 1;
                while x + 4 <= x_limit {
                    let hit_a: bool = row[x] >= threshold || row[x + 1] >= threshold;
                    let hit_b: bool = row[x + 2] >= threshold || row[x + 3] >= threshold;
                    if !hit_a && !hit_b {
                        x += 4;
                        continue;
                    }
                    let end_x: usize = x + 4;
                    while x < end_x {
                        if row[x] >= threshold
                            && let Some(star) =
                                try_star_peak(&luma_plane, (w, h_i32, w_i32), (x, y), mean)
                        {
                            local_stars.push(star);
                        }
                        x += 1;
                    }
                }
                while x < x_limit {
                    if row[x] >= threshold
                        && let Some(star) =
                            try_star_peak(&luma_plane, (w, h_i32, w_i32), (x, y), mean)
                    {
                        local_stars.push(star);
                    }
                    x += 1;
                }
            }
            local_stars
        })
        .reduce(Vec::new, |mut acc: Vec<Star>, mut part: Vec<Star>| {
            acc.append(&mut part);
            acc
        });
    stars.sort_by(|a: &Star, b: &Star| {
        b.brightness
            .total_cmp(&a.brightness)
            .then_with(|| a.y.total_cmp(&b.y))
            .then_with(|| a.x.total_cmp(&b.x))
    });
    stars.truncate(limit);
    stars
}

/// Verifies a 5x5 local peak at `(x, y)` and returns its zero-alloc sky-subtracted flux centroid.
///
/// # Arguments
///
/// - `&[f32]` - Dense luminance plane.
/// - `(usize, i32, i32)` - Tuple `(width, height_i32, width_i32)`.
/// - `(usize, usize)` - Candidate pixel `(x, y)`.
/// - `f32` - Global mean background luminance.
///
/// # Returns
///
/// - `Option<Star>` - Measured subpixel star centroid if `(x, y)` is a strict 5x5 peak.
fn try_star_peak(
    luma_plane: &[f32],
    dims: (usize, i32, i32),
    pos: (usize, usize),
    mean: f32,
) -> Option<Star> {
    let (w, h_i32, w_i32): (usize, i32, i32) = dims;
    let (x, y): (usize, usize) = pos;
    let idx: usize = y * w + x;
    let value: f32 = luma_plane[idx];
    let horiz_fail: bool = value <= luma_plane[idx - 1] || value < luma_plane[idx + 1];
    let vert_fail: bool = value <= luma_plane[idx - w] || value < luma_plane[idx + w];
    if horiz_fail || vert_fail {
        return None;
    }
    let y0: i32 = (y as i32 - 2).max(0);
    let y1: i32 = (y as i32 + 2).min(h_i32 - 1);
    let x0: i32 = (x as i32 - 2).max(0);
    let x1: i32 = (x as i32 + 2).min(w_i32 - 1);
    for py in y0..=y1 {
        let pbase: usize = py as usize * w;
        for px in x0..=x1 {
            let pidx: usize = pbase + px as usize;
            if pidx == idx {
                continue;
            }
            let neighbor: f32 = luma_plane[pidx];
            if neighbor > value || (neighbor == value && pidx < idx) {
                return None;
            }
        }
    }
    let mut sx: f32 = 0.0;
    let mut sy: f32 = 0.0;
    let mut weight: f32 = 0.0;
    for py in y0..=y1 {
        let pbase: usize = py as usize * w;
        for px in x0..=x1 {
            let val: f32 = (luma_plane[pbase + px as usize] - mean).max(0.0);
            sx += val * (px as f32 + 0.5);
            sy += val * (py as f32 + 0.5);
            weight += val;
        }
    }
    if weight > EPSILON {
        Some(Star {
            x: sx / weight,
            y: sy / weight,
            brightness: value - mean,
        })
    } else {
        None
    }
}

/// Builds translation- and rotation-invariant k-nearest-neighbor triangles sorted by max side.
///
/// # Arguments
///
/// - `&[Star]` - Detected stars sorted by descending brightness.
/// - `usize` - Maximum number of brightest stars to form triangles from.
/// - `usize` - Number of nearest neighbors per star.
///
/// # Returns
///
/// - `Vec<StarTriangle>` - Canonically ordered invariant triangles sorted by `d_max`.
pub(crate) fn build_star_triangles(
    stars: &[Star],
    max_stars: usize,
    knn: usize,
) -> Vec<StarTriangle> {
    let n: usize = stars.len().min(max_stars);
    if n < 3 {
        return Vec::new();
    }
    let mut seen: HashMap<(usize, usize, usize), ()> = HashMap::new();
    let mut tris: Vec<StarTriangle> = Vec::new();
    let mut neighbors: Vec<(f32, usize)> = Vec::with_capacity(n);
    for i in 0..n {
        neighbors.clear();
        let si: Star = stars[i];
        for (j, sj) in stars.iter().enumerate().take(n) {
            if j == i {
                continue;
            }
            let dx: f32 = sj.x - si.x;
            let dy: f32 = sj.y - si.y;
            let d2: f32 = dx * dx + dy * dy;
            if d2 >= 16.0 {
                neighbors.push((d2, j));
            }
        }
        neighbors.sort_by(|a: &(f32, usize), b: &(f32, usize)| a.0.total_cmp(&b.0));
        let k: usize = neighbors.len().min(knn);
        for a in 0..k {
            for b in (a + 1)..k {
                let mut triple: [usize; 3] = [i, neighbors[a].1, neighbors[b].1];
                triple.sort_unstable();
                let key: (usize, usize, usize) = (triple[0], triple[1], triple[2]);
                if seen.insert(key, ()).is_some() {
                    continue;
                }
                if let Some(tri) = canonical_triangle(stars, triple[0], triple[1], triple[2]) {
                    tris.push(tri);
                }
            }
        }
    }
    tris.sort_by(|a: &StarTriangle, b: &StarTriangle| a.d_max.total_cmp(&b.d_max));
    tris
}

/// Orders triangle vertices canonically by opposite side length and computes invariants.
///
/// # Arguments
///
/// - `&[Star]` - Star array.
/// - `usize` - First star index.
/// - `usize` - Second star index.
/// - `usize` - Third star index.
///
/// # Returns
///
/// - `Option<StarTriangle>` - Canonical triangle, or `None` if nearly collinear.
fn canonical_triangle(stars: &[Star], a: usize, b: usize, c: usize) -> Option<StarTriangle> {
    let sa: Star = stars[a];
    let sb: Star = stars[b];
    let sc: Star = stars[c];
    let dab: f32 = (sb.x - sa.x).hypot(sb.y - sa.y);
    let dac: f32 = (sc.x - sa.x).hypot(sc.y - sa.y);
    let dbc: f32 = (sc.x - sb.x).hypot(sc.y - sb.y);
    let mut opp: [(f32, usize); 3] = [(dbc, a), (dac, b), (dab, c)];
    opp.sort_by(|l: &(f32, usize), r: &(f32, usize)| r.0.total_cmp(&l.0));
    let d_max: f32 = opp[0].0;
    let d_mid: f32 = opp[1].0;
    let d_min: f32 = opp[2].0;
    if d_max < 4.0 {
        return None;
    }
    let i0: usize = opp[0].1;
    let i1: usize = opp[1].1;
    let i2: usize = opp[2].1;
    let v0: Star = stars[i0];
    let v1: Star = stars[i1];
    let v2: Star = stars[i2];
    let cross: f32 = (v1.x - v0.x) * (v2.y - v0.y) - (v1.y - v0.y) * (v2.x - v0.x);
    if cross.abs() / (d_max * d_max) < TRI_MIN_AREA_RATIO {
        return None;
    }
    Some(StarTriangle {
        i0,
        i1,
        i2,
        d_max,
        r1: d_mid / d_max,
        r2: d_min / d_max,
        winding: cross > 0.0,
    })
}

/// Computes the exact 2D rigid transform mapping three reference stars to three target stars.
///
/// # Arguments
///
/// - `[Star; 3]` - Reference triangle vertices.
/// - `[Star; 3]` - Matched target triangle vertices.
/// - `f32` - Rotation pivot X.
/// - `f32` - Rotation pivot Y.
///
/// # Returns
///
/// - `Option<Offset>` - Rigid transform `(dx, dy, rotation)` around `(cx, cy)`.
fn rigid_from_triangle(r: [Star; 3], t: [Star; 3], cx: f32, cy: f32) -> Option<Offset> {
    let rcx: f32 = (r[0].x + r[1].x + r[2].x) / 3.0;
    let rcy: f32 = (r[0].y + r[1].y + r[2].y) / 3.0;
    let tcx: f32 = (t[0].x + t[1].x + t[2].x) / 3.0;
    let tcy: f32 = (t[0].y + t[1].y + t[2].y) / 3.0;
    let mut cos_sum: f32 = 0.0;
    let mut sin_sum: f32 = 0.0;
    for k in 0..3 {
        let rx: f32 = r[k].x - rcx;
        let ry: f32 = r[k].y - rcy;
        let tx: f32 = t[k].x - tcx;
        let ty: f32 = t[k].y - tcy;
        cos_sum += rx * tx + ry * ty;
        sin_sum += rx * ty - ry * tx;
    }
    if cos_sum.hypot(sin_sum) < EPSILON {
        return None;
    }
    let rotation: f32 = sin_sum.atan2(cos_sum);
    let (sin, cos): (f32, f32) = rotation.sin_cos();
    let rx: f32 = rcx - cx;
    let ry: f32 = rcy - cy;
    Some(Offset {
        dx: tcx - (cx + cos * rx - sin * ry),
        dy: tcy - (cy + sin * rx + cos * ry),
        rotation,
    })
}

/// Matches two star sets using sorted triangle geometric hashing and spatial grid verification.
///
/// # Arguments
///
/// - `&[Star]` - Reference stars.
/// - `&[StarTriangle]` - Precomputed reference triangles.
/// - `&[Star]` - Target stars.
/// - `(f32, f32)` - Rotation pivot `(cx, cy)`.
/// - `(usize, usize)` - `(min_matches, max_score_stars)` thresholds.
/// - `(usize, usize)` - Target triangle `(max_stars, knn)` limits.
///
/// # Returns
///
/// - `Option<(Offset, usize)>` - Refined rigid transform and final matched inlier count.
pub(crate) fn match_star_sets(
    refs: &[Star],
    ref_tris: &[StarTriangle],
    targets: &[Star],
    pivot: (f32, f32),
    limits: (usize, usize),
    tri_cfg: (usize, usize),
) -> Option<(Offset, usize)> {
    let (cx, cy): (f32, f32) = pivot;
    let (min_matches, max_score_stars): (usize, usize) = limits;
    let (target_tri_stars, target_tri_knn): (usize, usize) = tri_cfg;
    if refs.len() < min_matches || targets.len() < min_matches {
        return None;
    }
    let grid: StarGrid = StarGrid::build(targets);
    let target_tris: Vec<StarTriangle> =
        build_star_triangles(targets, target_tri_stars, target_tri_knn);
    let mut used_stamp: Vec<u32> = vec![0; targets.len()];
    let mut stamp: u32 = 0;
    let score_limit: usize = refs.len().min(max_score_stars);
    let early_stop: usize = ((score_limit * 4) / 5).max(12).min(score_limit);
    let mut best_score: usize = 0;
    let mut best: Offset = Offset::default();
    let dist_tol: f32 = MATCH_RADIUS * 2.5;
    for rt in ref_tris {
        let lo_dist: f32 = (rt.d_max - dist_tol).max(0.0);
        let hi_dist: f32 = rt.d_max + dist_tol;
        let start: usize = target_tris.partition_point(|t: &StarTriangle| t.d_max < lo_dist);
        let r_verts: [Star; 3] = [refs[rt.i0], refs[rt.i1], refs[rt.i2]];
        let near_iso: bool = (1.0 - rt.r1) < 0.06 || (rt.r1 - rt.r2) < 0.06;
        for tt in &target_tris[start..] {
            if tt.d_max > hi_dist {
                break;
            }
            if tt.winding != rt.winding
                || (tt.r1 - rt.r1).abs() > TRI_RATIO_TOL
                || (tt.r2 - rt.r2).abs() > TRI_RATIO_TOL
            {
                continue;
            }
            let t_base: [Star; 3] = [targets[tt.i0], targets[tt.i1], targets[tt.i2]];
            let perm_count: usize = if near_iso { 3 } else { 1 };
            for perm in 0..perm_count {
                let t_verts: [Star; 3] = match perm {
                    0 => t_base,
                    1 => [t_base[1], t_base[2], t_base[0]],
                    _ => [t_base[2], t_base[0], t_base[1]],
                };
                if let Some(candidate) = rigid_from_triangle(r_verts, t_verts, cx, cy) {
                    let score: usize = match_score_grid(
                        &refs[..score_limit],
                        targets,
                        &grid,
                        candidate,
                        (cx, cy),
                        &mut used_stamp,
                        &mut stamp,
                    );
                    if score > best_score {
                        best_score = score;
                        best = candidate;
                    }
                }
            }
        }
        if best_score >= early_stop && best_score >= min_matches {
            break;
        }
    }
    if best_score < min_matches {
        let fallback: Option<(Offset, usize)> = match_pairs_sorted(
            refs,
            targets,
            &grid,
            (cx, cy),
            score_limit,
            &mut used_stamp,
            &mut stamp,
        );
        if let Some((cand, score)) = fallback
            && score > best_score
        {
            best = cand;
            best_score = score;
        }
    }
    if best_score < min_matches {
        return None;
    }
    let mut final_inliers: usize = best_score;
    for _ in 0..3 {
        match refine_stars_grid(refs, targets, &grid, best, cx, cy, min_matches) {
            Some((value, count)) => {
                best = value;
                final_inliers = count;
            }
            None => break,
        }
    }
    if final_inliers < min_matches {
        return None;
    }
    Some((best, final_inliers))
}

/// Distance-sorted pair fallback for degenerate or tiny collinear star sets.
///
/// # Arguments
///
/// - `&[Star]` - Reference stars.
/// - `&[Star]` - Target stars.
/// - `&StarGrid` - Spatial index over target stars.
/// - `(f32, f32)` - Rotation pivot `(cx, cy)`.
/// - `usize` - Number of reference stars to score.
/// - `&mut [u32]` - Reusable usage stamp buffer.
/// - `&mut u32` - Monotonic stamp counter.
///
/// # Returns
///
/// - `Option<(Offset, usize)>` - Best candidate rigid transform and inlier count.
fn match_pairs_sorted(
    refs: &[Star],
    targets: &[Star],
    grid: &StarGrid,
    pivot: (f32, f32),
    score_limit: usize,
    used_stamp: &mut [u32],
    stamp: &mut u32,
) -> Option<(Offset, usize)> {
    let (cx, cy): (f32, f32) = pivot;
    let t_cap: usize = targets.len().min(32);
    let r_cap: usize = refs.len().min(20);
    let mut target_pairs: Vec<StarPair> = Vec::with_capacity(t_cap * t_cap);
    for a in 0..t_cap {
        for b in 0..t_cap {
            if a == b {
                continue;
            }
            let dx: f32 = targets[b].x - targets[a].x;
            let dy: f32 = targets[b].y - targets[a].y;
            let dist: f32 = dx.hypot(dy);
            if dist < 4.0 {
                continue;
            }
            let denom: f32 = (targets[a].brightness + targets[b].brightness).max(EPSILON);
            target_pairs.push(StarPair {
                dist,
                ratio: targets[a].brightness / denom,
                a,
                dx,
                dy,
            });
        }
    }
    target_pairs.sort_by(|l: &StarPair, r: &StarPair| l.dist.total_cmp(&r.dist));
    let tol: f32 = MATCH_RADIUS * 2.0;
    let mut best_score: usize = 0;
    let mut best: Offset = Offset::default();
    for i in 0..r_cap {
        for j in (i + 1)..r_cap {
            let rdx: f32 = refs[j].x - refs[i].x;
            let rdy: f32 = refs[j].y - refs[i].y;
            let ref_dist: f32 = rdx.hypot(rdy);
            if ref_dist < 4.0 {
                continue;
            }
            let ref_ratio: f32 =
                refs[i].brightness / (refs[i].brightness + refs[j].brightness).max(EPSILON);
            let lo: f32 = (ref_dist - tol).max(0.0);
            let hi: f32 = ref_dist + tol;
            let start: usize = target_pairs.partition_point(|p: &StarPair| p.dist < lo);
            for tp in &target_pairs[start..] {
                if tp.dist > hi {
                    break;
                }
                if (tp.ratio - ref_ratio).abs() > 0.12 {
                    continue;
                }
                let cross: f32 = rdx * tp.dy - rdy * tp.dx;
                let dot: f32 = rdx * tp.dx + rdy * tp.dy;
                let rotation: f32 = cross.atan2(dot);
                let (sin, cos): (f32, f32) = rotation.sin_cos();
                let rx: f32 = refs[i].x - cx;
                let ry: f32 = refs[i].y - cy;
                let dx: f32 = targets[tp.a].x - (cx + cos * rx - sin * ry);
                let dy: f32 = targets[tp.a].y - (cy + sin * rx + cos * ry);
                let candidate: Offset = Offset { dx, dy, rotation };
                let score: usize = match_score_grid(
                    &refs[..score_limit],
                    targets,
                    grid,
                    candidate,
                    (cx, cy),
                    used_stamp,
                    stamp,
                );
                if score > best_score {
                    best_score = score;
                    best = candidate;
                }
            }
        }
    }
    if best_score >= 3 {
        Some((best, best_score))
    } else {
        None
    }
}

/// Matches invariant star descriptors across full 360-degree rotations and refines a rigid transform.
///
/// # Arguments
///
/// - `&[Star]` - Precomputed reference stars.
/// - `&[StarTriangle]` - Precomputed reference triangles.
/// - `(u32, u32)` - Frame dimensions.
/// - `&Rgba32FImage` - Target frame.
///
/// # Returns
///
/// - `Offset` - Refined translation and full-circle rotation.
fn star_offset_with_refs(
    refs: &[Star],
    ref_tris: &[StarTriangle],
    dims: (u32, u32),
    frame: &Rgba32FImage,
) -> Offset {
    let targets: Vec<Star> = detect_stars_limit(frame, STAR_LIMIT);
    let (width, height): (u32, u32) = dims;
    let cx: f32 = width as f32 * 0.5;
    let cy: f32 = height as f32 * 0.5;
    match match_star_sets(
        refs,
        ref_tris,
        &targets,
        (cx, cy),
        (3, 32),
        (TRI_MAX_STARS, TRI_KNN),
    ) {
        Some((offset, _)) => offset,
        None => Offset::default(),
    }
}

/// Scores candidate star correspondences in O(1) per star using a spatial grid and stamp buffer.
///
/// # Arguments
///
/// - `&[Star]` - Reference stars to test.
/// - `&[Star]` - Target stars.
/// - `&StarGrid` - Spatial index over target stars.
/// - `Offset` - Candidate rigid transform.
/// - `(f32, f32)` - Rotation pivot `(cx, cy)`.
/// - `&mut [u32]` - Reusable target usage stamp array.
/// - `&mut u32` - Monotonic stamp token incremented per evaluation.
///
/// # Returns
///
/// - `usize` - Matched star count.
fn match_score_grid(
    reference: &[Star],
    target: &[Star],
    grid: &StarGrid,
    offset: Offset,
    pivot: (f32, f32),
    used_stamp: &mut [u32],
    stamp: &mut u32,
) -> usize {
    let (cx, cy): (f32, f32) = pivot;
    *stamp = stamp.wrapping_add(1);
    if *stamp == 0 {
        used_stamp.fill(0);
        *stamp = 1;
    }
    let active: u32 = *stamp;
    let (sin, cos): (f32, f32) = offset.rotation.sin_cos();
    let mut score: usize = 0;
    for star in reference {
        let rx: f32 = star.x - cx;
        let ry: f32 = star.y - cy;
        let x: f32 = cx + cos * rx - sin * ry + offset.dx;
        let y: f32 = cy + sin * rx + cos * ry + offset.dy;
        if let Some(idx) = grid.nearest_unused(target, x, y, used_stamp, active) {
            used_stamp[idx] = active;
            score += 1;
        }
    }
    score
}

/// Refines matched stars with weighted rigid least squares using spatial grid lookup.
///
/// # Arguments
///
/// - `&[Star]` - Reference stars.
/// - `&[Star]` - Target stars.
/// - `&StarGrid` - Spatial index over target stars.
/// - `Offset` - Prior rigid transform.
/// - `f32` - Pivot column.
/// - `f32` - Pivot row.
/// - `usize` - Minimum required matched inliers.
///
/// # Returns
///
/// - `Option<(Offset, usize)>` - Refined rigid transform and matched inlier count.
fn refine_stars_grid(
    reference: &[Star],
    target: &[Star],
    grid: &StarGrid,
    offset: Offset,
    cx: f32,
    cy: f32,
    min_matches: usize,
) -> Option<(Offset, usize)> {
    let (sin, cos): (f32, f32) = offset.rotation.sin_cos();
    let mut pairs: Vec<(Star, Star)> = Vec::with_capacity(reference.len().min(64));
    for star in reference {
        let rx: f32 = star.x - cx;
        let ry: f32 = star.y - cy;
        let x: f32 = cx + cos * rx - sin * ry + offset.dx;
        let y: f32 = cy + sin * rx + cos * ry + offset.dy;
        if let Some(idx) = grid.nearest(target, x, y) {
            pairs.push((*star, target[idx]));
        }
    }
    if pairs.len() < min_matches {
        return None;
    }
    let total_weight: f64 = pairs
        .iter()
        .map(|(a, _): &(Star, Star)| f64::from(a.brightness.max(EPSILON)).sqrt())
        .sum();
    if total_weight <= f64::from(EPSILON) {
        return None;
    }
    let mut reference_center: [f64; 2] = [0.0; 2];
    let mut target_center: [f64; 2] = [0.0; 2];
    for (a, b) in &pairs {
        let weight: f64 = f64::from(a.brightness.max(EPSILON)).sqrt() / total_weight;
        reference_center[0] += weight * f64::from(a.x);
        reference_center[1] += weight * f64::from(a.y);
        target_center[0] += weight * f64::from(b.x);
        target_center[1] += weight * f64::from(b.y);
    }
    let mut cosine: f64 = 0.0;
    let mut sine: f64 = 0.0;
    let mut radius: f64 = 0.0;
    for (a, b) in &pairs {
        let weight: f64 = f64::from(a.brightness.max(EPSILON)).sqrt();
        let rx: f64 = f64::from(a.x) - reference_center[0];
        let ry: f64 = f64::from(a.y) - reference_center[1];
        let tx: f64 = f64::from(b.x) - target_center[0];
        let ty: f64 = f64::from(b.y) - target_center[1];
        cosine += weight * (rx * tx + ry * ty);
        sine += weight * (rx * ty - ry * tx);
        radius += weight * (rx * rx + ry * ry);
    }
    if radius.abs() < f64::from(EPSILON) {
        return None;
    }
    let rotation: f64 = sine.atan2(cosine);
    let (sin_r, cos_r): (f64, f64) = rotation.sin_cos();
    let rx: f64 = reference_center[0] - f64::from(cx);
    let ry: f64 = reference_center[1] - f64::from(cy);
    Some((
        Offset {
            dx: (target_center[0] - (f64::from(cx) + cos_r * rx - sin_r * ry)) as f32,
            dy: (target_center[1] - (f64::from(cy) + sin_r * rx + cos_r * ry)) as f32,
            rotation: rotation as f32,
        },
        pairs.len(),
    ))
}
