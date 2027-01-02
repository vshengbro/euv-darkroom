use super::*;

/// Default neutral three-way color grading wheels.
impl Default for ColorWheels {
    /// Construct neutral shadow, midtone, and highlight wheels.
    ///
    /// # Returns
    ///
    /// - `Self` - Neutral 3-way grading configuration.
    fn default() -> Self {
        Self {
            shadows: ColorWheel::default(),
            midtones: ColorWheel::default(),
            highlights: ColorWheel::default(),
            balance: 0.0,
            blending: 0.5,
        }
    }
}

/// Default identity RGB channel mixer.
impl Default for ChannelMixer {
    /// Construct the identity RGB channel mixer.
    ///
    /// # Returns
    ///
    /// - `Self` - Identity channel matrix.
    fn default() -> Self {
        Self {
            red: [1.0, 0.0, 0.0],
            green: [0.0, 1.0, 0.0],
            blue: [0.0, 0.0, 1.0],
            monochrome: false,
        }
    }
}

/// Inherent implementation of [`ToneMapOperator`].
impl ToneMapOperator {
    /// Return the stable snake_case key for this tone mapper.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable key.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => TM_NONE,
            Self::Aces => TM_ACES,
            Self::AgX => TM_AGX,
            Self::Filmic => TM_FILMIC,
            Self::Reinhard => TM_REINHARD,
        }
    }

    /// Parse a tone mapping operator from its key name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Operator key.
    ///
    /// # Returns
    ///
    /// - `Option<ToneMapOperator>` - Parsed operator if recognized.
    pub fn from_key(name: &str) -> Option<ToneMapOperator> {
        match name.trim().to_ascii_lowercase().as_str() {
            TM_NONE => Some(Self::None),
            TM_ACES => Some(Self::Aces),
            TM_AGX => Some(Self::AgX),
            TM_FILMIC => Some(Self::Filmic),
            TM_REINHARD => Some(Self::Reinhard),
            _ => None,
        }
    }
}

/// Color grading extension methods on [`Develop`].
impl Develop {
    /// Apply full commercial color grading (8-band HSL, 3-way wheels, channel mixer, tone mapping, and organic film grain).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&ColorGrade` - Complete color grading specification.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Color-graded image preserving alpha.
    pub fn color_grade(image: &Rgba32FImage, grade: &ColorGrade) -> Rgba32FImage {
        let mut out: Rgba32FImage = image.clone();
        let w: usize = out.width() as usize;
        if w == 0 || out.height() == 0 {
            return out;
        }
        let hsl: HslMixer = grade.get_hsl();
        let wheels: ColorWheels = grade.get_wheels();
        let mixer: ChannelMixer = grade.get_mixer();
        let tone_map: ToneMapOperator = grade.get_tone_map();
        let grain: FilmGrain = grade.get_grain();
        let grain_amt: f32 = grain.get_amount().clamp(0.0, 1.0);
        let grain_size: f32 = grain.get_size().clamp(1.0, 8.0);
        let grain_rough: f32 = grain.get_roughness().clamp(0.0, 1.0);
        let grain_seed: u64 = grain.get_seed();
        let mixer_active: bool = mixer.get_monochrome()
            || mixer.get_red() != [1.0, 0.0, 0.0]
            || mixer.get_green() != [0.0, 1.0, 0.0]
            || mixer.get_blue() != [0.0, 0.0, 1.0];
        out.as_mut()
            .par_chunks_exact_mut(w * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let fy: f32 = y as f32;
                for x in 0..w {
                    let base: usize = x * 4;
                    let mut rgb: [f32; 3] = [
                        sanitize_finite(row[base]),
                        sanitize_finite(row[base + 1]),
                        sanitize_finite(row[base + 2]),
                    ];
                    if mixer_active {
                        let c0: f32 = rgb[0].clamp(-1.0e12, 1.0e12);
                        let c1: f32 = rgb[1].clamp(-1.0e12, 1.0e12);
                        let c2: f32 = rgb[2].clamp(-1.0e12, 1.0e12);
                        let mr: [f32; 3] = mixer.get_red();
                        let r: f32 = mr[0] * c0 + mr[1] * c1 + mr[2] * c2;
                        if mixer.get_monochrome() {
                            rgb = [r, r, r];
                        } else {
                            let mg: [f32; 3] = mixer.get_green();
                            let mb: [f32; 3] = mixer.get_blue();
                            rgb = [
                                r,
                                mg[0] * c0 + mg[1] * c1 + mg[2] * c2,
                                mb[0] * c0 + mb[1] * c1 + mb[2] * c2,
                            ];
                        }
                    }
                    rgb = apply_hsl_pixel(rgb, &hsl);
                    rgb = apply_wheels_pixel(rgb, &wheels);
                    rgb = apply_tone_map_pixel(rgb, tone_map);
                    if grain_amt > 0.0 {
                        let sample: f32 =
                            organic_film_grain(x as f32, fy, grain_size, grain_rough, grain_seed);
                        let luma: f32 = ColorMath::luminance(rgb).max(0.0);
                        let s_luma: f32 = ColorMath::linear_to_srgb(luma.clamp(0.0, 1.0));
                        let bell: f32 = (4.0 * s_luma * (1.0 - s_luma)).clamp(0.0, 1.0);
                        let luma_weight: f32 = bell.powf(0.85);
                        let delta: f32 = sample * grain_amt * 0.08 * luma_weight;
                        for channel in &mut rgb {
                            *channel = (*channel + delta).max(0.0);
                        }
                    }
                    row[base] = sanitize_finite(rgb[0]);
                    row[base + 1] = sanitize_finite(rgb[1]);
                    row[base + 2] = sanitize_finite(rgb[2]);
                }
            });
        out
    }
}
