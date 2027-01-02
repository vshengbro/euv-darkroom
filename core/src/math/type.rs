/// Parallel chunk tuple for de-interleaving RGBA pixels into planar R, G, B slices.
pub(crate) type PlanarRgbSwizzleChunk<'a> =
    (&'a [[f32; 4]], &'a mut [f32], &'a mut [f32], &'a mut [f32]);
