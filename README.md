<div align="center">

<img src="assets/icon.png" alt="Darkroom icon" height="140">

# Darkroom

**A linear-light photo editor for landscapes, night skies and planetary sequences.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://github.com/vshengbro/euv-darkroom/actions/workflows/ci.yml/badge.svg)
![Pages](https://github.com/vshengbro/euv-darkroom/actions/workflows/pages.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/vshengbro/euv-darkroom?sort=semver)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Quick Start](#quick-start) · [Web release](#web-release) · [Downloads](#downloads) · [Workspace](#workspace-architecture) · [User guide (Chinese)](docs/workflow.md) · [Validation](docs/verification.md)

</div>

---

## Overview

Darkroom combines a retained euv interface, a local WebAssembly editor and an offline CLI. Editing uses linear RGBA32F pixels. The clone stamp samples the active layer before the stroke, respects soft selections, and keeps the original alpha. Green-reference RGB registration estimates and corrects red/blue translation with a reversible preview and one-step undo. PSD and PSB exchange imports 8/16/32-bit RGB raster layers and exports 32-bit float layers with names, order, visibility, opacity, blend mode, alpha, independent masks and clipping; curves are baked on export. ZIP and ZIP-with-prediction compression are supported alongside RAW and PackBits RLE. Use a `.darkroom` project for layers, independent masks, editable RGB curves, alpha and selections, floating-point FITS or EXR for intermediate pixels, and PNG or TIFF for 16-bit delivery. Registration, quality selection, stacking and six-band wavelet processing are native implementations, not wrappers for external programs. The detail inspector supports luminance-only or per-channel processing, separate noise controls for each luminance scale, and a local halo guard. Try the lunar preset on a stacked image, preview it and undo the applied result in one step. Layer groups, adjustment layers, smart objects, extra channels, off-canvas layers, ICC/CMYK color management and print proofing are not provided.

## Quick Start

Build with Rust 2024 and the checked-in dependency lock. Enable `raw` for native camera decoding. The desktop build starts on an embedded example; opening a file is optional.

```sh
cargo build --locked --release --features raw --bin euv-darkroom
target/release/euv-darkroom --headless --software
target/release/euv-darkroom --open assets/nocturne.jpg
target/release/euv-darkroom
```

To build and run a local macOS application bundle:

```sh
sh scripts/package-macos.sh
open dist/Darkroom.app
```

The macOS bundle is ad-hoc signed, not notarized. For a first CLI job, choose a new output name; existing files are never overwritten by the CLI.

```sh
target/release/euv-darkroom develop lake.tif assets/nocturne.jpg exposure=0.7 shadows=0.15 clarity=0.25
target/release/euv-darkroom gradient sky.darkroom assets/nocturne.jpg linear 720 319 720 640 select
target/release/euv-darkroom develop lifted.darkroom sky.darkroom exposure=0.35
target/release/euv-darkroom luma highlights.darkroom assets/nocturne.jpg 0.70 1 0.15 select
target/release/euv-darkroom --open highlights.darkroom
# With a linear FITS field containing compact stars:
target/release/euv-darkroom stars protected.darkroom HorseHead.fits 5 3 2 protect
# Measure red/blue translation against green, or supply manual raw-image offsets:
target/release/euv-darkroom rgb-align registered.darkroom color-stack.fits auto
target/release/euv-darkroom rgb-align manual.fits color-stack.fits -1.25 0.5 2 -0.25
# Exchange raster layers with Photoshop; PSD/PSB export is 32-bit float.
target/release/euv-darkroom convert layered.psd source.darkroom
target/release/euv-darkroom convert imported.darkroom layered.psd
target/release/euv-darkroom convert large.psb source.darkroom
target/release/euv-darkroom --help
```

For a long SER recording, open the astronomy panel and expand the SER range control, or run the following commands with your own file. Frame numbers are one-based, inclusive. Use `siril` for the common reversed byte-order flag and `spec` for the published convention. Only the requested range is read; the selected frames still have to fit in memory.

```sh
target/release/euv-darkroom ser selected.darkroom moon.ser 101 108 siril
target/release/euv-darkroom ser-stack moon.fits moon.ser 101 108 siril surface sigma 0.5
target/release/euv-darkroom trim moon-trimmed.fits moon.fits
target/release/euv-darkroom wavelet-luma detail.fits moon-trimmed.fits 0.24,0.48,0.36,0.16,0.05,0 0.30,0.10,0,0,0,0 1
```

For the browser, install the `wasm32-unknown-unknown` target and a `wasm-bindgen-cli` version matching `Cargo.lock`. Serve the generated directory over HTTP rather than opening the HTML file directly.

```sh
rustup target add wasm32-unknown-unknown
sh scripts/web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web
```

Open `http://127.0.0.1:8080/` in a browser. The static build processes photos locally. It does not include the native camera RAW decoder.

### Web release

The hosted WebAssembly build is available at **[https://vshengbro.github.io/euv-darkroom/](https://vshengbro.github.io/euv-darkroom/)**. It processes photos locally in the browser and uses the same default feature set as the source build; the native `raw` camera decoder is not included.

Pushes to `master` and manual workflow dispatches rebuild and deploy the site. The Pages job publishes `euv-release.json`, then polls the live URL and verifies the manifest version plus the SHA-256 digest of every listed file.

### Downloads

Published installers, portable archives, mobile packages and the WebAssembly archive are available on the [GitHub Releases page](https://github.com/vshengbro/euv-darkroom/releases/latest). The planned first release tag is `v0.1.0`; a `v*` tag must match the `euv-darkroom` version in `Cargo.toml`.

| Platform     | Architecture                                   | Release assets                                                                                                                                                                       |
| :----------- | :--------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux        | `x86_64`, `aarch64`                            | `Darkroom-${VERSION}-linux-x86_64.tar.gz`, `Darkroom-${VERSION}-linux-aarch64.tar.gz`, `Darkroom-${VERSION}-linux-amd64.deb`, `Darkroom-${VERSION}-linux-arm64.deb`                  |
| macOS        | `arm64`, `x86_64`                              | `Darkroom-${VERSION}-macos-arm64.dmg`, `Darkroom-${VERSION}-macos-x86_64.dmg`, `Darkroom-${VERSION}-macos-arm64.tar.gz`, `Darkroom-${VERSION}-macos-x86_64.tar.gz`                   |
| Windows      | `x86_64`, `aarch64`                            | `Darkroom-${VERSION}-windows-x86_64-setup.exe`, `Darkroom-${VERSION}-windows-aarch64-setup.exe`, `Darkroom-${VERSION}-windows-x86_64.zip`, `Darkroom-${VERSION}-windows-aarch64.zip` |
| Android      | `arm64-v8a`, `armeabi-v7a`, `x86_64`           | `Darkroom-${VERSION}-android-arm64-v8a.apk`, `Darkroom-${VERSION}-android-armeabi-v7a.apk`, `Darkroom-${VERSION}-android-x86_64.apk`                                                 |
| iOS / iPadOS | `arm64`, simulator `arm64`, simulator `x86_64` | `Darkroom-${VERSION}-ios-arm64.tar.gz`, `Darkroom-${VERSION}-ios-sim-arm64.tar.gz`, `Darkroom-${VERSION}-ios-sim-x86_64.tar.gz`                                                      |
| WebAssembly  | `wasm32`                                       | `Darkroom-${VERSION}-web-wasm.tar.gz`                                                                                                                                                |

Desktop packages enable `raw` for native camera decoding. Linux archives target glibc 2.28 through `cargo-zigbuild`; Windows packages use the static CRT. Android, iOS and web packages keep the default feature set to avoid mobile `rawler` compatibility issues. The iOS device and Intel simulator archives contain the Rust library, while the Apple Silicon simulator archive contains the signed `.app` bundle, matching the euv release layout. macOS packages are ad-hoc signed and not notarized. Configure the optional `EUV_ANDROID_KEYSTORE_BASE64`, `EUV_ANDROID_KEYSTORE_PASS`, `EUV_ANDROID_KEY_PASS` and `EUV_ANDROID_KEY_ALIAS` repository secrets for persistent Android release signing; without them euv uses its debug keystore fallback.

Each release includes `VERSION` and `SHA256SUMS.txt`. Download both alongside the assets, then verify them:

```sh
sha256sum -c SHA256SUMS.txt
```

The build workflow runs on pushes to `master`, `v*` tags and manual dispatches. Tagged runs aggregate all 19 assets, verify the exact inventory and checksums, then create or update the GitHub Release.

## Workspace Architecture

| Package             | Path                            | Responsibility                                                                                         |
| :------------------ | :------------------------------ | :----------------------------------------------------------------------------------------------------- |
| `euv-darkroom`      | [src/](src/)                    | Editor, file dialogs, canvas, preview scheduling, WebAssembly host and batch commands                  |
| `darkroom-document` | [document/](document/README.md) | Layer composition, alpha editing, selections, gestures, history and project storage                    |
| `darkroom-develop`  | [develop/](develop/README.md)   | Development controls, calibration, histogram, gradient removal, star reduction and exposure fusion     |
| `darkroom-astro`    | [astro/](astro/README.md)       | Planet, star-field and RGB channel registration; aligned stacking; wavelets                            |
| `darkroom-formats`  | [formats/](formats/README.md)   | Raster, PSD/PSB layers, FITS, SER and optional RAW input; high-bit-depth output and display conversion |

## Benchmarks

Run `target/release/euv-darkroom benchmark` for median development, wavelet and stacking times on the bundled image. See [the validation report](docs/verification.md) for the measurement scope and a separate real-frame check.

## Documentation

- [Editing, stacking, calibration and export guide (Chinese)](docs/workflow.md)
- [Build checks, real test inputs, reproducible measurements and limitations](docs/verification.md)
- [Command and browser checks](scripts/)
- Generate Rust API documentation with `cargo doc --locked --workspace --no-deps`.

## Contributing

https://github.com/vshengbro/euv-darkroom/pulls

## License

The workspace owner has not declared a distribution license. Third-party dependencies and external sample observations retain their respective terms.

## Contact

Contact the owner of this local workspace. No public support address has been configured.
