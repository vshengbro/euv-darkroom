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
        let mut out: Rgba32FImage = image.clone();
        out.as_mut()
            .par_chunks_exact_mut(4)
            .for_each(|px: &mut [f32]| {
                let srgb: [f32; 3] = self.to_linear_srgb([px[0], px[1], px[2]]);
                let converted: [f32; 3] = target.from_linear_srgb(srgb);
                px[0] = converted[0];
                px[1] = converted[1];
                px[2] = converted[2];
            });
        out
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
        let clamped: f32 = value.clamp(0.0, 1.0);
        if clamped <= 0.04045 {
            clamped / 12.92
        } else {
            ((clamped + 0.055) / 1.055).powf(2.4)
        }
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
        let clamped: f32 = value.clamp(0.0, 1.0);
        if clamped <= 0.003_130_8 {
            clamped * 12.92
        } else {
            1.055 * clamped.powf(1.0 / 2.4) - 0.055
        }
    }

    /// Quantize a linear channel to 8-bit sRGB `[0, 255]`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear RGB channel.
    ///
    /// # Returns
    ///
    /// - `u8` - Display sRGB byte.
    pub fn linear_to_srgb_u8(value: f32) -> u8 {
        (Self::linear_to_srgb(value) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    }

    /// Quantize a linear channel to 16-bit sRGB `[0, 65535]`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear RGB channel.
    ///
    /// # Returns
    ///
    /// - `u16` - Display 16-bit sRGB sample.
    pub fn linear_to_srgb_u16(value: f32) -> u16 {
        (Self::linear_to_srgb(value) * 65535.0)
            .round()
            .clamp(0.0, 65535.0) as u16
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
        let l: f32 = 0.412_221_46 * rgb[0] + 0.536_332_55 * rgb[1] + 0.051_445_995 * rgb[2];
        let m: f32 = 0.211_903_5 * rgb[0] + 0.680_699_5 * rgb[1] + 0.107_396_96 * rgb[2];
        let s: f32 = 0.088_302_46 * rgb[0] + 0.281_718_84 * rgb[1] + 0.629_978_7 * rgb[2];
        let l_: f32 = l.cbrt();
        let m_: f32 = m.cbrt();
        let s_: f32 = s.cbrt();
        [
            0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
            1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
            0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
        ]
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
        let l_: f32 = lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2];
        let m_: f32 = lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2];
        let s_: f32 = lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2];
        let l: f32 = l_ * l_ * l_;
        let m: f32 = m_ * m_ * m_;
        let s: f32 = s_ * s_ * s_;
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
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
