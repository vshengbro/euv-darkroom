use super::*;

/// Dispatches all 30 Wave 4 Photoshop Engine tools (LayerGroups, Blend-If, Mask Props, Vector, Text, Smart Objects, Brushes, Retouch, Selections, Warps, Layout).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_document_pro(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_LAYER_CREATE_GROUP => Some(layer_create_group(engine, sid, args)),
        TOOL_LAYER_UNGROUP => Some(layer_ungroup(engine, sid, args)),
        TOOL_LAYER_SET_GROUP_PROPS => Some(layer_set_group_props(engine, sid, args)),
        TOOL_LAYER_SET_BLEND_IF => Some(layer_set_blend_if(engine, sid, args)),
        TOOL_MASK_SET_PROPERTIES => Some(mask_set_properties(engine, sid, args)),
        TOOL_VECTOR_ADD_SHAPE => Some(vector_add_shape(engine, sid, args)),
        TOOL_VECTOR_SET_MASK => Some(vector_set_mask(engine, sid, args)),
        TOOL_VECTOR_STROKE_PATH => Some(vector_stroke_path(engine, sid, args)),
        TOOL_VECTOR_PATH_TO_SELECTION => Some(vector_path_to_selection(engine, sid, args)),
        TOOL_TEXT_ADD_LAYER => Some(text_add_layer(engine, sid, args)),
        TOOL_TEXT_UPDATE_LAYER => Some(text_update_layer(engine, sid, args)),
        TOOL_TEXT_RASTERIZE_LAYER => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::RasterizeTextLayer)?;
            Ok(photo::layers_json(doc))
        })),
        TOOL_SMART_CONVERT_LAYER => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::ConvertToSmartObject)?;
            Ok(smart_summary_json(doc))
        })),
        TOOL_SMART_ADD_FILTER => Some(smart_add_filter(engine, sid, args)),
        TOOL_SMART_UPDATE_FILTER => Some(smart_update_filter(engine, sid, args)),
        TOOL_SMART_REMOVE_FILTER => Some(smart_remove_filter(engine, sid, args)),
        TOOL_SMART_RASTERIZE_LAYER => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::RasterizeSmartObject)?;
            Ok(photo::layers_json(doc))
        })),
        TOOL_PAINT_BRUSH_PRESET_STROKE => Some(paint_brush_preset_stroke(engine, sid, args)),
        TOOL_PAINT_FLOOD_FILL => Some(paint_flood_fill(engine, sid, args)),
        TOOL_PAINT_MIXER_BRUSH => Some(paint_mixer_brush(engine, sid, args)),
        TOOL_PAINT_PATTERN_STAMP => Some(paint_pattern_stamp(engine, sid, args)),
        TOOL_RETOUCH_CONTENT_AWARE_FILL => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::ContentAwareFill)?;
            Ok(photo::layers_json(doc))
        })),
        TOOL_SELECT_QUICK => Some(select_quick(engine, sid, args)),
        TOOL_SELECT_SUBJECT => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::SelectSubject)?;
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_HAS_SELECTION.to_string(),
                Value::Bool(doc.selection().is_some()),
            );
            Ok(Value::Object(out))
        })),
        TOOL_SELECT_EDGE_DECONTAMINATE => Some(select_edge_decontaminate(engine, sid, args)),
        TOOL_TRANSFORM_MESH_WARP => Some(transform_mesh_warp(engine, sid, args)),
        TOOL_TRANSFORM_PUPPET_WARP => Some(transform_puppet_warp(engine, sid, args)),
        TOOL_LAYOUT_SET_GUIDES => Some(layout_set_guides(engine, sid, args)),
        TOOL_LAYOUT_ADD_ARTBOARD => Some(layout_add_artboard(engine, sid, args)),
        TOOL_LAYOUT_ADD_SLICE => Some(layout_add_slice(engine, sid, args)),
        TOOL_COMP_SAVE => Some(comp_save(engine, sid, args)),
        TOOL_COMP_APPLY => Some(comp_apply(engine, sid, args)),
        TOOL_COMP_REMOVE => Some(comp_remove(engine, sid, args)),
        TOOL_COMP_LIST => Some(comp_list(engine, sid)),
        TOOL_LAYER_SET_STYLE_VISIBLE => Some(layer_set_style_visible(engine, sid, args)),
        TOOL_SELECT_COLOR_RANGE => Some(select_color_range_pro(engine, sid, args)),
        TOOL_SELECT_LUMINOSITY_RANGE => Some(select_luminosity_range_pro(engine, sid, args)),
        TOOL_SELECT_FOCUS_AREA => Some(select_focus_area_pro(engine, sid, args)),
        TOOL_FILTER_HIGH_PASS => Some(filter_high_pass(engine, sid, args)),
        TOOL_FILTER_MOTION_BLUR => Some(filter_motion_blur(engine, sid, args)),
        TOOL_FILTER_RADIAL_BLUR => Some(filter_radial_blur(engine, sid, args)),
        TOOL_FILTER_DISPLACEMENT_MAP => Some(filter_displacement_map(engine, sid, args)),
        TOOL_TRANSFORM_PERSPECTIVE_WARP => Some(transform_perspective_warp(engine, sid, args)),
        TOOL_RETOUCH_CLONE_STAMP_STROKE => Some(retouch_clone_stamp_stroke(engine, sid, args)),
        TOOL_RETOUCH_HEALING_BRUSH_STROKE => Some(retouch_healing_brush_stroke(engine, sid, args)),
        TOOL_RETOUCH_FREQUENCY_SEPARATION => Some(retouch_frequency_separation(engine, sid, args)),
        TOOL_RETOUCH_MATCH_COLOR => Some(retouch_match_color(engine, sid, args)),
        TOOL_PAINT_GRADIENT_FILL_PRO => Some(paint_gradient_fill_pro(engine, sid, args)),
        TOOL_FILTER_LENS_BLUR => Some(filter_lens_blur(engine, sid, args)),
        TOOL_FILTER_MINIMUM => Some(filter_minimum(engine, sid, args)),
        TOOL_FILTER_MAXIMUM => Some(filter_maximum(engine, sid, args)),
        TOOL_INSPECT_LAYER_OPAQUE_BOUNDS => Some(inspect_layer_opaque_bounds(engine, sid, args)),
        TOOL_EXPORT_ARTBOARDS => Some(export_named_regions(engine, sid, args, true)),
        TOOL_EXPORT_SLICES => Some(export_named_regions(engine, sid, args, false)),
        _ => None,
    }
}

/// Serializes all [`LayerGroup`] entries in a photo [`Document`] to JSON.
///
/// # Arguments
/// - `&Document` - Photo document.
///
/// # Returns
/// `Value` - JSON array of group descriptors.
fn groups_json(doc: &Document) -> Value {
    let items: Vec<Value> = doc
        .groups()
        .iter()
        .map(|g: &LayerGroup| {
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_GROUP_ID.to_string(), Value::from(g.get_id()));
            m.insert(K_NAME.to_string(), Value::String(g.get_name_ref().clone()));
            m.insert(
                K_PARENT_GROUP_ID.to_string(),
                g.get_parent_group_id().map_or(Value::Null, Value::from),
            );
            m.insert(K_VISIBLE.to_string(), Value::Bool(g.get_visible()));
            m.insert(K_EXPANDED.to_string(), Value::Bool(g.get_expanded()));
            m.insert(K_OPACITY.to_string(), Value::from(g.get_opacity()));
            m.insert(
                K_BLEND.to_string(),
                Value::String(g.get_blend().key().to_string()),
            );
            m.insert(K_CLIPPED.to_string(), Value::Bool(g.get_clipped()));
            m.insert(K_HAS_MASK.to_string(), Value::Bool(g.mask().is_some()));
            m.insert(
                K_MASK_ENABLED.to_string(),
                Value::Bool(g.get_mask_enabled()),
            );
            Value::Object(m)
        })
        .collect();
    Value::Array(items)
}

/// Serializes Smart Object filter count and active layer info.
///
/// # Arguments
/// - `&Document` - Photo document.
///
/// # Returns
/// `Value` - JSON object with `active`, `filter_count`, and `layers`.
fn smart_summary_json(doc: &Document) -> Value {
    let count: usize = doc
        .layers()
        .get(doc.active())
        .and_then(|l: &Layer| l.get_smart_object())
        .map_or(0, |so: &SmartObject| so.get_filters().len());
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
    out.insert(K_FILTER_COUNT.to_string(), Value::from(count));
    out.insert(K_LAYERS.to_string(), photo::layers_json(doc));
    Value::Object(out)
}

/// Creates a hierarchical [`LayerGroup`] around specified layer indices.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, optional `layer_indices`, optional `parent_group_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Created group ID and groups summary.
fn layer_create_group(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let indices: Vec<usize> = match args.get(K_LAYER_INDICES) {
        Some(v) => validation::deserialize_at(v, K_LAYER_INDICES)?,
        None => Vec::new(),
    };
    let parent_id: Option<u32> = match args.get(K_PARENT_GROUP_ID) {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .and_then(|n: u64| u32::try_from(n).ok())
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_PARENT_GROUP_ID}"))?,
        ),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let before: BTreeSet<u32> = doc
            .groups()
            .iter()
            .map(|g: &LayerGroup| g.get_id())
            .collect();
        doc.edit(Edit::CreateGroup(name, indices, parent_id))?;
        let created_id: u32 = doc
            .groups()
            .iter()
            .map(|g: &LayerGroup| g.get_id())
            .find(|id: &u32| !before.contains(id))
            .or_else(|| doc.groups().last().map(|g: &LayerGroup| g.get_id()))
            .unwrap_or(0);
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_GROUP_ID.to_string(), Value::from(created_id));
        out.insert(K_GROUP_COUNT.to_string(), Value::from(doc.groups().len()));
        out.insert(K_GROUPS.to_string(), groups_json(doc));
        Ok(Value::Object(out))
    })
}

/// Dissolves a hierarchical [`LayerGroup`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`group_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated groups summary.
fn layer_ungroup(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let group_id: u32 = req_u32(args, K_GROUP_ID)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Ungroup(group_id))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_GROUP_COUNT.to_string(), Value::from(doc.groups().len()));
        out.insert(K_GROUPS.to_string(), groups_json(doc));
        Ok(Value::Object(out))
    })
}

/// Updates properties, expansion state, or coverage mask on an existing [`LayerGroup`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`group_id`, optional group properties, `toggle_expanded`, `mask_action`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated groups summary.
fn layer_set_group_props(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let group_id: u32 = req_u32(args, K_GROUP_ID)?;
    let mut props: GroupProps = GroupProps::default();
    let mut has_props: bool = false;
    if let Some(name) = opt_str(args, K_NAME) {
        props.set_name(Some(name.to_string()));
        has_props = true;
    }
    if let Some(parent_v) = args.get(K_PARENT_GROUP_ID) {
        if parent_v.is_null() {
            props.set_parent_group_id(Some(None));
        } else {
            let pid: u32 = parent_v
                .as_u64()
                .and_then(|n: u64| u32::try_from(n).ok())
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_PARENT_GROUP_ID}"))?;
            props.set_parent_group_id(Some(Some(pid)));
        }
        has_props = true;
    }
    if let Some(vis) = args.get(K_VISIBLE).and_then(Value::as_bool) {
        props.set_visible(Some(vis));
        has_props = true;
    }
    if let Some(op) = args.get(K_OPACITY).and_then(Value::as_f64) {
        props.set_opacity(Some(op as f32));
        has_props = true;
    }
    if let Some(blend_str) = opt_str(args, K_BLEND) {
        props.set_blend(Some(parse_doc_blend(blend_str)?));
        has_props = true;
    }
    if let Some(clipped) = args.get(K_CLIPPED).and_then(Value::as_bool) {
        props.set_clipped(Some(clipped));
        has_props = true;
    }
    let toggle_expanded: bool = opt_bool(args, K_TOGGLE_EXPANDED, false);
    let mask_op: Option<GroupMaskOp> = match opt_str(args, K_MASK_ACTION) {
        Some(V_REVEAL_ALL) => Some(GroupMaskOp::RevealAll),
        Some(V_HIDE_ALL) => Some(GroupMaskOp::HideAll),
        Some(V_REVEAL_SEL) => Some(GroupMaskOp::RevealSelection),
        Some(V_HIDE_SELECTION) => Some(GroupMaskOp::HideSelection),
        Some(V_TOGGLE) => Some(GroupMaskOp::Toggle),
        Some(V_INVERT) => Some(GroupMaskOp::Invert),
        Some(V_REMOVE) => Some(GroupMaskOp::Remove),
        Some(other) => return Err(format!("{ERR_INVALID_ARG}: {other}")),
        None => None,
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let backup: Document = doc.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if has_props {
                doc.edit(Edit::SetGroupProps(group_id, props))?;
            }
            if toggle_expanded {
                doc.edit(Edit::ToggleGroupExpanded(group_id))?;
            }
            if let Some(op) = mask_op {
                doc.edit(Edit::GroupMaskAction(group_id, op))?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *doc = backup;
            return Err(err);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_GROUP_ID.to_string(), Value::from(group_id));
        out.insert(K_GROUPS.to_string(), groups_json(doc));
        Ok(Value::Object(out))
    })
}

/// Sets or clears full source + underlying Gray/R/G/B Blend-If configuration on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`config` or `gray_this_layer`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn layer_set_blend_if(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let cfg: Option<BlendIfConfig> = if let Some(raw) = args.get(K_CONFIG) {
        if raw.is_null() {
            None
        } else {
            Some(validation::deserialize_with_defaults(raw, K_CONFIG)?)
        }
    } else if let Some(raw) = args.get(K_GRAY_THIS_LAYER) {
        if raw.is_null() {
            None
        } else {
            Some(BlendIfConfig::from_gray_this_layer(parse_rgba(raw)?))
        }
    } else {
        None
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SetBlendIfConfig(cfg))?;
        Ok(photo::layers_json(doc))
    })
}

/// Sets non-destructive mask density, feather radius and linked flag atomically on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`density`, `feather`, `linked`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated mask properties summary.
fn mask_set_properties(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let density: Option<f32> = args
        .get(K_DENSITY)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32);
    let feather: Option<f32> = args
        .get(K_FEATHER)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32);
    let linked: Option<bool> = args.get(K_LINKED).and_then(Value::as_bool);
    if density.is_none() && feather.is_none() && linked.is_none() {
        return Err(ERR_MISSING_MASK_PROP.to_string());
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let backup: Document = doc.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if let Some(d) = density {
                doc.edit(Edit::SetMaskDensity(d))?;
            }
            if let Some(f) = feather {
                doc.edit(Edit::SetMaskFeather(f))?;
            }
            if let Some(l) = linked {
                doc.edit(Edit::SetMaskLinked(l))?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *doc = backup;
            return Err(err);
        }
        let active: &Layer = &doc.layers()[doc.active()];
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(
            K_DENSITY.to_string(),
            Value::from(active.get_mask_density()),
        );
        out.insert(
            K_FEATHER.to_string(),
            Value::from(active.get_mask_feather()),
        );
        out.insert(K_LINKED.to_string(), Value::Bool(active.get_mask_linked()));
        Ok(Value::Object(out))
    })
}

/// Constructs a [`VectorPath`] from a `VectorPrimitive` JSON object (`rect`, `ellipse`, `polygon`).
///
/// # Arguments
/// - `&Value` - Primitive descriptor object.
///
/// # Returns
/// `Result<VectorPath, String>` - Built vector path or validation error.
fn build_primitive_path(raw: &Value) -> Result<VectorPath, String> {
    let kind: &str = req_str(raw, K_KIND)?;
    match kind {
        V_RECT => {
            let x: f32 = req_f32(raw, "x")?;
            let y: f32 = req_f32(raw, "y")?;
            let w: f32 = req_f32(raw, K_WIDTH)?;
            let h: f32 = req_f32(raw, K_HEIGHT)?;
            Ok(VectorPath::rect(x, y, w, h))
        }
        V_ELLIPSE => {
            let cx: f32 = req_f32(raw, "cx")?;
            let cy: f32 = req_f32(raw, "cy")?;
            let rx: f32 = req_f32(raw, "rx")?;
            let ry: f32 = req_f32(raw, "ry")?;
            Ok(VectorPath::ellipse(cx, cy, rx, ry))
        }
        V_POLYGON => {
            let verts_val: &Value = raw
                .get(K_VERTICES)
                .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_VERTICES}"))?;
            let verts: Vec<(f32, f32)> = parse_points_f32(verts_val)?;
            let closed: bool = opt_bool(raw, K_CLOSED, true);
            Ok(VectorPath::polygon(&verts, closed))
        }
        other => Err(format!("{ERR_INVALID_ARG}: {other}")),
    }
}

/// Resolves a [`VectorPath`] from either `path` or `primitive` arguments.
///
/// # Arguments
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Result<VectorPath, String>` - Resolved path or missing-argument error.
fn resolve_vector_path(args: &Value) -> Result<VectorPath, String> {
    if let Some(raw_path) = args.get(K_PATH) {
        validation::deserialize_at(raw_path, K_PATH)
    } else if let Some(prim) = args.get(K_PRIMITIVE) {
        build_primitive_path(prim)
    } else {
        Err(ERR_MISSING_VECTOR_PATH.to_string())
    }
}

/// Appends a non-destructive vector shape layer to the photo document.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, `shape` or `primitive` + styling).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn vector_add_shape(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(V_DEFAULT_SHAPE_NAME)
        .to_string();
    let shape: ShapeLayer = if let Some(raw_shape) = args.get(K_SHAPE) {
        validation::deserialize_with_defaults(raw_shape, K_SHAPE)?
    } else if let Some(prim) = args.get(K_PRIMITIVE) {
        let vp: VectorPath = build_primitive_path(prim)?;
        let fill_color: Option<[f32; 4]> = match args.get(K_FILL_COLOR) {
            None | Some(Value::Null) => None,
            Some(v) => Some(parse_rgba(v)?),
        };
        let stroke_color: Option<[f32; 4]> = match args.get(K_STROKE_COLOR) {
            None | Some(Value::Null) => None,
            Some(v) => Some(parse_rgba(v)?),
        };
        let stroke_width: f32 = opt_f32(args, K_STROKE_WIDTH, 1.0);
        let mut s: ShapeLayer = ShapeLayer::from_path(vp, fill_color, stroke_color, stroke_width);
        if let Some(eo) = args.get(K_EVEN_ODD).and_then(Value::as_bool) {
            s.set_even_odd(eo);
        }
        s
    } else {
        return Err(ERR_MISSING_VECTOR_PATH.to_string());
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::AddShapeLayer(name, shape))?;
        Ok(photo::layers_json(doc))
    })
}

/// Sets or clears a resolution-independent [`VectorMask`] on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`mask`, or `primitive` + optional flags).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn vector_set_mask(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let vmask: Option<VectorMask> = if let Some(raw_mask) = args.get(K_MASK) {
        if raw_mask.is_null() {
            None
        } else {
            Some(validation::deserialize_with_defaults(raw_mask, K_MASK)?)
        }
    } else if let Some(prim) = args.get(K_PRIMITIVE) {
        let vp: VectorPath = build_primitive_path(prim)?;
        let mut vm: VectorMask = VectorMask::from_path(vp);
        if let Some(en) = args.get(K_ENABLED).and_then(Value::as_bool) {
            vm.set_enabled(en);
        }
        if let Some(inv) = args.get(K_INVERTED).and_then(Value::as_bool) {
            vm.set_inverted(inv);
        }
        if let Some(f) = args.get(K_FEATHER).and_then(Value::as_f64) {
            vm.set_feather(f as f32);
        }
        if let Some(d) = args.get(K_DENSITY).and_then(Value::as_f64) {
            vm.set_density(d as f32);
        }
        if let Some(eo) = args.get(K_EVEN_ODD).and_then(Value::as_bool) {
            vm.set_even_odd(eo);
        }
        Some(vm)
    } else {
        None
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SetVectorMask(vmask))?;
        Ok(photo::layers_json(doc))
    })
}

/// Strokes a cubic Bezier [`VectorPath`] onto the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`path` or `primitive`, `width`, `color`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn vector_stroke_path(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let vp: VectorPath = resolve_vector_path(args)?;
    let width: f32 = opt_f32(args, K_WIDTH, 2.0);
    let color: [f32; 4] = match args.get(K_COLOR) {
        Some(v) => parse_rgba(v)?,
        None => [1.0, 1.0, 1.0, 1.0],
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::StrokePath(vp, width, color))?;
        Ok(photo::layers_json(doc))
    })
}

/// Converts a cubic Bezier [`VectorPath`] into a soft supersampled selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`path` or `primitive`, optional `op`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Selection status JSON.
fn vector_path_to_selection(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let vp: VectorPath = resolve_vector_path(args)?;
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::PathToSelection(vp, op))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_HAS_SELECTION.to_string(),
            Value::Bool(doc.selection().is_some()),
        );
        Ok(Value::Object(out))
    })
}

/// Appends a non-destructive editable text layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, `text`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn text_add_layer(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(V_DEFAULT_TEXT_NAME)
        .to_string();
    let raw: &Value = args
        .get(K_TEXT)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TEXT}"))?;
    let data: TextLayerData = validation::deserialize_with_defaults(raw, K_TEXT)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::AddTextLayer(name, data))?;
        Ok(photo::layers_json(doc))
    })
}

/// Updates typography and copy on the active editable text layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`text`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn text_update_layer(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_TEXT)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TEXT}"))?;
    let data: TextLayerData = validation::deserialize_with_defaults(raw, K_TEXT)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::UpdateTextLayer(data))?;
        Ok(photo::layers_json(doc))
    })
}

/// Deserializes a [`SmartFilter`] with default `blend`, `opacity`, and `enabled` fields when omitted.
///
/// # Arguments
/// - `&Value` - Candidate SmartFilter JSON object.
/// - `&str` - Field path for error reporting.
///
/// # Returns
/// `Result<SmartFilter, String>` - Deserialized filter or pinpoint error.
fn parse_smart_filter(raw: &Value, path: &str) -> Result<SmartFilter, String> {
    let obj: &Map<String, Value> = raw
        .as_object()
        .ok_or_else(|| format!("{ERR_INVALID_ARG}: {path}"))?;
    let mut patched: Map<String, Value> = obj.clone();
    if !patched.contains_key(K_BLEND) {
        patched.insert(
            K_BLEND.to_string(),
            Value::String(Blend::Normal.key().to_string()),
        );
    }
    if !patched.contains_key(K_OPACITY) {
        patched.insert(K_OPACITY.to_string(), Value::from(1.0));
    }
    if !patched.contains_key(K_ENABLED) {
        patched.insert(K_ENABLED.to_string(), Value::Bool(true));
    }
    validation::deserialize_at(&Value::Object(patched), path)
}

/// Appends a re-editable [`SmartFilter`] to the active Smart Object layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`filter`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated Smart Object summary.
fn smart_add_filter(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_FILTER)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_FILTER}"))?;
    let filter: SmartFilter = parse_smart_filter(raw, K_FILTER)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::AddSmartFilter(filter))?;
        Ok(smart_summary_json(doc))
    })
}

/// Updates an existing [`SmartFilter`] at `index` on the active Smart Object layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`index`, `filter`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated Smart Object summary.
fn smart_update_filter(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let index: usize = req_u32(args, K_INDEX)? as usize;
    let raw: &Value = args
        .get(K_FILTER)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_FILTER}"))?;
    let filter: SmartFilter = parse_smart_filter(raw, K_FILTER)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::UpdateSmartFilter(index, filter))?;
        Ok(smart_summary_json(doc))
    })
}

/// Removes an existing [`SmartFilter`] at `index` on the active Smart Object layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`index`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated Smart Object summary.
fn smart_remove_filter(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let index: usize = req_u32(args, K_INDEX)? as usize;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::RemoveSmartFilter(index))?;
        Ok(smart_summary_json(doc))
    })
}

/// Paints a commercial [`BrushPreset`] stroke with parallel tiled dab rasterization.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`points`, `color`, `tool`, `preset`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn paint_brush_preset_stroke(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts_val: &Value = args
        .get(K_POINTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_POINTS}"))?;
    let points: Vec<(f32, f32)> = parse_points_f32(pts_val)?;
    let color: [f32; 4] = match args.get(K_COLOR) {
        Some(v) => parse_rgba(v)?,
        None => [1.0, 1.0, 1.0, 1.0],
    };
    let tool: RetouchBrush = match args.get(K_TOOL) {
        Some(v) => validation::deserialize_at(v, K_TOOL)?,
        None => RetouchBrush::Brush,
    };
    let preset: BrushPreset = match args.get(K_PRESET) {
        Some(v) => validation::deserialize_with_defaults(v, K_PRESET)?,
        None => BrushPreset::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::BrushStroke(points, color, preset, tool))?;
        Ok(photo::layers_json(doc))
    })
}

/// Flood-fills matching pixels from seed `(x, y)` within tolerance.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`x`, `y`, `color`, `tolerance`, `contiguous`, `opacity`, `blend`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn paint_flood_fill(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let color_val: &Value = args
        .get(K_COLOR)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_COLOR}"))?;
    let color: [f32; 4] = parse_rgba(color_val)?;
    let tolerance: f32 = opt_f32(args, K_TOLERANCE, 0.1);
    let contiguous: bool = opt_bool(args, K_CONTIGUOUS, true);
    let opacity: f32 = opt_f32(args, K_OPACITY, 1.0);
    let blend: Blend = match opt_str(args, K_BLEND) {
        Some(b) => parse_doc_blend(b)?,
        None => Blend::Normal,
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::FloodFill(
            (x, y),
            color,
            tolerance,
            contiguous,
            opacity,
            blend,
        ))?;
        Ok(photo::layers_json(doc))
    })
}

/// Paints with a wet paint-reservoir Mixer Brush carrying and blending canvas pigments.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`points`, `config`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn paint_mixer_brush(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts_val: &Value = args
        .get(K_POINTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_POINTS}"))?;
    let points: Vec<(f32, f32)> = parse_points_f32(pts_val)?;
    let config: MixerBrushConfig = match args.get(K_CONFIG) {
        Some(v) => validation::deserialize_with_defaults(v, K_CONFIG)?,
        None => MixerBrushConfig::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MixerBrush(points, config))?;
        Ok(photo::layers_json(doc))
    })
}

/// Stamps a repeating RGBA tile pattern along a brush stroke.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`points`, `preset`, `width`, `height`, `pixels`, `scale`, `offset`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn paint_pattern_stamp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts_val: &Value = args
        .get(K_POINTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_POINTS}"))?;
    let points: Vec<(f32, f32)> = parse_points_f32(pts_val)?;
    let preset: BrushPreset = match args.get(K_PRESET) {
        Some(v) => validation::deserialize_with_defaults(v, K_PRESET)?,
        None => BrushPreset::default(),
    };
    let width: u32 = req_u32(args, K_WIDTH)?;
    let height: u32 = req_u32(args, K_HEIGHT)?;
    let pixels_val: &Value = args
        .get(K_PIXELS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PIXELS}"))?;
    let pixels: Vec<[f32; 4]> = validation::deserialize_at(pixels_val, K_PIXELS)?;
    let scale: f32 = opt_f32(args, K_SCALE, 1.0);
    let offset: (f32, f32) = match args.get(K_OFFSET) {
        Some(v) => validation::deserialize_at(v, K_OFFSET)?,
        None => (0.0, 0.0),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::PatternStamp(
            points, preset, width, height, pixels, scale, offset,
        ))?;
        Ok(photo::layers_json(doc))
    })
}

/// Runs stroke-seeded OKLab edge-aware Quick Selection region growing.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`points`, `radius`, `op`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Selection status JSON.
fn select_quick(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts_val: &Value = args
        .get(K_POINTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_POINTS}"))?;
    let points: Vec<(f32, f32)> = parse_points_f32(pts_val)?;
    let radius: f32 = opt_f32(args, K_RADIUS, 8.0);
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::QuickSelect(points, radius, op))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_HAS_SELECTION.to_string(),
            Value::Bool(doc.selection().is_some()),
        );
        Ok(Value::Object(out))
    })
}

/// Decontaminates background color fringe along semi-transparent or masked edges.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`amount`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn select_edge_decontaminate(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let amount: f32 = opt_f32(args, K_AMOUNT, 0.5);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::EdgeDecontaminate(amount))?;
        Ok(photo::layers_json(doc))
    })
}

/// Warps the active layer via a bicubic Catmull-Rom control point grid.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`cols`, `rows`, `control_points`, `filter`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn transform_mesh_warp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let cols: u32 = req_u32(args, K_COLS)?;
    let rows: u32 = req_u32(args, K_ROWS)?;
    let pts_val: &Value = args
        .get(K_CONTROL_POINTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CONTROL_POINTS}"))?;
    let control_points: Vec<(f32, f32)> = parse_points_f32(pts_val)?;
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MeshWarp(cols, rows, control_points, filter))?;
        Ok(photo::layers_json(doc))
    })
}

/// Deforms the active layer via Rigid Moving Least Squares control pins.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`pins`, `stiffness`, `filter`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn transform_puppet_warp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pins_val: &Value = args
        .get(K_PINS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PINS}"))?;
    let pins: Vec<((f32, f32), (f32, f32))> = validation::deserialize_at(pins_val, K_PINS)?;
    let stiffness: f32 = opt_f32(args, K_STIFFNESS, 1.0);
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::PuppetWarp(pins, stiffness, filter))?;
        Ok(photo::layers_json(doc))
    })
}

/// Updates layout guides and optional grid overlay atomically.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clear`, `remove_index`, `guides`, `grid`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated guides and grid configuration.
fn layout_set_guides(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clear: bool = opt_bool(args, V_CLEAR, false);
    let remove_index: Option<usize> = args
        .get(K_REMOVE_INDEX)
        .and_then(Value::as_u64)
        .map(|n: u64| n as usize);
    let mut guides: Vec<Guide> = Vec::new();
    if let Some(arr) = args.get(K_GUIDES).and_then(Value::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let mut obj: Map<String, Value> = item
                .as_object()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_GUIDES}[{idx}]"))?
                .clone();
            if !obj.contains_key(K_COLOR) {
                obj.insert(
                    K_COLOR.to_string(),
                    to_value(DEFAULT_GUIDE_COLOR).unwrap_or(Value::Null),
                );
            }
            let g: Guide =
                validation::deserialize_at(&Value::Object(obj), &format!("{K_GUIDES}[{idx}]"))?;
            guides.push(g);
        }
    }
    let grid: Option<GridConfig> = match args.get(K_GRID) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_GRID)?),
        None => None,
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let backup: Document = doc.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if clear {
                doc.edit(Edit::ClearGuides)?;
            }
            if let Some(idx) = remove_index {
                doc.edit(Edit::RemoveGuide(idx))?;
            }
            for g in guides {
                doc.edit(Edit::AddGuide(g))?;
            }
            if let Some(cfg) = grid {
                doc.edit(Edit::SetGridConfig(cfg))?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *doc = backup;
            return Err(err);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_GUIDE_COUNT.to_string(), Value::from(doc.guides().len()));
        out.insert(
            K_GUIDES.to_string(),
            to_value(doc.guides()).unwrap_or(Value::Null),
        );
        out.insert(
            K_GRID.to_string(),
            to_value(doc.grid()).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Adds or removes a named artboard frame on the document canvas.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`artboard` or `remove_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated artboards list.
fn layout_add_artboard(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let remove_id: Option<u32> = args
        .get(K_REMOVE_ID)
        .and_then(Value::as_u64)
        .and_then(|n: u64| u32::try_from(n).ok());
    let artboard: Option<Artboard> = match args.get(K_ARTBOARD) {
        Some(v) => {
            let mut obj: Map<String, Value> = v
                .as_object()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_ARTBOARD}"))?
                .clone();
            if !obj.contains_key(K_BACKGROUND) {
                obj.insert(K_BACKGROUND.to_string(), Value::Null);
            }
            Some(validation::deserialize_at(&Value::Object(obj), K_ARTBOARD)?)
        }
        None => None,
    };
    if remove_id.is_none() && artboard.is_none() {
        return Err(ERR_MISSING_ARTBOARD_ARG.to_string());
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let backup: Document = doc.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if let Some(id) = remove_id {
                doc.edit(Edit::RemoveArtboard(id))?;
            }
            if let Some(ab) = artboard {
                doc.edit(Edit::AddArtboard(ab))?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *doc = backup;
            return Err(err);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_ARTBOARD_COUNT.to_string(),
            Value::from(doc.artboards().len()),
        );
        out.insert(
            K_ARTBOARDS.to_string(),
            to_value(doc.artboards()).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Adds or removes an export slice rectangle on the document canvas.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`slice` or `remove_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated slices list.
fn layout_add_slice(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let remove_id: Option<u32> = args
        .get(K_REMOVE_ID)
        .and_then(Value::as_u64)
        .and_then(|n: u64| u32::try_from(n).ok());
    let slice: Option<Slice> = match args.get(K_SLICE) {
        Some(v) => {
            let mut obj: Map<String, Value> = v
                .as_object()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_SLICE}"))?
                .clone();
            if !obj.contains_key("url") {
                obj.insert("url".to_string(), Value::String(String::new()));
            }
            Some(validation::deserialize_at(&Value::Object(obj), K_SLICE)?)
        }
        None => None,
    };
    if remove_id.is_none() && slice.is_none() {
        return Err(ERR_MISSING_SLICE_ARG.to_string());
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let backup: Document = doc.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if let Some(id) = remove_id {
                doc.edit(Edit::RemoveSlice(id))?;
            }
            if let Some(sl) = slice {
                doc.edit(Edit::AddSlice(sl))?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *doc = backup;
            return Err(err);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SLICE_COUNT.to_string(), Value::from(doc.slices().len()));
        out.insert(
            K_SLICES.to_string(),
            to_value(doc.slices()).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Serializes all [`LayerComp`] snapshots on a photo [`Document`] to summary JSON.
///
/// # Arguments
/// - `&Document` - Photo document.
///
/// # Returns
/// `Value` - JSON object containing `comp_count` and `comps`.
fn comps_json(doc: &Document) -> Value {
    let items: Vec<Value> = doc
        .layer_comps()
        .iter()
        .map(|comp: &LayerComp| {
            let mut m: Map<String, Value> = Map::new();
            m.insert(
                K_NAME.to_string(),
                Value::String(comp.get_name().to_string()),
            );
            m.insert(
                K_COMMENT_COMP.to_string(),
                Value::String(comp.get_comment().to_string()),
            );
            m.insert(
                K_CAPTURE_VISIBILITY.to_string(),
                Value::Bool(comp.get_capture_visibility()),
            );
            m.insert(
                K_CAPTURE_POSITION.to_string(),
                Value::Bool(comp.get_capture_position()),
            );
            m.insert(
                K_CAPTURE_APPEARANCE.to_string(),
                Value::Bool(comp.get_capture_appearance()),
            );
            m.insert(
                K_ENTRY_COUNT.to_string(),
                Value::from(comp.get_entries().len()),
            );
            Value::Object(m)
        })
        .collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_COMP_COUNT.to_string(), Value::from(items.len()));
    out.insert(K_COMPS.to_string(), Value::Array(items));
    Value::Object(out)
}

/// Captures current layer visibility, position, and appearance into a named [`LayerComp`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, `comment`, `capture_visibility`, `capture_position`, `capture_appearance`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer comps list.
fn comp_save(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let comment: String = opt_str(args, K_COMMENT_COMP).unwrap_or("").to_string();
    let cap_vis: bool = opt_bool(args, K_CAPTURE_VISIBILITY, true);
    let cap_pos: bool = opt_bool(args, K_CAPTURE_POSITION, true);
    let cap_app: bool = opt_bool(args, K_CAPTURE_APPEARANCE, true);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SaveLayerComp(
            name, comment, cap_vis, cap_pos, cap_app,
        ))?;
        Ok(comps_json(doc))
    })
}

/// Restores layer states from a saved named [`LayerComp`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied comp name and updated layers summary.
fn comp_apply(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::ApplyLayerComp(name.clone()))?;
        let mut out: Map<String, Value> = photo::layers_json(doc)
            .as_object()
            .cloned()
            .unwrap_or_default();
        out.insert(K_APPLIED_COMP.to_string(), Value::String(name));
        Ok(Value::Object(out))
    })
}

/// Deletes a named [`LayerComp`] from the photo document.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Removed comp name and remaining comps list.
fn comp_remove(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::RemoveLayerComp(name.clone()))?;
        let mut out: Map<String, Value> = comps_json(doc).as_object().cloned().unwrap_or_default();
        out.insert(K_REMOVED_COMP.to_string(), Value::String(name));
        Ok(Value::Object(out))
    })
}

/// Lists all saved [`LayerComp`] entries on the target photo document.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Layer comps summary JSON.
fn comp_list(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| Ok(comps_json(doc)))
}

/// Toggles non-destructive visibility of the active layer's [`LayerStyle`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`visible`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Active layer style visibility state.
fn layer_set_style_visible(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let visible: bool = args
        .get(K_VISIBLE)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_VISIBLE}"))?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SetLayerStyleVisible(visible))?;
        let active: &Layer = &doc.layers()[doc.active()];
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(
            K_STYLE_VISIBLE.to_string(),
            Value::Bool(active.get_style_visible()),
        );
        out.insert(
            K_HAS_STYLE.to_string(),
            Value::Bool(active.get_style().is_some()),
        );
        Ok(Value::Object(out))
    })
}

/// Selects pixels by perceptual OKLab color distance from `target_rgb` with `fuzziness` falloff.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`target_rgb`, `fuzziness`, `op`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Selection status summary.
fn select_color_range_pro(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let rgb_val: &Value = args
        .get(K_TARGET_RGB)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TARGET_RGB}"))?;
    let target_rgb: [f32; 3] = validation::deserialize_at(rgb_val, K_TARGET_RGB)?;
    let fuzziness: f32 = opt_f32(args, K_FUZZINESS, 0.2);
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SelectColorRange(target_rgb, fuzziness, op))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_HAS_SELECTION.to_string(),
            Value::Bool(doc.selection().is_some()),
        );
        Ok(Value::Object(out))
    })
}

/// Selects pixels by smooth trapezoidal shadow/midtone/highlight luminosity bands.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`low_start`, `low_full`, `high_full`, `high_end`, `op`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Selection status summary.
fn select_luminosity_range_pro(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let low_start: f32 = req_f32(args, K_LOW_START)?;
    let low_full: f32 = req_f32(args, K_LOW_FULL)?;
    let high_full: f32 = req_f32(args, K_HIGH_FULL)?;
    let high_end: f32 = req_f32(args, K_HIGH_END)?;
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SelectLuminosityRange(
            low_start, low_full, high_full, high_end, op,
        ))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_HAS_SELECTION.to_string(),
            Value::Bool(doc.selection().is_some()),
        );
        Ok(Value::Object(out))
    })
}

/// Selects sharp in-focus regions using multi-scale Laplacian and gradient focus energy.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`threshold`, `feather`, `op`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Selection status summary.
fn select_focus_area_pro(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let threshold: f32 = opt_f32(args, K_THRESHOLD, 0.35);
    let feather: f32 = opt_f32(args, K_FEATHER, 2.0);
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SelectFocusArea(threshold, feather, op))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_HAS_SELECTION.to_string(),
            Value::Bool(doc.selection().is_some()),
        );
        Ok(Value::Object(out))
    })
}

/// Applies frequency-separation High Pass filtering centered at `0.5` to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`radius`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied filter confirmation.
fn filter_high_pass(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: f32 = req_f32(args, K_RADIUS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::HighPass(radius))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        Ok(Value::Object(out))
    })
}

/// Applies directional linear Motion Blur to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`angle_deg`, `distance`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied filter confirmation.
fn filter_motion_blur(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let angle_deg: f32 = req_f32(args, K_ANGLE_DEG)?;
    let distance: f32 = req_f32(args, K_DISTANCE)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MotionBlur(angle_deg, distance))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_ANGLE_DEG.to_string(), Value::from(angle_deg));
        out.insert(K_DISTANCE.to_string(), Value::from(distance));
        Ok(Value::Object(out))
    })
}

/// Applies spin or zoom Radial Blur around normalized center `(cx, cy)` on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`center`, `amount`, `zoom`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied filter confirmation.
fn filter_radial_blur(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let amount: f32 = req_f32(args, K_AMOUNT)?;
    let zoom: bool = opt_bool(args, K_ZOOM, true);
    let center: (f32, f32) = match args.get(K_CENTER) {
        Some(v) => {
            let pair: [f32; 2] = validation::deserialize_at(v, K_CENTER)?;
            (pair[0], pair[1])
        }
        None => (0.5, 0.5),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::RadialBlur(center, amount, zoom))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(
            K_CENTER.to_string(),
            Value::Array(vec![Value::from(center.0), Value::from(center.1)]),
        );
        out.insert(K_AMOUNT.to_string(), Value::from(amount));
        out.insert(K_ZOOM.to_string(), Value::Bool(zoom));
        Ok(Value::Object(out))
    })
}

/// Applies a 2-channel UV Displacement Map warp to the active layer from inline `map_rg` or another photo session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`scale_x`, `scale_y`, `wrap`, `map_session_id` or `map_width`/`map_height`/`map_rg`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied displacement map summary.
fn filter_displacement_map(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let scale_x: f32 = req_f32(args, K_SCALE_X)?;
    let scale_y: f32 = req_f32(args, K_SCALE_Y)?;
    let wrap: bool = opt_bool(args, K_WRAP, false);
    let (map_w, map_h, map_rg): (u32, u32, Vec<[f32; 2]>) =
        if let Some(map_sid) = opt_str(args, K_MAP_SESSION_ID) {
            let map_doc: &Document = engine
                .photo_document(map_sid)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let rendered: Rgba32FImage = map_doc.render();
            let (mw, mh): (u32, u32) = rendered.dimensions();
            let mut rg: Vec<[f32; 2]> = Vec::with_capacity((mw as usize) * (mh as usize));
            for px in rendered.pixels() {
                rg.push([px[0], px[1]]);
            }
            (mw, mh, rg)
        } else if let Some(raw_rg) = args.get(K_MAP_RG) {
            let mw: u32 = req_u32(args, K_MAP_WIDTH)?;
            let mh: u32 = req_u32(args, K_MAP_HEIGHT)?;
            let rg: Vec<[f32; 2]> = validation::deserialize_at(raw_rg, K_MAP_RG)?;
            (mw, mh, rg)
        } else {
            return Err(ERR_MISSING_DISP_MAP.to_string());
        };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::DisplacementMap(
            scale_x, scale_y, wrap, map_w, map_h, map_rg,
        ))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_SCALE_X.to_string(), Value::from(scale_x));
        out.insert(K_SCALE_Y.to_string(), Value::from(scale_y));
        out.insert(K_WRAP.to_string(), Value::Bool(wrap));
        out.insert(K_MAP_WIDTH.to_string(), Value::from(map_w));
        out.insert(K_MAP_HEIGHT.to_string(), Value::from(map_h));
        Ok(Value::Object(out))
    })
}

/// Parses a multi-stroke [`StampStrokeConfig`] with ergonomic defaults for optional fields.
///
/// # Arguments
/// - `&Value` - Raw configuration JSON object.
///
/// # Returns
/// `Result<StampStrokeConfig, String>` - Validated stamp brush configuration.
fn parse_stamp_stroke_config(raw: &Value) -> Result<StampStrokeConfig, String> {
    let obj: &Map<String, Value> = raw
        .as_object()
        .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_CONFIG}"))?;
    let mut patched: Map<String, Value> = obj.clone();
    if !patched.contains_key(K_HARDNESS) {
        patched.insert(K_HARDNESS.to_string(), Value::from(0.7));
    }
    if !patched.contains_key(K_OPACITY) {
        patched.insert(K_OPACITY.to_string(), Value::from(1.0));
    }
    if !patched.contains_key(K_SPACING) {
        patched.insert(K_SPACING.to_string(), Value::from(0.25));
    }
    if !patched.contains_key(K_ALIGNED) {
        patched.insert(K_ALIGNED.to_string(), Value::Bool(true));
    }
    if !patched.contains_key(K_SAMPLE_ALL) {
        patched.insert(K_SAMPLE_ALL.to_string(), Value::Bool(false));
    }
    validation::deserialize_at(&Value::Object(patched), K_CONFIG)
}

/// Parses multi-stroke polyline coordinates for Clone Stamp or Healing Brush operations.
///
/// # Arguments
/// - `&Value` - Tool arguments containing `strokes`.
///
/// # Returns
/// `Result<Vec<Vec<(f32, f32)>>, String>` - Parsed stroke polylines.
fn parse_stamp_strokes(args: &Value) -> Result<Vec<Vec<(f32, f32)>>, String> {
    let raw: &Value = args
        .get(K_STROKES)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_STROKES}"))?;
    let list: &Vec<Value> = raw
        .as_array()
        .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_STROKES}"))?;
    let mut strokes: Vec<Vec<(f32, f32)>> = Vec::with_capacity(list.len());
    for item in list {
        strokes.push(parse_points_f32(item)?);
    }
    Ok(strokes)
}

/// Warps the active layer onto a 4-corner quadrilateral via DLT projective homography.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`quad`, optional `filter`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn transform_perspective_warp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_quad: &Value = args
        .get(K_QUAD)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_QUAD}"))?;
    let quad: [(f32, f32); 4] = validation::deserialize_at(raw_quad, K_QUAD)?;
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::PerspectiveWarp { quad, filter })?;
        Ok(photo::layers_json(doc))
    })
}

/// Applies multi-dab Clone Stamp strokes onto the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`strokes`, `config`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn retouch_clone_stamp_stroke(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let strokes: Vec<Vec<(f32, f32)>> = parse_stamp_strokes(args)?;
    let raw_cfg: &Value = args
        .get(K_CONFIG)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CONFIG}"))?;
    let cfg: StampStrokeConfig = parse_stamp_stroke_config(raw_cfg)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::CloneStampStroke(strokes, cfg))?;
        Ok(photo::layers_json(doc))
    })
}

/// Applies multi-dab gradient-domain seamless Healing Brush strokes onto the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`strokes`, `config`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn retouch_healing_brush_stroke(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let strokes: Vec<Vec<(f32, f32)>> = parse_stamp_strokes(args)?;
    let raw_cfg: &Value = args
        .get(K_CONFIG)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CONFIG}"))?;
    let cfg: StampStrokeConfig = parse_stamp_stroke_config(raw_cfg)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::HealingBrushStroke(strokes, cfg))?;
        Ok(photo::layers_json(doc))
    })
}

/// Splits the active layer into lossless Low-Frequency and High-Frequency (`LinearLight`) retouch layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `radius`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn retouch_frequency_separation(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = opt_u32(args, K_RADIUS, 4).clamp(1, 64);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::FrequencySeparation(radius))?;
        Ok(photo::layers_json(doc))
    })
}

/// Matches global OKLab color statistics of the active layer to a reference layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`reference_layer`, optional `luminance`, `color_intensity`, `fade`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Match confirmation and active layer index.
fn retouch_match_color(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let reference_layer: usize = req_u32(args, K_REF_LAYER)? as usize;
    let luminance: f32 = opt_f32(args, K_LUMINANCE, 1.0);
    let color_intensity: f32 = opt_f32(args, K_COLOR_INTENSITY, 1.0);
    let fade: f32 = opt_f32(args, K_FADE, 0.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MatchColor {
            reference_layer,
            luminance,
            color_intensity,
            fade,
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_REF_LAYER.to_string(), Value::from(reference_layer));
        Ok(Value::Object(out))
    })
}

/// Renders a pro multi-stop gradient fill with Linear/OKLab interpolation and optional dithering.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments containing `options` ([`GradientFillOptions`]).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layers summary.
fn paint_gradient_fill_pro(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_OPTIONS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_OPTIONS}"))?;
    let obj: &Map<String, Value> = raw
        .as_object()
        .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_OPTIONS}"))?;
    let mut patched: Map<String, Value> = obj.clone();
    if !patched.contains_key(K_KIND) {
        patched.insert(K_KIND.to_string(), Value::String(V_LINEAR.to_string()));
    }
    if !patched.contains_key(K_OPACITY) {
        patched.insert(K_OPACITY.to_string(), Value::from(1.0));
    }
    if !patched.contains_key(K_BLEND) {
        patched.insert(K_BLEND.to_string(), Value::String(V_NORMAL.to_string()));
    }
    if !patched.contains_key(K_INTERPOLATION) {
        patched.insert(
            K_INTERPOLATION.to_string(),
            Value::String(V_LINEAR.to_string()),
        );
    }
    if !patched.contains_key(K_DITHER) {
        patched.insert(K_DITHER.to_string(), Value::Bool(false));
    }
    let opts: GradientFillOptions = validation::deserialize_at(&Value::Object(patched), K_OPTIONS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::GradientFillPro(opts))?;
        Ok(photo::layers_json(doc))
    })
}

/// Applies polygonal bokeh Lens Blur with specular highlight lift to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`radius`, `blades`, `rotation_deg`, `specular_brightness`, `specular_threshold`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied lens blur summary.
fn filter_lens_blur(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: f32 = req_f32(args, K_RADIUS)?;
    let blades: u32 = opt_u32(args, K_BLADES, 6);
    let rotation_deg: f32 = opt_f32(args, K_ROTATION_DEG, 0.0);
    let specular_brightness: f32 = opt_f32(args, K_SPECULAR_BRIGHTNESS, 0.0);
    let specular_threshold: f32 = opt_f32(args, K_SPECULAR_THRESHOLD, 0.85);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::LensBlur(
            radius,
            blades,
            rotation_deg,
            specular_brightness,
            specular_threshold,
        ))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        out.insert(K_BLADES.to_string(), Value::from(blades));
        Ok(Value::Object(out))
    })
}

/// Applies rectangular morphological Minimum (erosion) filter to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`radius`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied filter confirmation.
fn filter_minimum(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = req_u32(args, K_RADIUS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MinimumFilter(radius))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        Ok(Value::Object(out))
    })
}

/// Applies rectangular morphological Maximum (dilation) filter to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`radius`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied filter confirmation.
fn filter_maximum(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = req_u32(args, K_RADIUS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MaximumFilter(radius))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        Ok(Value::Object(out))
    })
}

/// Computes the tight non-transparent pixel bounding box on a document layer without mutating state.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `layer_index`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Layer index, `has_opaque` flag and optional `bounds`.
fn inspect_layer_opaque_bounds(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let explicit_idx: Option<usize> = args
        .get(K_LAYER_INDEX)
        .and_then(Value::as_u64)
        .map(|n: u64| n as usize);
    read_photo(engine, sid, |doc: &Document| {
        let idx: usize = explicit_idx.unwrap_or_else(|| doc.active());
        let bounds: Option<(u32, u32, u32, u32)> = doc.layer_opaque_bounds(idx)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_LAYER_INDEX.to_string(), Value::from(idx));
        out.insert(K_HAS_OPAQUE.to_string(), Value::Bool(bounds.is_some()));
        let bounds_val: Value = match bounds {
            Some((x, y, w, h)) => {
                let mut m: Map<String, Value> = Map::new();
                m.insert("x".to_string(), Value::from(x));
                m.insert("y".to_string(), Value::from(y));
                m.insert(K_WIDTH.to_string(), Value::from(w));
                m.insert(K_HEIGHT.to_string(), Value::from(h));
                Value::Object(m)
            }
            None => Value::Null,
        };
        out.insert(K_BOUNDS.to_string(), bounds_val);
        Ok(Value::Object(out))
    })
}

/// Sanitizes an arbitrary artboard or slice name into a safe traversal-free ASCII filename stem.
///
/// # Arguments
/// - `&str` - Raw artboard or slice label.
///
/// # Returns
/// `String` - Safe filename stem containing only ASCII alphanumeric, `_`, and `-` characters.
fn sanitize_export_stem(raw: &str) -> String {
    let mut stem: String = String::with_capacity(raw.len());
    let mut prev_underscore: bool = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' {
            stem.push(ch);
            prev_underscore = false;
        } else if !prev_underscore && !stem.is_empty() {
            stem.push('_');
            prev_underscore = true;
        }
    }
    let trimmed: &str = stem.trim_matches('_');
    if trimmed.is_empty() {
        V_EXPORT_ITEM_FALLBACK.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Exports all named artboards or slices of a photo document into sanitized sandboxed files.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_dir`, optional `format`, `options`).
/// - `bool` - `true` to export artboards, `false` to export slices.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output directory, count and per-file metadata.
fn export_named_regions(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
    is_artboards: bool,
) -> Result<(Option<String>, u64, Value), String> {
    let output_dir: &str = req_str(args, K_OUTPUT_DIR)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_dir)?;
    let ext: String = opt_str(args, K_FORMAT)
        .unwrap_or(K_PNG_EXT)
        .to_ascii_lowercase();
    let opts: ExportOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => ExportOptions::default(),
    };
    read_photo(engine, sid, |doc: &Document| {
        let regions: Vec<(String, Rgba32FImage)> = if is_artboards {
            doc.export_artboards()
        } else {
            doc.export_slices()
        };
        if regions.is_empty() {
            let err: &str = if is_artboards {
                ERR_EMPTY_ARTBOARDS
            } else {
                ERR_EMPTY_SLICES
            };
            return Err(err.to_string());
        }
        let mut used_stems: BTreeSet<String> = BTreeSet::new();
        let mut planned: Vec<(String, String, Rgba32FImage)> = Vec::with_capacity(regions.len());
        for (raw_name, img) in regions {
            let base: String = sanitize_export_stem(&raw_name);
            let mut candidate: String = base.clone();
            let mut seq: usize = 2;
            while !used_stems.insert(candidate.to_ascii_lowercase()) {
                candidate = format!("{base}_{seq}");
                seq += 1;
            }
            let file_path: PathBuf = Path::new(output_dir).join(format!("{candidate}.{ext}"));
            let path_str: String = file_path.to_string_lossy().into_owned();
            let _: PathBuf = engine.get_sandbox().validate_write_path(&path_str)?;
            planned.push((raw_name, path_str, img));
        }
        let _: PathBuf = ensure_sandboxed_dir(engine.get_sandbox(), output_dir)?;
        let mut files: Vec<Value> = Vec::with_capacity(planned.len());
        for (name, path_str, img) in planned {
            let (w, h): (u32, u32) = img.dimensions();
            let bytes: Vec<u8> = Formats::encode_with_options(&img, &ext, &opts)?;
            write_sandboxed_file(engine.get_sandbox(), &path_str, &bytes)?;
            let mut entry: Map<String, Value> = Map::new();
            entry.insert(K_NAME.to_string(), Value::String(name));
            entry.insert(K_OUTPUT_PATH.to_string(), Value::String(path_str));
            entry.insert(K_WIDTH.to_string(), Value::from(w));
            entry.insert(K_HEIGHT.to_string(), Value::from(h));
            entry.insert(K_BYTES.to_string(), Value::from(bytes.len()));
            files.push(Value::Object(entry));
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_DIR.to_string(),
            Value::String(output_dir.to_string()),
        );
        out.insert(K_FORMAT.to_string(), Value::String(ext));
        out.insert(K_COUNT.to_string(), Value::from(files.len()));
        out.insert(K_FILES.to_string(), Value::Array(files));
        Ok(Value::Object(out))
    })
}
