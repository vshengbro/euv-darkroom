use super::*;

#[test]
fn stack_with_rejection_maps_detects_satellite_trails_dark_dropouts_and_matches_stack() {
    let mut owned: Vec<Rgba32FImage> = Vec::new();
    let frame_noise: [f32; 7] = [-0.0008, 0.0008, -0.0004, 0.0004, -0.0006, 0.0006, 0.0];
    for frame_idx in 0..7_u32 {
        let f_off: f32 = frame_noise[frame_idx as usize];
        let mut img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
            let grad: f32 = (x as f32 + y as f32) * 0.0005;
            let v: f32 = 0.25 + grad + f_off;
            Rgba([v, v * 0.95, v * 0.9, 1.0])
        });
        if frame_idx == 2 {
            for x in 6..42 {
                img.put_pixel(x, 12, Rgba([4.5, 4.2, 4.0, 1.0]));
            }
            img.put_pixel(24, 24, Rgba([8.0, 8.0, 8.0, 1.0]));
        }
        if frame_idx == 4 {
            for y in 28..42 {
                img.put_pixel(30, y, Rgba([0.0, 0.0, 0.0, 1.0]));
            }
        }
        owned.push(img);
    }
    let refs: Vec<&Rgba32FImage> = owned.iter().collect();
    for mode in [
        Combine::Winsorized,
        Combine::KappaSigma,
        Combine::LinearFit,
        Combine::Sigma,
        Combine::Median,
        Combine::WeightedMean,
    ] {
        let mut opts: StackOptions = StackOptions::default();
        opts.set_registration(Registration::None)
            .set_combine(mode)
            .set_keep(1.0)
            .set_local(false);
        let plain: StackResult = Astro::stack(&refs, &opts).unwrap();
        let (mapped, low_map, high_map): (StackResult, Rgba32FImage, Rgba32FImage) =
            Astro::stack_with_rejection_maps(&refs, &opts).unwrap();
        assert_eq!(low_map.dimensions(), (48, 48));
        assert_eq!(high_map.dimensions(), (48, 48));
        assert_eq!(mapped.get_used(), plain.get_used());
        for (a, b) in mapped
            .get_image()
            .as_raw()
            .iter()
            .zip(plain.get_image().as_raw().iter())
        {
            assert_eq!(a.to_bits(), b.to_bits(), "mode={mode:?} image diverged");
        }
        let trail_hi: f32 = high_map.get_pixel(20, 12).0[0];
        let trail_lo: f32 = low_map.get_pixel(20, 12).0[0];
        assert!(
            trail_hi > 0.10 && trail_hi <= 1.0,
            "mode={mode:?} satellite trail missing in high_map: {trail_hi}"
        );
        assert_eq!(
            trail_lo, 0.0,
            "mode={mode:?} unexpected low rejection on trail"
        );
        let cr_hi: f32 = high_map.get_pixel(24, 24).0[1];
        assert!(
            cr_hi > 0.10,
            "mode={mode:?} cosmic ray missing in high_map: {cr_hi}"
        );
        let drop_lo: f32 = low_map.get_pixel(30, 35).0[0];
        let drop_hi: f32 = high_map.get_pixel(30, 35).0[0];
        assert!(
            drop_lo > 0.10 && drop_lo <= 1.0,
            "mode={mode:?} dark dropout missing in low_map: {drop_lo}"
        );
        assert_eq!(
            drop_hi, 0.0,
            "mode={mode:?} unexpected high rejection on dark dropout"
        );
        let clean_lo: f32 = low_map.get_pixel(6, 40).0[0];
        let clean_hi: f32 = high_map.get_pixel(6, 40).0[0];
        assert_eq!(
            clean_lo, 0.0,
            "mode={mode:?} false low rejection on clean sky"
        );
        assert_eq!(
            clean_hi, 0.0,
            "mode={mode:?} false high rejection on clean sky"
        );
        assert!((high_map.get_pixel(6, 40).0[3] - 1.0).abs() < 1.0e-5);
    }
    for mode in [Combine::Mean, Combine::Trail] {
        let mut opts: StackOptions = StackOptions::default();
        opts.set_registration(Registration::None)
            .set_combine(mode)
            .set_keep(1.0)
            .set_local(false);
        let (_res, low_map, high_map): (StackResult, Rgba32FImage, Rgba32FImage) =
            Astro::stack_with_rejection_maps(&refs, &opts).unwrap();
        assert_eq!(low_map.get_pixel(30, 35).0[0], 0.0);
        assert_eq!(high_map.get_pixel(20, 12).0[0], 0.0);
        assert!((low_map.get_pixel(20, 12).0[3] - 1.0).abs() < 1.0e-5);
    }
    assert!(Astro::stack_with_rejection_maps(&[], &StackOptions::default()).is_err());
}
