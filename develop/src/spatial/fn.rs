use super::*;

/// Body of the `luma_plane` free function.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
///
/// # Returns
///
/// - `Vec<f32>` - A `Vec<f32>` value.
pub(crate) fn luma_plane(image: &Rgba32FImage) -> Vec<f32> {
    image
        .as_raw()
        .par_chunks_exact(4)
        .map(|pixel: &[f32]| luminance([pixel[0], pixel[1], pixel[2]]))
        .collect()
}

/// Body of the `box_blur_plane` free function.
///
/// # Arguments
///
/// - `&[f32]` - Shared reference to a `[f32]`.
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
///
/// # Returns
///
/// - `Vec<f32>` - A `Vec<f32>` value.
pub(crate) fn box_blur_plane(plane: &[f32], width: u32, height: u32, radius: u32) -> Vec<f32> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let width_usize: usize = width as usize;
    let height_usize: usize = height as usize;
    let radius_usize: usize = radius as usize;
    let mut horizontal: Vec<f32> = vec![0.0; plane.len()];
    for row in 0..height_usize {
        let source: &[f32] = &plane[row * width_usize..(row + 1) * width_usize];
        let target: &mut [f32] = &mut horizontal[row * width_usize..(row + 1) * width_usize];
        let mut sum: f32 = source[..radius_usize.saturating_add(1).min(width_usize)]
            .iter()
            .sum();
        for column in 0..width_usize {
            let left: usize = column.saturating_sub(radius_usize);
            let right: usize = column.saturating_add(radius_usize).min(width_usize - 1);
            let count: f32 = (right - left + 1) as f32;
            target[column] = sum / count;
            if column >= radius_usize {
                sum -= source[column - radius_usize];
            }
            let add: usize = column.saturating_add(radius_usize + 1);
            if add < width_usize {
                sum += source[add];
            }
        }
    }
    let mut output: Vec<f32> = vec![0.0; plane.len()];
    for column in 0..width_usize {
        let mut sum: f32 = (0..radius_usize.saturating_add(1).min(height_usize))
            .map(|row: usize| horizontal[row * width_usize + column])
            .sum();
        for row in 0..height_usize {
            let top: usize = row.saturating_sub(radius_usize);
            let bottom: usize = row.saturating_add(radius_usize).min(height_usize - 1);
            let count: f32 = (bottom - top + 1) as f32;
            output[row * width_usize + column] = sum / count;
            if row >= radius_usize {
                sum -= horizontal[(row - radius_usize + 1) * width_usize + column];
            }
            let add: usize = row.saturating_add(radius_usize + 1);
            if add < height_usize {
                sum += horizontal[add * width_usize + column];
            }
        }
    }
    output
}

/// Body of the `extreme_filter_plane` free function.
///
/// # Arguments
///
/// - `&[f32]` - Shared reference to a `[f32]`.
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `bool` - A boolean (`bool`).
///
/// # Returns
///
/// - `Vec<f32>` - A `Vec<f32>` value.
pub(crate) fn extreme_filter_plane(
    plane: &[f32],
    width: u32,
    height: u32,
    radius: u32,
    maximum: bool,
) -> Vec<f32> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let width_usize: usize = width as usize;
    let height_usize: usize = height as usize;
    let radius_usize: usize = radius as usize;
    let mut horizontal: Vec<f32> = vec![0.0; plane.len()];
    for row in 0..height_usize {
        let source: &[f32] = &plane[row * width_usize..(row + 1) * width_usize];
        let target: &mut [f32] = &mut horizontal[row * width_usize..(row + 1) * width_usize];
        let mut queue: VecDeque<(usize, f32)> = VecDeque::new();
        for virtual_column in 0..width_usize + radius_usize {
            let column: usize = virtual_column.min(width_usize - 1);
            let value: f32 = source[column];
            while let Some(&(_, last)) = queue.back() {
                if (maximum && last <= value) || (!maximum && last >= value) {
                    queue.pop_back();
                } else {
                    break;
                }
            }
            queue.push_back((virtual_column, value));
            while let Some(&(index, _)) = queue.front() {
                if index + radius_usize < virtual_column {
                    queue.pop_front();
                } else {
                    break;
                }
            }
            if virtual_column >= radius_usize {
                target[virtual_column - radius_usize] =
                    queue.front().map_or(0.0, |&(_, item)| item);
            }
        }
    }
    let mut output: Vec<f32> = vec![0.0; plane.len()];
    for column in 0..width_usize {
        let mut queue: VecDeque<(usize, f32)> = VecDeque::new();
        for virtual_row in 0..height_usize + radius_usize {
            let row: usize = virtual_row.min(height_usize - 1);
            let value: f32 = horizontal[row * width_usize + column];
            while let Some(&(_, last)) = queue.back() {
                if (maximum && last <= value) || (!maximum && last >= value) {
                    queue.pop_back();
                } else {
                    break;
                }
            }
            queue.push_back((virtual_row, value));
            while let Some(&(index, _)) = queue.front() {
                if index + radius_usize < virtual_row {
                    queue.pop_front();
                } else {
                    break;
                }
            }
            if virtual_row >= radius_usize {
                output[(virtual_row - radius_usize) * width_usize + column] =
                    queue.front().map_or(0.0, |&(_, item)| item);
            }
        }
    }
    output
}

/// Body of the `local_radius` free function.
///
/// # Arguments
///
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
///
/// # Returns
///
/// - `u32` - A 32-bit unsigned integer.
pub(crate) fn local_radius(width: u32, height: u32) -> u32 {
    ((width.max(height) as f32 / LOCAL_RADIUS_DIVISOR).ceil() as u32)
        .clamp(MIN_LOCAL_RADIUS, MAX_LOCAL_RADIUS)
}
