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
    if options.get_combine() == Combine::Mean
        && options.get_registration() == Registration::None
        && no_norm
    {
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
    let refs: Vec<(&Rgba32FImage, Field, FrameAdjust, f64)> = selected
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
            (
                frames[index],
                Field {
                    global,
                    grid,
                    size: options.get_grid_size(),
                },
                sky_adjust[sel_idx],
                f64::from(quality[index]).max(0.05),
            )
        })
        .collect();
    let stride: usize = width as usize * 4;
    let filter: ResampleFilter = options.get_resample();
    let kappa_low: f64 = f64::from(options.get_kappa_low());
    let kappa_high: f64 = f64::from(options.get_kappa_high());
    let combine_mode: Combine = options.get_combine();
    output
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let mut samples: Vec<[f32; 4]> = Vec::with_capacity(refs.len());
            let mut weights: Vec<f64> = Vec::with_capacity(refs.len());
            let mut values: Vec<f64> = if matches!(combine_mode, Combine::Mean | Combine::Trail) {
                Vec::new()
            } else {
                Vec::with_capacity(refs.len())
            };
            for x in 0..width as usize {
                samples.clear();
                weights.clear();
                for (frame, field, adj, q_weight) in &refs {
                    let mut p: [f32; 4] = mapped(frame, field, x as u32, y as u32, filter);
                    if p[3] > 0.0 {
                        for ch in 0..3 {
                            p[ch] = p[ch] * adj.slope[ch] + adj.offset[ch];
                        }
                    }
                    samples.push(p);
                    weights.push(*q_weight);
                }
                let pixel: Rgba<f32> = combine::pixel(
                    &mut samples,
                    &mut weights,
                    &mut values,
                    combine_mode,
                    kappa_low,
                    kappa_high,
                );
                row[x * 4..x * 4 + 4].copy_from_slice(&pixel.0);
            }
        });
    output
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
    let ref_field: Field = Field {
        global: ref_offset,
        grid: Vec::new(),
        size: DEFAULT_GRID,
    };
    let tgt_field: Field = Field {
        global: frame_offset,
        grid: Vec::new(),
        size: DEFAULT_GRID,
    };
    let mut sx: [f64; 3] = [0.0; 3];
    let mut sy: [f64; 3] = [0.0; 3];
    let mut sxx: [f64; 3] = [0.0; 3];
    let mut sxy: [f64; 3] = [0.0; 3];
    let mut count: f64 = 0.0;
    let mut idx: usize = 0;
    while idx < total {
        let x: u32 = (idx % width as usize) as u32;
        let y: u32 = (idx / width as usize) as u32;
        let r: [f32; 4] = mapped(reference, &ref_field, x, y, ResampleFilter::Bilinear);
        let t: [f32; 4] = mapped(frame, &tgt_field, x, y, ResampleFilter::Bilinear);
        if r[3] > 0.5 && t[3] > 0.5 {
            count += 1.0;
            for ch in 0..3 {
                let xv: f64 = f64::from(t[ch]);
                let yv: f64 = f64::from(r[ch]);
                sx[ch] += xv;
                sy[ch] += yv;
                sxx[ch] += xv * xv;
                sxy[ch] += xv * yv;
            }
        }
        idx += step;
    }
    let mut adj: FrameAdjust = FrameAdjust {
        slope: [1.0; 3],
        offset: [0.0; 3],
    };
    if count < 4.0 {
        return adj;
    }
    for ch in 0..3 {
        let mean_x: f64 = sx[ch] / count;
        let mean_y: f64 = sy[ch] / count;
        let var_x: f64 = sxx[ch] - count * mean_x * mean_x;
        let cov: f64 = sxy[ch] - count * mean_x * mean_y;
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
            let field: Field = Field {
                global: global_offset_with_model((width, height), &ref_model, frame, radius),
                grid: Vec::new(),
                size: DEFAULT_GRID,
            };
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
    let field: Field = Field {
        global: offset,
        grid: Vec::new(),
        size: DEFAULT_GRID,
    };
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
        Registration::Stars => RefModel::Stars(detect_stars(reference)),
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
        RefModel::Stars(refs) => star_offset_with_refs(refs, dims, frame),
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
    let mut values: Vec<(f32, f32)> =
        Vec::with_capacity(((radius * 2 / stride + 1).pow(2)) as usize);
    let mut ry: i32 = -radius;
    while ry <= radius {
        let mut rx: i32 = -radius;
        while rx <= radius {
            let sx: f32 = x + rx as f32 + dx;
            let sy: f32 = y + ry as f32 + dy;
            if sx >= 0.0 && sy >= 0.0 && sx < width as f32 - 1.0 && sy < height as f32 - 1.0 {
                let ix: u32 = sx.floor() as u32;
                let iy: u32 = sy.floor() as u32;
                let tx: f32 = sx.fract();
                let ty: f32 = sy.fract();
                let index: usize = (iy * width + ix) as usize;
                let top: f32 = target[index] * (1.0 - tx) + target[index + 1] * tx;
                let bottom: f32 = target[index + width as usize] * (1.0 - tx)
                    + target[index + width as usize + 1] * tx;
                let rx0: i32 = x.floor() as i32 + rx;
                let ry0: i32 = y.floor() as i32 + ry;
                if rx0 >= 0 && ry0 >= 0 && rx0 < width as i32 && ry0 < height as i32 {
                    values.push((
                        reference[(ry0 * width as i32 + rx0) as usize],
                        top * (1.0 - ty) + bottom * ty,
                    ));
                }
            }
            rx += stride;
        }
        ry += stride;
    }
    if values.len() < 16 {
        return None;
    }
    let count: f32 = values.len() as f32;
    let mean_a: f32 = values.iter().map(|pair: &(f32, f32)| pair.0).sum::<f32>() / count;
    let mean_b: f32 = values.iter().map(|pair: &(f32, f32)| pair.1).sum::<f32>() / count;
    let mut aa: f32 = 0.0;
    let mut bb: f32 = 0.0;
    let mut ab: f32 = 0.0;
    for (a, b) in values {
        let da: f32 = a - mean_a;
        let db: f32 = b - mean_b;
        aa += da * da;
        bb += db * db;
        ab += da * db;
    }
    if aa < EPSILON || bb < EPSILON {
        return None;
    }
    Some(ab / (aa * bb).sqrt())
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
        return image.get_pixel(left as u32, top as u32).0;
    }
    let mut output: [f64; 4] = [0.0; 4];
    for row in 0..2 {
        let sy: f32 = top + row as f32;
        if sy < 0.0 || sy >= height as f32 {
            continue;
        }
        let iy: u32 = sy as u32;
        let wy: f64 = if row == 0 { 1.0 - fy } else { fy };
        for column in 0..2 {
            let sx: f32 = left + column as f32;
            if sx < 0.0 || sx >= width as f32 {
                continue;
            }
            let ix: u32 = sx as u32;
            let wx: f64 = if column == 0 { 1.0 - fx } else { fx };
            let pixel: Rgba<f32> = *image.get_pixel(ix, iy);
            let weight: f64 = wx * wy * f64::from(pixel.0[3].clamp(0.0, 1.0));
            for channel in 0..3 {
                output[channel] += f64::from(pixel.0[channel]) * weight;
            }
            output[3] += weight;
        }
    }
    if output[3] <= 0.0 {
        return [0.0; 4];
    }
    [
        (output[0] / output[3]) as f32,
        (output[1] / output[3]) as f32,
        (output[2] / output[3]) as f32,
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
    let offset: Offset = field.global;
    if offset == Offset::default() && field.grid.is_empty() {
        return frame.get_pixel(x, y).0;
    }
    let mut sx: f32 = x as f32 + offset.dx;
    let mut sy: f32 = y as f32 + offset.dy;
    if offset.rotation.abs() > EPSILON {
        let rx: f32 = x as f32 + 0.5 - frame.width() as f32 * 0.5;
        let ry: f32 = y as f32 + 0.5 - frame.height() as f32 * 0.5;
        let (sin, cos): (f32, f32) = offset.rotation.sin_cos();
        sx += cos * rx - sin * ry - rx;
        sy += sin * rx + cos * ry - ry;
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
    if field.global == Offset::default() && field.grid.is_empty() {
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
///
/// # Returns
///
/// - `Vec<Star>` - Strongest detected stars sorted by brightness.
fn detect_stars(image: &Rgba32FImage) -> Vec<Star> {
    let (width, height): (u32, u32) = image.dimensions();
    let total: f32 = (width * height) as f32;
    let mut mean: f32 = 0.0;
    for pixel in image.pixels() {
        mean += luma(*pixel);
    }
    mean /= total;
    let mut variance: f32 = 0.0;
    for pixel in image.pixels() {
        variance += (luma(*pixel) - mean).powi(2);
    }
    let threshold: f32 = mean + 5.0 * (variance / total).sqrt();
    let mut stars: Vec<Star> = (1..height.saturating_sub(1))
        .into_par_iter()
        .flat_map(|y: u32| {
            let mut row_stars: Vec<Star> = Vec::new();
            for x in 1..width.saturating_sub(1) {
                let value: f32 = luma(*image.get_pixel(x, y));
                if value < threshold {
                    continue;
                }
                let mut maximum: bool = true;
                for oy in -2_i32..=2 {
                    for ox in -2_i32..=2 {
                        if ox == 0 && oy == 0 {
                            continue;
                        }
                        let px: i32 = x as i32 + ox;
                        let py: i32 = y as i32 + oy;
                        if px >= 0 && py >= 0 && px < width as i32 && py < height as i32 {
                            let neighbor: f32 = luma(*image.get_pixel(px as u32, py as u32));
                            let tie: bool = neighbor == value
                                && (py * width as i32 + px) < (y as i32 * width as i32 + x as i32);
                            if neighbor > value || tie {
                                maximum = false;
                            }
                        }
                    }
                }
                if maximum {
                    let mut sx: f32 = 0.0;
                    let mut sy: f32 = 0.0;
                    let mut weight: f32 = 0.0;
                    for oy in -2_i32..=2 {
                        for ox in -2_i32..=2 {
                            let px: i32 = x as i32 + ox;
                            let py: i32 = y as i32 + oy;
                            if px >= 0 && py >= 0 && px < width as i32 && py < height as i32 {
                                let w: f32 =
                                    (luma(*image.get_pixel(px as u32, py as u32)) - mean).max(0.0);
                                sx += w * (px as f32 + 0.5);
                                sy += w * (py as f32 + 0.5);
                                weight += w;
                            }
                        }
                    }
                    if weight > EPSILON {
                        row_stars.push(Star {
                            x: sx / weight,
                            y: sy / weight,
                            brightness: value - mean,
                        });
                    }
                }
            }
            row_stars
        })
        .collect();
    stars.sort_by(|a: &Star, b: &Star| {
        b.brightness
            .total_cmp(&a.brightness)
            .then_with(|| a.y.total_cmp(&b.y))
            .then_with(|| a.x.total_cmp(&b.x))
    });
    stars.truncate(STAR_LIMIT);
    stars
}

/// Matches invariant star descriptors across full 360-degree rotations and refines a rigid transform.
///
/// # Arguments
///
/// - `&[Star]` - Precomputed reference stars.
/// - `(u32, u32)` - Frame dimensions.
/// - `&Rgba32FImage` - Target frame.
///
/// # Returns
///
/// - `Offset` - Refined translation and full-circle rotation.
fn star_offset_with_refs(refs: &[Star], dims: (u32, u32), frame: &Rgba32FImage) -> Offset {
    let targets: Vec<Star> = detect_stars(frame);
    if refs.len() < 3 || targets.len() < 3 {
        return Offset::default();
    }
    let (width, height): (u32, u32) = dims;
    let cx: f32 = width as f32 * 0.5;
    let cy: f32 = height as f32 * 0.5;
    let minimum: f32 = width.min(height) as f32 * 0.025;
    let maximum: f32 = width.min(height) as f32 * 0.65;
    let mut best_score: f32 = 0.0;
    let mut best: Offset = Offset::default();
    for i in 0..refs.len().min(24) {
        for j in (i + 1)..refs.len().min(24) {
            let rdx: f32 = refs[j].x - refs[i].x;
            let rdy: f32 = refs[j].y - refs[i].y;
            let ref_distance: f32 = rdx.hypot(rdy);
            if ref_distance < minimum || ref_distance > maximum {
                continue;
            }
            let ref_ratio: f32 = refs[i].brightness / (refs[i].brightness + refs[j].brightness);
            for a in 0..targets.len() {
                for b in 0..targets.len() {
                    if a == b {
                        continue;
                    }
                    let tdx: f32 = targets[b].x - targets[a].x;
                    let tdy: f32 = targets[b].y - targets[a].y;
                    let distance: f32 = tdx.hypot(tdy);
                    if (distance - ref_distance).abs() > MATCH_RADIUS * 2.0 {
                        continue;
                    }
                    let ratio: f32 =
                        targets[a].brightness / (targets[a].brightness + targets[b].brightness);
                    if (ratio - ref_ratio).abs() > 0.08 {
                        continue;
                    }
                    let cross: f32 = rdx * tdy - rdy * tdx;
                    let dot: f32 = rdx * tdx + rdy * tdy;
                    let rotation: f32 = cross.atan2(dot);
                    let (sin, cos): (f32, f32) = rotation.sin_cos();
                    let rx: f32 = refs[i].x - cx;
                    let ry: f32 = refs[i].y - cy;
                    let dx: f32 = targets[a].x - (cx + cos * rx - sin * ry);
                    let dy: f32 = targets[a].y - (cy + sin * rx + cos * ry);
                    let candidate: Offset = Offset { dx, dy, rotation };
                    let score: f32 = match_score(refs, &targets, candidate, cx, cy);
                    if score > best_score {
                        best_score = score;
                        best = candidate;
                    }
                }
            }
        }
    }
    if best_score < 3.0 {
        return Offset::default();
    }
    for _ in 0..3 {
        let refined: Option<Offset> = refine_stars(refs, &targets, best, cx, cy);
        match refined {
            Some(value) => best = value,
            None => break,
        }
    }
    best
}

/// Scores candidate star correspondences by geometric consistency.
///
/// # Arguments
///
/// - `&[Star]` - Reference stars.
/// - `&[Star]` - Target stars.
/// - `Offset` - Candidate rigid transform.
/// - `f32` - Pivot column.
/// - `f32` - Pivot row.
///
/// # Returns
///
/// - `f32` - Matched star count.
fn match_score(reference: &[Star], target: &[Star], offset: Offset, cx: f32, cy: f32) -> f32 {
    let (sin, cos): (f32, f32) = offset.rotation.sin_cos();
    let mut used: Vec<bool> = vec![false; target.len()];
    let mut score: f32 = 0.0;
    for star in reference.iter().take(32) {
        let rx: f32 = star.x - cx;
        let ry: f32 = star.y - cy;
        let x: f32 = cx + cos * rx - sin * ry + offset.dx;
        let y: f32 = cy + sin * rx + cos * ry + offset.dy;
        let mut best: (f32, usize) = (MATCH_RADIUS, usize::MAX);
        for (index, candidate) in target.iter().enumerate() {
            if used[index] {
                continue;
            }
            let distance: f32 = (candidate.x - x).hypot(candidate.y - y);
            if distance < best.0 {
                best = (distance, index);
            }
        }
        if best.1 != usize::MAX {
            used[best.1] = true;
            score += 1.0;
        }
    }
    score
}

/// Refines matched stars with weighted similarity least squares.
///
/// # Arguments
///
/// - `&[Star]` - Reference stars.
/// - `&[Star]` - Target stars.
/// - `Offset` - Prior rigid transform.
/// - `f32` - Pivot column.
/// - `f32` - Pivot row.
///
/// # Returns
///
/// - `Option<Offset>` - Refined rigid transform.
fn refine_stars(
    reference: &[Star],
    target: &[Star],
    offset: Offset,
    cx: f32,
    cy: f32,
) -> Option<Offset> {
    let (sin, cos): (f32, f32) = offset.rotation.sin_cos();
    let mut pairs: Vec<(Star, Star)> = Vec::new();
    for star in reference.iter().take(32) {
        let rx: f32 = star.x - cx;
        let ry: f32 = star.y - cy;
        let x: f32 = cx + cos * rx - sin * ry + offset.dx;
        let y: f32 = cy + sin * rx + cos * ry + offset.dy;
        let mut nearest: Option<(f32, &Star)> = None;
        for candidate in target {
            let distance: f32 = (candidate.x - x).hypot(candidate.y - y);
            if nearest.is_none_or(|(best, _): (f32, &Star)| distance < best) {
                nearest = Some((distance, candidate));
            }
        }
        if let Some((distance, candidate)) = nearest
            && distance <= MATCH_RADIUS
        {
            pairs.push((*star, *candidate));
        }
    }
    if pairs.len() < 3 {
        return None;
    }
    let total_weight: f32 = pairs
        .iter()
        .map(|(a, _): &(Star, Star)| a.brightness.sqrt())
        .sum();
    let mut reference_center: [f32; 2] = [0.0; 2];
    let mut target_center: [f32; 2] = [0.0; 2];
    for (a, b) in &pairs {
        let weight: f32 = a.brightness.sqrt() / total_weight;
        reference_center[0] += weight * a.x;
        reference_center[1] += weight * a.y;
        target_center[0] += weight * b.x;
        target_center[1] += weight * b.y;
    }
    let mut cosine: f32 = 0.0;
    let mut sine: f32 = 0.0;
    let mut radius: f32 = 0.0;
    for (a, b) in &pairs {
        let weight: f32 = a.brightness.sqrt();
        let rx: f32 = a.x - reference_center[0];
        let ry: f32 = a.y - reference_center[1];
        let tx: f32 = b.x - target_center[0];
        let ty: f32 = b.y - target_center[1];
        cosine += weight * (rx * tx + ry * ty);
        sine += weight * (rx * ty - ry * tx);
        radius += weight * (rx * rx + ry * ry);
    }
    if radius.abs() < EPSILON {
        return None;
    }
    cosine /= radius;
    sine /= radius;
    let rotation: f32 = sine.atan2(cosine);
    let (sin, cos): (f32, f32) = rotation.sin_cos();
    let rx: f32 = reference_center[0] - cx;
    let ry: f32 = reference_center[1] - cy;
    Some(Offset {
        dx: target_center[0] - (cx + cos * rx - sin * ry),
        dy: target_center[1] - (cy + sin * rx + cos * ry),
        rotation,
    })
}
