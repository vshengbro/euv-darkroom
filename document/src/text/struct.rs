use super::*;

/// Editable non-destructive typography specification for a text layer.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct TextLayerData {
    /// UTF-8 text content (supports newlines and Unicode/CJK).
    #[get(skip)]
    pub(crate) text: String,
    /// Top-left anchor `(x, y)` in document pixel coordinates.
    #[get(type(copy))]
    pub(crate) origin: (f32, f32),
    /// Font height in pixels (`4..=512`).
    #[get(type(copy))]
    pub(crate) font_size: f32,
    /// Additional horizontal letter spacing in pixels (`-128..=256`).
    #[get(type(copy))]
    pub(crate) tracking: f32,
    /// Line-height multiplier (`0.5..=4.0`).
    #[get(type(copy))]
    pub(crate) leading: f32,
    /// Horizontal line alignment.
    #[get(type(copy))]
    pub(crate) align: TextAlign,
    /// Optional maximum paragraph width in pixels for automatic line wrapping.
    #[get(type(copy))]
    pub(crate) wrap_width: Option<f32>,
    /// Linear RGBA glyph fill color.
    #[get(type(copy))]
    pub(crate) fill_color: [f32; 4],
    /// Optional linear RGBA glyph outline stroke color.
    #[get(type(copy))]
    pub(crate) stroke_color: Option<[f32; 4]>,
    /// Outer stroke width in pixels (`0..=64`).
    #[get(type(copy))]
    pub(crate) stroke_width: f32,
}
