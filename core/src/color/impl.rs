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
