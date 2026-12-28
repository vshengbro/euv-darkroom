use super::*;

/// Provides a public development operation.
impl Develop {
    /// Counts display-referred sRGB values in 256 bins per RGB channel.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear sRGB RGBA image; alpha is ignored.
    ///
    /// # Returns
    ///
    /// - `[[u32; 256]; 3]` - Display-bin counts. Values below zero count as black and HDR values count at 255.
    pub fn histogram(image: &Rgba32FImage) -> [[u32; 256]; 3] {
        let chunk: usize = (image.as_raw().len() / 4)
            .div_ceil(rayon::current_num_threads() * 4)
            .max(16384);
        let local: Vec<Box<[[u32; 256]; 3]>> = image
            .as_raw()
            .par_chunks(chunk * 4)
            .map(|block: &[f32]| {
                let mut bins: Box<[[u32; 256]; 3]> = Box::new([[0; 256]; 3]);
                for pixel in block.as_chunks::<4>().0 {
                    for channel in 0..3 {
                        bins[channel][display_bin(pixel[channel])] += 1;
                    }
                }
                bins
            })
            .collect();
        let mut counts: [[u32; 256]; 3] = [[0; 256]; 3];
        for partial in local {
            for (bins, block) in counts.iter_mut().zip(partial.iter()) {
                for (value, increment) in bins.iter_mut().zip(block) {
                    *value += *increment;
                }
            }
        }
        counts
    }
}
