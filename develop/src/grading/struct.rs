use super::*;

/// Eight-band HSL Color Mixer (`Red, Orange, Yellow, Green, Aqua, Blue, Purple, Magenta`).
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct HslMixer {
    /// Hue shift in degrees (`-60..=60`) per band.
    #[get(type(copy))]
    pub(crate) hue: [f32; 8],
    /// Saturation shift (`-1..=1`) per band.
    #[get(type(copy))]
    pub(crate) saturation: [f32; 8],
    /// Luminance shift (`-1..=1`) per band.
    #[get(type(copy))]
    pub(crate) luminance: [f32; 8],
}

/// One color wheel in 3-way split toning / color grading.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ColorWheel {
    /// Target hue angle in degrees (`0..360`).
    #[get(type(copy))]
    pub(crate) hue_deg: f32,
    /// Tint saturation strength (`0..=1`).
    #[get(type(copy))]
    pub(crate) saturation: f32,
    /// Zone luminance shift (`-1..=1`).
    #[get(type(copy))]
    pub(crate) luminance: f32,
}

/// Three-way Color Grading (Shadows, Midtones, Highlights) with balance and blending.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct ColorWheels {
    /// Shadow wheel.
    #[get(type(copy))]
    pub(crate) shadows: ColorWheel,
    /// Midtone wheel.
    #[get(type(copy))]
    pub(crate) midtones: ColorWheel,
    /// Highlight wheel.
    #[get(type(copy))]
    pub(crate) highlights: ColorWheel,
    /// Shadow/highlight pivot shift (`-1..=1`).
    #[get(type(copy))]
    pub(crate) balance: f32,
    /// Blending smoothness (`0..=1`).
    #[get(type(copy))]
    pub(crate) blending: f32,
}

/// RGB 3x3 Channel Mixer with optional monochrome output.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct ChannelMixer {
    /// Red output weights `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) red: [f32; 3],
    /// Green output weights `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) green: [f32; 3],
    /// Blue output weights `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) blue: [f32; 3],
    /// Convert output to monochrome using the red channel weights.
    #[get(type(copy))]
    pub(crate) monochrome: bool,
}

/// Deterministic photographic film grain controls.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct FilmGrain {
    /// Grain intensity (`0..=1`).
    #[get(type(copy))]
    pub(crate) amount: f32,
    /// Grain particle scale (`1..=8`).
    #[get(type(copy))]
    pub(crate) size: f32,
    /// Grain roughness / variance (`0..=1`).
    #[get(type(copy))]
    pub(crate) roughness: f32,
    /// Deterministic noise seed.
    #[get(type(copy))]
    pub(crate) seed: u64,
}

/// Complete commercial color grading pipeline combining HSL, 3-way wheels, channel mixer, tone mapping, and grain.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ColorGrade {
    /// Eight-band HSL mixer.
    #[get(type(copy))]
    pub(crate) hsl: HslMixer,
    /// Three-way split toning / color grading wheels.
    #[get(type(copy))]
    pub(crate) wheels: ColorWheels,
    /// RGB channel mixer.
    #[get(type(copy))]
    pub(crate) mixer: ChannelMixer,
    /// Film / HDR tone mapper.
    #[get(type(copy))]
    pub(crate) tone_map: ToneMapOperator,
    /// Photographic film grain.
    #[get(type(copy))]
    pub(crate) grain: FilmGrain,
}
