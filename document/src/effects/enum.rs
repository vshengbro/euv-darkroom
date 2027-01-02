use super::*;

/// Contour alignment for a non-destructive layer stroke style.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokePosition {
    /// Render the stroke strictly inside the layer's opaque alpha silhouette.
    Inside,
    /// Straddle the layer's alpha contour symmetrically inside and outside.
    Center,
    /// Render the stroke outside the layer's alpha silhouette.
    #[default]
    Outside,
}

/// Non-destructive Photoshop adjustment or procedural fill layer evaluated dynamically during compositing.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayerAdjustment {
    /// Linear exposure in stops, black offset, and midtone gamma.
    Exposure {
        /// Exposure shift in stops (`-10..=10`).
        exposure: f32,
        /// Linear additive offset (`-1..=1`).
        offset: f32,
        /// Midtone gamma (`0.1..=10`).
        gamma: f32,
    },
    /// Linear brightness and midtone contrast around middle gray.
    BrightnessContrast {
        /// Brightness shift (`-1..=1`).
        brightness: f32,
        /// Contrast strength (`-1..=1`).
        contrast: f32,
    },
    /// Input black/gamma/white remapped onto output black/white.
    Levels {
        /// Input black point (`0..1`).
        black: f32,
        /// Midtone gamma (`0.1..=10`).
        gamma: f32,
        /// Input white point (`black..=1`).
        white: f32,
        /// Output black floor (`0..=1`).
        out_black: f32,
        /// Output white ceiling (`0..=1`).
        out_white: f32,
    },
    /// Per-channel Levels adjustment `[black, gamma, white, out_black, out_white]` for master and RGB.
    LevelsChannels {
        /// Master luminance levels `[black, gamma, white, out_black, out_white]`.
        master: [f32; 5],
        /// Red channel levels `[black, gamma, white, out_black, out_white]`.
        red: [f32; 5],
        /// Green channel levels `[black, gamma, white, out_black, out_white]`.
        green: [f32; 5],
        /// Blue channel levels `[black, gamma, white, out_black, out_white]`.
        blue: [f32; 5],
    },
    /// Global Hue/Saturation/Lightness adjustment in sRGB-perceptual HSL space.
    Hsl {
        /// Hue rotation in degrees (`-180..=180`).
        hue: f32,
        /// Saturation shift (`-1..=1`).
        saturation: f32,
        /// Lightness shift (`-1..=1`).
        lightness: f32,
    },
    /// Master + 6-hue-band (`[R, Y, G, C, B, M]`) HSL adjustment with optional colorize mode.
    HslChannels {
        /// Master `[hue_deg, saturation, lightness]`.
        master: [f32; 3],
        /// Six hue-band `[hue_deg, saturation, lightness]` offsets in `[R, Y, G, C, B, M]` order.
        bands: [[f32; 3]; 6],
        /// Monochrome colorize mode using master hue and saturation.
        colorize: bool,
    },
    /// Three-zone RGB color balance across shadows, midtones, and highlights.
    ColorBalance {
        /// Shadow RGB shift (`-1..=1` per channel).
        shadows: [f32; 3],
        /// Midtone RGB shift (`-1..=1` per channel).
        midtones: [f32; 3],
        /// Highlight RGB shift (`-1..=1` per channel).
        highlights: [f32; 3],
    },
    /// Three-zone RGB color balance with optional Rec. 709 luminance preservation.
    ColorBalanceEx {
        /// Shadow RGB shift (`-1..=1` per channel).
        shadows: [f32; 3],
        /// Midtone RGB shift (`-1..=1` per channel).
        midtones: [f32; 3],
        /// Highlight RGB shift (`-1..=1` per channel).
        highlights: [f32; 3],
        /// Preserve Rec. 709 luminance after shifting color balance.
        preserve_luminosity: bool,
    },
    /// Six-hue Black & White channel mixer (`[R, Y, G, C, B, M]`).
    BlackAndWhite {
        /// Per-hue monochrome weights (`-2..=3`).
        weights: [f32; 6],
    },
    /// Three-stop luminance gradient map from shadows through midtones to highlights.
    GradientMap {
        /// Shadow linear RGB color.
        low: [f32; 3],
        /// Midtone linear RGB color.
        mid: [f32; 3],
        /// Highlight linear RGB color.
        high: [f32; 3],
    },
    /// Arbitrary N-stop luminance gradient map (`>= 2` sorted stops in `0..=1`).
    GradientMapStops {
        /// Color stops `(position, linear_rgb)` ordered along sRGB luminance.
        stops: Vec<(f32, [f32; 3])>,
    },
    /// Linear display-range color inversion (`1 - c`).
    Invert,
    /// Binary luminance threshold in `[0, 1]`.
    Threshold {
        /// Threshold cutoff in sRGB luminance (`0..=1`).
        level: f32,
    },
    /// Quantize display RGB into `levels` discrete steps (`2..=255`).
    Posterize {
        /// Number of tone levels per channel (`2..=255`).
        levels: u8,
    },
    /// Smart saturation boost protecting skin tones and already-vivid colors.
    Vibrance {
        /// Vibrance strength (`-1..=1`).
        vibrance: f32,
        /// Global saturation shift (`-1..=1`).
        saturation: f32,
    },
    /// Arbitrary monotone cubic spline curves for master and RGB channels.
    Curves {
        /// Master tone curve knots `(input, output)` in `0..=1` (empty means identity).
        master: Vec<(f32, f32)>,
        /// Red channel knots `(input, output)` in `0..=1`.
        red: Vec<(f32, f32)>,
        /// Green channel knots `(input, output)` in `0..=1`.
        green: Vec<(f32, f32)>,
        /// Blue channel knots `(input, output)` in `0..=1`.
        blue: Vec<(f32, f32)>,
    },
    /// Affine RGB channel mixer with optional monochrome output mode.
    ChannelMixer {
        /// Red output row `[r_weight, g_weight, b_weight, constant]`.
        red: [f32; 4],
        /// Green output row `[r_weight, g_weight, b_weight, constant]`.
        green: [f32; 4],
        /// Blue output row `[r_weight, g_weight, b_weight, constant]`.
        blue: [f32; 4],
        /// When enabled, replicates the red output equation to all three channels.
        monochrome: bool,
    },
    /// Photoshop 9-band Selective Color CMYK ink adjustment in Relative or Absolute mode.
    SelectiveColor {
        /// `true` for Absolute ink shifts, `false` for Relative ink shifts.
        method_absolute: bool,
        /// Nine bands `[Reds, Yellows, Greens, Cyans, Blues, Magentas, Whites, Neutrals, Blacks]` with `[C, M, Y, K]` in `-1..=1`.
        adjustments: [[f32; 4]; 9],
    },
    /// Optical warming/cooling photo filter with density and luminance preservation.
    PhotoFilter {
        /// Linear RGB filter transmission tint in `0..=1`.
        color: [f32; 3],
        /// Filter density in `0..=1`.
        density: f32,
        /// Preserve Rec. 709 luminance after applying filter tint.
        preserve_luminosity: bool,
    },
    /// 1D or 3D Color Lookup Table (parsed from `.cube` or constructed directly).
    ColorLookup {
        /// Human-readable LUT title.
        title: String,
        /// Lattice size (`N` for 1D, `N` per axis with `N^3` entries for 3D).
        size: u32,
        /// `true` for 3D tetrahedral LUT, `false` for 1D per-channel LUT.
        is_3d: bool,
        /// Lower input domain bound per channel.
        domain_min: [f32; 3],
        /// Upper input domain bound per channel.
        domain_max: [f32; 3],
        /// Row-major LUT entries (R varies fastest, then G, then B for 3D).
        data: Vec<[f32; 3]>,
    },
    /// Non-destructive uniform linear RGBA solid color fill layer.
    SolidColorFill {
        /// Straight-alpha linear RGBA fill color.
        color: [f32; 4],
    },
    /// Non-destructive spatial gradient fill layer using normalized canvas coordinates.
    GradientFillLayer {
        /// Normalized start point `(u0, v0)`.
        start: (f32, f32),
        /// Normalized end point `(u1, v1)`.
        end: (f32, f32),
        /// Gradient geometric shape.
        shape: GradientFillShape,
        /// Gradient stops `(position in 0..=1, linear RGBA)`.
        stops: Vec<(f32, [f32; 4])>,
    },
    /// Non-destructive tiled pattern fill layer evaluated dynamically per pixel.
    PatternFillLayer {
        /// Tile width in pixels (`1..=2048`).
        width: u32,
        /// Tile height in pixels (`1..=2048`).
        height: u32,
        /// Row-major tile pixels in straight-alpha linear RGBA.
        pixels: Vec<[f32; 4]>,
        /// Pattern scale factor (`0.05..=64.0`).
        scale: f32,
        /// Pattern origin offset `(ox, oy)` in pixels.
        offset: (f32, f32),
    },
}
