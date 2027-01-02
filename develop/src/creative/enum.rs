use super::*;

/// Pro photographic analog film stock presets for [`Develop::apply_film_emulation`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FilmStock {
    /// Kodak Portra 400: warm natural skin tones, lifted shadows, soft highlight rolloff.
    #[default]
    Portra400,
    /// Fujichrome Velvia 50: rich slide saturation, vivid greens/blues, crisp blacks.
    Velvia50,
    /// Kodachrome 64: archival golden reds, cool neutral shadows, high micro-contrast.
    Kodachrome64,
    /// CineStill 800T: tungsten teal shadows with signature red-orange specular highlight halation.
    Cinestill800T,
    /// Kodak Tri-X 400: high-contrast panchromatic silver-halide monochrome with gritty grain.
    TriX400,
    /// Ilford HP5 Plus 400: smooth wide-latitude documentary monochrome with open shadows.
    IlfordHp5,
}
