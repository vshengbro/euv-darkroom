use super::*;

/// Computes one exact circular operation over flat grayscale selection coverage.
///
/// # Arguments
///
/// - `Option<&[f32]>` - Existing row-major selection coverage.
/// - `u32` - Canvas width in pixels.
/// - `u32` - Canvas height in pixels.
/// - `u32` - Closed Euclidean radius in `1..=32`.
/// - `SelectionMorphology` - The coverage operation to apply.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Nonempty row-major result or a validation error.
pub(crate) fn morphology_selection(
    selection: Option<&[f32]>,
    width: u32,
    height: u32,
    radius: u32,
    operation: SelectionMorphology,
) -> Result<Vec<f32>, String> {
    if !(1..=MAX_SELECTION_RADIUS).contains(&radius) {
        return Err(ERROR_SELECTION_RADIUS.into());
    }
    let source: &[f32] = selection.ok_or(ERROR_SELECTION_OPERATION_MISSING)?;
    let expected: usize = width as usize * height as usize;
    if source.is_empty() || source.len() != expected {
        return Err(ERROR_COVERAGE_DIMENSIONS.into());
    }
    let output: Vec<f32> = match operation {
        SelectionMorphology::Expand => {
            disk_extrema(source, width as usize, height as usize, radius, true)
        }
        SelectionMorphology::Contract => {
            disk_extrema(source, width as usize, height as usize, radius, false)
        }
        SelectionMorphology::Rim => {
            let mut output: Vec<f32> =
                disk_extrema(source, width as usize, height as usize, radius, false);
            for (value, original) in output.iter_mut().zip(source) {
                *value = *original - *value;
            }
            output
        }
    };
    if !output.iter().any(|value: &f32| *value > 0.0) {
        return Err(ERROR_SELECTION_EMPTY_RESULT.into());
    }
    Ok(output)
}

/// Computes exact disk maxima or minima with clipped horizontal scanline windows.
///
/// # Arguments
///
/// - `&[f32]` - Source row-major coverage.
/// - `usize` - Canvas width in pixels.
/// - `usize` - Canvas height in pixels.
/// - `u32` - Closed Euclidean radius.
/// - `bool` - Whether to compute maxima instead of minima.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major extrema without any artificial canvas frame.
fn disk_extrema(
    source: &[f32],
    width: usize,
    height: usize,
    radius: u32,
    maximize: bool,
) -> Vec<f32> {
    let is_binary: bool = source.iter().all(|&v: &f32| v == 0.0 || v == 1.0);
    if is_binary {
        let mask: Vec<bool> = source.par_iter().map(|&v: &f32| v > 0.5).collect();
        let res: Result<Vec<bool>, String> = if maximize {
            ImageMath::dilate_disk_mask(&mask, width, height, radius as f32)
        } else {
            ImageMath::erode_disk_mask(&mask, width, height, radius as f32)
        };
        if let Ok(out_mask) = res {
            return out_mask
                .into_par_iter()
                .map(|v: bool| if v { 1.0 } else { 0.0 })
                .collect();
        }
    }
    let spans: [usize; MAX_SELECTION_RADIUS as usize + 1] = disk_spans(radius);
    let mut output: Vec<f32> = vec![0.0; source.len()];
    let rows_per_task: usize = MORPHOLOGY_MIN_TASK_PIXELS.div_ceil(width);
    output
        .par_chunks_mut(width * rows_per_task)
        .enumerate()
        .for_each(|(chunk_index, rows): (usize, &mut [f32])| {
            let mut queue: VecDeque<usize> = VecDeque::new();
            for (row_offset, destination) in rows.chunks_exact_mut(width).enumerate() {
                let y: usize = chunk_index * rows_per_task + row_offset;
                let first: usize = y.saturating_sub(radius as usize);
                let last: usize = (y + radius as usize).min(height - 1);
                destination.copy_from_slice(&source[y * width..(y + 1) * width]);
                for sample_y in first..=last {
                    let span: usize = spans[sample_y.abs_diff(y)].min(width - 1);
                    let row: &[f32] = &source[sample_y * width..(sample_y + 1) * width];
                    if span <= 2 {
                        if sample_y != y {
                            merge_extrema(destination, row, maximize);
                        }
                        for shift in 1..=span {
                            merge_extrema(
                                &mut destination[shift..],
                                &row[..width - shift],
                                maximize,
                            );
                            merge_extrema(
                                &mut destination[..width - shift],
                                &row[shift..],
                                maximize,
                            );
                        }
                    } else {
                        horizontal_extrema(row, span, maximize, destination, &mut queue);
                    }
                }
            }
        });
    output
}

/// Merge a contiguous shifted scanline without a queue for narrow spans.
///
/// # Arguments
///
/// - `&mut [f32]` - Destination extent inside the image.
/// - `&[f32]` - Equally sized source extent.
/// - `bool` - Whether to maximize instead of minimize.
fn merge_extrema(destination: &mut [f32], row: &[f32], maximize: bool) {
    for (value, candidate) in destination.iter_mut().zip(row) {
        if (maximize && *candidate > *value) || (!maximize && *candidate < *value) {
            *value = *candidate;
        }
    }
}

/// Computes the integer half-width for each absolute vertical disk offset.
///
/// # Arguments
///
/// - `u32` - Closed Euclidean radius.
///
/// # Returns
///
/// - `[usize; MAX_SELECTION_RADIUS as usize + 1]` - Symmetric horizontal spans.
fn disk_spans(radius: u32) -> [usize; MAX_SELECTION_RADIUS as usize + 1] {
    let mut spans: [usize; MAX_SELECTION_RADIUS as usize + 1] =
        [0; MAX_SELECTION_RADIUS as usize + 1];
    let mut span: u32 = radius;
    for dy in 0..=radius {
        while span * span + dy * dy > radius * radius {
            span -= 1;
        }
        spans[dy as usize] = span as usize;
    }
    spans
}

/// Slides a monotonic queue across one clipped horizontal scanline window.
///
/// # Arguments
///
/// - `&[f32]` - One source row.
/// - `usize` - Horizontal half-width of the disk at this row.
/// - `bool` - Whether to compute maxima instead of minima.
/// - `&mut [f32]` - Destination row accumulating disk extrema.
/// - `&mut VecDeque<usize>` - Reusable monotonic index queue.
fn horizontal_extrema(
    row: &[f32],
    span: usize,
    maximize: bool,
    values: &mut [f32],
    queue: &mut VecDeque<usize>,
) {
    queue.clear();
    let mut next: usize = 0;
    for (x, value) in values.iter_mut().enumerate() {
        let left: usize = x.saturating_sub(span);
        while queue.front().is_some_and(|front: &usize| *front < left) {
            queue.pop_front();
        }
        let right: usize = (x + span).min(row.len() - 1);
        while next <= right {
            while let Some(&back) = queue.back() {
                let replace: bool = if maximize {
                    row[next] >= row[back]
                } else {
                    row[next] <= row[back]
                };
                if !replace {
                    break;
                }
                queue.pop_back();
            }
            queue.push_back(next);
            next += 1;
        }
        if let Some(&front) = queue.front() {
            let candidate: f32 = row[front];
            if (maximize && candidate > *value) || (!maximize && candidate < *value) {
                *value = candidate;
            }
        }
    }
}
