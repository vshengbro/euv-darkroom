<div align="center">

<img src="assets/icon.png" alt="Darkroom icon" height="140">

# Darkroom

**A commercial-grade, linear-light 2-in-1 Photo & Multi-Track Video Studio with Broadcast Scopes, Astro Stacking and native MCP Tool Automation.**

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

Darkroom is a cross-platform linear-light RGBA32F photo editor, multi-track non-linear video studio, broadcast scopes suite, deep-sky & planetary astronomy processor, WebAssembly application, and programmable MCP JSON-RPC 2.0 tool server. The photo engine supports all 27 Photoshop HDR-safe blend modes, layer groups, 11 non-destructive adjustment layers, layer styles (Drop Shadow, Outer Glow, Stroke), alpha/pixel locks, fill opacity, Blend-If ramps, lossless Frequency Separation, Healing Brush, Spot Heal, Clone Stamp (current & composite all-layers), Smudge/Blur/Sharpen/Sponge retouching, Freehand/Polygonal Lasso, coordinate Magic Wand, Guided Edge-Aware Selection Refinement, Saved Alpha Channels, Multi-Stop Gradient Fill, Free Transform, Perspective Warp, 5-mode Liquify, 9-anchor Canvas Size, and lossless Zlib v4 `.darkroom` projects alongside v1–v3 compatibility and full 27-mode PSD/PSB exchange. The photography and astronomy pipeline delivers 19-control linear development, 8-band HSL mixer, 3-way color wheels, ACES/AgX/Filmic/Reinhard tone mapping, tetrahedral 3D `.cube` LUTs, four-method OKLab denoising (Non-Local Means, Wavelet Bayes, Guided Filter, Gaussian Bilateral), Unsharp Mask and High-Pass sharpening, optical lens correction, polynomial background extraction, HDR merge, focus stacking, cross-platform pure-Rust DNG plus native RAW decoding with multi-SubIFD sensor metadata extraction, nine stacking combiners with sky normalization, 2×/3× Drizzle, Richardson-Lucy deconvolution, comet dual-pass stacking, planetary derotation, master calibration builders, and star FWHM/HFR diagnostics. The integrated Video Studio runs across desktop, mobile and WebAssembly with multi-track video/adjustment/audio timelines, real multi-track FFmpeg audio mixing (volume, `atempo`, fades, delays, solo/mute), split/trim/ripple/speed/reverse/freeze editing, 12 transitions, full Video PS grading, geometric/luminosity/ChromaKey green-screen masking, planar NCC motion tracking, and FFmpeg/PNG export. Real-time parallel broadcast scopes visualize RGB/Luma histograms, Luma Waveform, RGB Parade, Cb/Cr Vectorscope with broadcast target boxes, 11-Zone exposure distribution, and multi-space color probes (Linear RGBA32F, sRGB8/16, Hex, HSL, HSV, CIE Lab, OKLab, CMYK, EV). Every internal capability is exposed through a 92-tool self-describing JSON Schema catalog over CLI (`euv-darkroom agent`), MCP stdio (`euv-darkroom mcp`), live GUI bridge (`Studio::dispatch_agent_json`), and browser JS (`window.darkroomAgent`).

## Quick Start

Build with Rust 2024 and the checked-in dependency lock. Enable `raw` for native camera decoding. The desktop build starts on an embedded example; opening a file is optional.

```sh
cargo build --locked --release --features raw --bin euv-darkroom
target/release/euv-darkroom --headless --software
target/release/euv-darkroom --open assets/nocturne.jpg
target/release/euv-darkroom
# Programmatic MCP JSON-RPC 2.0 server and CLI JSON tool interface (92 tools):
target/release/euv-darkroom mcp
target/release/euv-darkroom agent --schema
target/release/euv-darkroom agent --call '{"tool":"system.capabilities","args":{}}'
```

To inspect a photo before export, open **File → Data panel → Levels**. Linear RGB counts distinguish out-of-range values from 8-bit display endpoints. Turn on range warnings to locate negative channels, highlights above one and overlapping regions with distinct stripe patterns. The overlay stays out of projects and exports. Select pixels below zero or above one to refine an existing soft selection without altering its feathering.

To build and run a local macOS application bundle:

```sh
sh scripts/package-macos.sh
open dist/Darkroom.app
```

The macOS bundle is ad-hoc signed, not notarized. For video editing from Finder, install FFmpeg separately and build with `DARKROOM_FFMPEG_DIR="$(dirname "$(command -v ffmpeg)")" sh scripts/package-macos.sh`. Use a trusted, absolute directory. The signed bundle records its location, not the executable. Launch Services supplies that directory separately from `PATH`, so a restricted shell path does not hide FFmpeg. Rebuild after moving FFmpeg. The packager starts and verifies the new bundle before replacing the previous build. For CLI jobs choose a new output name; existing files are never overwritten by the CLI.

```sh
target/release/euv-darkroom develop lake.tif assets/nocturne.jpg exposure=0.7 shadows=0.15 clarity=0.25
target/release/euv-darkroom color-range local.darkroom assets/nocturne.jpg connected 560 313 0.06 0.04 select
target/release/euv-darkroom color-range matching.darkroom assets/nocturne.jpg all 560 313 0.06 0.04 reveal
target/release/euv-darkroom layer-select alpha.darkroom matching.darkroom alpha select
target/release/euv-darkroom layer-select overlap.darkroom alpha.darkroom mask intersect
target/release/euv-darkroom coverage coverage.csv overlap.darkroom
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
target/release/euv-darkroom ser-stack moon.csv moon.ser 101 108 siril surface sigma 0.5
target/release/euv-darkroom ser-stack moon.fits moon.ser 101 108 siril surface sigma 0.5
target/release/euv-darkroom trim moon-trimmed.fits moon.fits
target/release/euv-darkroom wavelet-luma detail.fits moon-trimmed.fits 0.24,0.48,0.36,0.16,0.05,0 0.30,0.10,0,0,0,0 1
```

Choose **Export CSV** in the stack report to save every page of the last completed run. Pending picks do not change the file until you recombine. The CLI commands `stack` and `ser-stack` accept a new `.csv` path for a report only: they measure the frames without rendering an image. For `ser-stack`, the window can span up to 4,096 frames within the decoder's memory limits. The name column retains the original recording frame number.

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

### Photography and video

Open **File → Data panel → Document → Coverage analysis** to compare the current selection, original active-layer alpha and saved mask without applying the display transform. Use the grayscale view to inspect a single plane. Black means zero weight, white means full weight, and missing planes return to the photo. Reduced previews average the source coverage before quantizing; the project and exported photo are unchanged. **Export CSV** writes all three rows, including hidden and disabled channels. Nonzero pixels count the footprint; area sums fractional weights. Pixel coordinates start at zero, while layer numbers start at one. Recompute after an edit or undo. The `coverage` command accepts a single image or project and requires a new CSV path.

Use **Layers → Layer selection** to select the active layer’s raw pixel alpha or stored white-reveals mask. Unlike sampling the visible composite, this reads hidden layers and disabled masks without changing them. The `layer-select` command accepts `alpha` or `mask` followed by `select`, `add`, `intersect` or `subtract`. The last three require an existing selection. Save a new `.darkroom` file to keep the editable result.

Under **Tools → Color range**, sample the canvas, then choose the whole frame or the connected wand. The first matches all islands; the second stays on the sampled island, without diagonal jumps. The two widths are tolerance and outer falloff in linear RGB, not display values or pixel distances. Use `select` to replace the selection, `add`, `intersect` or `subtract` to combine with an existing one, or `reveal` to replace the active layer mask and clear the selection.

To compare a subject with its surroundings, select it and open **File → Data panel → Document → Region meter**. Switch between the feathered selection and the whole composite to inspect linear luminance, exposure differences in stops and RGB ranges. Metering uses the original resolution; display stretching and zoom do not change the readings. After an edit or undo, measure again.

The high-ISO preset starts with `denoise=0.20 chroma_noise=0.65`. Inspect the result at full size before applying it. For star trails, `none trail 1` retains moving lights; `max` rejects outliers instead. GIF export takes visible layers from bottom to top as separate frames against black, not as cumulative composites.

The desktop clip editor (macOS, Windows, Linux) requires a separately installed `ffmpeg` with `libx264` and AAC support for MP4 delivery. Set `DARKROOM_FFMPEG_DIR` to the absolute directory containing the executable or leave it unset to use `PATH`. A broken explicit configuration stops the job rather than silently switching tools.

Launching with `--open` on a local MP4, MOV, M4V, MKV, WebM or AVI opens the clip and uses its first frame as the photo document. The file panel can also open a video alongside an existing document. Preview a frame, save it as PNG, or add it as a new layer when dimensions match. Cover art is not a video track. Set In and Set Out include the selected frames; the numeric out point is exclusive. MP4 export rejects an out point past a known duration, allowing 0.01 s for probe rounding. Full Clip resets only the time range and playhead. When a file has no duration metadata, the editor defaults to the end of the file instead of imposing a time limit. Enter a numeric out point to enable relative scrubbing. Enter a zero-based source frame number to preview an edited frame without changing the trim. Both stepping and direct jumps use the nominal rate, not a variable-frame-rate index. This is a single-clip editor, not a multitrack timeline or continuous player.

To continue later, save a `.dcut` project in the desktop clip inspector. It records trim, playhead, crop, effect, mask side, feather width, positions, interpolation and audio setting. It contains no footage or photo layers. Move it together with the original video, keeping the source filename unchanged. Save revisions under new names. Use `--open` to resume editing, or `render` to export the saved playhead as PNG or the entire trim as MP4.

```sh
target/release/euv-darkroom develop clean.tif assets/nocturne.jpg denoise=0.20 chroma_noise=0.65
target/release/euv-darkroom stack ranking.csv stars sigma 0.5 first.tif second.tif third.tif
target/release/euv-darkroom stack trails.exr none trail 1 first.tif second.tif third.tif
target/release/euv-darkroom animate layers.gif layers.darkroom 100
target/release/euv-darkroom --open take.mp4
target/release/euv-darkroom video cut.mp4 take.mp4 1 4 mono 0,0,640,360 40,20,100,80 mute
target/release/euv-darkroom video quiet.mp4 take.mp4 0.25 3.25 denoise - -
target/release/euv-darkroom video temporal.mp4 take.mp4 0.25 3.25 denoise-temporal - -
target/release/euv-darkroom video proof.png take.mp4 0.25 3.25 denoise-temporal - - from:0
target/release/euv-darkroom video gentle.mp4 take.mp4 0.5 5.5 none - - audio:70:1000:1500
target/release/euv-darkroom video muted-color.mp4 take.mp4 0.25 3.25 mono@67 - -
target/release/euv-darkroom video fade.mp4 take.mp4 0.5 3.25 mono@0.5=0:1.5=100:2=100:3=0 - -
target/release/euv-darkroom video moving.mp4 take.mp4 1 4 blur 0,0,640,360 40,20,100,80@1:3:400,200
target/release/euv-darkroom video turn.mp4 take.mp4 1 4 blur 0,0,640,360 40,20,100,80@smooth:1:2:400,200:2.5:400,200:3.5:80,180
target/release/euv-darkroom video take-v1.dcut take.mp4 1 4 blur 0,0,640,360 40,20,100,80@smooth:1:2:400,200:2.5:400,200:3.5:80,180
target/release/euv-darkroom --open take-v1.dcut
target/release/euv-darkroom render proof.png take-v1.dcut
target/release/euv-darkroom render review.mp4 take-v1.dcut
target/release/euv-darkroom video frame.png take.mp4 1 4 none - -
target/release/euv-darkroom video remainder.mp4 live.mkv 1 eof none - -
python3 scripts/verify_movie.py --skip-build --bin target/release/euv-darkroom
```

The interval is in seconds, inclusive at the start and exclusive at the end. Use `eof` instead of a numeric end to read through the end of a local file. Choose one effect: `none`, `mono`, `negative`, `blur`, `denoise-light`, `denoise`, `denoise-strong` or `denoise-temporal`.

Append `@0` through `@100` to any preset except `none` to set a whole percentage. For example, `mono@67` mixes 67% of the fully masked result with 33% of the original post-crop image, without changing the audio. A single percentage stays fixed throughout the clip. `@0` bypasses the effect while retaining the preset and mask in the project. `@100` and the bare name are equivalent and save in the original format. Lower percentages require the newer project reader; intermediate values use FFmpeg’s `mix` filter.

For changing strength, use 1–16 `seconds=percent` keys separated by colons, such as `mono@0.5=0:1.5=100:2=100:3=0`. Seconds must increase and refer to the original source, not the cut. The percentage changes linearly between keys and holds outside the keyed span. A separate mask can move and feather at the same time. New projects with keyed amounts require a reader that understands this syntax. Existing constant-strength projects still open unchanged.

For a single-frame comparison, try `denoise` against `none` at the same playhead. `denoise-light`, `denoise` and `denoise-strong` use FFmpeg's `bilateral` filter. Use a lighter setting if fine textures soften.

For grain that changes from frame to frame in a locked-off shot, try `denoise-temporal`. It uses FFmpeg's `atadenoise` to compare the current frame with up to two frames on each side, within the cut. It rejects large channel changes but does not track motion. Check moving edges for ghosting. Switching presets preserves the crop, mask, keyframes and sound settings.

A direct PNG command starts a new cut at `START` unless you supply `from:IN` instead of the audio argument. With `denoise-temporal` and `from:IN`, `START` is the playhead and `[IN, END)` supplies the neighboring frames. In the example above the PNG can use frames before 0.25 s; the MP4 starts at 0.25 s and cannot. To compare its first frame, omit `from:0`. A `.dcut` already records both times. New temporal projects need a reader that recognizes this preset.

Crop and mask are `x,y,width,height` in integer pixels from the upper left, or `-` for the whole image. The effect mask uses **post-crop** coordinates. In the desktop inspector, drag a crop on the original frame, then drag an effect mask on the cropped preview. Drawing a new crop clears the previous mask.

By default the effect applies inside the mask. Prefix the rectangle with `outside:` to keep the subject unchanged and process the surrounding frame. For example, `mono` with `outside:128,268,252,168~18@smooth:0.5:2.25:528,208` retains color inside a moving rectangle on a monochrome background. Toggling the side in the desktop inspector keeps the path and playhead. This is a rectangular mask, not automatic object detection.

Use `x,y,width,height~N` to place the transition over `N` post-crop pixels inside the boundary. `N` is a nonnegative integer strictly less than half the shorter side. Omit `~N` or use `~0` for hard edges. The desktop controls offer a soft preset, exact width and a hard-edge reset. Keep sensitive content away from the transition band: it retains some original detail.

A moving mask uses `x,y,width,height@t0:t1:x1,y1[:t2:x2,y2...]` with 2–16 top-left positions. Place the optional width before `@`, e.g. `20,10,100,40~8@smooth:0:2:80,30`. Times are strictly increasing, nonnegative source seconds, independent of the export trim. Use `@` for linear motion, `@smooth:` for cosine easing on each segment, or `@hold:` to switch on each key. The mask keeps its size and holds its first and last positions outside the path. MP4 keeps the first audio stream by default. PNG takes one processed frame. Output is 8-bit; odd MP4 sizes require 4:4:4 playback support. Use new output paths.

The optional last argument `audio:70:1000:1500` sets linear amplitude to 70%, fading in for the first second of the cut and out for the last 1.5 seconds. Use an integer percent (0–200) followed by two integer millisecond lengths (0–600000 each). The fades must fit the cut. Fade-out needs an explicit numeric end. `0%` keeps a silent track, whereas `mute` removes the track. `mute:70:1000:1500` saves the mix in a muted `.dcut` so it can be restored. Gain above 100% can clip. Sound edits apply when rendering MP4, not during still-frame inspection. New sound records need the updated reader; unchanged sound and plain mute retain the previous format.

## Workspace Architecture

| Package             | Path                            | Responsibility                                                                                                                            |
| :------------------ | :------------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------- |
| `euv-darkroom`      | [src/](src/)                    | Cross-platform Photo, Multi-Track Video, Broadcast Scopes & MCP Console Studio, WebAssembly host (`window.darkroomAgent`) and CLI         |
| `darkroom-core`     | [core/](core/README.md)         | Shared 27 HDR-safe Photoshop blend modes, multi-space color math (`ColorSample`), working color spaces and Lanczos3/Bicubic resampling    |
| `darkroom-document` | [document/](document/README.md) | Linear HDR layer stack, adjustment layers, layer styles, healing/retouching, lasso/wand, free transform, liquify, channels and v1–v4 I/O  |
| `darkroom-develop`  | [develop/](develop/README.md)   | 19-control linear develop, HSL/color wheels, filmic tone mapping, 3D LUTs, 4-method OKLab denoise, lens optics, HDR/focus stack & scopes  |
| `darkroom-astro`    | [astro/](astro/README.md)       | Full-360° star/planet/surface registration, 9 combiners, sky norm, 2×/3× Drizzle, RL deconvolution, comet, derotation, masters & FWHM     |
| `darkroom-formats`  | [formats/](formats/README.md)   | 27-mode PSD/PSB, FITS, SER, native RAW + pure-Rust cross-platform DNG decoder, pro bit-depth/color-space export and structured metadata   |
| `darkroom-video`    | [video/](video/README.md)       | Cross-platform multi-track timeline (`.dvid`/`.dcut`), transitions, full Video PS grading, ChromaKey/masks, NCC tracker & FFmpeg/PNG I/O  |
| `darkroom-agent`    | [agent/](agent/README.md)       | 92-tool self-describing JSON Schema catalog, stateful multi-session transactional `pipeline.run` engine and MCP JSON-RPC 2.0 stdio server |

## Benchmarks

Run `target/release/euv-darkroom benchmark` for median development, wavelet and stacking times on the bundled image. With FFmpeg on `PATH`, run `python3 -B scripts/benchmark_movie.py` for a short 4K masked edit or add `--check-8k` to validate native-size and cropped exports from an 8K clip. The desktop workspace tests also use FFmpeg to generate their own clips. See [the validation report](docs/verification.md) for measurements and limits.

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
