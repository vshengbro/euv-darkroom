use super::*;

/// Non-destructive Photoshop adjustment layer evaluated dynamically during compositing.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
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
    /// Global Hue/Saturation/Lightness adjustment in sRGB-perceptual HSL space.
    Hsl {
        /// Hue rotation in degrees (`-180..=180`).
        hue: f32,
        /// Saturation shift (`-1..=1`).
        saturation: f32,
        /// Lightness shift (`-1..=1`).
        lightness: f32,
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
}
