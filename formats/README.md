<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-formats

**Linear RGBA32F image input, astronomy sequences and high-bit-depth output.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_formats/index.html)

</div>

---

## Overview

`darkroom-formats` decodes files into straight-alpha `image::Rgba32FImage` frames, reads layered PSD raster documents, and encodes one linear image at a time. Integer raster formats are treated as sRGB on import and export; OpenEXR, FITS, SER, HDR, 32-bit PSD, and floating-point TIFF remain linear. Alpha is never premultiplied.

The crate uses `image = 0.25.10` and Rayon. Camera RAW development is available through an optional, native-only `rawler` feature backed by `rawler`.

## Installation

From another project, point Cargo at this local checkout. The example uses the same image type as the workspace.

```sh
cargo add darkroom-formats --path /path/to/euv-darkroom/formats
cargo add image@0.25.10 --no-default-features
```

For camera RAW on native targets, add `--features rawler` to the first command.

## Usage

```rust
use darkroom_formats::Formats;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = image::Rgba32FImage::new(32, 24);
    let bytes = Formats::encode(&input, "exr")?;
    let frames = Formats::decode(&bytes, "exr")?;
    let preview = Formats::preview(&frames[0], 2048);
    let png = Formats::encode(&frames[0], "png")?;
    assert_eq!(preview.dimensions(), (32, 24));
    assert!(png.starts_with(b"\x89PNG"));
    Ok(())
}
```

Public API:

```text
pub struct Formats;

pub enum PsdBlend {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Lighten,
    Darken,
    Difference,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Exclusion,
}

pub struct PsdLayer;

impl PsdLayer {
    pub fn new(
        name: String,
        visible: bool,
        opacity: f32,
        blend: PsdBlend,
        image: image::Rgba32FImage,
    ) -> Result<Self, String>;
    pub fn with_mask(self, mask: Vec<f32>, enabled: bool) -> Result<Self, String>;
    pub fn with_clipped(self, clipped: bool) -> Self;
    pub fn mask(&self) -> Option<&[f32]>;
    pub fn get_mask_enabled(&self) -> bool;
    pub fn get_clipped(&self) -> bool;
}

impl Formats {
    pub fn decode(bytes: &[u8], extension: &str) -> Result<Vec<image::Rgba32FImage>, String>;
    pub fn encode(image: &image::Rgba32FImage, extension: &str) -> Result<Vec<u8>, String>;
    pub fn preview(image: &image::Rgba32FImage, max_side: u32) -> image::RgbaImage;
    pub fn decode_psd(bytes: &[u8]) -> Result<Vec<PsdLayer>, String>;
    pub fn encode_psd(layers: &[PsdLayer]) -> Result<Vec<u8>, String>;
    pub fn encode_psb(layers: &[PsdLayer]) -> Result<Vec<u8>, String>;
}
```

Extensions are case-insensitive and supplied without a dot.

### Capture information

`Formats::camera_info(&bytes)` extracts available camera, lens, exposure, aperture, ISO, focal length and capture time as display pairs from JPEG EXIF or a classic TIFF header. It reads bounded directories, not the full raster. It does not report GPS or write metadata. Missing, unsupported or malformed fields need not prevent photo decoding. Native RAW development writes oriented samples directly to the destination image; a recognized EXIF header alone does not establish camera decoder support.

### Decode formats

| Extension                                                                   | Behavior                                                                                                 |
| :-------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------- |
| `png`                                                                       | 8/16-bit PNG, normalized from sRGB to linear                                                             |
| `tif`, `tiff`                                                               | First TIFF image, 8/16-bit sRGB or 32-bit float linear; EXIF orientation applied                         |
| `jpg`, `jpeg`                                                               | High-quality JPEG decode; EXIF orientation applied; alpha becomes opaque                                 |
| `webp`                                                                      | First WebP frame, 8-bit sRGB                                                                             |
| `bmp`                                                                       | 8/16-bit BMP through the `image` decoder                                                                 |
| `gif`                                                                       | All animation frames as linear RGBA32F                                                                   |
| `hdr`                                                                       | Radiance RGBE, preserved as linear HDR                                                                   |
| `pnm`                                                                       | PNM/PFM variants supported by the `image` decoder                                                        |
| `exr`                                                                       | Non-deep RGB/RGBA OpenEXR, 16/32-bit float samples, linear HDR                                           |
| `fits`, `fit`                                                               | All non-empty image HDUs; mono, planar RGB, or RGBA; BITPIX 8/16/32/64 and -32/-64; BSCALE/BZERO applied |
| `ser`                                                                       | Mono, Bayer, RGB and BGR; 1–16 bits; both byte orders; optional timestamp trailer                        |
| `raw`, `dng`, `cr2`, `cr3`, `nef`, `nrw`, `arw`, `orf`, `raf`, `rw2`, `pef` | Native `rawler` feature only; first RAW image developed to linear sRGB primaries                         |

### Encode formats

| Extension     | Encoding                                                                                                         |
| :------------ | :--------------------------------------------------------------------------------------------------------------- |
| `png`         | 16-bit RGBA, sRGB transfer, straight alpha                                                                       |
| `tif`, `tiff` | 16-bit RGBA, sRGB transfer, straight alpha                                                                       |
| `jpg`, `jpeg` | 8-bit RGB, sRGB transfer, quality 95; alpha discarded                                                            |
| `webp`        | Lossless 8-bit RGBA, sRGB transfer, straight alpha                                                               |
| `exr`         | RGBA32F OpenEXR, linear values and alpha preserved                                                               |
| `fits`, `fit` | Big-endian float32; grayscale images use two axes, color images use three planar axes, alpha uses a fourth plane |

### PSD / PSB layer exchange

`Formats::decode_psd` reads PSD v1 and PSB v2 RGB files with 8/16-bit sRGB or 32-bit linear samples and RAW, PackBits RLE, ZIP or ZIP-with-prediction channel compression. It returns bottom-to-top `PsdLayer` values with names, visibility, opacity, blend mode, straight alpha, independent masks and clipping. Smaller in-canvas layer rectangles are padded to the full canvas with transparent black. A file without layer records becomes one opaque `Background` layer. `Formats::encode_psd` and `Formats::encode_psb` write 32-bit linear RGB layers and preserve signed HDR values, negative zero, colors under transparent alpha, mask precision and clipping metadata. PSB export uses ZIP-with-prediction where it reduces size and otherwise falls back to RAW/RLE.

PSD export deliberately excludes editable curves, selections and color profiles. Callers that need a visual equivalent must bake curves into each supplied layer first; masks and clipping remain independent. Layer opacity is quantized to PSD's 8-bit field, while mask samples use the document depth and are not reduced to 8 bits. Layer groups, adjustment layers, smart objects, global/vector masks, parameterized masks, extra channels and off-canvas layers are rejected. Integer PSD samples without an embedded profile are interpreted as sRGB; this codec does not perform ICC color management.

### SER frame windows

`SerWindow` validates a SER v3 header and selects a one-based inclusive frame range without loading the whole recording. The caller reads exactly `get_length()` bytes at `get_offset()` and passes that payload to `decode`. Offsets are absolute file offsets and use `u64`, including on WebAssembly.

```rust
use darkroom_formats::SerWindow;
use std::{fs::File, io::{Read, Seek, SeekFrom}};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut file = File::open("capture.ser")?;
    let mut header = [0u8; SerWindow::HEADER_SIZE];
    file.read_exact(&mut header)?;
    let window = SerWindow::parse(&header, file.metadata()?.len(), 10, 20, false)?;
    file.seek(SeekFrom::Start(window.get_offset()))?;
    let mut payload = vec![0; window.get_length()];
    file.read_exact(&mut payload)?;
    let frames = window.decode(&payload)?;
    assert_eq!(frames.len(), 11);
    Ok(())
}
```

`parse` accepts a header slice of at least `SerWindow::HEADER_SIZE` (178 bytes) or a longer slice, plus the caller-observed file length. It rejects invalid ranges, headers, color IDs, depths, endian flags, overflow, and payload/trailer lengths that are not exact. The optional SER timestamp trailer must contain exactly eight bytes for every frame in the recording, not just the selected range. The selected range is subject to the existing encoded, frame-count, per-frame, and decoded-memory limits; the unselected recording may exceed those limits, including 4096 frames and 4 GiB.

The spec convention is endian flag `1` = little-endian and `0` = big-endian; `siril = true` inverts that interpretation. Mono samples at depths 1–8 are MSB-aligned, and 9–16-bit samples use the declared byte order with their declared white point. There is no endian guessing. `Formats::decode(bytes, "ser")` retains its normal whole-input limits and spec byte convention and shares the same parser and decoder.

### Safety and limits

- Each whole-file input is limited to 512 MiB, 67,108,864 pixels per frame and 4096 frames. The decoded RGBA32F budget is 1 GiB on 64-bit desktop targets and 256 MiB on WebAssembly, Android, iOS and OpenHarmony. The limits apply together; the document imposes separate layer and project-size limits. `SerWindow` applies encoded, frame-count, and decoded limits to the selected range while validating the full recording length with `u64` arithmetic.
- Dimensions, frame counts, payload lengths, FITS block boundaries, SER trailers, and numeric conversions are checked before allocation or indexing.
- Non-finite encoder samples are rejected.
- The `rawler` feature is native-only. `rawler` performs the actual sensor decode, black/white normalization, demosaic, white balance, color calibration, cropping, Fuji rotation, and orientation handling. Its internal allocations are not sandboxed, so callers should apply an outer process memory limit for untrusted RAW files.

### Limitations

- Animated WebP is not decoded; only its first frame is returned.
- Bayer SER supports RGGB, GRBG, GBRG and BGGR (IDs 8–11) with bilinear interpolation on frames at least 2 × 2. Other CFA patterns are unsupported.
- FITS tiled/compressed images, binary tables, and checksum validation are outside the image-HDU reader; non-image HDUs are skipped.
- OpenEXR deep data, arbitrary channel layouts, and non-RGB layers are unsupported.
- PSD support is limited to the raster-layer contract described above; it is not a complete Photoshop document implementation.
- RAW support matches `rawler` 0.8.0 and is intentionally excluded from the default WASM build.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-formats -- --check
cargo clippy -p darkroom-formats --all-targets --all-features -- -D warnings
cargo test -p darkroom-formats --all-features
cargo doc -p darkroom-formats --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
