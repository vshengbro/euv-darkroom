use super::*;

/// Paints a finite polyline into the active layer.
///
/// # Arguments
///
/// - `&mut State` - The document snapshot to edit.
/// - `&[(f32, f32)]` - Stroke points in image coordinates.
/// - `f32` - The positive brush radius in pixels.
/// - `[f32; 4]` - The straight-alpha paint color.
/// - `PaintTool` - The painting operation to apply.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a validation error.
pub(crate) fn stroke(
    state: &mut State,
    points: &[(f32, f32)],
    radius: f32,
    color: [f32; 4],
    tool: PaintTool,
) -> Result<(), String> {
    validate_color(color)?;
    if !radius.is_finite() || radius <= 0.0 {
        return Err("stroke radius must be finite and positive".into());
    }
    if points.is_empty() || points.len() > MAX_STROKE_POINTS {
        return Err("stroke requires 1..=1000000 points".into());
    }
    if points
        .iter()
        .any(|point: &(f32, f32)| !point.0.is_finite() || !point.1.is_finite())
    {
        return Err("stroke points must be finite".into());
    }
    let dims: (u32, u32) = state.dimensions();
    let mut coverage: Vec<f32> = vec![0.0; dims.0 as usize * dims.1 as usize];
    let bound: f32 = radius.ceil() + 1.0;
    for (index, &(x, y)) in points.iter().enumerate() {
        let previous: (f32, f32) = if index == 0 {
            (x, y)
        } else {
            points[index - 1]
        };
        let min_x: i32 = (x.min(previous.0) - bound).floor().max(0.0) as i32;
        let max_x: i32 = (x.max(previous.0) + bound).ceil().min(dims.0 as f32) as i32;
        let min_y: i32 = (y.min(previous.1) - bound).floor().max(0.0) as i32;
        let max_y: i32 = (y.max(previous.1) + bound).ceil().min(dims.1 as f32) as i32;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let distance: f32 =
                    segment_distance(px as f32 + 0.5, py as f32 + 0.5, previous, (x, y));
                let value: f32 = (1.0 - distance / radius).clamp(0.0, 1.0);
                let slot: &mut f32 = &mut coverage[py as usize * dims.0 as usize + px as usize];
                *slot = slot.max(value);
            }
        }
    }
    apply_coverage(state, &coverage, color, tool);
    Ok(())
}

/// Fills the active layer through the current selection.
///
/// # Arguments
///
/// - `&mut State` - The document snapshot to edit.
/// - `[f32; 4]` - The straight-alpha fill color.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a color validation error.
pub(crate) fn fill(state: &mut State, color: [f32; 4]) -> Result<(), String> {
    validate_color(color)?;
    let dims: (u32, u32) = state.dimensions();
    let coverage: Vec<f32> = vec![1.0; dims.0 as usize * dims.1 as usize];
    apply_coverage(state, &coverage, color, PaintTool::Brush);
    Ok(())
}

/// Paints a linear or radial gradient through the current selection.
///
/// # Arguments
///
/// - `&mut State` - The document snapshot to edit.
/// - `[f32; 4]` - The inner or starting color.
/// - `[f32; 4]` - The outer or ending color.
/// - `bool` - Whether to use a radial rather than linear gradient.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a color validation error.
pub(crate) fn gradient(
    state: &mut State,
    inner: [f32; 4],
    outer: [f32; 4],
    radial: bool,
) -> Result<(), String> {
    validate_color(inner)?;
    validate_color(outer)?;
    let dims: (u32, u32) = state.dimensions();
    let active: usize = state.get_active();
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let image: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for (index, pixel) in image.pixels_mut().enumerate() {
        let x_index: usize = index % dims.0 as usize;
        let y_index: usize = index / dims.0 as usize;
        let x: f32 = if dims.0 > 1 {
            x_index as f32 / (dims.0 - 1) as f32
        } else {
            0.0
        };
        let y: f32 = if dims.1 > 1 {
            y_index as f32 / (dims.1 - 1) as f32
        } else {
            0.0
        };
        let t: f32 = if radial {
            if dims.0 == 1 && dims.1 == 1 {
                0.0
            } else {
                (((x - 0.5) * (x - 0.5) + (y - 0.5) * (y - 0.5)).sqrt() * 2.0).min(1.0)
            }
        } else {
            (x + y) * 0.5
        };
        let mask: f32 = selection
            .as_ref()
            .map_or(1.0, |selection: &Arc<[f32]>| selection[index]);
        let mut source: [f32; 4] = [0.0; 4];
        for channel in 0..4 {
            source[channel] = inner[channel] + (outer[channel] - inner[channel]) * t;
        }
        source[3] *= mask;
        pixel.0 = over(source, pixel.0);
    }
    Ok(())
}

/// Applies per-pixel coverage with the selected painting tool.
///
/// # Arguments
///
/// - `&mut State` - The document snapshot to edit.
/// - `&[f32]` - Row-major brush coverage.
/// - `[f32; 4]` - The straight-alpha paint color.
/// - `PaintTool` - The painting operation to apply.
fn apply_coverage(state: &mut State, coverage: &[f32], color: [f32; 4], tool: PaintTool) {
    let active: usize = state.get_active();
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    if matches!(tool, PaintTool::Mask | PaintTool::Reveal) {
        let layer: &mut Layer = &mut state.get_mut_layers()[active];
        let reveal: bool = tool == PaintTool::Reveal;
        let amount: &(dyn Fn(usize) -> f32 + Sync) = &|i: usize| {
            coverage[i]
                * color[3]
                * selection
                    .as_ref()
                    .map_or(1.0, |values: &Arc<[f32]>| values[i])
        };
        if (reveal && layer.mask.is_none())
            || !coverage
                .iter()
                .enumerate()
                .any(|(i, v): (usize, &f32)| *v > 0.0 && amount(i) > 0.0)
        {
            return;
        }
        let mask: &mut Arc<[f32]> = layer
            .mask
            .get_or_insert_with(|| vec![1.0; coverage.len()].into());
        Arc::make_mut(mask).par_iter_mut().enumerate().for_each(
            |(index, value): (usize, &mut f32)| {
                let alpha: f32 = amount(index);
                if alpha > 0.0 {
                    *value = if reveal {
                        *value + (1.0 - *value) * alpha
                    } else {
                        *value * (1.0 - alpha)
                    };
                }
            },
        );
        layer.mask_enabled = true;
        return;
    }
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let image: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for (index, pixel) in image.pixels_mut().enumerate() {
        let amount: f32 = coverage[index]
            * selection
                .as_ref()
                .map_or(1.0, |selection: &Arc<[f32]>| selection[index]);
        if amount <= 0.0 {
            continue;
        }
        match tool {
            PaintTool::Brush => {
                if lock_alpha {
                    let old_a: f32 = pixel.0[3];
                    if old_a <= 0.0 {
                        continue;
                    }
                    let eff: f32 = (color[3] * amount).clamp(0.0, 1.0);
                    for channel in 0..3 {
                        pixel.0[channel] = color[channel] * eff + pixel.0[channel] * (1.0 - eff);
                    }
                    pixel.0[3] = old_a;
                } else {
                    pixel.0 = over([color[0], color[1], color[2], color[3] * amount], pixel.0)
                }
            }
            PaintTool::Eraser => {
                if !lock_alpha {
                    pixel.0[3] *= 1.0 - amount;
                }
            }
            PaintTool::Mask | PaintTool::Reveal => unreachable!(),
            PaintTool::Dodge => {
                for channel in pixel.0.iter_mut().take(3) {
                    *channel /= (1.0 - 0.25 * amount).max(f32::EPSILON);
                }
            }
            PaintTool::Burn => {
                for channel in pixel.0.iter_mut().take(3) {
                    *channel *= 1.0 - 0.25 * amount;
                }
            }
        }
    }
}

/// Composites a straight-alpha source over a destination.
///
/// # Arguments
///
/// - `[f32; 4]` - The source color.
/// - `[f32; 4]` - The destination color.
///
/// # Returns
///
/// - `[f32; 4]` - The composited straight-alpha color.
fn over(src: [f32; 4], dst: [f32; 4]) -> [f32; 4] {
    let alpha: f32 = src[3] + dst[3] * (1.0 - src[3]);
    let mut out: [f32; 4] = [0.0; 4];
    for channel in 0..3 {
        out[channel] = if alpha > f32::EPSILON {
            (src[channel] * src[3] + dst[channel] * dst[3] * (1.0 - src[3])) / alpha
        } else {
            0.0
        };
    }
    out[3] = alpha;
    out
}

/// Returns the distance from a point to a finite line segment.
///
/// # Arguments
///
/// - `f32` - The point x coordinate.
/// - `f32` - The point y coordinate.
/// - `(f32, f32)` - The segment start.
/// - `(f32, f32)` - The segment end.
///
/// # Returns
///
/// - `f32` - The shortest distance to the segment.
fn segment_distance(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx: f32 = b.0 - a.0;
    let dy: f32 = b.1 - a.1;
    let length_squared: f32 = dx * dx + dy * dy;
    let t: f32 = if length_squared <= f32::EPSILON {
        0.0
    } else {
        ((px - a.0) * dx + (py - a.1) * dy) / length_squared
    };
    let t: f32 = t.clamp(0.0, 1.0);
    ((px - (a.0 + t * dx)).powi(2) + (py - (a.1 + t * dy)).powi(2)).sqrt()
}
