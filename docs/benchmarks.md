# Darkroom Official Performance Benchmark Report & Real-Media E2E Verification

This document records isolated `--release --test-threads=1` performance benchmarks across all 8 workspace crates, multi-project concurrency and parallel AI engine benchmarks (plus `RAYON_NUM_THREADS=4` parity checks), and end-to-end commercial real-media verification at commit `59ae8525` (`master`), compared against the pre-swarm baseline commit `f4880bb`.

## 1. Test Environment & Reproduction

| Property | Value |
| :--- | :--- |
| Verified Commit | `59ae8525` (`master`, PR #11 multi-project & parallel AI engines; single-project Sections 3–4 measured at `e91893ea`, refreshed with Section 5 at `59ae8525`) |
| Pre-Swarm Baseline | `f4880bb` |
| CPU | Apple M5 Max (18 physical / 18 logical cores) |
| Memory | 64 GiB unified memory |
| OS | macOS 27.3.1 |
| Rust Toolchain | `rustc 1.100.1 (20ddd0171 2026-11-25)`, Rust 2024 edition |
| Media Toolchain | FFmpeg 9.0.1 (`DARKROOM_FFMPEG_DIR`) |
| MCP Catalog Scale | **288** unique typed MCP 2025 tools + **30** built-in commercial recipes |
| Production Safety | 0 `unsafe` blocks in crate `src/` trees; 0 clippy warnings (`-D warnings`) |

### Reproduction Commands

```sh
export PATH="/Users/vshengbro/.hermes/tools/ffmpeg-9.0.1-darwin-arm64:/opt/homebrew/bin:/usr/local/bin:$PATH"
export DARKROOM_FFMPEG_DIR="/Users/vshengbro/.hermes/tools/ffmpeg-9.0.1-darwin-arm64"
export DARKROOM_PERF_ASSERT=1

# Single-project engine & real-media release suites (Sections 3–4)
cargo test --release -p darkroom-core perf_benchmark -- --test-threads=1 --nocapture
cargo test --release -p darkroom-document perf -- --test-threads=1 --nocapture
cargo test --release -p darkroom-develop release_ -- --test-threads=1 --nocapture
cargo test --release -p darkroom-formats --all-features -- --test-threads=1 --nocapture real_nikon benchmark
cargo test --release -p darkroom-astro astro_core_release_perf_benchmark -- --test-threads=1 --nocapture
cargo test --release -p darkroom-video ride_mp4 -- --test-threads=1 --nocapture
cargo test --release -p darkroom-agent --features raw -- --test-threads=1 --nocapture wave2_pipeline_benchmark real_

# Multi-project concurrency & parallel AI release suites (Section 5; repeat with RAYON_NUM_THREADS=4 for parity)
cargo test --release -p darkroom-core concurrency -- --test-threads=1 --nocapture
cargo test --release -p darkroom-document wave6_multiproj -- --test-threads=1 --nocapture
cargo test --release -p darkroom-video wave7_multiproj -- --test-threads=1 --nocapture
cargo test --release -p darkroom-agent --features raw wave7_parallel_hub -- --test-threads=1 --nocapture
```

---

## 2. Executive Summary (Pre-Swarm `f4880bb` vs `59ae8525`)

| Crate | Tests (`f4880bb` -> `59ae8525`) | Headline Isolated Release Speedup / Throughput |
| :--- | :---: | :--- |
| `darkroom-core` | 7 -> 72 | 2D FFT conv `65x65` **128.8x** (`706.3ms -> 5.48ms`); Lanczos3 **49.3x**; PQ **48.0x**; `ShardedOwnerCache` 12T **16.27x–20.90x** (`243.7M–318.9M ops/s`); `MemoryBudget` 8T **`5.23M–5.43M ops/s`** |
| `darkroom-document` | 158 -> 226 | 4K warm tile256 cache **1,228x** (`149.70ms -> 0.122ms`); 4K 4-layer `Document::fork_cow` **`0.12–0.17 µs`** (**>170,000x** vs deep clone, `0` extra pixel bytes); 8-project `render_batch_parallel` **3.90x** |
| `darkroom-develop` | 68 -> 127 (128 rel) | Darbon NLM **65.3x** (`233.16ms -> 3.57ms`); Bilateral Grid **64.8x** (`144.19ms -> 2.22ms`); 4K fused pipeline **11.67x** (`54.14ms -> 4.64ms`); 4K Scopes **`3.34ms`**; 512² r32 FFT bokeh **5.18x** |
| `darkroom-formats` | 103 -> 142 | 45.4MP Nikon NEF strip-fused demosaic **`162.1ms`** vs `rawler` `240.3ms` (single-frame peak memory); embedded JPEG extract **`0.075–0.241ms`**; 2K TIFF16 **`1.76ms`** enc / **`0.50ms`** dec |
| `darkroom-astro` | 138 -> 187 | 512² Starless **`1.97ms`**, DBE **`1.34ms`**, WCS mosaic **`0.94ms`**, Wiener 21×21 **`6.50ms`**, RL 15-iter **`7.42ms`**, 4K AutoSTF **`11.38ms`** |
| `darkroom-video` | 7 -> 86 | Real 1080p `ride.mp4` `StreamingDecoder` **10.7x** (**89.3 fps**); 4 simultaneous 1080p timelines **`130.6–139.2 fps`** (`render_timelines_parallel`); `VideoWorkspaceCache` hot scrub **`0.361–0.377ms/frame`**; 0 pool respawns |
| `darkroom-agent` | 7 -> 76 | **92 -> 288** typed MCP 2025 tools (**3.13x**) + **30** recipes; `SharedMcpServer` 8-client **`144,835 req/s`**; 8-project `parallel.execute` **1.96x–2.00x** wall (**7.53x** summed-task); simultaneous 2×NEF + `ride.mp4` open **1.92x–2.04x** |
| `euv-darkroom` (Studio UI) | 246 -> 276 | Interactive canvas gradient edit latency **`30.0–85.3ms -> 1.3–10.6ms`** (**~5x–20x**, see `docs/gradient-benchmark.csv`); Mixed Photo+Video Tabs, Dual-Project Split View, Desktop/Tablet/Mobile/WASM UI |
| **Workspace Total** | **734 -> 1,192 (1,193 rel)** | **+458 tests (+62.4%)**, 10x–1,228x single-project speedups + O(1) CoW multi-project concurrency across all 8 crates |

---

## 3. Crate-by-Crate Isolated Release Benchmarks (`e91893ea`)

### 3.1 `darkroom-core` — Color, Blend, Resampling & Spatial Math Primitives

All 12 release benchmark suites in `core/tests/` pass in `0.64s` total:

| Operation | Resolution / Elements | Baseline | `e91893ea` | Speedup |
| :--- | :--- | :---: | :---: | :---: |
| 2D FFT Convolution (`65×65` kernel) | `512×512` | `~706.3ms` (spatial) | **`5.48ms`** | **128.8x** |
| Separable Lanczos3 Resize | `640×360 -> 320×180` | `50.45ms` (2D scalar) | **`1.02ms`** | **49.3x** |
| ST.2084 PQ Transfer (SIMD batch) | `1,048,576` px | `14.27ms` (scalar) | **`0.30ms`** | **48.0x** |
| Linear-to-sRGB8 Conversion (LUT/SIMD) | `1,048,576` px | `9.76ms` (scalar) | **`0.42ms`** | **23.1x** |
| CIEDE2000 ΔE00 (parallel batch) | `1,048,576` pairs | `57.11ms` (scalar) | **`2.88ms`** | **19.8x** |
| Linear-to-OKLab Batch | `1,048,576` px | `5.80ms` (scalar) | **`0.85ms`** | **6.8x** |
| Overlay Row Blend | `3840×256` | `8.25ms` (scalar pixel) | **`2.72ms`** | **3.0x** |
| 33³ Tetrahedral 3D LUT | 4K (`3840×2160`) | — | **`2.66ms`** | — |
| 3×3 Color Matrix / 1D Tone LUT RGBA | 4K (`3840×2160`) | — | **`0.79ms` / `2.10ms`** | — |
| CIE 1931 xy / OKLCh fwd & inv | `1,048,576` px | — | **`0.15ms` / `1.17ms` / `0.42ms`** | — |
| Resize `4K -> 1080p` (Lanczos3 / Bicubic) | `3840×2160 -> 1920×1080` | — | **`5.41ms` / `3.41ms`** | — |
| Half-Downscale / Color-Space Convert | 4K (`3840×2160`) | — | **`0.93ms` / `1.44ms`** | — |
| Affine Bicubic / Mesh Bilinear & Bicubic Warp | `2048×1080` | — | **`2.94ms` / `2.07ms` / `5.31ms`** | — |
| 2D EDT / SAT / 3-Pass Box (`r=12`) / Conv 9×9 | 4K (`3840×2160`) | — | **`10.56ms` / `4.19ms` / `7.98ms` / `2.82ms`** | — |
| 2D FFT / IFFT (`1024²`) & Phase Correlation (`512²`) | `1024²` / `512²` | — | **`2.26ms` / `3.56ms` / `5.53ms`** | — |
| Van Herk Morphological Dilation (`r=3` / `r=64`) | 4K (`3840×2160`) | — | **`4.55ms` / `5.02ms`** | O(1) radius |
| Guided Filter (`r=16`) / Bilateral Grid (`r=16`) / MeanVar (`r=16`) | 4K (`3840×2160`) | — | **`24.56ms` / `14.27ms` / `22.80ms`** | — |
| CCL / Histogram / Radix Quantile | 4K (`3840×2160`) | — | **`2.98ms` / `0.71ms` / `1.19ms`** | — |
| Gaussian / Laplacian 6-Level Pyramids | 4K (`3840×2160`) | — | **`1.64ms` / `3.75ms`** | — |
| Dense Optical Flow (`512²`) / 4K SSIM / 4K PSNR / 4K ΔE00 | `512²` / 4K | — | **`12.55ms` / `4.90ms` / `2.32ms` / `32.32ms`** | — |
| Planar Pack / RGBA Pack / Premul / Unpremul | 4K (`3840×2160`) | — | **`0.99ms` / `1.02ms` / `0.73ms` / `0.84ms`** | — |
| Median `3×3` / `5×5` / CLAHE | 4K (`3840×2160`) | — | **`1.35ms` / `4.43ms` / `3.04ms`** | — |
| Perspective Warp (lin/bic) / Lens Warp (lin/bic) | 4K (`3840×2160`) | — | **`3.66ms` / `7.30ms` / `10.81ms` / `11.57ms`** | — |
| Multigrid Poisson Solver (`res = 6.35e-6`) | `512×512` | — | **`11.88ms`** | — |

### 3.2 `darkroom-document` — Photoshop-Class Layer Stack, Selection & Retouch Engine

All 5 release benchmark suites in `document/tests/` pass in `0.77s` total:

| Operation | Resolution | Cold / Baseline | `e91893ea` | Speedup |
| :--- | :--- | :---: | :---: | :---: |
| Revision Cache — Warm `256×256` Viewport Tile | 4K (`3840×2160`) | `149.70ms` (cold full) | **`0.122ms`** | **1,228x** |
| Revision Cache — Warm Edit `256×256` Tile | 4K (`3840×2160`) | `149.70ms` (cold full) | **`0.425ms`** | **352x** |
| Revision Cache — Warm Full Repeat | 4K (`3840×2160`) | `149.70ms` (cold full) | **`8.00ms`** | **18.7x** |
| Revision Cache — Warm Top-Layer Opacity Edit | 4K (`3840×2160`) | `149.70ms` (cold full) | **`19.36ms`** | **7.7x** |
| 4-Layer Composite Region (`256×256` vs Full 4K) | 4K (`3840×2160`) | `1.96ms` (full 4K) | **`0.096ms`** | **20.4x** |
| O(1) Layer Styles (`r=16` vs `r=64`) | 2K | — | **`0.48ms` / `0.48ms`** | O(1) radius |
| Guided Edge Refine (`r=8`) / Selection Feather (`r=12`) | 2K | — | **`13.78ms` / `4.25ms`** | — |
| Poisson Spot Heal (`r=20`) / PatchMatch CAF (`24×24`) | Local patch | — | **`0.10ms` / `4.55ms`** | — |
| Liquify Forward Warp (`1K` / `2K`) / Opaque Bounds (`2K`) | `1024²` / `2048²` | — | **`1.17ms` / `2.26ms` / `0.180ms`** | — |
| Frequency Separation (`r=8`) / Healing Brush Stroke | `1024²` | — | **`12.23ms` / `1.73ms`** | — |
| EDT Stroke (`r=48`) / EDT Expand / Guided Refine | `1024²` | — | **`5.19ms` / `2.56ms` / `7.96ms`** | — |
| Van Herk Max (`r=16`) / Perspective Warp / Match Color | `1024²` | — | **`5.39ms` / `2.85ms` / `6.91ms`** | — |
| FFT Lens Blur (`r=16`) | `1024²` | — | **`53.62ms`** | — |
| Vector Shape / Text / Smart Blur (`r=16`) / Select Subject / Tiled Brush / MLS Puppet | `512×512` | — | **`9.50ms` / `1.14ms` / `9.26ms` / `19.23ms` / `1.02ms` / `4.45ms`** | — |

### 3.3 `darkroom-develop` — Lightroom/CaptureOne/DaVinci Develop, Grading & Scopes

All 5 release benchmark suites in `develop/tests/` pass in `1.17s` total (with `DARKROOM_PERF_ASSERT=1`):

| Operation | Resolution | Baseline | `e91893ea` | Speedup |
| :--- | :--- | :---: | :---: | :---: |
| Darbon Integral-Image NLM Denoise (`r=6`) | `384×384` | `233.16ms` (naive) | **`3.57ms`** | **65.3x** |
| Paris & Durand Bilateral Grid (`r=12`) | `384×384` | `144.19ms` (naive) | **`2.22ms`** | **64.8x** |
| Single-Pass Fused Develop + Cal + Curve + Grade + LUT | 4K (`3840×2160`) | `54.14ms` (5 chained passes) | **`4.64ms`** | **11.67x** |
| Auto Tone (parallel radix `quantile_plane_fast`) | 4K (`3840×2160`) | `5.32ms` (sawtooth sort) / `1.22ms` (low-entropy W4) | **`0.52ms`** | **2.4x–10.2x** |
| Polygonal Bokeh `r=32` (`blades=6`, FFT vs parallel spatial) | `512×512` | `48.65ms` med (`47.96ms` min) | **`9.59ms`** med (`9.25ms` min) | **5.07x–5.18x** |
| Polygonal Bokeh `r=20` (`blades=6`, FFT vs parallel spatial) | `512×512` | `18.61ms` med (`18.20ms` min) | **`9.76ms`** med (`9.04ms` min, `max_err=0.0`) | **1.91x–2.01x** |
| Polygonal Bokeh `r=12` (`blades=6`, spatial crossover guard) | `512×512` | `7.36ms` med (parallel spatial) | **`7.29ms`** med (spatial path) | **1.01x** (0 regression) |
| Global Develop (`Develop::develop`) | 4K (`3840×2160`) | — | **`3.56–3.65ms`** | — |
| Tetrahedral 33³ `.cube` 3D LUT | 4K (`3840×2160`) | — | **`4.65–4.66ms`** | — |
| Full Broadcast Scopes (Hist + Wave + Parade + Vector + Zones) | 4K (`3840×2160`) | — | **`3.34–3.37ms`** | — |
| CIE 1931 xy Gamut Density Grid (`128×128`) | 4K (`3840×2160`) | — | **`3.08ms`** | — |
| Sparse Radon Horizon Tilt Estimator (`est=4.199°` vs `4.200°`) | 4K (`3840×2160`) | — | **`0.57ms`** | — |
| OKLCh Skin-Tone Uniformity (`uniform_skin_tones`) | 1080p (`1920×1080`) | — | **`4.44ms`** | — |
| 1MP OKLab Denoise (NLM / Guided / Bilateral / Wavelet, `L+C`) | 1MP | — | **`12.55ms` / `7.13ms` / `12.53ms` / `10.30ms`** | — |
| Cubic ABE (`2K`) / USM `r=4` (`4K`) / Spatial Local (`2K`) | 2K / 4K | — | **`1.76ms` / `11.79ms` / `29.39ms`** | — |

### 3.4 `darkroom-formats` (`--all-features`) — RAW, DNG, TIFF, PSD, EXR, HDRI & Preview I/O

All 6 isolated release benchmark & real Nikon NEF tests pass in `2.99s` total:

| Operation | Resolution / Media | Encode / Path A | Decode / Path B | Notes |
| :--- | :--- | :---: | :---: | :--- |
| Fast Preview Downscale | `4K -> 1024` / `45.4MP -> 1024` | **`1.43ms`** | **`5.17ms`** | Separable SIMD |
| TIFF 16-bit Uncompressed / Deflate | 2K | **`1.76ms` / `3.69ms`** | **`0.50ms` / `2.56ms`** | Parallel strips |
| TIFF 32-bit Float Uncompressed | 2K | **`2.87ms`** | **`2.15ms`** | Linear HDR |
| PSD 16-bit / 32-bit / 2-Layer | 2K | **`4.00ms` / `4.47ms` / `16.61ms`** | **`2.88ms` / `3.72ms` / `2.77ms`** | Universal ICC |
| FITS / PNG 16-bit / JPEG 4K | 2K / 4K | **`1.73ms` / `21.67ms` / `45.35ms`** | **`1.13ms` / `26.78ms` / `13.39ms`** | — |
| Real Nikon Z 7_2 `DSC_0148.NEF` Thumbnail Extract & Decode | 45.4MP (`49 MB`) | **`0.241ms`** (`3.36 MB` JPEG) | **`6.71ms`** (`1620×1080`) | Zero full decode |
| Real Nikon Z 7_2 `DSC_0146.NEF` Thumbnail Extract & Decode | 45.4MP (`55 MB`) | **`0.075ms`** (`4.64 MB` JPEG) | **`7.20ms`** (`1620×1080`) | Zero full decode |
| Real Nikon Z 7_2 `DSC_0148.NEF` Strip-Fused Full Demosaic | `8256×5504` | **`162.1ms`** (fused) vs `240.3ms` (`rawler` PPG) | **`139.0ms`** (half) / **`161.9ms`** (hotpx) | `mean_abs_diff = 0.000471` |
| Real Nikon Z 7_2 `DSC_0146.NEF` Strip-Fused Full Demosaic | `8256×5504` | **`163.5ms`** (fused) vs `232.1ms` (`rawler` PPG) | **`147.9ms`** (half) / **`165.4ms`** (hotpx) | `mean_abs_diff = 0.001527` |
| Real NEF Half-Res Round-Trip (`4128×2752`, `DSC_0148.NEF`) | 11.4MP | DNG16 **`3.5ms`** / TIFF16 Def **`34.7ms`** / PSD16 **`39.1ms`** | DNG16 **`22.7ms`** / TIFF16 Def **`20.1ms`** / PSD16 **`10.5ms`** | `68.2 / 67.3 / 159.8 MB` |

### 3.5 `darkroom-astro` — Deep-Sky & Planetary Astrophotography Engine

Isolated 24-operation release benchmark suite (`astro/tests/perf/fn.rs`) completes in `0.26s` total:

| Operation | Resolution | `e91893ea` |
| :--- | :--- | :---: |
| À-trous Wavelets / Luma Wavelets | `512×512` | **`3.49ms`** / **`4.03ms`** |
| Richardson-Lucy Deconvolution (RGB 15-iter / Moffat PSF / Asym 21×21 / FFT 31×31 `480²`) | `512²` / `480²` | **`7.42ms`** / **`9.18ms`** / **`14.06ms`** / **`34.88ms`** |
| Frequency-Domain Wiener PSF Deconvolution (`21×21`) | `512×512` | **`6.50ms`** |
| Star Registration (85 stars) / Surface FFT Alignment | `512×512` | **`1.69ms`** / **`7.90ms`** |
| Starless Extraction / Dynamic Background Extraction (DBE) | `512×512` | **`1.97ms`** / **`1.34ms`** |
| HDR Multiscale Transform (HDRMT) / TAN+SIP WCS Mosaic | `512×512` | **`3.44ms`** / **`0.94ms`** |
| AutoSTF (`4K` / `512²`) / GHS / Arcsinh / SCNR / PCC | `4K` / `512²` | **`11.38ms`** / **`1.87ms`** / **`0.43ms`** / **`0.55ms`** / **`0.44ms`** / **`4.08ms`** |
| Star Metrics / Star Reduction / Star Repair | `512×512` | **`0.90ms`** / **`1.44ms`** / **`2.06ms`** |
| 7-Frame Stacking (Winsorized Sigma / Kappa-Sigma) | `512×512` | **`4.78ms`** / **`4.60ms`** |

### 3.6 `darkroom-video` — Multi-Track NLE, Streaming Decoder, Cinema VFX & Broadcast Audio

All 6 real-media 1080p `ride.mp4` release benchmark tests pass in `3.14s` total:

| Operation (Real `ride.mp4`, `1920×1080@30fps`, 20s) | Baseline | `e91893ea` | Throughput / Speedup |
| :--- | :---: | :---: | :---: |
| 1080p Persistent `StreamingDecoder` | `119.26 ms/f` (direct spawn) | **`11.20 ms/f`** | **89.3 fps (10.7x)** |
| 360p Persistent `StreamingDecoder` | — | **`3.85 ms/f`** | **259.6 fps** |
| Timeline Scrub Frame Cache (1080p) | `120.48ms` (cold decode) | **`0.00001ms`** (warm hit) | **Instant scrub (>10^7x)** |
| 1080p Single-Pass Fused Identity Grade & Composite | — | **`4.99ms`** | **200.2 fps** |
| 1080p Vignette / Crop+Transform+Composite | — | **`2.01ms`** / **`2.80ms`** | **498.0 fps** / **357.5 fps** |
| 1080p Halation / Anamorphic Streak | — | **`6.70ms`** / **`6.76ms`** | **149.3 fps** / **147.9 fps** |
| 1080p Gaussian Blur (`r=16`) / Bloom | — | **`11.29ms`** / **`16.73ms`** | **88.5 fps** / **59.8 fps** |
| 1080p ChromaKey (`ChromaKey` / `ChromaKeyCore`) | — | **`19.03ms`** / **`20.81ms`** | **52.5 fps** / **48.1 fps** |
| 1080p Shot Color Match / Skin Beauty Denoise | — | **`19.59ms`** / **`24.44ms`** | **51.0 fps** / **40.9 fps** |
| 1080p FFT 4-DOF Stabilizer Pair / 3-Frame Trajectory | — | **`25.57ms`** / **`45.53ms`** | **39.1 fps** (pair) |
| 1-Pass Filmstrip (`5×160×90`) / Proxy Transcode (`640 -> 320`) | — | **`129.3ms`** / **`52.9ms`** | Interactive ingest |

### 3.7 `darkroom-agent` (`--features raw`) — MCP 2025 Server & Parallel Batch Engine

| Metric / Benchmark | Baseline (`f4880bb` / seq) | `e91893ea` | Improvement |
| :--- | :---: | :---: | :---: |
| Self-Describing Typed MCP 2025 Tools (`ToolCatalog::all`) | 92 tools | **237 tools** (+ **24** recipes) | **2.58x** coverage |
| Parallel `batch.run` (4 × `256×256` images) | `42.60ms` (sequential) | **`10.93ms`** (`concurrency=4`) | **3.76x** |
| Parallel `batch.run` (2 × 45.4MP Nikon NEFs, `DSC_0148` + `DSC_0146`) | `~1,222ms` (sequential) | **`614.2ms`** (`concurrency=2`) | **1.99x** |

### 3.8 `euv-darkroom` (Studio UI) — Interactive Canvas & Multi-Viewport Latency

From `docs/gradient-benchmark.csv` (5 rounds per operation across 5 canvas edit operations, steady RSS `460.7–552.3 MiB`):

| Interactive Canvas Edit Operation | Baseline Median Range (5 rounds) | Optimized Ready-Path Median Range | Speedup |
| :--- | :---: | :---: | :---: |
| `disk` | `29.81–63.69ms` | **`1.29–6.14ms`** | **~10x–23x** |
| `upper` | `47.47–64.12ms` | **`2.72–5.11ms`** | **~12x–18x** |
| `slope` | `30.06–70.79ms` | **`2.67–8.58ms`** | **~8x–13x** |
| `full` | `34.06–55.74ms` | **`3.25–10.60ms`** | **~5x–11x** |
| `cut` | `33.36–85.28ms` | **`3.70–10.31ms`** | **~7x–9x** |

---

## 4. Real-Media Commercial End-to-End Verification (R97–R98)

All original user media files were opened strictly **read-only** and verified untouched after execution. All temporary export artifacts were written to `/tmp/darkroom_m10_e2e/` and removed after round-trip verification.

### 4.1 Real 45.4MP Nikon Z 7_2 RAW Workflow (`DSC_0148.NEF` & `DSC_0146.NEF`)

- **Originals (read-only)**:
  - `/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF` (`49 MiB`, `8256×5504`, 45.4MP)
  - `/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0146.NEF` (`55 MiB`, `8256×5504`, 45.4MP)

| Pipeline Stage | Verified Output & Round-Trip Result | Measured Time |
| :--- | :--- | :---: |
| Embedded Preview Extract (`DSC_0148` / `DSC_0146`) | Valid JPEG (`3,361,516 B` / `4,643,330 B`); `1620×1080` decode OK | **`0.241ms` / `0.075ms`** (dec **`6.71ms` / `7.20ms`**) |
| Full 45.4MP Strip-Fused Demosaic (`8256×5504`) | Exact `8256×5504` RGBA32F, finite, `mean_abs_diff = 0.000471` / `0.001527` vs `rawler` PPG | **`162.1ms`** (`DSC_0148`) / **`163.5ms`** (`DSC_0146`) |
| 4K Single-Pass Fused Develop + Cal + Curve + AgX (`3840×2560`) | Strictly finite linear RGBA32F on real Nikon sensor data | **`12.61ms`** |
| 4K Kodak Portra 400 Film Stock Emulation (`strength = 0.8`) | Strictly finite linear RGBA32F with organic grain & filmic rolloff | **`26.00ms`** |
| 16-bit Linear DNG 1.4 Export & Round-Trip Decode (`3840×2560`) | `58,983,308 B`, decoded dimensions exact `3840×2560` | **`4.1ms`** enc / **`25.2ms`** dec |
| 16-bit Display-P3 Deflate TIFF Export & Round-Trip (`3840×2560`) | `78,644,702 B` with embedded ICC, decoded exact `3840×2560` | **`19.1ms`** enc / **`4.2ms`** dec |
| Float16 Zip OpenEXR Export & Round-Trip (`3840×2560`) | `41,508,525 B` Zip-compressed EXR, decoded exact `3840×2560` | **`23.4ms`** enc / **`189.5ms`** dec |
| Print-Ready 16-bit Deflate CMYK TIFF Export & Round-Trip (`3840×2560`) | `63,231,630 B` GCR CMYK TIFF, decoded exact `3840×2560` | **`32.4ms`** enc / **`18.2ms`** dec |
| Parallel 2-NEF `darkroom-agent` Batch (`DSC_0148` + `DSC_0146`) | Both 45.4MP RAWs processed concurrently with telemetry & **1.99x** scaling | **`614.2ms`** |

### 4.2 Real 1080p Multi-Track Video Studio & Delivery Workflow (`ride.mp4`)

- **Original (read-only)**:
  - `/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4` (`22 MiB`, `1920×1080 @ 30.00 fps`, `20.00s`, video-only stream)

| Pipeline Stage | Verified Output & Round-Trip Result | Measured Time / Throughput |
| :--- | :--- | :---: |
| Persistent `StreamingDecoder` (1080p & 360p) | Exact frame parity vs direct FFmpeg decode | **`11.20 ms/f` (89.3 fps, 10.7x)** / **`3.85 ms/f` (259.6 fps)** |
| Cached Timeline Scrub (1080p) | Zero-copy warm cache hit on repeated frame access | **`0.00001ms`** (vs `120.48ms` cold) |
| 1080p Single-Pass Fused Composite & Grade | Identity/PS grade fast path over live decoded frames | **`4.99ms` (200.2 fps)** |
| 1080p Cinema VFX (`ChromaKey` / `Halation` / `Anamorphic` / `SkinBeautyDenoise`) | Live 1080p frames, strictly finite outputs | **`19.03ms` / `6.70ms` / `6.76ms` / `24.44ms`** |
| 1-Pass Filmstrip (`5×160×90`) & Proxy Transcode (`640 -> 320`) | 5 verified thumbnails & playable proxy clip in `/tmp` | **`129.3ms`** / **`52.9ms`** |
| CMX 3600 EDL Export & `from_edl` Round-Trip | `476 B` EDL, round-tripped 2 timeline clips cleanly | Verified PASS |
| FCPXML v1.10 Export | `1,105 B` well-formed FCPXML with lanes & markers | Verified PASS |
| YouTube & FFmpeg Chapter Metadata Export | `26 B` (`00:00 Intro`, `00:08 Highway`) & `129 B` `;FFMETADATA1` | Verified PASS |
| EBU R128 `-14.0 LUFS` Loudness Normalization (`-1.0 dBTP` ceiling) | Verified on 5s 48 kHz stereo PCM (`ride.mp4` carries no audio track): `-21.72 LUFS -> -14.00 LUFS`, `true_peak = -10.73 dBTP` | **`17.57ms`** |

---

## 5. Multi-Project Concurrency & Parallel AI Engine Benchmarks (`59ae8525`)

All PR #11 single-process multi-project concurrency and parallel AI suites were executed in `--release -- --test-threads=1 --nocapture` under both default threads (Apple M5 Max, 18 cores) and `RAYON_NUM_THREADS=4` parity mode at commit `59ae8525`. Every run passed 100% with bit-exact parity and zero memory leaks.

### 5.1 `darkroom-core` W7 — `ShardedOwnerCache`, `MemoryBudget` & `ParallelScheduler`

All 9 release concurrency tests in `core/tests/concurrency/` pass in `0.63s` (default) / `0.62s` (`RAYON_NUM_THREADS=4`):

| Benchmark | Workload | Default Threads | `RAYON_NUM_THREADS=4` | Notes |
| :--- | :--- | :---: | :---: | :--- |
| `ShardedOwnerCache` (16 shards vs single `Mutex`) | 12 threads × 80,000 ops (`960,000` ops) | `64.09ms -> 3.94ms` (**16.27x**, **`243.7M ops/s`**) | `62.90ms -> 3.01ms` (**20.90x**, **`318.9M ops/s`**) | `864,000` hits, `98,304 B` exact |
| `ShardedOwnerCache` High-Churn Eviction | 16 threads × 40,000 insert+get (`640,000` ops) | **`17.88ms`** (`639,488` evictions) | **`14.68ms`** (`639,488` evictions) | Exact `65,536 B` cap |
| Transient Owner O(1) Reclaim (`30,000` owners) | Batch 0 vs Batch 5 + 1,000× active scan | `batch0=0.87ms`, `batch5=0.79ms`, `scan=0.04ms` | `batch0=0.86ms`, `batch5=0.79ms`, `scan=0.04ms` | Zero quadratic drift |
| `MemoryBudget` RAII Reserve+Drop Contention | 8 threads × 50,000 `try_reserve_guard` (`400,000` ops) | **`76.49ms`** (**`5.23M ops/s`**) | **`73.69ms`** (**`5.43M ops/s`**) | `0 B` leaked after drop |
| `ParallelScheduler` Bounded Dispatch (`max_workers=16`) | 8 independent CPU jobs (seq vs bounded par) | `3.30ms -> 0.63ms` (**5.20x**) | `3.23ms -> 0.66ms` (**4.89x**) | Bit-exact XOR checksum |

### 5.2 `darkroom-document` W6 — 16-Way Sharded `RenderCache`, `render_batch_parallel` & `Document::fork_cow`

All 8 release multi-project document tests in `document/tests/wave6_multiproj/` pass in `0.18s` (default) / `0.17s` (`RAYON_NUM_THREADS=4`):

| Benchmark | Workload | Default Threads | `RAYON_NUM_THREADS=4` | Notes |
| :--- | :--- | :---: | :---: | :--- |
| `Document::render_batch_parallel` (8 projects) | 8 × `512×512` multi-layer styled documents | `38.84ms -> 9.96ms` (**3.90x**) | `25.02ms -> 18.29ms` (**1.37x**) | Bit-exact vs sequential |
| 8-Thread Concurrent Edit + Render + Evict Stress | 8 isolated `doc_id` documents on 16-way `RenderCache` | **`26.41ms`** | **`28.58ms`** | Zero shard-0 leaks |
| `Document::fork_cow()` O(1) Branching & Dedup RAM | 4K (`3840×2160`) 4-layer doc (`506.3 MiB`) vs 4-layer deep clone | **`0.17 µs`** vs `28.73ms` (**172,061x**) | **`0.12 µs`** vs `31.23ms` (**249,877x**) | `orig_fp = fork_fp = after_meta_edit_fp = 506.3 MiB` (`0` extra pixel bytes) |

### 5.3 `darkroom-video` W7 — 4 Simultaneous 1080p `ride.mp4` Timelines, `VideoWorkspaceCache` & `StreamingDecoderPool`

All 13 release multi-project video tests in `video/tests/wave7_multiproj/` pass in `1.68s` (default) / `1.52s` (`RAYON_NUM_THREADS=4`):

| Benchmark (Real 1080p `ride.mp4`, 4 Simultaneous Timelines) | Default Threads | `RAYON_NUM_THREADS=4` | Notes |
| :--- | :---: | :---: | :--- |
| Cold Parallel Render (`render_timelines_parallel`, 40 × 1080p frames) | **`306.29ms` (130.6 fps)** | **`287.36ms` (139.2 fps)** | Bit-exact frame parity |
| `StreamingDecoderPool` Sequential Reuse (40 frames across 4 projects) | **`seq_spawns=4, seq_reuses=36`** | **`seq_spawns=4, seq_reuses=36`** | **0 respawns** after initial warm-up (`pool_peak=4`, total `12` spawns / `44` reuses) |
| `VideoWorkspaceCache` Hot Scrub (16 × 1080p frames) | **`6.03ms` (`0.377ms/frame`)** | **`5.78ms` (`0.361ms/frame`)** | `16` cache hits, `379.7 MiB` fair-quota accounting |
| Multi-Project Filmstrip Extraction (8 frames across timelines) | **`296.28ms`** | **`307.14ms`** | Shared decoder pool |

### 5.4 `darkroom-agent` W7 (`--features raw`) — 288-Tool `ConcurrentAgentHub`, `SharedMcpServer` & Real Multi-Media Parallel E2E

All 15 release parallel-hub tests in `agent/tests/wave7_parallel_hub/` pass in `0.61s` (default) / `0.52s` (`RAYON_NUM_THREADS=4`). All real media originals (`DSC_0148.NEF`, `DSC_0146.NEF`, `ride.mp4`) were opened read-only and verified unchanged after execution.

| Benchmark | Workload | Default Threads | `RAYON_NUM_THREADS=4` | Notes |
| :--- | :--- | :---: | :---: | :--- |
| MCP 2025 Catalog & Recipe Scale | `ToolCatalog::all()` + `COMPLETION_RECIPES` | **288 tools / 30 recipes** | **288 tools / 30 recipes** | **3.13x** vs 92 tools at `f4880bb` |
| `parallel.execute` (8 Projects, 16 Tasks) | 8 × `512×512` (`develop.adjust` + `develop.denoise`, `concurrency=8`) | `25.80ms -> 13.13ms` (**1.96x** wall / **7.53x** summed-task) | `28.22ms -> 14.13ms` (**2.00x** wall / **7.40x** summed-task) | `max_parallel_sessions = 8`, bit-exact parity |
| `parallel.map_sessions` (8 Projects) | 8 × `512×512` `inspect.scopes` (`concurrency=8`) | `11.03ms -> 5.66ms` (**1.95x**) | `11.79ms -> 6.21ms` (**1.90x**) | Lock-free concurrent reads |
| `SharedMcpServer` 8-Client Concurrent Dispatch | 8 client threads × 20 JSON-RPC 2.0 `inspect.summary` calls (`160` reqs) | **`1.10ms` (`144,835 req/s`)** | **`1.18ms` (`135,612 req/s`)** | Zero lock contention on reads |
| `SharedMcpServer` JSON-RPC 2.0 Batch (8 calls) | 8 × `256×256` `develop.adjust` in one JSON-RPC batch (`McpServer` vs `SharedMcpServer`) | `0.90ms -> 0.93ms` (`0.97x`, Rayon-saturated) | `2.27ms -> 2.15ms` (**1.05x**) | Exact response order & RAW/WAR consistency |
| Real Multi-Media `workspace.open_many` | Simultaneous `DSC_0148.NEF` (half) + `DSC_0146.NEF` (half) + `ride.mp4` (`c=1` vs `c=3`) | `355.9ms -> 185.7ms` (**1.92x**) | `372.9ms -> 182.9ms` (**2.04x**) | Read-only originals untouched |
| Real Multi-Media End-to-End (`open_many` + 6 mixed tasks) | Open 2×NEF + `ride.mp4`, then (`develop.adjust` + `inspect.scopes`) ×2 + `video.audit_health` + `inspect.summary` | `434.9ms -> 337.7ms` (**1.29x** total; 6 tasks `79.0ms` seq vs `152.0ms` par3 due to inner Rayon saturation) | `503.6ms -> 340.1ms` (**1.48x** total; 6 tasks `130.7ms` seq vs `157.2ms` par3) | Live `workspace.memory_stats`: `396.7 MB` across 3 active sessions (`pressure_ratio = 0.092`) |
