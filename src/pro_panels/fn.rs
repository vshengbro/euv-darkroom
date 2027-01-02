use super::*;

/// Renders the commercial Pro Develop, Multi-Method Denoise, Filmic Tone Map and Lens Optics panel.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Commercial develop and optics controls.
pub(crate) fn pro_grade_panel(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let method_idx: Signal<usize> = Signal::new(0);
    let luma: Signal<f32> = Signal::new(0.45);
    let chroma: Signal<f32> = Signal::new(0.55);
    let detail: Signal<f32> = Signal::new(0.50);
    let k1: Signal<f32> = Signal::new(0.0);
    let vig: Signal<f32> = Signal::new(0.0);
    let angle: Signal<f32> = Signal::new(0.0);
    let texture: Signal<f32> = Signal::new(0.20);
    let clarity: Signal<f32> = Signal::new(0.15);
    let dehaze: Signal<f32> = Signal::new(0.10);
    let local_kind: Signal<usize> = Signal::new(0);
    let local_exp: Signal<f32> = Signal::new(0.35);
    let local_sat: Signal<f32> = Signal::new(0.15);
    let local_feather: Signal<f32> = Signal::new(0.40);
    let local_invert: Signal<bool> = Signal::new(false);
    let c_hi: Signal<f32> = Signal::new(0.0);
    let c_lt: Signal<f32> = Signal::new(0.15);
    let c_dk: Signal<f32> = Signal::new(-0.10);
    let c_sh: Signal<f32> = Signal::new(0.05);
    let cal_tint: Signal<f32> = Signal::new(0.0);
    let cal_r: Signal<f32> = Signal::new(0.08);
    let cal_g: Signal<f32> = Signal::new(0.0);
    let cal_b: Signal<f32> = Signal::new(-0.08);
    let film_pills: NodeId = dynamic(move || {
        let active_stock: Option<FilmStock> = d.extras.film_stock.get();
        vec![
            equal_row(vec![
                button(
                    PRO_FILM_PORTRA,
                    active_stock == Some(FilmStock::Portra400),
                    move || apply_film_stock(d, FilmStock::Portra400),
                ),
                button(
                    PRO_FILM_VELVIA,
                    active_stock == Some(FilmStock::Velvia50),
                    move || apply_film_stock(d, FilmStock::Velvia50),
                ),
            ]),
            equal_row(vec![
                button(
                    PRO_FILM_KODA,
                    active_stock == Some(FilmStock::Kodachrome64),
                    move || apply_film_stock(d, FilmStock::Kodachrome64),
                ),
                button(
                    PRO_FILM_CINESTILL,
                    active_stock == Some(FilmStock::Cinestill800T),
                    move || apply_film_stock(d, FilmStock::Cinestill800T),
                ),
            ]),
            equal_row(vec![
                button(
                    PRO_FILM_TRIX,
                    active_stock == Some(FilmStock::TriX400),
                    move || apply_film_stock(d, FilmStock::TriX400),
                ),
                button(
                    PRO_FILM_HP5,
                    active_stock == Some(FilmStock::IlfordHp5),
                    move || apply_film_stock(d, FilmStock::IlfordHp5),
                ),
            ]),
        ]
    });
    let cube_preview: NodeId = dynamic(move || {
        let preview: String = d.extras.cube_lut_preview.get();
        if preview.is_empty() {
            Vec::new()
        } else {
            vec![label(&preview)]
        }
    });
    let local_modes: &[&str] = match loc {
        StudioLocale::Zh => &PRO_LOCAL_MODES,
        StudioLocale::En => &PRO_LOCAL_MODES_EN,
    };
    let denoise_modes: &[&str] = match loc {
        StudioLocale::Zh => &PRO_DENOISE_MODES,
        StudioLocale::En => &PRO_DENOISE_MODES_EN,
    };
    vec![
        button(i18n::tr(loc, i18n::L_PRO_BACK), false, move || {
            d.extras.pro_grade.set(false);
        }),
        title(i18n::tr(loc, PRO_FILM_TITLE)),
        film_pills,
        equal_row(vec![
            button(i18n::tr(loc, PRO_ORTON_BTN), false, move || {
                run_isolated_photo_filter(
                    d,
                    i18n::t_untracked(d, PRO_ORTON_BTN),
                    |img: &Rgba32FImage| Develop::orton_glow(img, 8, 0.35, 0.15),
                );
            }),
            button(i18n::tr(loc, PRO_TILTSHIFT_BTN), false, move || {
                run_isolated_photo_filter(
                    d,
                    i18n::t_untracked(d, PRO_TILTSHIFT_BTN),
                    |img: &Rgba32FImage| Develop::tilt_shift_blur(img, 0.5, 0.25, 0.18, 8, 0.25),
                );
            }),
        ]),
        button(i18n::tr(loc, PRO_CUBE_BTN), true, move || {
            let mut adj: Adjustments = Adjustments::default();
            adj.set_texture(texture.get_untracked())
                .set_clarity(clarity.get_untracked())
                .set_dehaze(dehaze.get_untracked());
            let mut cal: CameraCalibration = CameraCalibration::default();
            cal.set_shadow_tint(cal_tint.get_untracked())
                .set_red_hue(cal_r.get_untracked())
                .set_green_hue(cal_g.get_untracked())
                .set_blue_hue(cal_b.get_untracked());
            let mut curve: ParametricCurve = ParametricCurve::default();
            curve
                .set_highlights(c_hi.get_untracked())
                .set_lights(c_lt.get_untracked())
                .set_darks(c_dk.get_untracked())
                .set_shadows(c_sh.get_untracked());
            let grade: ColorGrade = ColorGrade::default();
            let stock_opt: Option<(FilmStock, f32)> = d
                .extras
                .film_stock
                .get_untracked()
                .map(|st: FilmStock| (st, 0.85));
            match Develop::bake_lut_3d(&adj, &cal, &curve, &grade, stock_opt, 17) {
                Ok(lut) => {
                    let cube: String = Develop::export_cube_lut(&lut, PRO_CUBE_TITLE);
                    let size_line: &str = cube
                        .lines()
                        .find(|ln: &&str| ln.starts_with(PRO_CUBE_SIZE_PREFIX))
                        .unwrap_or(PRO_CUBE_SIZE_FALLBACK);
                    let snippet: String = format!("{size_line} · {PRO_CUBE_TITLE}");
                    let _: bool = d.extras.cube_lut_preview.set(snippet);
                    let msg: &str = i18n::t_untracked(d, PRO_CUBE_DONE);
                    d.message(msg);
                    show_toast(d, msg, EuvTone::Success);
                }
                Err(err) => d.message(&err),
            }
        }),
        cube_preview,
        title(i18n::tr(loc, PRO_PRESENCE_TITLE)),
        control(i18n::tr(loc, PRO_TEXTURE_LBL), texture, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CLARITY_LBL), clarity, -1.0, 1.0),
        control(i18n::tr(loc, PRO_DEHAZE_LBL), dehaze, -1.0, 1.0),
        button(i18n::tr(loc, i18n::L_PRESENCE_APPLY), false, move || {
            let mut adj: Adjustments = Adjustments::default();
            adj.set_texture(texture.get_untracked())
                .set_clarity(clarity.get_untracked())
                .set_dehaze(dehaze.get_untracked());
            d.filter(move |img: &Rgba32FImage| Develop::develop(img, &adj));
        }),
        title(i18n::tr(loc, PRO_LOCAL_TITLE)),
        tabs(local_modes, local_kind),
        control(i18n::tr(loc, PRO_LOCAL_EXP), local_exp, -2.0, 2.0),
        control(i18n::tr(loc, PRO_LOCAL_SAT), local_sat, -1.0, 1.0),
        control(i18n::tr(loc, PRO_LOCAL_FEATHER), local_feather, 0.0, 1.0),
        equal_row(vec![
            button(
                i18n::tr(loc, PRO_LOCAL_INVERT),
                local_invert.get(),
                move || {
                    let next: bool = !local_invert.get_untracked();
                    let _: bool = local_invert.set(next);
                },
            ),
            button(i18n::tr(loc, i18n::L_LOCAL_APPLY), true, move || {
                let feather: f32 = local_feather.get_untracked();
                let invert: bool = local_invert.get_untracked();
                let mask: LocalMask = match local_kind.get_untracked() {
                    1 => LocalMask::LinearGradient {
                        start_x: 0.0,
                        start_y: 0.0,
                        end_x: 0.0,
                        end_y: 0.7,
                        feather,
                        invert,
                        opacity: 1.0,
                    },
                    2 => LocalMask::LuminanceRange {
                        min_luma: 0.35,
                        max_luma: 1.0,
                        feather,
                        invert,
                        opacity: 1.0,
                    },
                    3 => LocalMask::ColorRange {
                        target_rgb: [0.6, 0.35, 0.2],
                        tolerance: 0.35,
                        feather,
                        invert,
                        opacity: 1.0,
                    },
                    _ => LocalMask::RadialGradient {
                        center_x: 0.5,
                        center_y: 0.5,
                        radius_x: 0.35,
                        radius_y: 0.35,
                        rotation_deg: 0.0,
                        feather,
                        invert,
                        opacity: 1.0,
                    },
                };
                let mut adj: Adjustments = Adjustments::default();
                adj.set_exposure(local_exp.get_untracked())
                    .set_saturation(local_sat.get_untracked());
                let mut local: LocalAdjustment = LocalAdjustment::default();
                local.set_mask(mask).set_adjustments(adj).set_enabled(true);
                d.filter(move |img: &Rgba32FImage| {
                    Develop::apply_local_adjustments(img, &[local.clone()])
                });
            }),
        ]),
        title(i18n::tr(loc, PRO_CURVE_TITLE)),
        control(i18n::tr(loc, PRO_CURVE_HI), c_hi, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CURVE_LT), c_lt, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CURVE_DK), c_dk, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CURVE_SH), c_sh, -1.0, 1.0),
        button(i18n::tr(loc, i18n::L_CURVE_APPLY), false, move || {
            let mut curve: ParametricCurve = ParametricCurve::default();
            curve
                .set_highlights(c_hi.get_untracked())
                .set_lights(c_lt.get_untracked())
                .set_darks(c_dk.get_untracked())
                .set_shadows(c_sh.get_untracked());
            d.filter(move |img: &Rgba32FImage| Develop::apply_tone_curve(img, &curve));
        }),
        title(i18n::tr(loc, PRO_CALIB_TITLE)),
        control(i18n::tr(loc, PRO_CALIB_TINT), cal_tint, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CALIB_RED), cal_r, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CALIB_GREEN), cal_g, -1.0, 1.0),
        control(i18n::tr(loc, PRO_CALIB_BLUE), cal_b, -1.0, 1.0),
        button(i18n::tr(loc, i18n::L_CALIB_APPLY), false, move || {
            let mut cal: CameraCalibration = CameraCalibration::default();
            cal.set_shadow_tint(cal_tint.get_untracked())
                .set_red_hue(cal_r.get_untracked())
                .set_green_hue(cal_g.get_untracked())
                .set_blue_hue(cal_b.get_untracked());
            d.filter(move |img: &Rgba32FImage| Develop::apply_camera_calibration(img, &cal));
        }),
        title(i18n::tr(loc, PRO_DENOISE_TITLE_PAIR)),
        tabs(denoise_modes, method_idx),
        control(i18n::tr(loc, PRO_DENOISE_LUMA_PAIR), luma, 0.0, 1.0),
        control(i18n::tr(loc, PRO_DENOISE_CHROMA_PAIR), chroma, 0.0, 1.0),
        control(i18n::tr(loc, PRO_DENOISE_DETAIL_PAIR), detail, 0.0, 1.0),
        button(i18n::tr(loc, PRO_DENOISE_APPLY_PAIR), true, move || {
            let method: DenoiseMethod = [
                DenoiseMethod::NonLocalMeans,
                DenoiseMethod::WaveletBayes,
                DenoiseMethod::GuidedFilter,
                DenoiseMethod::GaussianBilateral,
            ][method_idx.get_untracked().min(3)];
            let mut prof: DenoiseProfile = DenoiseProfile::default();
            prof.set_method(method)
                .set_luma_strength(luma.get_untracked())
                .set_chroma_strength(chroma.get_untracked())
                .set_detail_preserve(detail.get_untracked());
            d.filter(move |img: &Rgba32FImage| Develop::denoise_advanced(img, &prof));
        }),
        title(i18n::tr(loc, PRO_SHARP_TITLE_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, PRO_USM_PAIR), false, move || {
                let mut usm: UnsharpMask = UnsharpMask::default();
                usm.set_amount(1.1).set_radius(2).set_threshold(0.01);
                d.filter(move |img: &Rgba32FImage| Develop::unsharp_mask(img, &usm));
            }),
            button(i18n::tr(loc, PRO_HP_PAIR), false, move || {
                d.filter(|img: &Rgba32FImage| Develop::high_pass_sharpen(img, 3, 0.65));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, PRO_ACES_PAIR), false, move || {
                apply_tonemap(d, ToneMapOperator::Aces)
            }),
            button(i18n::tr(loc, PRO_AGX_PAIR), false, move || {
                apply_tonemap(d, ToneMapOperator::AgX)
            }),
            button(i18n::tr(loc, PRO_FILMIC_PAIR), false, move || {
                apply_tonemap(d, ToneMapOperator::Filmic)
            }),
            button(PRO_TONE_REINHARD, false, move || {
                apply_tonemap(d, ToneMapOperator::Reinhard)
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, PRO_SPLIT_PAIR), false, move || {
                let mut cg: ColorGrade = ColorGrade::default();
                let mut wheels: ColorWheels = ColorWheels::default();
                let mut sh: ColorWheel = ColorWheel::default();
                sh.set_hue_deg(212.0).set_saturation(0.16);
                let mut hi: ColorWheel = ColorWheel::default();
                hi.set_hue_deg(42.0).set_saturation(0.14);
                wheels.set_shadows(sh).set_highlights(hi);
                cg.set_wheels(wheels).set_tone_map(ToneMapOperator::AgX);
                d.filter(move |img: &Rgba32FImage| Develop::color_grade(img, &cg));
            }),
            button(i18n::tr(loc, PRO_GRAIN_PAIR), false, move || {
                let mut cg: ColorGrade = ColorGrade::default();
                let mut grain: FilmGrain = FilmGrain::default();
                grain.set_amount(0.22).set_roughness(0.5);
                cg.set_grain(grain);
                d.filter(move |img: &Rgba32FImage| Develop::color_grade(img, &cg));
            }),
        ]),
        title(i18n::tr(loc, PRO_OPTICS_TITLE_PAIR)),
        control(i18n::tr(loc, PRO_DISTORTION_PAIR), k1, -0.5, 0.5),
        control(i18n::tr(loc, PRO_VIGNETTE_PAIR), vig, -1.0, 1.0),
        control(i18n::tr(loc, PRO_STRAIGHTEN_PAIR), angle, -15.0, 15.0),
        button(i18n::tr(loc, PRO_LENS_APPLY_PAIR), false, move || {
            let mut lens: LensCorrection = LensCorrection::default();
            lens.set_k1(k1.get_untracked())
                .set_vignette_ev(vig.get_untracked())
                .set_angle_deg(angle.get_untracked());
            d.filter(move |img: &Rgba32FImage| Develop::lens_correct(img, &lens));
        }),
        button(i18n::tr(loc, PRO_ABE_PAIR), false, move || {
            d.change(|doc: &mut Document| {
                let flat: Rgba32FImage = Develop::extract_background_poly(doc.active_image(), 2)?;
                doc.edit(Edit::Filter(flat))?;
                Ok(DONE.into())
            });
        }),
        equal_row(vec![
            button(i18n::tr(loc, PRO_FOCUS_PAIR), false, move || {
                d.change(|doc: &mut Document| {
                    let refs: Vec<&Rgba32FImage> = doc.images();
                    if refs.len() < 2 {
                        return Err(NEED_TWO.into());
                    }
                    let out: Rgba32FImage = Develop::focus_stack(&refs, 3)?;
                    doc.edit(Edit::Stack(PRO_STACK_LABEL.into(), out))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, PRO_HDR_PAIR), false, move || {
                d.change(|doc: &mut Document| {
                    let refs: Vec<&Rgba32FImage> = doc.images();
                    if refs.len() < 2 {
                        return Err(NEED_TWO.into());
                    }
                    let offsets: Vec<f32> = (0..refs.len())
                        .map(|i: usize| (i as f32) - (refs.len() as f32 - 1.0) * 0.5)
                        .collect();
                    let out: Rgba32FImage = Develop::hdr_merge(&refs, &offsets)?;
                    doc.edit(Edit::Stack(PRO_STACK_LABEL.into(), out))?;
                    Ok(DONE.into())
                });
            }),
        ]),
    ]
}

/// Applies an analog [`FilmStock`] emulation onto the active layer and remembers it for `.cube` LUT baking.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `FilmStock` - Selected analog film stock profile.
fn apply_film_stock(d: Desk, stock: FilmStock) {
    let _: bool = d.extras.film_stock.set(Some(stock));
    d.filter(move |img: &Rgba32FImage| Develop::apply_film_emulation(img, stock, 0.85));
}

/// Applies one filmic tone-mapping operator via `Develop::color_grade`.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `ToneMapOperator` - Selected tone mapper.
fn apply_tonemap(d: Desk, op: ToneMapOperator) {
    let mut cg: ColorGrade = ColorGrade::default();
    cg.set_tone_map(op);
    d.filter(move |img: &Rgba32FImage| Develop::color_grade(img, &cg));
}

/// Renders the commercial Saved Channels, Multi-Stop Gradient, Free Transform and Canvas Size panel.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Extended Photoshop tools and transforms.
pub(crate) fn pro_tools_panel(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let chan_name: Signal<String> = Signal::new(PRO_DEFAULT_CHAN.to_owned());
    let scale_val: Signal<f32> = Signal::new(1.0);
    let rot_deg: Signal<f32> = Signal::new(0.0);
    let warp_px: Signal<f32> = Signal::new(8.0);
    let liq_modes: &[&str] = match loc {
        StudioLocale::Zh => &PRO_LIQUIFY_MODES,
        StudioLocale::En => &PRO_LIQUIFY_MODES_EN,
    };
    vec![
        button(i18n::tr(loc, i18n::L_PRO_BACK), false, move || {
            d.extras.pro_tools.set(false);
        }),
        title(i18n::tr(loc, PRO_AI_TOOLS_TITLE)),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_SELECT_SUBJECT), true, move || {
                d.edit(Edit::SelectSubject);
            }),
            button(i18n::tr(loc, i18n::L_QUICK_SELECT), false, move || {
                d.change(|doc: &mut Document| {
                    let (w, h): (u32, u32) = doc.active_image().dimensions();
                    let cx: f32 = (w as f32) * 0.5;
                    let cy: f32 = (h as f32) * 0.5;
                    let r: f32 = ((w.min(h) as f32) * 0.12).max(4.0);
                    doc.edit(Edit::QuickSelect(vec![(cx, cy)], r, SelectionOp::Replace))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_CONTENT_FILL), false, move || {
                d.change(|doc: &mut Document| {
                    if doc.selection().is_none() {
                        let (w, h): (u32, u32) = doc.active_image().dimensions();
                        let rw: u32 = (w / 4).max(4);
                        let rh: u32 = (h / 4).max(4);
                        doc.edit(Edit::Rect(w / 2 - rw / 2, h / 2 - rh / 2, rw, rh))?;
                    }
                    doc.edit(Edit::ContentAwareFill)?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_DECONTAM), false, move || {
                d.edit(Edit::EdgeDecontaminate(0.55));
            }),
        ]),
        control(i18n::tr(loc, PRO_WARP_SHIFT), warp_px, -32.0, 32.0),
        button(i18n::tr(loc, i18n::L_PUPPET_WARP), false, move || {
            let shift: f32 = warp_px.get_untracked();
            d.change(move |doc: &mut Document| {
                let (w, h): (u32, u32) = doc.active_image().dimensions();
                let wf: f32 = w as f32;
                let hf: f32 = h as f32;
                let pins: Vec<((f32, f32), (f32, f32))> = vec![
                    ((0.0, 0.0), (0.0, 0.0)),
                    ((wf - 1.0, 0.0), (wf - 1.0, 0.0)),
                    ((0.0, hf - 1.0), (0.0, hf - 1.0)),
                    ((wf - 1.0, hf - 1.0), (wf - 1.0, hf - 1.0)),
                    ((wf * 0.5, hf * 0.5), (wf * 0.5 + shift, hf * 0.5)),
                ];
                doc.edit(Edit::PuppetWarp(pins, 1.0, ResampleFilter::Bicubic))?;
                Ok(DONE.into())
            });
        }),
        title(i18n::tr(loc, PRO_CHAN_TITLE_PAIR)),
        field(chan_name, i18n::tr(loc, PRO_CHAN_HINT_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, PRO_CHAN_SAVE_PAIR), false, move || {
                d.edit(Edit::SaveChannel(chan_name.get_untracked()));
            }),
            button(i18n::tr(loc, PRO_CHAN_LOAD_PAIR), false, move || {
                d.edit(Edit::LoadChannel(
                    chan_name.get_untracked(),
                    SelectionOp::Replace,
                ));
            }),
            button(i18n::tr(loc, PRO_CHAN_DEL_PAIR), false, move || {
                d.edit(Edit::DeleteChannel(chan_name.get_untracked()));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, PRO_SEL_SMOOTH_PAIR), false, move || {
                d.edit(Edit::SmoothSelection(4))
            }),
            button(i18n::tr(loc, PRO_SEL_BORDER_PAIR), false, move || {
                d.edit(Edit::BorderSelection(3))
            }),
            button(i18n::tr(loc, PRO_SEL_EDGE_PAIR), true, move || {
                d.edit(Edit::EdgeRefineSelection(4, 0.01))
            }),
        ]),
        title(i18n::tr(loc, PRO_LIQUIFY_TITLE_PAIR)),
        tabs(liq_modes, d.extras.liquify_mode),
        title(i18n::tr(loc, PRO_GRAD_TITLE_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, PRO_GRAD_LINEAR_PAIR), false, move || {
                apply_multistop_grad(d, GradientFillShape::Linear);
            }),
            button(i18n::tr(loc, PRO_GRAD_RADIAL_PAIR), false, move || {
                apply_multistop_grad(d, GradientFillShape::Radial);
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, PRO_GRAD_ANGLE_PAIR), false, move || {
                apply_multistop_grad(d, GradientFillShape::Angle);
            }),
            button(i18n::tr(loc, PRO_GRAD_DIAMOND_PAIR), false, move || {
                apply_multistop_grad(d, GradientFillShape::Diamond);
            }),
        ]),
        title(i18n::tr(loc, PRO_XFORM_TITLE_PAIR)),
        control(i18n::tr(loc, PRO_SCALE_PAIR), scale_val, 0.25, 3.0),
        control(i18n::tr(loc, PRO_ROT_PAIR), rot_deg, -180.0, 180.0),
        button(i18n::tr(loc, PRO_FREE_XFORM_PAIR), true, move || {
            let sc: f64 = f64::from(scale_val.get_untracked());
            let deg: f64 = f64::from(rot_deg.get_untracked());
            d.edit(Edit::FreeTransform(
                (0.0, 0.0),
                (sc, sc),
                deg,
                (0.0, 0.0),
                ResampleFilter::Lanczos3,
            ));
        }),
        equal_row(vec![
            button(i18n::tr(loc, PRO_CANVAS_EXPAND_PAIR), false, move || {
                d.change(|doc: &mut Document| {
                    let (w, h): (u32, u32) = doc.active_image().dimensions();
                    let nw: u32 = ((w as f32) * 1.1).round().max(1.0) as u32;
                    let nh: u32 = ((h as f32) * 1.1).round().max(1.0) as u32;
                    doc.edit(Edit::CanvasSize(
                        nw,
                        nh,
                        CanvasAnchor::Center,
                        [0.0, 0.0, 0.0, 0.0],
                    ))?;
                    Ok(DONE.into())
                });
            }),
            button(
                i18n::tr(loc, PRO_RESIZE_LANCZOS_PAIR),
                false,
                move || match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
                    Ok((w, h)) => d.edit(Edit::ResizeFiltered(w, h, ResampleFilter::Lanczos3)),
                    Err(msg) => d.message(&msg),
                },
            ),
        ]),
    ]
}

/// Applies a 3-stop foreground-to-transparent multi-stop gradient across the document canvas.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `GradientFillShape` - Linear, Radial, Angle or Diamond shape.
fn apply_multistop_grad(d: Desk, shape: GradientFillShape) {
    let fg: [f32; 4] = ink(d);
    let mid: [f32; 4] = [fg[0] * 0.5, fg[1] * 0.5, fg[2] * 0.8 + 0.1, fg[3] * 0.6];
    let end: [f32; 4] = [0.0, 0.0, 0.0, 0.0];
    let stops: Vec<(f32, [f32; 4])> = vec![(0.0, fg), (0.5, mid), (1.0, end)];
    d.change(move |doc: &mut Document| {
        let (w, h): (u32, u32) = doc.active_image().dimensions();
        doc.edit(Edit::GradientFill(
            (0.0, 0.0),
            (w as f32, h as f32),
            shape,
            stops,
            1.0,
            Blend::Normal,
        ))?;
        Ok(DONE.into())
    });
}

/// Builds the extended 15 blend modes + Groups + Layer Styles + Mask FX + Vector/Text + Smart Objects block.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `&Document` - Active document snapshot.
/// - `&Layer` - Active layer snapshot.
///
/// # Returns
///
/// - `Vec<NodeId>` - Extended commercial layer features.
pub(crate) fn pro_layer_extras(d: Desk, doc: &Document, layer: &Layer) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let show_more: bool = d.extras.more_blends.get();
    let lock_a: bool = layer.get_lock_alpha();
    let lock_p: bool = layer.get_lock_pixels();
    let fill_op: Signal<f32> = Signal::new(layer.get_fill_opacity());
    let style_size: Signal<f32> = Signal::new(6.0);
    let style_depth: Signal<f32> = Signal::new(1.5);
    let cur_style: LayerStyle = layer.get_style().cloned().unwrap_or_default();
    let has_shadow: bool = cur_style.get_drop_shadow().is_some();
    let has_glow: bool = cur_style.get_outer_glow().is_some();
    let has_stroke: bool = cur_style.get_stroke().is_some();
    let has_bevel: bool = cur_style.get_bevel_emboss().is_some();
    let has_color_fx: bool = cur_style.get_color_overlay().is_some();
    let group_count: usize = doc.groups().len();
    let active_idx: usize = doc.active();
    let comps: &[LayerComp] = doc.layer_comps();
    let mut nodes: Vec<NodeId> = vec![
        title(i18n::tr(loc, PRO_COMPS_TITLE)),
        equal_row(vec![
            button(i18n::tr(loc, PRO_COMP_SAVE), false, move || {
                d.change(|current: &mut Document| {
                    let cname: String = next_layer_comp_name(current);
                    current.edit(Edit::SaveLayerComp(cname, String::new(), true, true, true))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, PRO_COMP_APPLY), false, move || {
                let empty_msg: String = i18n::t_untracked(d, PRO_COMP_EMPTY).to_owned();
                d.change(move |current: &mut Document| {
                    let Some(last) = current.layer_comps().last() else {
                        return Err(empty_msg);
                    };
                    let target: String = last.get_name().to_owned();
                    current.edit(Edit::ApplyLayerComp(target))?;
                    Ok(DONE.into())
                });
            }),
        ]),
    ];
    for comp in comps {
        let cname: String = comp.get_name().to_owned();
        let cname_apply: String = cname.clone();
        let cname_remove: String = cname.clone();
        nodes.push(equal_row(vec![
            button(&cname, false, move || {
                d.edit(Edit::ApplyLayerComp(cname_apply.clone()));
            }),
            button("×", false, move || {
                d.edit(Edit::RemoveLayerComp(cname_remove.clone()));
            }),
        ]));
    }
    nodes.extend([
        equal_row(vec![
            button(i18n::tr(loc, PRO_SEL_COLOR_RANGE), false, move || {
                d.edit(Edit::SelectColorRange(
                    [0.45, 0.45, 0.45],
                    0.35,
                    SelectionOp::Replace,
                ));
            }),
            button(i18n::tr(loc, PRO_SEL_LUMA_MASK), false, move || {
                d.edit(Edit::SelectLuminosityRange(
                    0.20,
                    0.35,
                    0.80,
                    0.95,
                    SelectionOp::Replace,
                ));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, PRO_SEL_FOCUS_AREA), false, move || {
                d.edit(Edit::SelectFocusArea(0.25, 0.15, SelectionOp::Replace));
            }),
            button(i18n::tr(loc, PRO_LIQUIFY_QUICK), false, move || {
                apply_quick_liquify(d);
            }),
        ]),
        title(i18n::tr(loc, PRO_GROUP_TITLE)),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_GRP_CREATE), false, move || {
                d.change(move |current: &mut Document| {
                    let gname: String =
                        format!("{} {}", PRO_DEFAULT_GROUP, current.groups().len() + 1);
                    let idx: usize = current.active();
                    current.edit(Edit::CreateGroup(gname, vec![idx], None))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_GRP_UNGROUP), false, move || {
                d.change(move |current: &mut Document| {
                    let target: Option<u32> = current.layers()[current.active()]
                        .get_group_id()
                        .or_else(|| current.groups().last().map(|g: &LayerGroup| g.get_id()));
                    let gid: u32 = target.ok_or_else(|| PRO_NO_GROUP_ERR.to_owned())?;
                    current.edit(Edit::Ungroup(gid))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_ADD_SHAPE), false, move || {
                let fg: [f32; 4] = ink(d);
                d.change(move |current: &mut Document| {
                    let (w, h): (u32, u32) = current.active_image().dimensions();
                    let path: VectorPath = VectorPath::ellipse(
                        w as f32 * 0.5,
                        h as f32 * 0.5,
                        (w as f32 * 0.28).max(4.0),
                        (h as f32 * 0.28).max(4.0),
                    );
                    let shape: ShapeLayer = ShapeLayer::new(
                        vec![(path, PathBoolOp::Union)],
                        Some(fg),
                        Some([1.0, 1.0, 1.0, 0.9]),
                        2.0,
                        false,
                    );
                    current.edit(Edit::AddShapeLayer(PRO_DEFAULT_SHAPE.to_owned(), shape))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_ADD_TEXT), false, move || {
                let copy: String = d.label.get_untracked();
                let txt: String = if copy.trim().is_empty() {
                    PRO_DEFAULT_TEXT_COPY.to_owned()
                } else {
                    copy
                };
                d.change(move |current: &mut Document| {
                    let (w, h): (u32, u32) = current.active_image().dimensions();
                    let data: TextLayerData = TextLayerData::simple(
                        txt.clone(),
                        (w as f32 * 0.12, h as f32 * 0.35),
                        ((h as f32) * 0.22).clamp(12.0, 72.0),
                        [1.0, 1.0, 1.0, 1.0],
                    );
                    current.edit(Edit::AddTextLayer(PRO_DEFAULT_TEXT_LAYER.to_owned(), data))?;
                    Ok(DONE.into())
                });
            }),
            button(
                i18n::tr(loc, i18n::L_SMART_CONVERT),
                layer.get_smart_object().is_some(),
                move || {
                    d.edit(Edit::ConvertToSmartObject);
                },
            ),
        ]),
    ]);
    if group_count > 0 {
        nodes.push(label(&format!(
            "Groups: {group_count} · Layer #{}",
            active_idx + 1
        )));
    }
    if let Some(td) = layer.get_text_layer() {
        let existing_origin: (f32, f32) = td.get_origin();
        let existing_size: f32 = td.get_font_size();
        let existing_fill: [f32; 4] = td.get_fill_color();
        nodes.push(equal_row(vec![
            button(i18n::tr(loc, i18n::L_UPDATE_TEXT), false, move || {
                let copy: String = d.label.get_untracked();
                let txt: String = if copy.trim().is_empty() {
                    PRO_DEFAULT_TEXT_COPY.to_owned()
                } else {
                    copy
                };
                let updated: TextLayerData =
                    TextLayerData::simple(txt, existing_origin, existing_size, existing_fill);
                d.edit(Edit::UpdateTextLayer(updated));
            }),
            button(i18n::tr(loc, i18n::L_RASTER_TEXT), false, move || {
                d.edit(Edit::RasterizeTextLayer);
            }),
        ]));
    }
    if let Some(smart) = layer.get_smart_object() {
        nodes.push(title(i18n::tr(loc, PRO_SMART_FILTER_HDR)));
        nodes.push(equal_row(vec![
            button(i18n::tr(loc, i18n::L_SMART_BLUR), false, move || {
                d.edit(Edit::AddSmartFilter(SmartFilter::new(
                    SmartFilterKind::GaussianBlur { radius: 3.0 },
                    Blend::Normal,
                    1.0,
                    true,
                )));
            }),
            button(i18n::tr(loc, i18n::L_SMART_USM), false, move || {
                d.edit(Edit::AddSmartFilter(SmartFilter::new(
                    SmartFilterKind::UnsharpMask {
                        amount: 1.0,
                        radius: 2.0,
                        threshold: 0.01,
                    },
                    Blend::Normal,
                    1.0,
                    true,
                )));
            }),
            button(i18n::tr(loc, i18n::L_SMART_HP), false, move || {
                d.edit(Edit::AddSmartFilter(SmartFilter::new(
                    SmartFilterKind::HighPass { radius: 3.0 },
                    Blend::Overlay,
                    0.75,
                    true,
                )));
            }),
        ]));
        nodes.push(equal_row(vec![
            button(i18n::tr(loc, i18n::L_SMART_MOTION), false, move || {
                d.edit(Edit::AddSmartFilter(SmartFilter::new(
                    SmartFilterKind::MotionBlur {
                        angle_deg: 0.0,
                        distance: 6.0,
                    },
                    Blend::Normal,
                    1.0,
                    true,
                )));
            }),
            button(i18n::tr(loc, i18n::L_SMART_NOISE), false, move || {
                d.edit(Edit::AddSmartFilter(SmartFilter::new(
                    SmartFilterKind::AddNoise {
                        amount: 0.08,
                        gaussian: true,
                        monochromatic: true,
                        seed: 7,
                    },
                    Blend::Normal,
                    0.6,
                    true,
                )));
            }),
            button(i18n::tr(loc, i18n::L_SMART_RASTER), false, move || {
                d.edit(Edit::RasterizeSmartObject);
            }),
        ]));
        for (fi, sf) in smart.get_filters().iter().enumerate() {
            let sf_copy: SmartFilter = sf.clone();
            let tag: &str = i18n::tr(loc, smart_filter_label(sf.get_kind()));
            let chip: String = format!("{} {tag}", if sf.get_enabled() { "●" } else { "○" });
            nodes.push(equal_row(vec![
                button(&chip, sf.get_enabled(), move || {
                    let mut toggled: SmartFilter = sf_copy.clone();
                    toggled.set_enabled(!sf_copy.get_enabled());
                    d.edit(Edit::UpdateSmartFilter(fi, toggled));
                }),
                button("×", false, move || {
                    d.edit(Edit::RemoveSmartFilter(fi));
                }),
            ]));
        }
    }
    if layer.mask().is_some() {
        let m_den: Signal<f32> = Signal::new(layer.get_mask_density());
        let m_fth: Signal<f32> = Signal::new(layer.get_mask_feather());
        let linked: bool = layer.get_mask_linked();
        nodes.extend([
            control(i18n::tr(loc, i18n::L_MASK_DENSITY), m_den, 0.0, 1.0),
            control(i18n::tr(loc, i18n::L_MASK_FEATHER), m_fth, 0.0, 64.0),
            equal_row(vec![
                button(i18n::tr(loc, i18n::L_MASK_FX_APPLY), false, move || {
                    let den: f32 = m_den.get_untracked();
                    let fth: f32 = m_fth.get_untracked();
                    d.change(move |current: &mut Document| {
                        current.edit(Edit::SetMaskDensity(den))?;
                        current.edit(Edit::SetMaskFeather(fth))?;
                        Ok(DONE.into())
                    });
                }),
                button(i18n::tr(loc, i18n::L_MASK_LINK), linked, move || {
                    d.edit(Edit::SetMaskLinked(!linked));
                }),
            ]),
        ]);
    }
    nodes.push(equal_row(vec![
        button(
            i18n::tr(loc, i18n::L_PRO_MORE_BLENDS),
            show_more,
            move || {
                let next: bool = !d.extras.more_blends.get_untracked();
                d.extras.more_blends.set(next);
            },
        ),
        button(i18n::tr(loc, i18n::L_PRO_FREQ_SEP), false, move || {
            d.edit(Edit::FrequencySeparation(4));
        }),
    ]));
    if show_more {
        let ext_btns: Vec<NodeId> = PRO_EXT_BLENDS
            .into_iter()
            .enumerate()
            .map(|(idx, (lbl, mode)): (usize, (&str, Blend))| {
                let caption: &str = match loc {
                    StudioLocale::Zh => lbl,
                    StudioLocale::En => i18n::L_EXT_BLENDS_EN[idx],
                };
                button(caption, mode == layer.get_blend(), move || {
                    d.edit(Edit::Blend(mode));
                })
            })
            .collect();
        for chunk in ext_btns.chunks(3) {
            nodes.push(group(chunk.to_vec()));
        }
    }
    nodes.extend([
        control(i18n::tr(loc, i18n::L_PRO_FILL_OP), fill_op, 0.0, 1.0),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_FILL_APPLY), false, move || {
                d.edit(Edit::SetFillOpacity(fill_op.get_untracked()));
            }),
            button(i18n::tr(loc, i18n::L_PRO_LOCK_A), lock_a, move || {
                d.edit(Edit::SetLockAlpha(!lock_a));
            }),
            button(i18n::tr(loc, i18n::L_PRO_LOCK_P), lock_p, move || {
                d.edit(Edit::SetLockPixels(!lock_p));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_BIF_DARK), false, move || {
                d.edit(Edit::SetBlendIf(Some([0.08, 0.28, 1.0, 1.0])));
            }),
            button(i18n::tr(loc, i18n::L_PRO_BIF_LIGHT), false, move || {
                d.edit(Edit::SetBlendIf(Some([0.0, 0.0, 0.72, 0.94])));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_BLEND_IF_RGB), false, move || {
                let mut cfg: BlendIfConfig = BlendIfConfig::default();
                cfg.set_red(BlendIfChannel::new(
                    [0.05, 0.22, 1.0, 1.0],
                    [0.0, 0.0, 1.0, 1.0],
                ));
                d.edit(Edit::SetBlendIfConfig(Some(cfg)));
            }),
            button(i18n::tr(loc, i18n::L_PRO_BIF_CLEAR), false, move || {
                d.edit(Edit::SetBlendIfConfig(None));
            }),
        ]),
        title(i18n::tr(loc, i18n::L_PRO_ADJ_HDR)),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_ADJ_EXP), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_EXP.to_owned(),
                    LayerAdjustment::Exposure {
                        exposure: 0.4,
                        offset: 0.0,
                        gamma: 1.0,
                    },
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_HSL), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_HSL.to_owned(),
                    LayerAdjustment::Hsl {
                        hue: 0.0,
                        saturation: 0.25,
                        lightness: 0.0,
                    },
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_BW), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_BW.to_owned(),
                    LayerAdjustment::BlackAndWhite {
                        weights: [0.4, 0.6, 0.4, 0.6, 0.2, 0.8],
                    },
                ));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_ADJ_VIB), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_VIB.to_owned(),
                    LayerAdjustment::Vibrance {
                        vibrance: 0.35,
                        saturation: 0.0,
                    },
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_LEVELS), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_LEVELS.to_owned(),
                    LayerAdjustment::Levels {
                        black: 0.02,
                        gamma: 1.05,
                        white: 0.96,
                        out_black: 0.0,
                        out_white: 1.0,
                    },
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_BAL), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_BAL.to_owned(),
                    LayerAdjustment::ColorBalance {
                        shadows: [-0.04, 0.0, 0.06],
                        midtones: [0.02, 0.0, -0.02],
                        highlights: [0.06, 0.02, -0.04],
                    },
                ));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_ADJ_BC), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_BC.to_owned(),
                    LayerAdjustment::BrightnessContrast {
                        brightness: 0.05,
                        contrast: 0.18,
                    },
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_GMAP), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_GMAP.to_owned(),
                    LayerAdjustment::GradientMap {
                        low: [0.03, 0.06, 0.14],
                        mid: [0.45, 0.32, 0.28],
                        high: [0.98, 0.92, 0.80],
                    },
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_THRESH), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_THRESH.to_owned(),
                    LayerAdjustment::Threshold { level: 0.5 },
                ));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_ADJ_INV), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_INV.to_owned(),
                    LayerAdjustment::Invert,
                ));
            }),
            button(i18n::tr(loc, i18n::L_PRO_ADJ_POST), false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_POST.to_owned(),
                    LayerAdjustment::Posterize { levels: 6 },
                ));
            }),
        ]),
        control(i18n::tr(loc, i18n::L_STYLE_SIZE), style_size, 1.0, 32.0),
        control(i18n::tr(loc, i18n::L_STYLE_DEPTH), style_depth, 0.1, 4.0),
        equal_row(vec![
            button(
                i18n::tr(loc, i18n::L_PRO_ST_SHADOW),
                has_shadow,
                move || {
                    let sz: u32 = style_size.get_untracked().round().clamp(1.0, 64.0) as u32;
                    let op: f32 = (style_depth.get_untracked() * 0.45).clamp(0.1, 1.0);
                    d.change(move |current: &mut Document| {
                        let mut st: LayerStyle = current.layers()[current.active()]
                            .get_style()
                            .cloned()
                            .unwrap_or_default();
                        if st.get_drop_shadow().is_some() {
                            st.set_drop_shadow(None);
                        } else {
                            st.set_drop_shadow(Some(DropShadowStyle::new(
                                (sz / 2).max(1) as i32,
                                (sz / 2).max(1) as i32,
                                sz,
                                [0.0, 0.0, 0.0, op],
                            )));
                        }
                        current.edit(Edit::SetLayerStyle(Some(st)))?;
                        Ok(DONE.into())
                    });
                },
            ),
            button(i18n::tr(loc, i18n::L_PRO_ST_GLOW), has_glow, move || {
                let sz: u32 = style_size.get_untracked().round().clamp(1.0, 64.0) as u32;
                let sp: f32 = style_depth.get_untracked().clamp(0.2, 3.0);
                d.change(move |current: &mut Document| {
                    let mut st: LayerStyle = current.layers()[current.active()]
                        .get_style()
                        .cloned()
                        .unwrap_or_default();
                    if st.get_outer_glow().is_some() {
                        st.set_outer_glow(None);
                    } else {
                        st.set_outer_glow(Some(GlowStyle::new(sz, sp, [0.95, 0.85, 0.55, 0.75])));
                    }
                    current.edit(Edit::SetLayerStyle(Some(st)))?;
                    Ok(DONE.into())
                });
            }),
            button(
                i18n::tr(loc, i18n::L_PRO_ST_STROKE),
                has_stroke,
                move || {
                    let sz: u32 =
                        (style_size.get_untracked() * 0.5).round().clamp(1.0, 32.0) as u32;
                    d.change(move |current: &mut Document| {
                        let mut st: LayerStyle = current.layers()[current.active()]
                            .get_style()
                            .cloned()
                            .unwrap_or_default();
                        if st.get_stroke().is_some() {
                            st.set_stroke(None);
                        } else {
                            st.set_stroke(Some(StrokeStyle::new(
                                sz,
                                [1.0, 1.0, 1.0, 0.95],
                                StrokePosition::Outside,
                            )));
                        }
                        current.edit(Edit::SetLayerStyle(Some(st)))?;
                        Ok(DONE.into())
                    });
                },
            ),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_STYLE_BEVEL), has_bevel, move || {
                let sz: u32 = style_size.get_untracked().round().clamp(1.0, 32.0) as u32;
                let dp: f32 = style_depth.get_untracked().clamp(0.2, 6.0);
                d.change(move |current: &mut Document| {
                    let mut st: LayerStyle = current.layers()[current.active()]
                        .get_style()
                        .cloned()
                        .unwrap_or_default();
                    if st.get_bevel_emboss().is_some() {
                        st.set_bevel_emboss(None);
                    } else {
                        st.set_bevel_emboss(Some(BevelEmbossStyle::inner_bevel(
                            dp,
                            sz,
                            [1.0, 1.0, 1.0, 0.75],
                            [0.0, 0.0, 0.0, 0.75],
                        )));
                    }
                    current.edit(Edit::SetLayerStyle(Some(st)))?;
                    Ok(DONE.into())
                });
            }),
            button(
                i18n::tr(loc, i18n::L_STYLE_COLOR),
                has_color_fx,
                move || {
                    let fg: [f32; 4] = ink(d);
                    let op: f32 = (style_depth.get_untracked() * 0.35).clamp(0.1, 1.0);
                    d.change(move |current: &mut Document| {
                        let mut st: LayerStyle = current.layers()[current.active()]
                            .get_style()
                            .cloned()
                            .unwrap_or_default();
                        if st.get_color_overlay().is_some() {
                            st.set_color_overlay(None);
                        } else {
                            st.set_color_overlay(Some(ColorOverlayStyle::new(
                                [fg[0], fg[1], fg[2], op],
                                Blend::Overlay,
                            )));
                        }
                        current.edit(Edit::SetLayerStyle(Some(st)))?;
                        Ok(DONE.into())
                    });
                },
            ),
            button(i18n::tr(loc, i18n::L_PRO_ST_CLEAR), false, move || {
                d.edit(Edit::SetLayerStyle(None));
            }),
        ]),
    ]);
    nodes
}

/// Short readable bilingual label for a [`SmartFilterKind`] chip in the Layers inspector.
///
/// # Arguments
///
/// - `&SmartFilterKind` - Filter algorithm variant.
///
/// # Returns
///
/// - `(&'static str, &'static str)`: Bilingual `(zh, en)` filter display tag.
fn smart_filter_label(kind: &SmartFilterKind) -> (&'static str, &'static str) {
    match kind {
        SmartFilterKind::GaussianBlur { .. } => (PRO_SF_GAUSS, PRO_SF_GAUSS),
        SmartFilterKind::UnsharpMask { .. } => (PRO_SF_USM, PRO_SF_USM),
        SmartFilterKind::HighPass { .. } => (PRO_SF_HP, PRO_SF_HP),
        SmartFilterKind::MotionBlur { .. } => (PRO_SF_MOTION, PRO_SF_MOTION),
        SmartFilterKind::RadialBlur { .. } => (PRO_SF_RADIAL, PRO_SF_RADIAL),
        SmartFilterKind::AddNoise { .. } => (PRO_SF_NOISE, PRO_SF_NOISE),
        SmartFilterKind::Median { .. } => (PRO_SF_MEDIAN, PRO_SF_MEDIAN),
        SmartFilterKind::Emboss { .. } => (PRO_SF_EMBOSS, PRO_SF_EMBOSS),
        SmartFilterKind::DisplacementMap { .. } => (PRO_SF_DISPLACE, PRO_SF_DISPLACE),
        SmartFilterKind::LensBlur { .. } => PRO_SF_LENS_BLUR,
        SmartFilterKind::Minimum { .. } => PRO_SF_MINIMUM,
        SmartFilterKind::Maximum { .. } => PRO_SF_MAXIMUM,
    }
}

/// Renders the commercial Pro Astronomy panel (Starless, SCNR, GHS/Arcsinh/STF, PCC, TV-RL, 3x3 Tilt, Drizzle, Comet, Masters).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>` - Advanced deep-sky and planetary processing controls.
pub(crate) fn pro_astro_panel(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let psf: Signal<f32> = Signal::new(1.5);
    let iters: Signal<f32> = Signal::new(10.0);
    let cdx: Signal<f32> = Signal::new(2.0);
    let cdy: Signal<f32> = Signal::new(0.0);
    let scnr_amt: Signal<f32> = Signal::new(0.8);
    let ghs_d: Signal<f32> = Signal::new(3.0);
    let tilt_card: NodeId = dynamic(move || {
        let Some(report) = d.extras.tilt_report.get() else {
            return Vec::new();
        };
        let z: &[TiltZoneMetric; 9] = report.get_zones();
        let row_fmt: &dyn Fn(usize) -> String = &|r: usize| -> String {
            format!(
                "{:.2}  |  {:.2}  |  {:.2}",
                z[r * 3].get_median_fwhm(),
                z[r * 3 + 1].get_median_fwhm(),
                z[r * 3 + 2].get_median_fwhm()
            )
        };
        vec![
            title(i18n::tr(loc, PRO_TILT_TITLE)),
            row(vec![
                label(PRO_TILT_CURV_LBL),
                spacer(),
                title(&format!(
                    "{:.1}% / {:.1}% ({}★)",
                    report.get_tilt_percent(),
                    report.get_field_curvature_percent(),
                    report.get_total_stars()
                )),
            ]),
            row(vec![
                label(PRO_TILT_HFR_LBL),
                spacer(),
                title(&format!(
                    "{:+.2} / {:+.2} px",
                    report.get_tilt_x_hfr(),
                    report.get_tilt_y_hfr()
                )),
            ]),
            label(&row_fmt(0)),
            label(&row_fmt(1)),
            label(&row_fmt(2)),
        ]
    });
    vec![
        button(i18n::tr(loc, i18n::L_PRO_BACK), false, move || {
            d.extras.pro_astro.set(false);
        }),
        title(i18n::tr(loc, PRO_ASTRO_W4_TITLE)),
        equal_row(vec![
            button(i18n::tr(loc, PRO_AUTO_DBE_BTN), true, move || {
                d.change(|doc: &mut Document| {
                    let opts: DbeOptions = DbeOptions::default();
                    let (corrected, _model): (Rgba32FImage, Rgba32FImage) =
                        Astro::extract_background_dbe(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(corrected))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, PRO_STAR_REDUCE_BTN), false, move || {
                d.change(|doc: &mut Document| {
                    let opts: StarReduceOptions = StarReduceOptions::default();
                    let out: Rgba32FImage = Astro::reduce_stars_morph(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, PRO_CORE_REPAIR_BTN), false, move || {
                d.change(|doc: &mut Document| {
                    let opts: StarRepairOptions = StarRepairOptions::default();
                    let out: Rgba32FImage = Astro::repair_star_cores(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        equal_row(vec![
            button(PRO_NB_SHO, false, move || {
                run_narrowband_palette(d, NarrowbandPalette::ShoHubble);
            }),
            button(PRO_NB_HOO, false, move || {
                run_narrowband_palette(d, NarrowbandPalette::HooBicolor);
            }),
            button(PRO_NB_FORAXX, false, move || {
                run_narrowband_palette(d, NarrowbandPalette::Foraxx);
            }),
            button(PRO_NB_HARGB, false, move || {
                run_narrowband_palette(d, NarrowbandPalette::HaRgbContinuum);
            }),
        ]),
        title(i18n::tr(loc, PRO_ASTRO_M4_TITLE)),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_STARLESS), true, move || {
                let opts: StarlessOptions = StarlessOptions::default();
                d.change(move |doc: &mut Document| {
                    let (starless, stars): (Rgba32FImage, Rgba32FImage) =
                        Astro::extract_starless(doc.active_image(), &opts)?;
                    doc.edit(Edit::Add(PRO_STARLESS_NAME.to_owned(), starless))?;
                    doc.edit(Edit::Add(PRO_STARS_NAME.to_owned(), stars))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_RECOMPOSE), false, move || {
                d.change(|doc: &mut Document| {
                    let layers: &[Layer] = doc.layers();
                    if layers.len() < 2 {
                        return Err(NEED_TWO.into());
                    }
                    let starless_idx: usize = layers
                        .iter()
                        .rposition(|l: &Layer| l.get_name_ref() == PRO_STARLESS_NAME)
                        .unwrap_or(0);
                    let stars_idx: usize = layers
                        .iter()
                        .rposition(|l: &Layer| l.get_name_ref() == PRO_STARS_NAME)
                        .unwrap_or(layers.len() - 1);
                    let imgs: Vec<&Rgba32FImage> = doc.images();
                    let a: &Rgba32FImage = imgs
                        .get(starless_idx)
                        .or_else(|| imgs.first())
                        .ok_or_else(|| NEED_TWO.to_owned())?;
                    let b: &Rgba32FImage = imgs
                        .get(stars_idx)
                        .or_else(|| imgs.last())
                        .ok_or_else(|| NEED_TWO.to_owned())?;
                    let out: Rgba32FImage =
                        Astro::recompose_stars(a, b, StarRecomposeMode::Screen, 1.0)?;
                    doc.edit(Edit::Add(PRO_RECOMPOSED_NAME.to_owned(), out))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        control(i18n::tr(loc, PRO_SCNR_AMT), scnr_amt, 0.0, 1.0),
        control(i18n::tr(loc, PRO_GHS_D), ghs_d, 0.0, 12.0),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_SCNR), false, move || {
                let amt: f32 = scnr_amt.get_untracked();
                d.change(move |doc: &mut Document| {
                    let out: Rgba32FImage = Astro::scnr(
                        doc.active_image(),
                        ScnrChannel::Green,
                        ScnrMethod::AverageNeutral,
                        amt,
                    )?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_GHS), false, move || {
                let mut opts: GhsOptions = GhsOptions::default();
                opts.set_stretch_factor(ghs_d.get_untracked());
                d.change(move |doc: &mut Document| {
                    let out: Rgba32FImage = Astro::stretch_ghs(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_ARCSINH), false, move || {
                d.change(|doc: &mut Document| {
                    let out: Rgba32FImage = Astro::stretch_arcsinh(doc.active_image(), 12.0, 0.02)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_AUTO_STF), false, move || {
                let opts: AutoStfOptions = AutoStfOptions::default();
                d.change(move |doc: &mut Document| {
                    let out: Rgba32FImage = Astro::auto_stf(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PCC), false, move || {
                let opts: PccOptions = PccOptions::default();
                d.change(move |doc: &mut Document| {
                    let out: Rgba32FImage =
                        Astro::photometric_color_calibrate(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
            button(i18n::tr(loc, i18n::L_TV_RL), false, move || {
                let sigma: f32 = psf.get_untracked();
                let it: u32 = iters.get_untracked().round().max(1.0) as u32;
                d.change(move |doc: &mut Document| {
                    let mut opts: DeconvolveRegularizedOptions =
                        DeconvolveRegularizedOptions::default();
                    opts.set_psf_sigma(sigma)
                        .set_iterations(it)
                        .set_regularization(RlRegularization::TotalVariation);
                    if let Ok(moffat) = Astro::estimate_moffat_psf(doc.active_image(), 4.5) {
                        opts.set_psf(Some(moffat));
                    }
                    let out: Rgba32FImage =
                        Astro::deconvolve_rl_regularized(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(out))?;
                    Ok(DONE.into())
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_STAR_TILT), true, move || {
                let Some(snap) = d.shot.try_get_untracked() else {
                    return;
                };
                run_cancellable_job(
                    d,
                    i18n::t_untracked(d, i18n::L_STAR_TILT),
                    move |_cancel: Arc<AtomicBool>| {
                        let rep: StarTiltReport =
                            Astro::analyze_star_tilt(snap.doc.active_image(), 4.0)?;
                        Ok(Arc::new(rep))
                    },
                    move |rep: Arc<StarTiltReport>| {
                        let _: bool = d.extras.tilt_report.set(Some(rep));
                        d.message(i18n::t_untracked(d, PRO_TILT_READY));
                    },
                );
            }),
            button(i18n::tr(loc, i18n::L_PRO_STAR_DIAG), false, move || {
                scopes_ui::run_star_diagnostics(d);
                d.extras.workspace.set(WorkspaceMode::Scopes);
            }),
        ]),
        tilt_card,
        title(i18n::tr(loc, i18n::L_PRO_ASTRO_TITLE)),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_DRIZZLE_2X), false, move || {
                run_drizzle(d, 2)
            }),
            button(i18n::tr(loc, i18n::L_PRO_DRIZZLE_3X), false, move || {
                run_drizzle(d, 3)
            }),
        ]),
        control(i18n::tr(loc, i18n::L_PRO_RL_SIGMA), psf, 0.5, 4.0),
        control(i18n::tr(loc, i18n::L_PRO_RL_ITERS), iters, 1.0, 30.0),
        button(i18n::tr(loc, i18n::L_PRO_RL_APPLY), false, move || {
            let mut opts: DeconvolveOptions = DeconvolveOptions::default();
            opts.set_psf_sigma(psf.get_untracked())
                .set_iterations(iters.get_untracked().round().max(1.0) as u32);
            d.change(move |doc: &mut Document| {
                let sharp: Rgba32FImage = Astro::deconvolve_rl(doc.active_image(), &opts)?;
                doc.edit(Edit::Filter(sharp))?;
                Ok(DONE.into())
            });
        }),
        control(i18n::tr(loc, i18n::L_PRO_COMET_DX), cdx, -20.0, 20.0),
        control(i18n::tr(loc, i18n::L_PRO_COMET_DY), cdy, -20.0, 20.0),
        button(i18n::tr(loc, i18n::L_PRO_COMET_STACK), false, move || {
            let mut opts: CometOptions = CometOptions::default();
            opts.set_velocity_dx(cdx.get_untracked())
                .set_velocity_dy(cdy.get_untracked());
            d.change(move |doc: &mut Document| {
                let refs: Vec<&Rgba32FImage> = doc.images();
                if refs.len() < 2 {
                    return Err(NEED_TWO.into());
                }
                let out: Rgba32FImage = Astro::stack_comet(&refs, &opts)?;
                doc.edit(Edit::Stack(PRO_STACK_LABEL.into(), out))?;
                Ok(DONE.into())
            });
        }),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_PRO_MASTER_BIAS), false, move || {
                run_master(d, MasterKind::Bias)
            }),
            button(i18n::tr(loc, i18n::L_PRO_MASTER_DARK), false, move || {
                run_master(d, MasterKind::Dark)
            }),
            button(i18n::tr(loc, i18n::L_PRO_MASTER_FLAT), false, move || {
                run_master(d, MasterKind::Flat)
            }),
        ]),
    ]
}

/// Runs 2× or 3× subpixel Drizzle across visible layers and loads the supersampled image.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `u32` - Magnification factor (`2` or `3`).
fn run_drizzle(d: Desk, scale: u32) {
    let mut opts: DrizzleOptions = DrizzleOptions::default();
    opts.set_scale(scale);
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    process(
        d,
        move || {
            let refs: Vec<&Rgba32FImage> = snap.doc.images();
            if refs.len() < 2 {
                return Err(NEED_TWO.into());
            }
            let out: Rgba32FImage = Astro::drizzle(&refs, &opts)?;
            Document::new(out).map(compose)
        },
        move |next: Arc<Snapshot>| d.accept(next, true),
    );
}

/// Allocates the next non-colliding Layer Comp name (`Comp {max + 1}`) after any prior deletions.
///
/// # Arguments
///
/// - `&Document` - Active photo document.
///
/// # Returns
///
/// - `String`: Unique Layer Comp name guaranteed not to overwrite existing comps.
fn next_layer_comp_name(doc: &Document) -> String {
    let mut num: usize = doc
        .layer_comps()
        .iter()
        .filter_map(|comp: &LayerComp| {
            comp.get_name()
                .strip_prefix(PRO_COMP_PREFIX)
                .and_then(|s: &str| s.parse::<usize>().ok())
        })
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    while doc.layer_comp(&format!("{PRO_COMP_PREFIX}{num}")).is_some() {
        num = num.saturating_add(1);
    }
    format!("{PRO_COMP_PREFIX}{num}")
}

/// Applies a centered commercial Liquify quick preset stroke on the active layer.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
fn apply_quick_liquify(d: Desk) {
    let mode: LiquifyMode = match d.extras.liquify_mode.get_untracked() {
        1 => LiquifyMode::Bloat,
        2 => LiquifyMode::Pucker,
        3 => LiquifyMode::TwirlCw,
        4 => LiquifyMode::TwirlCcw,
        _ => LiquifyMode::Push,
    };
    d.change(move |doc: &mut Document| {
        let (w, h): (u32, u32) = doc.active_image().dimensions();
        let cx: f32 = (w as f32) * 0.5;
        let cy: f32 = (h as f32) * 0.5;
        let r: f32 = ((w.min(h) as f32) * 0.22).clamp(6.0, 256.0);
        let pts: Vec<(f32, f32)> = vec![(cx - r * 0.35, cy), (cx + r * 0.35, cy - r * 0.12)];
        let stroke: LiquifyStroke = LiquifyStroke::new(pts, mode, r, 0.5, 0.65);
        doc.edit(Edit::ApplyLiquify(vec![stroke], ResampleFilter::Bicubic))?;
        Ok(DONE.into())
    });
}

/// Blends narrowband channels (or visible layers / active layer fallback) using a selected [`NarrowbandPalette`].
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `NarrowbandPalette` - Target false-color or continuum palette.
fn run_narrowband_palette(d: Desk, palette: NarrowbandPalette) {
    d.change(move |doc: &mut Document| {
        let mut opts: NarrowbandOptions = NarrowbandOptions::default();
        opts.set_palette(palette);
        let imgs: Vec<&Rgba32FImage> = doc.images();
        let active: &Rgba32FImage = doc.active_image();
        let ha: &Rgba32FImage = imgs.first().copied().unwrap_or(active);
        let oiii: &Rgba32FImage = imgs.get(1).copied().unwrap_or(active);
        let sii: &Rgba32FImage = imgs.get(2).copied().unwrap_or(active);
        let rgb: &Rgba32FImage = imgs.get(3).copied().unwrap_or(active);
        let out: Rgba32FImage =
            Astro::blend_narrowband(ha, Some(oiii), Some(sii), Some(rgb), &opts)?;
        doc.edit(Edit::Filter(out))?;
        Ok(DONE.into())
    });
}

/// Builds a Master Bias, Master Dark, or Master Flat from visible document layers.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `MasterKind` - Calibration frame category.
fn run_master(d: Desk, kind: MasterKind) {
    d.change(move |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.len() < 2 {
            return Err(NEED_TWO.into());
        }
        let out: Rgba32FImage = Astro::build_master(&refs, kind, Combine::Winsorized)?;
        doc.edit(Edit::Stack(PRO_STACK_LABEL.into(), out))?;
        Ok(DONE.into())
    });
}
