/// Parallel strip tuple pairing strip index with estimate, horizontal scratch and correlation blocks.
pub(crate) type UpdateStripTuple<'a> = (usize, ((&'a mut [f32], &'a mut [f32]), &'a mut [f32]));
