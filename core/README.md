<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-core

**Shared linear-light HDR math, 27 Photoshop blend modes, multi-space color science, 4K image primitives and single-process multi-project concurrency guards.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_core/index.html)

</div>

---

## Overview

`darkroom-core` provides zero-duplication linear RGBA32F computational primitives and single-process multi-project concurrency building blocks shared across every Darkroom crate: all 27 HDR-safe Photoshop blend modes (`BlendMode`), multi-space color conversion (`WorkingColorSpace`, `TransferFunction`, `ColorMath`, `ColorSample` covering Linear, sRGB8/16, Hex, HSL, HSV, CIE Lab, OKLab, CIE 1931 xy, CMYK, EV, and CIEDE2000), premultiplied-alpha resampling and mesh/affine/homography warps (`Resampler`, `ResampleFilter`), 4K-accelerated `ImageMath` operators (2D real FFT convolution and Wiener deconvolution, subpixel phase correlation, O(N) 2D Euclidean distance transform, O(N) Guided Filter, bilateral grid, O(1) Van Herk rectangular and disk morphology, sorting-network 3×3 and 5×5 medians, tiled CLAHE, O(N) radix quantiles, Gaussian/Laplacian pyramids and multiband blending, pyramidal Lucas-Kanade optical flow, SSIM/PSNR/CIEDE2000 QA metrics, perspective and Brown-Conrady warps, Galerkin multi-grid Poisson seamless blending, flood fill, connected components, planar RGB swizzles, and branchless premultiplication), plus multi-project concurrency primitives: 16-way `ShardedOwnerCache<K, V>` (`CacheStats`) with global cap, fair per-owner byte quotas, and `evict_owner`, lock-free single-process `MemoryBudget` (`MemoryReservation`, `MemoryBudgetStats`) with atomic `try_reserve`/`release`/`pressure_ratio`, and bounded `ParallelScheduler` (`SchedulerStats`) preventing Rayon oversubscription across concurrent projects and AI jobs.

## Installation

```sh
cargo add darkroom-core --path /path/to/euv-darkroom/core
```

## Usage

```rust
use darkroom_core::{
    BlendMode, ColorSample, ImageMath, MemoryBudget, ParallelScheduler, ShardedOwnerCache,
};
use image::Rgba32FImage;

fn main() -> Result<(), String> {
    let sample = ColorSample::from_linear([0.18, 0.18, 0.18, 1.0]);
    assert_eq!(sample.get_hex(), "#767676");

    let mixed = BlendMode::VividLight.blend_rgb([0.3, 0.4, 0.5], [0.6, 0.5, 0.2]);
    assert!(mixed.iter().all(|v| v.is_finite()));

    let a = Rgba32FImage::from_pixel(32, 32, image::Rgba([0.25, 0.5, 0.75, 1.0]));
    let ssim = ImageMath::ssim_rgba(&a, &a)?;
    assert!((ssim - 1.0).abs() < 1.0e-5);

    let cache: ShardedOwnerCache<u64, Vec<u8>> = ShardedOwnerCache::new(64 * 1024, 16 * 1024);
    assert!(cache.insert(1, 0, vec![0u8; 64], 64));
    assert_eq!(cache.owner_bytes(1), 64);

    let budget = MemoryBudget::new(1024 * 1024);
    assert!(budget.try_reserve(1, 64));
    let scheduler = ParallelScheduler::recommended();
    let sums: Vec<usize> = scheduler.map_bounded(vec![1usize, 2, 3], |v| v * 2);
    assert_eq!(sums, vec![2, 4, 6]);
    Ok(())
}
```

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-core -- --check
cargo clippy -p darkroom-core --all-targets --all-features -- -D warnings
cargo test -p darkroom-core
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-core --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
