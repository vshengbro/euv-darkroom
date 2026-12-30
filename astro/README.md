<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-astro

**Registration, quality-based stacking and six-band wavelet sharpening.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_astro/index.html)

</div>

---

## Overview

The crate exposes a stateless `Astro` namespace for frame alignment, robust
stacking and wavelet filtering. Input frames are borrowed; the combined image
is owned by the returned `StackResult`.

## Installation

From another project, point Cargo at this local checkout. The example uses the same image type as the workspace.

```sh
cargo add darkroom-astro --path /path/to/euv-darkroom/astro
cargo add image@0.25.10 --no-default-features
```

## Usage

```rust
use darkroom_astro::{Astro, Registration, StackOptions};

fn main() -> Result<(), String> {
    let first = image::Rgba32FImage::from_fn(128, 96, |x, y| {
        let value = if (x as i32 - 64).pow(2) + (y as i32 - 48).pow(2) < 400 { 0.8 } else { 0.01 };
        image::Rgba([value, value, value, 1.0])
    });
    let frames = [&first, &first];
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Planet);
    options.set_keep(0.8);
    options.set_local(true);

    let result = Astro::stack(&frames, &options)?;
    let used: usize = result.get_used();
    let image: image::Rgba32FImage = result.into_image();
    assert!(used > 0);
    assert_eq!(image.dimensions(), (128, 96));
    Ok(())
}
```

### Public API

The crate root re-exports:

- `Astro::align(&[&Rgba32FImage], Registration) -> Result<Vec<Rgba32FImage>, String>`
- `Astro::analyze_stack(&[&Rgba32FImage], &StackOptions) -> Result<StackResult<()>, String>`
- `Astro::stack(&[&Rgba32FImage], &StackOptions) -> Result<StackResult, String>`
- `Astro::stack_in_selection(&[&Rgba32FImage], &StackOptions, &[f32]) -> Result<StackResult, String>`
- `Astro::stack_picked(&[&Rgba32FImage], &StackOptions, Option<&[f32]>, &[bool]) -> Result<StackResult, String>`
- `Astro::measure_rgb(&Rgba32FImage) -> Result<[f32; 4], String>`
- `Astro::shift_rgb(&Rgba32FImage, [f32; 4]) -> Result<Rgba32FImage, String>`
- `Astro::wavelets(&Rgba32FImage, [f32; 6], f32) -> Rgba32FImage`
- `Astro::luma_wavelets(&Rgba32FImage, [f32; 6], [f32; 6], f32) -> Result<Rgba32FImage, String>`
- `Registration::{Planet, Stars, Surface, None}` (`Copy + Debug`)
- `Combine::{Mean, Sigma, Median, Maximum, Trail}` (`Copy + Debug`)
- `StackOptions` (`Clone + Debug + Default`) with `get_*` accessors and
  `set_registration`, `set_combine`, `set_keep` and `set_local` setters
- `StackResult<T = Rgba32FImage>` with `get_image`, `get_used`, `get_rejected`,
  `get_quality`, `get_decisions` and `get_offsets`. Image-bearing results also
  provide `into_image(self) -> Rgba32FImage`.
- `FrameDecision::{Used, BelowCut, Excluded, Blank}` for each input, in original order
- `Offset` with `get_dx`, `get_dy` and `get_rotation`

Fields are not public; access through the generated methods. `into_image`
moves the image out of the result without cloning it. Diagnostic accessors
borrow their fields.

`StackOptions::default()` uses identity registration, arithmetic mean,
`keep = 0.8`, local refinement enabled, search radius 8 and a 4 by 4 grid.
`keep` selects the highest-ranked frames by sampled sharpness, rounding the
count up and retaining at least one. Blank non-reference frames are rejected
when registration is active. The first frame defines output coordinates but
need not pass the quality cut. With registration off, each pixel is sampled at
its original index, including the last row and column.

Use `Astro::analyze_stack` to inspect a proposed full-frame integration. It
uses the same validation, quality ranking, blank rejection and global offsets
as `Astro::stack`, but skips local refinement, pixel combination and allocation
of the output image. The inputs must still fit in memory. The result carries
`()` instead of pixels; it cannot predict per-pixel Sigma rejection.

`Astro::stack` scores a repeatable spread of samples across the whole frame.
`Astro::stack_in_selection` instead examines neighboring pixels covered by one
fixed mask in the original frame coordinates. Supply one finite weight from
zero to one per pixel in row-major order. Each edge uses the lesser coverage
and the lesser alpha of its endpoints. The mask does not crop or blend the
result. An invalid mask or a selection with no visible luminance variation
among eligible frames returns an error. Align moving subjects first.

`Astro::stack_picked` takes one flag per input. Select at least one frame.
A manual pass uses the entire chosen set, without reapplying the keep ratio.
The optional selection still determines the scoring area; the first input is
still the alignment reference, even if its flag is false. Explicitly selecting
an ineligible blank frame is an error. The report distinguishes manually
`Excluded` inputs from automatic `BelowCut` decisions and `Blank` frames.

`get_decisions()` records which frames reached the combiner, not which samples
survived per-pixel rejection. Scores are relative to the input set and are not
confidence estimates. `Blank` means there was not enough variation to register
the frame. Blank and unregistered frames carry identity offsets, not measured
shifts. Other offsets describe global source sampling, not local corrections.

`Mean` computes a coverage-weighted average, equivalent to the arithmetic
mean for opaque frames. `Sigma` performs median absolute deviation clipping
at 2.5 robust standard deviations across RGB channels before averaging; alpha
is never clipped. `Median` and `Maximum` apply the same MAD thresholds
independently per color channel before selecting the median or brightest
channel value. `Trail` instead takes each channel's maximum without rejecting
isolated bright samples. Use `Registration::None` and keep `1.0` for continuous
fixed-tripod trails; single-frame hot pixels also survive. Output alpha is mean coverage across selected frames, including
uncovered pixels. RGB stays straight, not multiplied by the output alpha.

### Algorithms

- **Planet:** iterative thresholded disc moments estimate a subpixel centroid;
  the measured displacement is applied with bilinear resampling.
- **Stars:** local maxima with non-maximum suppression and centroid refinement
  detect up to 96 stars. Invariant pair distance/brightness descriptors seed
  rotation/translation hypotheses; unique star correspondences score them,
  then weighted least squares refines the similarity transform.
- **Surface:** high-pass texture and normalized cross-correlation estimate a
  global offset with parabolic subpixel refinement.
- **Local refinement:** planet and surface stacks can refine a configurable
  grid of texture-correlation points. Two robust smoothing/refinement passes,
  correlation confidence weighting, outlier reset and bilinear displacement
  blending approximate AutoStakkert-style multi-point alignment. `Astro::align`
  uses the global estimator; local refinement is exposed through `Astro::stack`.
- **Wavelets:** six separable 5-tap B3 à-trous levels at dilations 1, 2, 4, 8,
  16 and 32 reconstruct the residual plus all detail bands. Gains are additive
  (`0` neutral, clamped to `-1..=32`). `denoise` sets a soft threshold of
  `0.002 * denoise`; positive denoise also rejects isolated impulses before
  decomposition and isolated detail coefficients. Alpha is unchanged.

- **RGB registration:** `let offsets = Astro::measure_rgb(&image)?;` estimates red and blue corrections relative to green. `let aligned = Astro::shift_rgb(&image, offsets)?;` applies them in `[red_x, red_y, blue_x, blue_y]` order, with positive offsets moving content right and down. Supply manual offsets within ±16 pixels when a common pattern cannot be identified. Measurement ignores near-transparent samples and weights statistics and correlation by alpha; subpixel refinement must finish inside the ±8-pixel automatic search range. Sampling is coverage weighted; uncovered or out-of-frame source coordinates leave that destination channel alone. This corrects uniform translations, not radial lens aberration.
- **Luminance wavelets:** `Astro::luma_wavelets(&image, [0.24, 0.48, 0.36, 0.16, 0.05, 0.0], [0.30, 0.10, 0.0, 0.0, 0.0, 0.0], 1.0)?` matches the lunar preset. At each B3 scale, propagate premultiplied linear luminance and coverage separately, then difference the normalized levels. Shrink detail coefficients by the per-band noise multiplier times the robust scale estimate before applying the gain. The estimate measures the spread of the band, not the sensor read noise. The halo guard blends toward a clamp to the original visible 3 × 3 luminance range. Applying one additive RGB correction preserves channel differences, not channel ratios. This is a separate algorithm, not a change to the RGB filter.

Gains must be in −1 to 5, noise multipliers in 0 to 5 and the guard in 0 to 1. A zero noise multiplier disables shrinkage for that scale. Six zero gains with six zero noise settings leave all pixels unchanged. A zero gain alone still permits denoising. The estimator uses the lower median and 1.4826 times the median absolute deviation, with a maximum of 65,536 deterministic samples stratified over visible pixels. It excludes invalid and fully transparent samples. The input limit is 67,108,864 pixels; actual capacity is memory-dependent. The filter works on the active layer; selection and layer masks are handled by the editor, not by the standalone API.

Registration runs across frames with Rayon; stack combination runs across
output rows. Processing borrows input frames and allocates only diagnostic
vectors, registration grids and output/working images, not a full aligned
clone per input frame.

### Constraints and errors

- Inputs must be nonempty, equally sized, at least 2 by 2 pixels, and contain
  only finite floats.
- `keep` must be finite and in `0..=1`; `grid_size` must be in `1..=16`.
- A blank reference is an error for active registration. Identity registration
  accepts blank/transparent frames.
- Star registration needs at least three detections in both frames and three
  consistent matches. If matching fails it returns identity displacement
  rather than inventing a transform.
- Texture correlation needs measurable texture; featureless patches fall back
  to the global displacement.
- Translation and small-angle rotation are supported. Perspective, scale,
  derotation for atmospheric dispersion, image pyramidal registration and
  subpixel drizzle are not implemented.
- Areas sampled outside the source contribute transparent black; edge loss is
  expected for large displacements. There is no border replication during
  frame registration.
- Very large images or frame counts are CPU/memory bound; the correlation
  search is bounded by `search_radius` and the local grid by `grid_size`.

`Astro::star_mask(&image, 5.0, 3.0, 2.0)` returns a row-major selection and the number of compact candidates on the entire input layer. The threshold is in estimated noise units, the solid radius and added feather are in source pixels, and overlapping disks merge by maximum. A blank field returns zero candidates and a plane of zeros. This detector is independent of the limited registration landmark list and does not perform catalog identification. It uses a six-pixel local sky perimeter, so unresolved, diffuse and edge sources can be missed.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-astro -- --check
cargo clippy -p darkroom-astro --all-targets --all-features -- -D warnings
cargo test -p darkroom-astro --all-features
cargo doc -p darkroom-astro --no-deps
```

Tests cover known subpixel planetary shifts, star rotation/translation,
texture offsets, local/global registration behavior, all combiners, robust
outlier rejection, straight-alpha transparency, blank/mismatched/invalid
inputs, deterministic multi-frame noise reduction, neutral wavelet identity
and wavelet impulse suppression.

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
