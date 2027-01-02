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

fn oracle_kernel(filter: ResampleFilter, x: f32) -> f32 {
    let ax: f32 = x.abs();
    match filter {
        ResampleFilter::Nearest => {
            if ax < 0.5 {
                1.0
            } else {
                0.0
            }
        }
        ResampleFilter::Bilinear => (1.0 - ax).max(0.0),
        ResampleFilter::Bicubic => {
            if ax < 1.0 {
                (1.5 * ax - 2.5) * ax * ax + 1.0
            } else if ax < 2.0 {
                ((-0.5 * ax + 2.5) * ax - 4.0) * ax + 2.0
            } else {
                0.0
            }
        }
        ResampleFilter::Lanczos3 => {
            if ax < 1.0e-6 {
                1.0
            } else if ax < 3.0 {
                let px: f32 = PI * ax;
                let px3: f32 = px / 3.0;
                (px.sin() / px) * (px3.sin() / px3)
            } else {
                0.0
            }
        }
    }
}

fn oracle_radius(filter: ResampleFilter) -> f32 {
    match filter {
        ResampleFilter::Nearest => 0.5,
        ResampleFilter::Bilinear => 1.0,
        ResampleFilter::Bicubic => 2.0,
        ResampleFilter::Lanczos3 => 3.0,
    }
}

fn oracle_2d_resize(
    image: &Rgba32FImage,
    dst_w: u32,
    dst_h: u32,
    filter: ResampleFilter,
) -> Rgba32FImage {
    let src_w: u32 = image.width();
    let src_h: u32 = image.height();
    let scale_x: f32 = src_w as f32 / dst_w as f32;
    let scale_y: f32 = src_h as f32 / dst_h as f32;
    let sup_x: f32 = scale_x.max(1.0);
    let sup_y: f32 = scale_y.max(1.0);
    let rx: f32 = oracle_radius(filter) * sup_x;
    let ry: f32 = oracle_radius(filter) * sup_y;
    let mut out: Rgba32FImage = Rgba32FImage::new(dst_w, dst_h);
    for dy in 0..dst_h {
        let cy: f32 = (dy as f32 + 0.5) * scale_y - 0.5;
        let y0: i32 = (cy - ry).floor().max(0.0) as i32;
        let y1: i32 = (cy + ry).ceil().min((src_h - 1) as f32) as i32;
        for dx in 0..dst_w {
            let cx: f32 = (dx as f32 + 0.5) * scale_x - 0.5;
            if filter == ResampleFilter::Nearest {
                let ix: u32 = cx.round().clamp(0.0, (src_w - 1) as f32) as u32;
                let iy: u32 = cy.round().clamp(0.0, (src_h - 1) as f32) as u32;
                out.put_pixel(dx, dy, *image.get_pixel(ix, iy));
                continue;
            }
            let x0: i32 = (cx - rx).floor().max(0.0) as i32;
            let x1: i32 = (cx + rx).ceil().min((src_w - 1) as f32) as i32;
            let mut pr: f32 = 0.0;
            let mut pg: f32 = 0.0;
            let mut pb: f32 = 0.0;
            let mut pa: f32 = 0.0;
            let mut w_sum: f32 = 0.0;
            for sy in y0..=y1 {
                let wy: f32 = oracle_kernel(filter, (sy as f32 - cy) / sup_y);
                for sx in x0..=x1 {
                    let wx: f32 = oracle_kernel(filter, (sx as f32 - cx) / sup_x);
                    let w: f32 = wx * wy;
                    w_sum += w;
                    let p: [f32; 4] = image.get_pixel(sx as u32, sy as u32).0;
                    let a: f32 = p[3].clamp(0.0, 1.0);
                    pr += p[0] * a * w;
                    pg += p[1] * a * w;
                    pb += p[2] * a * w;
                    pa += a * w;
                }
            }
            let out_a: f32 = if w_sum.abs() > 1.0e-7 {
                (pa / w_sum).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if out_a > 1.0e-7 && pa > 1.0e-7 {
                out.put_pixel(dx, dy, Rgba([pr / pa, pg / pa, pb / pa, out_a]));
            }
        }
    }
    out
}

#[test]
fn separable_resize_matches_independent_2d_reference_and_preserves_alpha_invariants() {
    let mut img: Rgba32FImage = Rgba32FImage::new(23, 17);
    for y in 0..17 {
        for x in 0..23 {
            let a: f32 = if x < 3 {
                0.0
            } else if x < 6 {
                0.5
            } else {
                1.0
            };
            let r: f32 = if x == 15 && y == 4 {
                3.5
            } else {
                x as f32 / 22.0
            };
            let g: f32 = y as f32 / 16.0;
            let b: f32 = 0.25 + 0.5 * ((x + y * 2) % 7) as f32 / 6.0;
            img.put_pixel(x, y, Rgba([r, g, b, a]));
        }
    }
    for filter in [
        ResampleFilter::Nearest,
        ResampleFilter::Bilinear,
        ResampleFilter::Bicubic,
    ] {
        for (dst_w, dst_h) in [(11u32, 7u32), (37u32, 29u32)] {
            let got: Rgba32FImage = Resampler::resize(&img, dst_w, dst_h, filter).unwrap();
            let expected: Rgba32FImage = oracle_2d_resize(&img, dst_w, dst_h, filter);
            for y in 0..dst_h {
                for x in 0..dst_w {
                    let g: [f32; 4] = got.get_pixel(x, y).0;
                    let e: [f32; 4] = expected.get_pixel(x, y).0;
                    for c in 0..4 {
                        assert!(
                            (g[c] - e[c]).abs() < 2.0e-4,
                            "resize {:?} {}x{} mismatch at ({x},{y})[{c}]: got={} exp={}",
                            filter,
                            dst_w,
                            dst_h,
                            g[c],
                            e[c]
                        );
                    }
                }
            }
        }
    }
    let lanczos: Rgba32FImage = Resampler::resize(&img, 11, 7, ResampleFilter::Lanczos3).unwrap();
    for px in lanczos.pixels() {
        assert!(px.0.iter().all(|v: &f32| v.is_finite()));
        assert!((0.0..=1.0).contains(&px.0[3]));
    }
    assert!(Resampler::resize(&img, 0, 10, ResampleFilter::Bilinear).is_err());
}

#[test]
fn warp_affine_matches_warp_homography_and_rejects_singular_matrices() {
    let mut img: Rgba32FImage = Rgba32FImage::new(31, 23);
    for y in 0..23 {
        for x in 0..31 {
            let r: f32 = x as f32 / 30.0;
            let g: f32 = y as f32 / 22.0;
            let b: f32 = if x == 21 && y == 6 { 2.5 } else { 0.3 };
            let a: f32 = if x < 2 { 0.25 } else { 1.0 };
            img.put_pixel(x, y, Rgba([r, g, b, a]));
        }
    }
    let transforms: [[[f64; 3]; 3]; 3] = [
        Resampler::affine_matrix((15.0, 11.0), (2.5, -1.5), (1.0, 1.0), 37.0, (0.0, 0.0)),
        Resampler::affine_matrix((15.0, 11.0), (0.0, 0.0), (0.35, 0.45), 15.0, (8.0, 0.0)),
        Resampler::affine_matrix((15.0, 11.0), (-3.0, 2.0), (1.75, 1.5), -22.0, (0.0, -5.0)),
    ];
    for mat in transforms {
        for filter in [
            ResampleFilter::Nearest,
            ResampleFilter::Bilinear,
            ResampleFilter::Bicubic,
            ResampleFilter::Lanczos3,
        ] {
            let aff: Rgba32FImage = Resampler::warp_affine(&img, mat, 36, 28, filter).unwrap();
            let hom: Rgba32FImage = Resampler::warp_homography(&img, mat, 36, 28, filter).unwrap();
            for y in 0..28 {
                for x in 0..36 {
                    let a_px: [f32; 4] = aff.get_pixel(x, y).0;
                    let h_px: [f32; 4] = hom.get_pixel(x, y).0;
                    for c in 0..4 {
                        assert!(
                            (a_px[c] - h_px[c]).abs() < 2.0e-5,
                            "affine vs homography {:?} mismatch at ({x},{y})[{c}]: aff={} hom={}",
                            filter,
                            a_px[c],
                            h_px[c]
                        );
                    }
                }
            }
        }
    }
    let rot90: [[f64; 3]; 3] =
        Resampler::affine_matrix((15.0, 11.0), (0.0, 0.0), (1.0, 1.0), 90.0, (0.0, 0.0));
    let warped90: Rgba32FImage =
        Resampler::warp_affine(&img, rot90, 31, 23, ResampleFilter::Nearest).unwrap();
    let hit: [f32; 4] = warped90.get_pixel(20, 17).0;
    let miss: [f32; 4] = warped90.get_pixel(17, 20).0;
    assert!((hit[2] - 2.5).abs() < 1.0e-5);
    assert!((miss[2] - 2.5).abs() > 1.0);
    let perspective: [[f64; 3]; 3] = [[1.0, 0.05, 1.0], [-0.03, 0.95, 2.0], [0.004, -0.002, 1.0]];
    let proj: Rgba32FImage =
        Resampler::warp_homography(&img, perspective, 32, 24, ResampleFilter::Bilinear).unwrap();
    assert!(
        proj.pixels()
            .all(|p: &Rgba<f32>| p.0.iter().all(|v: &f32| v.is_finite()))
    );
    let singular: [[f64; 3]; 3] = [[1.0, 2.0, 0.0], [2.0, 4.0, 0.0], [0.0, 0.0, 1.0]];
    assert!(Resampler::warp_affine(&img, singular, 16, 16, ResampleFilter::Bilinear).is_err());
    assert!(Resampler::warp_affine(&img, rot90, 0, 16, ResampleFilter::Bilinear).is_err());
}

#[test]
fn resample_perf_benchmark_vs_2d_scalar_baseline() {
    let (src_w, src_h, dst_w, dst_h): (u32, u32, u32, u32) = if cfg!(debug_assertions) {
        (64, 48, 32, 24)
    } else {
        (640, 360, 320, 180)
    };
    let mut img: Rgba32FImage = Rgba32FImage::new(src_w, src_h);
    for y in 0..src_h {
        for x in 0..src_w {
            img.put_pixel(
                x,
                y,
                Rgba([x as f32 / src_w as f32, y as f32 / src_h as f32, 0.5, 1.0]),
            );
        }
    }
    let _: Rgba32FImage = Resampler::resize(&img, dst_w, dst_h, ResampleFilter::Lanczos3).unwrap();
    let t0: Instant = Instant::now();
    let ref_out: Rgba32FImage = oracle_2d_resize(&img, dst_w, dst_h, ResampleFilter::Lanczos3);
    let baseline_ns: f64 = t0.elapsed().as_nanos().max(1) as f64;
    black_box(&ref_out);
    let t1: Instant = Instant::now();
    let fast_out: Rgba32FImage =
        Resampler::resize(black_box(&img), dst_w, dst_h, ResampleFilter::Lanczos3).unwrap();
    let fast_ns: f64 = t1.elapsed().as_nanos().max(1) as f64;
    black_box(&fast_out);
    let speedup: f64 = baseline_ns / fast_ns;
    println!(
        "[bench:resample] {}x{}->{}x{} Lanczos3: 2d-scalar {:.2}ms -> separable {:.2}ms ({:.1}x)",
        src_w,
        src_h,
        dst_w,
        dst_h,
        baseline_ns / 1.0e6,
        fast_ns / 1.0e6,
        speedup,
    );
    for (f_px, r_px) in fast_out.pixels().zip(ref_out.pixels()) {
        for c in 0..4 {
            assert!(f_px.0[c].is_finite() && r_px.0[c].is_finite());
        }
    }
    if !cfg!(debug_assertions) {
        let img_4k: Rgba32FImage =
            Rgba32FImage::from_pixel(3840, 2160, Rgba([0.35, 0.55, 0.25, 1.0]));
        let _: Rgba32FImage =
            Resampler::resize(&img_4k, 1920, 1080, ResampleFilter::Lanczos3).unwrap();
        let t_l: Instant = Instant::now();
        let l_out: Rgba32FImage =
            Resampler::resize(black_box(&img_4k), 1920, 1080, ResampleFilter::Lanczos3).unwrap();
        let lanczos_4k_ms: f64 = t_l.elapsed().as_nanos() as f64 / 1.0e6;
        black_box(&l_out);
        let t_b: Instant = Instant::now();
        let b_out: Rgba32FImage =
            Resampler::resize(black_box(&img_4k), 1920, 1080, ResampleFilter::Bicubic).unwrap();
        let bicubic_4k_ms: f64 = t_b.elapsed().as_nanos() as f64 / 1.0e6;
        black_box(&b_out);
        let t_c: Instant = Instant::now();
        let conv_out: Rgba32FImage = WorkingColorSpace::LinearSrgb
            .convert_image(black_box(&img_4k), WorkingColorSpace::DisplayP3);
        let conv_4k_ms: f64 = t_c.elapsed().as_nanos() as f64 / 1.0e6;
        black_box(&conv_out);
        let img_2k: Rgba32FImage = Rgba32FImage::from_pixel(2048, 1024, Rgba([0.4, 0.6, 0.2, 1.0]));
        let rot: [[f64; 3]; 3] =
            Resampler::affine_matrix((1024.0, 512.0), (12.0, -8.0), (1.0, 1.0), 18.0, (0.0, 0.0));
        let _: Rgba32FImage =
            Resampler::warp_affine(&img_2k, rot, 2048, 1024, ResampleFilter::Bicubic).unwrap();
        let t_w: Instant = Instant::now();
        let w_out: Rgba32FImage =
            Resampler::warp_affine(black_box(&img_2k), rot, 2048, 1024, ResampleFilter::Bicubic)
                .unwrap();
        let warp_2k_ms: f64 = t_w.elapsed().as_nanos() as f64 / 1.0e6;
        black_box(&w_out);
        println!(
            "[bench:4k-2k] convert_image 4K: {:.2}ms | resize 4K->1080p Lanczos3: {:.2}ms, Bicubic: {:.2}ms | warp_affine 2K Bicubic: {:.2}ms",
            conv_4k_ms, lanczos_4k_ms, bicubic_4k_ms, warp_2k_ms,
        );
    }
}

fn oracle_downscale_half(image: &Rgba32FImage) -> Rgba32FImage {
    let sw: u32 = image.width();
    let sh: u32 = image.height();
    let dw: u32 = (sw / 2).max(1);
    let dh: u32 = (sh / 2).max(1);
    let mut out: Rgba32FImage = Rgba32FImage::new(dw, dh);
    for dy in 0..dh {
        let y0: u32 = dy * 2;
        let y1: u32 = if dy + 1 == dh { sh } else { y0 + 2 };
        for dx in 0..dw {
            let x0: u32 = dx * 2;
            let x1: u32 = if dx + 1 == dw { sw } else { x0 + 2 };
            let mut r_sum: f64 = 0.0;
            let mut g_sum: f64 = 0.0;
            let mut b_sum: f64 = 0.0;
            let mut a_sum: f64 = 0.0;
            let mut count: f64 = 0.0;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p: [f32; 4] = image.get_pixel(sx, sy).0;
                    let a: f64 = f64::from(p[3]);
                    r_sum += f64::from(p[0]) * a;
                    g_sum += f64::from(p[1]) * a;
                    b_sum += f64::from(p[2]) * a;
                    a_sum += a;
                    count += 1.0;
                }
            }
            let out_a: f32 = (a_sum / count) as f32;
            let px: [f32; 4] = if a_sum > 1.0e-7 {
                [
                    (r_sum / a_sum) as f32,
                    (g_sum / a_sum) as f32,
                    (b_sum / a_sum) as f32,
                    out_a,
                ]
            } else {
                [0.0; 4]
            };
            out.put_pixel(dx, dy, Rgba(px));
        }
    }
    out
}

#[test]
fn downscale_half_rgba_matches_exact_2x2_premul_oracle_across_even_and_odd_sizes() {
    for (w, h) in [(16u32, 12u32), (15, 11), (1, 5), (5, 1), (1, 1), (34, 22)] {
        let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let a: f32 = if (x + y) % 5 == 0 {
                    0.0
                } else {
                    (((x * 7 + y * 13) % 100) as f32) / 99.0
                };
                img.put_pixel(
                    x,
                    y,
                    Rgba([
                        (x as f32 + 1.0) / (w as f32 + 1.0),
                        (y as f32 + 1.0) / (h as f32 + 1.0),
                        ((x * y) % 17) as f32 / 16.0,
                        a,
                    ]),
                );
            }
        }
        let got: Rgba32FImage = Resampler::downscale_half_rgba(&img).unwrap();
        let expected: Rgba32FImage = oracle_downscale_half(&img);
        assert_eq!(got.dimensions(), expected.dimensions());
        for y in 0..got.height() {
            for x in 0..got.width() {
                let gp: [f32; 4] = got.get_pixel(x, y).0;
                let ep: [f32; 4] = expected.get_pixel(x, y).0;
                for c in 0..4 {
                    assert!(
                        (gp[c] - ep[c]).abs() < 1.0e-5,
                        "downscale ({w}x{h}) mismatch at ({x},{y})[{c}]: got={} exp={}",
                        gp[c],
                        ep[c]
                    );
                }
            }
        }
    }
    let mut fringe: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.0, 0.0, 0.0, 0.0]));
    fringe.put_pixel(0, 0, Rgba([1.0, 0.0, 0.0, 1.0]));
    let down_fringe: Rgba32FImage = Resampler::downscale_half_rgba(&fringe).unwrap();
    let p: [f32; 4] = down_fringe.get_pixel(0, 0).0;
    assert!((p[0] - 1.0).abs() < 1.0e-6);
    assert!((p[1]).abs() < 1.0e-6);
    assert!((p[3] - 0.25).abs() < 1.0e-6);
    let mut bad_odd: Rgba32FImage = Rgba32FImage::from_pixel(5, 5, Rgba([0.5, 0.5, 0.5, 1.0]));
    bad_odd.put_pixel(4, 4, Rgba([f32::NAN, 0.5, 0.5, 1.0]));
    assert!(Resampler::downscale_half_rgba(&bad_odd).is_err());
}

#[test]
fn warp_mesh_grid_matches_identity_affine_and_smooth_displacement_oracles() {
    let w: u32 = 48;
    let h: u32 = 32;
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            img.put_pixel(
                x,
                y,
                Rgba([
                    x as f32 / w as f32,
                    y as f32 / h as f32,
                    ((x * 3 + y * 5) % 29) as f32 / 28.0,
                    if x >= 4 && x < w - 4 && y >= 4 && y < h - 4 {
                        1.0
                    } else {
                        0.6
                    },
                ]),
            );
        }
    }
    let zero_grid: Vec<[f32; 2]> = vec![[0.0, 0.0]; 5 * 4];
    for filter in [
        ResampleFilter::Nearest,
        ResampleFilter::Bilinear,
        ResampleFilter::Bicubic,
        ResampleFilter::Lanczos3,
    ] {
        let ident: Rgba32FImage =
            Resampler::warp_mesh_grid(&img, &zero_grid, 5, 4, filter).unwrap();
        for y in 2..(h - 2) {
            for x in 2..(w - 2) {
                for c in 0..4 {
                    assert!(
                        (ident.get_pixel(x, y).0[c] - img.get_pixel(x, y).0[c]).abs() < 1.0e-5,
                        "identity mesh mismatch for {:?} at ({x},{y})[{c}]",
                        filter
                    );
                }
            }
        }
    }
    let shift: [f32; 2] = [3.5, -2.25];
    let shift_grid: Vec<[f32; 2]> = vec![shift; 5 * 4];
    let affine_mat: [[f64; 3]; 3] = [
        [1.0, 0.0, -f64::from(shift[0])],
        [0.0, 1.0, -f64::from(shift[1])],
        [0.0, 0.0, 1.0],
    ];
    for filter in [ResampleFilter::Bilinear, ResampleFilter::Bicubic] {
        let mesh_out: Rgba32FImage =
            Resampler::warp_mesh_grid(&img, &shift_grid, 5, 4, filter).unwrap();
        let affine_out: Rgba32FImage =
            Resampler::warp_affine(&img, affine_mat, w, h, filter).unwrap();
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    assert!(
                        (mesh_out.get_pixel(x, y).0[c] - affine_out.get_pixel(x, y).0[c]).abs()
                            < 1.0e-4,
                        "uniform shift mismatch {:?} at ({x},{y})[{c}]",
                        filter
                    );
                }
            }
        }
    }
    let cols: usize = 6;
    let rows: usize = 5;
    let mut wave_grid: Vec<[f32; 2]> = Vec::with_capacity(cols * rows);
    for gy in 0..rows {
        for gx in 0..cols {
            let u: f32 = gx as f32 / (cols - 1) as f32;
            let v: f32 = gy as f32 / (rows - 1) as f32;
            wave_grid.push([(v * PI * 2.0).sin() * 2.0, (u * PI * 2.0).cos() * 1.5]);
        }
    }
    let warped: Rgba32FImage =
        Resampler::warp_mesh_grid(&img, &wave_grid, cols, rows, ResampleFilter::Bicubic).unwrap();
    assert!(warped.as_raw().iter().all(|v: &f32| v.is_finite()));
    assert!(
        Resampler::warp_mesh_grid(&img, &zero_grid[..4], 1, 4, ResampleFilter::Bilinear).is_err()
    );
    assert!(
        Resampler::warp_mesh_grid(&img, &zero_grid[..4], 5, 4, ResampleFilter::Bilinear).is_err()
    );
    let mut nan_grid: Vec<[f32; 2]> = vec![[0.0, 0.0]; 4];
    nan_grid[2][0] = f32::NAN;
    assert!(Resampler::warp_mesh_grid(&img, &nan_grid, 2, 2, ResampleFilter::Bilinear).is_err());
}

#[test]
fn resample_wave2_perf_benchmark() {
    let (w4, h4): (u32, u32) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (3840, 2160)
    };
    let img4k: Rgba32FImage = Rgba32FImage::from_fn(w4, h4, |x: u32, y: u32| {
        Rgba([
            (x % 256) as f32 / 255.0,
            (y % 256) as f32 / 255.0,
            ((x + y) % 256) as f32 / 255.0,
            1.0,
        ])
    });
    let _warm: Rgba32FImage = Resampler::downscale_half_rgba(&img4k).unwrap();
    let t0: Instant = Instant::now();
    let mip: Rgba32FImage = Resampler::downscale_half_rgba(black_box(&img4k)).unwrap();
    let mip_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(mip.dimensions(), (w4 / 2, h4 / 2));
    let (w2, h2): (u32, u32) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (2048, 1080)
    };
    let img2k: Rgba32FImage = Rgba32FImage::from_fn(w2, h2, |x: u32, y: u32| {
        Rgba([(x % 256) as f32 / 255.0, (y % 256) as f32 / 255.0, 0.5, 1.0])
    });
    let grid: Vec<[f32; 2]> = (0..16 * 12)
        .map(|i: usize| {
            let f: f32 = i as f32 * 0.1;
            [f.sin() * 4.0, f.cos() * 3.0]
        })
        .collect();
    let t1: Instant = Instant::now();
    let mesh_bi: Rgba32FImage =
        Resampler::warp_mesh_grid(black_box(&img2k), &grid, 16, 12, ResampleFilter::Bilinear)
            .unwrap();
    let mesh_bi_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let t2: Instant = Instant::now();
    let mesh_bc: Rgba32FImage =
        Resampler::warp_mesh_grid(black_box(&img2k), &grid, 16, 12, ResampleFilter::Bicubic)
            .unwrap();
    let mesh_bc_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(mesh_bi.dimensions(), (w2, h2));
    assert_eq!(mesh_bc.dimensions(), (w2, h2));
    println!(
        "[bench:resample-w2] downscale_half {}x{}: {:.2}ms | warp_mesh {}x{} Bilinear: {:.2}ms, Bicubic: {:.2}ms",
        w4, h4, mip_ms, w2, h2, mesh_bi_ms, mesh_bc_ms,
    );
}
