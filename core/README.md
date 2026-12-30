<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-core

**Shared linear-light HDR math, 27 Photoshop blend modes, multi-space color conversion and high-order resampling.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_core/index.html)

</div>

---

## Overview

`darkroom-core` provides zero-duplication linear RGBA32F primitives shared across all Darkroom crates: all 27 HDR-safe Photoshop blend modes, `WorkingColorSpace` matrix conversions (Linear sRGB, Display P3, Adobe RGB, ACEScg, Rec.2020), full multi-space `ColorSample` telemetry (Linear, sRGB8/16, Hex, HSL, HSV, CIE Lab, OKLab, CMYK, EV), and premultiplied-alpha Nearest/Bilinear/Bicubic/Lanczos3 image resampling.

## Installation

```sh
cargo add darkroom-core --path /path/to/euv-darkroom/core
```

## Usage

```rust
use darkroom_core::{BlendMode, ColorSample};

let sample = ColorSample::from_linear([0.18, 0.18, 0.18, 1.0]);
assert_eq!(sample.get_hex(), "#767676");
let mixed = BlendMode::VividLight.blend_rgb([0.3, 0.4, 0.5], [0.6, 0.5, 0.2]);
assert!(mixed.iter().all(|v| v.is_finite()));
```

## Verification

```sh
cargo fmt -p darkroom-core -- --check
cargo clippy -p darkroom-core --all-targets -- -D warnings
cargo test -p darkroom-core
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
