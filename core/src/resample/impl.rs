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
        let all_opaque: bool = ImageMath::validate_rgba_opaque(image)?;
        if width == 0 || height == 0 {
            return Err(ERROR_ZERO_TARGET.to_owned());
        }
        if image.width() == width && image.height() == height {
            return Ok(image.clone());
        }
        if filter == ResampleFilter::Nearest {
            resize_nearest_fast(image, width, height)
        } else {
            resize_separable_fast(image, width, height, filter, all_opaque)
        }
    }

    /// Warp an image through a forward 3x3 affine matrix (`dst = A * src`) with tiled parallel stepping.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source image.
    /// - `[[f64; 3]; 3]` - Forward 3x3 affine transform matrix (bottom row `[0, 0, s]`).
    /// - `u32` - Output canvas width.
    /// - `u32` - Output canvas height.
    /// - `ResampleFilter` - Reconstruction kernel.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Warped linear RGBA32F image or error when matrix is non-affine or singular.
    pub fn warp_affine(
        image: &Rgba32FImage,
        forward: [[f64; 3]; 3],
        width: u32,
        height: u32,
        filter: ResampleFilter,
    ) -> Result<Rgba32FImage, String> {
        let all_opaque: bool = ImageMath::validate_rgba_opaque(image)?;
        if width == 0 || height == 0 {
            return Err(ERROR_ZERO_TARGET.to_owned());
        }
        let inv: [f64; 6] =
            invert_affine_mat3(forward).ok_or_else(|| ERROR_SINGULAR_MATRIX.to_owned())?;
        warp_affine_with_inverse(image, inv, width, height, filter, all_opaque)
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
        let all_opaque: bool = ImageMath::validate_rgba_opaque(image)?;
        if width == 0 || height == 0 {
            return Err(ERROR_ZERO_TARGET.to_owned());
        }
        let inv: [[f64; 3]; 3] =
            invert_mat3(forward).ok_or_else(|| ERROR_SINGULAR_MATRIX.to_owned())?;
        warp_homography_with_inverse(image, inv, width, height, filter, all_opaque)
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

    /// Downscale an RGBA32F image by 2x along each dimension via an exact premultiplied-alpha 2x2 mipmap pass.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source linear straight-alpha image.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Half-resolution `(width / 2).max(1) x (height / 2).max(1)` mipmap or validation error.
    pub fn downscale_half_rgba(image: &Rgba32FImage) -> Result<Rgba32FImage, String> {
        downscale_half_rgba_inner(image)
    }

    /// Warp an image through a regular displacement-vector mesh grid using parallel bilinear/Catmull-Rom interpolation.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source linear straight-alpha image.
    /// - `&[[f32; 2]]` - Row-major finite `[dx, dy]` displacement vectors (`len == grid_cols * grid_rows`).
    /// - `usize` - Mesh grid column count (`>= 2`).
    /// - `usize` - Mesh grid row count (`>= 2`).
    /// - `ResampleFilter` - Reconstruction filter kernel.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Warped linear RGBA32F image or validation error.
    pub fn warp_mesh_grid(
        image: &Rgba32FImage,
        displacements: &[[f32; 2]],
        grid_cols: usize,
        grid_rows: usize,
        filter: ResampleFilter,
    ) -> Result<Rgba32FImage, String> {
        let all_opaque: bool = ImageMath::validate_rgba_opaque(image)?;
        warp_mesh_grid_inner(
            image,
            displacements,
            grid_cols,
            grid_rows,
            filter,
            all_opaque,
        )
    }
}
