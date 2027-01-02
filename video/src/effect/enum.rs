use super::*;

/// Composable non-destructive video effect applied in linear RGBA32F color space.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum VideoEffect {
    /// Separable O(1)-per-pixel 3-pass Gaussian blur approximating sigma equal to `radius`.
    GaussianBlur {
        /// Blur sigma/radius in output pixels (`0.0..=128.0`).
        radius: f32,
    },
    /// Directional linear motion blur along `angle_deg`.
    MotionBlur {
        /// Motion direction angle in degrees (`0.0` = horizontal).
        angle_deg: f32,
        /// Total blur trail length in output pixels.
        distance_px: f32,
        /// Number of tap samples along the trail (`2..=64`).
        samples: u32,
    },
    /// Radial zoom or rotational spin blur anchored at `(center_x, center_y)`.
    RadialBlur {
        /// Normalized horizontal center in `0..=1`.
        center_x: f32,
        /// Normalized vertical center in `0..=1`.
        center_y: f32,
        /// Zoom pull fraction or spin angle in radians.
        strength: f32,
        /// When true applies rotational spin blur; when false applies zoom blur.
        spin: bool,
        /// Number of tap samples (`2..=64`).
        samples: u32,
    },
    /// Half-resolution bright-pass optical highlight bloom.
    Bloom {
        /// Linear luminance threshold above which highlights emit glow.
        threshold: f32,
        /// Glow spread radius in output pixels.
        radius: f32,
        /// Additive bloom gain multiplier.
        intensity: f32,
    },
    /// Warm film-emulsion red/amber halation scatter around bright highlights.
    Halation {
        /// Linear luminance threshold above which halation scatters.
        threshold: f32,
        /// Scatter radius in output pixels.
        radius: f32,
        /// Additive halation gain multiplier.
        intensity: f32,
        /// Warmth tint factor in `0..=1` biasing red over blue.
        warmth: f32,
    },
    /// Smooth optical edge darkening or brightening vignette.
    Vignette {
        /// Darkening strength (`> 0`) or brightening strength (`< 0`) in `-1..=1`.
        amount: f32,
        /// Normalized radius midpoint in `0..=1` where falloff is centered.
        midpoint: f32,
        /// Transition softness width in `0..=1`.
        feather: f32,
        /// Shape roundness blending box (`0.0`) to circular (`1.0`).
        roundness: f32,
    },
    /// Lateral or radial RGB chromatic aberration channel dispersion.
    ChromaticAberration {
        /// Channel dispersion strength (`-0.5..=0.5`).
        strength: f32,
        /// When true scales dispersion radially from frame center; otherwise shifts horizontally.
        radial: bool,
    },
    /// Brown-Conrady radial barrel (`k1 > 0`) or pincushion (`k1 < 0`) lens distortion.
    LensDistortion {
        /// Primary quadratic radial distortion coefficient.
        k1: f32,
        /// Secondary quartic radial distortion coefficient.
        k2: f32,
        /// Post-distortion optical zoom multiplier (`0.1..=10.0`).
        zoom: f32,
    },
    /// Soft alpha-projected drop shadow composited beneath the source frame.
    DropShadow {
        /// Horizontal shadow offset in output pixels.
        offset_x: f32,
        /// Vertical shadow offset in output pixels.
        offset_y: f32,
        /// Gaussian shadow softness radius in pixels.
        blur_radius: f32,
        /// Linear straight-alpha shadow RGBA color.
        color: [f32; 4],
    },
    /// Four-point projective homography warping the frame onto an arbitrary destination quad.
    CornerPin {
        /// Normalized destination top-left corner `[x, y]`.
        top_left: [f32; 2],
        /// Normalized destination top-right corner `[x, y]`.
        top_right: [f32; 2],
        /// Normalized destination bottom-right corner `[x, y]`.
        bottom_right: [f32; 2],
        /// Normalized destination bottom-left corner `[x, y]`.
        bottom_left: [f32; 2],
    },
    /// Motion-aware temporal bilateral denoiser smoothing static noise while rejecting moving edges without ghosting.
    TemporalDenoise {
        /// Temporal smoothing strength in `0.0..=1.0`.
        strength: f32,
        /// Per-pixel linear RGB delta above which neighbor frames are strictly rejected to prevent ghosting.
        motion_threshold: f32,
        /// Temporal half-window radius in frames (`1..=4`) sampled on each side during timeline rendering.
        radius_frames: u8,
    },
    /// Crisp SMPTE `HH:MM:SS:FF` dailies timecode burn-in overlay rendered at exact timeline timestamp.
    TimecodeBurnIn {
        /// Reference SMPTE frame rate in frames per second (`1.0..=240.0`).
        fps: f64,
        /// Starting timecode offset in seconds added to the current timeline timestamp.
        start_offset_sec: f64,
        /// Relative font scale multiplier (`0.5..=3.0`, default `1.0`).
        font_scale: f32,
        /// Burn-in overlay opacity in `0.0..=1.0`.
        opacity: f32,
    },
    /// Commercial arbitrary-color OKLab chroma keyer with despill, matte choke and edge feathering.
    ChromaKey {
        /// Linear RGB screen color to key out (e.g. `[0.0, 1.0, 0.0]` green or `[0.0, 0.0, 1.0]` blue).
        key_color: [f32; 3],
        /// Core matte rejection radius in OKLab space (`0.0..=1.0`).
        tolerance: f32,
        /// Smooth alpha edge transition ramp width beyond `tolerance` (`0.0..=1.0`).
        softness: f32,
        /// Screen color spill suppression strength on foreground edges (`0.0..=1.0`).
        spill_suppress: f32,
        /// Matte edge choke (`> 0` shrinks foreground) or expand (`< 0`), in pixels (`-8.0..=8.0`).
        choke_px: f32,
        /// Matte alpha Gaussian feather blur radius in pixels (`0.0..=16.0`).
        feather_px: f32,
    },
    /// Cinema horizontal anamorphic lens flare streak glare radiating from bright specular highlights.
    AnamorphicStreak {
        /// Linear luminance threshold above which specular highlights emit streaks.
        threshold: f32,
        /// Horizontal optical decay length in pixels (`1.0..=512.0`).
        length_px: f32,
        /// Additive streak brightness multiplier (`0.0..=10.0`).
        intensity: f32,
        /// Linear RGB optical streak color tint (e.g. `[0.25, 0.55, 1.0]` cinema blue).
        tint: [f32; 3],
    },
    /// DaVinci-style real-time edge-preserving bilateral-grid skin beauty smoother and portrait denoiser.
    SkinBeautyDenoise {
        /// Smoothing blend strength in `0.0..=1.0`.
        strength: f32,
        /// Bilateral spatial smoothing radius in pixels (`1.0..=32.0`).
        spatial_sigma: f32,
        /// Bilateral edge-preservation range threshold (`0.01..=0.5`).
        range_sigma: f32,
        /// Skin-tone selectivity in `0.0..=1.0` (`0.0` = full-frame bilateral denoise, `1.0` = skin hues only).
        skin_protect: f32,
    },
}
