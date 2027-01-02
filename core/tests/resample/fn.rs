use super::*;

#[test]
fn premultiplied_resize_avoids_dark_fringes_near_transparent_pixels() {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.0, 0.0, 0.0, 0.0]));
    for y in 0..8 {
        for x in 0..4 {
            image.put_pixel(x, y, Rgba([1.0, 0.5, 0.25, 1.0]));
        }
    }
    let resized: Rgba32FImage = Resampler::resize(&image, 4, 4, ResampleFilter::Bilinear).unwrap();
    for px in resized.pixels() {
        if px[3] > 1.0e-4 {
            assert!((px[0] - 1.0).abs() < 1.0e-4);
            assert!((px[1] - 0.5).abs() < 1.0e-4);
            assert!((px[2] - 0.25).abs() < 1.0e-4);
        }
    }
}

#[test]
fn affine_homography_rotates_and_translates_cleanly() {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.0, 0.0, 0.0, 1.0]));
    image.put_pixel(10, 8, Rgba([1.0, 0.0, 0.0, 1.0]));
    let mat: [[f64; 3]; 3] =
        Resampler::affine_matrix((8.0, 8.0), (0.0, 0.0), (1.0, 1.0), 90.0, (0.0, 0.0));
    let warped: Rgba32FImage =
        Resampler::warp_homography(&image, mat, 16, 16, ResampleFilter::Nearest).unwrap();
    let hit: [f32; 4] = warped.get_pixel(8, 10).0;
    assert!((hit[0] - 1.0).abs() < 1.0e-5);
}

#[test]
fn lanczos3_avoids_alpha_ringing_blowup_and_homography_prefilters_minification() {
    let mut edge: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.0, 0.0, 0.0, 0.0]));
    for y in 0..16 {
        for x in 0..8 {
            edge.put_pixel(x, y, Rgba([1.0, 0.5, 0.25, 1.0]));
        }
    }
    let sampled: Rgba32FImage = Resampler::resize(&edge, 24, 24, ResampleFilter::Lanczos3).unwrap();
    for px in sampled.pixels() {
        if px[3] > 0.0 {
            assert!(px[0].is_finite() && px[0] >= -0.05 && px[0] <= 1.05);
            assert!(px[1].is_finite() && px[1] >= -0.05 && px[1] <= 0.55);
            assert!(px[2].is_finite() && px[2] >= -0.05 && px[2] <= 0.30);
        }
    }
    let s: [f32; 4] = Resampler::sample(&edge, 8.6, 8.0, ResampleFilter::Lanczos3, false);
    assert!(
        s.iter()
            .all(|v: &f32| v.is_finite() && *v >= -0.05 && *v <= 1.05)
    );
    let mut checker: Rgba32FImage = Rgba32FImage::new(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            let v: f32 = if (x + y) % 2 == 0 { 1.0 } else { 0.0 };
            checker.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let scale_down: [[f64; 3]; 3] = [[0.25, 0.0, 0.0], [0.0, 0.25, 0.0], [0.0, 0.0, 1.0]];
    let warped: Rgba32FImage =
        Resampler::warp_homography(&checker, scale_down, 8, 8, ResampleFilter::Bilinear).unwrap();
    for y in 2..6 {
        for x in 2..6 {
            let v: f32 = warped.get_pixel(x, y).0[0];
            assert!((v - 0.5).abs() < 0.12, "checker alias at ({x},{y}): {v}");
        }
    }
}
