use super::*;

/// Clones original active-layer RGB along a validated integer pixel path.
///
/// # Arguments
///
/// - `&mut State` - Document snapshot to edit.
/// - `(u32, u32)` - Zero-based source pixel center.
/// - `&[(u32, u32)]` - Zero-based destination path vertices.
/// - `f32` - Brush radius in pixels.
/// - `f32` - Hardness fraction of the radius.
/// - `f32` - Source opacity.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a validation, work-limit, or no-change error.
pub(crate) fn apply_clone_stamp(
    state: &mut State,
    source: (u32, u32),
    path: &[(u32, u32)],
    radius: f32,
    hardness: f32,
    opacity: f32,
) -> Result<(), String> {
    let dims: (u32, u32) = state.dimensions();
    validate_clone(source, path, radius, hardness, opacity, dims)?;
    let (segments, nodes): (Vec<CloneSegment>, Vec<CloneNode>) = build_clone_tree(path);
    let runs: Vec<(u32, u32, u32)> = raster_runs(&segments, radius, dims)?;
    let active: usize = state.get_active();
    let layer: &Layer = &state.get_layers()[active];
    let original: Arc<Rgba32FImage> = Arc::clone(layer.get_image());
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let raw: &[f32] = original.as_raw();
    let context: CloneContext<'_> = CloneContext {
        raw,
        selection: selection.as_deref(),
        dims,
        source,
        start: path[0],
        radius,
        hardness,
        opacity,
        segments: &segments,
        nodes: &nodes,
    };
    let mut stack: Vec<usize> = Vec::new();
    let mut steps: usize = 0;
    let mut output: Option<Rgba32FImage> = None;
    for (y, start_x, end_x) in runs {
        for x in start_x..end_x {
            if let Some(rgb) = cloned_rgb(&context, &mut stack, &mut steps, x, y)? {
                let image: &mut Rgba32FImage =
                    output.get_or_insert_with(|| original.as_ref().clone());
                image.get_pixel_mut(x, y).0[..3].copy_from_slice(&rgb);
            }
        }
    }
    let image: Rgba32FImage = output.ok_or(ERROR_CLONE_NO_CHANGE)?;
    state.get_mut_layers()[active].set_image(Arc::new(image));
    Ok(())
}

/// Check pixel centers and brush parameters before allocating any buffers.
///
/// # Arguments
///
/// - `(u32, u32)` - Sample origin.
/// - `&[(u32, u32)]` - Destination vertices.
/// - `f32` - Outer radius.
/// - `f32` - Solid fraction.
/// - `f32` - Stroke opacity.
/// - `(u32, u32)` - Canvas extent.
///
/// # Returns
///
/// - `Result<(), String>` - Success or the first violated constraint.
fn validate_clone(
    source: (u32, u32),
    path: &[(u32, u32)],
    radius: f32,
    hardness: f32,
    opacity: f32,
    dims: (u32, u32),
) -> Result<(), String> {
    if source.0 >= dims.0 || source.1 >= dims.1 {
        return Err(ERROR_CLONE_SOURCE_BOUNDS.into());
    }
    if path.is_empty() {
        return Err(ERROR_CLONE_PATH_EMPTY.into());
    }
    if path.len() > MAX_CLONE_POINTS {
        return Err(ERROR_CLONE_PATH_LIMIT.into());
    }
    if path
        .iter()
        .any(|point: &(u32, u32)| point.0 >= dims.0 || point.1 >= dims.1)
    {
        return Err(ERROR_CLONE_PATH_BOUNDS.into());
    }
    if source == path[0] {
        return Err(ERROR_CLONE_ZERO_OFFSET.into());
    }
    if !radius.is_finite() || !(1.0..=250.0).contains(&radius) {
        return Err(ERROR_CLONE_RADIUS.into());
    }
    if !hardness.is_finite() || !(0.0..=1.0).contains(&hardness) {
        return Err(ERROR_CLONE_HARDNESS.into());
    }
    if !opacity.is_finite() || opacity <= 0.0 || opacity > 1.0 {
        return Err(ERROR_CLONE_OPACITY.into());
    }
    Ok(())
}

/// Index the stroke for distance queries, treating a single dab as a point.
///
/// # Arguments
///
/// - `&[(u32, u32)]` - Destination vertices.
///
/// # Returns
///
/// - `(Vec<CloneSegment>, Vec<CloneNode>)` - Contiguous segments and their bounding hierarchy.
fn build_clone_tree(path: &[(u32, u32)]) -> (Vec<CloneSegment>, Vec<CloneNode>) {
    let mut segments: Vec<CloneSegment> = if path.len() == 1 {
        vec![CloneSegment {
            start: path[0],
            end: path[0],
        }]
    } else {
        path.windows(2)
            .map(|pair: &[(u32, u32)]| CloneSegment {
                start: pair[0],
                end: pair[1],
            })
            .collect()
    };
    let segment_count: usize = segments.len();
    let mut nodes: Vec<CloneNode> = Vec::with_capacity(segment_count.saturating_mul(2));
    build_clone_node(&mut segments, 0, segment_count, &mut nodes);
    (segments, nodes)
}

/// Partition a range of segments by center to build a balanced hierarchy.
///
/// # Arguments
///
/// - `&mut [CloneSegment]` - Segment storage.
/// - `usize` - Range start.
/// - `usize` - Exclusive end.
/// - `&mut Vec<CloneNode>` - Node storage.
///
/// # Returns
///
/// - `usize` - Index of the new subtree root.
fn build_clone_node(
    segments: &mut [CloneSegment],
    start: usize,
    end: usize,
    nodes: &mut Vec<CloneNode>,
) -> usize {
    let mut min_x: f64 = f64::INFINITY;
    let mut min_y: f64 = f64::INFINITY;
    let mut max_x: f64 = f64::NEG_INFINITY;
    let mut max_y: f64 = f64::NEG_INFINITY;
    let mut min_cx: f64 = f64::INFINITY;
    let mut min_cy: f64 = f64::INFINITY;
    let mut max_cx: f64 = f64::NEG_INFINITY;
    let mut max_cy: f64 = f64::NEG_INFINITY;
    for segment in &segments[start..end] {
        min_x = min_x
            .min(f64::from(segment.start.0))
            .min(f64::from(segment.end.0));
        min_y = min_y
            .min(f64::from(segment.start.1))
            .min(f64::from(segment.end.1));
        max_x = max_x
            .max(f64::from(segment.start.0))
            .max(f64::from(segment.end.0));
        max_y = max_y
            .max(f64::from(segment.start.1))
            .max(f64::from(segment.end.1));
        let cx: f64 = (f64::from(segment.start.0) + f64::from(segment.end.0)) * 0.5;
        let cy: f64 = (f64::from(segment.start.1) + f64::from(segment.end.1)) * 0.5;
        min_cx = min_cx.min(cx);
        max_cx = max_cx.max(cx);
        min_cy = min_cy.min(cy);
        max_cy = max_cy.max(cy);
    }
    if end - start <= 4 {
        let index: usize = nodes.len();
        nodes.push(CloneNode {
            min_x,
            min_y,
            max_x,
            max_y,
            start,
            end,
            left: usize::MAX,
            right: usize::MAX,
        });
        return index;
    }
    let split_x: bool = max_cx - min_cx >= max_cy - min_cy;
    segments[start..end].sort_unstable_by(|left: &CloneSegment, right: &CloneSegment| {
        let left_axis: f64 = if split_x {
            (f64::from(left.start.0) + f64::from(left.end.0)) * 0.5
        } else {
            (f64::from(left.start.1) + f64::from(left.end.1)) * 0.5
        };
        let right_axis: f64 = if split_x {
            (f64::from(right.start.0) + f64::from(right.end.0)) * 0.5
        } else {
            (f64::from(right.start.1) + f64::from(right.end.1)) * 0.5
        };
        left_axis.total_cmp(&right_axis)
    });
    let middle: usize = start + (end - start) / 2;
    let index: usize = nodes.len();
    nodes.push(CloneNode {
        min_x,
        min_y,
        max_x,
        max_y,
        start,
        end,
        left: usize::MAX,
        right: usize::MAX,
    });
    let left: usize = build_clone_node(segments, start, middle, nodes);
    let right: usize = build_clone_node(segments, middle, end, nodes);
    nodes[index] = CloneNode {
        min_x,
        min_y,
        max_x,
        max_y,
        start,
        end,
        left,
        right,
    };
    index
}

/// Merge capsule intersections into disjoint scanline runs within the work limit.
///
/// # Arguments
///
/// - `&[CloneSegment]` - Stroke segments.
/// - `f32` - Brush radius.
/// - `(u32, u32)` - Canvas extent.
///
/// # Returns
///
/// - `Result<Vec<(u32, u32, u32)>, String>` - Rows with half-open x ranges, or a work-limit error.
fn raster_runs(
    segments: &[CloneSegment],
    radius: f32,
    dims: (u32, u32),
) -> Result<Vec<(u32, u32, u32)>, String> {
    let radius_f64: f64 = f64::from(radius);
    let mut intervals: Vec<(u32, u32, u32)> = Vec::new();
    for segment in segments {
        let min_y: f64 = f64::from(segment.start.1.min(segment.end.1)) - radius_f64;
        let max_y: f64 = f64::from(segment.start.1.max(segment.end.1)) + radius_f64;
        let first_y: u32 = (min_y - CLONE_RASTER_EPSILON).ceil().max(0.0) as u32;
        let end_y: u32 =
            ((max_y + CLONE_RASTER_EPSILON).floor() as i64 + 1).min(i64::from(dims.1)) as u32;
        for y in first_y..end_y {
            let Some((low, high)) = segment_row_interval(*segment, y, radius_f64) else {
                continue;
            };
            let start_x: u32 = (low - CLONE_RASTER_EPSILON).ceil().max(0.0) as u32;
            let end_x: u32 =
                ((high + CLONE_RASTER_EPSILON).floor() as i64 + 1).min(i64::from(dims.0)) as u32;
            if start_x < end_x {
                if intervals.len() >= MAX_CLONE_INTERVALS {
                    return Err(ERROR_CLONE_WORK_LIMIT.into());
                }
                intervals.push((y, start_x, end_x));
            }
        }
    }
    intervals.sort_unstable_by(|left: &(u32, u32, u32), right: &(u32, u32, u32)| {
        (left.0, left.1).cmp(&(right.0, right.1))
    });
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    let mut candidates: usize = 0;
    for (y, start_x, end_x) in intervals {
        if let Some(last) = runs.last_mut()
            && last.0 == y
            && start_x <= last.2
        {
            last.2 = last.2.max(end_x);
            continue;
        }
        candidates += (end_x - start_x) as usize;
        if candidates > MAX_CLONE_PIXELS {
            return Err(ERROR_CLONE_WORK_LIMIT.into());
        }
        runs.push((y, start_x, end_x));
    }
    Ok(runs)
}

/// Combine the cap disks and the interior strip on one scanline.
///
/// # Arguments
///
/// - `CloneSegment` - Stroke segment.
/// - `u32` - Canvas row.
/// - `f64` - Brush radius.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Inclusive x interval when the row intersects the capsule.
fn segment_row_interval(segment: CloneSegment, y: u32, radius: f64) -> Option<(f64, f64)> {
    let ax: f64 = f64::from(segment.start.0);
    let mut low: f64 = f64::INFINITY;
    let mut high: f64 = f64::NEG_INFINITY;
    for center in [segment.start, segment.end] {
        if let Some((start, end)) = disk_row_interval(center, y, radius) {
            low = low.min(start);
            high = high.max(end);
        }
    }
    if let Some((start, end)) = strip_row_interval(segment, y, radius) {
        low = low.min(ax + start);
        high = high.max(ax + end);
    }
    (low <= high).then_some((low, high))
}

/// Intersect a circular cap with one scanline.
///
/// # Arguments
///
/// - `(u32, u32)` - Cap center.
/// - `u32` - Canvas row.
/// - `f64` - Brush radius.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Inclusive x interval or no overlap.
fn disk_row_interval(center: (u32, u32), y: u32, radius: f64) -> Option<(f64, f64)> {
    let dy: f64 = f64::from(y) - f64::from(center.1);
    if dy.abs() > radius {
        return None;
    }
    let span: f64 = (radius * radius - dy * dy).max(0.0).sqrt();
    Some((f64::from(center.0) - span, f64::from(center.0) + span))
}

/// Clip the perpendicular strip to the finite segment.
///
/// # Arguments
///
/// - `CloneSegment` - Stroke segment.
/// - `u32` - Canvas row.
/// - `f64` - Brush radius.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Horizontal offsets relative to the start of the segment.
fn strip_row_interval(segment: CloneSegment, y: u32, radius: f64) -> Option<(f64, f64)> {
    let ax: f64 = f64::from(segment.start.0);
    let ay: f64 = f64::from(segment.start.1);
    let vx: f64 = f64::from(segment.end.0) - ax;
    let vy: f64 = f64::from(segment.end.1) - ay;
    let length_squared: f64 = vx * vx + vy * vy;
    if length_squared == 0.0 {
        return None;
    }
    let length: f64 = length_squared.sqrt();
    let py: f64 = f64::from(y) - ay;
    let cross_mid: f64 = vx * py;
    let cross_half: f64 = radius * length;
    let cross: (f64, f64) = solve_linear(-cross_half, cross_half, -vy, cross_mid)?;
    let projection: (f64, f64) = solve_linear(0.0, length_squared, vx, vy * py)?;
    intersect_intervals(cross, projection)
}

/// Solve a bounded affine inequality for the horizontal offset.
///
/// # Arguments
///
/// - `f64` - Lower bound.
/// - `f64` - Upper bound.
/// - `f64` - Slope.
/// - `f64` - Intercept.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Allowed offsets, including unbounded intervals.
fn solve_linear(low: f64, high: f64, coefficient: f64, offset: f64) -> Option<(f64, f64)> {
    let low: f64 = low - offset;
    let high: f64 = high - offset;
    if coefficient > 0.0 {
        Some((low / coefficient, high / coefficient))
    } else if coefficient < 0.0 {
        Some((high / coefficient, low / coefficient))
    } else if low <= 0.0 && high >= 0.0 {
        Some((f64::NEG_INFINITY, f64::INFINITY))
    } else {
        None
    }
}

/// Intersect two closed intervals without dropping a tangent point.
///
/// # Arguments
///
/// - `(f64, f64)` - First interval.
/// - `(f64, f64)` - Second interval.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Shared interval if any.
fn intersect_intervals(left: (f64, f64), right: (f64, f64)) -> Option<(f64, f64)> {
    let low: f64 = left.0.max(right.0);
    let high: f64 = left.1.min(right.1);
    (low <= high).then_some((low, high))
}

/// Find the closest segment while bounding the total search cost of the stroke.
///
/// # Arguments
///
/// - `&[CloneSegment]` - Segment storage.
/// - `&[CloneNode]` - Bounding hierarchy.
/// - `u32` - Column.
/// - `u32` - Row.
/// - `f64` - Maximum distance.
/// - `&mut Vec<usize>` - Reusable traversal stack.
/// - `&mut usize` - Cumulative work counter.
///
/// # Returns
///
/// - `Result<Option<f64>, String>` - Nearest distance within the brush or a work-limit error.
fn nearest_distance(
    segments: &[CloneSegment],
    nodes: &[CloneNode],
    x: u32,
    y: u32,
    radius: f64,
    stack: &mut Vec<usize>,
    steps: &mut usize,
) -> Result<Option<f64>, String> {
    let px: f64 = f64::from(x);
    let py: f64 = f64::from(y);
    let mut best: f64 = radius;
    let mut found: bool = false;
    stack.clear();
    stack.push(0);
    while let Some(index) = stack.pop() {
        *steps += 1;
        if *steps > MAX_CLONE_QUERY_STEPS {
            return Err(ERROR_CLONE_WORK_LIMIT.into());
        }
        let node: CloneNode = nodes[index];
        if node_distance_squared(node, px, py) > best * best {
            continue;
        }
        if node.left == usize::MAX {
            for segment in &segments[node.start..node.end] {
                let distance: f64 = segment_distance(px, py, *segment);
                if distance <= best {
                    best = distance;
                    found = true;
                    if best == 0.0 {
                        return Ok(Some(0.0));
                    }
                }
            }
        } else {
            stack.push(node.right);
            stack.push(node.left);
        }
    }
    Ok(found.then_some(best))
}

/// Bound distance to every segment in a subtree.
///
/// # Arguments
///
/// - `CloneNode` - Bounding node.
/// - `f64` - Column.
/// - `f64` - Row.
///
/// # Returns
///
/// - `f64` - Squared distance to the bounding box.
fn node_distance_squared(node: CloneNode, x: f64, y: f64) -> f64 {
    let dx: f64 = if x < node.min_x {
        node.min_x - x
    } else if x > node.max_x {
        x - node.max_x
    } else {
        0.0
    };
    let dy: f64 = if y < node.min_y {
        node.min_y - y
    } else if y > node.max_y {
        y - node.max_y
    } else {
        0.0
    };
    dx * dx + dy * dy
}

/// Use the cross product inside a segment to keep exact hard-edge lattice hits.
///
/// # Arguments
///
/// - `f64` - Column.
/// - `f64` - Row.
/// - `CloneSegment` - Stroke segment.
///
/// # Returns
///
/// - `f64` - Euclidean distance to the closed segment.
fn segment_distance(px: f64, py: f64, segment: CloneSegment) -> f64 {
    let ax: f64 = f64::from(segment.start.0);
    let ay: f64 = f64::from(segment.start.1);
    let vx: f64 = f64::from(segment.end.0) - ax;
    let vy: f64 = f64::from(segment.end.1) - ay;
    let length_squared: f64 = vx * vx + vy * vy;
    let dx: f64 = px - ax;
    let dy: f64 = py - ay;
    let projection: f64 = dx * vx + dy * vy;
    if projection <= 0.0 {
        return dx.hypot(dy);
    }
    if projection >= length_squared {
        return (dx - vx).hypot(dy - vy);
    }
    (dx * vy - dy * vx).abs() / length_squared.sqrt()
}

/// Blend a translated, unmodified source sample into one eligible destination.
///
/// # Arguments
///
/// - `&CloneContext<'_>` - Original pixels and stroke settings.
/// - `&mut Vec<usize>` - Traversal storage.
/// - `&mut usize` - Cumulative work counter.
/// - `u32` - Column.
/// - `u32` - Row.
///
/// # Returns
///
/// - `Result<Option<[f32; 3]>, String>` - Changed RGB only, or a traversal limit error.
fn cloned_rgb(
    context: &CloneContext<'_>,
    stack: &mut Vec<usize>,
    steps: &mut usize,
    x: u32,
    y: u32,
) -> Result<Option<[f32; 3]>, String> {
    let sx: i64 = i64::from(context.source.0) + i64::from(x) - i64::from(context.start.0);
    let sy: i64 = i64::from(context.source.1) + i64::from(y) - i64::from(context.start.1);
    if !(0..i64::from(context.dims.0)).contains(&sx)
        || !(0..i64::from(context.dims.1)).contains(&sy)
    {
        return Ok(None);
    }
    let source_index: usize = sy as usize * context.dims.0 as usize + sx as usize;
    let source_alpha: f32 = context.raw[source_index * 4 + 3];
    if source_alpha <= 0.0 {
        return Ok(None);
    }
    let destination_index: usize = y as usize * context.dims.0 as usize + x as usize;
    let selected: f32 = context
        .selection
        .map_or(1.0, |values: &[f32]| values[destination_index]);
    if selected <= 0.0 || context.raw[destination_index * 4 + 3] <= 0.0 {
        return Ok(None);
    }
    let Some(distance) = nearest_distance(
        context.segments,
        context.nodes,
        x,
        y,
        f64::from(context.radius),
        stack,
        steps,
    )?
    else {
        return Ok(None);
    };
    let coverage: f64 = clone_coverage(distance, context.radius, context.hardness);
    if coverage == 0.0 {
        return Ok(None);
    }
    let weight: f64 =
        f64::from(context.opacity) * f64::from(source_alpha) * f64::from(selected) * coverage;
    let mut rgb: [f32; 3] = [0.0; 3];
    let mut changed: bool = false;
    for channel in 0..3 {
        let destination: f64 = f64::from(context.raw[destination_index * 4 + channel]);
        let sample: f64 = f64::from(context.raw[source_index * 4 + channel]);
        let value: f32 = (destination * (1.0 - weight) + sample * weight) as f32;
        rgb[channel] = value;
        changed |= value != context.raw[destination_index * 4 + channel];
    }
    Ok(changed.then_some(rgb))
}

/// Compute the solid core and smooth outer falloff of a stamp.
///
/// # Arguments
///
/// - `f64` - Distance to the path.
/// - `f32` - Outer radius.
/// - `f32` - Solid fraction.
///
/// # Returns
///
/// - `f64` - Coverage before opacity and selection.
fn clone_coverage(distance: f64, radius: f32, hardness: f32) -> f64 {
    let radius: f64 = f64::from(radius);
    let inner: f64 = radius * f64::from(hardness);
    if distance <= inner {
        1.0
    } else if distance >= radius {
        0.0
    } else {
        let t: f64 = (radius - distance) / (radius - inner);
        t * t * (3.0 - 2.0 * t)
    }
}
