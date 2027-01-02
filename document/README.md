<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-document

**Layered linear-HDR Photoshop engine with 16-way sharded multi-project cache, zero-copy CoW forking, 10 layer styles, Smart Objects, vector/text and lossless v4 projects.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_document/index.html)

</div>

---

## Overview

`darkroom-document` owns straight-alpha linear RGBA32F documents and provides a thread-safe, copy-on-write layer stack with bounded 64-state undo/redo history, a 16-way sharded per-document render cache (`Document::doc_id`, `Document::evict_render_cache`, `Document::render_cache_stats` -> `RenderCacheStats`), O(1) zero-copy `Document::fork_cow()` branching, memory accounting and history compaction (`Document::memory_footprint_bytes`, `Document::compact_history_to_budget`), parallel multi-document batch rendering (`Document::render_batch_parallel`, `Document::render_region_batch_parallel`), and lossless `.darkroom` v4 persistence (with full v1–v3 backwards compatibility). Capabilities include all 27 HDR-safe Photoshop blend modes, nested `LayerGroup` hierarchies (Pass Through and Normal isolation), 23 non-destructive `LayerAdjustment` and fill layer types, 10 composable `LayerStyle` effects (`DropShadow`, `InnerShadow`, `OuterGlow`, `InnerGlow`, `BevelEmboss`, `Satin`, `ColorOverlay`, `GradientOverlay`, `PatternOverlay`, `Stroke`) with shared `GlobalLight` and O(N) 2D EDT distance fields, RGB `BlendIfConfig` ramps, `LayerComp` snapshots, cubic Bezier `VectorPath`/`ShapeLayer`/`VectorMask` with boolean ops, editable `TextLayerData`, `SmartObject` containers with composable `SmartFilter` chains (including FFT-accelerated polygonal `LensBlur` and Van Herk `Minimum`/`Maximum`), `BrushPreset`, `MixerBrushConfig`, `PatternStamp`, multi-dab `CloneStampStroke`, Poisson `HealingBrushStroke`, `ContentAwareFill`, `FrequencySeparation`, `MatchColor`, `QuickSelect`, `SelectSubject`, Guided `EdgeDecontaminate`, `ColorRange`, `Luminosity`, multi-stop Linear/OKLab `GradientFillPro`, 7-mode `Liquify`, `PerspectiveWarp`, `MeshWarp`, `PuppetWarp`, tight `layer_opaque_bounds`, and `Artboard`/`Slice`/`Guide`/`GridConfig` export.

## Installation

From another project, point Cargo at this local checkout:

```sh
cargo add darkroom-document --path /path/to/euv-darkroom/document
cargo add image@0.25.10 --no-default-features
```

## Usage

```rust
use darkroom_document::{ColorScope, Document, Edit, SelectionOp, SelectionSource};
use image::Rgba32FImage;

fn main() -> Result<(), String> {
    let mut document = Document::new(Rgba32FImage::new(640, 480))?;
    document.edit(Edit::Fill([0.1, 0.2, 0.3, 1.0]))?;
    document.edit(Edit::ColorRange(
        (10, 20), 0.06, 0.04, ColorScope::Connected, SelectionOp::Replace,
    ))?;
    document.edit(Edit::Rect(0, 0, 40, 30))?;
    document.edit(Edit::LayerMask)?;
    document.edit(Edit::LayerSelection(SelectionSource::Alpha, SelectionOp::Replace))?;
    document.edit(Edit::LayerSelection(SelectionSource::Mask, SelectionOp::Intersect))?;
    document.edit(Edit::Deselect)?;

    let bounds = document.layer_opaque_bounds(0)?;
    assert!(bounds.is_some());

    let fork = document.fork_cow();
    assert_ne!(fork.doc_id(), document.doc_id());
    let rendered = Document::render_batch_parallel(&[&document, &fork]);
    assert_eq!(rendered.len(), 2);
    assert!(document.memory_footprint_bytes() > 0);
    fork.evict_render_cache();

    let encoded = document.encode()?;
    let restored = Document::decode(&encoded)?;
    assert_eq!(restored.render(), document.render());
    Ok(())
}
```

### Document contract

- **Multi-project isolation and history**: `Document` is `Clone + Send + Sync`; `fork_cow()` shares immutable pixel buffers in O(1) with a fresh `doc_id()`, while the 16-way sharded render cache isolates concurrent projects with fair per-document quotas (`evict_render_cache()`, `render_cache_stats()`). History retains up to 64 snapshots via `undo()`, `redo()`, `history_position()`, `seek_history(index)`, and `compact_history_to_budget(max_bytes)`. All edits are transactional: validation errors leave the document and history unchanged.
- **Layer model**: Layers are stored bottom-first with limits of 256 layers, 67,108,864 pixels per canvas, and 1 GiB encoded `.darkroom` v4 projects. RGB samples are finite linear HDR floats; alpha, opacity, fill opacity, mask density, and selection coverage are finite in `0..=1`.
- **Non-destructive primitives**: `Document::render()`, `Document::render_region(x, y, w, h)`, `Document::sample_composite(x, y)`, `Document::meter()`, `Document::coverage_stats()`, `Document::coverage_preview(channel, max_side)`, `Document::layer_opaque_bounds(layer_index)`, `Document::export_artboards()`, and `Document::export_slices()` evaluate masks, clipping chains, groups, styles, adjustments, and Smart Filters consistently without mutating stored layer pixels.
- **Serialization**: `Document::encode()` writes lossless Zlib-compressed v4 `.darkroom` payloads preserving full layer trees, styles, adjustments, vectors, text, Smart Objects, Layer Comps, artboards, slices, and guides; `Document::decode()` opens v1–v4 projects with full bounds and finiteness validation.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-document -- --check
cargo clippy -p darkroom-document --all-targets --all-features -- -D warnings
cargo test -p darkroom-document --all-features
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-document --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
