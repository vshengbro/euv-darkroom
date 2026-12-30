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
}
