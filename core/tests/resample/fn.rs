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
