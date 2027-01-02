use super::*;

/// Inherent implementation of [`WorkingColorSpace`].
impl WorkingColorSpace {
    /// Return the stable snake_case identifier for this color space.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable color space key.
    pub fn key(self) -> &'static str {
        match self {
            Self::LinearSrgb => SPACE_SRGB,
            Self::DisplayP3 => SPACE_DISPLAY_P3,
            Self::AdobeRgb => SPACE_ADOBE_RGB,
            Self::AcesCg => SPACE_ACESCG,
            Self::Rec2020 => SPACE_REC2020,
        }
    }

    /// Parse a color space key case-insensitively.
    ///
    /// # Arguments
    ///
    /// - `&str` - Color space key.
    ///
    /// # Returns
    ///
    /// - `Option<WorkingColorSpace>` - Parsed working color space if recognized.
    pub fn from_key(name: &str) -> Option<WorkingColorSpace> {
        match name.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            SPACE_SRGB => Some(Self::LinearSrgb),
            SPACE_DISPLAY_P3 => Some(Self::DisplayP3),
            SPACE_ADOBE_RGB => Some(Self::AdobeRgb),
            SPACE_ACESCG => Some(Self::AcesCg),
            SPACE_REC2020 => Some(Self::Rec2020),
            _ => None,
        }
    }

    /// Convert a linear RGB color from this space into linear sRGB.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear RGB in this color space.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Equivalent linear sRGB triplet.
    pub fn to_linear_srgb(self, rgb: [f32; 3]) -> [f32; 3] {
        match self {
            Self::LinearSrgb => rgb,
            Self::DisplayP3 => mat3_mul(DISPLAY_P3_TO_SRGB, rgb),
            Self::AdobeRgb => mat3_mul(ADOBE_RGB_TO_SRGB, rgb),
            Self::AcesCg => mat3_mul(ACESCG_TO_SRGB, rgb),
            Self::Rec2020 => mat3_mul(REC2020_TO_SRGB, rgb),
        }
    }

    /// Convert a linear sRGB color into this working color space.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Equivalent linear RGB in this space.
    pub fn from_linear_srgb(self, rgb: [f32; 3]) -> [f32; 3] {
        match self {
            Self::LinearSrgb => rgb,
            Self::DisplayP3 => mat3_mul(SRGB_TO_DISPLAY_P3, rgb),
            Self::AdobeRgb => mat3_mul(SRGB_TO_ADOBE_RGB, rgb),
            Self::AcesCg => mat3_mul(SRGB_TO_ACESCG, rgb),
            Self::Rec2020 => mat3_mul(SRGB_TO_REC2020, rgb),
        }
    }

    /// Convert an entire linear RGBA32F image from this space to a target color space.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source linear image in this color space.
    /// - `WorkingColorSpace` - Target working color space.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Converted linear RGBA32F image preserving alpha.
    pub fn convert_image(self, image: &Rgba32FImage, target: WorkingColorSpace) -> Rgba32FImage {
        if self == target {
            return image.clone();
        }
        let combined: [[f32; 3]; 3] = mat3_mul_mat3(
            working_space_from_srgb_matrix(target),
            working_space_to_srgb_matrix(self),
        );
        let src: &[f32] = image.as_raw();
        let mut out_raw: Vec<f32> = vec![0.0; src.len()];
        let m00: f32 = combined[0][0];
        let m01: f32 = combined[0][1];
        let m02: f32 = combined[0][2];
        let m10: f32 = combined[1][0];
        let m11: f32 = combined[1][1];
        let m12: f32 = combined[1][2];
        let m20: f32 = combined[2][0];
        let m21: f32 = combined[2][1];
        let m22: f32 = combined[2][2];
        let chunk_floats: usize = COLOR_PAR_CHUNK * 4;
        if src.len() >= COLOR_PAR_THRESHOLD * 4 {
            out_raw
                .par_chunks_mut(chunk_floats)
                .zip(src.par_chunks(chunk_floats))
                .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                    for (d, s) in dst_chunk
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(src_chunk.as_chunks::<4>().0.iter())
                    {
                        let r: f32 = s[0];
                        let g: f32 = s[1];
                        let b: f32 = s[2];
                        d[0] = m00 * r + m01 * g + m02 * b;
                        d[1] = m10 * r + m11 * g + m12 * b;
                        d[2] = m20 * r + m21 * g + m22 * b;
                        d[3] = s[3];
                    }
                });
        } else {
            for (d, s) in out_raw
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src.as_chunks::<4>().0.iter())
            {
                let r: f32 = s[0];
                let g: f32 = s[1];
                let b: f32 = s[2];
                d[0] = m00 * r + m01 * g + m02 * b;
                d[1] = m10 * r + m11 * g + m12 * b;
                d[2] = m20 * r + m21 * g + m22 * b;
                d[3] = s[3];
            }
        }
        Rgba32FImage::from_raw(image.width(), image.height(), out_raw)
            .unwrap_or_else(|| image.clone())
    }

    /// Return the CIE luminance weights `[Wr, Wg, Wb]` for this working color space.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Primary luminance coefficients summing to `1.0`.
    pub fn luminance_weights(self) -> [f32; 3] {
        match self {
            Self::LinearSrgb => LUMA_WEIGHTS_SRGB,
            Self::DisplayP3 => LUMA_WEIGHTS_P3,
            Self::AdobeRgb => LUMA_WEIGHTS_ADOBE,
            Self::AcesCg => LUMA_WEIGHTS_ACESCG,
            Self::Rec2020 => LUMA_WEIGHTS_REC2020,
        }
    }

    /// Compute CIE linear luminance `Y` for an RGB triplet encoded in this working color space.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear RGB triplet in this space.
    ///
    /// # Returns
    ///
    /// - `f32` - Linear luminance `Y`.
    pub fn luminance(self, rgb: [f32; 3]) -> f32 {
        let w: [f32; 3] = self.luminance_weights();
        w[0] * rgb[0] + w[1] * rgb[1] + w[2] * rgb[2]
    }
}

/// Inherent implementation of [`TransferFunction`].
impl TransferFunction {
    /// Return the stable snake_case identifier for this transfer function.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Transfer function key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Srgb => TF_SRGB,
            Self::SrgbExtended => TF_SRGB_EXT,
            Self::PqSt2084 => TF_PQ,
            Self::Hlg => TF_HLG,
            Self::AdobeRgb22 => TF_ADOBE_RGB_22,
            Self::Rec709 => TF_REC709,
            Self::AcesCct => TF_ACESCCT,
            Self::SonySLog3 => TF_SLOG3,
            Self::ArriLogC3 => TF_LOGC3,
            Self::ArriLogC4 => TF_LOGC4,
        }
    }

    /// Parse a transfer function key case-insensitively.
    ///
    /// # Arguments
    ///
    /// - `&str` - Transfer function key.
    ///
    /// # Returns
    ///
    /// - `Option<TransferFunction>` - Matched transfer function if recognized.
    pub fn from_key(name: &str) -> Option<TransferFunction> {
        match name.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            TF_SRGB => Some(Self::Srgb),
            TF_SRGB_EXT => Some(Self::SrgbExtended),
            TF_PQ => Some(Self::PqSt2084),
            TF_HLG => Some(Self::Hlg),
            TF_ADOBE_RGB_22 => Some(Self::AdobeRgb22),
            TF_REC709 => Some(Self::Rec709),
            TF_ACESCCT => Some(Self::AcesCct),
            TF_SLOG3 => Some(Self::SonySLog3),
            TF_LOGC3 => Some(Self::ArriLogC3),
            TF_LOGC4 => Some(Self::ArriLogC4),
            _ => None,
        }
    }

    /// Encode a linear value using this transfer curve.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear light sample.
    ///
    /// # Returns
    ///
    /// - `f32` - Encoded transfer sample.
    pub fn from_linear(self, value: f32) -> f32 {
        transfer_from_linear(self, value)
    }

    /// Decode an encoded sample back into linear light.
    ///
    /// # Arguments
    ///
    /// - `f32` - Encoded transfer sample.
    ///
    /// # Returns
    ///
    /// - `f32` - Linear light sample.
    pub fn to_linear(self, value: f32) -> f32 {
        transfer_to_linear(self, value)
    }
}

/// Inherent implementation of [`ColorMath`].
impl ColorMath {
    /// Compute Rec. 709 linear luminance from linear RGB.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear RGB triplet.
    ///
    /// # Returns
    ///
    /// - `f32` - Linear luminance `Y`.
    pub fn luminance(rgb: [f32; 3]) -> f32 {
        LUMA_R * rgb[0] + LUMA_G * rgb[1] + LUMA_B * rgb[2]
    }

    /// Compute CIE linear luminance using the exact primary weights of `space`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear RGB triplet in `space`.
    /// - `WorkingColorSpace` - Working color space of `rgb`.
    ///
    /// # Returns
    ///
    /// - `f32` - Space-accurate linear luminance `Y`.
    pub fn luminance_in(rgb: [f32; 3], space: WorkingColorSpace) -> f32 {
        space.luminance(rgb)
    }

    /// Decode a sign-preserving extended scRGB sample to unclamped linear light.
    ///
    /// # Arguments
    ///
    /// - `f32` - Extended sRGB channel (may be negative or greater than `1.0`).
    ///
    /// # Returns
    ///
    /// - `f32` - Unclamped scene-referred linear channel.
    pub fn srgb_to_linear_extended(value: f32) -> f32 {
        let sign: f32 = if value < 0.0 { -1.0 } else { 1.0 };
        let mag: f32 = value.abs();
        let lin: f32 = if mag <= 0.04045 {
            mag / 12.92
        } else {
            ((mag + 0.055) / 1.055).powf(2.4)
        };
        sign * lin
    }

    /// Encode an unclamped linear light sample using sign-preserving extended scRGB.
    ///
    /// # Arguments
    ///
    /// - `f32` - Scene-referred linear channel (may be negative or greater than `1.0`).
    ///
    /// # Returns
    ///
    /// - `f32` - Extended sRGB channel preserving wide-gamut and HDR values.
    pub fn linear_to_srgb_extended(value: f32) -> f32 {
        let sign: f32 = if value < 0.0 { -1.0 } else { 1.0 };
        let mag: f32 = value.abs();
        let enc: f32 = if mag <= 0.003_130_8 {
            mag * 12.92
        } else {
            1.055 * mag.powf(1.0 / 2.4) - 0.055
        };
        sign * enc
    }

    /// Decode a display sRGB sample in `[0, 1]` to linear light.
    ///
    /// # Arguments
    ///
    /// - `f32` - Display-encoded sRGB channel.
    ///
    /// # Returns
    ///
    /// - `f32` - Scene-referred linear channel.
    pub fn srgb_to_linear(value: f32) -> f32 {
        srgb_to_linear_f32_with_lut(srgb_to_linear_f32_lut(), value)
    }

    /// Decode an 8-bit display sRGB sample to linear light via a cached 256-entry LUT.
    ///
    /// # Arguments
    ///
    /// - `u8` - 8-bit display sRGB code.
    ///
    /// # Returns
    ///
    /// - `f32` - Scene-referred linear channel in `[0, 1]`.
    pub fn srgb_u8_to_linear(value: u8) -> f32 {
        srgb_u8_to_linear_lut()[usize::from(value)]
    }

    /// Decode a 16-bit display sRGB sample to linear light via a cached 65536-entry LUT.
    ///
    /// # Arguments
    ///
    /// - `u16` - 16-bit display sRGB code.
    ///
    /// # Returns
    ///
    /// - `f32` - Scene-referred linear channel in `[0, 1]`.
    pub fn srgb_u16_to_linear(value: u16) -> f32 {
        srgb_u16_to_linear_lut()[usize::from(value)]
    }

    /// Encode a linear light channel into display sRGB `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear RGB channel.
    ///
    /// # Returns
    ///
    /// - `f32` - Display sRGB channel in `[0, 1]`.
    pub fn linear_to_srgb(value: f32) -> f32 {
        linear_to_srgb_f32_with_lut(linear_to_srgb_f32_lut(), value)
    }

    /// Quantize a linear channel to 8-bit sRGB `[0, 255]` with 0-ULP LUT exactness.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear RGB channel.
    ///
    /// # Returns
    ///
    /// - `u8` - Display sRGB byte.
    pub fn linear_to_srgb_u8(value: f32) -> u8 {
        linear_to_srgb_u8_with_lut(linear_to_srgb_u8_lut(), value)
    }

    /// Quantize a linear channel to 16-bit sRGB `[0, 65535]` within `<= 1` ULP via LUT.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear RGB channel.
    ///
    /// # Returns
    ///
    /// - `u16` - Display 16-bit sRGB sample.
    pub fn linear_to_srgb_u16(value: f32) -> u16 {
        linear_to_srgb_u16_with_lut(linear_to_srgb_f32_lut(), value)
    }

    /// Convert sRGB `[0, 1]` to HSL `[H_deg(0..360), S(0..1), L(0..1)]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Clamped sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - HSL values.
    pub fn rgb_to_hsl(rgb: [f32; 3]) -> [f32; 3] {
        let r: f32 = rgb[0].clamp(0.0, 1.0);
        let g: f32 = rgb[1].clamp(0.0, 1.0);
        let b: f32 = rgb[2].clamp(0.0, 1.0);
        let max_c: f32 = r.max(g).max(b);
        let min_c: f32 = r.min(g).min(b);
        let l: f32 = 0.5 * (max_c + min_c);
        let delta: f32 = max_c - min_c;
        if delta <= 1.0e-6 {
            return [0.0, 0.0, l];
        }
        let s: f32 = delta / (1.0 - (2.0 * l - 1.0).abs()).max(1.0e-6);
        let raw_h: f32 = if (max_c - r).abs() <= 1.0e-6 {
            ((g - b) / delta).rem_euclid(6.0)
        } else if (max_c - g).abs() <= 1.0e-6 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        [(raw_h * 60.0).rem_euclid(360.0), s.clamp(0.0, 1.0), l]
    }

    /// Convert HSL `[H_deg(0..360), S(0..1), L(0..1)]` back to sRGB `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - HSL triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - sRGB triplet in `[0, 1]`.
    pub fn hsl_to_rgb(hsl: [f32; 3]) -> [f32; 3] {
        let h: f32 = hsl[0].rem_euclid(360.0);
        let s: f32 = hsl[1].clamp(0.0, 1.0);
        let l: f32 = hsl[2].clamp(0.0, 1.0);
        let c: f32 = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x: f32 = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m: f32 = l - 0.5 * c;
        let (r1, g1, b1): (f32, f32, f32) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        [r1 + m, g1 + m, b1 + m]
    }

    /// Convert sRGB `[0, 1]` to HSV `[H_deg(0..360), S(0..1), V(0..1)]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Clamped sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - HSV values.
    pub fn rgb_to_hsv(rgb: [f32; 3]) -> [f32; 3] {
        let r: f32 = rgb[0].clamp(0.0, 1.0);
        let g: f32 = rgb[1].clamp(0.0, 1.0);
        let b: f32 = rgb[2].clamp(0.0, 1.0);
        let max_c: f32 = r.max(g).max(b);
        let min_c: f32 = r.min(g).min(b);
        let delta: f32 = max_c - min_c;
        let s: f32 = if max_c > 1.0e-6 { delta / max_c } else { 0.0 };
        let h: f32 = if delta <= 1.0e-6 {
            0.0
        } else if (max_c - r).abs() <= 1.0e-6 {
            60.0 * ((g - b) / delta).rem_euclid(6.0)
        } else if (max_c - g).abs() <= 1.0e-6 {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        [h.rem_euclid(360.0), s, max_c]
    }

    /// Convert linear sRGB to CIE Lab `(L*, a*, b*)` under D65.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - CIE Lab triplet.
    pub fn linear_to_lab(rgb: [f32; 3]) -> [f32; 3] {
        let safe: [f32; 3] = [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)];
        let xyz: [f32; 3] = mat3_mul(SRGB_TO_XYZ, safe);
        let fx: f32 = lab_f(xyz[0] / D65_X);
        let fy: f32 = lab_f(xyz[1] / D65_Y);
        let fz: f32 = lab_f(xyz[2] / D65_Z);
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    /// Convert CIE Lab `(L*, a*, b*)` under D65 back to linear sRGB.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - CIE Lab triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    pub fn lab_to_linear(lab: [f32; 3]) -> [f32; 3] {
        let fy: f32 = (lab[0] + 16.0) / 116.0;
        let fx: f32 = fy + lab[1] / 500.0;
        let fz: f32 = fy - lab[2] / 200.0;
        let xyz: [f32; 3] = [
            D65_X * lab_f_inv(fx),
            D65_Y * lab_f_inv(fy),
            D65_Z * lab_f_inv(fz),
        ];
        mat3_mul(XYZ_TO_SRGB, xyz)
    }

    /// Convert linear sRGB to perceptual OKLab `(L, a, b)`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Perceptual OKLab triplet.
    pub fn linear_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
        linear_to_oklab_fast(rgb)
    }

    /// Convert perceptual OKLab `(L, a, b)` back to linear sRGB.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Perceptual OKLab triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    pub fn oklab_to_linear(lab: [f32; 3]) -> [f32; 3] {
        oklab_to_linear_fast(lab)
    }

    /// Convert a slice of linear sRGB triplets to perceptual OKLab in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Source linear sRGB slice.
    /// - `&mut [[f32; 3]]` - Destination OKLab slice.
    pub fn linear_to_oklab_batch(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
        let len: usize = src.len().min(dst.len());
        let src_slice: &[[f32; 3]] = &src[..len];
        let dst_slice: &mut [[f32; 3]] = &mut dst[..len];
        if len >= COLOR_PAR_THRESHOLD {
            dst_slice
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .zip(src_slice.par_chunks(COLOR_PAR_CHUNK))
                .for_each(|(d_chunk, s_chunk): (&mut [[f32; 3]], &[[f32; 3]])| {
                    linear_to_oklab_chunk(s_chunk, d_chunk);
                });
        } else {
            linear_to_oklab_chunk(src_slice, dst_slice);
        }
    }

    /// Convert a slice of perceptual OKLab triplets back to linear sRGB in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Source OKLab slice.
    /// - `&mut [[f32; 3]]` - Destination linear sRGB slice.
    pub fn oklab_to_linear_batch(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
        let len: usize = src.len().min(dst.len());
        let src_slice: &[[f32; 3]] = &src[..len];
        let dst_slice: &mut [[f32; 3]] = &mut dst[..len];
        if len >= COLOR_PAR_THRESHOLD {
            dst_slice
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .zip(src_slice.par_chunks(COLOR_PAR_CHUNK))
                .for_each(|(d_chunk, s_chunk): (&mut [[f32; 3]], &[[f32; 3]])| {
                    oklab_to_linear_chunk(s_chunk, d_chunk);
                });
        } else {
            oklab_to_linear_chunk(src_slice, dst_slice);
        }
    }

    /// Decode a packed RGBA8 sRGB buffer into linear RGBA32F in parallel using a cached LUT.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Packed RGBA8 source bytes (`4 * pixels`).
    /// - `&mut [f32]` - Packed linear RGBA32F destination floats (`4 * pixels`).
    pub fn srgb8_to_linear_rgba_slice(src: &[u8], dst: &mut [f32]) {
        let pixels: usize = (src.len() / 4).min(dst.len() / 4);
        let elems: usize = pixels * 4;
        let src_slice: &[u8] = &src[..elems];
        let dst_slice: &mut [f32] = &mut dst[..elems];
        let lut: &'static [f32; 256] = srgb_u8_to_linear_lut();
        if pixels >= COLOR_PAR_THRESHOLD {
            let chunk_elems: usize = COLOR_PAR_CHUNK * 4;
            dst_slice
                .par_chunks_mut(chunk_elems)
                .zip(src_slice.par_chunks(chunk_elems))
                .for_each(|(d_chunk, s_chunk): (&mut [f32], &[u8])| {
                    srgb8_to_linear_rgba_chunk(lut, s_chunk, d_chunk);
                });
        } else {
            srgb8_to_linear_rgba_chunk(lut, src_slice, dst_slice);
        }
    }

    /// Encode a packed linear RGBA32F buffer into exact 0-ULP RGBA8 sRGB in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Packed linear RGBA32F source floats (`4 * pixels`).
    /// - `&mut [u8]` - Packed RGBA8 sRGB destination bytes (`4 * pixels`).
    pub fn linear_rgba_to_srgb8_slice(src: &[f32], dst: &mut [u8]) {
        let pixels: usize = (src.len() / 4).min(dst.len() / 4);
        let elems: usize = pixels * 4;
        let src_slice: &[f32] = &src[..elems];
        let dst_slice: &mut [u8] = &mut dst[..elems];
        let lut: &'static SrgbU8Lut = linear_to_srgb_u8_lut();
        if pixels >= COLOR_PAR_THRESHOLD {
            let chunk_elems: usize = COLOR_PAR_CHUNK * 4;
            dst_slice
                .par_chunks_mut(chunk_elems)
                .zip(src_slice.par_chunks(chunk_elems))
                .for_each(|(d_chunk, s_chunk): (&mut [u8], &[f32])| {
                    linear_rgba_to_srgb8_chunk(lut, s_chunk, d_chunk);
                });
        } else {
            linear_rgba_to_srgb8_chunk(lut, src_slice, dst_slice);
        }
    }

    /// Encode a packed linear RGBA32F buffer into `<= 1` ULP RGBA16 sRGB in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Packed linear RGBA32F source floats (`4 * pixels`).
    /// - `&mut [u16]` - Packed RGBA16 sRGB destination words (`4 * pixels`).
    pub fn linear_rgba_to_srgb16_slice(src: &[f32], dst: &mut [u16]) {
        let pixels: usize = (src.len() / 4).min(dst.len() / 4);
        let elems: usize = pixels * 4;
        let src_slice: &[f32] = &src[..elems];
        let dst_slice: &mut [u16] = &mut dst[..elems];
        let lut: &'static [f32; SRGB_F32_LUT_LEN] = linear_to_srgb_f32_lut();
        if pixels >= COLOR_PAR_THRESHOLD {
            let chunk_elems: usize = COLOR_PAR_CHUNK * 4;
            dst_slice
                .par_chunks_mut(chunk_elems)
                .zip(src_slice.par_chunks(chunk_elems))
                .for_each(|(d_chunk, s_chunk): (&mut [u16], &[f32])| {
                    linear_rgba_to_srgb16_chunk(lut, s_chunk, d_chunk);
                });
        } else {
            linear_rgba_to_srgb16_chunk(lut, src_slice, dst_slice);
        }
    }

    /// Apply a row-major 3x3 color matrix in place across an RGBA pixel slice in parallel.
    ///
    /// # Arguments
    ///
    /// - `&mut [[f32; 4]]` - Mutable RGBA pixel slice (alpha preserved).
    /// - `[[f32; 3]; 3]` - Row-major 3x3 linear color matrix.
    pub fn apply_matrix3_slice(pixels: &mut [[f32; 4]], matrix: [[f32; 3]; 3]) {
        if pixels.len() >= COLOR_PAR_THRESHOLD {
            pixels
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .for_each(|chunk: &mut [[f32; 4]]| {
                    apply_matrix3_chunk(chunk, matrix);
                });
        } else {
            apply_matrix3_chunk(pixels, matrix);
        }
    }

    /// Apply a transfer function in place across a float slice with hoisted dispatch and Rayon parallelism.
    ///
    /// # Arguments
    ///
    /// - `&mut [f32]` - Mutable channel sample slice.
    /// - `TransferFunction` - Transfer curve to evaluate.
    /// - `bool` - Decode to linear light when `true`, encode from linear light when `false`.
    pub fn apply_transfer_slice(values: &mut [f32], tf: TransferFunction, to_linear: bool) {
        if values.len() >= COLOR_PAR_THRESHOLD {
            values
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .for_each(|chunk: &mut [f32]| {
                    apply_transfer_chunk(chunk, tf, to_linear);
                });
        } else {
            apply_transfer_chunk(values, tf, to_linear);
        }
    }

    /// Convert display sRGB `[0, 1]` to process CMYK `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Clamped sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 4]` - Process `[C, M, Y, K]` values in `[0, 1]`.
    pub fn srgb_to_cmyk(rgb: [f32; 3]) -> [f32; 4] {
        let r: f32 = rgb[0].clamp(0.0, 1.0);
        let g: f32 = rgb[1].clamp(0.0, 1.0);
        let b: f32 = rgb[2].clamp(0.0, 1.0);
        let k: f32 = 1.0 - r.max(g).max(b);
        if k >= 1.0 - 1.0e-6 {
            return [0.0, 0.0, 0.0, 1.0];
        }
        let inv: f32 = 1.0 - k;
        [(inv - r) / inv, (inv - g) / inv, (inv - b) / inv, k]
    }

    /// Convert linear sRGB to polar OKLCh `[L, C, H_deg(0..360)]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Polar OKLCh triplet.
    pub fn linear_to_oklch(rgb: [f32; 3]) -> [f32; 3] {
        let lab: [f32; 3] = Self::linear_to_oklab(rgb);
        let c: f32 = lab[1].hypot(lab[2]);
        let h: f32 = if c <= 1.0e-7 {
            0.0
        } else {
            lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0)
        };
        [lab[0], c, h]
    }

    /// Convert polar OKLCh `[L, C, H_deg]` back to linear sRGB.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Polar OKLCh triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    pub fn oklch_to_linear(lch: [f32; 3]) -> [f32; 3] {
        let (sin_h, cos_h): (f32, f32) = lch[2].to_radians().sin_cos();
        Self::oklab_to_linear([lch[0], lch[1] * cos_h, lch[1] * sin_h])
    }

    /// Convert a slice of linear sRGB colors to polar OKLCh `[L, C, H_deg(0..360)]` in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Source linear sRGB slice.
    /// - `&mut [[f32; 3]]` - Destination polar OKLCh slice.
    pub fn linear_to_oklch_batch(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
        let len: usize = src.len().min(dst.len());
        if len >= COLOR_PAR_THRESHOLD {
            src[..len]
                .par_chunks(COLOR_PAR_CHUNK)
                .zip(dst[..len].par_chunks_mut(COLOR_PAR_CHUNK))
                .for_each(|(s_c, d_c): (&[[f32; 3]], &mut [[f32; 3]])| {
                    linear_to_oklch_chunk(s_c, d_c);
                });
        } else {
            linear_to_oklch_chunk(&src[..len], &mut dst[..len]);
        }
    }

    /// Convert a slice of polar OKLCh `[L, C, H_deg]` colors back to linear sRGB in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Source polar OKLCh slice.
    /// - `&mut [[f32; 3]]` - Destination linear sRGB slice.
    pub fn oklch_to_linear_batch(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
        let len: usize = src.len().min(dst.len());
        if len >= COLOR_PAR_THRESHOLD {
            src[..len]
                .par_chunks(COLOR_PAR_CHUNK)
                .zip(dst[..len].par_chunks_mut(COLOR_PAR_CHUNK))
                .for_each(|(s_c, d_c): (&[[f32; 3]], &mut [[f32; 3]])| {
                    oklch_to_linear_chunk(s_c, d_c);
                });
        } else {
            oklch_to_linear_chunk(&src[..len], &mut dst[..len]);
        }
    }

    /// Convert CIE Lab `(L*, a*, b*)` to polar CIE LCh `[L*, C*, H_deg(0..360)]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - CIE Lab triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Polar CIE LCh triplet.
    pub fn lab_to_lch(lab: [f32; 3]) -> [f32; 3] {
        let c: f32 = lab[1].hypot(lab[2]);
        let h: f32 = if c <= 1.0e-7 {
            0.0
        } else {
            lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0)
        };
        [lab[0], c, h]
    }

    /// Convert polar CIE LCh `[L*, C*, H_deg]` back to CIE Lab.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Polar CIE LCh triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - CIE Lab triplet.
    pub fn lch_to_lab(lch: [f32; 3]) -> [f32; 3] {
        let (sin_h, cos_h): (f32, f32) = lch[2].to_radians().sin_cos();
        [lch[0], lch[1] * cos_h, lch[1] * sin_h]
    }

    /// Compute CIE76 Euclidean color difference between two CIE Lab colors.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - First CIE Lab color.
    /// - `[f32; 3]` - Second CIE Lab color.
    ///
    /// # Returns
    ///
    /// - `f32` - Euclidean CIE76 delta-E distance.
    pub fn delta_e_76(lab1: [f32; 3], lab2: [f32; 3]) -> f32 {
        let dl: f32 = lab2[0] - lab1[0];
        let da: f32 = lab2[1] - lab1[1];
        let db: f32 = lab2[2] - lab1[2];
        (dl * dl + da * da + db * db).sqrt()
    }

    /// Compute Sharma et al. (2005) CIEDE2000 perceptual color difference.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - First CIE Lab color.
    /// - `[f32; 3]` - Second CIE Lab color.
    ///
    /// # Returns
    ///
    /// - `f32` - CIEDE2000 perceptual distance.
    pub fn delta_e_2000(lab1: [f32; 3], lab2: [f32; 3]) -> f32 {
        ciede2000_distance(lab1, lab2)
    }

    /// Compute Sharma et al. (2005) CIEDE2000 perceptual color differences across parallel slices of CIE Lab pairs.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - First slice of CIE Lab colors `[L*, a*, b*]`.
    /// - `&[[f32; 3]]` - Second slice of CIE Lab colors `[L*, a*, b*]`.
    /// - `&mut [f32]` - Output slice receiving non-negative CIEDE2000 distances.
    pub fn delta_e_2000_slice(lab_a: &[[f32; 3]], lab_b: &[[f32; 3]], out: &mut [f32]) {
        let len: usize = lab_a.len().min(lab_b.len()).min(out.len());
        if len >= COLOR_PAR_THRESHOLD {
            out[..len]
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .enumerate()
                .for_each(|(chunk_idx, out_chunk): (usize, &mut [f32])| {
                    let start: usize = chunk_idx * COLOR_PAR_CHUNK;
                    let end: usize = start + out_chunk.len();
                    ciede2000_chunk(&lab_a[start..end], &lab_b[start..end], out_chunk);
                });
        } else {
            ciede2000_chunk(&lab_a[..len], &lab_b[..len], &mut out[..len]);
        }
    }

    /// Build the 3x3 Bradford chromatic adaptation matrix from `src_white_xyz` to `dst_white_xyz`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Source illuminant CIE XYZ white point.
    /// - `[f32; 3]` - Destination illuminant CIE XYZ white point.
    ///
    /// # Returns
    ///
    /// - `[[f32; 3]; 3]` - Row-major 3x3 XYZ adaptation matrix.
    pub fn bradford_adaptation_matrix(
        src_white_xyz: [f32; 3],
        dst_white_xyz: [f32; 3],
    ) -> [[f32; 3]; 3] {
        let src_lms: [f32; 3] = mat3_mul(BRADFORD_FWD, src_white_xyz);
        let dst_lms: [f32; 3] = mat3_mul(BRADFORD_FWD, dst_white_xyz);
        let scale: [[f32; 3]; 3] = [
            [dst_lms[0] / src_lms[0].max(1.0e-6), 0.0, 0.0],
            [0.0, dst_lms[1] / src_lms[1].max(1.0e-6), 0.0],
            [0.0, 0.0, dst_lms[2] / src_lms[2].max(1.0e-6)],
        ];
        mat3_mul_mat3(BRADFORD_INV, mat3_mul_mat3(scale, BRADFORD_FWD))
    }

    /// Evaluate the CIE XYZ white point for a Planckian color temperature and green-magenta tint.
    ///
    /// # Arguments
    ///
    /// - `f32` - Correlated color temperature in Kelvin (`1667..=25000`).
    /// - `f32` - Green-magenta tint shift in `-1..=1`.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Normalized CIE XYZ white point with `Y = 1.0`.
    pub fn planckian_white_xyz(kelvin: f32, tint: f32) -> [f32; 3] {
        let t: f64 = f64::from(kelvin.clamp(1667.0, 25_000.0));
        let inv_t: f64 = 1.0 / t;
        let inv_t2: f64 = inv_t * inv_t;
        let inv_t3: f64 = inv_t2 * inv_t;
        let (x, base_y): (f64, f64) = if t < 4000.0 {
            let xp: f64 = -0.266_123_9e9 * inv_t3 - 0.234_358_9e6 * inv_t2
                + 0.877_695_6e3 * inv_t
                + 0.179_910;
            let x2: f64 = xp * xp;
            let x3: f64 = x2 * xp;
            let yp: f64 = if t <= 2222.0 {
                -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * xp - 0.202_196_83
            } else {
                -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * xp - 0.167_488_67
            };
            (xp, yp)
        } else {
            let xd: f64 = if t <= 7000.0 {
                -4.607_0e9 * inv_t3 + 2.967_8e6 * inv_t2 + 0.099_11e3 * inv_t + 0.244_063
            } else {
                -2.006_4e9 * inv_t3 + 1.901_8e6 * inv_t2 + 0.247_48e3 * inv_t + 0.237_040
            };
            let yd: f64 = -3.000 * xd * xd + 2.870 * xd - 0.275;
            (xd, yd)
        };
        let y: f64 = (base_y - f64::from(tint.clamp(-1.0, 1.0)) * 0.035).clamp(0.05, 0.90);
        [(x / y) as f32, 1.0, ((1.0 - x - y) / y) as f32]
    }

    /// Compute physically grounded linear sRGB white-balance gains via Planckian locus and Bradford adaptation.
    ///
    /// # Arguments
    ///
    /// - `f32` - Scene illuminant Kelvin temperature (`1667..=25000`).
    /// - `f32` - Green-magenta tint shift (`-1..=1`).
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Linear RGB multipliers normalized so green equals `1.0`.
    pub fn kelvin_tint_gains_bradford(kelvin: f32, tint: f32) -> [f32; 3] {
        let src_xyz: [f32; 3] = Self::planckian_white_xyz(kelvin, tint);
        let d65: [f32; 3] = [D65_X, D65_Y, D65_Z];
        let adapt: [[f32; 3]; 3] = Self::bradford_adaptation_matrix(src_xyz, d65);
        let adapted_d65: [f32; 3] = mat3_mul(adapt, d65);
        let rgb: [f32; 3] = mat3_mul(XYZ_TO_SRGB, adapted_d65);
        let g: f32 = rgb[1].max(1.0e-4);
        [
            (rgb[0] / g).clamp(0.25, 4.0),
            1.0,
            (rgb[2] / g).clamp(0.25, 4.0),
        ]
    }

    /// Apply smooth ACES-style hyperbolic gamut compression to pull negative out-of-gamut channels inside gamut.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Scene-referred linear RGB triplet.
    /// - `f32` - Normalized distance threshold in `(0, 1)` where compression begins.
    /// - `f32` - Maximum distance above `1.0` mapped asymptotically to the gamut boundary.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Smoothly compressed linear RGB preserving peak luminance and hue.
    pub fn compress_gamut_soft(rgb: [f32; 3], threshold: f32, limit: f32) -> [f32; 3] {
        let achromatic: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
        if achromatic <= 1.0e-7 {
            return [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)];
        }
        let thr: f32 = threshold.clamp(0.05, 0.99);
        let lim: f32 = limit.max(1.01);
        let scale: f32 = (lim - thr) / ((lim - thr) / (1.0 - thr) - 1.0).max(1.0e-4);
        let mut out: [f32; 3] = [0.0; 3];
        for c in 0..3 {
            let dist: f32 = (achromatic - rgb[c]) / achromatic;
            let compressed: f32 = if dist <= thr {
                dist
            } else {
                let excess: f32 = dist - thr;
                thr + (scale * excess) / (scale + excess)
            };
            out[c] = (achromatic - compressed.min(1.0) * achromatic).max(0.0);
        }
        out
    }

    /// Apply Stephen Hill's ACES RRT+ODT AP1 filmic tone mapping from linear sRGB to display linear sRGB `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Scene-referred linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Tone-mapped display linear sRGB triplet in `[0, 1]`.
    pub fn aces_rrt_odt_ap1(rgb: [f32; 3]) -> [f32; 3] {
        let safe: [f32; 3] = [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)];
        let ap1: [f32; 3] = mat3_mul(ACES_INPUT_MAT, safe);
        let mapped: [f32; 3] = [
            aces_rrt_odt_channel(ap1[0]),
            aces_rrt_odt_channel(ap1[1]),
            aces_rrt_odt_channel(ap1[2]),
        ];
        let out: [f32; 3] = mat3_mul(ACES_OUTPUT_MAT, mapped);
        [
            out[0].clamp(0.0, 1.0),
            out[1].clamp(0.0, 1.0),
            out[2].clamp(0.0, 1.0),
        ]
    }

    /// Apply Troy Sobotka's AgX inset-sigmoid-outset filmic display transform from linear sRGB to display linear sRGB `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Scene-referred linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Tone-mapped display linear sRGB triplet in `[0, 1]`.
    pub fn agx_inset_outset(rgb: [f32; 3]) -> [f32; 3] {
        let safe: [f32; 3] = [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)];
        if safe[0] <= 1.0e-10 && safe[1] <= 1.0e-10 && safe[2] <= 1.0e-10 {
            return [0.0; 3];
        }
        let inset: [f32; 3] = mat3_mul(AGX_INSET_MAT, safe);
        let mut curved: [f32; 3] = [0.0; 3];
        for c in 0..3 {
            let log_v: f32 = inset[c].max(1.0e-10).log2().clamp(AGX_MIN_EV, AGX_MAX_EV);
            let norm: f32 = (log_v - AGX_MIN_EV) * AGX_INV_EV_SPAN;
            curved[c] = agx_contrast_channel(norm);
        }
        let outset: [f32; 3] = mat3_mul(AGX_OUTSET_MAT, curved);
        [
            outset[0].clamp(0.0, 1.0).powf(2.2),
            outset[1].clamp(0.0, 1.0).powf(2.2),
            outset[2].clamp(0.0, 1.0).powf(2.2),
        ]
    }

    /// Gamut-map a linear sRGB color into the `[0, 1]^3` cube of `target` by reducing OKLCh chroma at constant lightness and hue.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Input linear sRGB triplet (may contain out-of-gamut or negative channels).
    /// - `WorkingColorSpace` - Target gamut space.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Gamut-mapped linear sRGB triplet lying within `target`'s `[0, 1]^3` gamut.
    pub fn oklch_gamut_map(rgb: [f32; 3], target: WorkingColorSpace) -> [f32; 3] {
        let in_target: [f32; 3] = target.from_linear_srgb(rgb);
        let init_eps: f32 = if target == WorkingColorSpace::LinearSrgb {
            0.0
        } else {
            1.0e-5
        };
        if rgb_in_unit_cube(in_target, init_eps) {
            return rgb;
        }
        let lab: [f32; 3] = linear_to_oklab_fast(rgb);
        if lab[0] <= 0.0 || !lab[0].is_finite() {
            return [0.0; 3];
        }
        if lab[0] >= 1.0 {
            return [1.0; 3];
        }
        let to_target: [[f32; 3]; 3] = working_space_from_srgb_matrix(target);
        let mut lo: f32 = 0.0;
        let mut hi: f32 = 1.0;
        for _ in 0..16 {
            let mid: f32 = 0.5 * (lo + hi);
            let cand_srgb: [f32; 3] = oklab_to_linear_fast([lab[0], lab[1] * mid, lab[2] * mid]);
            let cand_target: [f32; 3] = mat3_mul(to_target, cand_srgb);
            if rgb_in_unit_cube(cand_target, 0.0) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mapped_srgb: [f32; 3] = oklab_to_linear_fast([lab[0], lab[1] * lo, lab[2] * lo]);
        if target == WorkingColorSpace::LinearSrgb {
            [
                mapped_srgb[0].clamp(0.0, 1.0),
                mapped_srgb[1].clamp(0.0, 1.0),
                mapped_srgb[2].clamp(0.0, 1.0),
            ]
        } else {
            let clamped_target: [f32; 3] = mat3_mul(to_target, mapped_srgb);
            target.to_linear_srgb([
                clamped_target[0].clamp(0.0, 1.0),
                clamped_target[1].clamp(0.0, 1.0),
                clamped_target[2].clamp(0.0, 1.0),
            ])
        }
    }

    /// Compute CIE 1931 chromaticity coordinates `[x, y]` from linear sRGB (D65 fallback for zero luminance).
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Linear sRGB triplet.
    ///
    /// # Returns
    ///
    /// - `[f32; 2]` - CIE 1931 `[x, y]` chromaticity coordinates.
    pub fn cie_1931_xy(rgb: [f32; 3]) -> [f32; 2] {
        let xyz: [f32; 3] = mat3_mul(SRGB_TO_XYZ, rgb);
        let sum: f32 = xyz[0] + xyz[1] + xyz[2];
        if !sum.is_finite() || sum <= 1.0e-7 {
            return D65_XY;
        }
        let cx: f32 = xyz[0] / sum;
        let cy: f32 = xyz[1] / sum;
        if cx.is_finite() && cy.is_finite() {
            [cx, cy]
        } else {
            D65_XY
        }
    }

    /// Convert a slice of linear sRGB colors to CIE 1931 `[x, y]` chromaticity coordinates in parallel.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Source linear sRGB slice.
    /// - `&mut [[f32; 2]]` - Destination CIE 1931 `[x, y]` slice.
    pub fn cie_1931_xy_slice(rgb: &[[f32; 3]], out: &mut [[f32; 2]]) {
        let len: usize = rgb.len().min(out.len());
        if len >= COLOR_PAR_THRESHOLD {
            rgb[..len]
                .par_chunks(COLOR_PAR_CHUNK)
                .zip(out[..len].par_chunks_mut(COLOR_PAR_CHUNK))
                .for_each(|(s_c, d_c): (&[[f32; 3]], &mut [[f32; 2]])| {
                    cie_1931_xy_chunk(s_c, d_c);
                });
        } else {
            cie_1931_xy_chunk(&rgb[..len], &mut out[..len]);
        }
    }

    /// Evaluate the normalized linear sRGB color (`max_channel == 1.0`) of a Planckian blackbody radiator at `kelvin`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Correlated color temperature in Kelvin (`1667..=25000`; non-finite defaults to `6504` K).
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Clamped linear sRGB color normalized so its brightest channel equals `1.0`.
    pub fn blackbody_rgb(kelvin: f32) -> [f32; 3] {
        let safe_k: f32 = if kelvin.is_finite() { kelvin } else { 6504.0 };
        let xyz: [f32; 3] = Self::planckian_white_xyz(safe_k, 0.0);
        let rgb: [f32; 3] = mat3_mul(XYZ_TO_SRGB, xyz);
        let clamped: [f32; 3] = [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)];
        let peak: f32 = clamped[0].max(clamped[1]).max(clamped[2]);
        if !peak.is_finite() || peak <= 1.0e-7 {
            [1.0, 1.0, 1.0]
        } else {
            [clamped[0] / peak, clamped[1] / peak, clamped[2] / peak]
        }
    }

    /// Estimate correlated color temperature in Kelvin from CIE 1931 `[x, y]` chromaticity.
    ///
    /// # Arguments
    ///
    /// - `[f32; 2]` - CIE 1931 `[x, y]` chromaticity coordinates.
    ///
    /// # Returns
    ///
    /// - `f32` - Estimated correlated color temperature in Kelvin (`1000..=50000`).
    pub fn cct_from_xy(xy: [f32; 2]) -> f32 {
        if !xy[0].is_finite() || !xy[1].is_finite() {
            return 6504.0;
        }
        let x: f64 = f64::from(xy[0]);
        let y: f64 = f64::from(xy[1]);
        let t_mc: f64 = cct_mccamy(x, y);
        let t_out: f64 = if t_mc <= 7000.0 {
            t_mc
        } else {
            let t_ha: f64 = cct_hernandez(x, y);
            if t_mc >= 8000.0 {
                t_ha
            } else {
                let alpha: f64 = ((t_mc - 7000.0) / 1000.0).clamp(0.0, 1.0);
                let s: f64 = alpha * alpha * (3.0 - 2.0 * alpha);
                t_mc + (t_ha - t_mc) * s
            }
        };
        if t_out.is_finite() {
            t_out.clamp(1000.0, 50_000.0) as f32
        } else {
            6504.0
        }
    }

    /// Sample a `.cube`-ordered 3D LUT (`R` fastest) using exact 6-simplex tetrahedral interpolation.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Flattened 3D LUT lattice (`size^3` entries).
    /// - `usize` - Lattice dimension along each edge (`>= 2`).
    /// - `[f32; 3]` - Normalized input RGB coordinates in `[0, 1]`.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - Tetrahedrally interpolated RGB color.
    pub fn sample_lut_3d_tetrahedral(lut: &[[f32; 3]], size: usize, rgb: [f32; 3]) -> [f32; 3] {
        sample_lut_3d_tetrahedral_inner(lut, size, rgb)
    }

    /// Apply a `.cube`-ordered 3D LUT (`R` fastest) across RGBA pixels in parallel using tetrahedral interpolation, preserving alpha.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 3]]` - Flattened 3D LUT lattice (`size^3` entries).
    /// - `usize` - Lattice dimension along each edge (`>= 2`).
    /// - `&mut [[f32; 4]]` - Mutable RGBA pixel slice (RGB transformed in place, alpha preserved).
    pub fn sample_lut_3d_tetrahedral_slice(lut: &[[f32; 3]], size: usize, pixels: &mut [[f32; 4]]) {
        let needed: usize = size.saturating_mul(size).saturating_mul(size);
        if size < 2 || lut.len() < needed {
            return;
        }
        let lut_exact: &[[f32; 3]] = &lut[..needed];
        if pixels.len() >= COLOR_PAR_THRESHOLD {
            pixels
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .for_each(|chunk: &mut [[f32; 4]]| {
                    sample_lut_3d_tetrahedral_chunk(lut_exact, size, chunk);
                });
        } else {
            sample_lut_3d_tetrahedral_chunk(lut_exact, size, pixels);
        }
    }

    /// Apply a row-major 3x3 linear color matrix across RGBA pixels in parallel, preserving alpha bit-for-bit.
    ///
    /// # Arguments
    ///
    /// - `&mut [[f32; 4]]` - Mutable RGBA pixel slice transformed in place.
    /// - `[[f32; 3]; 3]` - Row-major 3x3 color matrix applied to RGB channels.
    pub fn apply_matrix_3x3_rgba_slice(pixels: &mut [[f32; 4]], matrix: [[f32; 3]; 3]) {
        if pixels.len() >= COLOR_PAR_THRESHOLD {
            pixels
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .for_each(|chunk: &mut [[f32; 4]]| {
                    apply_matrix_3x3_rgba_chunk(chunk, matrix);
                });
        } else {
            apply_matrix_3x3_rgba_chunk(pixels, matrix);
        }
    }

    /// Apply per-channel linearly interpolated 1D shaper/tone LUTs across RGBA pixels in parallel, preserving alpha.
    ///
    /// # Arguments
    ///
    /// - `&mut [[f32; 4]]` - Mutable RGBA pixel slice transformed in place.
    /// - `&[f32]` - Red channel 1D lookup table (empty leaves channel unchanged; 1 entry sets constant).
    /// - `&[f32]` - Green channel 1D lookup table.
    /// - `&[f32]` - Blue channel 1D lookup table.
    /// - `f32` - Inclusive lower domain bound mapped to LUT index `0`.
    /// - `f32` - Inclusive upper domain bound mapped to LUT last index (must exceed `domain_min`).
    pub fn apply_tone_lut_1d_rgba_slice(
        pixels: &mut [[f32; 4]],
        lut_r: &[f32],
        lut_g: &[f32],
        lut_b: &[f32],
        domain_min: f32,
        domain_max: f32,
    ) {
        let valid_bounds: bool =
            domain_min.is_finite() && domain_max.is_finite() && domain_max > domain_min;
        if !valid_bounds || pixels.is_empty() {
            return;
        }
        let domain: (f64, f64) = (f64::from(domain_min), f64::from(domain_max));
        if pixels.len() >= COLOR_PAR_THRESHOLD {
            pixels
                .par_chunks_mut(COLOR_PAR_CHUNK)
                .for_each(|chunk: &mut [[f32; 4]]| {
                    apply_tone_lut_1d_rgba_chunk(chunk, lut_r, lut_g, lut_b, domain);
                });
        } else {
            apply_tone_lut_1d_rgba_chunk(pixels, lut_r, lut_g, lut_b, domain);
        }
    }

    /// Evaluate per-pixel CIEDE2000 distances across two linear RGBA slice chunks and return `(sum_de, max_de)`.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 4]]` - First linear RGBA slice chunk.
    /// - `&[[f32; 4]]` - Second linear RGBA slice chunk.
    /// - `&mut [f32]` - Output per-pixel CIEDE2000 slice chunk.
    ///
    /// # Returns
    ///
    /// - `(f64, f32)` - Chunk `(sum_de, max_de)` accumulators.
    pub(crate) fn delta_e_2000_rgba_chunk(
        px_a: &[[f32; 4]],
        px_b: &[[f32; 4]],
        out: &mut [f32],
    ) -> (f64, f32) {
        linear_rgba_delta_e_2000_chunk(px_a, px_b, out)
    }
}

/// Inherent implementation of [`ColorSample`].
impl ColorSample {
    /// Build a complete multi-space color readout from a linear RGBA32F pixel.
    ///
    /// # Arguments
    ///
    /// - `[f32; 4]` - Linear straight-alpha RGBA32F pixel.
    ///
    /// # Returns
    ///
    /// - `ColorSample` - Full multi-space telemetry readout.
    pub fn from_linear(linear_rgba: [f32; 4]) -> ColorSample {
        let srgb: [f32; 3] = [
            ColorMath::linear_to_srgb(linear_rgba[0]),
            ColorMath::linear_to_srgb(linear_rgba[1]),
            ColorMath::linear_to_srgb(linear_rgba[2]),
        ];
        let a8: u8 = (linear_rgba[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a16: u16 = (linear_rgba[3].clamp(0.0, 1.0) * 65535.0).round() as u16;
        let srgb8: [u8; 4] = [
            ColorMath::linear_to_srgb_u8(linear_rgba[0]),
            ColorMath::linear_to_srgb_u8(linear_rgba[1]),
            ColorMath::linear_to_srgb_u8(linear_rgba[2]),
            a8,
        ];
        let srgb16: [u16; 4] = [
            ColorMath::linear_to_srgb_u16(linear_rgba[0]),
            ColorMath::linear_to_srgb_u16(linear_rgba[1]),
            ColorMath::linear_to_srgb_u16(linear_rgba[2]),
            a16,
        ];
        let hex: String = format!("#{:02X}{:02X}{:02X}", srgb8[0], srgb8[1], srgb8[2]);
        let rgb: [f32; 3] = [linear_rgba[0], linear_rgba[1], linear_rgba[2]];
        let luminance: f32 = ColorMath::luminance(rgb);
        let ev_vs_gray: Option<f32> = if luminance > 0.0 && luminance.is_finite() {
            Some((luminance / MIDDLE_GRAY).log2())
        } else {
            None
        };
        ColorSample {
            linear_rgba,
            srgb8,
            srgb16,
            hex,
            hsl: ColorMath::rgb_to_hsl(srgb),
            hsv: ColorMath::rgb_to_hsv(srgb),
            lab: ColorMath::linear_to_lab(rgb),
            oklab: ColorMath::linear_to_oklab(rgb),
            cmyk: ColorMath::srgb_to_cmyk(srgb),
            luminance,
            ev_vs_gray,
        }
    }
}
