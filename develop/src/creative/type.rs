/// Zipped mutable plane pair with read-only RGBA source pixel chunk.
pub(crate) type VisiblePlanePair<'a> = ((&'a mut [f32], &'a mut [f32]), &'a [[f32; 4]]);
/// Enumerated zipped mutable RGB plane chunk triple for weighted bokeh packing.
pub(crate) type WeightedPlaneChunk<'a> = (usize, ((&'a mut [f32], &'a mut [f32]), &'a mut [f32]));
