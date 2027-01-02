<div align="center">

<img src="assets/icon.png" alt="Darkroom icon" height="140">

# Darkroom

**A commercial-grade, linear-light 2-in-1 Photo, RAW & Astrophotography Editor and Multi-Track Video Studio with Single-Process Multi-Project Concurrency, Broadcast Scopes and 288-Tool Parallel MCP 2025 Automation.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://github.com/vshengbro/euv-darkroom/actions/workflows/ci.yml/badge.svg)
![Pages](https://github.com/vshengbro/euv-darkroom/actions/workflows/pages.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/vshengbro/euv-darkroom?sort=semver)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Quick Start](#quick-start) · [Workspace](#workspace-architecture) · [Benchmarks](docs/benchmarks.md) · [User Guide](docs/workflow.md) · [Verification](docs/verification.md)

</div>

---

## Overview

Darkroom is a cross-platform linear-light RGBA32F photo editor, RAW developer, deep-sky and planetary astrophotography suite, multi-track non-linear video studio, broadcast scopes workstation, WebAssembly application, and parallel MCP 2025-03-26 JSON-RPC 2.0 tool server built in pure Rust 2024 for desktop (macOS, Windows, Linux), tablet/mobile (iOS, Android, OpenHarmony), and WebAssembly. A single-process multi-project concurrency core (`ShardedOwnerCache`, `MemoryBudget`, `ParallelScheduler`) backs Mixed Photo+Video Multi-Project Tabs, Dual-Project Split View (`Sync Grade`, `Copy Layer -> B`), and Per-Project Isolated Async Jobs across all studios. The photo engine supports all 27 Photoshop HDR-safe blend modes, 16-way sharded per-document render caching (`RenderCacheStats`), zero-copy `Document::fork_cow()` branching, `Document::render_batch_parallel`, `memory_footprint_bytes` and `compact_history_to_budget`, nested layer groups, 23 non-destructive adjustment and fill layers, 10 composable layer styles with Global Light, Layer Comps, vector shapes and masks, editable text layers, Smart Objects with composable Smart Filters, Content-Aware Fill, Select Subject, Quick Select, Guided Edge Decontamination, Frequency Separation, multi-dab Clone Stamp and Poisson Healing Brush, 7-mode Liquify, Perspective/Mesh/Puppet Warp, Artboards/Slices, and lossless `.darkroom` v4 projects alongside 8/16/32-bit PSD/PSB exchange. The RAW and develop pipeline provides L1/L2 strip-fused Bayer demosaicing with hot-pixel suppression, pure-Rust DNG 1.4 decode/encode, Radiance `.hdr`/`.pfm`/compressed OpenEXR (`None`/`Rle`/`Zip`), print-ready GCR CMYK TIFF, universal ICC profile embedding, 19-control linear development, 8-band HSL, 3-way color wheels, ACES/AgX/Filmic/Reinhard tone mapping, 3D `.cube`/`.3dl`/HaldCLUT LUTs and `.cube` baking, 6 film stocks, polygonal lens blur bokeh, Orton Glow, Tilt-Shift, skin-tone uniformity, 4-method OKLab denoising, panorama stitching, focus stacking, and deghosted HDR merge. The astrophotography module delivers full-360° registration, 9 stacking combiners, 2×/3× Drizzle and Bayer Drizzle, Moffat TV-RL and FFT Wiener deconvolution, Starless/Recompose, SCNR, GHS/Arcsinh/MTF/Auto-STF stretches, Photometric Color Calibration, Dynamic Background Extraction, star reduction and core repair, FITS WCS TAN+SIP astrometry and WCS mosaic reprojection, HDR Multiscale Transform, narrowband SHO/HOO/Foraxx/HaRGB blending, comet ephemeris stacking, oblate planetary derotation, and 3×3 star tilt diagnostics. The multi-track Video Studio provides `.dvid`/`.dcut`/EDL/FCPXML/Chapters interchange, 16-way sharded `VideoWorkspaceCache`, reusable `StreamingDecoderPool`, `render_frames_parallel` and `render_timelines_parallel`, 24 transitions, 15 composable effects (including ChromaKey, Halation, Anamorphic Streak, Temporal Denoise, Skin Beauty Denoise, and Timecode Burn-In), Bezier keyframes, speed ramps with optical flow, 4-DOF stabilization, shot color matching, title presets, broadcast audio DSP with BS.1770-4 loudness normalization and beat detection, SRT/VTT/ASS subtitles, hardware-accelerated FFmpeg streaming export, and real-time Broadcast Scopes (Histogram, Waveform, RGB Parade, Vectorscope, CIE 1931 Gamut, 11-Zone Exposure). Every engine capability is exposed through **288 typed MCP 2025 tools**, **30 deterministic Pro Recipes**, record/replay **Macros**, branching checkpoints, parallel AI orchestration (`ConcurrentAgentHub`, `SharedMcpServer` with multi-client and parallel JSON-RPC 2.0 Batch RAW/WAR consistency, `parallel.execute`, `parallel.map_sessions`, `workspace.{open_many, list_projects, memory_stats, transfer_layer, transfer_grade}`, `jobs.{submit, status, await, cancel, list}`), and a live bidirectional **`AgentUiBridge`** over CLI, MCP stdio, desktop GUI, and browser JS (`window.darkroomAgent`).

```mermaid
flowchart TD
    UI["euv-darkroom (Multi-Project Tabs · Split View · Desktop · Mobile · WASM · CLI)"] --> AGENT["darkroom-agent (288 MCP Tools · 30 Recipes · ConcurrentAgentHub · SharedMcpServer)"]
    UI --> DOC["darkroom-document (PS Layers · 16-Way Sharded Cache · fork_cow · Batch Render)"]
    UI --> DEV["darkroom-develop (RAW Develop · LUTs · Film · Bokeh · Scopes)"]
    UI --> ASTRO["darkroom-astro (Stacking · DBE · WCS · Drizzle · Starless)"]
    UI --> VIDEO["darkroom-video (Multi-Track NLE · VideoWorkspaceCache · StreamingDecoderPool)"]
    UI --> FMT["darkroom-formats (Fused RAW · DNG · HDR/PFM/EXR · CMYK TIFF · PSD/PSB)"]
    AGENT --> DOC
    AGENT --> DEV
    AGENT --> ASTRO
    AGENT --> VIDEO
    AGENT --> FMT
    DOC --> CORE["darkroom-core (27 Blends · ColorMath · FFT · ShardedOwnerCache · MemoryBudget)"]
    DEV --> CORE
    ASTRO --> CORE
    VIDEO --> CORE
    VIDEO --> DEV
    VIDEO --> FMT
    FMT --> CORE
```

## Quick Start

Build with Rust 2024 and the checked-in lockfile. Enable `raw` for native camera RAW decoding (`rawler 0.9.0`).

```sh
cargo build --locked --release --features raw --bin euv-darkroom
target/release/euv-darkroom --headless --software
target/release/euv-darkroom --open assets/nocturne.jpg
target/release/euv-darkroom

# MCP 2025-03-26 JSON-RPC 2.0 server and CLI JSON tool interface:
target/release/euv-darkroom mcp
target/release/euv-darkroom agent --schema
target/release/euv-darkroom agent --call '{"tool":"system.capabilities","args":{}}'
```

Build and launch a local macOS application bundle (ad-hoc signed; for Finder video workflows pass `DARKROOM_FFMPEG_DIR` pointing to the directory containing `ffmpeg`):

```sh
sh scripts/package-macos.sh
open dist/Darkroom.app
```

Build and serve the static WebAssembly build locally:

```sh
rustup target add wasm32-unknown-unknown
sh scripts/web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web
```

Verify the full workspace from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
```

### Web release

The hosted WebAssembly build is available at **[https://vshengbro.github.io/euv-darkroom/](https://vshengbro.github.io/euv-darkroom/)**. It processes photos, layered projects, astronomy stacks, scopes, and browser-side `window.darkroomAgent` MCP workflows locally in the browser using the default feature set (native `raw` decoding and FFmpeg transcoding are desktop-only).

### Downloads

Installers, portable archives, mobile packages, and the WebAssembly archive are published on the [GitHub Releases page](https://github.com/vshengbro/euv-darkroom/releases/latest) with `VERSION` and `SHA256SUMS.txt` verification manifests.

| Platform     | Architecture                                   | Release assets                                                                                                                                                                       |
| :----------- | :--------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux        | `x86_64`, `aarch64`                            | `Darkroom-${VERSION}-linux-x86_64.tar.gz`, `Darkroom-${VERSION}-linux-aarch64.tar.gz`, `Darkroom-${VERSION}-linux-amd64.deb`, `Darkroom-${VERSION}-linux-arm64.deb`                  |
| macOS        | `arm64`, `x86_64`                              | `Darkroom-${VERSION}-macos-arm64.dmg`, `Darkroom-${VERSION}-macos-x86_64.dmg`, `Darkroom-${VERSION}-macos-arm64.tar.gz`, `Darkroom-${VERSION}-macos-x86_64.tar.gz`                   |
| Windows      | `x86_64`, `aarch64`                            | `Darkroom-${VERSION}-windows-x86_64-setup.exe`, `Darkroom-${VERSION}-windows-aarch64-setup.exe`, `Darkroom-${VERSION}-windows-x86_64.zip`, `Darkroom-${VERSION}-windows-aarch64.zip` |
| Android      | `arm64-v8a`, `armeabi-v7a`, `x86_64`           | `Darkroom-${VERSION}-android-arm64-v8a.apk`, `Darkroom-${VERSION}-android-armeabi-v7a.apk`, `Darkroom-${VERSION}-android-x86_64.apk`                                                 |
| iOS / iPadOS | `arm64`, simulator `arm64`, simulator `x86_64` | `Darkroom-${VERSION}-ios-arm64.tar.gz`, `Darkroom-${VERSION}-ios-sim-arm64.tar.gz`, `Darkroom-${VERSION}-ios-sim-x86_64.tar.gz`                                                      |
| WebAssembly  | `wasm32`                                       | `Darkroom-${VERSION}-web-wasm.tar.gz`                                                                                                                                                |

Verify downloaded artifacts with `sha256sum -c SHA256SUMS.txt`.

### CLI examples

Existing output files are never overwritten by the CLI.

```sh
target/release/euv-darkroom develop lake.tif assets/nocturne.jpg exposure=0.7 shadows=0.15 clarity=0.25
target/release/euv-darkroom color-range local.darkroom assets/nocturne.jpg connected 560 313 0.06 0.04 select
target/release/euv-darkroom gradient sky.darkroom assets/nocturne.jpg linear 720 319 720 640 select
target/release/euv-darkroom ser-stack moon.fits moon.ser 101 108 siril surface sigma 0.5
target/release/euv-darkroom wavelet-luma detail.fits moon.fits 0.24,0.48,0.36,0.16,0.05,0 0.30,0.10,0,0,0,0 1
target/release/euv-darkroom convert layered.psd source.darkroom
target/release/euv-darkroom convert large.psb source.darkroom
target/release/euv-darkroom video cut.mp4 take.mp4 1 4 mono 0,0,640,360 40,20,100,80 audio:70:1000:1500
target/release/euv-darkroom --help
```

## Workspace Architecture

| Package             | Path                            | Responsibility                                                                                                                                                                                                                |
| :------------------ | :------------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `euv-darkroom`      | [src/](src/)                    | Cross-platform Photo, RAW, Astro, Multi-Track Video, Mixed Multi-Project Tabs, Dual-Project Split View (`Sync Grade`, `Copy Layer -> B`), Per-Project Isolated Async Jobs, Scopes & MCP Studio                                |
| `darkroom-core`     | [core/](core/README.md)         | 27 HDR-safe blends, multi-space `ColorMath`, FFT/Wiener, O(N) EDT/Guided Filter/Van Herk morphology, pyramids, optical flow, SSIM/ΔE2000, Poisson, `ShardedOwnerCache`, `MemoryBudget` & `ParallelScheduler`                  |
| `darkroom-document` | [document/](document/README.md) | Linear HDR layer stack, 16-way sharded cache (`RenderCacheStats`), `fork_cow`, `render_batch_parallel`, `memory_footprint_bytes`, `compact_history_to_budget`, 10 styles, 23 adjustments, Smart Objects, Vector/Text & v4 I/O |
| `darkroom-develop`  | [develop/](develop/README.md)   | 19-control develop, HSL/wheels/curves, filmic tone map, 3D LUT bake/export, 6 film stocks, polygonal bokeh, skin uniformity, 4-method denoise, HDR/panorama & scopes                                                          |
| `darkroom-astro`    | [astro/](astro/README.md)       | Full-360° registration, 9 combiners, 2×/3× & Bayer Drizzle, Moffat TV-RL/Wiener deconv, Starless, DBE, SCNR, GHS/PCC, WCS TAN+SIP/mosaics, HDRMT, narrowband & tilt                                                           |
| `darkroom-formats`  | [formats/](formats/README.md)   | L1/L2 strip-fused Bayer RAW + hot-pixel filter, pure-Rust DNG 1.4 I/O, HDR/PFM/EXR (`None`/`Rle`/`Zip`), CMYK TIFF, universal ICC (incl. PSD `0x040F`), FITS/SER/PSD/PSB                                                      |
| `darkroom-video`    | [video/](video/README.md)       | Multi-track NLE (`.dvid`/`.dcut`/EDL/FCPXML/Chapters), 16-way `VideoWorkspaceCache`, `StreamingDecoderPool`, `render_frames_parallel`, `render_timelines_parallel`, 24 transitions, 15 effects, audio DSP & subtitles         |
| `darkroom-agent`    | [agent/](agent/README.md)       | 288 typed MCP 2025 tools, 30 Pro Recipes, `ConcurrentAgentHub`, `SharedMcpServer` parallel batch, `parallel.*`/`workspace.*`/`jobs.*` orchestration, Macros, checkpoints, OpenAPI 3.1.0 & `AgentUiBridge`                     |

## Benchmarks

See the full reproducible benchmark suite, multi-project concurrency and parallel AI throughput metrics, and real-media (45.4MP Nikon Z 7_2 NEF & 1080p `ride.mp4`) performance report in **[`docs/benchmarks.md`](docs/benchmarks.md)**.

Run quick local measurements with:

```sh
target/release/euv-darkroom benchmark
python3 -B scripts/benchmark_movie.py
```

## Documentation

- [User guide and workflow reference](docs/workflow.md)
- [Performance benchmark report and real-media E2E results](docs/benchmarks.md)
- [Workspace validation report and limitations](docs/verification.md)
- [Build, packaging and verification scripts](scripts/)
- Generate zero-warning Rust API documentation with `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features`.

## Contributing

https://github.com/vshengbro/euv-darkroom/pulls

## License

The workspace owner has not declared a distribution license. Third-party dependencies and external sample observations retain their respective terms.

## Contact

Contact the owner of this local workspace. No public support address has been configured.
