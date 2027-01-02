use super::*;

/// Inherent implementation of [`ResampleFilter`].
impl ResampleFilter {
    /// Return the machine-readable filter key.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Filter identifier.
    pub fn key(self) -> &'static str {
        match self {
            Self::Nearest => FILTER_NEAREST,
            Self::Bilinear => FILTER_BILINEAR,
            Self::Bicubic => FILTER_BICUBIC,
            Self::Lanczos3 => FILTER_LANCZOS3,
        }
    }

    /// Parse a resample filter from its case-insensitive key.
    ///
    /// # Arguments
    ///
    /// - `&str` - Filter key.
    ///
    /// # Returns
    ///
    /// - `Option<ResampleFilter>` - Matched filter kernel.
    pub fn from_key(name: &str) -> Option<ResampleFilter> {
        match name.trim().to_ascii_lowercase().as_str() {
            FILTER_NEAREST => Some(Self::Nearest),
            FILTER_BILINEAR => Some(Self::Bilinear),
            FILTER_BICUBIC => Some(Self::Bicubic),
            FILTER_LANCZOS3 => Some(Self::Lanczos3),
            _ => None,
        }
    }
}

/// Inherent implementation of [`Resampler`].
impl Resampler {
    /// Sample a linear straight-alpha image at continuous pixel coordinates using premultiplied alpha.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source straight-alpha image.
    /// - `f32` - Source X coordinate.
    /// - `f32` - Source Y coordinate.
    /// - `ResampleFilter` - Reconstruction kernel.
    /// - `bool` - Clamp out-of-bounds reads to the border when `true`, or return transparent black.
    ///
    /// # Returns
    ///
    /// - `[f32; 4]` - Interpolated straight-alpha RGBA pixel.
    pub fn sample(
        image: &Rgba32FImage,
        sx: f32,
        sy: f32,
        filter: ResampleFilter,
        clamp_edge: bool,
    ) -> [f32; 4] {
        sample_pixel(image, sx, sy, filter, clamp_edge)
    }

    /// Resize a linear straight-alpha image in parallel via separable premultiplied-alpha filtering.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source image.
    /// - `u32` - Target width.
    /// - `u32` - Target height.
    /// - `ResampleFilter` - Reconstruction kernel.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Resized straight-alpha image or validation error.
    pub fn resize(
        image: &Rgba32FImage,
        width: u32,
        height: u32,
        filter: ResampleFilter,
    ) -> Result<Rgba32FImage, String> {
        ImageMath::validate_rgba(image)?;
        if width == 0 || height == 0 {
            return Err(ERROR_ZERO_TARGET.to_owned());
        }
        if image.width() == width && image.height() == height {
            return Ok(image.clone());
        }
        let src_w: u32 = image.width();
        let src_h: u32 = image.height();
        let x_taps: Vec<(usize, Vec<f32>)> = axis_taps(src_w, width, filter);
        let y_taps: Vec<(usize, Vec<f32>)> = axis_taps(src_h, height, filter);
        let src_raw: &[f32] = image.as_raw();
        let src_stride: usize = src_w as usize * 4;
        let mid_stride: usize = width as usize * 4;
        let mut mid: Vec<f32> = vec![0.0; src_h as usize * mid_stride];
        mid.par_chunks_exact_mut(mid_stride).enumerate().for_each(
            |(y, dst_row): (usize, &mut [f32])| {
                let row_base: usize = y * src_stride;
                for (dx, (start, weights)) in x_taps.iter().enumerate() {
                    let mut pr: f32 = 0.0;
                    let mut pg: f32 = 0.0;
                    let mut pb: f32 = 0.0;
                    let mut pa: f32 = 0.0;
                    for (k, &wt) in weights.iter().enumerate() {
                        let idx: usize = row_base + (*start + k) * 4;
                        let a: f32 = src_raw[idx + 3].clamp(0.0, 1.0);
                        pr += src_raw[idx] * a * wt;
                        pg += src_raw[idx + 1] * a * wt;
                        pb += src_raw[idx + 2] * a * wt;
                        pa += a * wt;
                    }
                    let out_idx: usize = dx * 4;
                    dst_row[out_idx] = pr;
                    dst_row[out_idx + 1] = pg;
                    dst_row[out_idx + 2] = pb;
                    dst_row[out_idx + 3] = pa;
                }
            },
        );
        let mut out_raw: Vec<f32> = vec![0.0; height as usize * mid_stride];
        out_raw
            .par_chunks_exact_mut(mid_stride)
            .enumerate()
            .for_each(|(dy, dst_row): (usize, &mut [f32])| {
                let (start, weights): &(usize, Vec<f32>) = &y_taps[dy];
                for dx in 0..width as usize {
                    let mut pr: f32 = 0.0;
                    let mut pg: f32 = 0.0;
                    let mut pb: f32 = 0.0;
                    let mut pa: f32 = 0.0;
                    let mut min_rgb: [f32; 3] = [f32::INFINITY; 3];
                    let mut max_rgb: [f32; 3] = [f32::NEG_INFINITY; 3];
                    for (k, &wt) in weights.iter().enumerate() {
                        let idx: usize = (*start + k) * mid_stride + dx * 4;
                        let tap_a: f32 = mid[idx + 3];
                        if tap_a > ALPHA_EPSILON {
                            let inv_tap: f32 = 1.0 / tap_a;
                            min_rgb[0] = min_rgb[0].min(mid[idx] * inv_tap);
                            min_rgb[1] = min_rgb[1].min(mid[idx + 1] * inv_tap);
                            min_rgb[2] = min_rgb[2].min(mid[idx + 2] * inv_tap);
                            max_rgb[0] = max_rgb[0].max(mid[idx] * inv_tap);
                            max_rgb[1] = max_rgb[1].max(mid[idx + 1] * inv_tap);
                            max_rgb[2] = max_rgb[2].max(mid[idx + 2] * inv_tap);
                        }
                        pr += mid[idx] * wt;
                        pg += mid[idx + 1] * wt;
                        pb += mid[idx + 2] * wt;
                        pa += tap_a * wt;
                    }
                    let out_a: f32 = pa.clamp(0.0, 1.0);
                    let out_idx: usize = dx * 4;
                    if out_a > ALPHA_EPSILON && pa > ALPHA_EPSILON {
                        let inv: f32 = 1.0 / pa;
                        let mut r: f32 = pr * inv;
                        let mut g: f32 = pg * inv;
                        let mut b: f32 = pb * inv;
                        if filter == ResampleFilter::Lanczos3
                            && min_rgb[0].is_finite()
                            && max_rgb[0].is_finite()
                        {
                            r = r.clamp(min_rgb[0], max_rgb[0]);
                            g = g.clamp(min_rgb[1], max_rgb[1]);
                            b = b.clamp(min_rgb[2], max_rgb[2]);
                        }
                        dst_row[out_idx] = r;
                        dst_row[out_idx + 1] = g;
                        dst_row[out_idx + 2] = b;
                        dst_row[out_idx + 3] = out_a;
                    }
                }
            });
        Rgba32FImage::from_raw(width, height, out_raw).ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
    }

    /// Warp an image through a forward 3x3 projective homography matrix (`dst = H * src`).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source image.
    /// - `[[f64; 3]; 3]` - Forward 3x3 homography mapping source pixel coordinates to destination coordinates.
    /// - `u32` - Output canvas width.
    /// - `u32` - Output canvas height.
    /// - `ResampleFilter` - Reconstruction kernel.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Warped linear RGBA32F image or error when matrix is singular.
    pub fn warp_homography(
        image: &Rgba32FImage,
        forward: [[f64; 3]; 3],
        width: u32,
        height: u32,
        filter: ResampleFilter,
    ) -> Result<Rgba32FImage, String> {
        ImageMath::validate_rgba(image)?;
        if width == 0 || height == 0 {
            return Err(ERROR_ZERO_TARGET.to_owned());
        }
        let inv: [[f64; 3]; 3] =
            invert_mat3(forward).ok_or_else(|| ERROR_SINGULAR_MATRIX.to_owned())?;
        let stride: usize = width as usize * 4;
        let mut raw: Vec<f32> = vec![0.0; height as usize * stride];
        raw.par_chunks_exact_mut(stride)
            .enumerate()
            .for_each(|(dy, row): (usize, &mut [f32])| {
                let fy: f64 = dy as f64;
                for dx in 0..width as usize {
                    let fx: f64 = dx as f64;
                    let w: f64 = inv[2][0] * fx + inv[2][1] * fy + inv[2][2];
                    if w.abs() <= 1.0e-9 {
                        continue;
                    }
                    let num_x: f64 = inv[0][0] * fx + inv[0][1] * fy + inv[0][2];
                    let num_y: f64 = inv[1][0] * fx + inv[1][1] * fy + inv[1][2];
                    let sx_f64: f64 = num_x / w;
                    let sy_f64: f64 = num_y / w;
                    let dsx_dx: f64 = (inv[0][0] - sx_f64 * inv[2][0]) / w;
                    let dsx_dy: f64 = (inv[0][1] - sx_f64 * inv[2][1]) / w;
                    let dsy_dx: f64 = (inv[1][0] - sy_f64 * inv[2][0]) / w;
                    let dsy_dy: f64 = (inv[1][1] - sy_f64 * inv[2][1]) / w;
                    let scale_x: f32 = dsx_dx.hypot(dsx_dy).clamp(1.0, 8.0) as f32;
                    let scale_y: f32 = dsy_dx.hypot(dsy_dy).clamp(1.0, 8.0) as f32;
                    let px: [f32; 4] = sample_pixel_scaled(
                        image,
                        sx_f64 as f32,
                        sy_f64 as f32,
                        (scale_x, scale_y),
                        filter,
                        false,
                    );
                    let base: usize = dx * 4;
                    row[base..base + 4].copy_from_slice(&px);
                }
            });
        Rgba32FImage::from_raw(width, height, raw).ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
    }

    /// Build a centered forward 3x3 affine matrix for Free Transform (translate, scale, rotate, skew).
    ///
    /// # Arguments
    ///
    /// - `(f64, f64)` - Pivot center `(cx, cy)` in pixels.
    /// - `(f64, f64)` - Translation `(tx, ty)` in pixels.
    /// - `(f64, f64)` - Scale `(sx, sy)` factors.
    /// - `f64` - Clockwise rotation angle in degrees.
    /// - `(f64, f64)` - Horizontal and vertical skew angles in degrees.
    ///
    /// # Returns
    ///
    /// - `[[f64; 3]; 3]` - Forward 3x3 homography matrix.
    pub fn affine_matrix(
        pivot: (f64, f64),
        translate: (f64, f64),
        scale: (f64, f64),
        rotate_deg: f64,
        skew_deg: (f64, f64),
    ) -> [[f64; 3]; 3] {
        let rad: f64 = rotate_deg.to_radians();
        let (sin_r, cos_r): (f64, f64) = rad.sin_cos();
        let tan_x: f64 = skew_deg.0.clamp(-80.0, 80.0).to_radians().tan();
        let tan_y: f64 = skew_deg.1.clamp(-80.0, 80.0).to_radians().tan();
        let a: f64 = (cos_r - sin_r * tan_y) * scale.0;
        let b: f64 = (cos_r * tan_x - sin_r) * scale.1;
        let c: f64 = (sin_r + cos_r * tan_y) * scale.0;
        let d: f64 = (sin_r * tan_x + cos_r) * scale.1;
        let tx: f64 = pivot.0 + translate.0 - (a * pivot.0 + b * pivot.1);
        let ty: f64 = pivot.1 + translate.1 - (c * pivot.0 + d * pivot.1);
        [[a, b, tx], [c, d, ty], [0.0, 0.0, 1.0]]
    }
}
