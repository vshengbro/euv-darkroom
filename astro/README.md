<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-astro

**Deep-sky and planetary astrophotography engine: registration, 9 combiners, Drizzle, DBE, Starless, WCS astrometry and wavelet sharpening.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_astro/index.html)

</div>

---

## Overview

`darkroom-astro` exposes the stateless `Astro` namespace for deep-sky, wide-field, lunar, solar, and planetary linear-HDR astrophotography. It provides full-360° star/planet/surface registration (including FFT subpixel phase correlation and AutoStakkert-style adaptive multi-AP planetary stacking), 9 robust combiners with rejection maps and sky normalization, 2×/3× Drizzle and Bayer Drizzle, regularized Moffat TV-RL and FFT Wiener deconvolution, morphological `extract_starless` / `recompose_stars`, `scnr`, `stretch_ghs` / `stretch_arcsinh` / `stretch_mtf` / radix-accelerated `auto_stf`, `photometric_color_calibrate`, Thin-Plate Spline Dynamic Background Extraction (`extract_background_dbe`), `reduce_stars_morph`, `repair_star_cores`, narrowband palette blending (`SHO`, `HOO`, `Foraxx`, `HaRGB`), à-trous `hdr_multiscale_transform`, FITS WCS `TAN+SIP` astrometric projection, WCS mosaic reprojection, sky catalog projection, comet ephemeris dual-pass stacking, oblate planetary derotation, master calibration builders, cosmetic correction, local normalization, 3×3 star tilt/FWHM diagnostics, and 6-band RGB/Luminance/OKLab B3 à-trous wavelets.

## Installation

From another project, point Cargo at this local checkout:

```sh
cargo add darkroom-astro --path /path/to/euv-darkroom/astro
cargo add image@0.25.10 --no-default-features
```

## Usage

```rust
use darkroom_astro::{Astro, AutoStfOptions, Registration, StackOptions};

fn main() -> Result<(), String> {
    let first = image::Rgba32FImage::from_fn(128, 96, |x, y| {
        let value = if (x as i32 - 64).pow(2) + (y as i32 - 48).pow(2) < 400 {
            0.8
        } else {
            0.01
        };
        image::Rgba([value, value, value, 1.0])
    });
    let frames = [&first, &first];
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Planet);
    options.set_keep(0.8);
    options.set_local(true);

    let result = Astro::stack(&frames, &options)?;
    assert!(result.get_used() > 0);
    let stretched = Astro::auto_stf(result.get_image(), &AutoStfOptions::default())?;
    assert_eq!(stretched.dimensions(), (128, 96));
    Ok(())
}
```

### Key namespaces and APIs

- **Registration, stacking & masters**: `Astro::align`, `Astro::align_surface_fft`, `Astro::analyze_stack`, `Astro::stack`, `Astro::stack_in_selection`, `Astro::stack_picked`, `Astro::stack_with_rejection_maps`, `Astro::place_adaptive_aps`, `Astro::stack_adaptive_aps`, `Astro::analyze_lucky_telemetry`, `Astro::stabilize_roi`, `Astro::build_master`, `Astro::build_master_flat_calibrated`, `Astro::calibrate_optimized`, `Astro::cosmetic_correct`, `Astro::local_normalize`, `Astro::drizzle`, `Astro::drizzle_bayer`.
- **Deep-sky processing & color calibration**: `Astro::extract_background_dbe`, `Astro::extract_starless`, `Astro::recompose_stars`, `Astro::reduce_stars_morph`, `Astro::repair_star_cores`, `Astro::scnr`, `Astro::stretch_ghs`, `Astro::stretch_arcsinh`, `Astro::stretch_mtf`, `Astro::auto_stf`, `Astro::neutralize_background`, `Astro::photometric_color_calibrate`, `Astro::blend_narrowband`, `Astro::hdr_multiscale_transform`, `Astro::stitch_mosaic`.
- **Deconvolution, wavelets, planetary & astrometry**: `Astro::estimate_moffat_psf`, `Astro::deconvolve_rl`, `Astro::deconvolve_rl_regularized`, `Astro::deconvolve_wiener_psf`, `Astro::wavelets`, `Astro::luma_wavelets`, `Astro::luma_wavelets_oklab`, `Astro::measure_rgb`, `Astro::shift_rgb`, `Astro::stack_comet`, `Astro::stack_comet_ephemeris`, `Astro::derotate_planet`, `Astro::derotate_planet_oblate`, `Astro::star_mask`, `Astro::measure_stars`, `Astro::analyze_star_tilt`, `Astro::wcs_pixel_to_sky`, `Astro::wcs_sky_to_pixel`, `Astro::reproject_wcs_mosaic`, `Astro::project_catalog_objects`.

### Constraints

- Inputs must be non-empty, finite linear RGBA32F frames within the 67,108,864-pixel frame budget.
- Multi-frame operations borrow input slices without duplicating every aligned frame in memory and run across frames and scanlines with Rayon.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-astro -- --check
cargo clippy -p darkroom-astro --all-targets --all-features -- -D warnings
cargo test -p darkroom-astro --all-features
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-astro --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
