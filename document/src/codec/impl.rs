use super::*;

/// Encodes and decodes versioned lossless project documents.
impl Document {
    /// Maximum encoded project bytes accepted by the native decoder.
    pub const MAX_PROJECT_BYTES: usize = MAX_PROJECT_BYTES;

    /// Serializes the current snapshot without history, automatically using v4 when extended features are present.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, String>` - Encoded project bytes or a size error.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let state: &State = self.get_state();
        if requires_v4(state) {
            return self.encode_v4();
        }
        let size: usize = encoded_project_size(state)?;
        let dims: (u32, u32) = state.dimensions();
        let mut bytes: Vec<u8> = Vec::with_capacity(size);
        bytes.extend_from_slice(PROJECT_MAGIC);
        push_u32(&mut bytes, PROJECT_VERSION);
        push_u32(&mut bytes, dims.0);
        push_u32(&mut bytes, dims.1);
        push_u32(&mut bytes, state.get_active() as u32);
        push_u32(&mut bytes, state.get_layers().len() as u32);
        bytes.push(u8::from(state.get_selection_ref().is_some()));
        for layer in state.get_layers() {
            push_string(&mut bytes, layer.get_name_ref())?;
            bytes.push(u8::from(layer.get_visible()));
            push_f32(&mut bytes, layer.get_opacity());
            bytes.push(blend_id(layer.get_blend()));
            bytes.push(u8::from(layer.get_clipped()));
            bytes.push(u8::from(layer.mask().is_some()));
            bytes.push(u8::from(layer.get_mask_enabled()));
            push_u32(
                &mut bytes,
                layer.mask().map_or(0, |mask: &[f32]| mask.len() as u32),
            );
            if let Some(mask) = layer.mask() {
                for value in mask {
                    push_f32(&mut bytes, *value);
                }
            }
            for channel in layer.curves() {
                for value in channel {
                    push_f32(&mut bytes, value);
                }
            }
            for pixel in layer.get_image().pixels() {
                for value in pixel.0 {
                    push_f32(&mut bytes, value);
                }
            }
        }
        if let Some(selection) = state.get_selection_ref() {
            for value in selection.iter() {
                push_f32(&mut bytes, *value);
            }
        }
        Ok(bytes)
    }

    /// Serializes the current snapshot into the Zlib-compressed v4 format supporting all 27 blend modes, adjustment layers, layer styles, and saved channels.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, String>` - Compressed v4 project bytes or an error.
    pub fn encode_v4(&self) -> Result<Vec<u8>, String> {
        let state: &State = self.get_state();
        let dims: (u32, u32) = state.dimensions();
        let mut raw: Vec<u8> = Vec::new();
        push_u32(&mut raw, dims.0);
        push_u32(&mut raw, dims.1);
        push_u32(&mut raw, state.get_active() as u32);
        push_u32(&mut raw, state.get_layers().len() as u32);
        raw.push(u8::from(state.get_selection_ref().is_some()));
        for layer in state.get_layers() {
            push_string(&mut raw, layer.get_name_ref())?;
            raw.push(u8::from(layer.get_visible()));
            push_f32(&mut raw, layer.get_opacity());
            raw.push(blend_id(layer.get_blend()));
            raw.push(u8::from(layer.get_clipped()));
            raw.push(u8::from(layer.mask().is_some()));
            raw.push(u8::from(layer.get_mask_enabled()));
            push_u32(
                &mut raw,
                layer.mask().map_or(0, |mask: &[f32]| mask.len() as u32),
            );
            if let Some(mask) = layer.mask() {
                for value in mask {
                    push_f32(&mut raw, *value);
                }
            }
            for channel in layer.curves() {
                for value in channel {
                    push_f32(&mut raw, value);
                }
            }
            let meta: V4LayerMeta = V4LayerMeta {
                fill_opacity: layer.get_fill_opacity(),
                lock_alpha: layer.get_lock_alpha(),
                lock_pixels: layer.get_lock_pixels(),
                blend_if: layer.get_blend_if(),
                group_id: layer.get_group_id(),
                adjustment: layer.get_adjustment().cloned(),
                style: layer.get_style().cloned(),
                mask_density: layer.get_mask_density(),
                mask_feather: layer.get_mask_feather(),
                mask_linked: layer.get_mask_linked(),
                blend_if_config: layer.get_blend_if_config(),
                shape: layer.get_shape().cloned(),
                vector_mask: layer.get_vector_mask().cloned(),
                text_layer: layer.get_text_layer().cloned(),
                smart_object: layer
                    .get_smart_object()
                    .map(|so: &SmartObject| V4SmartObjectMeta {
                        transform: so.get_transform(),
                        resample_filter: resample_filter_id(so.get_resample_filter()),
                        filters: so.get_filters().to_vec(),
                    }),
                style_visible: layer.get_style_visible(),
                position: layer.get_position(),
            };
            let meta_json: Vec<u8> =
                serde_json::to_vec(&meta).map_err(|_| ERROR_V4_METADATA.to_owned())?;
            push_u32(&mut raw, meta_json.len() as u32);
            raw.extend_from_slice(&meta_json);
            let raw_floats: &[f32] = layer.get_image().as_raw();
            raw.reserve(raw_floats.len() * 4);
            for &value in raw_floats {
                raw.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
        if let Some(selection) = state.get_selection_ref() {
            raw.reserve(selection.len() * 4);
            for &value in selection.iter() {
                raw.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
        push_u32(&mut raw, state.get_channels().len() as u32);
        for (name, plane) in state.get_channels() {
            push_string(&mut raw, name)?;
            raw.reserve(plane.len() * 4);
            for &value in plane.iter() {
                raw.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
        if !state.get_groups().is_empty() {
            raw.extend_from_slice(V4_GROUPS_MAGIC);
            push_u32(&mut raw, state.get_groups().len() as u32);
            for group in state.get_groups() {
                let gmeta: V4GroupMeta = V4GroupMeta {
                    id: group.get_id(),
                    name: group.get_name_ref().clone(),
                    parent_group_id: group.get_parent_group_id(),
                    visible: group.get_visible(),
                    expanded: group.get_expanded(),
                    opacity: group.get_opacity(),
                    blend: group.get_blend(),
                    clipped: group.get_clipped(),
                    mask_enabled: group.get_mask_enabled(),
                    has_mask: group.mask().is_some(),
                };
                let gjson: Vec<u8> =
                    serde_json::to_vec(&gmeta).map_err(|_| ERROR_V4_METADATA.to_owned())?;
                push_u32(&mut raw, gjson.len() as u32);
                raw.extend_from_slice(&gjson);
                if let Some(mask) = group.mask() {
                    raw.reserve(mask.len() * 4);
                    for &value in mask {
                        raw.extend_from_slice(&value.to_bits().to_le_bytes());
                    }
                }
            }
        }
        let smart_entries: Vec<(u32, &Rgba32FImage)> = state
            .get_layers()
            .iter()
            .enumerate()
            .filter_map(|(idx, layer): (usize, &Layer)| {
                layer
                    .get_smart_object()
                    .map(|so: &SmartObject| (idx as u32, so.source_image()))
            })
            .collect();
        if !smart_entries.is_empty() {
            raw.extend_from_slice(V4_SMART_MAGIC);
            push_u32(&mut raw, smart_entries.len() as u32);
            for (layer_idx, src_img) in smart_entries {
                let (sw, sh): (u32, u32) = src_img.dimensions();
                push_u32(&mut raw, layer_idx);
                push_u32(&mut raw, sw);
                push_u32(&mut raw, sh);
                let floats: &[f32] = src_img.as_raw();
                raw.reserve(floats.len() * 4);
                for &v in floats {
                    raw.extend_from_slice(&v.to_bits().to_le_bytes());
                }
            }
        }
        if !state.get_guides().is_empty()
            || state.get_grid() != GridConfig::default()
            || !state.get_artboards().is_empty()
            || !state.get_slices().is_empty()
        {
            let layout: V4LayoutMeta = V4LayoutMeta {
                guides: state.get_guides().to_vec(),
                grid: state.get_grid(),
                artboards: state.get_artboards().to_vec(),
                slices: state.get_slices().to_vec(),
            };
            let ljson: Vec<u8> =
                serde_json::to_vec(&layout).map_err(|_| ERROR_V4_METADATA.to_owned())?;
            raw.extend_from_slice(V4_LAYOUT_MAGIC);
            push_u32(&mut raw, ljson.len() as u32);
            raw.extend_from_slice(&ljson);
        }
        if !state.get_layer_comps().is_empty() {
            let cjson: Vec<u8> = serde_json::to_vec(state.get_layer_comps())
                .map_err(|_| ERROR_V4_METADATA.to_owned())?;
            raw.extend_from_slice(V4_COMPS_MAGIC);
            push_u32(&mut raw, cjson.len() as u32);
            raw.extend_from_slice(&cjson);
        }
        let mut encoder: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder
            .write_all(&raw)
            .map_err(|_| ERROR_V4_DECOMPRESS.to_owned())?;
        let compressed: Vec<u8> = encoder
            .finish()
            .map_err(|_| ERROR_V4_DECOMPRESS.to_owned())?;
        let mut out: Vec<u8> = Vec::with_capacity(PROJECT_MAGIC.len() + 4 + compressed.len());
        out.extend_from_slice(PROJECT_MAGIC);
        push_u32(&mut out, PROJECT_VERSION_V4);
        out.extend_from_slice(&compressed);
        if out.len() > MAX_PROJECT_BYTES {
            return Err(ERROR_PROJECT_SIZE.into());
        }
        Ok(out)
    }

    /// Decodes a Zlib-compressed v4 project payload after the version header.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Compressed payload bytes.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Decoded document or validation error.
    fn decode_v4(compressed: &[u8]) -> Result<Self, String> {
        let mut decoder: ZlibDecoder<&[u8]> = ZlibDecoder::new(compressed);
        let mut raw: Vec<u8> = Vec::new();
        decoder
            .by_ref()
            .take(MAX_PROJECT_BYTES as u64 + 1)
            .read_to_end(&mut raw)
            .map_err(|_| ERROR_V4_DECOMPRESS.to_owned())?;
        if raw.len() > MAX_PROJECT_BYTES {
            return Err(ERROR_PROJECT_SIZE.into());
        }
        if decoder.total_in() as usize != compressed.len() {
            return Err(ERROR_TRAILING_DATA.into());
        }
        let mut reader: Reader<'_> = Reader {
            bytes: &raw,
            offset: 0,
        };
        let width: u32 = reader.u32()?;
        let height: u32 = reader.u32()?;
        let pixel_count: usize = project_pixel_count(width, height)?;
        let active: u32 = reader.u32()?;
        let count: u32 = reader.u32()?;
        if count == 0 || count as usize > MAX_LAYERS {
            return Err(ERROR_LAYER_COUNT.into());
        }
        if active as usize >= count as usize {
            return Err(ERROR_ACTIVE_LAYER.into());
        }
        let selection_flag: bool = read_flag(&mut reader)?;
        let mut layers: Vec<Layer> = Vec::with_capacity(count as usize);
        let mut smart_metas: Vec<Option<V4SmartObjectMeta>> = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let name: String = reader.string()?;
            validate_name(&name)?;
            let visible: bool = read_flag(&mut reader)?;
            let opacity: f32 = reader.f32()?;
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(ERROR_LAYER_OPACITY.into());
            }
            let blend: Blend = blend_from_id(reader.u8()?)?;
            let clipped: bool = read_flag(&mut reader)?;
            let mask_flag: bool = read_flag(&mut reader)?;
            let mask_enabled: bool = read_flag(&mut reader)?;
            let mask_len: usize =
                usize::try_from(reader.u32()?).map_err(|_| ERROR_MASK_SIZE.to_string())?;
            let mask: Option<Arc<[f32]>> = if mask_flag {
                if mask_len != pixel_count {
                    return Err(ERROR_MASK_SIZE.into());
                }
                Some(Arc::from(read_samples(
                    &mut reader,
                    mask_len,
                    ERROR_MASK_SAMPLE,
                )?))
            } else {
                if mask_len != 0 {
                    return Err(ERROR_MASK_SIZE.into());
                }
                None
            };
            let curves: [[f32; 5]; 4] = read_curves(&mut reader)?;
            let meta_len: usize = reader.u32()? as usize;
            let meta_bytes: &[u8] = reader.take(meta_len)?;
            let meta: V4LayerMeta =
                serde_json::from_slice(meta_bytes).map_err(|_| ERROR_V4_METADATA.to_owned())?;
            if !meta.fill_opacity.is_finite() || !(0.0..=1.0).contains(&meta.fill_opacity) {
                return Err(ERROR_V4_METADATA.into());
            }
            if !meta.mask_density.is_finite() || !(0.0..=1.0).contains(&meta.mask_density) {
                return Err(ERROR_MASK_DENSITY.into());
            }
            if !meta.mask_feather.is_finite() || !(0.0..=512.0).contains(&meta.mask_feather) {
                return Err(ERROR_V4_METADATA.into());
            }
            if let Some([b0, b1, w0, w1]) = meta.blend_if {
                let ok: bool = [b0, b1, w0, w1]
                    .iter()
                    .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
                    && b0 <= b1
                    && b1 <= w0
                    && w0 <= w1;
                if !ok {
                    return Err(ERROR_V4_METADATA.into());
                }
            }
            if let Some(cfg) = meta.blend_if_config {
                cfg.validate()?;
            }
            if let Some(adj) = meta.adjustment.as_ref() {
                adj.validate()?;
            }
            if let Some(style) = meta.style.as_ref() {
                style.validate()?;
            }
            if let Some(shape) = meta.shape.as_ref() {
                shape.validate()?;
            }
            if let Some(vm) = meta.vector_mask.as_ref() {
                vm.validate()?;
            }
            if let Some(text) = meta.text_layer.as_ref() {
                text.validate()?;
            }
            if let Some(sm) = meta.smart_object.as_ref() {
                let _: ResampleFilter = resample_filter_from_id(sm.resample_filter)?;
                if sm.filters.len() > MAX_SMART_FILTERS {
                    return Err(ERROR_V4_METADATA.into());
                }
                for f in &sm.filters {
                    f.validate()?;
                }
            }
            let bad_fill_op: bool =
                !meta.fill_opacity.is_finite() || !(0.0..=1.0).contains(&meta.fill_opacity);
            let bad_density: bool =
                !meta.mask_density.is_finite() || !(0.0..=1.0).contains(&meta.mask_density);
            let bad_feather: bool = !meta.mask_feather.is_finite()
                || !(0.0..=MAX_FEATHER_RADIUS).contains(&meta.mask_feather);
            let bad_op_den: bool = bad_fill_op || bad_density;
            if bad_op_den || bad_feather {
                return Err(ERROR_V4_METADATA.into());
            }
            if pixel_count > reader.remaining() / 16 {
                return Err(ERROR_TRUNCATED.into());
            }
            let raw_bytes: &[u8] = reader.take(pixel_count * 16)?;
            let mut samples: Vec<f32> = Vec::with_capacity(pixel_count * 4);
            for chunk in raw_bytes.as_chunks::<4>().0 {
                samples.push(f32::from_bits(u32::from_le_bytes(*chunk)));
            }
            let image: Rgba32FImage = Rgba32FImage::from_raw(width, height, samples)
                .ok_or_else(|| ERROR_IMAGE_PAYLOAD.to_string())?;
            validate_image(&image)?;
            smart_metas.push(meta.smart_object);
            layers.push(Layer {
                name,
                visible,
                opacity,
                blend,
                clipped,
                image: Arc::new(image),
                mask,
                mask_enabled,
                mask_density: meta.mask_density,
                mask_feather: meta.mask_feather,
                mask_linked: meta.mask_linked,
                curves,
                fill_opacity: meta.fill_opacity,
                lock_alpha: meta.lock_alpha,
                lock_pixels: meta.lock_pixels,
                blend_if: meta.blend_if,
                blend_if_config: meta.blend_if_config,
                group_id: meta.group_id,
                adjustment: meta.adjustment,
                style: meta.style,
                style_visible: meta.style_visible,
                position: meta.position,
                shape: meta.shape,
                vector_mask: meta.vector_mask,
                text_layer: meta.text_layer,
                smart_object: None,
            });
        }
        let selection: Option<Arc<[f32]>> = if selection_flag {
            Some(Arc::from(read_samples(
                &mut reader,
                pixel_count,
                ERROR_SELECTION_SAMPLE,
            )?))
        } else {
            None
        };
        let channel_count: usize = reader.u32()? as usize;
        if channel_count > MAX_SAVED_CHANNELS {
            return Err(ERROR_V4_METADATA.into());
        }
        let mut channels: BTreeMap<String, Arc<[f32]>> = BTreeMap::new();
        for _ in 0..channel_count {
            let ch_name: String = reader.string()?;
            validate_name(&ch_name)?;
            let ch_vals: Vec<f32> = read_samples(&mut reader, pixel_count, ERROR_MASK_SAMPLE)?;
            channels.insert(ch_name, Arc::from(ch_vals));
        }
        let mut groups: Vec<LayerGroup> = Vec::new();
        let mut guides: Vec<Guide> = Vec::new();
        let mut grid: GridConfig = GridConfig::default();
        let mut artboards: Vec<Artboard> = Vec::new();
        let mut slices: Vec<Slice> = Vec::new();
        let mut layer_comps: Vec<LayerComp> = Vec::new();
        let mut seen_groups: bool = false;
        let mut seen_smart: bool = false;
        let mut seen_layout: bool = false;
        let mut seen_comps: bool = false;
        while reader.remaining() >= 4 {
            let tag: &[u8] = &reader.get_bytes()[reader.get_offset()..reader.get_offset() + 4];
            if tag == V4_GROUPS_MAGIC {
                if seen_groups {
                    return Err(ERROR_V4_METADATA.into());
                }
                seen_groups = true;
                let _: &[u8] = reader.take(V4_GROUPS_MAGIC.len())?;
                let group_count: usize = reader.u32()? as usize;
                if group_count > MAX_LAYERS {
                    return Err(ERROR_V4_METADATA.into());
                }
                groups.reserve(group_count);
                for _ in 0..group_count {
                    let gmeta_len: usize = reader.u32()? as usize;
                    let gmeta_bytes: &[u8] = reader.take(gmeta_len)?;
                    let gmeta: V4GroupMeta = serde_json::from_slice(gmeta_bytes)
                        .map_err(|_| ERROR_V4_METADATA.to_owned())?;
                    validate_name(&gmeta.name)?;
                    if !gmeta.opacity.is_finite() || !(0.0..=1.0).contains(&gmeta.opacity) {
                        return Err(ERROR_LAYER_OPACITY.into());
                    }
                    let gmask: Option<Arc<[f32]>> = if gmeta.has_mask {
                        Some(Arc::from(read_samples(
                            &mut reader,
                            pixel_count,
                            ERROR_MASK_SAMPLE,
                        )?))
                    } else {
                        None
                    };
                    groups.push(LayerGroup {
                        id: gmeta.id,
                        name: gmeta.name,
                        parent_group_id: gmeta.parent_group_id,
                        visible: gmeta.visible,
                        expanded: gmeta.expanded,
                        opacity: gmeta.opacity,
                        blend: gmeta.blend,
                        clipped: gmeta.clipped,
                        mask: gmask,
                        mask_enabled: gmeta.mask_enabled,
                    });
                }
                validate_group_hierarchy(&groups)?;
            } else if tag == V4_SMART_MAGIC {
                if seen_smart {
                    return Err(ERROR_V4_METADATA.into());
                }
                seen_smart = true;
                let _: &[u8] = reader.take(V4_SMART_MAGIC.len())?;
                let sm_count: usize = reader.u32()? as usize;
                if sm_count > layers.len() {
                    return Err(ERROR_V4_METADATA.into());
                }
                for _ in 0..sm_count {
                    let layer_idx: usize = reader.u32()? as usize;
                    let sw: u32 = reader.u32()?;
                    let sh: u32 = reader.u32()?;
                    let spixels: usize = project_pixel_count(sw, sh)?;
                    if layer_idx >= layers.len() || spixels > reader.remaining() / 16 {
                        return Err(ERROR_TRUNCATED.into());
                    }
                    let raw_bytes: &[u8] = reader.take(spixels * 16)?;
                    let mut samples: Vec<f32> = Vec::with_capacity(spixels * 4);
                    for chunk in raw_bytes.as_chunks::<4>().0 {
                        samples.push(f32::from_bits(u32::from_le_bytes(*chunk)));
                    }
                    let src_img: Rgba32FImage = Rgba32FImage::from_raw(sw, sh, samples)
                        .ok_or_else(|| ERROR_IMAGE_PAYLOAD.to_string())?;
                    validate_image(&src_img)?;
                    let Some(sm_meta) = smart_metas[layer_idx].take() else {
                        return Err(ERROR_V4_METADATA.into());
                    };
                    let filter: ResampleFilter = resample_filter_from_id(sm_meta.resample_filter)?;
                    let smart: SmartObject = SmartObject {
                        source: Arc::new(src_img),
                        transform: sm_meta.transform,
                        resample_filter: filter,
                        filters: sm_meta.filters,
                    };
                    smart.validate()?;
                    layers[layer_idx].set_smart_object(Some(smart));
                }
            } else if tag == V4_LAYOUT_MAGIC {
                if seen_layout {
                    return Err(ERROR_V4_METADATA.into());
                }
                seen_layout = true;
                let _: &[u8] = reader.take(V4_LAYOUT_MAGIC.len())?;
                let ljson_len: usize = reader.u32()? as usize;
                let ljson_bytes: &[u8] = reader.take(ljson_len)?;
                let layout: V4LayoutMeta = serde_json::from_slice(ljson_bytes)
                    .map_err(|_| ERROR_V4_METADATA.to_owned())?;
                if layout.guides.len() > MAX_GUIDES
                    || layout.artboards.len() > MAX_ARTBOARDS
                    || layout.slices.len() > MAX_SLICES
                {
                    return Err(ERROR_V4_METADATA.into());
                }
                for g in &layout.guides {
                    g.validate()?;
                }
                layout.grid.validate()?;
                for ab in &layout.artboards {
                    ab.validate()?;
                }
                for sl in &layout.slices {
                    sl.validate()?;
                }
                guides = layout.guides;
                grid = layout.grid;
                artboards = layout.artboards;
                slices = layout.slices;
            } else if tag == V4_COMPS_MAGIC {
                if seen_comps {
                    return Err(ERROR_V4_METADATA.into());
                }
                seen_comps = true;
                let _: &[u8] = reader.take(V4_COMPS_MAGIC.len())?;
                let cjson_len: usize = reader.u32()? as usize;
                let cjson_bytes: &[u8] = reader.take(cjson_len)?;
                let comps: Vec<LayerComp> = serde_json::from_slice(cjson_bytes)
                    .map_err(|_| ERROR_V4_METADATA.to_owned())?;
                if comps.len() > MAX_LAYER_COMPS {
                    return Err(ERROR_V4_METADATA.into());
                }
                for comp in &comps {
                    comp.validate()?;
                }
                layer_comps = comps;
            } else {
                break;
            }
        }
        if smart_metas
            .iter()
            .any(|m: &Option<V4SmartObjectMeta>| m.is_some())
        {
            return Err(ERROR_V4_METADATA.into());
        }
        if reader.remaining() != 0 {
            return Err(ERROR_TRAILING_DATA.into());
        }
        let state: Arc<State> = Arc::new(State {
            layers,
            active: active as usize,
            selection,
            channels,
            groups,
            guides,
            grid,
            artboards,
            slices,
            layer_comps,
        });
        let history: History = History {
            states: vec![Arc::clone(&state)],
            labels: vec![HISTORY_INITIAL.to_owned()],
            cursor: 0,
        };
        Ok(Document {
            cache_owner: allocate_doc_cache_owner(),
            state,
            history: Arc::new(history),
        })
    }

    /// Decodes and validates a complete versioned project.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Encoded project bytes.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - The decoded document or a validation error.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PROJECT_BYTES {
            return Err(ERROR_PROJECT_SIZE.into());
        }
        let mut reader: Reader<'_> = Reader { bytes, offset: 0 };
        if reader.take(PROJECT_MAGIC.len())? != PROJECT_MAGIC {
            return Err("invalid project magic".into());
        }
        let version: u32 = reader.u32()?;
        if version == PROJECT_VERSION_V4 {
            return Self::decode_v4(&bytes[reader.get_offset()..]);
        }
        if version != PROJECT_VERSION_V1
            && version != PROJECT_VERSION_V2
            && version != PROJECT_VERSION
        {
            return Err("unsupported project version".into());
        }
        let width: u32 = reader.u32()?;
        let height: u32 = reader.u32()?;
        validate_dimensions(width, height)?;
        let active: u32 = reader.u32()?;
        let count: u32 = reader.u32()?;
        if count == 0 || count as usize > MAX_LAYERS {
            return Err(ERROR_LAYER_COUNT.into());
        }
        if active as usize >= count as usize {
            return Err(ERROR_ACTIVE_LAYER.into());
        }
        let selection_flag: u8 = reader.u8()?;
        if selection_flag > 1 {
            return Err("invalid selection flag".into());
        }
        let pixel_bytes: u64 = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|pixels: u64| pixels.checked_mul(16))
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
        let layer_overhead: u64 = match version {
            PROJECT_VERSION_V1 => 4 + 1 + 1 + 4 + 1,
            PROJECT_VERSION_V2 => 4 + 1 + 1 + 4 + 1 + 1 + 1 + 4 + CURVE_SAMPLES as u64 * 4,
            _ => 4 + 1 + 1 + 4 + 1 + 1 + 1 + 1 + 4 + CURVE_SAMPLES as u64 * 4,
        };
        let layer_minimum: u64 = pixel_bytes + layer_overhead;
        let selection_bytes: u64 = u64::from(selection_flag) * (pixel_bytes / 4);
        let payload_minimum: u64 = u64::from(count)
            .checked_mul(layer_minimum)
            .and_then(|layers: u64| layers.checked_add(selection_bytes))
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
        let required_total: u64 = payload_minimum
            .checked_add(reader.get_offset() as u64)
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
        if required_total > MAX_PROJECT_BYTES as u64 {
            return Err(ERROR_PROJECT_SIZE.into());
        }
        let pixel_count: usize = project_pixel_count(width, height)?;
        if payload_minimum > reader.remaining() as u64 {
            return Err(ERROR_TRUNCATED.into());
        }
        let mut layers: Vec<Layer> = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let name: String = reader.string()?;
            validate_name(&name)?;
            let visible: bool = match reader.u8()? {
                0 => false,
                1 => true,
                _ => return Err("invalid visibility flag".into()),
            };
            let opacity: f32 = reader.f32()?;
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(ERROR_LAYER_OPACITY.into());
            }
            let blend: Blend = blend_from_id(reader.u8()?)?;
            let mut mask: Option<Arc<[f32]>> = None;
            let mut mask_enabled: bool = true;
            let mut curves: [[f32; 5]; 4] = IDENTITY_CURVES;
            let mut clipped: bool = false;
            if version == PROJECT_VERSION {
                clipped = read_flag(&mut reader)?;
            }
            if version == PROJECT_VERSION_V2 || version == PROJECT_VERSION {
                let mask_flag: bool = read_flag(&mut reader)?;
                mask_enabled = read_flag(&mut reader)?;
                let mask_len: usize =
                    usize::try_from(reader.u32()?).map_err(|_| ERROR_MASK_SIZE.to_string())?;
                if mask_flag {
                    if mask_len != pixel_count {
                        return Err(ERROR_MASK_SIZE.into());
                    }
                    mask = Some(Arc::from(read_samples(
                        &mut reader,
                        mask_len,
                        ERROR_MASK_SAMPLE,
                    )?));
                } else if mask_len != 0 {
                    return Err(ERROR_MASK_SIZE.into());
                }
                curves = read_curves(&mut reader)?;
            }
            if pixel_count > reader.remaining() / 16 {
                return Err(ERROR_TRUNCATED.into());
            }
            let mut samples: Vec<f32> = vec![0.0; pixel_count * 4];
            for sample in &mut samples {
                *sample = reader.f32()?;
            }
            let image: Rgba32FImage = Rgba32FImage::from_raw(width, height, samples)
                .ok_or_else(|| ERROR_IMAGE_PAYLOAD.to_string())?;
            validate_image(&image)?;
            layers.push(Layer {
                name,
                visible,
                opacity,
                blend,
                clipped,
                image: Arc::new(image),
                mask,
                mask_enabled,
                mask_density: 1.0,
                mask_feather: 0.0,
                mask_linked: true,
                curves,
                fill_opacity: 1.0,
                lock_alpha: false,
                lock_pixels: false,
                blend_if: None,
                blend_if_config: None,
                group_id: None,
                adjustment: None,
                style: None,
                style_visible: true,
                position: (0, 0),
                shape: None,
                vector_mask: None,
                text_layer: None,
                smart_object: None,
            });
        }
        let selection: Option<Arc<[f32]>> = if selection_flag == 1 {
            Some(Arc::from(read_samples(
                &mut reader,
                pixel_count,
                ERROR_SELECTION_SAMPLE,
            )?))
        } else {
            None
        };
        if reader.remaining() != 0 {
            return Err(ERROR_TRAILING_DATA.into());
        }
        let state: Arc<State> = Arc::new(State {
            layers,
            active: active as usize,
            selection,
            channels: BTreeMap::new(),
            groups: Vec::new(),
            guides: Vec::new(),
            grid: GridConfig::default(),
            artboards: Vec::new(),
            slices: Vec::new(),
            layer_comps: Vec::new(),
        });
        let history: History = History {
            states: vec![Arc::clone(&state)],
            labels: vec![HISTORY_INITIAL.to_owned()],
            cursor: 0,
        };
        Ok(Document {
            cache_owner: allocate_doc_cache_owner(),
            state,
            history: Arc::new(history),
        })
    }
}

/// Reads primitive values from an encoded project cursor.
impl<'a> Reader<'a> {
    /// Returns the number of unread bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - The remaining byte count.
    pub(crate) fn remaining(&self) -> usize {
        self.get_bytes().len() - self.get_offset()
    }

    /// Advances the cursor and returns a borrowed byte slice.
    ///
    /// # Arguments
    ///
    /// - `usize` - The number of bytes to read.
    ///
    /// # Returns
    ///
    /// - `Result<&[u8], String>` - The requested bytes or a truncation error.
    pub(crate) fn take(&mut self, length: usize) -> Result<&[u8], String> {
        let offset: usize = self.get_offset();
        if length > self.remaining() {
            return Err(ERROR_TRUNCATED.into());
        }
        let end: usize = offset + length;
        let bytes: &'a [u8] = self.get_bytes();
        let result: &[u8] = &bytes[offset..end];
        self.set_offset(end);
        Ok(result)
    }

    /// Reads one unsigned byte.
    ///
    /// # Returns
    ///
    /// - `Result<u8, String>` - The decoded byte or a truncation error.
    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    /// Reads one little-endian unsigned integer.
    ///
    /// # Returns
    ///
    /// - `Result<u32, String>` - The decoded integer or a truncation error.
    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| "invalid integer".to_string())?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// Reads one little-endian floating-point sample.
    ///
    /// # Returns
    ///
    /// - `Result<f32, String>` - The decoded sample or a truncation error.
    pub(crate) fn f32(&mut self) -> Result<f32, String> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| "invalid float".to_string())?;
        Ok(f32::from_bits(u32::from_le_bytes(bytes)))
    }

    /// Reads a length-prefixed UTF-8 layer name.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - The decoded name or a validation error.
    pub(crate) fn string(&mut self) -> Result<String, String> {
        let length: usize = self.u32()? as usize;
        if length == 0 || length > MAX_NAME_BYTES {
            return Err("invalid layer name length".into());
        }
        let bytes: &[u8] = self.take(length)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| "layer name is not UTF-8".into())
    }
}
