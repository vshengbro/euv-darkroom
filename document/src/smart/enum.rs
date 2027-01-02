use super::*;

/// Re-editable non-destructive filter operation inside a [`SmartObject`] filter stack.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartFilterKind {
    /// Separable O(1) Gaussian blur with radius in `0..=256`.
    GaussianBlur {
        /// Blur radius in pixels.
        radius: f32,
    },
    /// Luminance/RGB unsharp mask sharpening.
    UnsharpMask {
        /// Sharpening strength in `0..=5`.
        amount: f32,
        /// Blur radius in `0.1..=256`.
        radius: f32,
        /// Minimum delta threshold in `0..=1`.
        threshold: f32,
    },
    /// High-pass detail isolation centered at `0.5`.
    HighPass {
        /// Separation radius in `0.1..=256`.
        radius: f32,
    },
    /// Directional linear motion blur.
    MotionBlur {
        /// Motion angle in degrees (`-360..=360`).
        angle_deg: f32,
        /// Total blur streak length in pixels (`0..=256`).
        distance: f32,
    },
    /// Spin or zoom radial blur around normalized center `(cx, cy)`.
    RadialBlur {
        /// Normalized center in `[-1, 2]`.
        center: (f32, f32),
        /// Blur strength in `0..=100`.
        amount: f32,
        /// `true` for zoom blur, `false` for rotational spin blur.
        zoom: bool,
    },
    /// Deterministic film/sensor noise generator.
    AddNoise {
        /// Noise standard deviation / amplitude in `0..=2`.
        amount: f32,
        /// `true` for Gaussian distribution, `false` for uniform.
        gaussian: bool,
        /// `true` for luminance-matched monochromatic noise.
        monochromatic: bool,
        /// Deterministic PRNG seed.
        seed: u64,
    },
    /// Per-channel rank-order median filter (`radius` in `1..=16`).
    Median {
        /// Square window half-radius in pixels.
        radius: u32,
    },
    /// Directional relief emboss centered at `0.5`.
    Emboss {
        /// Illumination angle in degrees (`-360..=360`).
        angle_deg: f32,
        /// Sample offset distance in pixels (`1..=32`).
        height: u32,
        /// Relief amplification factor (`0..=10`).
        amount: f32,
    },
    /// UV displacement warp driven by a 2-channel `[r, g]` map centered at `0.5`.
    DisplacementMap {
        /// Horizontal displacement scale in pixels (`-512..=512`).
        scale_x: f32,
        /// Vertical displacement scale in pixels (`-512..=512`).
        scale_y: f32,
        /// Wrap UV coordinates toroidally when `true`, or clamp to canvas edges when `false`.
        wrap: bool,
        /// Displacement map width in pixels.
        map_width: u32,
        /// Displacement map height in pixels.
        map_height: u32,
        /// Row-major `[r, g]` displacement channels in `0..=1` (`0.5` = zero displacement).
        map_rg: Vec<[f32; 2]>,
    },
    /// Physically inspired polygonal bokeh Lens Blur accelerated via 2D FFT convolution.
    LensBlur {
        /// Aperture bokeh radius in pixels (`0..=32`; `0` is identity).
        radius: f32,
        /// Iris blade count (`0` for circular disk, `3..=12` for regular polygon).
        blades: u32,
        /// Iris blade rotation angle in degrees (`-360..=360`).
        rotation_deg: f32,
        /// Specular highlight bloom boost in `0..=1`.
        specular_brightness: f32,
        /// Luminance threshold above which specular highlights bloom (`0..=10`).
        specular_threshold: f32,
    },
    /// Rectangular morphological Minimum filter accelerated via O(1) Van Herk erosion (`radius` in `0..=64`).
    Minimum {
        /// Square window half-width in pixels (`0..=64`).
        radius: u32,
    },
    /// Rectangular morphological Maximum filter accelerated via O(1) Van Herk dilation (`radius` in `0..=64`).
    Maximum {
        /// Square window half-width in pixels (`0..=64`).
        radius: u32,
    },
}
