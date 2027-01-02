/// Chunked mutable `(L, a, b)` OKLab plane slices paired with source RGBA pixels.
pub(crate) type OklabChunkTuple<'a> = (&'a mut [f32], &'a mut [f32], &'a mut [f32], &'a [[f32; 4]]);
