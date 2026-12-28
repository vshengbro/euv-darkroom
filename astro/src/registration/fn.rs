use super::*;

/// Validates, registers, quality-selects and combines input frames.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Function parameter.
/// - `&StackOptions` - Function parameter.
///
/// # Returns
///
/// - `Result<StackResult, String>` - Computed result.
pub(crate) fn stack_frames(
    frames: &[&Rgba32FImage],
    options: &StackOptions,
) -> Result<StackResult, String> {
    let (width, height): (u32, u32) = validate(frames)?;
    if !options.get_keep().is_finite() || !(0.0..=1.0).contains(&options.get_keep()) {
        return Err(String::from(KEEP_ERROR));
    }
    if options.get_grid_size() == 0 || options.get_grid_size() > 16 {
        return Err(String::from(GRID_ERROR));
    }
    let quality: Vec<f32> = quality_scores(frames);
    if options.get_registration() != Registration::None && is_blank(frames[0]) {
        return Err(String::from(BLANK_ERROR));
    }
    let mut selected: Vec<usize> = (0..frames.len())
        .filter(|index: &usize| {
            options.get_registration() == Registration::None
                || *index == 0
                || !is_blank(frames[*index])
        })
        .collect();
    selected.sort_by(|left: &usize, right: &usize| quality[*right].total_cmp(&quality[*left]));
    let count: usize = (selected.len() as f32 * options.get_keep()).ceil() as usize;
    selected.truncate(count.max(1).min(selected.len()));
    let options_ref: StackOptions = options.clone();
    let fields: Vec<Field> = frames
        .par_iter()
        .enumerate()
        .map(|(index, frame): (usize, &&Rgba32FImage)| {
            if index == 0 || options_ref.get_registration() == Registration::None {
                return Field {
                    global: Offset::default(),
                    grid: Vec::new(),
                    size: options_ref.get_grid_size(),
                };
            }
            if is_blank(frame) {
                return Field {
                    global: Offset::default(),
                    grid: Vec::new(),
                    size: options_ref.get_grid_size(),
                };
            }
            build_field(
                frames[0],
                frame,
                options_ref.get_registration(),
                &options_ref,
            )
        })
        .collect();
    let refs: Vec<&Rgba32FImage> = selected
        .iter()
        .map(|index: &usize| frames[*index])
        .collect();
    let fields_ref: Vec<&Field> = selected
        .iter()
        .map(|index: &usize| &fields[*index])
        .collect();
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let stride: usize = width as usize * 4;
    output
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let mut samples: Vec<[f32; 4]> = Vec::with_capacity(refs.len());
            let mut values: Vec<f32> = Vec::new();
            for x in 0..width as usize {
                samples.clear();
                for (frame, field) in refs.iter().zip(fields_ref.iter()) {
                    samples.push(mapped(frame, field, x as u32, y as u32));
                }
                let pixel: Rgba<f32> =
                    combine::pixel(&mut samples, &mut values, options_ref.get_combine());
                row[x * 4..x * 4 + 4].copy_from_slice(&pixel.0);
            }
        });
    let offsets: Vec<Offset> = fields.iter().map(|field: &Field| field.global).collect();
    Ok(StackResult {
        image: output,
        used: selected.len(),
        rejected: frames.len() - selected.len(),
        quality,
        offsets,
    })
}

/// Registers every frame to the reference coordinate system.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Function parameter.
/// - `Registration` - Function parameter.
///
/// # Returns
///
/// - `Result<Vec<Rgba32FImage>, String>` - Computed result.
pub(crate) fn align_frames(
    frames: &[&Rgba32FImage],
    mode: Registration,
) -> Result<Vec<Rgba32FImage>, String> {
    let (width, height): (u32, u32) = validate(frames)?;
    if mode != Registration::None && is_blank(frames[0]) {
        return Err(String::from(BLANK_ERROR));
    }
    let options: StackOptions = StackOptions {
        registration: mode,
        local: false,
        ..StackOptions::default()
    };
    let registered: Vec<(usize, Field)> = frames
        .par_iter()
        .enumerate()
        .map(|(index, frame): (usize, &&Rgba32FImage)| {
            let field: Field = if index == 0 || mode == Registration::None {
                Field {
                    global: Offset::default(),
                    grid: Vec::new(),
                    size: DEFAULT_GRID,
                }
            } else {
                build_field(frames[0], frame, mode, &options)
            };
            (index, field)
        })
        .collect();
    let mut ordered: Vec<(usize, Field)> = registered;
    ordered.sort_by_key(|(index, _field): &(usize, Field)| *index);
    Ok(ordered
        .into_iter()
        .map(|(_index, field): (usize, Field)| warp(frames[_index], &field, width, height))
        .collect())
}

/// Builds global displacement and optional local refinement for one frame.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `&Rgba32FImage` - Function parameter.
/// - `Registration` - Function parameter.
/// - `&StackOptions` - Function parameter.
///
/// # Returns
///
/// - `Field` - Computed result.
fn build_field(
    reference: &Rgba32FImage,
    frame: &Rgba32FImage,
    mode: Registration,
    options: &StackOptions,
) -> Field {
    let global: Offset = match mode {
        Registration::Planet => planet_offset(reference, frame),
        Registration::Stars => star_offset(reference, frame),
        Registration::Surface => surface_global(reference, frame, options.get_search_radius()),
        Registration::None => Offset::default(),
    };
    let mut field: Field = Field {
        global,
        grid: Vec::new(),
        size: options.get_grid_size(),
    };
    if options.get_local() && matches!(mode, Registration::Planet | Registration::Surface) {
        field.grid = local_grid(reference, frame, global, options);
    }
    field
}

/// Validates frame count, dimensions and finite pixel values.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Function parameter.
///
/// # Returns
///
/// - `Result<(u32, u32), String>` - Computed result.
fn validate(frames: &[&Rgba32FImage]) -> Result<(u32, u32), String> {
    if frames.is_empty() {
        return Err(String::from(EMPTY_ERROR));
    }
    let dimensions: (u32, u32) = frames[0].dimensions();
    if dimensions.0 < 2 || dimensions.1 < 2 {
        return Err(String::from(SIZE_ERROR));
    }
    for frame in frames {
        if frame.dimensions() != dimensions {
            return Err(String::from(DIMENSION_ERROR));
        }
        if frame
            .pixels()
            .any(|pixel: &Rgba<f32>| pixel.0.iter().any(|value: &f32| !value.is_finite()))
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
/// - `Rgba<f32>` - Function parameter.
///
/// # Returns
///
/// - `f32` - Computed result.
fn luma(pixel: Rgba<f32>) -> f32 {
    pixel.0[3] * (pixel.0[0] * 0.2126 + pixel.0[1] * 0.7152 + pixel.0[2] * 0.0722)
}

/// Reports whether an image has negligible luma variation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `bool` - Computed result.
fn is_blank(image: &Rgba32FImage) -> bool {
    let mut minimum: f32 = f32::INFINITY;
    let mut maximum: f32 = f32::NEG_INFINITY;
    for pixel in image.pixels() {
        let value: f32 = luma(*pixel);
        minimum = minimum.min(value);
        maximum = maximum.max(value);
    }
    maximum - minimum < EPSILON
}

/// Normalizes sampled sharpness scores against the sharpest frame.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Function parameter.
///
/// # Returns
///
/// - `Vec<f32>` - Computed result.
fn quality_scores(frames: &[&Rgba32FImage]) -> Vec<f32> {
    let raw: Vec<f32> = frames
        .iter()
        .map(|frame: &&Rgba32FImage| sharpness(frame))
        .collect();
    let maximum: f32 = raw.iter().copied().fold(0.0_f32, f32::max);
    if maximum <= EPSILON {
        return vec![0.0; frames.len()];
    }
    raw.into_iter().map(|value: f32| value / maximum).collect()
}

/// Measures sampled gradient magnitude with a small luminance-energy term.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `f32` - Computed result.
fn sharpness(image: &Rgba32FImage) -> f32 {
    let (width, height): (u32, u32) = image.dimensions();
    let step: u32 = width.min(height).div_ceil(128).max(1);
    let mut gradient: f32 = 0.0;
    let mut energy: f32 = 0.0;
    let mut count: f32 = 0.0;
    for y in (0..height).step_by(step as usize) {
        for x in (0..width).step_by(step as usize) {
            let value: f32 = luma(*image.get_pixel(x, y));
            let dx: f32 = luma(*image.get_pixel((x + 1).min(width - 1), y)) - value;
            let dy: f32 = luma(*image.get_pixel(x, (y + 1).min(height - 1))) - value;
            gradient += (dx * dx + dy * dy).sqrt();
            energy += value.abs();
            count += 1.0;
        }
    }
    gradient / count + energy / count * 0.002
}

/// Estimates a compact planetary disc centroid and radius.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `Option<(f32, f32)>` - Computed result.
fn planet_center(image: &Rgba32FImage) -> Option<(f32, f32)> {
    let (width, height): (u32, u32) = image.dimensions();
    let mut minimum: f32 = f32::INFINITY;
    let mut maximum: f32 = f32::NEG_INFINITY;
    for pixel in image.pixels() {
        let value: f32 = luma(*pixel);
        minimum = minimum.min(value);
        maximum = maximum.max(value);
    }
    if maximum - minimum < EPSILON {
        return None;
    }
    let threshold: f32 = minimum + (maximum - minimum) * 0.15;
    let mut cx: f32 = width as f32 * 0.5;
    let mut cy: f32 = height as f32 * 0.5;
    let mut radius: f32 = width.min(height) as f32 * 0.5;
    for _ in 0..4 {
        let mut weight: f32 = 0.0;
        let mut mx: f32 = 0.0;
        let mut my: f32 = 0.0;
        for y in 0..height {
            for x in 0..width {
                let dx: f32 = x as f32 + 0.5 - cx;
                let dy: f32 = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy > (radius * 1.8).powi(2) {
                    continue;
                }
                let value: f32 = luma(*image.get_pixel(x, y));
                if value >= threshold {
                    let w: f32 = value - minimum;
                    weight += w;
                    mx += w * (x as f32 + 0.5);
                    my += w * (y as f32 + 0.5);
                }
            }
        }
        if weight <= EPSILON {
            return None;
        }
        cx = mx / weight;
        cy = my / weight;
        let mut variance: f32 = 0.0;
        for y in 0..height {
            for x in 0..width {
                let value: f32 = luma(*image.get_pixel(x, y));
                if value >= threshold {
                    variance += (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
                }
            }
        }
        radius = (variance / weight * 0.5).sqrt().max(1.0);
    }
    Some((cx, cy))
}

/// Measures planetary displacement from reference to input coordinates.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `Offset` - Computed result.
fn planet_offset(reference: &Rgba32FImage, frame: &Rgba32FImage) -> Offset {
    match (planet_center(frame), planet_center(reference)) {
        (Some((fx, fy)), Some((rx, ry))) => Offset {
            dx: fx - rx,
            dy: fy - ry,
            rotation: 0.0,
        },
        _ => Offset::default(),
    }
}

/// Builds a high-pass luma texture image for correlation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `Vec<f32>` - Computed result.
fn texture(image: &Rgba32FImage) -> Vec<f32> {
    let (width, height): (u32, u32) = image.dimensions();
    let mut output: Vec<f32> = vec![0.0; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            let mut mean: f32 = 0.0;
            for oy in -1_i32..=1 {
                for ox in -1_i32..=1 {
                    let sx: i64 = x as i64 + ox as i64;
                    let sy: i64 = y as i64 + oy as i64;
                    mean += luma(*image.get_pixel(
                        sx.clamp(0, width as i64 - 1) as u32,
                        sy.clamp(0, height as i64 - 1) as u32,
                    ));
                }
            }
            output[(y * width + x) as usize] = luma(*image.get_pixel(x, y)) - mean / 9.0;
        }
    }
    output
}

/// Computes normalized cross-correlation at one candidate displacement.
///
/// # Arguments
///
/// - `&Patch<'_>` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
/// - `i32` - Function parameter.
/// - `i32` - Function parameter.
///
/// # Returns
///
/// - `Option<f32>` - Computed result.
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
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
///
/// # Returns
///
/// - `f32` - Computed result.
fn parabolic(previous: f32, current: f32, next: f32) -> f32 {
    let denominator: f32 = previous - 2.0 * current + next;
    if denominator.abs() < EPSILON {
        0.0
    } else {
        (0.5 * (previous - next) / denominator).clamp(-1.0, 1.0)
    }
}

/// Estimates global texture displacement by correlation search.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `&Rgba32FImage` - Function parameter.
/// - `usize` - Function parameter.
///
/// # Returns
///
/// - `Offset` - Computed result.
fn surface_global(reference: &Rgba32FImage, frame: &Rgba32FImage, search: usize) -> Offset {
    let ref_texture: Vec<f32> = texture(reference);
    let target: Vec<f32> = texture(frame);
    let patch: Patch<'_> = Patch {
        reference: &ref_texture,
        target: &target,
        width: reference.width(),
        height: reference.height(),
    };
    let (width, height): (u32, u32) = reference.dimensions();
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

/// Refines texture displacement over a regular image grid.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `&Rgba32FImage` - Function parameter.
/// - `Offset` - Function parameter.
/// - `&StackOptions` - Function parameter.
///
/// # Returns
///
/// - `Vec<GridPoint>` - Computed result.
fn local_grid(
    reference: &Rgba32FImage,
    frame: &Rgba32FImage,
    global: Offset,
    options: &StackOptions,
) -> Vec<GridPoint> {
    let (width, height): (u32, u32) = reference.dimensions();
    let ref_texture: Vec<f32> = texture(reference);
    let target: Vec<f32> = texture(frame);
    let patch: Patch<'_> = Patch {
        reference: &ref_texture,
        target: &target,
        width: reference.width(),
        height: reference.height(),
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
        for gy in 0..size {
            for gx in 0..size {
                let index: usize = gy * size + gx;
                let x: f32 = points[index].x;
                let y: f32 = points[index].y;
                let search: i32 = options
                    .get_search_radius()
                    .min(width.min(height) as usize / 8) as i32;
                let mut best: (f32, f32, f32) =
                    (points[index].confidence, points[index].dx, points[index].dy);
                let mut dy: i32 = -search;
                while dy <= search {
                    let mut dx: i32 = -search;
                    while dx <= search {
                        let candidate_x: f32 = global.dx + dx as f32;
                        let candidate_y: f32 = global.dy + dy as f32;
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
    let mut points: Vec<GridPoint> = points;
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
/// - `&GridPoint` - Function parameter.
///
/// # Returns
///
/// - `f32` - Computed result.
fn point_weight(point: &GridPoint) -> f32 {
    point.confidence.max(0.05)
}

/// Bilinearly interpolates local displacement at one image point.
///
/// # Arguments
///
/// - `&Field` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
///
/// # Returns
///
/// - `Offset` - Computed result.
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
/// Accumulate the four weights in double precision so a fully covered neighborhood
/// remains exactly opaque when the result is rounded back to a float pixel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
///
/// # Returns
///
/// - `[f32; 4]` - Computed result.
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
///
/// # Returns
///
/// - `[f32; 4]` - Straight RGBA at the mapped location.
fn mapped(frame: &Rgba32FImage, field: &Field, x: u32, y: u32) -> [f32; 4] {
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
    sample(frame, sx, sy)
}

/// Resamples one frame into reference coordinates.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `&Field` - Function parameter.
/// - `u32` - Function parameter.
/// - `u32` - Function parameter.
///
/// # Returns
///
/// - `Rgba32FImage` - Computed result.
fn warp(frame: &Rgba32FImage, field: &Field, width: u32, height: u32) -> Rgba32FImage {
    if field.global == Offset::default() && field.grid.is_empty() {
        return frame.clone();
    }
    Rgba32FImage::from_fn(width, height, |x: u32, y: u32| {
        Rgba(mapped(frame, field, x, y))
    })
}

/// Detects and refines local brightness maxima as star candidates.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `Vec<Star>` - Computed result.
fn detect_stars(image: &Rgba32FImage) -> Vec<Star> {
    let (width, height): (u32, u32) = image.dimensions();
    let mut mean: f32 = 0.0;
    for pixel in image.pixels() {
        mean += luma(*pixel);
    }
    mean /= (width * height) as f32;
    let mut variance: f32 = 0.0;
    for pixel in image.pixels() {
        variance += (luma(*pixel) - mean).powi(2);
    }
    let threshold: f32 = mean + 5.0 * (variance / (width * height) as f32).sqrt();
    let mut stars: Vec<Star> = Vec::new();
    for y in 1..height - 1 {
        for x in 1..width - 1 {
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
                            sx += w * px as f32;
                            sy += w * py as f32;
                            weight += w;
                        }
                    }
                }
                if weight > EPSILON {
                    stars.push(Star {
                        x: sx / weight,
                        y: sy / weight,
                        brightness: value - mean,
                    });
                }
            }
        }
    }
    stars.sort_by(|a: &Star, b: &Star| b.brightness.total_cmp(&a.brightness));
    stars.truncate(STAR_LIMIT);
    stars
}

/// Matches invariant star descriptors and refines a similarity transform.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Function parameter.
/// - `&Rgba32FImage` - Function parameter.
///
/// # Returns
///
/// - `Offset` - Computed result.
fn star_offset(reference: &Rgba32FImage, frame: &Rgba32FImage) -> Offset {
    let refs: Vec<Star> = detect_stars(reference);
    let targets: Vec<Star> = detect_stars(frame);
    if refs.len() < 3 || targets.len() < 3 {
        return Offset::default();
    }
    let (width, height): (u32, u32) = reference.dimensions();
    let cx: f32 = width as f32 * 0.5;
    let cy: f32 = height as f32 * 0.5;
    let minimum: f32 = width.min(height) as f32 * 0.025;
    let maximum: f32 = width.min(height) as f32 * 0.4;
    let mut best_score: f32 = 0.0;
    let mut best: Offset = Offset::default();
    for i in 0..refs.len().min(24) {
        for j in (i + 1)..refs.len().min(24) {
            let ref_distance: f32 = (refs[i].x - refs[j].x).hypot(refs[i].y - refs[j].y);
            if ref_distance < minimum || ref_distance > maximum {
                continue;
            }
            let ref_ratio: f32 = refs[i].brightness / (refs[i].brightness + refs[j].brightness);
            for a in 0..targets.len() {
                for b in 0..targets.len() {
                    if a == b {
                        continue;
                    }
                    let distance: f32 =
                        (targets[a].x - targets[b].x).hypot(targets[a].y - targets[b].y);
                    if (distance - ref_distance).abs() > MATCH_RADIUS * 2.0 {
                        continue;
                    }
                    let ratio: f32 =
                        targets[a].brightness / (targets[a].brightness + targets[b].brightness);
                    if (ratio - ref_ratio).abs() > 0.08 {
                        continue;
                    }
                    let rotation: f32 = ((refs[j].x - refs[i].x) * (targets[b].y - targets[a].y)
                        - (refs[j].y - refs[i].y) * (targets[b].x - targets[a].x))
                        .atan2(ref_distance * distance);
                    let (sin, cos): (f32, f32) = rotation.sin_cos();
                    let rx: f32 = refs[i].x - cx;
                    let ry: f32 = refs[i].y - cy;
                    let dx: f32 = targets[a].x - (cx + cos * rx - sin * ry);
                    let dy: f32 = targets[a].y - (cy + sin * rx + cos * ry);
                    let candidate: Offset = Offset { dx, dy, rotation };
                    let score: f32 = match_score(&refs, &targets, candidate, cx, cy);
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
        let refined: Option<Offset> = refine_stars(&refs, &targets, best, cx, cy);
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
/// - `&[Star]` - Function parameter.
/// - `&[Star]` - Function parameter.
/// - `Offset` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
///
/// # Returns
///
/// - `f32` - Computed result.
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
/// - `&[Star]` - Function parameter.
/// - `&[Star]` - Function parameter.
/// - `Offset` - Function parameter.
/// - `f32` - Function parameter.
/// - `f32` - Function parameter.
///
/// # Returns
///
/// - `Option<Offset>` - Computed result.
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
    let mut matrix: [[f32; 5]; 4] = [[0.0; 5]; 4];
    for (a, b) in &pairs {
        let rx: f32 = a.x - cx;
        let ry: f32 = a.y - cy;
        let rows: [[f32; 4]; 2] = [[1.0, rx, -ry, 0.0], [0.0, ry, rx, 1.0]];
        let values: [f32; 2] = [b.x - a.x, b.y - a.y];
        let weight: f32 = a.brightness.sqrt();
        for equation in 0..2 {
            for column in 0..4 {
                matrix[equation][column] += weight * rows[equation][column];
            }
            matrix[equation][4] += weight * values[equation];
        }
    }
    let mut normal: [[f32; 5]; 4] = [[0.0; 5]; 4];
    for row in matrix.iter().take(2) {
        for column in 0..4 {
            for equation in 0..2 {
                normal[column][equation] += row[column] * row[equation];
            }
            normal[column][4] += row[column] * row[4];
        }
    }
    for column in 0..4 {
        let mut pivot: usize = column;
        for row in column + 1..4 {
            if normal[row][column].abs() > normal[pivot][column].abs() {
                pivot = row;
            }
        }
        normal.swap(column, pivot);
        let divisor: f32 = normal[column][column];
        if divisor.abs() < EPSILON {
            return None;
        }
        for entry in &mut normal[column] {
            *entry /= divisor;
        }
        for row in 0..4 {
            if row == column {
                continue;
            }
            let factor: f32 = normal[row][column];
            for k in column..=4 {
                normal[row][k] -= factor * normal[column][k];
            }
        }
    }
    Some(Offset {
        dx: normal[0][4],
        dy: normal[3][4],
        rotation: normal[2][4].atan2(1.0 + normal[1][4]),
    })
}
