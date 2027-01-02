use super::*;

/// Zero-copy or owned linear RGBA32F snapshot view used by fast preview and visual QA paths.
#[derive(Debug)]
pub(crate) enum SnapshotImage<'a> {
    /// Direct zero-copy borrow of a single-layer identity document's pixel buffer.
    Borrowed {
        /// Borrowed source pixel buffer.
        image: &'a Rgba32FImage,
        /// When true, pixels with `alpha <= 0.0` are masked to `[0, 0, 0, 0]` to match `Document::render`.
        mask_zero_alpha: bool,
    },
    /// Owned freshly rendered composite or video frame.
    Owned(Rgba32FImage),
}
