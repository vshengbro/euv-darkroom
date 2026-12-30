use super::*;

/// Renders the commercial Pro Develop, Multi-Method Denoise, Filmic Tone Map and Lens Optics panel.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Commercial develop and optics controls.
pub(crate) fn pro_grade_panel(d: Desk) -> Vec<NodeId> {
    let method_idx: Signal<usize> = Signal::new(0);
    let luma: Signal<f32> = Signal::new(0.45);
    let chroma: Signal<f32> = Signal::new(0.55);
    let detail: Signal<f32> = Signal::new(0.50);
    let k1: Signal<f32> = Signal::new(0.0);
    let vig: Signal<f32> = Signal::new(0.0);
    let angle: Signal<f32> = Signal::new(0.0);
    vec![
        button(PRO_BACK, false, move || {
            d.extras.pro_grade.set(false);
        }),
        title(PRO_DENOISE_TITLE),
        tabs(&PRO_DENOISE_MODES, method_idx),
        control(PRO_DENOISE_LUMA, luma, 0.0, 1.0),
        control(PRO_DENOISE_CHROMA, chroma, 0.0, 1.0),
        control(PRO_DENOISE_DETAIL, detail, 0.0, 1.0),
        button(PRO_DENOISE_APPLY, true, move || {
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
        title(PRO_SHARP_TITLE),
        equal_row(vec![
            button(PRO_USM_BTN, false, move || {
                let mut usm: UnsharpMask = UnsharpMask::default();
                usm.set_amount(1.1).set_radius(2).set_threshold(0.01);
                d.filter(move |img: &Rgba32FImage| Develop::unsharp_mask(img, &usm));
            }),
            button(PRO_HP_BTN, false, move || {
                d.filter(|img: &Rgba32FImage| Develop::high_pass_sharpen(img, 3, 0.65));
            }),
        ]),
        equal_row(vec![
            button(PRO_TONE_ACES, false, move || {
                apply_tonemap(d, ToneMapOperator::Aces)
            }),
            button(PRO_TONE_AGX, false, move || {
                apply_tonemap(d, ToneMapOperator::AgX)
            }),
            button(PRO_TONE_FILMIC, false, move || {
                apply_tonemap(d, ToneMapOperator::Filmic)
            }),
            button(PRO_TONE_REINHARD, false, move || {
                apply_tonemap(d, ToneMapOperator::Reinhard)
            }),
        ]),
        equal_row(vec![
            button(PRO_SPLIT_TONE_BTN, false, move || {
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
            button(PRO_GRAIN_BTN, false, move || {
                let mut cg: ColorGrade = ColorGrade::default();
                let mut grain: FilmGrain = FilmGrain::default();
                grain.set_amount(0.22).set_roughness(0.5);
                cg.set_grain(grain);
                d.filter(move |img: &Rgba32FImage| Develop::color_grade(img, &cg));
            }),
        ]),
        title(PRO_OPTICS_TITLE),
        control(PRO_DISTORTION, k1, -0.5, 0.5),
        control(PRO_VIGNETTE_FIX, vig, -1.0, 1.0),
        control(PRO_STRAIGHTEN, angle, -15.0, 15.0),
        button(PRO_LENS_APPLY, false, move || {
            let mut lens: LensCorrection = LensCorrection::default();
            lens.set_k1(k1.get_untracked())
                .set_vignette_ev(vig.get_untracked())
                .set_angle_deg(angle.get_untracked());
            d.filter(move |img: &Rgba32FImage| Develop::lens_correct(img, &lens));
        }),
        button(PRO_ABE_BTN, false, move || {
            d.change(|doc: &mut Document| {
                let flat: Rgba32FImage = Develop::extract_background_poly(doc.active_image(), 2)?;
                doc.edit(Edit::Filter(flat))?;
                Ok(DONE.into())
            });
        }),
        equal_row(vec![
            button(PRO_FOCUS_STACK, false, move || {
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
            button(PRO_HDR_MERGE, false, move || {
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
    let chan_name: Signal<String> = Signal::new(PRO_DEFAULT_CHAN.to_owned());
    let scale_val: Signal<f32> = Signal::new(1.0);
    let rot_deg: Signal<f32> = Signal::new(0.0);
    vec![
        button(PRO_BACK, false, move || {
            d.extras.pro_tools.set(false);
        }),
        title(PRO_CHAN_TITLE),
        field(chan_name, PRO_CHAN_HINT),
        equal_row(vec![
            button(PRO_CHAN_SAVE, false, move || {
                d.edit(Edit::SaveChannel(chan_name.get_untracked()));
            }),
            button(PRO_CHAN_LOAD, false, move || {
                d.edit(Edit::LoadChannel(
                    chan_name.get_untracked(),
                    SelectionOp::Replace,
                ));
            }),
            button(PRO_CHAN_DEL, false, move || {
                d.edit(Edit::DeleteChannel(chan_name.get_untracked()));
            }),
        ]),
        equal_row(vec![
            button(PRO_SEL_SMOOTH, false, move || {
                d.edit(Edit::SmoothSelection(4))
            }),
            button(PRO_SEL_BORDER, false, move || {
                d.edit(Edit::BorderSelection(3))
            }),
            button(PRO_SEL_EDGE, true, move || {
                d.edit(Edit::EdgeRefineSelection(4, 0.01))
            }),
        ]),
        title(PRO_LIQUIFY_TITLE),
        tabs(&PRO_LIQUIFY_MODES, d.extras.liquify_mode),
        title(PRO_GRAD_TITLE),
        equal_row(vec![
            button(PRO_GRAD_LINEAR, false, move || {
                apply_multistop_grad(d, GradientFillShape::Linear);
            }),
            button(PRO_GRAD_RADIAL, false, move || {
                apply_multistop_grad(d, GradientFillShape::Radial);
            }),
        ]),
        equal_row(vec![
            button(PRO_GRAD_ANGLE, false, move || {
                apply_multistop_grad(d, GradientFillShape::Angle);
            }),
            button(PRO_GRAD_DIAMOND, false, move || {
                apply_multistop_grad(d, GradientFillShape::Diamond);
            }),
        ]),
        title(PRO_XFORM_TITLE),
        control(PRO_SCALE, scale_val, 0.25, 3.0),
        control(PRO_ROT_DEG, rot_deg, -180.0, 180.0),
        button(PRO_FREE_XFORM, true, move || {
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
            button(PRO_CANVAS_EXPAND, false, move || {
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
            button(PRO_RESIZE_LANCZOS, false, move || {
                match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
                    Ok((w, h)) => d.edit(Edit::ResizeFiltered(w, h, ResampleFilter::Lanczos3)),
                    Err(msg) => d.message(&msg),
                }
            }),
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

/// Builds the extended 15 blend modes + Non-Destructive Adjustment Layers + Layer Styles + Locks block.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `&Layer` - Active layer snapshot.
///
/// # Returns
/// `Vec<NodeId>` - Extended commercial layer features.
pub(crate) fn pro_layer_extras(d: Desk, layer: &Layer) -> Vec<NodeId> {
    let show_more: bool = d.extras.more_blends.get();
    let lock_a: bool = layer.get_lock_alpha();
    let lock_p: bool = layer.get_lock_pixels();
    let fill_op: Signal<f32> = Signal::new(layer.get_fill_opacity());
    let mut nodes: Vec<NodeId> = vec![equal_row(vec![
        button(PRO_MORE_BLENDS_BTN, show_more, move || {
            let next: bool = !d.extras.more_blends.get_untracked();
            d.extras.more_blends.set(next);
        }),
        button(PRO_FREQ_SEP_BTN, false, move || {
            d.edit(Edit::FrequencySeparation(4));
        }),
    ])];
    if show_more {
        let ext_btns: Vec<NodeId> = PRO_EXT_BLENDS
            .into_iter()
            .map(|(lbl, mode): (&str, Blend)| {
                button(lbl, mode == layer.get_blend(), move || {
                    d.edit(Edit::Blend(mode));
                })
            })
            .collect();
        for chunk in ext_btns.chunks(3) {
            nodes.push(group(chunk.to_vec()));
        }
    }
    nodes.extend([
        control(PRO_FILL_OP_LABEL, fill_op, 0.0, 1.0),
        equal_row(vec![
            button(PRO_FILL_OP_APPLY, false, move || {
                d.edit(Edit::SetFillOpacity(fill_op.get_untracked()));
            }),
            button(PRO_LOCK_ALPHA, lock_a, move || {
                d.edit(Edit::SetLockAlpha(!lock_a));
            }),
            button(PRO_LOCK_PIXELS, lock_p, move || {
                d.edit(Edit::SetLockPixels(!lock_p));
            }),
        ]),
        equal_row(vec![
            button(PRO_BLEND_IF_DARK, false, move || {
                d.edit(Edit::SetBlendIf(Some([0.08, 0.28, 1.0, 1.0])));
            }),
            button(PRO_BLEND_IF_LIGHT, false, move || {
                d.edit(Edit::SetBlendIf(Some([0.0, 0.0, 0.72, 0.94])));
            }),
            button(PRO_BLEND_IF_CLEAR, false, move || {
                d.edit(Edit::SetBlendIf(None));
            }),
        ]),
        title(PRO_ADJ_TITLE),
        equal_row(vec![
            button(PRO_ADJ_EXP, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_EXP.to_owned(),
                    LayerAdjustment::Exposure {
                        exposure: 0.4,
                        offset: 0.0,
                        gamma: 1.0,
                    },
                ));
            }),
            button(PRO_ADJ_HSL, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_HSL.to_owned(),
                    LayerAdjustment::Hsl {
                        hue: 0.0,
                        saturation: 0.25,
                        lightness: 0.0,
                    },
                ));
            }),
            button(PRO_ADJ_BW, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_BW.to_owned(),
                    LayerAdjustment::BlackAndWhite {
                        weights: [0.4, 0.6, 0.4, 0.6, 0.2, 0.8],
                    },
                ));
            }),
        ]),
        equal_row(vec![
            button(PRO_ADJ_VIB, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_VIB.to_owned(),
                    LayerAdjustment::Vibrance {
                        vibrance: 0.35,
                        saturation: 0.0,
                    },
                ));
            }),
            button(PRO_ADJ_LEVELS, false, move || {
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
            button(PRO_ADJ_BAL, false, move || {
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
            button(PRO_ADJ_BC, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_BC.to_owned(),
                    LayerAdjustment::BrightnessContrast {
                        brightness: 0.05,
                        contrast: 0.18,
                    },
                ));
            }),
            button(PRO_ADJ_GMAP, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_GMAP.to_owned(),
                    LayerAdjustment::GradientMap {
                        low: [0.03, 0.06, 0.14],
                        mid: [0.45, 0.32, 0.28],
                        high: [0.98, 0.92, 0.80],
                    },
                ));
            }),
            button(PRO_ADJ_THRESH, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_THRESH.to_owned(),
                    LayerAdjustment::Threshold { level: 0.5 },
                ));
            }),
        ]),
        equal_row(vec![
            button(PRO_ADJ_INV, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_INV.to_owned(),
                    LayerAdjustment::Invert,
                ));
            }),
            button(PRO_ADJ_POST, false, move || {
                d.edit(Edit::AddAdjustment(
                    PRO_ADJ_POST.to_owned(),
                    LayerAdjustment::Posterize { levels: 6 },
                ));
            }),
        ]),
        equal_row(vec![
            button(PRO_STYLE_SHADOW, false, move || {
                let st: LayerStyle = LayerStyle::with_drop_shadow(4, 4, 6, [0.0, 0.0, 0.0, 0.65]);
                d.edit(Edit::SetLayerStyle(Some(st)));
            }),
            button(PRO_STYLE_GLOW, false, move || {
                let st: LayerStyle = LayerStyle::with_outer_glow(8, 1.2, [0.95, 0.85, 0.55, 0.75]);
                d.edit(Edit::SetLayerStyle(Some(st)));
            }),
            button(PRO_STYLE_STROKE, false, move || {
                let st: LayerStyle = LayerStyle::with_stroke(3, [1.0, 1.0, 1.0, 0.95]);
                d.edit(Edit::SetLayerStyle(Some(st)));
            }),
            button(PRO_STYLE_CLEAR, false, move || {
                d.edit(Edit::SetLayerStyle(None));
            }),
        ]),
    ]);
    nodes
}

/// Renders the commercial Pro Astronomy panel (Drizzle, RL Deconvolution, Star FWHM, Comet, Masters).
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Advanced deep-sky and planetary processing controls.
pub(crate) fn pro_astro_panel(d: Desk) -> Vec<NodeId> {
    let psf: Signal<f32> = Signal::new(1.5);
    let iters: Signal<f32> = Signal::new(10.0);
    let cdx: Signal<f32> = Signal::new(2.0);
    let cdy: Signal<f32> = Signal::new(0.0);
    vec![
        button(PRO_BACK, false, move || {
            d.extras.pro_astro.set(false);
        }),
        title(PRO_ASTRO_TITLE),
        equal_row(vec![
            button(PRO_DRIZZLE_2X, true, move || run_drizzle(d, 2)),
            button(PRO_DRIZZLE_3X, false, move || run_drizzle(d, 3)),
        ]),
        control(PRO_RL_SIGMA, psf, 0.5, 4.0),
        control(PRO_RL_ITERS, iters, 1.0, 30.0),
        equal_row(vec![
            button(PRO_RL_APPLY, true, move || {
                let mut opts: DeconvolveOptions = DeconvolveOptions::default();
                opts.set_psf_sigma(psf.get_untracked())
                    .set_iterations(iters.get_untracked().round().max(1.0) as u32);
                d.change(move |doc: &mut Document| {
                    let sharp: Rgba32FImage = Astro::deconvolve_rl(doc.active_image(), &opts)?;
                    doc.edit(Edit::Filter(sharp))?;
                    Ok(DONE.into())
                });
            }),
            button(PRO_STAR_DIAG, false, move || {
                scopes_ui::run_star_diagnostics(d);
                d.extras.workspace.set(WorkspaceMode::Scopes);
            }),
        ]),
        control(PRO_COMET_DX, cdx, -20.0, 20.0),
        control(PRO_COMET_DY, cdy, -20.0, 20.0),
        button(PRO_COMET_STACK, false, move || {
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
            button(PRO_MASTER_BIAS, false, move || {
                run_master(d, MasterKind::Bias)
            }),
            button(PRO_MASTER_DARK, false, move || {
                run_master(d, MasterKind::Dark)
            }),
            button(PRO_MASTER_FLAT, false, move || {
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
