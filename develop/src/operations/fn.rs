use super::*;

/// Implements the `fusion_weights` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
///
/// # Returns
///
/// - `Vec<f32>` - A `Vec<f32>` value.
pub(crate) fn fusion_weights(image: &Rgba32FImage) -> Vec<f32> {
    let plane: Vec<f32> = luma_plane(image);
    let blurred: Vec<f32> = box_blur_plane(&plane, image.width(), image.height(), 1);
    image
        .as_raw()
        .par_chunks_exact(4)
        .enumerate()
        .map(|(index, pixel): (usize, &[f32])| {
            let mut exposed: f32 = 1.0;
            for value in pixel.iter().take(3) {
                let normalized: f32 = (finite_nonnegative(*value) - SCENE_GRAY) / SCENE_GRAY;
                exposed *= (-0.5 * normalized * normalized).exp();
            }
            let well_exposed: f32 = exposed.cbrt();
            let contrast: f32 = (plane[index] - blurred[index]).abs();
            let maximum: f32 = pixel[0].max(pixel[1]).max(pixel[2]);
            let minimum: f32 = pixel[0].min(pixel[1]).min(pixel[2]);
            let chroma: f32 = (maximum - minimum) / (maximum + EPSILON);
            (well_exposed * (contrast + EPSILON) * (chroma + EPSILON)).max(EPSILON)
        })
        .collect()
}
