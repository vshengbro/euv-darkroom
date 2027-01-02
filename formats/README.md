<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-formats

**High-throughput linear RGBA32F codecs: L1/L2 strip-fused Bayer RAW, DNG 1.4, HDR/PFM/EXR, CMYK TIFF, universal ICC, PSD/PSB, FITS and SER.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_formats/index.html)

</div>

---

## Overview

`darkroom-formats` decodes camera RAW, HDRI VFX, print, layered Photoshop, raster, animation, and astronomy files into straight-alpha linear `image::Rgba32FImage` frames and encodes high-bit-depth outputs in parallel with Rayon and `OnceLock` lookup tables. Native camera RAW decoding uses optional `rawler 0.9.0` combined with a single-pass L1/L2 strip-fused Bayer demosaicing pipeline (`Auto` MHC 5×5, `HalfSize`, plus `Ppg`/`Ahd`/`Vng`/`Rcd`/`Bilinear` overrides and Bayer same-color 4-neighbor `hot_pixel_suppression`) and a cross-platform pure-Rust DNG decoder (supporting tiles, `LinearizationTable`, `ActiveArea`, `ColorMatrix1/2`, `AsShotNeutral`, and Lossless JPEG SOF3) and 16-bit Linear DNG 1.4 encoder.

## Installation

From another project, point Cargo at this local checkout:

```sh
cargo add darkroom-formats --path /path/to/euv-darkroom/formats
cargo add image@0.25.10 --no-default-features
```

For native camera RAW support (`NEF`, `CR2`, `CR3`, `ARW`, `ORF`, `RAF`, `RW2`, `PEF`), add `--features rawler`.

## Usage

```rust
use darkroom_formats::{ExrCompression, ExportBitDepth, ExportOptions, Formats, TiffCompression};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = image::Rgba32FImage::from_pixel(32, 24, image::Rgba([0.5, 0.25, 0.1, 1.0]));
    let mut exr_opts = ExportOptions::default();
    exr_opts.set_bit_depth(ExportBitDepth::Float16);
    exr_opts.set_exr_compression(ExrCompression::Zip);
    let exr_bytes = Formats::encode_with_options(&input, "exr", &exr_opts)?;
    let frames = Formats::decode(&exr_bytes, "exr")?;

    let cmyk_tiff = Formats::encode_cmyk_tiff(&frames[0], ExportBitDepth::Bits16, TiffCompression::Deflate)?;
    let roundtrip = Formats::decode(&cmyk_tiff, "tiff")?;
    assert_eq!(roundtrip[0].dimensions(), (32, 24));
    Ok(())
}
```

### Supported codecs and metadata

| Category           | Formats & capabilities                                                                                                                                                                            |
| :----------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Camera RAW/DNG** | `nef`, `nrw`, `cr2`, `cr3`, `arw`, `orf`, `raf`, `rw2`, `pef`, `raw`, `dng` (`rawler 0.9.0` + fused L1/L2 Bayer & hot-pixel filter + pure-Rust DNG decoder/writer + thumb)                        |
| **HDRI & VFX**     | OpenEXR `.exr` (`Float16`/`Float32`, `ExrCompression::{None, Rle, Zip}`), Radiance `.hdr` (32-bit RLE RGBE), Portable FloatMap `.pfm` (`PF`/`Pf` LE/BE)                                           |
| **Print & ICC**    | Multi-page classic TIFF (`Bits8`/`Bits16`/`Float32`, `Uncompressed`/`PackBits`/`Deflate`), GCR CMYK TIFF (`encode_cmyk_tiff`), BigTIFF inspector, universal ICC (`PNG`/`JPEG`/`TIFF`/`PSD`/`PSB`) |
| **PSD / PSB**      | All 27 Photoshop blend modes, 8/16/32-bit export, Grayscale/RGB/CMYK/Lab import, folder groups (`lsct`), `fill_opacity` (`iOpa`), ICC (`0x040F`), strict & `compat` decode                        |
| **Raster & Anim**  | Fast parallel PNG (`PngSpeed::{Fast, Default, Best}`), JPEG (matte flatten + quality), WebP (lossless/quality + animated), APNG, Animated GIF, PDF 1.4, SVG 1.1                                   |
| **Astronomy**      | FITS (`8`/`16`/`32`/`64`/`-32`/`-64`, custom header preservation), SER v3 whole-file and zero-copy `SerWindow` seeking (`siril`/`spec` endianness, Bayer & timestamps)                            |
| **Metadata**       | EXIF/GPS/IPTC/FITS/SER/PSD `inspect_metadata`, privacy-filtered `camera_info`, Adobe XMP sidecar & embedded packet read/write, ICC v2/v4 `inspect_icc_profile`, ISOBMFF AVIF/HEIF inspector       |

### Safety and limits

- Inputs are bounded to 512 MiB, 67,108,864 pixels per frame, and 4,096 frames. Decoded memory is bounded to 1 GiB on 64-bit desktop targets and 256 MiB on WebAssembly, Android, iOS, and OpenHarmony.
- `SerWindow` validates 64-bit file offsets and trailer sizes without loading unselected frames.
- Non-finite encoder samples and out-of-bounds/malformed container payloads return descriptive `Err(String)` errors without panicking.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-formats -- --check
cargo clippy -p darkroom-formats --all-targets --all-features -- -D warnings
cargo test -p darkroom-formats --all-features
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-formats --no-deps --all-features
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
