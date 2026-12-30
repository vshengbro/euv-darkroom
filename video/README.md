<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-video

**Cross-platform multi-track non-linear video editor with Video PS grading, ChromaKey masking and planar NCC tracking.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_video/index.html)

</div>

---

## Overview

`darkroom-video` powers Darkroom's 2-in-1 commercial video workspace across desktop, mobile and WebAssembly. It implements multi-track video, adjustment and audio timelines (`.dvid` JSON and legacy `.dcut` import), split/trim/ripple/speed/reverse/freeze editing, 12 clip transitions, full `VideoPsGrade` color/LUT/spatial+temporal denoise/FX processing, animated geometric/luminosity/ChromaKey green-screen masks, planar NCC motion tracking and stabilization, zero-copy `Arc` LRU frame caching with single-stream sequential pre-decode, real multi-track FFmpeg audio mixing (volume, `atempo`, fades, delays, mute/solo), broadcast scopes, and FFmpeg/PNG sequence export.

## Installation

```sh
cargo add darkroom-video --path /path/to/euv-darkroom/video
```

## Usage

```rust
use darkroom_video::{ClipKind, TimelineProject, VideoClip, VideoSession};

let mut session = VideoSession::new(TimelineProject::new("Edit".into(), 640, 360, 24.0));
let clip = VideoClip::with_kind(0, "BG".into(), ClipKind::SolidColor { rgba: [0.1, 0.2, 0.8, 1.0] }, 0.0, 0.0, 2.0);
let _ = session.add_video_clip(1, clip);
let frame = session.render_frame_at(0.5)?;
assert_eq!(frame.dimensions(), (640, 360));
```

## Verification

```sh
cargo fmt -p darkroom-video -- --check
cargo clippy -p darkroom-video --all-targets -- -D warnings
cargo test -p darkroom-video
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
