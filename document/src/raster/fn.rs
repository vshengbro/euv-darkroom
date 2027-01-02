use super::*;

/// Preserve the source aspect and retain at least one pixel on a thin axis.
///
/// # Arguments
///
/// - `(u32, u32)` - Nonempty source dimensions.
/// - `u32` - Positive edge limit.
///
/// # Returns
///
/// - `(u32, u32)` - Rounded dimensions without enlargement.
pub(super) fn proxy_dimensions(source: (u32, u32), edge: u32) -> (u32, u32) {
    let side: u32 = source.0.max(source.1);
    if side <= edge {
        return source;
    }
    let [w, h]: [u32; 2] = [source.0, source.1].map(|size: u32| -> u32 {
        ((u64::from(size) * u64::from(edge) + u64::from(side / 2)) / u64::from(side)).max(1) as u32
    });
    (w, h)
}

/// Apply one projected weight per display pixel without allocating a second plane.
///
/// # Arguments
///
/// - `&mut RgbaImage` - Straight RGBA preview covering the entire source.
/// - `(u32, u32)` - Original dimensions.
/// - `&[f32]` - Raw weights beginning at the first sample.
/// - `usize` - Number of floats between consecutive weights.
/// - `F` - Display transform receiving one pixel and its mean coverage.
pub(super) fn paint_coverage<F>(
    output: &mut RgbaImage,
    source: (u32, u32),
    weights: &[f32],
    stride: usize,
    paint: F,
) where
    F: Fn(&mut [u8], f64) + Sync,
{
    let target: (u32, u32) = output.dimensions();
    let count: usize = target.0 as usize * target.1 as usize;
    output
        .par_chunks_exact_mut(4)
        .take(count)
        .enumerate()
        .with_min_len(4096)
        .for_each(|(i, rgba): (usize, &mut [u8])| {
            paint(rgba, coverage_mean(weights, stride, i, source, target));
        });
}

/// Average a scalar plane over one output pixel before display quantization.
///
/// # Arguments
///
/// - `&[f32]` - Slice beginning at the first weight.
/// - `usize` - Sample stride for planar or interleaved weights.
/// - `usize` - Output pixel index.
/// - `(u32, u32)` - Original dimensions.
/// - `(u32, u32)` - Output dimensions.
///
/// # Returns
///
/// - `f64` - Mean raw coverage in the output footprint.
pub(super) fn coverage_mean(
    weights: &[f32],
    stride: usize,
    index: usize,
    source: (u32, u32),
    target: (u32, u32),
) -> f64 {
    if source == target {
        return f64::from(weights[index * stride]);
    }
    let mut sum: f64 = 0.0;
    visit_footprint(index, source, target, |i: usize, area: f64| {
        sum += f64::from(weights[i * stride]) * area;
    });
    sum / (f64::from(source.0) * f64::from(source.1))
}

/// Validates nonzero image dimensions against the pixel limit.
///
/// # Arguments
///
/// - `u32` - The image width.
/// - `u32` - The image height.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a dimension error.
pub(crate) fn validate_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("dimensions must be nonzero".into());
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("dimensions exceed the pixel limit".into());
    }
    Ok(())
}

/// Validates a rectangle and returns its exclusive right and bottom edges.
///
/// # Arguments
///
/// - `u32` - The rectangle origin x coordinate.
/// - `u32` - The rectangle origin y coordinate.
/// - `u32` - The rectangle width.
/// - `u32` - The rectangle height.
/// - `(u32, u32)` - The document dimensions.
///
/// # Returns
///
/// - `Result<(u32, u32), String>` - The exclusive edges or a rectangle error.
pub(crate) fn rect_bounds(
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    dims: (u32, u32),
) -> Result<(u32, u32), String> {
    validate_dimensions(width, height)?;
    let x2: u32 = x
        .checked_add(width)
        .ok_or_else(|| ERROR_RECTANGLE_OVERFLOW.to_string())?;
    let y2: u32 = y
        .checked_add(height)
        .ok_or_else(|| ERROR_RECTANGLE_OVERFLOW.to_string())?;
    if x2 > dims.0 || y2 > dims.1 {
        return Err("rectangle exceeds document bounds".into());
    }
    Ok((x2, y2))
}

/// Runs one normalized horizontal or vertical Gaussian blur pass.
///
/// # Arguments
///
/// - `&[f32]` - Source coverage samples.
/// - `&mut [f32]` - Destination coverage samples.
/// - `(u32, u32)` - The image dimensions.
/// - `&[f32]` - Gaussian kernel weights.
/// - `i32` - The kernel radius.
/// - `bool` - Whether to blur vertically rather than horizontally.
pub(crate) fn blur_pass(
    source: &[f32],
    output: &mut [f32],
    dims: (u32, u32),
    weights: &[f32],
    extent: i32,
    vertical: bool,
) {
    let width: usize = dims.0 as usize;
    let height: usize = dims.1 as usize;
    output
        .par_chunks_exact_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            if !vertical {
                let srow: &[f32] = &source[y * width..(y + 1) * width];
                for (x, slot) in out_row.iter_mut().enumerate() {
                    let mut sum: f32 = 0.0;
                    let mut total: f32 = 0.0;
                    let lo: i32 = (x as i32 - extent).max(0);
                    let hi: i32 = (x as i32 + extent).min(width as i32 - 1);
                    for px in lo..=hi {
                        let w: f32 = weights[(px - x as i32 + extent) as usize];
                        sum += srow[px as usize] * w;
                        total += w;
                    }
                    *slot = if total > 0.0 {
                        (sum / total).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                }
            } else {
                let lo: i32 = (y as i32 - extent).max(0);
                let hi: i32 = (y as i32 + extent).min(height as i32 - 1);
                let mut total: f32 = 0.0;
                for py in lo..=hi {
                    total += weights[(py - y as i32 + extent) as usize];
                }
                if total <= 0.0 {
                    out_row.fill(0.0);
                    return;
                }
                out_row.fill(0.0);
                for py in lo..=hi {
                    let w: f32 = weights[(py - y as i32 + extent) as usize];
                    let srow: &[f32] = &source[py as usize * width..(py as usize + 1) * width];
                    for (slot, &sample) in out_row.iter_mut().zip(srow.iter()) {
                        *slot += sample * w;
                    }
                }
                let inv_total: f32 = 1.0 / total;
                for slot in out_row.iter_mut() {
                    *slot = (*slot * inv_total).clamp(0.0, 1.0);
                }
            }
        });
}
/// Integrate the exact source area of a reduced pixel using integer boundaries.
///
/// # Arguments
///
/// - `usize` - Row-major output index.
/// - `(u32, u32)` - Input size.
/// - `(u32, u32)` - Output size.
/// - `F` - Visitor receiving the source index and unnormalized overlap area.
pub(crate) fn visit_footprint<F>(index: usize, source: (u32, u32), target: (u32, u32), mut visit: F)
where
    F: FnMut(usize, f64),
{
    let (w, h): (u64, u64) = (u64::from(source.0), u64::from(source.1));
    let (tw, th): (u64, u64) = (u64::from(target.0), u64::from(target.1));
    let x0: u64 = index as u64 % tw * w;
    let x1: u64 = x0 + w;
    let y0: u64 = index as u64 / tw * h;
    let y1: u64 = y0 + h;
    for y in y0 / th..y1.div_ceil(th) {
        let dy: u64 = y1.min((y + 1) * th) - y0.max(y * th);
        for x in x0 / tw..x1.div_ceil(tw) {
            let dx: u64 = x1.min((x + 1) * tw) - x0.max(x * tw);
            visit((y * w + x) as usize, (dx * dy) as f64);
        }
    }
}

/// Redistribute a bounded preview's color change over a source footprint.
/// Positive light uses relative gain so exposure preserves local contrast. At a
/// zero or signed baseline use an additive correction instead of dividing by it.
///
/// # Arguments
///
/// - `f32` - Original linear source value.
/// - `f32` - Unfiltered proxy mean.
/// - `f32` - Filtered proxy value.
/// - `f32` - Source selection weight.
///
/// # Returns
///
/// - `f32` - Finite adjusted source sample before layer curves.
fn preview_value(sample: f32, before: f32, after: f32, weight: f32) -> f32 {
    if weight == 0.0 || before == after {
        return sample;
    }
    let original: f64 = f64::from(sample);
    let filtered: f64 = if before > 0.0 && sample >= 0.0 && after >= 0.0 {
        f64::from(after) * (original / f64::from(before))
    } else {
        f64::from(after) + (original - f64::from(before))
    };
    let coverage: f64 = f64::from(weight);
    (original * (1.0 - coverage) + filtered * coverage)
        .clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
}

/// Integrate a filter in uncurved space before applying the original layer curves.
///
/// # Arguments
///
/// - `&Layer` - Full-resolution source layer.
/// - `&Rgba32FImage` - Raw proxy.
/// - `&Rgba32FImage` - Filter response measured on the proxy.
/// - `Option<&[f32]>` - Original soft selection in source coordinates.
/// - `u64` - Owning document identifier for sharded cache lookups.
///
/// # Returns
///
/// - `Rgba32FImage` - Curve-mapped display pixels at the proxy size.
pub(crate) fn reduce_filtered_layer(
    layer: &Layer,
    before: &Rgba32FImage,
    after: &Rgba32FImage,
    selection: Option<&[f32]>,
    doc_id: u64,
) -> Rgba32FImage {
    let curves: Option<[Tone; 4]> = layer.tone_table();
    reduce_layer(
        layer,
        before.dimensions(),
        doc_id,
        |pixel: usize, i: usize, raw: &[f32]| {
            let weight: f32 = selection.map_or(1.0, |values: &[f32]| values[i]);
            let mut adjusted: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                adjusted[c] = preview_value(
                    raw[c],
                    before.as_raw()[4 * pixel + c],
                    after.as_raw()[4 * pixel + c],
                    weight,
                );
            }
            Tone::rgb(curves.as_ref(), &adjusted)
        },
    )
}

/// Area-average linear premultiplied samples, excluding masked and hidden colors.
///
/// # Arguments
///
/// - `&Layer` - Layer to reduce, including its optional mask.
/// - `(u32, u32)` - Display dimensions.
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `F` - Per-sample mapping given target index, source index and straight RGB.
///
/// # Returns
///
/// - `Rgba32FImage` - Reduced straight-alpha samples.
pub(crate) fn reduce_layer<F>(
    layer: &Layer,
    target: (u32, u32),
    doc_id: u64,
    map: F,
) -> Rgba32FImage
where
    F: Fn(usize, usize, &[f32]) -> [f32; 3] + Sync,
{
    let source: (u32, u32) = layer.get_image().dimensions();
    let area: f64 = f64::from(source.0) * f64::from(source.1);
    let mask_owned: Option<Vec<f32>> = layer.effective_mask_plane_for_doc(doc_id, source);
    let mask: Option<&[f32]> = mask_owned.as_deref();
    let raw: &[f32] = layer.get_image().as_raw();
    let mut output: Rgba32FImage = Rgba32FImage::new(target.0, target.1);
    let pixels: &mut [f32] = output.as_mut();
    pixels
        .par_chunks_exact_mut(4)
        .enumerate()
        .with_min_len(4096)
        .for_each(|(pixel, out): (usize, &mut [f32])| {
            let mut sum: [f64; 4] = [0.0; 4];
            visit_footprint(pixel, source, target, |i: usize, weight: f64| {
                let alpha: f64 = f64::from(raw[i * 4 + 3])
                    * mask.map_or(1.0, |m: &[f32]| f64::from(m[i]))
                    * weight;
                if alpha <= 0.0 {
                    return;
                }
                let rgb: [f32; 3] = map(pixel, i, &raw[i * 4..i * 4 + 3]);
                for c in 0..3 {
                    sum[c] += f64::from(rgb[c]) * alpha;
                }
                sum[3] += alpha;
            });
            if sum[3] > 0.0 {
                for c in 0..3 {
                    out[c] = (sum[c] / sum[3]) as f32;
                }
                out[3] = (sum[3] / area) as f32;
            }
        });
    output
}
