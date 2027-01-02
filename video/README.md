<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-video

**Cross-platform multi-track NLE with 16-way sharded workspace cache, pooled streaming FFmpeg decoders, 24 transitions, 15 effects, Bezier keyframes, audio DSP and subtitles.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_video/index.html)

</div>

---

## Overview

`darkroom-video` powers Darkroom's commercial multi-track non-linear video studio across desktop, tablet/mobile, and WebAssembly. It provides `.dvid` JSON, legacy `.dcut`, CMX 3600 EDL, FCPXML, and YouTube/FFmpeg chapter interchange; multi-track video, adjustment, compound, multi-cam, title preset (`LowerThird`, `CenteredCard`, `EndCrawl`), and audio timelines; slip/slide/roll/ripple trimming, Bezier keyframes, `SpeedRamp` with `OpticalFlow` retiming, reverse and freeze frames; 24 clip transitions; 15 composable `VideoEffect` shaders (including `GaussianBlur`, `MotionBlur`, `RadialBlur`, `Bloom`, `Halation`, `AnamorphicStreak`, `Vignette`, `ChromaticAberration`, `LensDistortion`, `DropShadow`, `CornerPin`, `TemporalDenoise`, `TimecodeBurnIn`, `ChromaKey` with despill/choke/feather, and `SkinBeautyDenoise`); OKLab shot color matching (`VideoIo::match_clip_color`); full `VideoPsGrade` fused identity compositing; single-process multi-project concurrency via 16-way sharded `VideoWorkspaceCache` (`WorkspaceCacheStats`, fair per-project quotas, `evict_project`, `VideoSession::attach_shared_cache`), bounded reusable `StreamingDecoderPool` (`VideoSession::attach_stream_pool`, zero-overhead `wasm32` stub), and parallel multi-frame/multi-timeline rendering (`VideoSession::render_frames_parallel`, `VideoSession::render_timelines_parallel`); revision-keyed `Arc` LRU `VideoFrameCache`; planar NCC tracking and 4-DOF stabilization; broadcast audio DSP (`AudioEffects` 3-band EQ, Compressor, Limiter, Noise Gate, Sidechain Ducking, `AudioFilter::{DeEsser, StereoWidener}`, BS.1770-4 loudness normalization with true-peak `AudioLimiter`, `-3 dB` constant-power pan, and spectral-flux `AudioIo::detect_beats`); `SubtitleIo` (`SRT`, `VTT`, `ASS`); `DeliveryPreset` profiles (`YouTube4K`, `VerticalReel9x16`, `CinemaProRes`, `WebFast1080p`); `TimelineProject::audit_health`; and persistent `StreamingDecoder` / hardware-accelerated FFmpeg streaming export.

## Installation

From another project, point Cargo at this local checkout:

```sh
cargo add darkroom-video --path /path/to/euv-darkroom/video
```

## Usage

```rust
use darkroom_video::{
    ClipKind, StreamingDecoderPool, TimelineProject, TitlePreset, VideoClip, VideoSession,
    VideoWorkspaceCache,
};
use std::sync::Arc;

fn main() -> Result<(), String> {
    let shared_cache = Arc::new(VideoWorkspaceCache::new(64 * 1024 * 1024, 32 * 1024 * 1024));
    let decoder_pool = Arc::new(StreamingDecoderPool::new(4));

    let mut session = VideoSession::new(TimelineProject::new("Edit".into(), 640, 360, 24.0));
    session.attach_shared_cache(shared_cache);
    session.attach_stream_pool(decoder_pool);

    let clip = VideoClip::with_kind(
        0,
        "BG".into(),
        ClipKind::SolidColor { rgba: [0.1, 0.2, 0.4, 1.0] },
        0.0,
        0.0,
        3.0,
    );
    let _ = session.add_video_clip(1, clip)?;
    let title_track = session.add_video_track("Titles".into(), false);
    let _ = session.add_title_preset(
        title_track,
        TitlePreset::LowerThird,
        "Darkroom Studio".into(),
        "Linear HDR".into(),
        0.0,
        2.5,
    )?;

    let frames = session.render_frames_parallel(&[0.5, 1.5])?;
    assert_eq!(frames.len(), 2);
    let multi = VideoSession::render_timelines_parallel(&[(&session, 1.0)])?;
    assert_eq!(multi[0].dimensions(), (640, 360));
    Ok(())
}
```

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-video -- --check
cargo clippy -p darkroom-video --all-targets --all-features -- -D warnings
cargo test -p darkroom-video --all-features
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-video --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
