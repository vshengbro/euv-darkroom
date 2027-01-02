/// Parallel strip tuple pairing strip index with mutable starless and stars-only RGBA blocks.
pub(crate) type RgbaStripPair<'a> = (usize, (&'a mut [[f32; 4]], &'a mut [[f32; 4]]));
