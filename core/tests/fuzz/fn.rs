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
    let mut pr_e: Vec<f32> = vec![0.0; vals.len()];
    let mut pg_e: Vec<f32> = vec![0.0; vals.len()];
    let mut pb_e: Vec<f32> = vec![0.0; vals.len()];
    ImageMath::rgba_to_planar_rgb(&rgba_slice, &mut pr_e, &mut pg_e, &mut pb_e);
    let mut rgba_re: Vec<[f32; 4]> = vec![[0.0; 4]; vals.len()];
    ImageMath::planar_rgb_to_rgba(&pr_e, &pg_e, &pb_e, Some(&vals), &mut rgba_re);
    let mut rgba_pre: Vec<[f32; 4]> = rgba_re.clone();
    ImageMath::premultiply_rgba_in_place(&mut rgba_pre);
    assert!(
        rgba_pre
            .iter()
            .all(|p: &[f32; 4]| p.iter().all(|c: &f32| c.is_finite()))
    );
    ImageMath::unpremultiply_rgba_in_place(&mut rgba_pre);
    assert!(
        rgba_pre
            .iter()
            .all(|p: &[f32; 4]| p.iter().all(|c: &f32| c.is_finite()))
    );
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
        let gpyr: Vec<(Vec<f32>, usize, usize)> =
            ImageMath::build_gaussian_pyramid(&plane, w, h, 4).unwrap();
        for (buf, _, _) in gpyr.iter() {
            assert!(buf.iter().all(|v: &f32| v.is_finite()));
        }
        let lpyr: Vec<(Vec<f32>, usize, usize)> =
            ImageMath::build_laplacian_pyramid(&plane, w, h, 4).unwrap();
        let (rec, _, _): (Vec<f32>, usize, usize) =
            ImageMath::reconstruct_laplacian_pyramid(&lpyr).unwrap();
        assert!(rec.iter().all(|v: &f32| v.is_finite()));
        let flow: FlowField =
            ImageMath::optical_flow_pyramidal(&plane, &plane, w, h, 3, 2).unwrap();
        assert!(flow.get_dx().iter().all(|v: &f32| v.is_finite()));
        assert!(flow.get_dy().iter().all(|v: &f32| v.is_finite()));
        let med3: Vec<f32> = ImageMath::median_3x3_plane(&plane, w, h).unwrap();
        let med5: Vec<f32> = ImageMath::median_5x5_plane(&plane, w, h).unwrap();
        let clh: Vec<f32> = ImageMath::clahe_plane(&plane, w, h, (3, 3), 2.5).unwrap();
        assert!(med3.iter().all(|v: &f32| v.is_finite()));
        assert!(med5.iter().all(|v: &f32| v.is_finite()));
        assert!(clh.iter().all(|v: &f32| v.is_finite()));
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
            assert!(ImageMath::multiband_blend_rgba(&img, &img, &plane, 3).is_err());
            assert!(ImageMath::warp_rgba_by_flow(&img, &flow).is_err());
            assert!(ImageMath::ssim_rgba(&img, &img).is_err());
            assert!(ImageMath::psnr_rgba(&img, &img).is_err());
            assert!(ImageMath::delta_e_2000_stats(&img, &img).is_err());
            assert!(Resampler::resize(&img, 4, 4, ResampleFilter::Bilinear).is_err());
            assert!(Resampler::downscale_half_rgba(&img).is_err());
            assert!(
                Resampler::warp_mesh_grid(&img, &[[0.0, 0.0]; 4], 2, 2, ResampleFilter::Bilinear)
                    .is_err()
            );
        } else {
            assert!(ImageMath::validate_rgba(&img).is_ok());
            let mb: Rgba32FImage = ImageMath::multiband_blend_rgba(&img, &img, &plane, 3).unwrap();
            assert!(mb.as_raw().iter().all(|v: &f32| v.is_finite()));
            let wf: Rgba32FImage = ImageMath::warp_rgba_by_flow(&img, &flow).unwrap();
            assert!(wf.as_raw().iter().all(|v: &f32| v.is_finite()));
            let poison_img: Rgba32FImage =
                Rgba32FImage::from_fn(w as u32, h as u32, |x: u32, y: u32| {
                    let idx: usize = y as usize * w + x as usize;
                    Rgba([
                        vals[idx % vals.len()],
                        1.0e38,
                        -1.0e38,
                        vals[(idx + 3) % vals.len()],
                    ])
                });
            let ssim_p: f32 = ImageMath::ssim_rgba(&img, &poison_img).unwrap();
            let psnr_p: f32 = ImageMath::psnr_rgba(&img, &poison_img).unwrap();
            let de_p: (f32, f32, f32) = ImageMath::delta_e_2000_stats(&img, &poison_img).unwrap();
            assert!(ssim_p.is_finite() && psnr_p.is_finite());
            assert!(de_p.0.is_finite() && de_p.1.is_finite() && de_p.2.is_finite());
            let mb_p: Rgba32FImage =
                ImageMath::multiband_blend_rgba(&img, &poison_img, &plane, 3).unwrap();
            assert!(mb_p.as_raw().iter().all(|v: &f32| v.is_finite()));
            let wf_p: Rgba32FImage = ImageMath::warp_rgba_by_flow(&poison_img, &flow).unwrap();
            assert!(wf_p.as_raw().iter().all(|v: &f32| v.is_finite()));
            let eye_h: [[f64; 3]; 3] = [[1.0, 0.0, 0.25], [0.0, 1.0, -0.25], [0.0, 0.0, 1.0]];
            for bic in [false, true] {
                let wp_f: Rgba32FImage =
                    ImageMath::warp_perspective_rgba(&poison_img, eye_h, w as u32, h as u32, bic)
                        .unwrap();
                let wl_f: Rgba32FImage = ImageMath::warp_lens_distortion_rgba(
                    &poison_img,
                    -0.3,
                    0.1,
                    -0.05,
                    0.02,
                    -0.02,
                    bic,
                )
                .unwrap();
                assert!(wp_f.as_raw().iter().all(|v: &f32| v.is_finite()));
                assert!(wl_f.as_raw().iter().all(|v: &f32| v.is_finite()));
            }
            let pois_f: Rgba32FImage =
                ImageMath::solve_poisson_blend_rgba(&img, &poison_img, &mask, true).unwrap();
            assert!(pois_f.as_raw().iter().all(|v: &f32| v.is_finite()));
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
    let solid_max: Vec<f32> = vec![f32::MAX; 16 * 16];
    let solid_neg: Vec<f32> = vec![-f32::MAX; 16 * 16];
    let gp_max: Vec<(Vec<f32>, usize, usize)> =
        ImageMath::build_gaussian_pyramid(&solid_max, 16, 16, 5).unwrap();
    assert!(
        gp_max
            .iter()
            .all(|(b, _, _): &(Vec<f32>, usize, usize)| b.iter().all(|v: &f32| v.is_finite()))
    );
    let lp_max: Vec<(Vec<f32>, usize, usize)> =
        ImageMath::build_laplacian_pyramid(&solid_max, 16, 16, 5).unwrap();
    let (rec_max, _, _): (Vec<f32>, usize, usize) =
        ImageMath::reconstruct_laplacian_pyramid(&lp_max).unwrap();
    assert!(rec_max.iter().all(|v: &f32| v.is_finite()));
    let flow_max: FlowField =
        ImageMath::optical_flow_pyramidal(&solid_max, &solid_neg, 16, 16, 4, 3).unwrap();
    assert!(flow_max.get_dx().iter().all(|v: &f32| v.is_finite()));
    assert!(flow_max.get_dy().iter().all(|v: &f32| v.is_finite()));
    let max_img: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([f32::MAX, 0.0, 0.0, 1.0]));
    let blk_img: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.0, 0.0, 0.0, 1.0]));
    let (de_m, de_p95, de_mx): (f32, f32, f32) =
        ImageMath::delta_e_2000_stats(&max_img, &blk_img).unwrap();
    assert!(de_m.is_finite() && de_p95.is_finite() && de_mx.is_finite() && de_m > 100.0);
    let ssim_max: f32 = ImageMath::ssim_rgba(&max_img, &max_img).unwrap();
    assert!((ssim_max - 1.0).abs() < 1.0e-5);
    assert!(
        ImageMath::reconstruct_laplacian_pyramid(&[(vec![0.0; 16], 4, 4), (vec![0.0; 9], 3, 3)])
            .is_err()
    );
    assert!(ImageMath::reconstruct_laplacian_pyramid(&[(vec![], 0, 4)]).is_err());
    let small_img: Rgba32FImage = Rgba32FImage::from_pixel(4, 4, Rgba([0.5; 4]));
    assert!(ImageMath::warp_rgba_by_flow(&small_img, &flow_max).is_err());
    let m3_max: Vec<f32> = ImageMath::median_3x3_plane(&solid_max, 16, 16).unwrap();
    let m5_max: Vec<f32> = ImageMath::median_5x5_plane(&solid_neg, 16, 16).unwrap();
    let cl_max: Vec<f32> = ImageMath::clahe_plane(&solid_max, 16, 16, (4, 4), 3.0).unwrap();
    assert!(m3_max.iter().all(|v: &f32| v.is_finite()));
    assert!(m5_max.iter().all(|v: &f32| v.is_finite()));
    assert!(cl_max.iter().all(|v: &f32| v.is_finite()));
    let alt_hdr: Vec<f32> = (0..16 * 16)
        .map(|i: usize| if i.is_multiple_of(2) { 3.0e38 } else { -3.0e38 })
        .collect();
    let cl_alt: Vec<f32> = ImageMath::clahe_plane(&alt_hdr, 16, 16, (4, 4), 3.0).unwrap();
    assert!(cl_alt.iter().all(|v: &f32| v.is_finite()));
    let pois_max: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&max_img, &blk_img, &[true; 16 * 16], false).unwrap();
    assert!(pois_max.as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut half_mask: Vec<bool> = vec![false; 16 * 16];
    for y in 2..14 {
        for x in 2..14 {
            half_mask[y * 16 + x] = true;
        }
    }
    let pois_hdr_patch: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&blk_img, &max_img, &half_mask, true).unwrap();
    assert!(pois_hdr_patch.as_raw().iter().all(|v: &f32| v.is_finite()));
    for (global_cap, owner_cap) in [
        (0_u64, 0_u64),
        (0, 64),
        (64, 0),
        (1, 1),
        (16, 8),
        (128, 256),
        (u64::MAX, u64::MAX),
    ] {
        let fcache: ShardedOwnerCache<u64, u64> = ShardedOwnerCache::new(global_cap, owner_cap);
        for owner_id in [0_u64, 1, 15, 16, u64::MAX] {
            for size in [0_u64, 1, 7, 16, 128, u64::MAX] {
                let _ok: bool = fcache.insert(owner_id, size, owner_id ^ size, size);
                assert!(fcache.used_bytes() <= global_cap);
                assert!(fcache.owner_bytes(owner_id) <= owner_cap.min(global_cap));
            }
            let _purged: usize = fcache.evict_owner(owner_id);
            assert_eq!(fcache.owner_bytes(owner_id), 0);
        }
        assert_eq!(fcache.used_bytes(), 0);
        let fbudget: MemoryBudget = MemoryBudget::new(global_cap);
        let ratio: f64 = fbudget.pressure_ratio();
        assert!(ratio.is_finite() && (0.0..=1.0).contains(&ratio));
        for owner_id in [0_u64, 1, u64::MAX] {
            let _ok: bool = fbudget.try_reserve(owner_id, owner_cap);
            assert!(fbudget.used_bytes() <= global_cap);
            let _freed: u64 = fbudget.release(owner_id, u64::MAX);
            assert_eq!(fbudget.owner_usage(owner_id), 0);
        }
        assert_eq!(fbudget.used_bytes(), 0);
    }
    let fsched: ParallelScheduler = ParallelScheduler::new(0, 0);
    assert_eq!(fsched.run_bounded(|| 5_u32), 5);
}
