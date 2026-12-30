/// Per-block counts, raw moments and inclusive source extrema.
pub(super) type CoveragePart = ([u64; 2], [f64; 3], [u32; 4]);

pub(crate) type ClippedPixel<'a, 'b> = ((usize, (&'a mut [f32], &'b [f32])), &'a mut f32);
