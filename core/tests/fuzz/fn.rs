use super::*;

#[test]
fn exhaustive_core_fuzz_handles_degenerate_dims_and_extreme_floats_without_panic() {
    let subnormal: f32 = f32::MIN_POSITIVE * 0.5;
    let vals: [f32; 14] = [
        0.0,
        -0.0,
        subnormal,
        -subnormal,
        1.0e-7,
        0.5,
        1.0,
        -1.0,
        1.0e20,
        f32::MAX,
        -f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ];
    let tiny_lut: Vec<[f32; 3]> = vec![[0.25, 0.5, 0.75]; 8];
    for &v in vals.iter() {
        let s8: u8 = ColorMath::linear_to_srgb_u8(v);
        let s16: u16 = ColorMath::linear_to_srgb_u16(v);
        let lin_s: f32 = ColorMath::linear_to_srgb(v);
        let dec_s: f32 = ColorMath::srgb_to_linear(v);
        assert!(lin_s.is_finite() && (0.0..=1.0).contains(&lin_s));
        assert!(dec_s.is_finite() && (0.0..=1.0).contains(&dec_s));
        let _u8_lin: f32 = ColorMath::srgb_u8_to_linear(s8);
        let _u16_lin: f32 = ColorMath::srgb_u16_to_linear(s16);
        let _ext_e: f32 = ColorMath::linear_to_srgb_extended(v);
        let _ext_d: f32 = ColorMath::srgb_to_linear_extended(v);
        let rgb: [f32; 3] = [v, 0.3, -v];
        let aces: [f32; 3] = ColorMath::aces_rrt_odt_ap1(rgb);
        let agx: [f32; 3] = ColorMath::agx_inset_outset(rgb);
        let xy: [f32; 2] = ColorMath::cie_1931_xy(rgb);
        let cct: f32 = ColorMath::cct_from_xy([v, 0.33]);
        let bb: [f32; 3] = ColorMath::blackbody_rgb(v);
        let lut_out: [f32; 3] = ColorMath::sample_lut_3d_tetrahedral(&tiny_lut, 2, rgb);
        assert!(xy.iter().all(|c: &f32| c.is_finite()));
        assert!(cct.is_finite() && (1000.0..=50_000.0).contains(&cct));
        assert!(
            bb.iter()
                .all(|c: &f32| c.is_finite() && (0.0..=1.0).contains(c))
        );
        assert!(lut_out.iter().all(|c: &f32| c.is_finite()));
        assert!(
            aces.iter()
                .all(|c: &f32| c.is_finite() && (0.0..=1.0).contains(c))
        );
        assert!(
            agx.iter()
                .all(|c: &f32| c.is_finite() && (0.0..=1.0).contains(c))
        );
        let gm: [f32; 3] = ColorMath::oklch_gamut_map(rgb, WorkingColorSpace::LinearSrgb);
        assert!(gm.iter().all(|c: &f32| c.is_finite()));
        let _comp: [f32; 3] = ColorMath::compress_gamut_soft(rgb, v, v);
        let _de: f32 = ColorMath::delta_e_2000(rgb, [50.0, 10.0, -10.0]);
        let _sample: ColorSample = ColorSample::from_linear([v, 0.2, 0.8, v]);
        let _sm: f32 = ImageMath::smoothstep(v, -v, v);
    }
    let mut med_buf: Vec<f32> = vals.to_vec();
    let _med: f32 = ImageMath::median_f32(&mut med_buf);
    let _med_empty: f32 = ImageMath::median_f32(&mut []);
    let mut rgb_slice: Vec<[f32; 3]> = vals.iter().map(|&v: &f32| [v, 0.25, -v]).collect();
    rgb_slice.push([1.0e35, -3.5e34, -2.5e34]);
    let mut out_xy: Vec<[f32; 2]> = vec![[0.0; 2]; rgb_slice.len()];
    let mut out_lch: Vec<[f32; 3]> = vec![[0.0; 3]; rgb_slice.len()];
    let mut out_lin: Vec<[f32; 3]> = vec![[0.0; 3]; rgb_slice.len()];
    let mut out_de: Vec<f32> = vec![0.0; rgb_slice.len()];
    ColorMath::cie_1931_xy_slice(&rgb_slice, &mut out_xy);
    assert!(
        out_xy
            .iter()
            .all(|p: &[f32; 2]| p[0].is_finite() && p[1].is_finite())
    );
    let cancel_xy: [f32; 2] = ColorMath::cie_1931_xy([1.0e35, -3.5e34, -2.5e34]);
    assert!(cancel_xy[0].is_finite() && cancel_xy[1].is_finite());
    ColorMath::linear_to_oklch_batch(&rgb_slice, &mut out_lch);
    ColorMath::oklch_to_linear_batch(&rgb_slice, &mut out_lin);
    ColorMath::delta_e_2000_slice(&rgb_slice, &rgb_slice, &mut out_de);
    for tf in [
        TransferFunction::Srgb,
        TransferFunction::SrgbExtended,
        TransferFunction::PqSt2084,
        TransferFunction::Hlg,
        TransferFunction::AdobeRgb22,
        TransferFunction::Rec709,
        TransferFunction::AcesCct,
        TransferFunction::SonySLog3,
        TransferFunction::ArriLogC3,
        TransferFunction::ArriLogC4,
    ] {
        let mut enc: Vec<f32> = vals.to_vec();
        ColorMath::apply_transfer_slice(&mut enc, tf, false);
        let mut dec: Vec<f32> = vals.to_vec();
        ColorMath::apply_transfer_slice(&mut dec, tf, true);
    }
    let mut rgba_slice: Vec<[f32; 4]> = vals.iter().map(|&v: &f32| [v, 0.25, -v, 0.5]).collect();
    ColorMath::apply_matrix_3x3_rgba_slice(
        &mut rgba_slice,
        [[1.0, 0.1, -0.1], [0.0, 1.0, 0.0], [-0.1, 0.1, 1.0]],
    );
    assert!(rgba_slice.iter().all(|p: &[f32; 4]| p[3] == 0.5));
    let mut rgba_lut: Vec<[f32; 4]> = vals.iter().map(|&v: &f32| [v, 0.25, -v, 0.75]).collect();
    ColorMath::apply_tone_lut_1d_rgba_slice(
        &mut rgba_lut,
        &[0.0, 0.5, 1.0],
        &[0.0, 0.5, 1.0],
        &[0.0, 0.5, 1.0],
        -1.0,
        1.0,
    );
    assert!(rgba_lut.iter().all(|p: &[f32; 4]| p[0].is_finite()
        && p[1].is_finite()
        && p[2].is_finite()
        && p[3] == 0.75));
    let _hist_edge: Vec<u64> = ImageMath::histogram_luma(&vals, 16, -1.0, 1.0).unwrap();
    let q_edge: Vec<f32> =
        ImageMath::quantile_plane_fast(&vals, &[-0.5, 0.0, 0.5, 1.0, 2.0, f32::NAN]);
    assert!(q_edge.iter().all(|v: &f32| v.is_finite()));
    let src_row: Vec<[f32; 4]> = vals.iter().map(|&v: &f32| [v, 0.5, -v, v]).collect();
    let mask_row: Vec<f32> = vals.to_vec();
    for &mode in BlendMode::all_group_modes() {
        let mut dst_row: Vec<[f32; 4]> = vec![[0.4, 0.5, 0.6, 0.9]; vals.len()];
        mode.composite_row(&mut dst_row, &src_row, Some(&mask_row), 0.7, 1);
        for &v in vals.iter() {
            let _b: [f32; 3] = mode.blend_rgb([0.5, 0.5, 0.5], [v, 0.2, 0.8]);
            let _c: [f32; 4] = mode.composite_pixel([0.5, 0.5, 0.5, 1.0], [v, 0.2, 0.8, v], 1, 2);
        }
    }
    for (w, h) in [(0usize, 0usize), (1, 1), (1, 7), (7, 1), (13, 11)] {
        let n: usize = w * h;
        let plane: Vec<f32> = (0..n).map(|i: usize| vals[i % vals.len()]).collect();
        let mask: Vec<bool> = (0..n).map(|i: usize| i.is_multiple_of(3)).collect();
        let dt: Vec<f32> = ImageMath::distance_transform_2d(&mask, w, h).unwrap();
        assert_eq!(dt.len(), n);
        let sat: Vec<f64> = ImageMath::integral_image_f64(&plane, w, h).unwrap();
        assert_eq!(sat.len(), (w + 1) * (h + 1));
        let _blur: Vec<f32> = ImageMath::box_blur_3pass_plane(&plane, w, h, 3.0).unwrap();
        let _conv: Vec<f32> = ImageMath::convolve_separable_plane(
            &plane,
            w,
            h,
            &[0.25, 0.5, 0.25],
            &[0.25, 0.5, 0.25],
        )
        .unwrap();
        let (sp, fw, fh): (Vec<[f32; 2]>, usize, usize) =
            ImageMath::fft_2d_real(&plane, w, h).unwrap();
        assert!(
            sp.iter()
                .all(|c: &[f32; 2]| c[0].is_finite() && c[1].is_finite())
        );
        let inv: Vec<f32> = ImageMath::ifft_2d_real(&sp, fw, fh, w, h).unwrap();
        assert!(inv.iter().all(|v: &f32| v.is_finite()));
        let (pdx, pdy, pk): (f32, f32, f32) =
            ImageMath::phase_correlate_subpixel(&plane, &plane, w, h).unwrap();
        assert!(pdx.is_finite() && pdy.is_finite() && pk.is_finite());
        let er: Vec<f32> = ImageMath::erode_rect_plane(&plane, w, h, 2).unwrap();
        let di: Vec<f32> = ImageMath::dilate_rect_plane(&plane, w, h, 2).unwrap();
        assert!(er.iter().all(|v: &f32| !v.is_nan()));
        assert!(di.iter().all(|v: &f32| !v.is_nan()));
        let _dd: Vec<bool> = ImageMath::dilate_disk_mask(&mask, w, h, 2.5).unwrap();
        let _ed: Vec<bool> = ImageMath::erode_disk_mask(&mask, w, h, 2.5).unwrap();
        let (bm, bv): (Vec<f32>, Vec<f32>) =
            ImageMath::box_mean_var_plane(&plane, w, h, 2).unwrap();
        assert!(bm.iter().all(|v: &f32| v.is_finite()));
        assert!(bv.iter().all(|v: &f32| v.is_finite() && *v >= 0.0));
        let gf: Vec<f32> = ImageMath::guided_filter_plane(&plane, &plane, w, h, 2, 1.0e-3).unwrap();
        assert!(gf.iter().all(|v: &f32| v.is_finite()));
        let bg: Vec<f32> = ImageMath::bilateral_grid_plane(&plane, w, h, 2.0, 0.2).unwrap();
        assert!(bg.iter().all(|v: &f32| v.is_finite()));
        let fc: Vec<f32> =
            ImageMath::fft_convolve_2d(&plane, w, h, &[0.25, 0.5, 0.25], 3, 1).unwrap();
        assert!(fc.iter().all(|v: &f32| v.is_finite()));
        let fc_max: Vec<f32> =
            ImageMath::fft_convolve_2d(&plane, w, h, &[f32::MAX, f32::NAN, -f32::MAX], 3, 1)
                .unwrap();
        assert!(fc_max.iter().all(|v: &f32| v.is_finite()));
        let fw_dec: Vec<f32> =
            ImageMath::fft_wiener_deconvolve_2d(&plane, w, h, &[0.25, 0.5, 0.25], 3, 1, 1.0e-3)
                .unwrap();
        assert!(fw_dec.iter().all(|v: &f32| v.is_finite()));
        let fw_max: Vec<f32> = ImageMath::fft_wiener_deconvolve_2d(
            &plane,
            w,
            h,
            &[1.0e-18, f32::MAX, f32::INFINITY],
            3,
            1,
            0.0,
        )
        .unwrap();
        assert!(fw_max.iter().all(|v: &f32| v.is_finite()));
        let ccl: ConnectedComponentsResult =
            ImageMath::connected_components_mask(&mask, w, h, true).unwrap();
        assert_eq!(ccl.get_labels().len(), n);
        let ff: Vec<bool> = ImageMath::flood_fill_mask(&mask, w, h, 0, 0, true).unwrap();
        assert_eq!(ff.len(), n);
        let img: Rgba32FImage = Rgba32FImage::from_fn(w as u32, h as u32, |x: u32, y: u32| {
            Rgba([
                (x as f32 + 1.0) * subnormal,
                y as f32 * 0.1,
                0.5,
                if (x + y).is_multiple_of(2) { 1.0 } else { 0.5 },
            ])
        });
        if w == 0 || h == 0 {
            assert!(ImageMath::validate_rgba(&img).is_err());
            assert!(Resampler::resize(&img, 4, 4, ResampleFilter::Bilinear).is_err());
            assert!(Resampler::downscale_half_rgba(&img).is_err());
            assert!(
                Resampler::warp_mesh_grid(&img, &[[0.0, 0.0]; 4], 2, 2, ResampleFilter::Bilinear)
                    .is_err()
            );
        } else {
            assert!(ImageMath::validate_rgba(&img).is_ok());
            for filter in [
                ResampleFilter::Nearest,
                ResampleFilter::Bilinear,
                ResampleFilter::Bicubic,
                ResampleFilter::Lanczos3,
            ] {
                for &coord in vals.iter() {
                    let s_clamped: [f32; 4] = Resampler::sample(&img, coord, -coord, filter, true);
                    let s_open: [f32; 4] = Resampler::sample(&img, coord, -coord, filter, false);
                    assert!(s_clamped.iter().all(|c: &f32| c.is_finite()));
                    assert!(s_open.iter().all(|c: &f32| c.is_finite()));
                }
                let _rs: Rgba32FImage = Resampler::resize(&img, 5, 3, filter).unwrap();
                let _wm: Rgba32FImage =
                    Resampler::warp_mesh_grid(&img, &[[0.5, -0.5]; 4], 2, 2, filter).unwrap();
            }
            let _mip: Rgba32FImage = Resampler::downscale_half_rgba(&img).unwrap();
            let aff: [[f64; 3]; 3] =
                Resampler::affine_matrix((0.0, 0.0), (1.0, -1.0), (1.0, 1.0), 15.0, (0.0, 0.0));
            let _wa: Rgba32FImage =
                Resampler::warp_affine(&img, aff, 5, 3, ResampleFilter::Bicubic).unwrap();
            let _wh: Rgba32FImage =
                Resampler::warp_homography(&img, aff, 5, 3, ResampleFilter::Bicubic).unwrap();
        }
    }
}
