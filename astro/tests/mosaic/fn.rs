use super::*;

fn render_mosaic_panel(
    stars: &[(f32, f32, f32)],
    dims: (u32, u32),
    origin: (f32, f32),
    rotation: f32,
    bg_offset: f32,
    bg_slope_x: f32,
) -> Rgba32FImage {
    let (panel_w, panel_h): (u32, u32) = dims;
    let (origin_x, origin_y): (f32, f32) = origin;
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(panel_w, panel_h, |x: u32, y: u32| {
        let bg: f32 = 0.04 + bg_offset + bg_slope_x * (x as f32 / panel_w as f32);
        let ripple: f32 = (((x * 17 + y * 31) % 5) as f32 - 2.0) * 0.0002;
        Rgba([bg + ripple, bg + ripple, bg + ripple, 1.0])
    });
    let cx: f32 = panel_w as f32 * 0.5;
    let cy: f32 = panel_h as f32 * 0.5;
    let (sin, cos): (f32, f32) = (-rotation).sin_cos();
    for &(sx, sy, amp) in stars {
        let gx: f32 = sx - (origin_x + cx);
        let gy: f32 = sy - (origin_y + cy);
        let lx: f32 = cx + cos * gx - sin * gy;
        let ly: f32 = cy + sin * gx + cos * gy;
        if lx < -6.0 || ly < -6.0 || lx > panel_w as f32 + 6.0 || ly > panel_h as f32 + 6.0 {
            continue;
        }
        for py in (ly as i32 - 5).max(0)..=(ly as i32 + 5).min(panel_h as i32 - 1) {
            for px in (lx as i32 - 5).max(0)..=(lx as i32 + 5).min(panel_w as i32 - 1) {
                let d2: f32 = (px as f32 + 0.5 - lx).powi(2) + (py as f32 + 0.5 - ly).powi(2);
                let v: f32 = (-d2 / 2.6).exp() * amp;
                let p: &mut Rgba<f32> = img.get_pixel_mut(px as u32, py as u32);
                p.0[0] += v;
                p.0[1] += v * 0.95;
                p.0[2] += v * 0.9;
            }
        }
    }
    img
}

fn generate_sky_catalog(width: f32, height: f32, count: usize) -> Vec<(f32, f32, f32)> {
    let mut stars: Vec<(f32, f32, f32)> = Vec::with_capacity(count);
    let mut state: u64 = 0x517c_c1b7_2722_0a95;
    for i in 0..count {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let ux: f32 = ((state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / 16_777_216.0;
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let uy: f32 = ((state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / 16_777_216.0;
        let x: f32 = 12.0 + ux * (width - 24.0);
        let y: f32 = 12.0 + uy * (height - 24.0);
        let amp: f32 = 0.55 + 1.1 * ((i * 29 % 100) as f32 / 100.0);
        stars.push((x, y, amp));
    }
    stars
}

#[test]
fn stitch_mosaic_aligns_overlapping_rotated_panels_and_feathers_gradients() {
    let catalog: Vec<(f32, f32, f32)> = generate_sky_catalog(260.0, 140.0, 75);
    let left: Rgba32FImage = render_mosaic_panel(&catalog, (160, 140), (0.0, 0.0), 0.0, 0.0, 0.0);
    let right: Rgba32FImage =
        render_mosaic_panel(&catalog, (160, 140), (100.0, 4.0), 0.04, 0.07, 0.03);
    let mut opts: MosaicOptions = MosaicOptions::default();
    opts.set_feather_px(32.0)
        .set_match_background(true)
        .set_min_star_matches(4);
    let stitched: Rgba32FImage = Astro::stitch_mosaic(&[&left, &right], &opts).unwrap();
    assert!(
        stitched.width() >= 250 && stitched.width() <= 275,
        "unexpected mosaic width: {}",
        stitched.width()
    );
    assert!(
        stitched.height() >= 140 && stitched.height() <= 165,
        "unexpected mosaic height: {}",
        stitched.height()
    );
    let is_sky = |x: u32, y: u32| -> bool {
        let fx: f32 = x as f32 + 0.5;
        let fy: f32 = y as f32 + 0.5;
        catalog
            .iter()
            .all(|&(sx, sy, _): &(f32, f32, f32)| (fx - sx).hypot(fy - sy) > 7.5)
    };
    let mut seam_jump: f32 = 0.0;
    let mut max_bg_err: f32 = 0.0;
    for y in 20..(stitched.height() - 20) {
        for x in 10..(stitched.width() - 12) {
            if is_sky(x, y) && is_sky(x + 1, y) {
                let a: [f32; 4] = stitched.get_pixel(x, y).0;
                let b: [f32; 4] = stitched.get_pixel(x + 1, y).0;
                if a[3] > 0.99 && b[3] > 0.99 {
                    seam_jump = seam_jump.max((a[0] - b[0]).abs());
                    max_bg_err = max_bg_err.max((a[0] - 0.04).abs());
                }
            }
        }
    }
    assert!(seam_jump < 0.005, "visible seam step: {seam_jump}");
    assert!(
        max_bg_err < 0.015,
        "panel gradient/offset mismatch remained: {max_bg_err}"
    );
    let report: StarFieldReport = Astro::measure_stars(&stitched, 5.0).unwrap();
    assert!(
        report.get_count() >= 15,
        "mosaic lost stars: {}",
        report.get_count()
    );
    assert!(
        report.get_median_eccentricity() < 0.45,
        "misaligned doubled stars in mosaic: median_ecc={}",
        report.get_median_eccentricity()
    );
}

#[test]
fn stitch_mosaic_handles_four_panel_grid_and_rejects_disconnected_panel() {
    let catalog: Vec<(f32, f32, f32)> = generate_sky_catalog(240.0, 240.0, 120);
    let p00: Rgba32FImage = render_mosaic_panel(&catalog, (150, 150), (0.0, 0.0), 0.0, 0.0, 0.0);
    let p10: Rgba32FImage = render_mosaic_panel(&catalog, (150, 150), (90.0, 0.0), 0.0, 0.03, 0.0);
    let p01: Rgba32FImage = render_mosaic_panel(&catalog, (150, 150), (0.0, 90.0), 0.0, -0.01, 0.0);
    let p11: Rgba32FImage = render_mosaic_panel(&catalog, (150, 150), (90.0, 90.0), 0.0, 0.05, 0.0);
    let opts: MosaicOptions = MosaicOptions::default();
    let grid: Rgba32FImage = Astro::stitch_mosaic(&[&p00, &p10, &p01, &p11], &opts).unwrap();
    assert!(
        grid.width() >= 234 && grid.width() <= 246 && grid.height() >= 234 && grid.height() <= 246,
        "unexpected 2x2 mosaic dims: {:?}",
        grid.dimensions()
    );
    let single: Rgba32FImage = Astro::stitch_mosaic(&[&p00], &opts).unwrap();
    assert_eq!(single.dimensions(), p00.dimensions());
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(150, 150, Rgba([0.05, 0.05, 0.05, 1.0]));
    assert!(Astro::stitch_mosaic(&[&p00, &blank], &opts).is_err());
    assert!(Astro::stitch_mosaic(&[], &opts).is_err());
}
