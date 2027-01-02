use super::*;

fn paint_star_field(sigma_fn: fn(f32, f32) -> f32) -> Rgba32FImage {
    let w: u32 = 240;
    let h: u32 = 240;
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let n: f32 = (((x * 37 + y * 59) % 9) as f32 - 4.0) * 0.0002;
        Rgba([0.02 + n, 0.02 + n, 0.02 + n, 1.0])
    });
    for gy in 0..3 {
        for gx in 0..3 {
            let bx: f32 = gx as f32 * 80.0;
            let by: f32 = gy as f32 * 80.0;
            for &(ox, oy) in &[
                (22.5_f32, 24.5_f32),
                (56.5, 28.5),
                (26.5, 56.5),
                (54.5, 54.5),
            ] {
                let cx: f32 = bx + ox;
                let cy: f32 = by + oy;
                let sig: f32 = sigma_fn(cx / w as f32, cy / h as f32);
                let denom: f32 = 2.0 * sig * sig;
                let rad: i32 = (sig * 4.0).ceil() as i32;
                for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
                    for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
                        let d2: f32 = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
                        let v: f32 = (-d2 / denom).exp() * 0.9;
                        let p: &mut Rgba<f32> = img.get_pixel_mut(x as u32, y as u32);
                        p.0[0] += v;
                        p.0[1] += v;
                        p.0[2] += v;
                    }
                }
            }
        }
    }
    img
}

#[test]
fn analyze_star_tilt_distinguishes_flat_field_tilt_and_curvature() {
    let flat_img: Rgba32FImage = paint_star_field(|_: f32, _: f32| 1.35);
    let flat_rep: StarTiltReport = Astro::analyze_star_tilt(&flat_img, 4.0).unwrap();
    assert!(flat_rep.get_total_stars() >= 27);
    assert!(
        flat_rep
            .get_zones()
            .iter()
            .all(|z: &TiltZoneMetric| z.get_count() >= 3),
        "all 9 zones should be populated: {:?}",
        flat_rep.get_zones()
    );
    assert!(
        flat_rep.get_tilt_percent() < 8.0,
        "flat field reported tilt={}%",
        flat_rep.get_tilt_percent()
    );
    assert!(
        flat_rep.get_field_curvature_percent().abs() < 8.0,
        "flat field reported curvature={}%",
        flat_rep.get_field_curvature_percent()
    );
    let tilted_img: Rgba32FImage = paint_star_field(|nx: f32, _: f32| 1.05 + 1.25 * nx);
    let tilt_rep: StarTiltReport = Astro::analyze_star_tilt(&tilted_img, 4.0).unwrap();
    assert!(
        tilt_rep.get_tilt_percent() > 28.0,
        "horizontal tilt missed: {}%",
        tilt_rep.get_tilt_percent()
    );
    assert!(
        tilt_rep.get_tilt_x_hfr() > 0.35,
        "tilt_x_hfr too small: {}",
        tilt_rep.get_tilt_x_hfr()
    );
    assert!(
        tilt_rep.get_tilt_y_hfr().abs() < 0.2,
        "spurious vertical tilt: {}",
        tilt_rep.get_tilt_y_hfr()
    );
    let curved_img: Rgba32FImage = paint_star_field(|nx: f32, ny: f32| {
        let r: f32 = (nx - 0.5).hypot(ny - 0.5);
        1.05 + 2.1 * r * r
    });
    let curv_rep: StarTiltReport = Astro::analyze_star_tilt(&curved_img, 4.0).unwrap();
    assert!(
        curv_rep.get_field_curvature_percent() > 25.0,
        "field curvature missed: {}%",
        curv_rep.get_field_curvature_percent()
    );
    assert!(
        curv_rep.get_tilt_percent() < 12.0,
        "symmetric curvature misreported as tilt: {}%",
        curv_rep.get_tilt_percent()
    );
    assert!(
        curv_rep.get_corner_mean_fwhm() > curv_rep.get_center_fwhm() * 1.25,
        "corners should be softer than center"
    );
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert!(Astro::analyze_star_tilt(&empty, 4.0).is_err());
}
