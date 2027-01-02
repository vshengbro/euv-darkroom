use super::*;

/// Inherent accessors and validation for [`LayerCompEntry`].
impl LayerCompEntry {
    /// Returns the captured layer name.
    ///
    /// # Returns
    ///
    /// - `&str` - Captured layer name.
    pub fn get_layer_name(&self) -> &str {
        &self.layer_name
    }

    /// Validates captured layer name, opacity, and blend mode.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        validate_name(self.get_layer_name())?;
        let opacity: f32 = self.get_opacity();
        let bad_opacity: bool = !opacity.is_finite() || !(0.0..=1.0).contains(&opacity);
        if bad_opacity || self.get_blend() == Blend::PassThrough {
            return Err(ERROR_LAYER_COMP_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Inherent accessors and validation for [`LayerComp`].
impl LayerComp {
    /// Returns the Layer Comp name.
    ///
    /// # Returns
    ///
    /// - `&str` - Layer Comp name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the Layer Comp descriptive comment.
    ///
    /// # Returns
    ///
    /// - `&str` - Layer Comp comment text.
    pub fn get_comment(&self) -> &str {
        &self.comment
    }

    /// Returns the slice of captured per-layer entries.
    ///
    /// # Returns
    ///
    /// - `&[LayerCompEntry]` - Ordered per-layer snapshots.
    pub fn get_entries(&self) -> &[LayerCompEntry] {
        &self.entries
    }

    /// Validates the Layer Comp name, comment size, entry count, and every entry.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        validate_name(self.get_name())?;
        let bad_comment: bool = self.get_comment().len() > MAX_COMP_COMMENT_BYTES;
        let bad_entries: bool = self.get_entries().len() > MAX_LAYERS;
        if bad_comment || bad_entries {
            return Err(ERROR_LAYER_COMP_INVALID.to_owned());
        }
        for entry in self.get_entries() {
            entry.validate()?;
        }
        Ok(())
    }
}
