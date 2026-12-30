<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-develop

**Linear-light development, sensor calibration and sky-background correction.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_develop/index.html)

</div>

---

## Overview

Scene-referred, linear-light image development for landscape and astrophotography workflows. Input and output pixels are `image::Rgba32FImage` (`image 0.25.10`): straight alpha, linear sRGB RGB, and `f32` channels. Values above `1.0` are valid HDR data and are not tone-mapped or clipped by `Develop::develop`.

## Installation

From another project, point Cargo at this local checkout. The example uses the same image type as the workspace.

```sh
cargo add darkroom-develop --path /path/to/euv-darkroom/develop
cargo add image@0.25.10 --no-default-features
```

## Usage

```rust
use darkroom_develop::{Adjustments, Develop, Rgba32FImage};

fn main() {
    let image: Rgba32FImage = Rgba32FImage::new(640, 480);
    let mut settings: Adjustments = Adjustments::default();
    settings.set_exposure(1.0);
    settings.set_contrast(0.2);
    let output: Rgba32FImage = Develop::develop(&image, &settings);
    let bins: [[u32; 256]; 3] = Develop::histogram(&output);
    assert_eq!(bins[0].iter().sum::<u32>(), 640 * 480);
}
```

`Develop::gray_card(&image, x, y)` returns absolute `[temperature, tint]` settings for a known neutral patch, not Kelvin or an incremental shift. It samples up to 25 original pixels and rejects unsuitable or out-of-range references. It does not modify the input.

`LinearRange::excursions([r, g, b, a])` classifies a single straight-alpha composite sample as `[any_below_zero, any_above_one]`. Both flags can be true. Non-finite samples and non-positive alpha return two false flags. Evaluate before display stretching or sRGB conversion.

### Public API

```text
pub struct Develop;

impl LinearRange {
    pub fn excursions(pixel: [f32; 4]) -> [bool; 2];
}

impl Develop {
    pub fn gray_card(image: &Rgba32FImage, x: u32, y: u32) -> Option<[f32; 2]>;
    pub fn develop(image: &Rgba32FImage, settings: &Adjustments) -> Rgba32FImage;
    pub fn histogram(image: &Rgba32FImage) -> [[u32; 256]; 3];
    pub fn visible_histogram(image: &Rgba32FImage) -> [[u32; 256]; 3];
    pub fn visible_levels(image: &Rgba32FImage, selection: Option<&[f32]>)
        -> Result<([[u32; 256]; 3], LinearRange), String>;
    pub fn range_mask(image: &Rgba32FImage, side: RangeSide) -> Vec<f32>;
    pub fn calibrate(
        light: &Rgba32FImage,
        dark: Option<&Rgba32FImage>,
        flat: Option<&Rgba32FImage>,
        bias: Option<&Rgba32FImage>,
    ) -> Result<Rgba32FImage, String>;
    pub fn auto_levels(image: &Rgba32FImage) -> Rgba32FImage;
    pub fn stretch_display(image: &mut Rgba32FImage, automatic: bool) -> bool;
    pub fn remove_gradient(image: &Rgba32FImage) -> Rgba32FImage;
    pub fn reduce_stars(image: &Rgba32FImage, amount: f32, threshold: f32) -> Rgba32FImage;
    pub fn exposure_fusion(images: &[&Rgba32FImage]) -> Result<Rgba32FImage, String>;
}
```

`Adjustments` implements `Clone`, `Copy`, `Debug`, `Default`, and `From<[f32; 17]>`. Every default control is `0.0`. Fields are crate-private; use typed `get_<control>()` and `set_<control>(f32)` accessors. Array conversion order is exposure, contrast, highlights, shadows, whites, blacks, temperature, tint, saturation, vibrance, clarity, dehaze, vignette, sharpen, denoise, stretch, gradient. The independent `chroma_noise` control defaults to zero and is not part of the legacy array conversion.

### Adjustments

All controls are clamped to their documented range. NaN settings are treated as zero. Exposure is measured in stops; all other controls are normalized strengths.

| Field          | Range                      | Meaning                                                                          |
| -------------- | -------------------------- | -------------------------------------------------------------------------------- |
| `exposure`     | EV, effectively `-10..=10` | Multiplies linear RGB by `2^EV`.                                                 |
| `contrast`     | `-1..=1`                   | Log-space contrast around linear scene gray `0.18`; positive increases contrast. |
| `highlights`   | `-1..=1`                   | Positive brightens highlights; negative recovers them.                           |
| `shadows`      | `-1..=1`                   | Positive lifts shadows without lifting exact black.                              |
| `whites`       | `-1..=1`                   | Positive raises high luminances; negative lowers them.                           |
| `blacks`       | `-1..=1`                   | Positive lifts the black endpoint; negative crushes it.                          |
| `temperature`  | `-1..=1`                   | Positive warms (more red, less blue); negative cools.                            |
| `tint`         | `-1..=1`                   | Positive is magenta (less green); negative is green.                             |
| `saturation`   | `-1..=1`                   | `-1` produces luminance gray; positive increases saturation.                     |
| `vibrance`     | `-1..=1`                   | Boosts less-saturated colors more strongly than already saturated colors.        |
| `clarity`      | `-1..=1`                   | Midtone local contrast using a large-scale luminance high-pass.                  |
| `dehaze`       | `0..=1`                    | Dark-channel/transmission restoration blended by strength.                       |
| `vignette`     | `0..=1`                    | Radial optical darkening, strongest at the corners.                              |
| `sharpen`      | `0..=1`                    | Luminance-only unsharp mask to limit color halos.                                |
| `denoise`      | `0..=1`                    | Edge-aware `3x3` bilateral luminance-range filter.                               |
| `chroma_noise` | `0..=1`                    | Independent `3x3` chroma-only bilateral filter preserving luminance and edges.   |
| `stretch`      | `0..=1`                    | Astro asinh stretch, normalized so `0 -> 0` and `1 -> 1`; HDR remains above one. |
| `gradient`     | `0..=1`                    | Sky darkening that increases toward the top edge.                                |

`Develop::develop` returns a bit-identical clone when every control is exactly zero. Otherwise it applies, in order: exposure, white balance, contrast, highlights/shadows/whites/blacks, saturation/vibrance, asinh stretch, clarity, dehaze, denoise, chroma noise, sharpen, vignette, and gradient. Alpha is copied unchanged and never participates in filtering. Fully transparent pixels retain their hidden RGB exactly and are excluded from both denoising neighborhoods; an entirely transparent image skips denoising work. Chroma filtering uses local luminance/chroma ranges as bilateral sigmas and a shared weight per neighbor, then reconstructs RGB around the source luminance. Flat colors are returned unchanged. Empty images are supported. Negative RGB is clamped to zero during non-neutral processing of visible pixels; NaN RGB becomes zero and positive infinity is bounded to `f32::MAX`.

### Histogram

`Develop::histogram` counts each RGB channel independently after the IEC sRGB transfer function, rounding to the nearest 8-bit bin. Linear values `<= 0` count in bin 0 and values `>= 1` count in bin 255. Alpha is ignored by this method. `Develop::visible_histogram` instead counts each pixel with positive coverage once, excluding fully transparent pixels. The histogram is display-referred; the image itself remains linear HDR.

`Develop::visible_levels` retains the whole-image display bins and counts finite visible pixels with any linear channel below zero or above one. The optional selection must have one finite weight in `[0, 1]` per pixel, in row-major order. Every positive weight includes the pixel once. `get_below()` and `get_above()` give per-channel counts; `get_shadows()` and `get_highlights()` count each pixel once per side, even if several channels cross the same limit.

`Develop::range_mask` returns a binary mask of the full composite for `RangeSide::Below` or `RangeSide::Above`. Intersect it with existing coverage to preserve feathering. Exact zero and one are in range; an excursion does not establish that a camera sensor clipped.

### Astro calibration

`Develop::calibrate` uses bias-corrected frames:

```text
base  = (light - bias) - (dark - bias)      when dark is present
output = base / (flat - bias)               when flat is present
output = base                               otherwise
```

Missing bias is zero. Missing dark/flat frames skip their terms. Every flat divisor must be finite and greater than `1e-6`; otherwise calibration fails. All frames must be non-empty, dimensionally identical, and have finite RGB values. Negative calibrated values are clamped to zero, alpha comes from `light`, and positive HDR values are retained. With no calibration frames, a valid light frame is returned unchanged.

### Levels and sky extraction

- `Develop::auto_levels` independently stretches each RGB channel between robust 0.1% and 99.9% sample endpoints. Images up to 65,536 pixels use every pixel. Larger images use one pixel from each block of `ceil(pixel_count / 65536)` consecutive pixels, including the last partial block. A deterministic offset varies within each block so a periodic sensor pattern cannot lock sampling to a single fixed column. Detection and all three channels share the same positions, with a hard cap of 65,536 samples per channel. Constant channels and empty images are unchanged. This is a display-normalization operation and intentionally maps the white endpoint to `1.0`.
- `Develop::stretch_display` mutates an owned disposable linear display image in place without cloning the full frame. Automatic mode returns `false` without changes unless at least 95% of visible samples are strictly above `1.0` in all three RGB channels and the robust endpoints contain usable variation. Manual mode forces the active state, including for flat images. Alpha and nonpositive-alpha pixels are preserved, and transparent pixels do not participate in measurement.
- `Develop::remove_gradient` estimates sky background from per-row and per-column channel medians, smooths each profile, and subtracts their separable model. It is intended for broad sky gradients, not lens vignetting or structured nebulosity. Alpha is preserved; empty images are supported.

### Additional operations

- `reduce_stars(image, amount, threshold)` suppresses relative luminance high-pass peaks. `amount = 0` is identity; both arguments are clamped to `0..=1`.
- `exposure_fusion(images)` combines aligned exposures using per-pixel well-exposedness, local contrast, and chroma weights. It rejects an empty list, empty/mismatched frames, and non-finite RGB. One valid input is returned unchanged. Alpha comes from the first input.

### Constraints and limitations

- RGB must be linear sRGB. No decode, demosaic, ICC transform, or output tone mapping is performed.
- Multi-frame operations require pixel-aligned frames of identical dimensions; there is no registration or motion correction.
- Calibration does not rescale flats to a common median or compensate for defective pixels.
- Local filters use reflected/clamped image borders and are deterministic. Rayon parallelizes pixel work and histogram reduction.
- The crate does not currently provide tone curves, lens correction, focus stacking, or cosmetic blemish removal.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-develop -- --check
cargo clippy -p darkroom-develop --all-targets --all-features -- -D warnings
cargo test -p darkroom-develop --all-features
cargo doc -p darkroom-develop --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
