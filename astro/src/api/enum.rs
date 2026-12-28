/// Registration model used to place frames in the reference coordinate system.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Registration {
    /// Centroid and limb fitting of a compact planetary disc.
    Planet,
    /// Star detection, invariant pair matching, rotation and translation.
    Stars,
    /// Multi-point texture correlation and blended local displacement.
    Surface,
    /// Identity registration; input order and pixels are preserved.
    #[default]
    None,
}

/// Per-pixel combination after quality selection and robust rejection.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Combine {
    /// Arithmetic mean of retained samples.
    #[default]
    Mean,
    /// Mean after median absolute-deviation sigma clipping.
    Sigma,
    /// Component-wise median of retained samples.
    Median,
    /// Brightest retained sample in each color channel.
    Maximum,
}
