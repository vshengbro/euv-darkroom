use super::*;

/// Construction helpers for [`LayerFingerprint`].
impl LayerFingerprint {
    /// Captures all render-affecting fields of `layer` for exact cache validation.
    ///
    /// # Arguments
    ///
    /// - `&Layer` - Source layer snapshot.
    ///
    /// # Returns
    ///
    /// - `Self` - Exact render fingerprint.
    pub(crate) fn from_layer(layer: &Layer) -> Self {
        let raw_curves: [[f32; 5]; 4] = layer.curves();
        let mut curves_bits: [[u32; 5]; 4] = [[0; 5]; 4];
        for c in 0..4 {
            for k in 0..5 {
                curves_bits[c][k] = raw_curves[c][k].to_bits();
            }
        }
        Self {
            image_arc: Arc::clone(layer.get_image()),
            mask_arc: layer.mask.as_ref().map(Arc::clone),
            visible: layer.get_visible(),
            opacity_bits: layer.get_opacity().to_bits(),
            blend: layer.get_blend(),
            clipped: layer.get_clipped(),
            mask_enabled: layer.get_mask_enabled(),
            mask_density_bits: layer.get_mask_density().to_bits(),
            mask_feather_bits: layer.get_mask_feather().to_bits(),
            curves_bits,
            fill_opacity_bits: layer.get_fill_opacity().to_bits(),
            blend_if_bits: layer.blend_if.map(|arr: [f32; 4]| arr.map(f32::to_bits)),
            blend_if_config: layer.blend_if_config,
            group_id: layer.group_id,
            adjustment: layer.adjustment.clone(),
            style: layer.style.clone(),
            style_visible: layer.get_style_visible(),
            vector_mask: layer.vector_mask.clone(),
        }
    }
}

/// Construction helpers for [`GroupFingerprint`].
impl GroupFingerprint {
    /// Captures all render-affecting fields of `group` for exact cache validation.
    ///
    /// # Arguments
    ///
    /// - `&LayerGroup` - Source group snapshot.
    ///
    /// # Returns
    ///
    /// - `Self` - Exact group fingerprint.
    pub(crate) fn from_group(group: &LayerGroup) -> Self {
        Self {
            id: group.get_id(),
            parent_group_id: group.get_parent_group_id(),
            visible: group.get_visible(),
            opacity_bits: group.get_opacity().to_bits(),
            blend: group.get_blend(),
            clipped: group.get_clipped(),
            mask_arc: group.mask.as_ref().map(Arc::clone),
            mask_enabled: group.get_mask_enabled(),
        }
    }
}

/// Automatic sharded cache partition cleanup when the final clone of a document drops.
impl Drop for DocCacheGuard {
    /// Evicts any cached render buffers and telemetry owned by this document identifier.
    fn drop(&mut self) {
        release_doc_render_cache(self.get_doc_id());
    }
}
