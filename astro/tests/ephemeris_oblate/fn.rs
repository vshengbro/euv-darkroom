use super::*;

fn add_gauss(img: &mut Rgba32FImage, cx: f32, cy: f32, sigma: f32, rgb: [f32; 3]) {
    let (w, h): (u32, u32) = img.dimensions();
    let rad: i32 = (sigma * 4.5).ceil() as i32;
    let denom: f32 = 2.0 * sigma * sigma;
    for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
        for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
            let d2: f32 = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
            let k: f32 = (-d2 / denom).exp();
            let p: &mut Rgba<f32> = img.get_pixel_mut(x as u32, y as u32);
            p.0[0] += rgb[0] * k;
            p.0[1] += rgb[1] * k;
            p.0[2] += rgb[2] * k;
        }
    }
}

#[test]
fn stack_comet_ephemeris_eliminates_star_trails_and_places_comet_at_mid_epoch() {
    let timestamps: Vec<f32> = vec![0.0, 12.0, 30.0, 48.0];
    let rate_x: f32 = 0.5;
    let rate_y: f32 = 0.25;
    let mid_epoch: f32 = 24.0;
    let mut owned: Vec<Rgba32FImage> = Vec::new();
    for &t in &timestamps {
        let mut frame: Rgba32FImage =
            Rgba32FImage::from_pixel(128, 128, Rgba([0.02, 0.02, 0.02, 1.0]));
        add_gauss(&mut frame, 26.5, 28.5, 1.4, [1.4, 1.3, 1.2]);
        add_gauss(&mut frame, 96.5, 32.5, 1.4, [1.2, 1.2, 1.4]);
        add_gauss(&mut frame, 30.5, 98.5, 1.4, [1.3, 1.1, 0.9]);
        add_gauss(&mut frame, 94.5, 94.5, 1.4, [1.1, 1.1, 1.1]);
        let comet_x: f32 = 54.5 + rate_x * (t - mid_epoch);
        let comet_y: f32 = 62.5 + rate_y * (t - mid_epoch);
        add_gauss(&mut frame, comet_x, comet_y, 5.5, [0.15, 0.75, 0.65]);
        owned.push(frame);
    }
    let refs: Vec<&Rgba32FImage> = owned.iter().collect();
    let mut opts: CometEphemerisOptions = CometEphemerisOptions::default();
    opts.set_timestamps_sec(timestamps)
        .set_rate_dx_per_sec(rate_x)
        .set_rate_dy_per_sec(rate_y)
        .set_epoch_sec(Some(mid_epoch))
        .set_registration(Registration::None)
        .set_combine(Combine::Mean);
    let out: Rgba32FImage = Astro::stack_comet_ephemeris(&refs, &opts).unwrap();
    assert!(
        out.get_pixel(26, 28).0[0] > 0.9,
        "stationary star lost: {}",
        out.get_pixel(26, 28).0[0]
    );
    assert!(
        out.get_pixel(54, 62).0[1] > 0.55,
        "mid-epoch comet weakened: {}",
        out.get_pixel(54, 62).0[1]
    );
    let star_trail_spot: f32 = out.get_pixel(38, 34).0[0];
    assert!(
        star_trail_spot < 0.09,
        "star trail leaked into comet pass: {star_trail_spot}"
    );
    let mut bad_opts: CometEphemerisOptions = opts.clone();
    bad_opts.set_timestamps_sec(vec![0.0]);
    assert!(Astro::stack_comet_ephemeris(&refs, &bad_opts).is_err());
}

#[test]
fn derotate_planet_oblate_aligns_equatorial_and_polar_spots_at_mid_epoch() {
    let period: f32 = 3600.0;
    let times: Vec<f32> = vec![0.0, 90.0, 180.0, 270.0, 360.0];
    let t_mid: f32 = 180.0;
    let r_eq: f32 = 32.0;
    let flat: f32 = 0.065;
    let q: f32 = 1.0 - flat;
    let owned: Vec<Rgba32FImage> = times
        .iter()
        .map(|&t: &f32| {
            let d_lon: f32 = TAU * (t - t_mid) / period;
            let lat_high: f32 = 0.6;
            let eq_u: f32 = d_lon.sin();
            let eq_z: f32 = d_lon.cos();
            let hi_r: f32 = lat_high.cos();
            let hi_u: f32 = hi_r * d_lon.sin();
            let hi_v: f32 = q * lat_high.sin();
            let hi_z: f32 = hi_r * d_lon.cos();
            Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
                let u: f32 = (x as f32 + 0.5 - 48.0) / r_eq;
                let v: f32 = (y as f32 + 0.5 - 48.0) / r_eq;
                let ell: f32 = u * u + (v / q) * (v / q);
                if ell >= 1.0 {
                    return Rgba([0.0, 0.0, 0.0, 1.0]);
                }
                let z: f32 = (1.0 - ell).sqrt();
                let mut val: f32 = 0.55;
                let d_eq: f32 = ((u - eq_u).powi(2) + v.powi(2) + (z - eq_z).powi(2)).sqrt();
                if d_eq < 0.16 {
                    val = 0.95;
                }
                let d_hi: f32 =
                    ((u - hi_u).powi(2) + ((v - hi_v) / q).powi(2) + (z - hi_z).powi(2)).sqrt();
                if d_hi < 0.16 {
                    val = 0.15;
                }
                Rgba([val, val * 0.9, val * 0.8, 1.0])
            })
        })
        .collect();
    let refs: Vec<&Rgba32FImage> = owned.iter().collect();
    let mut opts: OblateDerotationOptions = OblateDerotationOptions::default();
    opts.set_timestamps_sec(times)
        .set_target_epoch_sec(None)
        .set_rotation_period_sec(period)
        .set_flattening(flat)
        .set_axial_tilt_rad(0.0)
        .set_sub_earth_lat_rad(0.0)
        .set_limb_softness(0.1)
        .set_combine(Combine::Mean);
    let out: Rgba32FImage = Astro::derotate_planet_oblate(&refs, &opts).unwrap();
    let eq_spot: f32 = out.get_pixel(48, 48).0[0];
    let hi_y: u32 = (48.0 + r_eq * q * 0.6_f32.sin()).floor() as u32;
    let hi_spot: f32 = out.get_pixel(48, hi_y).0[0];
    assert!(
        eq_spot > 0.88,
        "equatorial mid-epoch spot smeared: {eq_spot}"
    );
    assert!(
        hi_spot < 0.25,
        "oblate high-latitude spot smeared: {hi_spot}"
    );
    assert!(
        out.get_pixel(48, 17).0[0] < 0.1,
        "polar limb should respect oblate flattening"
    );
    let mut bad: OblateDerotationOptions = opts.clone();
    bad.set_flattening(0.5);
    assert!(Astro::derotate_planet_oblate(&refs, &bad).is_err());
    let mut tilted_opts: OblateDerotationOptions = opts.clone();
    tilted_opts
        .set_sub_earth_lat_rad(0.18)
        .set_axial_tilt_rad(0.25);
    let tilted_out: Rgba32FImage = Astro::derotate_planet_oblate(&refs, &tilted_opts).unwrap();
    assert!(tilted_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut bad_lat: OblateDerotationOptions = opts.clone();
    bad_lat.set_sub_earth_lat_rad(2.0);
    assert!(Astro::derotate_planet_oblate(&refs, &bad_lat).is_err());
}
