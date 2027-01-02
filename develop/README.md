<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-develop

**Linear-light RAW development, commercial color grading, 3D LUTs, film stocks, optical bokeh, panorama/HDR and broadcast scopes.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_develop/index.html)

</div>

---

## Overview

`darkroom-develop` implements scene-referred linear RGBA32F photo development, commercial color grading, creative optical finishing, computational multi-frame merging, and real-time broadcast scopes. Pixels remain straight-alpha linear sRGB `f32` throughout (`image::Rgba32FImage`), preserving unclamped HDR values above `1.0`. The crate provides 19-control global development (`Adjustments`), single-pass fused develop+grade+LUT evaluation, `Auto WB`, radix-accelerated `Auto Tone`, automatic horizon tilt estimation, `CameraCalibration`, `ParametricCurve`/`PointCurve`, 8-band `HslMixer`, 3-way `ColorWheels`, `ChannelMixer`, ACES/AgX/Filmic/Reinhard `ToneMapOperator`, tetrahedral `.cube`/`.3dl`/HaldCLUT `CubeLut` application plus 3D `.cube` LUT baking and export, 6 `FilmStock` emulations (`Portra400`, `Velvia50`, `Kodachrome64`, `Cinestill800T`, `TriX400`, `Hp5Plus`), `orton_glow`, `tilt_shift_blur`, FFT-accelerated polygonal `lens_blur_bokeh`, luminance-guided `frequency_separation_retouch`, CaptureOne-style `uniform_skin_tones`, 4-method OKLab `denoise_advanced` (Non-Local Means, Wavelet Bayes, Guided Filter, Bilateral), `unsharp_mask`, `high_pass_sharpen`, `LocalAdjustment` masking, optical `LensCorrection` and `PostCropVignette`, phase-correlated `hdr_merge_deghosted`, `focus_stack_aligned`, `stitch_panorama`, display diagnostics (False Color IRE, Zebra, Focus Peaking, Gamut Warning, Soft Proof), and parallel `ImageScopes` (Histogram, Waveform, RGB Parade, Vectorscope, 11-Zone Exposure, and CIE 1931 Gamut Grid).

## Installation

From another project, point Cargo at this local checkout:

```sh
cargo add darkroom-develop --path /path/to/euv-darkroom/develop
cargo add image@0.25.10 --no-default-features
```

## Usage

```rust
use darkroom_develop::{
    Adjustments, CameraCalibration, ColorGrade, Develop, FilmStock, ParametricCurve,
};
use image::Rgba32FImage;

fn main() {
    let image: Rgba32FImage =
        Rgba32FImage::from_pixel(640, 480, image::Rgba([0.18, 0.22, 0.28, 1.0]));
    let mut settings: Adjustments = Adjustments::default();
    settings.set_exposure(0.5);
    settings.set_contrast(0.15);
    let graded: Rgba32FImage = Develop::develop_and_grade_fused(
        &image,
        &settings,
        &CameraCalibration::default(),
        &ParametricCurve::default(),
        &ColorGrade::default(),
        None,
    );
    let film: Rgba32FImage = Develop::apply_film_emulation(&graded, FilmStock::Portra400, 0.8);
    let scopes = Develop::compute_scopes(&film, 256, 128, 128);
    assert_eq!(scopes.get_scope_width(), 256);
}
```

### Key namespaces and APIs

- **Core develop & auto analysis**: `Develop::develop`, `Develop::develop_and_grade_fused`, `Develop::gray_card`, `Develop::auto_white_balance`, `Develop::auto_tone`, `Develop::auto_levels`, `Develop::estimate_horizon_angle`, `Develop::stretch_display`, `Develop::visible_levels`, `Develop::range_mask`.
- **Grading, curves, LUTs & creative optics**: `Develop::color_grade`, `Develop::apply_camera_calibration`, `Develop::apply_local_adjustments`, `Develop::bake_lut_3d`, `Develop::export_cube_lut`, `Develop::apply_lut`, `CubeLut::{parse_cube, parse_3dl, from_hald_clut}`, `Develop::apply_film_emulation`, `Develop::orton_glow`, `Develop::tilt_shift_blur`, `Develop::lens_blur_bokeh`, `Develop::frequency_separation_retouch`, `Develop::uniform_skin_tones`, `Develop::bw_channel_mixer`.
- **Denoise, sharpen, optics & computational merging**: `Develop::denoise_advanced`, `Develop::unsharp_mask`, `Develop::high_pass_sharpen`, `Develop::lens_correct`, `Develop::apply_post_crop_vignette`, `Develop::calibrate`, `Develop::calibrate_normalized`, `Develop::remove_gradient`, `Develop::extract_background_poly`, `Develop::exposure_fusion`, `Develop::hdr_merge`, `Develop::hdr_merge_deghosted`, `Develop::focus_stack`, `Develop::focus_stack_aligned`, `Develop::stitch_panorama`.
- **Broadcast scopes & display diagnostics**: `Develop::compute_scopes`, `Develop::compute_cie_1931_gamut_grid`, `Develop::render_false_color_ire`, `Develop::render_zebra`, `Develop::render_focus_peaking`, `Develop::render_gamut_warning`, `Develop::soft_proof`.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-develop -- --check
cargo clippy -p darkroom-develop --all-targets --all-features -- -D warnings
cargo test -p darkroom-develop --all-features
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-develop --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
