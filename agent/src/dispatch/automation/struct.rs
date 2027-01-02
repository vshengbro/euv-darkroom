use super::*;

/// Extracted photo layer data and properties transferred across sessions.
#[derive(Clone, Debug)]
pub(crate) struct TransferredLayer {
    /// Target layer display name.
    pub(crate) name: String,
    /// Cloned source pixel image.
    pub(crate) image: Rgba32FImage,
    /// Visibility flag.
    pub(crate) visible: bool,
    /// Layer opacity in `0..=1`.
    pub(crate) opacity: f32,
    /// Layer fill opacity in `0..=1`.
    pub(crate) fill_opacity: f32,
    /// Compositing blend mode.
    pub(crate) blend: Blend,
    /// Clipping mask attachment flag.
    pub(crate) clipped: bool,
    /// Transparency lock flag.
    pub(crate) lock_alpha: bool,
    /// Pixel lock flag.
    pub(crate) lock_pixels: bool,
    /// Four-channel tone curves.
    pub(crate) curves: [[f32; 5]; 4],
    /// Optional non-destructive layer adjustment.
    pub(crate) adjustment: Option<LayerAdjustment>,
    /// Optional non-destructive layer style stack.
    pub(crate) style: Option<LayerStyle>,
    /// Optional cloned white-reveals layer mask.
    pub(crate) mask: Option<Vec<f32>>,
    /// Mask enabled flag.
    pub(crate) mask_enabled: bool,
}
