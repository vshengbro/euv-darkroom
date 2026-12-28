use super::*;

/// Implements the `validate_frame` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `Option<(u32, u32)>` - A `Option<(u32, u32)>` parameter.
///
/// # Returns
///
/// - `Result<(), String>` - Result of the operation; an `Err` variant on failure.
pub(crate) fn validate_frame(
    image: &Rgba32FImage,
    expected: Option<(u32, u32)>,
) -> Result<(), String> {
    if image.width() == 0 || image.height() == 0 {
        return Err(String::from(ERROR_EMPTY_IMAGE));
    }
    if expected.is_some_and(|dimensions: (u32, u32)| image.dimensions() != dimensions) {
        return Err(String::from(ERROR_DIMENSIONS));
    }
    for pixel in image.as_raw().as_chunks::<4>().0 {
        if pixel[..3].iter().any(|value: &f32| !value.is_finite()) {
            return Err(String::from(ERROR_NONFINITE));
        }
    }
    Ok(())
}
