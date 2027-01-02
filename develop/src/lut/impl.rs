use super::*;

/// Inherent parsers, builders, and evaluators for [`CubeLut`].
impl CubeLut {
    /// Parse an Adobe/DaVinci `.cube` 1D, 3D, or shaper+3D LUT text file with HDR `DOMAIN_MIN`/`DOMAIN_MAX` support.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw UTF-8 text of a `.cube` file.
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Validated 1D or 3D LUT or parse error.
    pub fn parse_cube(text: &str) -> Result<CubeLut, String> {
        let mut title: String = String::new();
        let mut size_3d: Option<usize> = None;
        let mut size_1d: Option<usize> = None;
        let mut domain_min: [f32; 3] = [0.0; 3];
        let mut domain_max: [f32; 3] = [1.0; 3];
        let mut raw_entries: Vec<[f32; 3]> = Vec::new();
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
                size_3d = Some(parsed);
                continue;
            }
            if let Some(rest) = line.strip_prefix(CUBE_KEY_1D_SIZE) {
                let parsed: usize = rest
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| ERROR_INVALID_CUBE.to_owned())?;
                if !(MIN_LUT_SIZE..=MAX_LUT_1D_SIZE).contains(&parsed) {
                    return Err(ERROR_INVALID_CUBE.to_owned());
                }
                size_1d = Some(parsed);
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
            raw_entries.push(parse_triple(line)?);
        }
        for c in 0..3 {
            if domain_max[c] <= domain_min[c] {
                return Err(ERROR_INVALID_CUBE.to_owned());
            }
        }
        match (size_1d, size_3d) {
            (Some(n1), Some(n3)) => {
                if raw_entries.len() != n1 + n3 * n3 * n3 {
                    return Err(ERROR_INVALID_CUBE.to_owned());
                }
                let table: Vec<[f32; 3]> = raw_entries.split_off(n1);
                Ok(CubeLut {
                    title,
                    size: n3,
                    is_1d: false,
                    domain_min,
                    domain_max,
                    table,
                    shaper_1d: raw_entries,
                })
            }
            (None, Some(n3)) => {
                if raw_entries.len() != n3 * n3 * n3 {
                    return Err(ERROR_INVALID_CUBE.to_owned());
                }
                Ok(CubeLut {
                    title,
                    size: n3,
                    is_1d: false,
                    domain_min,
                    domain_max,
                    table: raw_entries,
                    shaper_1d: Vec::new(),
                })
            }
            (Some(n1), None) => {
                if raw_entries.len() != n1 {
                    return Err(ERROR_INVALID_CUBE.to_owned());
                }
                Ok(CubeLut {
                    title,
                    size: n1,
                    is_1d: true,
                    domain_min,
                    domain_max,
                    table: raw_entries,
                    shaper_1d: Vec::new(),
                })
            }
            (None, None) => Err(ERROR_INVALID_CUBE.to_owned()),
        }
    }

    /// Parse an Autodesk / Lustre `.3dl` 3D LUT file (transposing blue-fastest order into canonical cube layout).
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw UTF-8 text of a `.3dl` file.
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Validated 3D LUT or parse error.
    pub fn parse_3dl(text: &str) -> Result<CubeLut, String> {
        let mut out_bits: Option<u32> = None;
        let mut shaper_grid: Option<Vec<f32>> = None;
        let mut triples: Vec<[f32; 3]> = Vec::new();
        for raw_line in text.lines() {
            let line: &str = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let lower: String = line.to_ascii_lowercase();
            if lower.starts_with("3dmesh") {
                continue;
            }
            if lower.starts_with(DL3_KEY_MESH) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3
                    && let Ok(bits) = parts[2].parse::<u32>()
                {
                    out_bits = Some(bits.clamp(8, 16));
                }
                continue;
            }
            if line.as_bytes()[0].is_ascii_alphabetic() {
                continue;
            }
            if shaper_grid.is_none() {
                let mut vals: Vec<f32> = Vec::new();
                for tok in line.split_whitespace() {
                    let v: f32 = tok
                        .parse::<f32>()
                        .map_err(|_| ERROR_INVALID_3DL.to_owned())?;
                    if !v.is_finite() {
                        return Err(ERROR_INVALID_3DL.to_owned());
                    }
                    vals.push(v);
                }
                if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&vals.len()) {
                    return Err(ERROR_INVALID_3DL.to_owned());
                }
                for w in vals.windows(2) {
                    if w[1] < w[0] {
                        return Err(ERROR_INVALID_3DL.to_owned());
                    }
                }
                shaper_grid = Some(vals);
                continue;
            }
            triples.push(parse_triple(line).map_err(|_| ERROR_INVALID_3DL.to_owned())?);
        }
        let grid: Vec<f32> = shaper_grid.ok_or_else(|| ERROR_INVALID_3DL.to_owned())?;
        let n: usize = grid.len();
        if triples.len() != n * n * n {
            return Err(ERROR_INVALID_3DL.to_owned());
        }
        let mut max_val: f32 = 0.0;
        for t in &triples {
            max_val = max_val.max(t[0]).max(t[1]).max(t[2]);
        }
        let scale: f32 = if let Some(bits) = out_bits {
            ((1_u32 << bits) - 1) as f32
        } else if max_val <= 1.0 {
            1.0
        } else if max_val <= 1023.0 {
            1023.0
        } else if max_val <= 4095.0 {
            4095.0
        } else if max_val <= 16_383.0 {
            16_383.0
        } else {
            65_535.0
        };
        let inv_scale: f32 = 1.0 / scale.max(1.0);
        let mut table: Vec<[f32; 3]> = vec![[0.0; 3]; n * n * n];
        for r in 0..n {
            for g in 0..n {
                for b in 0..n {
                    let src_idx: usize = (r * n + g) * n + b;
                    let dst_idx: usize = (b * n + g) * n + r;
                    let t: [f32; 3] = triples[src_idx];
                    table[dst_idx] = [t[0] * inv_scale, t[1] * inv_scale, t[2] * inv_scale];
                }
            }
        }
        let g_min: f32 = grid[0];
        let g_span: f32 = (grid[n - 1] - g_min).max(1.0e-6);
        let mut non_uniform: bool = false;
        let denom: f32 = (n - 1) as f32;
        for (i, &gv) in grid.iter().enumerate() {
            let expected: f32 = i as f32 / denom;
            let actual: f32 = (gv - g_min) / g_span;
            if (actual - expected).abs() > 2.0e-3 {
                non_uniform = true;
                break;
            }
        }
        let shaper_1d: Vec<[f32; 3]> = if non_uniform {
            let mut curve: Vec<[f32; 3]> = Vec::with_capacity(256);
            for i in 0..256 {
                let target: f32 = g_min + (i as f32 / 255.0) * g_span;
                let mut pos: f32 = 0.0;
                for seg in 0..n - 1 {
                    if target <= grid[seg + 1] || seg == n - 2 {
                        let span: f32 = (grid[seg + 1] - grid[seg]).max(1.0e-6);
                        let t: f32 = ((target - grid[seg]) / span).clamp(0.0, 1.0);
                        pos = (seg as f32 + t) / denom;
                        break;
                    }
                }
                curve.push([pos, pos, pos]);
            }
            curve
        } else {
            Vec::new()
        };
        Ok(CubeLut {
            title: String::from("3DL"),
            size: n,
            is_1d: false,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            table,
            shaper_1d,
        })
    }

    /// Generate a neutral linear RGBA32F HaldCLUT image of level `L` (`2..=8`, dimensions `L^3 x L^3`).
    ///
    /// # Arguments
    ///
    /// - `usize` - HaldCLUT level `L` (`2..=8`, yielding an `L^2` edge 3D LUT).
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Identity linear HaldCLUT image ready for creative grading.
    pub fn identity_hald_clut(level: usize) -> Result<Rgba32FImage, String> {
        if !(MIN_HALD_LEVEL..=MAX_HALD_LEVEL).contains(&level) {
            return Err(ERROR_INVALID_HALD.to_owned());
        }
        let n: usize = level * level;
        let side: usize = n * level;
        let denom: f32 = (n - 1) as f32;
        let mut raw: Vec<f32> = vec![0.0; side * side * 4];
        for b in 0..n {
            let bl: f32 = ColorMath::srgb_to_linear(b as f32 / denom);
            for g in 0..n {
                let gl: f32 = ColorMath::srgb_to_linear(g as f32 / denom);
                for r in 0..n {
                    let rl: f32 = ColorMath::srgb_to_linear(r as f32 / denom);
                    let idx: usize = ((b * n + g) * n + r) * 4;
                    raw[idx] = rl;
                    raw[idx + 1] = gl;
                    raw[idx + 2] = bl;
                    raw[idx + 3] = 1.0;
                }
            }
        }
        Rgba32FImage::from_raw(side as u32, side as u32, raw)
            .ok_or_else(|| ERROR_INVALID_HALD.to_owned())
    }

    /// Extract a 3D [`CubeLut`] from a graded square HaldCLUT image (`L^3 x L^3`, `L` in `2..=8`).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Graded linear RGBA32F HaldCLUT image.
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Extracted 3D LUT of size `L^2` or validation error.
    pub fn from_hald_clut(image: &Rgba32FImage) -> Result<CubeLut, String> {
        let (w, h): (u32, u32) = image.dimensions();
        if w != h || w == 0 {
            return Err(ERROR_INVALID_HALD.to_owned());
        }
        let side: usize = w as usize;
        let mut found_level: Option<usize> = None;
        for level in MIN_HALD_LEVEL..=MAX_HALD_LEVEL {
            if level * level * level == side {
                found_level = Some(level);
                break;
            }
        }
        let level: usize = found_level.ok_or_else(|| ERROR_INVALID_HALD.to_owned())?;
        let n: usize = level * level;
        let count: usize = n * n * n;
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
        let mut table: Vec<[f32; 3]> = Vec::with_capacity(count);
        for px in pixels {
            if !px[0].is_finite() || !px[1].is_finite() || !px[2].is_finite() {
                return Err(ERROR_INVALID_HALD.to_owned());
            }
            table.push([
                ColorMath::linear_to_srgb(px[0].clamp(0.0, 1.0)),
                ColorMath::linear_to_srgb(px[1].clamp(0.0, 1.0)),
                ColorMath::linear_to_srgb(px[2].clamp(0.0, 1.0)),
            ]);
        }
        Ok(CubeLut {
            title: String::from("HaldCLUT"),
            size: n,
            is_1d: false,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            table,
            shaper_1d: Vec::new(),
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
            is_1d: false,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            table,
            shaper_1d: Vec::new(),
        })
    }

    /// Build a neutral identity 1D LUT of length `N`.
    ///
    /// # Arguments
    ///
    /// - `usize` - 1D table length (`2..=65536`).
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Identity 1D LUT or size error.
    pub fn identity_1d(size: usize) -> Result<CubeLut, String> {
        if !(MIN_LUT_SIZE..=MAX_LUT_1D_SIZE).contains(&size) {
            return Err(ERROR_INVALID_CUBE.to_owned());
        }
        let denom: f32 = (size - 1) as f32;
        let mut table: Vec<[f32; 3]> = Vec::with_capacity(size);
        for i in 0..size {
            let v: f32 = i as f32 / denom;
            table.push([v, v, v]);
        }
        Ok(CubeLut {
            title: String::new(),
            size,
            is_1d: true,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            table,
            shaper_1d: Vec::new(),
        })
    }

    /// Attach a 1D input shaper table mapping normalized `[domain_min, domain_max]` into `[0, 1]^3`.
    ///
    /// # Arguments
    ///
    /// - `Vec<[f32; 3]>` - Per-channel shaper curve with at least two finite entries.
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - LUT with attached 1D shaper or validation error.
    pub fn with_shaper(self, shaper: Vec<[f32; 3]>) -> Result<CubeLut, String> {
        if !(MIN_LUT_SIZE..=MAX_LUT_1D_SIZE).contains(&shaper.len())
            || shaper
                .iter()
                .any(|p: &[f32; 3]| !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite())
        {
            return Err(ERROR_INVALID_SHAPER.to_owned());
        }
        Ok(CubeLut {
            shaper_1d: shaper,
            ..self
        })
    }

    /// Evaluate this LUT (optional 1D shaper plus 1D linear or 3D tetrahedral interpolation) on one RGB triplet.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Input RGB triplet in this LUT's input domain.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Interpolated RGB output triplet.
    pub fn evaluate(&self, rgb: [f32; 3]) -> [f32; 3] {
        evaluate_lut_pixel(self, rgb)
    }

    /// Return whether this LUT declares an extended HDR linear domain outside `[0, 1]^3`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any domain bound lies outside `[0, 1]`.
    pub fn is_hdr_domain(&self) -> bool {
        let dmin: [f32; 3] = self.get_domain_min();
        let dmax: [f32; 3] = self.get_domain_max();
        (0..3).any(|c: usize| dmin[c] < -1.0e-5 || dmax[c] > 1.0 + 1.0e-5)
    }
}

/// Accelerated 1D/3D/HDR LUT application and `.cube` export on [`Develop`].
impl Develop {
    /// Export any 1D, 3D, shaper+3D, or HDR-domain [`CubeLut`] to valid Adobe/DaVinci `.cube` text.
    ///
    /// # Arguments
    ///
    /// - `&CubeLut` - Lookup table to serialize.
    /// - `&str` - Human title sanitized into a single-line quoted `TITLE` header.
    ///
    /// # Returns
    ///
    /// - `String` - Standard `.cube` text that round-trips cleanly through [`CubeLut::parse_cube`].
    pub fn export_cube_lut(lut: &CubeLut, title: &str) -> String {
        format_cube_lut(lut, title)
    }

    /// Apply a 1D, 3D, `.3dl`, HaldCLUT, or HDR-shaper [`CubeLut`] to a linear RGBA32F image.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&CubeLut` - Parsed 1D or 3D LUT.
    /// - `f32` - Blend strength in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - LUT-graded image preserving alpha.
    pub fn apply_lut(image: &Rgba32FImage, lut: &CubeLut, strength: f32) -> Rgba32FImage {
        let amount: f32 = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        if amount <= 0.0 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
        let hdr_mode: bool = lut.is_hdr_domain();
        let dmin: [f32; 3] = lut.get_domain_min();
        let dmax: [f32; 3] = lut.get_domain_max();
        let inv_span: [f32; 3] = [
            1.0 / (dmax[0] - dmin[0]).max(1.0e-6),
            1.0 / (dmax[1] - dmin[1]).max(1.0e-6),
            1.0 / (dmax[2] - dmin[2]).max(1.0e-6),
        ];
        let shaper: &[[f32; 3]] = lut.get_shaper_1d();
        let has_shaper: bool = shaper.len() >= MIN_LUT_SIZE;
        let is_1d: bool = lut.get_is_1d();
        let table: &[[f32; 3]] = lut.get_table();
        let n: usize = lut.get_size();
        let full_strength: bool = (amount - 1.0).abs() <= 1.0e-6;
        let src_raw: &[f32] = image.as_raw();
        let pixel_count: usize = w as usize * h as usize;
        let mut dst_raw: Vec<f32> = vec![0.0; src_raw.len()];
        if hdr_mode {
            dst_raw
                .par_chunks_mut(16_384 * 4)
                .zip(src_raw.par_chunks(16_384 * 4))
                .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                    let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                    let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
                    for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                        let mut norm: [f32; 3] = [
                            sanitize_lut_coord(src[0], dmin[0], inv_span[0]),
                            sanitize_lut_coord(src[1], dmin[1], inv_span[1]),
                            sanitize_lut_coord(src[2], dmin[2], inv_span[2]),
                        ];
                        if has_shaper {
                            norm = sample_1d_table(shaper, norm);
                        }
                        let mapped: [f32; 3] = if is_1d {
                            sample_1d_table(table, norm)
                        } else {
                            sample_tetrahedral_norm(table, n, norm)
                        };
                        if full_strength {
                            dst[0] = mapped[0];
                            dst[1] = mapped[1];
                            dst[2] = mapped[2];
                        } else {
                            let s0: f32 = if src[0].is_finite() { src[0] } else { 0.0 };
                            let s1: f32 = if src[1].is_finite() { src[1] } else { 0.0 };
                            let s2: f32 = if src[2].is_finite() { src[2] } else { 0.0 };
                            dst[0] = s0 + (mapped[0] - s0) * amount;
                            dst[1] = s1 + (mapped[1] - s1) * amount;
                            dst[2] = s2 + (mapped[2] - s2) * amount;
                        }
                        dst[3] = src[3];
                    }
                });
            return Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone());
        }
        let l2s: &[f32] = lin_to_srgb_lut();
        let s2l: &[f32] = srgb_to_lin_lut();
        let l2s_max_f: f32 = (l2s.len().saturating_sub(1)) as f32;
        let l2s_last: usize = l2s.len().saturating_sub(2);
        let unit_domain: bool = dmin == [0.0; 3] && dmax == [1.0; 3] && !has_shaper && !is_1d;
        if unit_domain && pixel_count >= FAST_LUT_PACK_MIN_PIXELS && n >= FAST_LUT_PRELIN_MIN_SIZE {
            let aligned_lin: Vec<[f32; 4]> = pack_lut_aligned_linear(table, s2l);
            let aligned_slice: &[[f32; 4]] = aligned_lin.as_slice();
            let l2s_32: &[f32; SRGB_LUT_SEGMENTS + 1] = lin_to_srgb_32_arr();
            let arr33: Option<&[[f32; 4]; FAST_LUT_N33_LEN]> = if n == FAST_LUT_N33 {
                aligned_slice.try_into().ok()
            } else {
                None
            };
            dst_raw
                .par_chunks_mut(16_384 * 4)
                .zip(src_raw.par_chunks(16_384 * 4))
                .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                    let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                    let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
                    if let Some(arr) = arr33 {
                        if full_strength {
                            let quad_count: usize = dst_px.len() / 4;
                            let main_len: usize = quad_count * 4;
                            for q in 0..quad_count {
                                let base: usize = q * 4;
                                let sq: &[[f32; 4]] = &src_px[base..base + 4];
                                let dq: &mut [[f32; 4]] = &mut dst_px[base..base + 4];
                                let s_sum: f32 = (sq[0][0] + sq[0][1] + sq[0][2])
                                    + (sq[1][0] + sq[1][1] + sq[1][2])
                                    + (sq[2][0] + sq[2][1] + sq[2][2])
                                    + (sq[3][0] + sq[3][1] + sq[3][2]);
                                let s_min: f32 = sq[0][0]
                                    .min(sq[0][1])
                                    .min(sq[0][2])
                                    .min(sq[1][0])
                                    .min(sq[1][1])
                                    .min(sq[1][2])
                                    .min(sq[2][0])
                                    .min(sq[2][1])
                                    .min(sq[2][2])
                                    .min(sq[3][0])
                                    .min(sq[3][1])
                                    .min(sq[3][2]);
                                let s_max: f32 = sq[0][0]
                                    .max(sq[0][1])
                                    .max(sq[0][2])
                                    .max(sq[1][0])
                                    .max(sq[1][1])
                                    .max(sq[1][2])
                                    .max(sq[2][0])
                                    .max(sq[2][1])
                                    .max(sq[2][2])
                                    .max(sq[3][0])
                                    .max(sq[3][1])
                                    .max(sq[3][2]);
                                if s_sum.is_finite() && s_min >= 0.0 && s_max <= 1.0 {
                                    for i in 0..4 {
                                        let coord: [f32; 3] = [
                                            branchless_lut_4k_arr(sq[i][0], l2s_32),
                                            branchless_lut_4k_arr(sq[i][1], l2s_32),
                                            branchless_lut_4k_arr(sq[i][2], l2s_32),
                                        ];
                                        let mapped: [f32; 3] =
                                            sample_tet_aligned_33_arr(arr, coord);
                                        dq[i] = [mapped[0], mapped[1], mapped[2], sq[i][3]];
                                    }
                                } else {
                                    for i in 0..4 {
                                        let coord: [f32; 3] = [
                                            fast_lin_to_srgb(sq[i][0], l2s) * FAST_LUT_N33_LAST_F,
                                            fast_lin_to_srgb(sq[i][1], l2s) * FAST_LUT_N33_LAST_F,
                                            fast_lin_to_srgb(sq[i][2], l2s) * FAST_LUT_N33_LAST_F,
                                        ];
                                        let mapped: [f32; 3] =
                                            sample_tet_aligned_33_arr(arr, coord);
                                        dq[i] = [mapped[0], mapped[1], mapped[2], sq[i][3]];
                                    }
                                }
                            }
                            for (dst, src) in
                                dst_px[main_len..].iter_mut().zip(src_px[main_len..].iter())
                            {
                                let coord: [f32; 3] = [
                                    fast_lin_to_srgb(src[0], l2s) * FAST_LUT_N33_LAST_F,
                                    fast_lin_to_srgb(src[1], l2s) * FAST_LUT_N33_LAST_F,
                                    fast_lin_to_srgb(src[2], l2s) * FAST_LUT_N33_LAST_F,
                                ];
                                let mapped: [f32; 3] = sample_tet_aligned_33_arr(arr, coord);
                                *dst = [mapped[0], mapped[1], mapped[2], src[3]];
                            }
                        } else {
                            for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                                let r: f32 = src[0];
                                let g: f32 = src[1];
                                let b: f32 = src[2];
                                let (coord, b0, b1, b2): ([f32; 3], f32, f32, f32) = if (0.0..=1.0)
                                    .contains(&r)
                                    && (0.0..=1.0).contains(&g)
                                    && (0.0..=1.0).contains(&b)
                                {
                                    (
                                        [
                                            branchless_lut_4k_arr(r, l2s_32),
                                            branchless_lut_4k_arr(g, l2s_32),
                                            branchless_lut_4k_arr(b, l2s_32),
                                        ],
                                        r,
                                        g,
                                        b,
                                    )
                                } else {
                                    (
                                        [
                                            fast_lin_to_srgb(r, l2s) * FAST_LUT_N33_LAST_F,
                                            fast_lin_to_srgb(g, l2s) * FAST_LUT_N33_LAST_F,
                                            fast_lin_to_srgb(b, l2s) * FAST_LUT_N33_LAST_F,
                                        ],
                                        sanitize_finite(r),
                                        sanitize_finite(g),
                                        sanitize_finite(b),
                                    )
                                };
                                let mapped: [f32; 3] = sample_tet_aligned_33_arr(arr, coord);
                                let inv_amt: f32 = 1.0 - amount;
                                dst[0] = b0 * inv_amt + mapped[0] * amount;
                                dst[1] = b1 * inv_amt + mapped[1] * amount;
                                dst[2] = b2 * inv_amt + mapped[2] * amount;
                                dst[3] = src[3];
                            }
                        }
                    } else if full_strength {
                        for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                            let r: f32 = src[0];
                            let g: f32 = src[1];
                            let b: f32 = src[2];
                            let norm: [f32; 3] = if (0.0..=1.0).contains(&r)
                                && (0.0..=1.0).contains(&g)
                                && (0.0..=1.0).contains(&b)
                            {
                                [
                                    branchless_lin_to_srgb_unit(r, l2s, l2s_max_f, l2s_last),
                                    branchless_lin_to_srgb_unit(g, l2s, l2s_max_f, l2s_last),
                                    branchless_lin_to_srgb_unit(b, l2s, l2s_max_f, l2s_last),
                                ]
                            } else {
                                [
                                    fast_lin_to_srgb(r, l2s),
                                    fast_lin_to_srgb(g, l2s),
                                    fast_lin_to_srgb(b, l2s),
                                ]
                            };
                            let mapped: [f32; 3] = sample_tet_aligned_n(aligned_slice, n, norm);
                            dst[0] = mapped[0];
                            dst[1] = mapped[1];
                            dst[2] = mapped[2];
                            dst[3] = src[3];
                        }
                    } else {
                        for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                            let r: f32 = src[0];
                            let g: f32 = src[1];
                            let b: f32 = src[2];
                            let norm: [f32; 3] = [
                                fast_lin_to_srgb(r, l2s),
                                fast_lin_to_srgb(g, l2s),
                                fast_lin_to_srgb(b, l2s),
                            ];
                            let mapped: [f32; 3] = sample_tet_aligned_n(aligned_slice, n, norm);
                            let b0: f32 = sanitize_finite(r);
                            let b1: f32 = sanitize_finite(g);
                            let b2: f32 = sanitize_finite(b);
                            let inv_amt: f32 = 1.0 - amount;
                            dst[0] = b0 * inv_amt + mapped[0] * amount;
                            dst[1] = b1 * inv_amt + mapped[1] * amount;
                            dst[2] = b2 * inv_amt + mapped[2] * amount;
                            dst[3] = src[3];
                        }
                    }
                });
            return Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone());
        }
        if unit_domain && pixel_count >= FAST_LUT_PACK_MIN_PIXELS {
            let aligned_srgb: Vec<[f32; 4]> = pack_lut_aligned_srgb(table);
            let aligned_slice: &[[f32; 4]] = aligned_srgb.as_slice();
            dst_raw
                .par_chunks_mut(16_384 * 4)
                .zip(src_raw.par_chunks(16_384 * 4))
                .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                    let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                    let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
                    for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                        let norm: [f32; 3] = [
                            fast_lin_to_srgb(src[0], l2s),
                            fast_lin_to_srgb(src[1], l2s),
                            fast_lin_to_srgb(src[2], l2s),
                        ];
                        let mapped: [f32; 3] = sample_tet_aligned_n(aligned_slice, n, norm);
                        let l0: f32 = branchless_srgb_to_lin_unit(
                            mapped[0].clamp(0.0, 1.0),
                            s2l,
                            l2s_max_f,
                            l2s_last,
                        );
                        let l1: f32 = branchless_srgb_to_lin_unit(
                            mapped[1].clamp(0.0, 1.0),
                            s2l,
                            l2s_max_f,
                            l2s_last,
                        );
                        let l2: f32 = branchless_srgb_to_lin_unit(
                            mapped[2].clamp(0.0, 1.0),
                            s2l,
                            l2s_max_f,
                            l2s_last,
                        );
                        if full_strength {
                            dst[0] = l0;
                            dst[1] = l1;
                            dst[2] = l2;
                        } else {
                            let b0: f32 = sanitize_finite(src[0]);
                            let b1: f32 = sanitize_finite(src[1]);
                            let b2: f32 = sanitize_finite(src[2]);
                            let inv_amt: f32 = 1.0 - amount;
                            dst[0] = b0 * inv_amt + l0 * amount;
                            dst[1] = b1 * inv_amt + l1 * amount;
                            dst[2] = b2 * inv_amt + l2 * amount;
                        }
                        dst[3] = src[3];
                    }
                });
            return Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone());
        }
        dst_raw
            .par_chunks_mut(4096 * 4)
            .zip(src_raw.par_chunks(4096 * 4))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
                if unit_domain {
                    for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                        let norm: [f32; 3] = [
                            fast_lin_to_srgb(src[0], l2s),
                            fast_lin_to_srgb(src[1], l2s),
                            fast_lin_to_srgb(src[2], l2s),
                        ];
                        let mapped: [f32; 3] = sample_tetrahedral_norm(table, n, norm);
                        let l0: f32 = fast_srgb_to_lin(mapped[0], s2l);
                        let l1: f32 = fast_srgb_to_lin(mapped[1], s2l);
                        let l2: f32 = fast_srgb_to_lin(mapped[2], s2l);
                        if full_strength {
                            dst[0] = l0;
                            dst[1] = l1;
                            dst[2] = l2;
                        } else {
                            let b0: f32 = if src[0].is_finite() { src[0] } else { 0.0 };
                            let b1: f32 = if src[1].is_finite() { src[1] } else { 0.0 };
                            let b2: f32 = if src[2].is_finite() { src[2] } else { 0.0 };
                            dst[0] = b0 + (l0 - b0) * amount;
                            dst[1] = b1 + (l1 - b1) * amount;
                            dst[2] = b2 + (l2 - b2) * amount;
                        }
                        dst[3] = src[3];
                    }
                } else {
                    for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                        let s0: f32 = fast_lin_to_srgb(src[0], l2s);
                        let s1: f32 = fast_lin_to_srgb(src[1], l2s);
                        let s2: f32 = fast_lin_to_srgb(src[2], l2s);
                        let mut norm: [f32; 3] = [
                            sanitize_lut_coord(s0, dmin[0], inv_span[0]),
                            sanitize_lut_coord(s1, dmin[1], inv_span[1]),
                            sanitize_lut_coord(s2, dmin[2], inv_span[2]),
                        ];
                        if has_shaper {
                            norm = sample_1d_table(shaper, norm);
                        }
                        let mapped: [f32; 3] = if is_1d {
                            sample_1d_table(table, norm)
                        } else {
                            sample_tetrahedral_norm(table, n, norm)
                        };
                        let l0: f32 = fast_srgb_to_lin(mapped[0], s2l);
                        let l1: f32 = fast_srgb_to_lin(mapped[1], s2l);
                        let l2: f32 = fast_srgb_to_lin(mapped[2], s2l);
                        if full_strength {
                            dst[0] = l0;
                            dst[1] = l1;
                            dst[2] = l2;
                        } else {
                            let b0: f32 = if src[0].is_finite() { src[0] } else { 0.0 };
                            let b1: f32 = if src[1].is_finite() { src[1] } else { 0.0 };
                            let b2: f32 = if src[2].is_finite() { src[2] } else { 0.0 };
                            dst[0] = b0 + (l0 - b0) * amount;
                            dst[1] = b1 + (l1 - b1) * amount;
                            dst[2] = b2 + (l2 - b2) * amount;
                        }
                        dst[3] = src[3];
                    }
                }
            });
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }
}
