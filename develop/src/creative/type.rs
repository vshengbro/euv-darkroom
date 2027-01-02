/// Zipped mutable plane pair with read-only RGBA source pixel chunk.
pub(crate) type VisiblePlanePair<'a> = ((&'a mut [f32], &'a mut [f32]), &'a [[f32; 4]]);
