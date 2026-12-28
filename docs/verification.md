# Darkroom 0.1.0 — validation report

Local run: December 28, 2026. Apple M5 Max, 64 GiB, macOS 27.3.1, Rust 1.100.1, euv 0.77.15, wasm-bindgen CLI 0.2.131. Commands below run from the workspace root. The native release includes the optional RAW decoder.

## What ran

- **450 tests passed; none failed or were ignored.** Astronomy 105, development 44, document 129, formats 78, editor and CLI 94. The tests include mask painting and transforms, undo/redo of a dragged tone-curve knot, three partially transparent layers, malformed v2/v3 payloads, a megapixel histogram on ordinary worker stacks, brush/history rendering, a single-layer project with a one-byte name, rejection of truncated files, and PSD/PSB RAW/RLE/ZIP interoperability with independently generated fixtures. All four package README examples compiled and ran separately.
- **Tone-curve precision:** `cargo test --locked --offline -p darkroom-document --test mod curve_white_point` checks the exact float32 white point, the linear extension above 1.0, and rendering before and after undo, redo and project reload. Both cases failed before the fix: the 0.05 control shifted by three float32 steps and the 2⁻²⁶ control became zero. The packaged macOS executable now preserves both values in a float32 FITS export and round-trips the test project byte for byte.
- **Editor and CLI boundaries:** offscreen tests check the toolbar bounds, zoom in and fit at 1280, 390, 360 and 320 pixels wide. Batch tests reject six misspelled commands without creating output, preserve HDR values on an exact `convert` command, and leave both the source and a separate existing destination unchanged when an overwrite is refused.
- **RGB channel registration:** 21 numerical tests, five CLI workflows and eight editor tests cover automatic measurement, manual bounds, selection/layer/HDR/alpha preservation, alpha-weighted measurement, search-boundary refinement, no-op previews and commits, preview invalidation, cancellation, apply and undo/redo. An independent NumPy/Astropy verifier matched five manual planes against a bilinear oracle, recovered injected integer and fractional displacements in synthetic star fields, M13 and the bundled landscape, and rejected flat or one-dimensional scenes. Chromium's automatic preview, cancellation, commit and undo produced the same project bytes as the native CLI.
- **Loss prevention:** native integration tests dispatch real euv close and terminate events to an offscreen editor, including an in-flight brush operation and an uncommitted curve preview. They check cancellation, positive discard, switching actions, dimension validation, unchanged pixels, and sparse input one byte over each native cap. Separate short-read and growth probes exercised the reader at and across its byte limit. Chromium dismissed a real reload prompt and cancelled two confirmed open dialogs without losing edits. Exporting an image did not clear the guard. The browser cannot verify completion of a download on disk. Forced termination and physical close controls on other operating systems were not tested.
- **Static checks:** workspace formatting and strict Clippy with all features and all targets passed. The separate project audit passed 58 of 58 checks against an empty-tree baseline. This local repository had no initial commit.
- **Apple Silicon macOS:** the application bundle passed `plutil` and strict code-signing verification. Both debug and packaged release completed a 1380 × 888 software render, returning 4,901,760 bytes without a stack-size override. Signing is ad hoc for local use, not notarization.
- **Browser:** a local HTTP server and Playwright drove the release WASM build in Chrome at 1280 × 800 and 390 × 844. The check covers tab changes and toolbar visibility. After a simulated cancellation it imports a 32 × 16 green image, then reopens the same path with a 48 × 24 red image without reloading. It checks for a fresh hidden input on each open, no leftover inputs, the two rendered colors and the dimensions and 16-bit depth of both PNG downloads. This is not a Safari, Firefox or physical-phone result.
- **Compilation only outside the tested runtimes:** `scripts/targets.sh` passed all nine Rust targets: arm64 and x86_64 macOS, x86_64 Windows MSVC, x86_64 Linux GNU, arm64 iOS device and simulator, arm64 Android, arm64 OpenHarmony and wasm32. `cargo check` does not prove native linking, packaging, file dialogs, permissions or device performance. No mobile installers are included.

```sh
unset RUST_MIN_STACK
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo test --locked --workspace --all-features -- --test-threads=1
cargo build --locked --bin euv-darkroom
target/debug/euv-darkroom --headless --software
sh scripts/targets.sh
sh scripts/package-macos.sh
sh scripts/web.sh
```

For target checks install the Rust targets listed in the script first. The macOS packaging script needs Apple command-line tools. For the browser build, install the WASM target and matching wasm-bindgen CLI as described in the [quick start](../README.md#quick-start).

## Editable layer round trips

- **Web → native:** from the bundled 1440 × 960 image, the browser lifted only the red channel, painted and bypassed a mask, re-enabled it, then saved both the v2 project and a 16-bit PNG. The signed local macOS executable opened the browser project and re-encoded both files. The project (27,648,132 bytes) and PNG (5,296,894 bytes) each matched the corresponding Web download byte-for-byte. This test also checks that the unedited channels of a displayed sample stay unchanged.
- **Old projects:** opening a version 1 Horsehead project and saving it as version 2 produced the same levels-adjusted PNG as the old binary. The new file requires a version 2 reader. Keep older masters if you still use the previous application.
- **Native RAW:** a single DNG yielded a finite, nonconstant 2400 × 1350 three-channel float32 FITS image. This checks the decoder and file path, not camera-specific color accuracy or other RAW variants.

## Performance

The release benchmark decodes the bundled 1440 × 960 synthetic landscape once and uses 18 Rayon workers. It warms up each operation once, measures five executions and takes the median. These are **compute times**, not time to load, display or save a file. The previous package (before circular selection editing) and this package ran in alternating order (old, new, new, old; three cycles). Each value below is the median of six process medians. The wavelet row measures the existing RGB mode, not the luminance mode.

| Operation                                                         | Previous build | Packaged build |
| :---------------------------------------------------------------- | -------------: | -------------: |
| Development with exposure, contrast, temperature and saturation   |       5.675 ms |       5.370 ms |
| Six RGB wavelet gains of 0.33, threshold 0.002                    |      66.050 ms |      64.495 ms |
| Mean of eight references to the same frame, identity registration |      11.665 ms |      11.785 ms |

The six RGB wavelet process medians ranged from 62.82 to 66.06 ms, compared with 62.95 to 69.33 ms previously. The stack does not perform frame registration here. The ranges overlap; these results establish neither a general speedup nor a guarantee of no regression.

An earlier startup check, before circular selection editing, measured launching the packaged process, loading the file and drawing three 1380 × 888 software frames with `--headless --software`. After one warm-up, five launches had a median of 39.57 ms for the default image (previous package: 40.23 ms), 42.77 ms for `--open assets/nocturne.jpg`, and 149.79 ms for `--open dist/examples/m13-stars/m13-stack.darkroom` (148.79–156.15 ms). These are local warm-cache measurements, not interactive frame rates.

```sh
dist/Darkroom.app/Contents/MacOS/Darkroom benchmark
```

The eight-frame result is not a measurement of registering eight independent exposures. No GPU speedup, sustained video throughput, cross-machine ranking or large-sensor memory bound is inferred. At 16 bytes per RGBA32F pixel, one 24-megapixel layer alone occupies about 384 MB, plus 96 MB for an optional float mask, before working buffers, previews and history. The current sequence pipeline is memory-resident.

## Luminance wavelets and lunar detail

```sh
bin=dist/Darkroom.app/Contents/MacOS/Darkroom
python3 scripts/verify_wavelet_luma.py --binary "$bin" --lunar dist/examples/lunar-coverage/lunar-stack.fits
python3 scripts/web_smoke.py --binary "$bin" --web-dir dist/web
```

- **Reference:** an independent NumPy float64 reconstruction measured maximum absolute visible RGB error of 7.38e−7 on a 64 × 48 color HDR image (2,507 visible pixels, peak 120.29) and 3.28e−8 on the 432 × 650 lunar stack. The small case includes transparent holes, partial coverage and per-scale denoising. The lunar numeric comparison uses zero noise to avoid conflating wavelet reconstruction with sampling error. With gains and guard off, switching first-band noise from 0 to 1 changed 280,794 lunar pixels by more than 1e−7 and preserved all alpha values. Against a separate first-band reference computed from **all** visible pixels, maximum absolute error was 1.10e−5 for a 67,591-pixel synthetic field and 7.29e−6 for the Moon. Lunar first-band RMS fell from 0.009205 to 0.007796. That measures shrinkage, not a claim that all removed structure was noise. Periodic stripes test denoising both at and beyond the exact-sample boundary, with half the raster hidden.
- **Lunar preset:** the eight input layers in `dist/examples/lunar-detail/lunar-sharpened.darkroom` remained byte-identical to the nine-layer source. All 1,569 partially covered edge pixels retained their alpha. With the same gains and active denoising, 85,472 pixels exceeded the original local 3 × 3 luminance range by more than 1e−7 with protection off, versus zero at full protection. This does not test every kind of ringing. The sum of mean horizontal and vertical absolute differences, excluding the outer 64 pixels, rose from 0.03017 to 0.03240. It measures local contrast, not recovered resolution. The earlier RGB command still reproduced the original cropped lunar TIFF byte-for-byte.
- **Editor and Web:** 16 Rust core tests, one controlled-allocation test and nine editor/CLI tests cover this mode. The release Web archive passed three Chromium runs including trial, cancellation, apply, undo, and project comparison with the packaged CLI. A separate real lunar test opened, edited, undid and reopened the nine-layer project in Chromium. Its edited download matched the 40,436,252-byte native project exactly. The example folder includes two 16-bit PNG exports, a labeled comparison with matching 3× crops and a Chinese guide.
- **Time and memory:** seven warm launches of the packaged CLI applying the lunar preset from FITS to FITS took 30.73 ms median (30.35–36.11 ms), including process launch and I/O. For a 2048 × 1536 monochrome synthetic FITS, six gains `0.24,0.48,0.36,0.16,0.05,0.02`, guard 1, noise off, the median process peak RSS (`/usr/bin/time -l`, three runs after warm-up) was 206.38 MiB versus 326.47 MiB in the earlier development build. The output FITS files matched byte-for-byte. Noise-off was chosen because that earlier probe failed to denoise large inputs; it is not a valid quality baseline with noise enabled. Working arrays now use 40 bytes per pixel plus bounded sample storage, excluding input, history, rendered output and the rest of the process. Large photos can still exhaust mobile or browser memory.
- **Allocation failures:** a separate integration-test allocator injects failure at the neutral clone, initial state, sample indices, sample values, horizontal scratch and filtered clone. Each case returns the documented buffer error instead of aborting. Production allocation uses fallible reservation; the test allocator is the only `unsafe` code added for this check. Rayon's internal lazy pool allocation and sustained global OOM are not injected.
- **Reduced preview:** a 1600 × 900 regression verifies the explicit proxy status, cancellation without document changes, full-resolution application matching an independent batch edit, and exact undo. Three additional UI tests change gain, noise and guard through ordinary sliders while a draft or worker result is pending, then verify that stale pixels cannot return.

## Linear and radial gradient selections

- `python3 -B scripts/verify_gradient.py --binary dist/Darkroom.app/Contents/MacOS/Darkroom --horsehead /path/to/HorseHead.fits` compares the full float32 coverage against NumPy for replacement, union by maximum, intersection, subtraction and conversion to a mask. An asymmetric binary seed at array `[5, 4]` tests the coordinate convention: a one-pixel radius centered at `(5, 4)` must leave the seed intact, and `(4, 5)` must erase it, rejecting the empty transaction. The verifier also checks layer bytes, input hashes and no-clobber behavior.
- In **工具 → 渐变选区**, the drag axis is stored in image pixels. Pointer motion keeps just the start and latest pixel and draws guides, rather than rebuilding full-resolution masks per move. Releasing applies one undoable edit. Four layouts (320 × 568, 360 × 740, 390 × 844 and 1280 × 800) were checked for reachable presets and combination controls, rejected clicks and missing selections. Chromium compared an upper gradient and a radial subtraction against native project bytes and checked Escape cancellation and undo.
- The two `dist/examples/gradient` exercises keep the original RGBA pixels and a live selection. On the 1440 × 960 night scene, a linear ramp from row 210 to 530 and +0.60 EV left all 619,200 pixels at zero weight unchanged. In the 891 × 893 Horsehead FITS, the 378-pixel-radius disk centered at (312, 535) was intersected with the background protection mask. Of the 8,493 fully protected star pixels, 3,368 were inside the disk. All remained unchanged at +0.25 EV. The exported FITS matched the edited float plane exactly. The comparison uses a shared display stretch, not independent normalization.

### 24-megapixel selection benchmark

Public `Document::edit` on a 6000 × 4000 RGBA32F layer, Apple M5 Max, Rust 1.100.1 release, 12 Rayon workers. Each process uses two warm-ups and the median of 11 fresh edits on clones sharing the original data. The table reports the median of five process medians per variant, alternating run order. Times include selection generation, validation and history, not UI refresh, file I/O or image creation. The baseline is the initial working gradient implementation in this development cycle, not a previously shipped feature. A prior single-run measurement of the small disk varied from 8.81 to 198.23 ms per edit under load; these medians are not frame-time guarantees.

| Selection                         | Initial (ms) | Row-based (ms) |
| --------------------------------- | -----------: | -------------: |
| Upper band                        |        57.69 |           3.11 |
| Diagonal                          |        52.61 |           3.83 |
| Small disk                        |        54.08 |           2.77 |
| Large disk                        |        42.52 |           7.63 |
| Subtract disk from soft selection |        55.04 |           7.99 |

Every 96,000,000-byte weight plane matched the baseline byte-for-byte. The maximum measured process RSS was 460.8 MiB for replacement and 552.3 MiB with a previous selection. The implementation validates weights in parallel blocks, fills constant rows once and skips computing distances outside the disk. The input layer is shared, not copied. Endpoints (x, y) were: upper (3000,1333)→(3000,2666), slope (70,3010)→(3901,399), small disk (2450,2170)→(2744,2402), large disk (120,101)→(5700,3850) and cut (3021,1961)→(4801,2420) over a linear selection from (201,700) to (4000,3999). Raw process measurements are in `docs/gradient-benchmark.csv`.

## Circular selection refinement

Run `python scripts/verify_refine.py --binary dist/Darkroom.app/Contents/MacOS/Darkroom --horsehead /path/to/HorseHead.fits`. Without the optional FITS path the verifier uses synthetic projects. It first compares a vectorized disk reference to 60 scalar cases, then checks two-layer projects, soft coverage, unchanged layer bytes, invalid requests, empty results and repeatability. Rust tests cover all radii from 1 to 32, including single-pixel axes, clipped borders, parallel strips, mask exchange and undo/redo.

- On the 891 × 893 HorseHead exposure, the initial star selection covered 23,196 pixels with positive weight. At radius 2, expansion, contraction and inner rim had 41,503, 9,239 and 22,061 positive weights respectively. All three outputs matched the independent reference at all 795,663 positions. Rim subtracts **weights**, not binary areas: 8,104 pixels have both a nonzero rim and a nonzero contraction.
- The extracted Web build in Chrome applied all three edits to a synthetic star field. Each saved project matched the native CLI byte for byte, and undo restored the previous project exactly. Chrome also reopened and resaved all four HorseHead projects without changing a byte. The tool and action bounds passed at 320 × 568, 360 × 740, 390 × 844 and 1280 × 800 in offscreen euv sessions.
- On this Mac, the packaged CLI took median **37.06 ms** for expansion, **38.17 ms** for contraction and **38.13 ms** for inner rim at 2 px, and **53.86 ms** for 32 px expansion. Each figure is the median of five warm launches after one warm-up, including reading and writing a 15,913,399-byte project. These are not kernel timings or mobile estimates. The implementation merges narrow spans directly; wider ones reuse a monotonic queue bounded by the disk diameter, not the frame width.

## Point-source masks and background protection

Run `python scripts/verify_stars.py --binary dist/Darkroom.app/Contents/MacOS/Darkroom --horsehead /path/to/HorseHead.fits` with NumPy and Astropy. Omit the last option for the deterministic generated field alone. The optional test checks the original FITS hash before use.

- **Synthetic field:** all 108 injected centers were fully covered. No selection appeared outside the expected neighborhoods, including the isolated impulses, ridge and extended bright control. A separate regression checks that periodic quiet columns cannot bias the noise estimate into selecting a noisy field.
- **HorseHead.fits:** 311 point-like candidates at 5 noise units with a 3 px radius and 2 px transition. All 14 independently selected bright landmarks were covered and all five quiet controls remained clear. The 891 × 893 image contained 8,493 fully protected samples, 14,703 soft samples and 772,467 background samples. A +1 EV edit left the first group bit-exact, doubled the last and followed the fractional selection in between. These are image checks, not completeness or false-positive rates against an astronomical catalog.
- **Limits:** at the same settings the five-frame M13 project yielded no reliable compact sources. The CLI rejected the operation without writing a project. The editor also keeps the previous selection in this case. Brightness selection remains available for extended objects.
- **Compatibility:** the Chromium workflow selects and protects three known sources with no response at an impulse, compares both saved projects with native output and undoes both operations byte for byte. The neighboring SER selection control was exercised separately. No project format change is required.
- **End-to-end timing:** on this Mac, seven warm runs of `stars ... 5 3 2 protect` on HorseHead.fits took a median of 43.99 ms (40.69–51.01 ms) including process startup, FITS input and project output. Each project matched the reference bytes. This is not an interactive frame time or a cross-platform guarantee.

## Luminosity selections and local exposure

Run `python scripts/verify_luminosity.py --binary dist/Darkroom.app/Contents/MacOS/Darkroom` with NumPy and Astropy and the local `dist/examples/m13-stars/m13-stack.darkroom` sample. The independent decoder reads every layer and mask, reproduces the bounded sample using reverse reservoir writes and a full sort, and compares every coverage value. Saving and reopening the masked and selected projects preserved their bytes.

- **Night landscape:** a 1440 × 960 synthetic scene with a +0.70 EV top layer, selection 0–0.07 and transition 0.16. The enabled mask fully revealed 1,029,252 pixels, partially revealed 298,210 and left 54,938 pixels exactly equal to the base layer. A separate intersect check compared all 1,382,400 weights, including 88,021 where both operands were fractional.
- **M13:** 24,769 pixels fully selected, 59,210 in transition and 1,363,701 unselected at 0.78–1.00 with a 0.10 transition. The five source layers and raw stack were unchanged when creating the mask. A separate +1 EV edit through a selection preserved all original alpha values, including 58,145 partial-coverage pixels. This is a brightness range, not star detection.
- **Editor:** tests exercise three range presets in a 390 × 844 layout, mask bypass and restoration, and a selected preview on a partially opaque upper layer. The reduced preview limits its longest edge to 1280 pixels and budgets 4,194,304 pixels across retained layers before allocating the working images. It is not a full-resolution sharpening proof.
- **Browser:** three consecutive runs against the extracted Web archive matched the native `select` and `reveal` projects byte for byte, reloaded the stored mask as a selection and restored each of the three previous states with undo. The extracted macOS application passed strict local signature validation, real FITS and SER checks, and the independent luminosity verification.

### Preview fidelity and invalidation

- A black and white pair under a steep nonlinear curve should reduce to 0.5, not 1.0. The preview now applies the master and RGB curves to unassociated source colors before averaging them with mask and alpha weights. The tests also cover a non-integer footprint, a bypassed mask, high counts, and an unchanged source project.
- The editor passes the raw active-layer proxy to the filter. When necessary the preview projects its local response onto the selected source samples before curves. A +5 EV test on a curved, partially opaque layer now matches the committed pixel inside the selection while leaving the outside unchanged. Spatial filters still require full-resolution evaluation for the final result.
- Moving exposure from +5 EV to −5 EV while a trial is pending must prevent the older frame from replacing the canvas. The offscreen tests also change an already visible trial, leave and return to the grading tab, and verify one-step undo. Seven focused editor and opening tests passed three consecutive runs.

## Green-reference RGB alignment

```sh
bin=dist/Darkroom.app/Contents/MacOS/Darkroom
python3 scripts/verify_rgb_alignment.py --binary "$bin" --examples .
"$bin" rgb-align registered.darkroom color-stack.fits auto
"$bin" rgb-align manual.fits color-stack.fits -1.25 0.5 2 -0.25
```

- **Numerical reference:** five manual RGBA planes, including signed HDR, partial alpha, transparent holes and boundary samples, matched an independent float64 bilinear sampler within `rtol=2e-6` and `atol=1e-6`. Green, alpha and fully hidden destination pixels remained bit-exact; existing outputs and source hashes were unchanged.
- **Automatic measurement:** the integer synthetic field recovered `[-3, 2, 2, -1]` exactly. A fractional field measured `[1.40394, -2.35398, -3.20617, 1.69390]` against `[1.4, -2.35, -3.2, 1.7]`, with maximum offset error 0.00617 px and residual channel mismatch reduced to 3.60% of the input. Flat, one-dimensional and unrelated-channel controls were rejected without output. A separate opaque subject inside a large `alpha=1e-6` textured surround retained the subject's known offsets, a uniform `alpha=0.5` field preserved the same fractional correction, and 7.25/7.50/7.75 px corrections were accepted after refinement while 8.00/8.25 px remained rejected.
- **Real structure:** copying one plane from the 1335 × 993 M13 sample and the 1440 × 960 landscape, then injecting known red/blue translations, recovered `[4, -2, -3, 1]` exactly and reproduced the reference interior bit-for-bit. The unmodified M13 FITS and six-layer M13 project both measured zero correction.
- **Editor and Web:** offscreen tests cover manual step invalidation, featureless input, compact layouts, selection-protected pixels, cancellation, commit and undo/redo. Nonzero offsets on a constant image or an all-zero selection leave both preview and commit clean, without a draft, dirty flag or history entry. A 2560 × 1440 fractional-shift scene with a soft selection produced a preview byte-identical to the full-resolution commit. Chromium measured `[-3, 2, 2, -1]` on an independently synthesized star field; the committed project matched the native manual command byte-for-byte and undo restored the original bytes.
- **Timing:** seven warm launches of `rgb-align ... auto` on the 1335 × 993 M13 FITS took 71.45 ms median (69.24–75.14 ms), including process startup, FITS input, measurement and project output. Every output had the same SHA-256. This is a local end-to-end measurement, not an interactive frame-time or mobile estimate.
- **Limits:** the operation corrects a common translation only, within ±16 original-image pixels. It does not model radial chromatic aberration, rotation or per-star motion. Automatic measurement deliberately rejects weak, ambiguous, periodic and boundary-limited matches; manual offsets remain available. Preview resamples the full-resolution active layer before using the normal display reduction, so large images need additional full-resolution working memory.

## PSD raster-layer exchange

```sh
bin=dist/Darkroom.app/Contents/MacOS/Darkroom
python3 scripts/verify_psd.py --binary "$bin"
python3 scripts/verify_psd_web.py --binary "$bin" --web-dir dist/web
"$bin" convert layered.psd source.darkroom
"$bin" convert exported.psd source.darkroom
```

- **Independent fixtures:** `psd-tools` 1.11.0 generated 8-bit, 16-bit and 32-bit layered PSDs, a layerless composite, a ZIP PSD and a ZIP-with-prediction PSB. The fixtures include Unicode and emoji names, hidden layers, opacity, six blend modes, partial alpha, signed HDR, negative zero, hidden RGB, enabled/disabled masks and consecutive clipped layers. Darkroom imported all six; two export/import rounds preserved layer order, mask samples, clipping and metadata. Existing outputs and malformed inputs were rejected without changing either file.
- **Numerical and visual reference:** 8/16-bit layer samples matched the independent sRGB-to-linear reference within `1.79e-7`; 32-bit layer and mask samples were bit-exact. Recomputed PSD/PSB composites matched the independent scalar oracle, including blend modes, opacity, hidden layers, masks and recursive base-alpha clipping. The verifier reads composite planes directly through `psd-tools` to avoid its high-level read-only/premultiply path.
- **Document integration:** a two-layer project with a tone curve, enabled mask and clipping exported to PSD with only the curve baked, then reimported with identity curves and the mask/clipping intact. Layer name, order, visibility, opacity, blend mode, mask samples and pixels survived; PSD's 8-bit opacity quantization was checked explicitly. Project v3 preserves clipping while v1/v2 remain readable. Offscreen tests keep `psd`, `psb` and the clipping control reachable at 320, 390 and 1280 pixels wide.
- **Chromium:** the release WASM build imported the five-layer ZIP fixture with enabled/disabled masks and consecutive clipped layers, downloaded a `.darkroom` project byte-identical to native conversion, exported both PSD and PSB, and matched native semantics on a second round. Format switching and export left project bytes and dirty state unchanged; no console or page errors were reported. The browser fixture uses 0/255 RGB endpoints to avoid a one-ULP native/WASM `powf` difference while retaining nontrivial alpha, masks, clipping, metadata, blending and ZIP coverage.
- **Local example:** `dist/examples/psd/night-lake.psd` and `night-lake.psb` are 1440 × 960, 32-bit float, two-layer exports of the bundled night-lake project. `psd-tools` reads the Chinese layer names and the independent mask correctly. The companion round-trip project and guide are in the same folder.
- **Limits:** PSD v1 and PSB v2 RGB; 8/16/32-bit decode and 32-bit float encode; RAW/RLE/ZIP/ZIP-prediction. Groups, adjustment layers, smart objects, global/vector or parameterized masks, extra channels and off-canvas layers are rejected. Curves, selections and ICC profiles are not stored as editable PSD objects.

## Clone stamp

Open **工具 → 仿制图章**, pick a source on the active layer, then tap or drag to repair. The source follows the displacement from the initial destination. A new stroke restarts from the picked source, not the previous stroke’s endpoint. These are retouching edits, not replacements for calibration or defect rejection during stacking.

- `scripts/verify_stamp.py --binary dist/Darkroom.app/Contents/MacOS/Darkroom --real m13` compared the unpacked release against an independent NumPy reference. Repeat with `--real photo` for the landscape. The image comparisons were exact in the saved float32 project: 44 pixels changed in M13 and 16 in the landscape. Original file hashes, hidden colors and destination alpha were preserved.
- The reference includes 47 self-checks and separate checks for 22 malformed command lines, no-op strokes, existing outputs, repeated points and backtracking. A radius-five regression on a slanted stroke caught a rounding error at the hard edge. A fully transparent destination must not create an undo step or an output file.
- Native offscreen tests exercised the panel at four viewport sizes, down to 320 × 568. Chromium tested source picking, cancellation, a committed drag and exact undo, including a separate run with 3× CPU throttling. The Web project after the drag matched the native CLI output byte for byte.
- The release-mode document benchmark used a 6000 × 4000 RGBA32F image. After two warm-ups the median of five edits was 50.62 ms for a 12 px dab and 32.99 ms for a 7 px diagonal stroke. These are local timings, not UI latency guarantees. Undo and redo were checked outside the timed region. The stroke scans intersecting rows and creates one active-layer copy only on the first changed pixel; a full layer copy is still required for undo.

## Count-range display and direct opening

The desktop `--open` entry point was exercised with a JPEG, a PNG, full-frame and cropped FITS files, and both layered samples. A missing input or an extra path is rejected. The offscreen editor tests also cover turning automatic display mapping off, keeping it off through edits and undo, and resetting display preferences when the document is replaced.

A 495 × 2001 float32 FITS ramp spanning 1000 to 2000 was opened in Chromium. The test locates the imported image using an opaque grayscale run, excluding the surrounding canvas and inspector. It compared four displayed points against an independent sRGB calculation, toggled to a clipped ordinary view and back, and checked that the session remained clean. Saving preserved the high counts at the sampled positions in the document and in a native FITS export. The automatic decision and the RGB percentiles use the same positions, at most 65,536 per channel. Each block contributes one sample at a deterministic varying offset. This avoids repeatedly selecting only one column of a periodic image. A single float32 sample buffer uses at most 256 KiB, excluding the image and the worker pool. The 95% cut applies to visible samples, not to a full census of large images.

`python3 scripts/verify_display_sampling.py --binary "$bin" --web-dir dist/web` checks 11 periodic FITS inputs, including both sides of the 65,536-pixel boundary, a 64 × 65,536 field and a single column. The packaged CLI matched the exact float32 reference and produced identical bytes on repeat runs. For a pair of 2048 × 1024 images with one exceptional column in 32, the old Web build missed a required stretch and applied an unwanted one. The new build matched all 197,120 interior RGBA pixels per image against the displayed desktop levels export or clipped linear reference, respectively.

In the earlier fixed-stride build, the extracted Web package opened the local six-layer `dist/examples/m13-stars/m13-stack.darkroom`. All 90,000 pixels in a 360 × 250 central test region were clipped in the earlier default view. At that time automatic display mapping placed 89,882 of those red-channel values strictly between 5 and 250. The entire RGB region matched the prior manually stretched view byte for byte. That count measures the screen preview, not astrophotometric accuracy. Disabling and restoring mapping did not alter the 138,977,980-byte project. Cropping yielded the exact 127,263,580-byte native project, and undo restored the original bytes. An independent decoder compared the five source layers and stack to their float32 data. The full-frame export, cropped FITS and 16-bit preview also matched the corresponding desktop CLI outputs. After the sampler changed, the 16-bit display preview was regenerated from `m13-trimmed.fits` with the new `levels` command. Neither the linear files nor the layered project were replaced.

```sh
bin=dist/Darkroom.app/Contents/MacOS/Darkroom
"$bin" --open dist/examples/m13-stars/m13-stack.darkroom
"$bin" --headless --software --open dist/examples/m13-stars/m13-trimmed.fits
```

## Independent FITS and export checks

The six source files come from the [Astropy FITS images tutorial](https://learn.astropy.org/tutorials/FITS-images.html). They are independent of the editor's generated startup image. A test run used Python 3.9.6, Astropy 6.0.1, NumPy 1.26.4, tifffile 2024.8.30 and Playwright 1.60.0. The browser script targets an installed Google Chrome. No downloads take place inside the photo verifier.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r scripts/requirements.txt
python scripts/web_smoke.py --binary dist/Darkroom.app/Contents/MacOS/Darkroom
samples=$(mktemp -d)
base=https://raw.githubusercontent.com/astropy/astropy-data/gh-pages/tutorials/FITS-images
for file in HorseHead.fits M13_blue_000{1,2,3,4,5}.fits; do
    curl -fLsS "$base/$file" -o "$samples/$file" || exit 1
done
python scripts/verify_photos.py "$samples" --binary dist/Darkroom.app/Contents/MacOS/Darkroom
```

Use Bash or Zsh for brace expansion. For an unpackaged native build omit `--binary` after building `target/release/euv-darkroom`. Temporary outputs are isolated. The verifier compares file hashes before and after the run.

| Real input                                                     | Measured result                                                                                                                                                                                                                                                  |
| :------------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Horsehead Nebula, 891 × 893 with an additional table extension | Astropy verified the FITS structure and exact equality of primary-image samples after conversion; maximum absolute difference 0.0. Header cards, WCS and tables are not preserved by this comparison.                                                            |
| M13 blue exposures 0001–0005, 1392 × 1040                      | All five contributed to star-field registration and sigma stacking. The full frame retains coverage in a fourth float32 plane. Reopening the stacked project and exporting it produced the same FITS bytes. The opaque crop was 1335 × 993 starting at (57, 28). |
| Fixed 160 × 160 patch of M13, rows and columns `[40:200]`      | Median of the five input standard deviations: 29.873. Standard deviation of the same output patch: 14.607. This is one patch, not a whole-image SNR or photometric accuracy measurement. Registration, interpolation and rejection can all change the statistic. |
| Export and project recovery                                    | Both levels-adjusted PNGs had 16-bit RGBA headers. The sharpened TIFF decoded as 891 × 893 RGBA uint16 with opaque alpha. Five aligned frames reopened from a project and exported to finite FITS pixels. All six source hashes were unchanged.                  |

A separate one-layer CLI round trip retained the exact sample values `[-1, 3, 17]` and refused to overwrite the existing project. Neither this test nor the M13 run establishes equivalence to proprietary stacking or sharpening software. The Bayer fixtures are generated; the separate recording checks below use external monochrome data. Camera-specific RAW quality remains unverified.

## SER recording windows and stacking

- **Real recordings.** The two 20-frame mono recordings below were decoded with the Siril flag convention. The CLI exported frames 4 and 20 bit-for-bit equal to an independent NumPy float32 normalization. For frames 3–9 with `none mean 1`, maximum absolute error against a float64 mean of the normalized samples was 2.98e-8 (16-bit) and 2.13e-8 (8-bit). In both cases, surface registration, project reopen, a 4-of-8 sigma stack, six-scale sharpening and 16-bit TIFF output succeeded. The check verifies source hashes before and after processing.
- **Bayer.** `verify_ser.py` checks 32 small synthetic recordings across RGGB, GRBG, GBRG and BGGR, two bit depths (12 and 16), both sample byte orders and both flag conventions. The 128 intervals cover the first, middle, last and full selection. A separate RGB fixture checks ordinary import. A single frame is valid for extraction but rejected for stacking.
- **Read volume.** A sparse file test seeks past 4 GiB and checks layer names and pixels. In three Chromium runs a 5,000-frame recording produced two `arrayBuffer` reads of 178 and 8,192 bytes, not a full-file read. The resulting eight-layer project matched the native CLI byte for byte. Browser editing, picker cancellation/reopening and 16-bit PNG export also passed.
- **Reason for the changed noise test.** An independent review found the previous reference averaged a 2 × 2 neighborhood even when registration was off. A unit impulse became four quarter-intensity pixels. The corrected reference averages only the same sensor coordinate across time, keeps the previous tolerance and checks all 24 frames. Independent tests check corners, an isolated star, opposite local shifts, fully transparent samples and rejection of a low-ranked reference. The older M13 patch figure (8.596) included unintended spatial smoothing and is not a like-for-like comparison with the corrected result.

To reproduce from the workspace root, install `scripts/requirements.txt` and use the two PlanetarySystemStacker recordings pinned below. The new local sample `dist/examples/lunar-coverage/lunar-stack.darkroom` uses 16-bit frames 4 through 11 and a 50% quality cut. It stores eight hidden source layers and a visible result. Re-saving gave the same bytes. Its full FITS export, including 1,569 partially covered edge pixels, matched a standalone stack byte for byte.

```sh
bin=dist/Darkroom.app/Contents/MacOS/Darkroom
sources=$(mktemp -d)
base=https://raw.githubusercontent.com/Rolf-Hempel/PlanetarySystemStacker/26e94be05612fce012d1bc0b25930d57232aab17/planetary_system_stacker/Videos
for file in 8bit_mono.ser 16bit_mono.ser; do
    curl --fail --location "$base/$file" -o "$sources/$file"
done
python scripts/verify_ser.py --binary "$bin"
python scripts/verify_ser_captures.py "$sources" --binary "$bin"
"$bin" ser-stack "$sources/lunar-stack.darkroom" "$sources/16bit_mono.ser" 4 11 siril surface sigma 0.5
"$bin" trim "$sources/lunar-trimmed.darkroom" "$sources/lunar-stack.darkroom"
```

## Full-coverage crop and editable stacks

The original 432 × 650 lunar example contained 1,036 pixels with less than full coverage. Rendering the old layered project composited the original frames into those exact pixels, producing a different result from the direct FITS export. New stack operations keep the source layers hidden. Old projects retain the visibility saved by their authors. Reopening and re-saving the previous example reproduced its bytes; its old FITS composite was also preserved.

The document tests exhaustively compare all 512 possible 3 × 3 coverage patterns to a brute-force search. Other cases include a masked HDR layer, disabled masks, panoramas, single rows or columns, empty coverage, fully opaque inputs, undo and redo. An opaque region requires stored alpha and enabled mask coverage equal to one. The scan uses a monotonic stack and does not allocate another full RGBA frame to find the rectangle.

The Chromium test paints a mask on a 1440 × 960 photo, applies the crop through the astronomy panel, and compares the saved 755 × 960 layered document with the native `trim` command. Undo restores the original project byte for byte, including its tone curves and mask. These are checks of the local software renderer and Chromium, not evidence of operation on other physical devices.

The registration sampler now weights colors by alpha and treats taps outside the image as transparent. Bilinear weights are accumulated in double precision before conversion back to float32. Summing in float32 had produced two incorrect interior alpha values of 0.99999994 in the 16-bit sequence. With exact interior coverage restored, its maximum fully covered rectangle changed from 430 × 447 to 430 × 647. The 8-bit sample produced a 966 × 605 rectangle. Both start at (1, 1), counting from zero. Both matched an independent Python check. No epsilon is applied to the crop threshold.

The extracted Web ZIP also opened the 40,436,252-byte nine-layer lunar sample produced by the signed native app. After cropping, it downloaded the same 40,063,292 bytes as the native trimmed project. Undo and save restored the original project byte for byte. A separate row-intersection search on the 16-bit stack found 278,210 pixels in the largest fully covered rectangle, matching the document crop without using the histogram algorithm. The original example remains available separately for backwards-compatibility checks.
