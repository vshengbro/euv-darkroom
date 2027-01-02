use super::*;

#[test]
fn neutral_wavelets_are_identity() {
    let mut image: Rgba32FImage = Rgba32FImage::new(40, 32);
    for y in 0..32 {
        for x in 0..40 {
            let value: f32 = 0.1 + 0.001 * (x as f32 * 0.7).sin() + 0.2 * (y as f32 * 0.3).cos();
            image.put_pixel(x, y, image::Rgba([value, value * 2.0, value * 0.5, 0.7]));
        }
    }
    let output: Rgba32FImage = Astro::wavelets(&image, [0.0; 6], 0.0);
    for (a, b) in output.pixels().zip(image.pixels()) {
        for channel in 0..4 {
            assert!((a.0[channel] - b.0[channel]).abs() < 2.0e-5);
        }
    }
}

#[test]
fn wavelets_preserve_alpha_exactly() {
    let mut image: Rgba32FImage = Rgba32FImage::new(17, 13);
    for y in 0..13 {
        for x in 0..17 {
            let value: f32 = 0.1 + 0.001 * x as f32 + 0.002 * y as f32;
            let alpha: f32 = 0.37 + 0.001 * x as f32 + 0.003 * y as f32;
            image.put_pixel(x, y, image::Rgba([value, value * 2.0, value * 0.5, alpha]));
        }
    }
    let gains: [f32; 6] = [0.33, -0.2, 0.1, 0.4, -0.3, 0.2];
    let output: Rgba32FImage = Astro::wavelets(&image, gains, 0.002);
    for (actual, source) in output.pixels().zip(image.pixels()) {
        assert_eq!(actual.0[3].to_bits(), source.0[3].to_bits());
    }
}

#[test]
fn wavelets_preserve_constant_hdr_colors_at_tiny_dimensions() {
    let gains: [f32; 6] = [0.5; 6];
    for (width, height) in [(0, 0), (1, 1), (1, 2), (2, 1), (2, 2), (3, 5)] {
        let image: Rgba32FImage =
            Rgba32FImage::from_pixel(width, height, image::Rgba([2.5, 4.0, 0.75, 0.625]));
        for denoise in [0.0, 1.0] {
            let output: Rgba32FImage = Astro::wavelets(&image, gains, denoise);
            assert_eq!(output.dimensions(), image.dimensions());
            for (actual, source) in output.pixels().zip(image.pixels()) {
                for channel in 0..3 {
                    assert!((actual.0[channel] - source.0[channel]).abs() < 1.0e-6);
                }
                assert_eq!(actual.0[3].to_bits(), source.0[3].to_bits());
            }
        }
    }
}

#[test]
fn wavelet_denoising_reduces_impulse_noise() {
    let mut image: Rgba32FImage =
        Rgba32FImage::from_pixel(48, 48, image::Rgba([0.2, 0.2, 0.2, 1.0]));
    image.put_pixel(24, 24, image::Rgba([2.0, 2.0, 2.0, 1.0]));
    let output: Rgba32FImage = Astro::wavelets(&image, [0.0; 6], 1.0);
    assert!(
        output.get_pixel(24, 24).0[0] < image.get_pixel(24, 24).0[0] * 0.5,
        "denoised impulse {}",
        output.get_pixel(24, 24).0[0]
    );
    assert!(
        (output.get_pixel(12, 12).0[0] - 0.2).abs() < 0.002,
        "background {}",
        output.get_pixel(12, 12).0[0]
    );
}

#[test]
fn wavelet_impulse_next_to_step_edge_replaces_with_exact_median() {
    let mut image: Rgba32FImage = Rgba32FImage::from_fn(16, 16, |_: u32, y: u32| {
        let v: f32 = if y < 8 { 1.0 } else { 0.0 };
        image::Rgba([v, v, v, 1.0])
    });
    image.put_pixel(8, 8, image::Rgba([10.0, 10.0, 10.0, 1.0]));
    let output: Rgba32FImage = Astro::wavelets(&image, [0.0; 6], 1.0e-4);
    let actual: f32 = output.get_pixel(8, 8).0[0];
    assert!(
        actual < 0.1,
        "impulse next to step edge replaced with {actual} instead of exact median 0.0"
    );
}
