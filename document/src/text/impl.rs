use super::*;

/// Default specification for [`TextLayerData`].
impl Default for TextLayerData {
    /// Returns an empty 24px white left-aligned text layer specification at the origin.
    ///
    /// # Returns
    ///
    /// - `Self` - Default text layer data.
    fn default() -> Self {
        Self {
            text: String::new(),
            origin: (0.0, 0.0),
            font_size: 24.0,
            tracking: 0.0,
            leading: DEFAULT_TEXT_LEADING,
            align: TextAlign::Left,
            wrap_width: None,
            fill_color: [1.0, 1.0, 1.0, 1.0],
            stroke_color: None,
            stroke_width: 0.0,
        }
    }
}

/// Inherent constructors, validation, layout, and rasterization for [`TextLayerData`].
impl TextLayerData {
    /// Returns the borrowed UTF-8 text string.
    ///
    /// # Returns
    ///
    /// - `&str` - Stored text content.
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Constructs a single-style text layer specification with standard leading and left alignment.
    ///
    /// # Arguments
    ///
    /// - `String` - UTF-8 text string.
    /// - `(f32, f32)` - Top-left anchor `(x, y)` in pixels.
    /// - `f32` - Font size in pixels (`4..=512`).
    /// - `[f32; 4]` - Linear RGBA fill color.
    ///
    /// # Returns
    ///
    /// - `Self` - Configured text layer data.
    pub fn simple(text: String, origin: (f32, f32), font_size: f32, fill_color: [f32; 4]) -> Self {
        let mut data: Self = Self::default();
        data.set_text(text);
        data.set_origin(origin);
        data.set_font_size(font_size);
        data.set_fill_color(fill_color);
        data
    }

    /// Validates text size, typography metrics, wrap width, and fill/stroke colors.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let text: &str = self.get_text();
        let origin: (f32, f32) = self.get_origin();
        let font_size: f32 = self.get_font_size();
        let tracking: f32 = self.get_tracking();
        let leading: f32 = self.get_leading();
        let sw: f32 = self.get_stroke_width();
        if text.is_empty()
            || text.len() > MAX_TEXT_BYTES
            || !origin.0.is_finite()
            || !origin.1.is_finite()
            || !font_size.is_finite()
            || !(MIN_TEXT_FONT_SIZE..=MAX_TEXT_FONT_SIZE).contains(&font_size)
            || !tracking.is_finite()
            || !(MIN_TEXT_TRACKING..=MAX_TEXT_TRACKING).contains(&tracking)
            || !leading.is_finite()
            || !(MIN_TEXT_LEADING..=MAX_TEXT_LEADING).contains(&leading)
            || !sw.is_finite()
            || !(0.0..=MAX_TEXT_STROKE_WIDTH).contains(&sw)
        {
            return Err(ERROR_TEXT_LAYER_INVALID.to_owned());
        }
        if let Some(wrap) = self.get_wrap_width()
            && (!wrap.is_finite() || wrap <= 0.0)
        {
            return Err(ERROR_TEXT_LAYER_INVALID.to_owned());
        }
        validate_color(self.get_fill_color())?;
        if let Some(sc) = self.get_stroke_color() {
            validate_color(sc)?;
        }
        Ok(())
    }

    /// Computes wrapped text lines according to explicit newlines and optional `wrap_width`.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<u32>>` - Unicode codepoints for each laid-out line.
    pub fn layout_lines(&self) -> Vec<Vec<u32>> {
        layout_text_lines(self)
    }

    /// Rasterizes this text specification into a smooth SDF anti-aliased RGBA32F image.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Target canvas `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Rendered transparent-background text layer image.
    pub fn rasterize(&self, dims: (u32, u32)) -> Rgba32FImage {
        self.rasterize_for_doc(SHARED_ANON_DOC_ID, dims)
    }

    /// Rasterizes this text specification using the sharded render cache partition for `doc_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier.
    /// - `(u32, u32)` - Target canvas `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Rendered transparent-background text layer image.
    pub(crate) fn rasterize_for_doc(&self, doc_id: u64, dims: (u32, u32)) -> Rgba32FImage {
        cached_text_raster(doc_id, self, dims)
    }
}
