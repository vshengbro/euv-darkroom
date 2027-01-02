/// Thin-Plate Spline RBF center coordinates and per-channel augmented weights.
pub(crate) type TpsModel = (Vec<[f64; 2]>, Vec<[f64; 3]>);

/// Parallel strip tuple pairing strip index with mutable corrected and sky-model RGBA chunks.
pub(crate) type RgbaStripPair<'a> = (usize, (&'a mut [[f32; 4]], &'a mut [[f32; 4]]));
