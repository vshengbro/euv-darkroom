use super::*;

/// Inherent parser and helpers for [`CubeLut`].
impl CubeLut {
    /// Parse an Adobe/DaVinci `.cube` 3D LUT text file.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw UTF-8 text of a `.cube` file.
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Validated 3D LUT or parse error.
    pub fn parse_cube(text: &str) -> Result<CubeLut, String> {
        let mut title: String = String::new();
        let mut size: Option<usize> = None;
        let mut domain_min: [f32; 3] = [0.0; 3];
        let mut domain_max: [f32; 3] = [1.0; 3];
        let mut table: Vec<[f32; 3]> = Vec::new();
        for raw_line in text.lines() {
            let line: &str = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix(CUBE_KEY_TITLE) {
                title = rest.trim().trim_matches('"').to_owned();
                continue;
            }
            if let Some(rest) = line.strip_prefix(CUBE_KEY_SIZE) {
                let parsed: usize = rest
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| ERROR_INVALID_CUBE.to_owned())?;
                if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&parsed) {
                    return Err(ERROR_INVALID_CUBE.to_owned());
                }
                size = Some(parsed);
                table.reserve(parsed * parsed * parsed);
                continue;
            }
            if let Some(rest) = line.strip_prefix(CUBE_KEY_MIN) {
                domain_min = parse_triple(rest)?;
                continue;
            }
            if let Some(rest) = line.strip_prefix(CUBE_KEY_MAX) {
                domain_max = parse_triple(rest)?;
                continue;
            }
            if line.as_bytes()[0].is_ascii_alphabetic() {
                continue;
            }
            table.push(parse_triple(line)?);
        }
        let n: usize = size.ok_or_else(|| ERROR_INVALID_CUBE.to_owned())?;
        if table.len() != n * n * n {
            return Err(ERROR_INVALID_CUBE.to_owned());
        }
        for c in 0..3 {
            if domain_max[c] <= domain_min[c] {
                return Err(ERROR_INVALID_CUBE.to_owned());
            }
        }
        Ok(CubeLut {
            title,
            size: n,
            domain_min,
            domain_max,
            table,
        })
    }

    /// Build a neutral identity 3D LUT of size `N`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Lattice edge size (`2..=65`).
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Identity 3D LUT or size error.
    pub fn identity(size: usize) -> Result<CubeLut, String> {
        if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&size) {
            return Err(ERROR_INVALID_CUBE.to_owned());
        }
        let denom: f32 = (size - 1) as f32;
        let mut table: Vec<[f32; 3]> = Vec::with_capacity(size * size * size);
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    table.push([r as f32 / denom, g as f32 / denom, b as f32 / denom]);
                }
            }
        }
        Ok(CubeLut {
            title: String::new(),
            size,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            table,
        })
    }
}

/// 3D LUT application on [`Develop`].
impl Develop {
    /// Apply a 3D `.cube` LUT to a linear RGBA32F image in sRGB grading domain with tetrahedral interpolation.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&CubeLut` - Parsed 3D LUT.
    /// - `f32` - Blend strength in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - LUT-graded image preserving alpha.
    pub fn apply_lut(image: &Rgba32FImage, lut: &CubeLut, strength: f32) -> Rgba32FImage {
        let amount: f32 = strength.clamp(0.0, 1.0);
        let mut out: Rgba32FImage = image.clone();
        if amount <= 0.0 || image.width() == 0 || image.height() == 0 {
            return out;
        }
        out.as_mut()
            .par_chunks_exact_mut(4)
            .for_each(|px: &mut [f32]| {
                let srgb: [f32; 3] = [
                    ColorMath::linear_to_srgb(px[0]),
                    ColorMath::linear_to_srgb(px[1]),
                    ColorMath::linear_to_srgb(px[2]),
                ];
                let mapped: [f32; 3] = sample_tetrahedral(lut, srgb);
                let lin: [f32; 3] = [
                    ColorMath::srgb_to_linear(mapped[0]),
                    ColorMath::srgb_to_linear(mapped[1]),
                    ColorMath::srgb_to_linear(mapped[2]),
                ];
                for c in 0..3 {
                    px[c] = px[c] + (lin[c] - px[c]) * amount;
                }
            });
        out
    }
}
