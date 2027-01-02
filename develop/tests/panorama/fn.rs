use super::*;

fn synthetic_pano_canvas(w: u32, h: u32) -> Rgba32FImage {
    let mut canvas: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        let fy: f32 = y as f32;
        for x in 0..w {
            let fx: f32 = x as f32;
            let sky: f32 = 0.22 + 0.14 * (1.0 - fy / h as f32);
            let ridge: f32 = h as f32 * 0.55 + 16.0 * (fx * 0.055).sin() + 9.0 * (fx * 0.13).cos();
            let is_ground: bool = fy > ridge;
            let mut r: f32 = if is_ground { 0.18 } else { sky * 0.7 };
            let mut g: f32 = if is_ground { 0.26 } else { sky * 0.9 };
            let mut b: f32 = if is_ground { 0.14 } else { sky * 1.25 };
            let cell_x: i32 = (x / 18) as i32;
            let cell_y: i32 = (y / 18) as i32;
            let lx: i32 = (x % 18) as i32 - 9;
            let ly: i32 = (y % 18) as i32 - 9;
            let hash: u32 = ((cell_x as u32).wrapping_mul(73_856_093))
                ^ ((cell_y as u32).wrapping_mul(19_349_663));
            let ox: i32 = (hash % 5) as i32 - 2;
            let oy: i32 = ((hash >> 3) % 5) as i32 - 2;
            let dist2: i32 = (lx - ox) * (lx - ox) + (ly - oy) * (ly - oy);
            if dist2 <= 9 {
                let sign: f32 = if (hash & 1) == 0 { 0.35 } else { -0.10 };
                r = (r + sign).max(0.02);
                g = (g + sign * 0.85).max(0.02);
                b = (b + sign * 0.65).max(0.02);
            }
            canvas.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    canvas
}

fn crop_scaled(
    src: &Rgba32FImage,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    exposure_gain: f32,
) -> Rgba32FImage {
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p: [f32; 4] = src.get_pixel(x0 + x, y0 + y).0;
            out.put_pixel(
                x,
                y,
                Rgba([
                    p[0] * exposure_gain,
                    p[1] * exposure_gain,
                    p[2] * exposure_gain,
                    p[3],
                ]),
            );
        }
    }
    out
}

#[test]
fn stitch_panorama_planar_homography_aligns_shifted_and_rotated_frames() {
    let full: Rgba32FImage = synthetic_pano_canvas(240, 120);
    let left: Rgba32FImage = crop_scaled(&full, 0, 10, 130, 100, 1.0);
    let right: Rgba32FImage = crop_scaled(&full, 70, 14, 130, 100, 1.0);
    let mut opts: PanoramaOptions = PanoramaOptions::default();
    opts.set_projection(PanoramaProjection::Planar)
        .set_blend_mode(PanoramaBlendMode::MultiBand)
        .set_blend_bands(4);
    let stitched: Rgba32FImage = Develop::stitch_panorama(&[&left, &right], &opts).unwrap();
    assert!(stitched.as_raw().iter().all(|v: &f32| v.is_finite()));
    assert!(
        stitched.width() >= 185 && stitched.width() <= 215,
        "unexpected planar stitched width: {}",
        stitched.width()
    );
    assert!(stitched.height() >= 98 && stitched.height() <= 116);
    let mut diff_sum: f32 = 0.0;
    let mut samples: u32 = 0;
    for y in 18..86 {
        for x in 10..185 {
            let sp: [f32; 4] = stitched.get_pixel(x, y).0;
            let gp: [f32; 4] = full.get_pixel(x, y + 10).0;
            if sp[3] > 0.9 {
                diff_sum += (sp[0] - gp[0]).abs() + (sp[1] - gp[1]).abs() + (sp[2] - gp[2]).abs();
                samples += 3;
            }
        }
    }
    assert!(samples > 10_000);
    let mae: f32 = diff_sum / samples as f32;
    assert!(mae < 0.06, "planar stitch MAE too high: {mae}");
}

#[test]
fn stitch_panorama_cylindrical_blends_three_frames_with_exposure_compensation() {
    let full: Rgba32FImage = synthetic_pano_canvas(300, 110);
    let f0: Rgba32FImage = crop_scaled(&full, 0, 5, 130, 100, 0.82);
    let f1: Rgba32FImage = crop_scaled(&full, 75, 5, 130, 100, 1.0);
    let f2: Rgba32FImage = crop_scaled(&full, 150, 5, 130, 100, 1.22);
    let mut opts: PanoramaOptions = PanoramaOptions::default();
    opts.set_projection(PanoramaProjection::Cylindrical)
        .set_blend_mode(PanoramaBlendMode::MultiBand)
        .set_focal_length_px(420.0)
        .set_exposure_compensate(true);
    let stitched: Rgba32FImage = Develop::stitch_panorama(&[&f0, &f1, &f2], &opts).unwrap();
    assert!(stitched.as_raw().iter().all(|v: &f32| v.is_finite()));
    assert!(
        stitched.width() >= 245 && stitched.width() <= 300,
        "unexpected cylindrical width: {}",
        stitched.width()
    );
    let left_luma: f32 = stitched.get_pixel(35, 30).0[1];
    let mid_luma: f32 = stitched.get_pixel(stitched.width() / 2, 30).0[1];
    let right_luma: f32 = stitched.get_pixel(stitched.width() - 35, 30).0[1];
    assert!(
        (left_luma - mid_luma).abs() < 0.12 && (right_luma - mid_luma).abs() < 0.12,
        "exposure compensation failed: left={left_luma} mid={mid_luma} right={right_luma}"
    );
}

#[test]
fn stitch_panorama_feather_and_multiband_reject_invalid_and_uncorrelated_inputs() {
    let full: Rgba32FImage = synthetic_pano_canvas(200, 96);
    let f0: Rgba32FImage = crop_scaled(&full, 0, 0, 120, 96, 1.0);
    let f1: Rgba32FImage = crop_scaled(&full, 60, 0, 120, 96, 1.0);
    let mut opts: PanoramaOptions = PanoramaOptions::default();
    opts.set_projection(PanoramaProjection::Spherical)
        .set_blend_mode(PanoramaBlendMode::Feather)
        .set_focal_length_px(360.0);
    let sph: Rgba32FImage = Develop::stitch_panorama(&[&f0, &f1], &opts).unwrap();
    assert!(sph.width() >= 150);
    assert!(Develop::stitch_panorama(&[&f0], &opts).is_err());
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert!(Develop::stitch_panorama(&[&empty, &f0], &opts).is_err());
    let mut noise_a: Rgba32FImage = Rgba32FImage::new(64, 64);
    let mut noise_b: Rgba32FImage = Rgba32FImage::new(64, 64);
    let mut s1: u64 = 0x1111_2222_3333_4444;
    let mut s2: u64 = 0x9999_8888_7777_6666;
    for y in 0..64 {
        for x in 0..64 {
            s1 = s1.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            s2 = s2.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(3);
            let va: f32 = ((s1 >> 40) as f32) / 16_777_216.0;
            let vb: f32 = ((s2 >> 40) as f32) / 16_777_216.0;
            noise_a.put_pixel(x, y, Rgba([va, va, va, 1.0]));
            noise_b.put_pixel(x, y, Rgba([vb, vb, vb, 1.0]));
        }
    }
    assert!(Develop::stitch_panorama(&[&noise_a, &noise_b], &opts).is_err());
}

#[test]
fn stitch_panorama_rejects_degenerate_one_pixel_frames_without_panicking() {
    let px1: Rgba32FImage = solid(1, 1, [0.4, 0.4, 0.4], 1.0);
    let col1: Rgba32FImage = solid(1, 32, [0.4, 0.4, 0.4], 1.0);
    let row1: Rgba32FImage = solid(32, 1, [0.4, 0.4, 0.4], 1.0);
    for proj in [
        PanoramaProjection::Planar,
        PanoramaProjection::Cylindrical,
        PanoramaProjection::Spherical,
    ] {
        let mut opts: PanoramaOptions = PanoramaOptions::default();
        opts.set_projection(proj);
        assert!(Develop::stitch_panorama(&[&px1, &px1], &opts).is_err());
        assert!(Develop::stitch_panorama(&[&col1, &col1], &opts).is_err());
        assert!(Develop::stitch_panorama(&[&row1, &row1], &opts).is_err());
    }
}
