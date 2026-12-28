<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-document

**Layered HDR documents with selection masks, brush edits and undo history.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_document/index.html)

</div>

---

## Overview

`darkroom-document` owns straight-alpha linear HDR images and provides a thread-safe, copy-on-write layer stack with bounded undo history, selections, painting, transforms, and a versioned lossless project codec. Linear and radial gradient selections can replace a selection, combine by maximum or intersection, or subtract a soft region without changing the underlying pixels.

## Installation

From another project, point Cargo at this local checkout. The example uses the same image type as the workspace.

```sh
cargo add darkroom-document --path /path/to/euv-darkroom/document
cargo add image@0.25.10 --no-default-features
```

## Usage

```rust
use darkroom_document::{Document, Edit};
use image::Rgba32FImage;

fn main() -> Result<(), String> {
    let mut document = Document::new(Rgba32FImage::new(640, 480))?;
    document.edit(Edit::Fill([0.1, 0.2, 0.3, 1.0]))?;
    document.edit(Edit::Rect(0, 0, 40, 30))?;
    document.edit(Edit::LayerMask)?;
    document.edit(Edit::Deselect)?;
    let mut curves = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
    curves[0][2] = 0.62;
    document.edit(Edit::Curves(curves))?;
    document.edit(Edit::Rect(0, 0, 1, 1))?;
    document.edit(Edit::Fill([0.8, 0.1, 0.2, 1.0]))?;
    document.edit(Edit::Deselect)?;
    document.edit(Edit::CloneStamp(
        (0, 0),
        vec![(80, 60), (120, 60), (120, 90)],
        24.0,
        0.65,
        0.8,
    ))?;
    let project = document.encode()?;
    let restored = Document::decode(&project)?;
    assert_eq!(restored.render(), document.render());
    let layer = &restored.layers()[0];
    assert_eq!(layer.get_name_ref(), "Layer 1");
    assert!(layer.get_visible());
    assert_eq!(layer.mask().unwrap()[0], 0.0);
    assert_eq!(layer.curves(), curves);
    assert_eq!(restored.active_image().get_pixel(0, 0).0[3], 1.0);
    assert_eq!(layer.get_opacity(), 1.0);
    assert_eq!(layer.get_blend(), darkroom_document::Blend::Normal);
    Ok(())
}
```

### Document contract

- `Document` is `Clone + Send + Sync`; cloning shares storage until an edit. History retains at most 64 states. `undo()` and `redo()` return whether a transition occurred.
- Layers are stored bottom-first. `layers()` includes hidden layers; `images()` returns visible images bottom-first. `active_image()` returns the active layer regardless of visibility. `active()` is its zero-based index.
- Layer fields are crate-internal. Use `Layer::new(name, visible, opacity, blend, image)` to construct a validated layer, `with_clipped(bool)` to set base-alpha clipping, and `get_name_ref()`, `get_visible()`, `get_opacity()`, `get_blend()`, and `get_clipped()` to inspect them.
- `Document::from_layers(layers)` validates a bottom-first layer collection, selects the top layer and starts with one undo base. `Layer::with_mask(mask, enabled)` attaches independent coverage without history. `Layer::graded_image()` applies curves while preserving source alpha and mask independence; `Layer::baked_image()` applies curves and enabled mask coverage. Neither changes the source layer.
- All layers share nonzero document dimensions. RGB samples are finite linear HDR values; alpha, opacity, selection coverage, and color alpha are finite in `0..=1`. Layer names contain 1–1024 UTF-8 bytes. Limits are 256 layers, 67,108,864 pixels, and 1 GiB encoded projects.
- Edits are transactional: validation failure leaves the document unchanged. `Add` and `AddMany` append layers; `Align` replaces visible layers bottom-first and requires exactly one matching image per visible layer.
- `render()` composites straight-alpha layers bottom-first using the selected blend mode and layer opacity. `ToggleClipping` restricts a layer by its immediate visible base layer's effective alpha; consecutive clipped layers inherit the previous clip recursively. Transparent pixels render as `[0.0; 4]`.
- `preview_proxy(max_side)` creates a disposable preview with no edit history. When shrinking a layer it applies its master and RGB curves before coverage-weighted area averaging. It bakes masks and curves into the reduced copy only. Do not save this copy over the source.
- `preview_filtered(max_side, filter)` passes the ungraded active layer to a dimension- and alpha-preserving filter. For example, `let trial = document.preview_filtered(1280, |raw| Ok(raw.clone()))?;` previews unchanged pixels. At reduced scale the filter sees bounded pixels; its per-channel gain (or additive change at zero or signed values) is applied with source selection weights before layer curves. This is an approximation for spatial filters and nonlinear edits. Apply the real filter at full resolution for final output.
- Selections are row-major coverage maps. Rectangle coordinates are `x, y, width, height` with exclusive right/bottom edges. Painting and replacement respect selection coverage. Resize, crop, rotate, and flip clear the selection.
- `Replace` composites over the active layer when a selection exists; without a selection it replaces pixels directly. `Mask` hides selected alpha, `ClearMask` restores opaque alpha, and `InvertMask` inverts alpha. These three legacy alpha edits modify the source; the editor uses independent masks instead.
- `LayerMask` creates white coverage without a selection or replaces coverage with one minus the selection. The `Mask` and `Reveal` brushes adjust that plane, respecting any selection. `ReverseMask`, `ToggleMask` and `RemoveMask` do not change original pixels. `ApplyMask` permanently multiplies alpha by coverage. Resize, flip, crop, translate and rotate carry masks with the image; remove or bake a visible layer’s mask before `Align`.
- `Curves([[f32; 5]; 4])` stores master, red, green and blue control values in 0..=1 at inputs 0, 0.25, 0.5, 0.75 and 1. `Layer::curve_value` interpolates the plot with shape-preserving cubics and unit-slope extensions for negative and HDR inputs. Render applies the master before each channel, then combines source alpha, mask and opacity. `images()` still exposes ungraded source frames for scientific processing.
- `Flatten` renders visible layers into one opaque-or-transparent layer named `Flattened`. `MergeDown` composites the active layer onto the layer below.
- `encode()` writes little-endian versioned project bytes with float bit patterns preserved. `decode()` validates magic, version, dimensions, counts, UTF-8, enums, finite samples, ranges, payload lengths, and trailing data. Version 3 saves clipping in addition to layer masks, their enabled state and curves; version 2 opens with clipping disabled, and version 1 opens with no masks or curves. History is not serialized.

### Additional edit signatures

```text
AddMany(Vec<(String, Rgba32FImage)>)
Align(Vec<Rgba32FImage>)
Stack(String, Rgba32FImage)  // append the result and hide its inputs atomically
Solo                         // display only the active layer
Others                       // display all layers except the active layer
TrimOpaque                   // largest fully covered rectangle of the active layer
MergeDown
ToggleClipping                // restrict the active layer to its immediate base alpha
Feather(f32)                 // Gaussian selection feather; radius in pixels
Wand(f32, bool)              // tolerance in 0..=1, contiguous flood fill
LinearGradient([f32; 4], [f32; 4])
RadialGradient([f32; 4], [f32; 4])
CloneStamp((u32, u32), Vec<(u32, u32)>, f32, f32, f32)
```

`Blend` supports `Normal`, `Multiply`, `Screen`, `Overlay`, `Lighten`, `Darken`, `Difference`, `ColorDodge`, `ColorBurn`, `SoftLight`, `HardLight`, and `Exclusion`. `PaintTool` supports `Brush`, `Eraser`, `Dodge`, `Burn`, `Mask` and `Reveal`.

`TrimOpaque` uses pixel alpha and the enabled mask, independently of the layer's visibility and opacity sliders. It crops every layer and mask together, clears the selection on change, rejects an empty region and leaves a fully covered canvas untouched. Equal areas prefer the topmost, then leftmost, then widest rectangle. The histogram scan is linear in the pixel count and uses storage proportional to the smaller dimension.

`Edit::Luminosity(low, high, transition, intersect)` selects by the active layer's raw linear luminance. Each number is in `0..=1`; the bounds are inclusive and the transition extends outside the range. Intersecting multiplies the current selection and requires one. Percentiles use up to 131,072 visible samples. Constant frames map to 0.5. A nonmatching range leaves a real, empty selection.

`Edit::Coverage(weights, intersect)` accepts one finite value in 0–1 per canvas pixel. Set `intersect` to multiply by an existing selection. An invalid plane or a missing required selection leaves the current document and its history unchanged.

`Edit::RevealSelection` stores the exact selection as an enabled white-reveals mask and clears the selection in one history step. `Edit::LoadMask` copies coverage back even when the mask is temporarily disabled. `Edit::Filter` blends selected RGB while retaining the original alpha, unlike source-over painting. `Document::preview_proxy` produces a disposable, bounded-resolution document for interactive adjustments; it omits hidden inactive layers and may bake masks when reducing resolution. Always commit edits to the full-resolution source.

`Edit::CloneStamp(source, path, radius, hardness, opacity)` clones original raw active-layer samples along an integer pixel-center polyline. The source and every path vertex must be in bounds, the source must differ from `path[0]`, and the path must contain 1–65,536 points. Radius is `1..=250`, hardness is `0..=1`, and opacity is `>0..=1`. At destination pixel `p`, the source is `source + p - path[0]`; out-of-bounds or transparent sources, fully transparent destinations and zero-selection pixels are skipped. Coverage is the maximum continuous distance falloff over all segments, and RGB is mixed in `f64` using opacity, source alpha, destination selection, and coverage. Destination alpha, masks, curves, and selection are preserved. Invalid strokes and strokes that round to no RGB change return an error without adding history.

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-document -- --check
cargo clippy -p darkroom-document --all-targets --all-features -- -D warnings
cargo test -p darkroom-document --all-features
cargo doc -p darkroom-document --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
