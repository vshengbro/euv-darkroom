use super::*;

impl<'a> Reader<'a> {
    /// Create a cursor over PSD bytes.
    ///
    /// # Arguments
    /// - `&'a [u8]` - Complete borrowed byte slice.
    ///
    /// # Returns
    /// `Self` - Cursor positioned at the first byte.
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    /// Return the number of unread bytes.
    ///
    /// # Returns
    /// `usize` - Remaining byte count.
    pub(crate) fn remaining(&self) -> usize {
        self.get_bytes().len() - self.get_position()
    }

    /// Return whether all bytes have been consumed.
    ///
    /// # Returns
    /// `bool` - Whether no bytes remain.
    pub(crate) fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Borrow and advance over a validated byte range.
    ///
    /// # Arguments
    /// - `usize` - Requested byte count.
    ///
    /// # Returns
    /// `Result<&'a [u8], String>` - Borrowed bytes or a bounds error.
    pub(crate) fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end: usize = self
            .get_position()
            .checked_add(length)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let bytes: &[u8] = self
            .get_bytes()
            .get(self.get_position()..end)
            .ok_or_else(|| PSD_ERROR_TRUNCATED.to_string())?;
        self.set_position(end);
        Ok(bytes)
    }

    /// Advance over a validated byte range.
    ///
    /// # Arguments
    /// - `usize` - Requested byte count.
    ///
    /// # Returns
    /// `Result<(), String>` - Success or a bounds error.
    pub(crate) fn skip(&mut self, length: usize) -> Result<(), String> {
        self.take(length).map(|_| ())
    }

    /// Read one big-endian byte.
    ///
    /// # Returns
    /// `Result<u8, String>` - Byte value or a truncation error.
    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    /// Read one big-endian unsigned 16-bit integer.
    ///
    /// # Returns
    /// `Result<u16, String>` - Integer value or a truncation error.
    pub(crate) fn u16(&mut self) -> Result<u16, String> {
        let bytes: [u8; 2] = self
            .take(2)?
            .try_into()
            .map_err(|_| PSD_ERROR_TRUNCATED.to_string())?;
        Ok(u16::from_be_bytes(bytes))
    }

    /// Read one big-endian signed 16-bit integer.
    ///
    /// # Returns
    /// `Result<i16, String>` - Integer value or a truncation error.
    pub(crate) fn i16(&mut self) -> Result<i16, String> {
        Ok(self.u16()? as i16)
    }

    /// Read one big-endian unsigned 32-bit integer.
    ///
    /// # Returns
    /// `Result<u32, String>` - Integer value or a truncation error.
    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| PSD_ERROR_TRUNCATED.to_string())?;
        Ok(u32::from_be_bytes(bytes))
    }

    /// Read one big-endian unsigned 64-bit integer.
    ///
    /// # Returns
    /// `Result<u64, String>` - Integer value or a truncation error.
    pub(crate) fn u64(&mut self) -> Result<u64, String> {
        let bytes: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| PSD_ERROR_TRUNCATED.to_string())?;
        Ok(u64::from_be_bytes(bytes))
    }

    /// Read a PSD or PSB length as a bounded byte count.
    ///
    /// # Arguments
    /// - `u16` - File version, either one or two.
    ///
    /// # Returns
    /// `Result<usize, String>` - Validated length or a bounds error.
    pub(crate) fn length(&mut self, version: u16) -> Result<usize, String> {
        let length: u64 = if version == 2 {
            self.u64()?
        } else {
            u64::from(self.u32()?)
        };
        usize::try_from(length).map_err(|_| PSD_ERROR_LENGTH.to_string())
    }

    /// Read one big-endian signed 32-bit integer.
    ///
    /// # Returns
    /// `Result<i32, String>` - Integer value or a truncation error.
    pub(crate) fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }
}

/// Inherent implementation of [`PsdLayer`].
impl PsdLayer {
    /// Construct a validated layer without changing its straight-alpha samples.
    ///
    /// # Arguments
    /// - `String` - User-visible layer name.
    /// - `bool` - Initial visibility.
    /// - `f32` - Opacity in the inclusive range 0..=1.
    /// - `PsdBlend` - Photoshop blend mode.
    /// - `Rgba32FImage` - Full-canvas straight-alpha linear image.
    ///
    /// # Returns
    /// `Result<Self, String>` - Validated layer or a descriptive error.
    pub fn new(
        name: String,
        visible: bool,
        opacity: f32,
        blend: PsdBlend,
        image: Rgba32FImage,
    ) -> Result<Self, String> {
        validate_image(&image)?;
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(PSD_ERROR_OPACITY.to_string());
        }
        Ok(Self {
            name,
            visible,
            opacity,
            blend,
            image,
            mask: None,
            mask_enabled: true,
            clipped: false,
        })
    }

    /// Attach a validated full-canvas layer mask.
    ///
    /// # Arguments
    /// - `Vec<f32>` - Full-canvas mask samples in the inclusive range 0..=1.
    /// - `bool` - Whether the mask affects compositing.
    ///
    /// # Returns
    /// `Result<Self, String>` - Layer with the mask or a validation error.
    pub fn with_mask(self, mask: Vec<f32>, enabled: bool) -> Result<Self, String> {
        if mask.len() != self.get_image().width() as usize * self.get_image().height() as usize
            || mask
                .iter()
                .any(|value: &f32| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err(PSD_ERROR_MASK.to_string());
        }
        let mut layer: Self = self;
        layer.mask = Some(mask);
        layer.mask_enabled = enabled;
        Ok(layer)
    }

    /// Set whether compositing is restricted by the underlying layer alpha.
    ///
    /// # Arguments
    /// - `bool` - Clipping state.
    ///
    /// # Returns
    /// `Self` - Layer with updated clipping metadata.
    pub fn with_clipped(self, clipped: bool) -> Self {
        Self { clipped, ..self }
    }

    /// Borrow the full-canvas mask samples when present.
    ///
    /// # Returns
    /// `Option<&[f32]>` - Mask samples independent of the enabled state.
    pub fn mask(&self) -> Option<&[f32]> {
        let Self { mask, .. } = self;
        mask.as_deref()
    }

    /// Borrow the layer name without cloning it.
    ///
    /// # Returns
    /// `&String` - Stored layer name.
    pub fn get_name_ref(&self) -> &String {
        self.get_name()
    }
}

/// Inherent implementation of [`Formats`].
impl Formats {
    /// Decode a PSD v1 or PSB v2 RGB file into bottom-to-top layers.
    ///
    /// # Arguments
    /// - `&[u8]` - Complete PSD or PSB file contents.
    ///
    /// # Returns
    /// `Result<Vec<PsdLayer>, String>` - Validated layers or a descriptive error.
    pub fn decode_psd(bytes: &[u8]) -> Result<Vec<PsdLayer>, String> {
        decode_psd(bytes)
    }

    /// Encode bottom-to-top layers as a PSD v1 RGB file with 32-bit float samples.
    ///
    /// # Arguments
    /// - `&[PsdLayer]` - Validated layers sharing one full-canvas size.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - PSD bytes or a descriptive error.
    pub fn encode_psd(layers: &[PsdLayer]) -> Result<Vec<u8>, String> {
        encode_psd(layers)
    }

    /// Encode bottom-to-top layers as a PSB v2 RGB file with 32-bit float samples.
    /// Layer channels prefer ZIP prediction compression and fall back to RAW/RLE.
    ///
    /// # Arguments
    /// - `&[PsdLayer]` - Validated layers sharing one full-canvas size.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - PSB bytes or a descriptive error.
    pub fn encode_psb(layers: &[PsdLayer]) -> Result<Vec<u8>, String> {
        encode_document(layers, PSB_VERSION)
    }
}
