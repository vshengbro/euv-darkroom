use super::*;

#[test]
fn agx_uses_true_inset_log2_sigmoid_outset_and_desaturates_hdr_primaries() {
    let mut grade: ColorGrade = ColorGrade::default();
    grade.set_tone_map(ToneMapOperator::AgX);
    let black: Rgba32FImage = solid(2, 2, [0.0, 0.0, 0.0], 1.0);
    let black_out: [f32; 4] = Develop::color_grade(&black, &grade).get_pixel(0, 0).0;
    close(black_out[0], 0.0, 1.0e-5);
    close(black_out[1], 0.0, 1.0e-5);
    close(black_out[2], 0.0, 1.0e-5);
    let gray: Rgba32FImage = solid(2, 2, [0.18, 0.18, 0.18], 1.0);
    let gray_out: [f32; 4] = Develop::color_grade(&gray, &grade).get_pixel(0, 0).0;
    close(gray_out[0], gray_out[1], 2.0e-3);
    close(gray_out[1], gray_out[2], 2.0e-3);
    assert!(
        gray_out[0] > 0.12 && gray_out[0] < 0.30,
        "unexpected AgX middle gray linear output: {}",
        gray_out[0]
    );
    let mut prev: f32 = -1.0;
    for stop in -8_i32..=6_i32 {
        let v: f32 = 0.18 * (stop as f32).exp2();
        let px: [f32; 4] = Develop::color_grade(&solid(1, 1, [v, v, v], 1.0), &grade)
            .get_pixel(0, 0)
            .0;
        assert!(px[0] >= prev - 1.0e-5 && px[0] <= 1.0001);
        prev = px[0];
    }
    let hdr_red: Rgba32FImage = solid(2, 2, [12.0, 0.0, 0.0], 1.0);
    let red_out: [f32; 4] = Develop::color_grade(&hdr_red, &grade).get_pixel(0, 0).0;
    assert!(red_out[0] > 0.75 && red_out[0] <= 1.0);
    assert!(
        red_out[1] > 0.10 && red_out[2] > 0.05,
        "AgX must desaturate bright red via inset/outset matrices, got {:?}",
        red_out
    );
}

#[test]
fn aces_uses_true_ap1_rrt_odt_matrices_and_matches_reference() {
    let mut grade: ColorGrade = ColorGrade::default();
    grade.set_tone_map(ToneMapOperator::Aces);
    let ref_aces: fn([f32; 3]) -> [f32; 3] = |rgb: [f32; 3]| {
        let r: f32 = rgb[0].max(0.0);
        let g: f32 = rgb[1].max(0.0);
        let b: f32 = rgb[2].max(0.0);
        let ap1: [f32; 3] = [
            0.59719 * r + 0.35458 * g + 0.04823 * b,
            0.07600 * r + 0.90834 * g + 0.01566 * b,
            0.02840 * r + 0.13383 * g + 0.83777 * b,
        ];
        let mut fit: [f32; 3] = [0.0; 3];
        for c in 0..3 {
            let v: f32 = ap1[c];
            let a: f32 = v * (v + 0.0245786) - 0.000090537;
            let d: f32 = v * (0.983729 * v + 0.432_951) + 0.238081;
            fit[c] = a / d;
        }
        [
            (1.60475 * fit[0] - 0.53108 * fit[1] - 0.07367 * fit[2]).clamp(0.0, 1.0),
            (-0.10208 * fit[0] + 1.10813 * fit[1] - 0.00605 * fit[2]).clamp(0.0, 1.0),
            (-0.00327 * fit[0] - 0.07276 * fit[1] + 1.07602 * fit[2]).clamp(0.0, 1.0),
        ]
    };
    for sample in [
        [0.0_f32, 0.0, 0.0],
        [0.18, 0.18, 0.18],
        [1.0, 0.2, 0.05],
        [10.0, 0.0, 0.0],
    ] {
        let actual: [f32; 4] = Develop::color_grade(&solid(1, 1, sample, 1.0), &grade)
            .get_pixel(0, 0)
            .0;
        let expected: [f32; 3] = ref_aces(sample);
        for c in 0..3 {
            close(actual[c], expected[c], 1.0e-4);
        }
    }
}

#[test]
fn film_grain_is_smooth_band_limited_roughness_and_luma_weighted() {
    let mid: Rgba32FImage = solid(64, 64, [0.18, 0.18, 0.18], 1.0);
    let mut grade_off: ColorGrade = ColorGrade::default();
    let mut g_off: FilmGrain = FilmGrain::default();
    g_off.set_amount(0.0).set_size(4.0).set_roughness(0.5);
    grade_off.set_grain(g_off);
    assert_eq!(
        Develop::color_grade(&mid, &grade_off).as_raw(),
        mid.as_raw()
    );
    let mut g_big: FilmGrain = FilmGrain::default();
    g_big
        .set_amount(0.8)
        .set_size(4.0)
        .set_roughness(0.0)
        .set_seed(42);
    let mut grade_big: ColorGrade = ColorGrade::default();
    grade_big.set_grain(g_big);
    let out_big: Rgba32FImage = Develop::color_grade(&mid, &grade_big);
    let mut intra_cell_diffs: usize = 0;
    for y in 0..64 {
        for x in (0..64).step_by(4) {
            let a: f32 = out_big.get_pixel(x, y).0[0];
            let b: f32 = out_big.get_pixel(x + 1, y).0[0];
            if (a - b).abs() > 1.0e-6 {
                intra_cell_diffs += 1;
            }
        }
    }
    assert!(
        intra_cell_diffs > 500,
        "grain with size=4 must be smooth across pixels, not blocky cells (diffs={intra_cell_diffs})"
    );
    let mut g_rough: FilmGrain = g_big;
    g_rough.set_roughness(1.0);
    let mut grade_rough: ColorGrade = ColorGrade::default();
    grade_rough.set_grain(g_rough);
    let out_rough: Rgba32FImage = Develop::color_grade(&mid, &grade_rough);
    let hf_energy: fn(&Rgba32FImage) -> f32 = |im: &Rgba32FImage| {
        let mut e: f32 = 0.0;
        for y in 1..63 {
            for x in 1..63 {
                let c: f32 = im.get_pixel(x, y).0[0];
                let avg: f32 = 0.25
                    * (im.get_pixel(x - 1, y).0[0]
                        + im.get_pixel(x + 1, y).0[0]
                        + im.get_pixel(x, y - 1).0[0]
                        + im.get_pixel(x, y + 1).0[0]);
                let d: f32 = c - avg;
                e += d * d;
            }
        }
        e
    };
    assert!(
        hf_energy(&out_rough) > hf_energy(&out_big) * 1.4,
        "roughness must increase high-frequency grain energy"
    );
    let variance: fn(&Rgba32FImage, f32) -> f32 = |im: &Rgba32FImage, mean: f32| {
        let mut s: f32 = 0.0;
        for px in im.pixels() {
            let d: f32 = px[0] - mean;
            s += d * d;
        }
        s / (im.width() * im.height()) as f32
    };
    let dark: Rgba32FImage = solid(64, 64, [0.002, 0.002, 0.002], 1.0);
    let bright: Rgba32FImage = solid(64, 64, [0.98, 0.98, 0.98], 1.0);
    let var_mid: f32 = variance(&out_rough, 0.18);
    let var_dark: f32 = variance(&Develop::color_grade(&dark, &grade_rough), 0.002);
    let var_bright: f32 = variance(&Develop::color_grade(&bright, &grade_rough), 0.98);
    assert!(var_mid > var_dark * 4.0, "mid={var_mid} dark={var_dark}");
    assert!(
        var_mid > var_bright * 2.0,
        "mid={var_mid} bright={var_bright}"
    );
    let mean_mid: f32 = out_rough.pixels().map(|p: &Rgba<f32>| p[0]).sum::<f32>() / 4096.0;
    close(mean_mid, 0.18, 0.01);
}

#[test]
fn texture_and_clarity_are_halo_free_edge_aware_and_symmetric() {
    let mut step_edge: Rgba32FImage = Rgba32FImage::new(49, 49);
    for y in 0..49 {
        for x in 0..49 {
            let v: f32 = if x < 24 { 0.05 } else { 0.95 };
            step_edge.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let mut adj_clar: Adjustments = Adjustments::default();
    adj_clar.set_clarity(0.8);
    let clar_edge: Rgba32FImage = Develop::develop(&step_edge, &adj_clar);
    let dark_halo: f32 = (0.05 - clar_edge.get_pixel(23, 24).0[0]).abs();
    let bright_halo: f32 = (clar_edge.get_pixel(25, 24).0[0] - 0.95).abs();
    assert!(
        dark_halo < 0.04 && bright_halo < 0.12,
        "guided clarity should suppress edge halos: dark={dark_halo} bright={bright_halo}"
    );
    let mut tex_img: Rgba32FImage = Rgba32FImage::new(33, 33);
    for y in 0..33 {
        for x in 0..33 {
            let v: f32 = if (x + y) % 2 == 0 { 0.35 } else { 0.25 };
            tex_img.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let mut adj_tex: Adjustments = Adjustments::default();
    adj_tex.set_texture(0.8);
    let tex_out: Rgba32FImage = Develop::develop(&tex_img, &adj_tex);
    let orig_diff: f32 = tex_img.get_pixel(16, 16).0[0] - tex_img.get_pixel(17, 16).0[0];
    let new_diff: f32 = tex_out.get_pixel(16, 16).0[0] - tex_out.get_pixel(17, 16).0[0];
    assert!(
        new_diff > orig_diff * 1.25,
        "orig={orig_diff} new={new_diff}"
    );
    let mut neg_tex: Adjustments = Adjustments::default();
    neg_tex.set_texture(-0.8);
    let soft_out: Rgba32FImage = Develop::develop(&tex_img, &neg_tex);
    let soft_diff: f32 = soft_out.get_pixel(16, 16).0[0] - soft_out.get_pixel(17, 16).0[0];
    assert!(
        soft_diff < orig_diff * 0.85,
        "orig={orig_diff} soft={soft_diff}"
    );
    let sym_top: f32 = tex_out.get_pixel(16, 2).0[0];
    let sym_bot: f32 = tex_out.get_pixel(16, 30).0[0];
    close(sym_top, sym_bot, 1.0e-5);
}

#[test]
fn guided_dehaze_removes_haze_and_negative_dehaze_adds_atmospheric_mist() {
    let mut hazy: Rgba32FImage = Rgba32FImage::new(33, 33);
    for y in 0..33 {
        for x in 0..33 {
            let v: f32 = if x < 16 { 0.35 } else { 0.65 };
            hazy.put_pixel(x, y, Rgba([v, v, v, 0.9]));
        }
    }
    let mut pos: Adjustments = Adjustments::default();
    pos.set_dehaze(0.8);
    let dehazed: Rgba32FImage = Develop::develop(&hazy, &pos);
    let orig_span: f32 = hazy.get_pixel(24, 16).0[0] - hazy.get_pixel(8, 16).0[0];
    let pos_span: f32 = dehazed.get_pixel(24, 16).0[0] - dehazed.get_pixel(8, 16).0[0];
    assert!(
        pos_span > orig_span * 1.15,
        "orig={orig_span} pos={pos_span}"
    );
    assert_eq!(dehazed.get_pixel(8, 16).0[3], 0.9);
    let mut neg: Adjustments = Adjustments::default();
    neg.set_dehaze(-0.8);
    let misty: Rgba32FImage = Develop::develop(&hazy, &neg);
    let mist_span: f32 = misty.get_pixel(24, 16).0[0] - misty.get_pixel(8, 16).0[0];
    assert!(
        mist_span < orig_span * 0.85,
        "negative dehaze must add atmospheric mist reducing contrast: orig={orig_span} mist={mist_span}"
    );
    assert!(misty.get_pixel(8, 16).0[0] > hazy.get_pixel(8, 16).0[0]);
    close(
        misty.get_pixel(10, 2).0[0],
        misty.get_pixel(10, 30).0[0],
        1.0e-5,
    );
    assert_eq!(misty.get_pixel(8, 16).0[3], 0.9);
}
