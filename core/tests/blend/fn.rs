use super::*;

#[test]
fn all_27_blend_modes_roundtrip_keys_and_produce_finite_hdr_outputs() {
    assert_eq!(BlendMode::all().len(), 27);
    let samples: [[f32; 3]; 5] = [
        [0.0, 0.0, 0.0],
        [0.5, 0.25, 0.75],
        [1.0, 1.0, 1.0],
        [-0.5, 2.5, 8.0],
        [3.0, -1.0, 0.0],
    ];
    for &mode in BlendMode::all() {
        assert_eq!(BlendMode::from_key(mode.key()), Some(mode));
        for &d in &samples {
            for &s in &samples {
                let out: [f32; 3] = mode.blend_rgb(d, s);
                assert!(
                    out.iter().all(|v: &f32| v.is_finite()),
                    "mode {:?} produced non-finite {:?} for d={:?} s={:?}",
                    mode,
                    out,
                    d,
                    s
                );
            }
        }
    }
}

#[test]
fn soft_light_color_dodge_and_screen_handle_hdr_without_nan_or_sign_flip() {
    let sl: [f32; 3] = BlendMode::SoftLight.blend_rgb([-0.25, 0.5, 2.0], [0.8, 0.75, 0.9]);
    assert!(sl.iter().all(|v: &f32| v.is_finite()));
    let cd: [f32; 3] = BlendMode::ColorDodge.blend_rgb([0.5, 2.0, 0.0], [1.0, 2.0, 1.0]);
    assert!(cd[0] >= 0.99 && cd[0].is_finite());
    assert!(cd[1] >= 2.0 && cd[1].is_finite());
    assert_eq!(cd[2], 0.0);
    let sc: [f32; 3] = BlendMode::Screen.blend_rgb([2.0, 0.5, 0.0], [2.0, 0.5, 1.0]);
    assert!(sc[0] >= 2.0);
    assert!((sc[1] - 0.75).abs() < 1.0e-5);
    assert!((sc[2] - 1.0).abs() < 1.0e-5);
}

#[test]
fn hsl_component_modes_preserve_expected_luma_and_chroma() {
    let backdrop: [f32; 3] = [0.2, 0.6, 0.3];
    let source: [f32; 3] = [0.8, 0.2, 0.1];
    let lum: [f32; 3] = BlendMode::Luminosity.blend_rgb(backdrop, source);
    let src_pdf_l: f32 = 0.3 * source[0] + 0.59 * source[1] + 0.11 * source[2];
    let out_pdf_l: f32 = 0.3 * lum[0] + 0.59 * lum[1] + 0.11 * lum[2];
    assert!((src_pdf_l - out_pdf_l).abs() < 1.0e-3);
    let color: [f32; 3] = BlendMode::Color.blend_rgb(backdrop, source);
    let dst_pdf_l: f32 = 0.3 * backdrop[0] + 0.59 * backdrop[1] + 0.11 * backdrop[2];
    let col_pdf_l: f32 = 0.3 * color[0] + 0.59 * color[1] + 0.11 * color[2];
    assert!((dst_pdf_l - col_pdf_l).abs() < 1.0e-3);
}
