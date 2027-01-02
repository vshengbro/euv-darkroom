use super::*;

/// Inherent implementation of [`BlendMode`].
impl BlendMode {
    /// Return all 27 Photoshop-compatible blend modes in canonical UI order.
    ///
    /// # Returns
    ///
    /// - `&'static [BlendMode]` - Ordered slice of all blend modes.
    pub fn all() -> &'static [BlendMode] {
        &ALL_BLEND_MODES
    }

    /// Return all 28 group blend modes including PassThrough.
    ///
    /// # Returns
    ///
    /// - `&'static [BlendMode]` - Ordered slice of all group blend modes.
    pub fn all_group_modes() -> &'static [BlendMode] {
        &ALL_GROUP_BLEND_MODES
    }

    /// Return the stable snake_case machine key for serialization and agent RPC.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Stable blend mode identifier.
    pub fn key(self) -> &'static str {
        match self {
            Self::Normal => KEY_NORMAL,
            Self::Dissolve => KEY_DISSOLVE,
            Self::Darken => KEY_DARKEN,
            Self::Multiply => KEY_MULTIPLY,
            Self::ColorBurn => KEY_COLOR_BURN,
            Self::LinearBurn => KEY_LINEAR_BURN,
            Self::DarkerColor => KEY_DARKER_COLOR,
            Self::Lighten => KEY_LIGHTEN,
            Self::Screen => KEY_SCREEN,
            Self::ColorDodge => KEY_COLOR_DODGE,
            Self::LinearDodge => KEY_LINEAR_DODGE,
            Self::LighterColor => KEY_LIGHTER_COLOR,
            Self::Overlay => KEY_OVERLAY,
            Self::SoftLight => KEY_SOFT_LIGHT,
            Self::HardLight => KEY_HARD_LIGHT,
            Self::VividLight => KEY_VIVID_LIGHT,
            Self::LinearLight => KEY_LINEAR_LIGHT,
            Self::PinLight => KEY_PIN_LIGHT,
            Self::HardMix => KEY_HARD_MIX,
            Self::Difference => KEY_DIFFERENCE,
            Self::Exclusion => KEY_EXCLUSION,
            Self::Subtract => KEY_SUBTRACT,
            Self::Divide => KEY_DIVIDE,
            Self::Hue => KEY_HUE,
            Self::Saturation => KEY_SATURATION,
            Self::Color => KEY_COLOR,
            Self::Luminosity => KEY_LUMINOSITY,
            Self::PassThrough => KEY_PASS_THROUGH,
        }
    }

    /// Parse a blend mode from its case-insensitive key name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Blend mode name.
    ///
    /// # Returns
    ///
    /// - `Option<BlendMode>` - Matching blend mode if valid.
    pub fn from_key(name: &str) -> Option<BlendMode> {
        let lower: String = name.trim().to_ascii_lowercase().replace('-', "_");
        ALL_GROUP_BLEND_MODES
            .into_iter()
            .find(|mode: &BlendMode| mode.key() == lower)
    }

    /// Blend linear RGB source over linear RGB backdrop using this mode.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Backdrop linear RGB.
    /// - `[f32; 3]` - Source linear RGB.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Blended linear RGB color.
    pub fn blend_rgb(self, backdrop: [f32; 3], source: [f32; 3]) -> [f32; 3] {
        blend_rgb_values(self, backdrop, source)
    }

    /// Composite one straight-alpha source pixel over a straight-alpha backdrop pixel.
    ///
    /// # Arguments
    ///
    /// - `[f32; 4]` - Backdrop straight RGBA.
    /// - `[f32; 4]` - Source straight RGBA (with opacity and mask already applied to alpha).
    /// - `u32` - Pixel column (used for Dissolve).
    /// - `u32` - Pixel row (used for Dissolve).
    ///
    /// # Returns
    ///
    /// - `[f32; 4]` - Composited straight RGBA pixel.
    pub fn composite_pixel(self, backdrop: [f32; 4], source: [f32; 4], x: u32, y: u32) -> [f32; 4] {
        let sa: f32 = if self == Self::Dissolve {
            let eff_a: f32 = sanitize_unit_alpha(source[3]);
            if eff_a <= 0.0 || dissolve_threshold(x, y) >= eff_a {
                0.0
            } else {
                1.0
            }
        } else {
            sanitize_unit_alpha(source[3])
        };
        if sa <= 0.0 {
            return backdrop;
        }
        let da: f32 = sanitize_unit_alpha(backdrop[3]);
        let out_a: f32 = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return [0.0; 4];
        }
        let blended: [f32; 3] = self.blend_rgb(
            [backdrop[0], backdrop[1], backdrop[2]],
            [source[0], source[1], source[2]],
        );
        let mut out: [f32; 4] = [0.0, 0.0, 0.0, out_a];
        for c in 0..3 {
            let mixed: f32 = (1.0 - da) * source[c] + da * blended[c];
            out[c] = (sa * mixed + da * (1.0 - sa) * backdrop[c]) / out_a;
        }
        out
    }

    /// Composite a full straight-alpha source row over a backdrop row with hoisted mode dispatch.
    ///
    /// # Arguments
    ///
    /// - `&mut [[f32; 4]]` - Mutable backdrop straight RGBA row.
    /// - `&[[f32; 4]]` - Source straight RGBA row.
    /// - `Option<&[f32]>` - Optional per-pixel mask in `[0, 1]`.
    /// - `f32` - Layer opacity in `[0, 1]`.
    /// - `u32` - Pixel row coordinate (used for Dissolve).
    pub fn composite_row(
        self,
        dst: &mut [[f32; 4]],
        src: &[[f32; 4]],
        mask: Option<&[f32]>,
        opacity: f32,
        y: u32,
    ) {
        composite_row_dispatch(self, dst, src, mask, opacity, y);
    }
}
