use super::*;

/// Translates one layer's pixels (or Smart Object transform) and optional linked mask by `(dx, dy)`.
///
/// # Arguments
///
/// - `&mut Layer` - Target layer to translate.
/// - `i32` - Horizontal shift in pixels.
/// - `i32` - Vertical shift in pixels.
/// - `(u32, u32)` - Canvas `(width, height)`.
/// - `u64` - Owning document identifier for sharded cache lookups.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or Smart Object render error.
pub(crate) fn shift_layer_by(
    layer: &mut Layer,
    dx: i32,
    dy: i32,
    dims: (u32, u32),
    doc_id: u64,
) -> Result<(), String> {
    if dx == 0 && dy == 0 {
        return Ok(());
    }
    let move_mat: [[f64; 3]; 3] = [
        [1.0, 0.0, f64::from(dx)],
        [0.0, 1.0, f64::from(dy)],
        [0.0, 0.0, 1.0],
    ];
    let output: Rgba32FImage = if let Some(smart) = layer.smart_object.as_mut() {
        let combined: [[f64; 3]; 3] = mat3_mul(move_mat, smart.get_transform());
        smart.set_transform(combined);
        smart.render_to_canvas_for_doc(doc_id, dims)?
    } else {
        let source: &Rgba32FImage = layer.get_image();
        let mut shifted: Rgba32FImage = Rgba32FImage::new(dims.0, dims.1);
        for y in 0..dims.1 {
            for x in 0..dims.0 {
                let sx: i64 = i64::from(x) - i64::from(dx);
                let sy: i64 = i64::from(y) - i64::from(dy);
                if sx >= 0 && sy >= 0 && sx < i64::from(dims.0) && sy < i64::from(dims.1) {
                    shifted.put_pixel(x, y, *source.get_pixel(sx as u32, sy as u32));
                }
            }
        }
        shifted
    };
    if layer.get_mask_linked() {
        layer.map_mask(|plane: &ImageBuffer<Luma<f32>, &[f32]>| {
            ImageBuffer::from_fn(dims.0, dims.1, |x: u32, y: u32| {
                let sx: i64 = i64::from(x) - i64::from(dx);
                let sy: i64 = i64::from(y) - i64::from(dy);
                if (0..i64::from(dims.0)).contains(&sx) && (0..i64::from(dims.1)).contains(&sy) {
                    *plane.get_pixel(sx as u32, sy as u32)
                } else {
                    Luma([1.0])
                }
            })
        })?;
    }
    layer.set_image(Arc::new(output));
    let pos: (i32, i32) = layer.get_position();
    layer.set_position((pos.0.saturating_add(dx), pos.1.saturating_add(dy)));
    Ok(())
}

/// Captures the current document layer states into a named [`LayerComp`], replacing any existing comp with the same name.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `String` - Unique Layer Comp name.
/// - `String` - Optional comment note.
/// - `bool` - Capture layer visibility flag.
/// - `bool` - Capture layer position offset flag.
/// - `bool` - Capture layer opacity, blend mode, and style visibility flag.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_save_layer_comp(
    state: &mut State,
    name: String,
    comment: String,
    capture_visibility: bool,
    capture_position: bool,
    capture_appearance: bool,
) -> Result<(), String> {
    validate_name(&name)?;
    if comment.len() > MAX_COMP_COMMENT_BYTES {
        return Err(ERROR_LAYER_COMP_INVALID.to_owned());
    }
    let entries: Vec<LayerCompEntry> = state
        .get_layers()
        .iter()
        .map(|layer: &Layer| {
            LayerCompEntry::new(
                layer.get_name_ref().to_owned(),
                layer.get_visible(),
                layer.get_position(),
                layer.get_opacity(),
                layer.get_blend(),
                layer.get_style_visible(),
            )
        })
        .collect();
    let comp: LayerComp = LayerComp::new(
        name.clone(),
        comment,
        capture_visibility,
        capture_position,
        capture_appearance,
        entries,
    );
    comp.validate()?;
    let comps: &mut Vec<LayerComp> = state.get_mut_layer_comps();
    if let Some(pos) = comps
        .iter()
        .position(|existing: &LayerComp| existing.get_name() == name.as_str())
    {
        comps[pos] = comp;
    } else {
        if comps.len() >= MAX_LAYER_COMPS {
            return Err(ERROR_LAYER_COMP_LIMIT.to_owned());
        }
        comps.push(comp);
    }
    Ok(())
}

/// Restores layer visibility, position, opacity, blend mode, and style visibility from a named [`LayerComp`].
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&str` - Layer Comp name to apply.
/// - `u64` - Owning document identifier for sharded cache lookups.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or missing-comp error.
pub(crate) fn apply_restore_layer_comp(
    state: &mut State,
    name: &str,
    doc_id: u64,
) -> Result<(), String> {
    let comp: LayerComp = state
        .get_layer_comps()
        .iter()
        .find(|c: &&LayerComp| c.get_name() == name)
        .cloned()
        .ok_or_else(|| ERROR_LAYER_COMP_MISSING.to_owned())?;
    let dims: (u32, u32) = state.dimensions();
    let exact_order: bool = comp.get_entries().len() == state.get_layers().len()
        && comp
            .get_entries()
            .iter()
            .zip(state.get_layers().iter())
            .all(|(entry, layer): (&LayerCompEntry, &Layer)| {
                entry.get_layer_name() == layer.get_name_ref()
            });
    let cap_vis: bool = comp.get_capture_visibility();
    let cap_pos: bool = comp.get_capture_position();
    let cap_app: bool = comp.get_capture_appearance();
    if exact_order {
        for (layer, entry) in state
            .get_mut_layers()
            .iter_mut()
            .zip(comp.get_entries().iter())
        {
            if cap_vis {
                layer.set_visible(entry.get_visible());
            }
            if cap_pos {
                let cur: (i32, i32) = layer.get_position();
                let target: (i32, i32) = entry.get_position();
                let dx: i32 = target.0.saturating_sub(cur.0);
                let dy: i32 = target.1.saturating_sub(cur.1);
                shift_layer_by(layer, dx, dy, dims, doc_id)?;
                layer.set_position(target);
            }
            if cap_app {
                layer.set_opacity(entry.get_opacity());
                layer.set_blend(entry.get_blend());
                layer.set_style_visible(entry.get_style_visible());
            }
        }
    } else {
        let mut used: Vec<bool> = vec![false; comp.get_entries().len()];
        for layer in state.get_mut_layers().iter_mut() {
            let found: Option<usize> = comp.get_entries().iter().enumerate().position(
                |(idx, entry): (usize, &LayerCompEntry)| {
                    !used[idx] && entry.get_layer_name() == layer.get_name_ref()
                },
            );
            let Some(ei) = found else {
                continue;
            };
            used[ei] = true;
            let entry: &LayerCompEntry = &comp.get_entries()[ei];
            if cap_vis {
                layer.set_visible(entry.get_visible());
            }
            if cap_pos {
                let cur: (i32, i32) = layer.get_position();
                let target: (i32, i32) = entry.get_position();
                let dx: i32 = target.0.saturating_sub(cur.0);
                let dy: i32 = target.1.saturating_sub(cur.1);
                shift_layer_by(layer, dx, dy, dims, doc_id)?;
                layer.set_position(target);
            }
            if cap_app {
                layer.set_opacity(entry.get_opacity());
                layer.set_blend(entry.get_blend());
                layer.set_style_visible(entry.get_style_visible());
            }
        }
    }
    Ok(())
}

/// Removes a named [`LayerComp`] from the document state.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&str` - Layer Comp name to remove.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or missing-comp error.
pub(crate) fn apply_remove_layer_comp(state: &mut State, name: &str) -> Result<(), String> {
    let comps: &mut Vec<LayerComp> = state.get_mut_layer_comps();
    let pos: usize = comps
        .iter()
        .position(|c: &LayerComp| c.get_name() == name)
        .ok_or_else(|| ERROR_LAYER_COMP_MISSING.to_owned())?;
    comps.remove(pos);
    Ok(())
}
