use super::*;

/// Inherent implementation of [`SnapshotImage`].
impl<'a> SnapshotImage<'a> {
    /// Borrows the underlying linear RGBA32F image buffer.
    ///
    /// # Returns
    /// `&Rgba32FImage` - Underlying image reference.
    pub(crate) fn image(&self) -> &Rgba32FImage {
        match self {
            Self::Borrowed { image, .. } => image,
            Self::Owned(image) => image,
        }
    }

    /// Reports whether zero-alpha pixels must be masked to zero RGB to match `Document::render`.
    ///
    /// # Returns
    /// `bool` - True for borrowed single-layer passthrough buffers.
    pub(crate) fn mask_zero_alpha(&self) -> bool {
        match self {
            Self::Borrowed {
                mask_zero_alpha, ..
            } => *mask_zero_alpha,
            Self::Owned(_) => false,
        }
    }

    /// Returns the `(width, height)` pixel dimensions of this snapshot.
    ///
    /// # Returns
    /// `(u32, u32)` - Image width and height in pixels.
    pub(crate) fn dimensions(&self) -> (u32, u32) {
        self.image().dimensions()
    }
}
