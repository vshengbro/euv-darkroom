use super::*;

/// Cursor over the bytes of an encoded project.
#[derive(Data, Debug)]
pub(crate) struct Reader<'a> {
    /// Remaining project bytes.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) bytes: &'a [u8],
    /// Offset of the next unread byte.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) offset: usize,
}

/// Extended per-layer metadata stored inside v4 compressed `.darkroom` projects.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct V4LayerMeta {
    /// Independent fill opacity.
    pub(crate) fill_opacity: f32,
    /// Alpha lock flag.
    pub(crate) lock_alpha: bool,
    /// Pixel lock flag.
    pub(crate) lock_pixels: bool,
    /// Optional Blend-If luminance knockout stops.
    pub(crate) blend_if: Option<[f32; 4]>,
    /// Optional layer group id.
    pub(crate) group_id: Option<u32>,
    /// Optional non-destructive layer adjustment.
    pub(crate) adjustment: Option<LayerAdjustment>,
    /// Optional non-destructive layer style stack.
    pub(crate) style: Option<LayerStyle>,
    /// Non-destructive mask density in `0..=1`.
    #[serde(default = "default_mask_density")]
    pub(crate) mask_density: f32,
    /// Non-destructive mask feather radius in `0..=512`.
    #[serde(default)]
    pub(crate) mask_feather: f32,
    /// Whether layer transforms move the mask with layer pixels.
    #[serde(default = "default_mask_linked")]
    pub(crate) mask_linked: bool,
    /// Optional full source + underlying Gray/R/G/B Blend-If configuration.
    #[serde(default)]
    pub(crate) blend_if_config: Option<BlendIfConfig>,
}

/// Serialized metadata for one hierarchical [`LayerGroup`] in v4 `.darkroom` projects.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct V4GroupMeta {
    /// Unique positive group identifier.
    pub(crate) id: u32,
    /// Human-readable group name.
    pub(crate) name: String,
    /// Optional parent group identifier.
    pub(crate) parent_group_id: Option<u32>,
    /// Group visibility flag.
    pub(crate) visible: bool,
    /// UI disclosure state.
    pub(crate) expanded: bool,
    /// Group opacity in `0..=1`.
    pub(crate) opacity: f32,
    /// Group blend mode (`PassThrough` or isolated).
    pub(crate) blend: Blend,
    /// Clipping flag to lower sibling.
    pub(crate) clipped: bool,
    /// Group mask bypass flag.
    pub(crate) mask_enabled: bool,
    /// Whether a pixel-length group mask follows this metadata record.
    pub(crate) has_mask: bool,
}
