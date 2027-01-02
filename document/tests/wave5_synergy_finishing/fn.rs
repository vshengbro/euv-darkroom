use super::*;

fn max_rgba_diff(a: &Rgba32FImage, b: &Rgba32FImage) -> f32 {
    assert_eq!(a.dimensions(), b.dimensions());
    a.as_raw()
        .iter()
        .zip(b.as_raw().iter())
        .map(|(x, y): (&f32, &f32)| (x - y).abs())
        .fold(0.0_f32, f32::max)
}

fn brute_force_disk_mask(mask: &[f32], w: usize, h: usize, radius: i32, dilate: bool) -> Vec<f32> {
    let r2: i32 = radius * radius;
    let mut out: Vec<f32> = vec![0.0; w * h];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc: f32 = if dilate { 0.0 } else { 1.0 };
            let y0: i32 = (y - radius).max(0);
            let y1: i32 = (y + radius).min(h as i32 - 1);
            let x0: i32 = (x - radius).max(0);
            let x1: i32 = (x + radius).min(w as i32 - 1);
            for sy in y0..=y1 {
                let dy: i32 = sy - y;
                for sx in x0..=x1 {
                    let dx: i32 = sx - x;
                    if dx * dx + dy * dy <= r2 {
                        let v: f32 = mask[sy as usize * w + sx as usize];
                        if dilate {
                            acc = acc.max(v);
                        } else {
                            acc = acc.min(v);
                        }
                    }
                }
            }
            out[y as usize * w + x as usize] = acc;
        }
    }
    out
}

fn brute_force_rect_morph(img: &Rgba32FImage, radius: i32, dilate: bool) -> Rgba32FImage {
    let (w, h): (u32, u32) = img.dimensions();
    let all_opaque: bool = img.pixels().all(|p: &Rgba<f32>| p.0[3] == 1.0);
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut best: [f32; 4] = if dilate {
                [f32::NEG_INFINITY; 4]
            } else {
                [f32::INFINITY; 4]
            };
            let y0: i32 = (y - radius).max(0);
            let y1: i32 = (y + radius).min(h as i32 - 1);
            let x0: i32 = (x - radius).max(0);
            let x1: i32 = (x + radius).min(w as i32 - 1);
            for sy in y0..=y1 {
                for sx in x0..=x1 {
                    let px: [f32; 4] = img.get_pixel(sx as u32, sy as u32).0;
                    let sample: [f32; 4] = if all_opaque {
                        px
                    } else {
                        [px[0] * px[3], px[1] * px[3], px[2] * px[3], px[3]]
                    };
                    for c in 0..4 {
                        best[c] = if dilate {
                            best[c].max(sample[c])
                        } else {
                            best[c].min(sample[c])
                        };
                    }
                }
            }
            let res: [f32; 4] = if all_opaque {
                [best[0], best[1], best[2], 1.0]
            } else if best[3] <= 1.0e-6 {
                [0.0; 4]
            } else {
                [
                    best[0] / best[3],
                    best[1] / best[3],
                    best[2] / best[3],
                    best[3].clamp(0.0, 1.0),
                ]
            };
            out.put_pixel(x as u32, y as u32, Rgba(res));
        }
    }
    out
}

fn reference_bokeh_kernel(radius: f32, blades: u32, rotation_deg: f32) -> (Vec<f64>, usize) {
    let r_int: usize = radius.ceil().max(1.0) as usize;
    let k: usize = 2 * r_int + 1;
    let r_f64: f64 = f64::from(radius);
    let rot: f64 = f64::from(rotation_deg).to_radians();
    let cos_r: f64 = rot.cos();
    let sin_r: f64 = rot.sin();
    let sector: f64 = if blades >= 3 {
        (2.0 * PI) / f64::from(blades)
    } else {
        0.0
    };
    let inradius: f64 = if blades >= 3 {
        r_f64 * (PI / f64::from(blades)).cos()
    } else {
        r_f64
    };
    let mut ker: Vec<f64> = vec![0.0; k * k];
    let mut sum: f64 = 0.0;
    for ky in 0..k {
        for kx in 0..k {
            let mut hits: f64 = 0.0;
            for sy in 0..4 {
                let dy: f64 = (ky as f64 - r_int as f64) + ((sy as f64 + 0.5) / 4.0 - 0.5);
                for sx in 0..4 {
                    let dx: f64 = (kx as f64 - r_int as f64) + ((sx as f64 + 0.5) / 4.0 - 0.5);
                    let inside: bool = if blades == 0 {
                        dx * dx + dy * dy <= r_f64 * r_f64
                    } else {
                        let rx: f64 = dx * cos_r + dy * sin_r;
                        let ry: f64 = -dx * sin_r + dy * cos_r;
                        let dist: f64 = rx.hypot(ry);
                        if dist <= 1.0e-12 {
                            true
                        } else {
                            let ang: f64 = ry.atan2(rx);
                            let folded: f64 =
                                ((ang + 0.5 * sector).rem_euclid(sector)) - 0.5 * sector;
                            dist * folded.cos() <= inradius
                        }
                    };
                    if inside {
                        hits += 1.0;
                    }
                }
            }
            let w_val: f64 = hits / 16.0;
            ker[ky * k + kx] = w_val;
            sum += w_val;
        }
    }
    if sum > 0.0 {
        for slot in &mut ker {
            *slot /= sum;
        }
    }
    (ker, k)
}

fn spatial_convolve_opaque_oracle(
    img: &Rgba32FImage,
    radius: f32,
    blades: u32,
    rotation_deg: f32,
) -> Rgba32FImage {
    let (w, h): (u32, u32) = img.dimensions();
    let (ker, k): (Vec<f64>, usize) = reference_bokeh_kernel(radius, blades, rotation_deg);
    let half: i32 = (k / 2) as i32;
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc: [f64; 3] = [0.0; 3];
            for ky in 0..k as i32 {
                let sy: u32 = (y + ky - half).clamp(0, h as i32 - 1) as u32;
                for kx in 0..k as i32 {
                    let sx: u32 = (x + kx - half).clamp(0, w as i32 - 1) as u32;
                    let w_val: f64 = ker[ky as usize * k + kx as usize];
                    if w_val > 0.0 {
                        let px: [f32; 4] = img.get_pixel(sx, sy).0;
                        for c in 0..3 {
                            acc[c] += f64::from(px[c]) * w_val;
                        }
                    }
                }
            }
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([acc[0] as f32, acc[1] as f32, acc[2] as f32, 1.0]),
            );
        }
    }
    out
}

#[test]
fn edt_stroke_glow_bevel_and_selection_morphology_match_exact_euclidean_oracles() {
    let w: u32 = 96;
    let h: u32 = 80;
    let base: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([0.4, 0.5, 0.6, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::Rect(28, 22, 26, 20)).unwrap();
    let initial: Vec<f32> = doc.selection().unwrap().to_vec();
    doc.edit(Edit::ExpandSelection(16)).unwrap();
    let expanded: &[f32] = doc.selection().unwrap();
    let exp_ref: Vec<f32> = brute_force_disk_mask(&initial, w as usize, h as usize, 16, true);
    assert_eq!(expanded, exp_ref.as_slice());
    let mut doc_c: Document =
        Document::new(Rgba32FImage::from_pixel(w, h, Rgba([0.4, 0.5, 0.6, 1.0]))).unwrap();
    doc_c.edit(Edit::Rect(16, 14, 52, 46)).unwrap();
    let c_init: Vec<f32> = doc_c.selection().unwrap().to_vec();
    doc_c.edit(Edit::ContractSelection(8)).unwrap();
    let contracted: &[f32] = doc_c.selection().unwrap();
    let con_ref: Vec<f32> = brute_force_disk_mask(&c_init, w as usize, h as usize, 8, false);
    assert_eq!(contracted, con_ref.as_slice());
    let shape: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        if (48..80).contains(&x) && (44..84).contains(&y) {
            Rgba([0.2, 0.3, 0.4, 1.0])
        } else {
            Rgba([0.0; 4])
        }
    });
    let mut st_doc: Document = Document::new(shape.clone()).unwrap();
    st_doc
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke_position(
            40,
            StrokePosition::Outside,
            [1.0, 0.0, 0.0, 1.0],
        ))))
        .unwrap();
    let full: Rgba32FImage = st_doc.render();
    assert!(full.get_pixel(8, 64).0[0] > 0.99);
    assert_eq!(full.get_pixel(7, 64).0[3], 0.0);
    assert!(full.get_pixel(20, 16).0[0] > 0.99);
    assert_eq!(full.get_pixel(19, 15).0[3], 0.0);
    let region: Rgba32FImage = st_doc.render_region(12, 12, 48, 48).unwrap();
    for ry in 0..48 {
        for rx in 0..48 {
            assert_eq!(
                region.get_pixel(rx, ry).0,
                full.get_pixel(12 + rx, 12 + ry).0
            );
        }
    }
    let mut fx_doc: Document = Document::new(shape).unwrap();
    let mut style: LayerStyle = LayerStyle::with_outer_glow(12, 1.5, [1.0, 0.9, 0.2, 0.9]);
    style.set_inner_glow(Some(InnerGlowStyle::new(
        10,
        0.0,
        [0.1, 0.9, 1.0, 0.8],
        Blend::Screen,
        false,
    )));
    style.set_bevel_emboss(Some(BevelEmbossStyle::inner_bevel(
        3.0,
        8,
        [1.0, 1.0, 1.0, 0.9],
        [0.0, 0.0, 0.0, 0.9],
    )));
    fx_doc.edit(Edit::SetLayerStyle(Some(style))).unwrap();
    let fx_full: Rgba32FImage = fx_doc.render();
    let fx_reg: Rgba32FImage = fx_doc.render_region(36, 32, 56, 60).unwrap();
    for ry in 0..60 {
        for rx in 0..56 {
            assert_eq!(
                fx_reg.get_pixel(rx, ry).0,
                fx_full.get_pixel(36 + rx, 32 + ry).0
            );
        }
    }
    assert!(fx_full.get_pixel(42, 64).0[3] > 0.1);
    assert!(fx_full.get_pixel(50, 46).0[0] > fx_full.get_pixel(77, 81).0[0] + 0.05);
}

#[test]
fn guided_filter_edge_refine_focus_area_magic_wand_and_flood_fill_match_oracles() {
    let step_img: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, _y: u32| {
        if x < 32 {
            Rgba([0.9, 0.9, 0.9, 1.0])
        } else {
            Rgba([0.05, 0.05, 0.05, 1.0])
        }
    });
    let mut doc: Document = Document::new(step_img).unwrap();
    doc.edit(Edit::Rect(0, 0, 35, 48)).unwrap();
    doc.edit(Edit::EdgeRefineSelection(3, 1.0e-3)).unwrap();
    let sel: &[f32] = doc.selection().unwrap();
    assert!(sel[24 * 64 + 30] > 0.90);
    assert!(sel[24 * 64 + 34] < 0.20);
    assert!(sel[24 * 64 + 60] < 0.01);
    let focus_img: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
        if x < 32 {
            let v: f32 = if ((x + y) & 1) == 0 { 0.9 } else { 0.1 };
            Rgba([v, v, v, 1.0])
        } else {
            Rgba([0.5, 0.5, 0.5, 1.0])
        }
    });
    let mut fdoc: Document = Document::new(focus_img).unwrap();
    fdoc.edit(Edit::SelectFocusArea(0.35, 0.2, SelectionOp::Replace))
        .unwrap();
    let fsel: &[f32] = fdoc.selection().unwrap();
    assert!(fsel[24 * 64 + 12] > 0.8);
    assert!(fsel[24 * 64 + 52] < 0.1);
    let islands: Rgba32FImage = Rgba32FImage::from_fn(40, 24, |x: u32, _y: u32| {
        if !(16..24).contains(&x) {
            Rgba([0.2, 0.6, 0.9, 1.0])
        } else {
            Rgba([0.9, 0.1, 0.1, 1.0])
        }
    });
    let mut wdoc: Document = Document::new(islands.clone()).unwrap();
    wdoc.edit(Edit::MagicWand(
        (4, 12),
        0.05,
        true,
        false,
        SelectionOp::Replace,
    ))
    .unwrap();
    let wsel: &[f32] = wdoc.selection().unwrap();
    assert_eq!(wsel[12 * 40 + 4], 1.0);
    assert_eq!(wsel[12 * 40 + 20], 0.0);
    assert_eq!(wsel[12 * 40 + 30], 0.0);
    let mut bdoc: Document = Document::new(islands).unwrap();
    bdoc.edit(Edit::FloodFill(
        (4, 12),
        [0.0, 1.0, 0.0, 1.0],
        0.05,
        true,
        1.0,
        Blend::Normal,
    ))
    .unwrap();
    assert!((bdoc.active_image().get_pixel(4, 12).0[1] - 1.0).abs() < 1.0e-5);
    assert!((bdoc.active_image().get_pixel(30, 12).0[2] - 0.9).abs() < 1.0e-5);
}

#[test]
fn lens_blur_fft_matches_direct_spatial_convolution_oracle_and_smart_v4() {
    let w: u32 = 48;
    let h: u32 = 40;
    let img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let base_r: f32 = 0.1 + 0.4 * (x as f32 / w as f32);
        let base_g: f32 = 0.2 + 0.3 * (y as f32 / h as f32);
        let base_b: f32 = 0.3;
        if x == 24 && y == 20 {
            Rgba([4.0, 3.0, 2.0, 1.0])
        } else {
            Rgba([base_r, base_g, base_b, 1.0])
        }
    });
    for (blades, rot) in [(0_u32, 0.0_f32), (6_u32, 15.0_f32)] {
        let oracle: Rgba32FImage = spatial_convolve_opaque_oracle(&img, 5.0, blades, rot);
        let mut doc: Document = Document::new(img.clone()).unwrap();
        doc.edit(Edit::LensBlur(5.0, blades, rot, 0.0, 1.0))
            .unwrap();
        let err: f32 = max_rgba_diff(doc.active_image(), &oracle);
        assert!(
            err < 2.0e-3,
            "lens blur FFT vs spatial oracle blades={blades} err={err}"
        );
    }
    let mut id_doc: Document = Document::new(img.clone()).unwrap();
    id_doc.edit(Edit::LensBlur(0.0, 6, 0.0, 0.5, 0.8)).unwrap();
    assert_eq!(id_doc.active_image().as_raw(), img.as_raw());
    let mut spec_off: Document = Document::new(img.clone()).unwrap();
    spec_off
        .edit(Edit::LensBlur(4.0, 6, 0.0, 0.0, 1.0))
        .unwrap();
    let mut spec_on: Document = Document::new(img.clone()).unwrap();
    spec_on.edit(Edit::LensBlur(4.0, 6, 0.0, 0.8, 1.0)).unwrap();
    assert!(
        spec_on.active_image().get_pixel(24, 20).0[0]
            > spec_off.active_image().get_pixel(24, 20).0[0] + 0.05
    );
    let solid: [f32; 4] = [0.75, 0.35, 0.15, 1.0];
    let cutout: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        if (14..34).contains(&x) && (14..34).contains(&y) {
            Rgba(solid)
        } else {
            Rgba([0.0; 4])
        }
    });
    let mut alpha_doc: Document = Document::new(cutout).unwrap();
    alpha_doc
        .edit(Edit::LensBlur(5.0, 6, 0.0, 0.0, 1.0))
        .unwrap();
    let mut max_rgb_dev: f32 = 0.0;
    for px in alpha_doc.active_image().pixels() {
        assert!((0.0..=1.0).contains(&px.0[3]));
        if px.0[3] > 1.0e-3 {
            for c in 0..3 {
                max_rgb_dev = max_rgb_dev.max((px.0[c] - solid[c]).abs());
            }
        }
    }
    assert!(max_rgb_dev < 1.0e-3, "lens blur edge halo={max_rgb_dev}");
    let mut smart_doc: Document = Document::new(img.clone()).unwrap();
    smart_doc.edit(Edit::ConvertToSmartObject).unwrap();
    smart_doc
        .edit(Edit::AddSmartFilter(SmartFilter::enabled(
            SmartFilterKind::LensBlur {
                radius: 4.0,
                blades: 6,
                rotation_deg: 10.0,
                specular_brightness: 0.2,
                specular_threshold: 1.0,
            },
        )))
        .unwrap();
    let smart_render: Rgba32FImage = smart_doc.render();
    let bytes: Vec<u8> = smart_doc.encode().unwrap();
    let decoded: Document = Document::decode(&bytes).unwrap();
    assert_eq!(decoded.render().as_raw(), smart_render.as_raw());
    let mut bad: Document = Document::new(img).unwrap();
    assert!(bad.edit(Edit::LensBlur(-1.0, 0, 0.0, 0.0, 1.0)).is_err());
    assert!(bad.edit(Edit::LensBlur(33.0, 0, 0.0, 0.0, 1.0)).is_err());
    assert!(bad.edit(Edit::LensBlur(4.0, 2, 0.0, 0.0, 1.0)).is_err());
    assert!(bad.edit(Edit::LensBlur(4.0, 13, 0.0, 0.0, 1.0)).is_err());
    bad.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(bad.edit(Edit::LensBlur(4.0, 6, 0.0, 0.0, 1.0)).is_err());
}

#[test]
fn minimum_and_maximum_filters_match_brute_force_rect_oracle_and_smart_v4() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(47, 39, |x: u32, y: u32| {
        let r: f32 = ((x * 7 + y * 13) % 29) as f32 / 29.0;
        let g: f32 = ((x * 11 + y * 3) % 31) as f32 / 31.0;
        let b: f32 = ((x * 5 + y * 17) % 23) as f32 / 23.0;
        let a: f32 = if x > 3 && y > 3 { 1.0 } else { 0.4 };
        Rgba([r, g, b, a])
    });
    for radius in [0_u32, 1, 3, 7] {
        let min_ref: Rgba32FImage = brute_force_rect_morph(&img, radius as i32, false);
        let max_ref: Rgba32FImage = brute_force_rect_morph(&img, radius as i32, true);
        let mut d_min: Document = Document::new(img.clone()).unwrap();
        d_min.edit(Edit::MinimumFilter(radius)).unwrap();
        assert!(max_rgba_diff(d_min.active_image(), &min_ref) < 1.0e-6);
        let mut d_max: Document = Document::new(img.clone()).unwrap();
        d_max.edit(Edit::MaximumFilter(radius)).unwrap();
        assert!(max_rgba_diff(d_max.active_image(), &max_ref) < 1.0e-6);
    }
    let mut lock_doc: Document = Document::new(img.clone()).unwrap();
    lock_doc.edit(Edit::SetLockAlpha(true)).unwrap();
    lock_doc.edit(Edit::MaximumFilter(3)).unwrap();
    assert_eq!(lock_doc.active_image().get_pixel(1, 1).0[3], 0.4);
    let mut sdoc: Document = Document::new(img.clone()).unwrap();
    sdoc.edit(Edit::ConvertToSmartObject).unwrap();
    sdoc.edit(Edit::AddSmartFilter(SmartFilter::enabled(
        SmartFilterKind::Minimum { radius: 2 },
    )))
    .unwrap();
    sdoc.edit(Edit::AddSmartFilter(SmartFilter::enabled(
        SmartFilterKind::Maximum { radius: 2 },
    )))
    .unwrap();
    let expected: Rgba32FImage = sdoc.render();
    let decoded: Document = Document::decode(&sdoc.encode().unwrap()).unwrap();
    assert_eq!(decoded.render().as_raw(), expected.as_raw());
    let mut bad: Document = Document::new(img).unwrap();
    assert!(bad.edit(Edit::MinimumFilter(65)).is_err());
    assert!(bad.edit(Edit::MaximumFilter(65)).is_err());
}

#[test]
fn minimum_and_maximum_filters_ignore_hidden_rgb_under_transparent_pixels() {
    let fg: [f32; 4] = [0.3, 0.05, 0.05, 1.0];
    let hidden_cases: [[f32; 4]; 2] = [[1.0, 1.0, 1.0, 0.0], [0.1, 0.95, 0.85, 0.0]];
    for hidden_bg in hidden_cases {
        let img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
            if (12..36).contains(&x) && (12..36).contains(&y) {
                Rgba(fg)
            } else {
                Rgba(hidden_bg)
            }
        });
        for radius in [1_u32, 2, 8] {
            for is_max in [false, true] {
                let mut doc: Document = Document::new(img.clone()).unwrap();
                let edit: Edit = if is_max {
                    Edit::MaximumFilter(radius)
                } else {
                    Edit::MinimumFilter(radius)
                };
                doc.edit(edit).unwrap();
                let mut max_dev: f32 = 0.0;
                let mut visible_count: usize = 0;
                for px in doc.active_image().pixels() {
                    assert!((0.0..=1.0).contains(&px.0[3]));
                    if px.0[3] > 1.0e-6 {
                        visible_count += 1;
                        for c in 0..3 {
                            max_dev = max_dev.max((px.0[c] - fg[c]).abs());
                        }
                    } else {
                        assert_eq!(px.0, [0.0; 4]);
                    }
                }
                assert!(visible_count > 0);
                assert!(
                    max_dev < 1.0e-5,
                    "hidden RGB leak is_max={is_max} r={radius} bg={hidden_bg:?} max_dev={max_dev}"
                );
            }
        }
    }
}

#[test]
fn perspective_warp_identity_homography_oracle_zero_halo_and_mask_link() {
    let w: u32 = 64;
    let h: u32 = 48;
    let img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([
            x as f32 / (w - 1) as f32,
            y as f32 / (h - 1) as f32,
            0.5,
            1.0,
        ])
    });
    let id_quad: [(f32, f32); 4] = [
        (0.0, 0.0),
        ((w - 1) as f32, 0.0),
        ((w - 1) as f32, (h - 1) as f32),
        (0.0, (h - 1) as f32),
    ];
    for filter in [
        ResampleFilter::Nearest,
        ResampleFilter::Bilinear,
        ResampleFilter::Bicubic,
        ResampleFilter::Lanczos3,
    ] {
        let mut doc: Document = Document::new(img.clone()).unwrap();
        doc.edit(Edit::PerspectiveWarp {
            quad: id_quad,
            filter,
        })
        .unwrap();
        let err: f32 = max_rgba_diff(doc.active_image(), &img);
        assert!(
            err < 1.0e-5,
            "identity perspective warp filter={filter:?} err={err}"
        );
    }
    let solid: [f32; 4] = [0.85, 0.4, 0.15, 1.0];
    let solid_img: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba(solid));
    let trap_quad: [(f32, f32); 4] = [(12.0, 6.0), (51.0, 6.0), (59.0, 41.0), (4.0, 41.0)];
    for filter in [ResampleFilter::Bilinear, ResampleFilter::Bicubic] {
        let mut doc: Document = Document::new(solid_img.clone()).unwrap();
        doc.edit(Edit::PerspectiveWarp {
            quad: trap_quad,
            filter,
        })
        .unwrap();
        assert_eq!(doc.active_image().get_pixel(1, 1).0[3], 0.0);
        assert!(doc.active_image().get_pixel(32, 24).0[3] > 0.99);
        let mut max_rgb_dev: f32 = 0.0;
        for px in doc.active_image().pixels() {
            assert!((0.0..=1.0).contains(&px.0[3]));
            if px.0[3] > 1.0e-3 {
                for c in 0..3 {
                    max_rgb_dev = max_rgb_dev.max((px.0[c] - solid[c]).abs());
                }
            }
        }
        assert!(
            max_rgb_dev < 1.0e-4,
            "perspective warp edge halo filter={filter:?} dev={max_rgb_dev}"
        );
    }
    let mut mdoc: Document = Document::new(img.clone()).unwrap();
    mdoc.edit(Edit::Rect(0, 0, w, h)).unwrap();
    mdoc.edit(Edit::RevealSelection).unwrap();
    mdoc.edit(Edit::PerspectiveWarp {
        quad: trap_quad,
        filter: ResampleFilter::Bilinear,
    })
    .unwrap();
    let warped_mask: &[f32] = mdoc.layers()[0].mask().unwrap();
    assert!(warped_mask[w as usize + 1] < 0.05);
    assert!(warped_mask[24 * w as usize + 32] > 0.95);
    let mut bad: Document = Document::new(img).unwrap();
    assert!(
        bad.edit(Edit::PerspectiveWarp {
            quad: [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)],
            filter: ResampleFilter::Bicubic,
        })
        .is_err()
    );
    assert!(
        bad.edit(Edit::PerspectiveWarp {
            quad: [(0.0, 0.0), (63.0, 0.0), (0.0, 47.0), (63.0, 47.0)],
            filter: ResampleFilter::Bicubic,
        })
        .is_err()
    );
    assert!(
        bad.edit(Edit::PerspectiveWarp {
            quad: [(f32::NAN, 0.0), (63.0, 0.0), (63.0, 47.0), (0.0, 47.0)],
            filter: ResampleFilter::Bicubic,
        })
        .is_err()
    );
    bad.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(
        bad.edit(Edit::PerspectiveWarp {
            quad: id_quad,
            filter: ResampleFilter::Bicubic,
        })
        .is_err()
    );
}

#[test]
fn match_color_oklab_stats_oracle_fade_controls_and_alpha_preservation() {
    let ref_col: [f32; 4] = [0.75, 0.45, 0.2, 1.0];
    let src_col: [f32; 4] = [0.15, 0.35, 0.65, 1.0];
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(32, 32, Rgba(ref_col))).unwrap();
    doc.edit(Edit::Add(
        "Target".into(),
        Rgba32FImage::from_fn(32, 32, |x: u32, _y: u32| {
            if x < 24 {
                Rgba(src_col)
            } else {
                Rgba([0.0; 4])
            }
        }),
    ))
    .unwrap();
    doc.edit(Edit::MatchColor {
        reference_layer: 0,
        luminance: 1.0,
        color_intensity: 1.0,
        fade: 0.0,
    })
    .unwrap();
    let matched: [f32; 4] = doc.active_image().get_pixel(8, 16).0;
    for c in 0..3 {
        assert!(
            (matched[c] - ref_col[c]).abs() < 1.0e-3,
            "solid match mismatch c={c}: got={} exp={}",
            matched[c],
            ref_col[c]
        );
    }
    assert_eq!(doc.active_image().get_pixel(28, 16).0, [0.0; 4]);
    let tex_ref: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let t: f32 = (x + y) as f32 / 62.0;
        Rgba([0.4 + 0.5 * t, 0.25 + 0.35 * t, 0.1 + 0.15 * t, 1.0])
    });
    let tex_src: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let t: f32 = (x + y) as f32 / 62.0;
        Rgba([0.1 + 0.2 * t, 0.2 + 0.2 * t, 0.4 + 0.4 * t, 1.0])
    });
    let mut self_doc: Document = Document::new(tex_src.clone()).unwrap();
    self_doc
        .edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 1.0,
            color_intensity: 1.0,
            fade: 0.0,
        })
        .unwrap();
    assert!(max_rgba_diff(self_doc.active_image(), &tex_src) < 1.0e-4);
    let mut fade_doc: Document = Document::new(tex_ref.clone()).unwrap();
    fade_doc
        .edit(Edit::Add("Src".into(), tex_src.clone()))
        .unwrap();
    fade_doc
        .edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 1.5,
            color_intensity: 0.2,
            fade: 1.0,
        })
        .unwrap();
    assert!(max_rgba_diff(fade_doc.active_image(), &tex_src) < 1.0e-5);
    let mut gray_doc: Document = Document::new(tex_ref.clone()).unwrap();
    gray_doc
        .edit(Edit::Add("Src".into(), tex_src.clone()))
        .unwrap();
    gray_doc
        .edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 1.0,
            color_intensity: 0.0,
            fade: 0.0,
        })
        .unwrap();
    let gpx: [f32; 4] = gray_doc.active_image().get_pixel(16, 16).0;
    assert!((gpx[0] - gpx[1]).abs() < 2.0e-3 && (gpx[1] - gpx[2]).abs() < 2.0e-3);
    let mut bright_doc: Document = Document::new(tex_ref.clone()).unwrap();
    bright_doc
        .edit(Edit::Add("Src".into(), tex_src.clone()))
        .unwrap();
    bright_doc
        .edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 1.4,
            color_intensity: 1.0,
            fade: 0.0,
        })
        .unwrap();
    let mut dark_doc: Document = Document::new(tex_ref).unwrap();
    dark_doc.edit(Edit::Add("Src".into(), tex_src)).unwrap();
    dark_doc
        .edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 0.6,
            color_intensity: 1.0,
            fade: 0.0,
        })
        .unwrap();
    assert!(
        bright_doc.active_image().get_pixel(16, 16).0[0]
            > dark_doc.active_image().get_pixel(16, 16).0[0] + 0.1
    );
    assert!(
        dark_doc
            .edit(Edit::MatchColor {
                reference_layer: 9,
                luminance: 1.0,
                color_intensity: 1.0,
                fade: 0.0,
            })
            .is_err()
    );
    assert!(
        dark_doc
            .edit(Edit::MatchColor {
                reference_layer: 0,
                luminance: 2.5,
                color_intensity: 1.0,
                fade: 0.0,
            })
            .is_err()
    );
    assert!(
        dark_doc
            .edit(Edit::MatchColor {
                reference_layer: 0,
                luminance: 1.0,
                color_intensity: 1.0,
                fade: 1.2,
            })
            .is_err()
    );
}

#[test]
fn export_artboards_and_export_slices_match_render_region_and_edge_clipping() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, _y: u32| {
        if x < 32 {
            Rgba([0.8, 0.2, 0.1, 0.5])
        } else {
            Rgba([0.1, 0.6, 0.9, 1.0])
        }
    });
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::AddArtboard(Artboard::new(
        1,
        "Hero".into(),
        32,
        8,
        24,
        24,
        None,
    )))
    .unwrap();
    doc.edit(Edit::AddArtboard(Artboard::new(
        2,
        "MatteCard".into(),
        0,
        0,
        16,
        16,
        Some([0.0, 0.0, 1.0, 1.0]),
    )))
    .unwrap();
    doc.edit(Edit::AddArtboard(Artboard::new(
        3,
        "OverlapLeft".into(),
        -4,
        0,
        12,
        12,
        None,
    )))
    .unwrap();
    doc.edit(Edit::AddSlice(Slice::new(
        1,
        "IconA".into(),
        36,
        12,
        16,
        16,
        String::new(),
    )))
    .unwrap();
    doc.edit(Edit::AddSlice(Slice::new(
        2,
        "ClipRight".into(),
        56,
        56,
        16,
        16,
        String::new(),
    )))
    .unwrap();
    let artboards: Vec<(String, Rgba32FImage)> = doc.export_artboards();
    assert_eq!(artboards.len(), 3);
    assert_eq!(artboards[0].0, "Hero");
    let hero_ref: Rgba32FImage = doc.render_region(32, 8, 24, 24).unwrap();
    assert_eq!(artboards[0].1.as_raw(), hero_ref.as_raw());
    assert_eq!(artboards[1].0, "MatteCard");
    let matte_px: [f32; 4] = artboards[1].1.get_pixel(4, 4).0;
    assert!((matte_px[0] - 0.4).abs() < 1.0e-4);
    assert!((matte_px[2] - 0.55).abs() < 1.0e-4);
    assert!((matte_px[3] - 1.0).abs() < 1.0e-4);
    assert_eq!(artboards[2].0, "OverlapLeft");
    assert_eq!(artboards[2].1.dimensions(), (12, 12));
    assert_eq!(artboards[2].1.get_pixel(0, 0).0, [0.0; 4]);
    assert!((artboards[2].1.get_pixel(4, 0).0[0] - 0.8).abs() < 1.0e-4);
    let slices: Vec<(String, Rgba32FImage)> = doc.export_slices();
    assert_eq!(slices.len(), 2);
    assert_eq!(slices[0].0, "IconA");
    assert_eq!(
        slices[0].1.as_raw(),
        doc.render_region(36, 12, 16, 16).unwrap().as_raw()
    );
    assert_eq!(slices[1].0, "ClipRight");
    assert_eq!(slices[1].1.dimensions(), (16, 16));
    assert_eq!(slices[1].1.get_pixel(12, 12).0, [0.0; 4]);
    assert!((slices[1].1.get_pixel(2, 2).0[2] - 0.9).abs() < 1.0e-4);
}

#[test]
fn wave5_extreme_hdr_and_edge_dim_fuzz() {
    for (w, h) in [(1_u32, 1_u32), (1, 7), (7, 1), (13, 17)] {
        let hdr: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
            let sign: f32 = if ((x + y) & 1) == 0 { 1.0 } else { -1.0 };
            Rgba([sign * 3.0e38, -sign * 2.5e38, 1.0e20, 1.0])
        });
        let mut doc: Document = Document::new(hdr.clone()).unwrap();
        doc.edit(Edit::LensBlur(3.0, 6, 12.0, 0.5, 1.0)).unwrap();
        assert!(
            doc.active_image()
                .as_raw()
                .iter()
                .all(|v: &f32| v.is_finite())
        );
        doc.edit(Edit::MinimumFilter(2)).unwrap();
        doc.edit(Edit::MaximumFilter(2)).unwrap();
        assert!(
            doc.active_image()
                .as_raw()
                .iter()
                .all(|v: &f32| v.is_finite())
        );
        let quad: [(f32, f32); 4] = [
            (0.0, 0.0),
            (w.saturating_sub(1) as f32, 0.0),
            (w.saturating_sub(1) as f32, h.saturating_sub(1) as f32),
            (0.0, h.saturating_sub(1) as f32),
        ];
        doc.edit(Edit::PerspectiveWarp {
            quad,
            filter: ResampleFilter::Bicubic,
        })
        .unwrap();
        assert!(
            doc.active_image()
                .as_raw()
                .iter()
                .all(|v: &f32| v.is_finite())
        );
        doc.edit(Edit::Add("Ref".into(), hdr)).unwrap();
        doc.edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 1.0,
            color_intensity: 1.0,
            fade: 0.25,
        })
        .unwrap();
        assert!(
            doc.active_image()
                .as_raw()
                .iter()
                .all(|v: &f32| v.is_finite())
        );
        doc.edit(Edit::AddArtboard(Artboard::new(
            1,
            "A".into(),
            0,
            0,
            w,
            h,
            None,
        )))
        .unwrap();
        doc.edit(Edit::AddSlice(Slice::new(
            1,
            "S".into(),
            0,
            0,
            w,
            h,
            String::new(),
        )))
        .unwrap();
        let abs_out: Vec<(String, Rgba32FImage)> = doc.export_artboards();
        let sls_out: Vec<(String, Rgba32FImage)> = doc.export_slices();
        assert_eq!(abs_out.len(), 1);
        assert_eq!(sls_out.len(), 1);
        assert!(abs_out[0].1.as_raw().iter().all(|v: &f32| v.is_finite()));
        assert!(sls_out[0].1.as_raw().iter().all(|v: &f32| v.is_finite()));
    }
}

#[test]
fn perf_benchmark_wave5_synergy_and_finishing() {
    let (w, h): (u32, u32) = if cfg!(debug_assertions) {
        (64, 64)
    } else {
        (1024, 1024)
    };
    let shape: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        if x >= w / 4 && x < 3 * w / 4 && y >= h / 4 && y < 3 * h / 4 {
            Rgba([0.3, 0.5, 0.7, 1.0])
        } else {
            Rgba([0.0; 4])
        }
    });
    let mut stroke_doc: Document = Document::new(shape).unwrap();
    let r_big: u32 = if cfg!(debug_assertions) { 8 } else { 48 };
    stroke_doc
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke_position(
            r_big,
            StrokePosition::Outside,
            [1.0, 0.2, 0.1, 1.0],
        ))))
        .unwrap();
    let t0: Instant = Instant::now();
    let _: Rgba32FImage = stroke_doc.render();
    let edt_stroke_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let photo: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let f: f32 = ((x ^ y) & 15) as f32 / 15.0;
        Rgba([0.2 + 0.5 * f, 0.3 + 0.3 * f, 0.4 + 0.2 * f, 1.0])
    });
    let mut sel_doc: Document = Document::new(photo.clone()).unwrap();
    sel_doc
        .edit(Edit::Rect(w / 4, h / 4, w / 2, h / 2))
        .unwrap();
    let t1: Instant = Instant::now();
    sel_doc
        .edit(Edit::ExpandSelection(if cfg!(debug_assertions) {
            8
        } else {
            32
        }))
        .unwrap();
    let edt_expand_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let t2: Instant = Instant::now();
    sel_doc.edit(Edit::EdgeRefineSelection(8, 1.0e-3)).unwrap();
    let guided_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let mut lens_doc: Document = Document::new(photo.clone()).unwrap();
    let lens_r: f32 = if cfg!(debug_assertions) { 4.0 } else { 16.0 };
    let t3: Instant = Instant::now();
    lens_doc
        .edit(Edit::LensBlur(lens_r, 6, 0.0, 0.0, 1.0))
        .unwrap();
    let lens_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    let mut morph_doc: Document = Document::new(photo.clone()).unwrap();
    let morph_r: u32 = if cfg!(debug_assertions) { 4 } else { 16 };
    let t4: Instant = Instant::now();
    morph_doc.edit(Edit::MaximumFilter(morph_r)).unwrap();
    let morph_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let mut pw_doc: Document = Document::new(photo.clone()).unwrap();
    let t5: Instant = Instant::now();
    pw_doc
        .edit(Edit::PerspectiveWarp {
            quad: [
                (w as f32 * 0.08, h as f32 * 0.05),
                (w as f32 * 0.92, h as f32 * 0.05),
                (w as f32 * 0.98, h as f32 * 0.95),
                (w as f32 * 0.02, h as f32 * 0.95),
            ],
            filter: ResampleFilter::Bicubic,
        })
        .unwrap();
    let pw_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    let mut mc_doc: Document = Document::new(photo.clone()).unwrap();
    mc_doc.edit(Edit::Add("Target".into(), photo)).unwrap();
    let t6: Instant = Instant::now();
    mc_doc
        .edit(Edit::MatchColor {
            reference_layer: 0,
            luminance: 1.0,
            color_intensity: 1.0,
            fade: 0.0,
        })
        .unwrap();
    let mc_ms: f64 = t6.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[ps-engine w5 bench] ({w}x{h}) edt_stroke_r{r_big}={edt_stroke_ms:.2}ms edt_expand={edt_expand_ms:.2}ms guided_refine={guided_ms:.2}ms lens_blur_fft_r{lens_r}={lens_ms:.2}ms max_van_herk_r{morph_r}={morph_ms:.2}ms persp_warp={pw_ms:.2}ms match_color={mc_ms:.2}ms"
    );
}
