use super::*;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Lighten,
    Darken,
    Difference,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Exclusion,
    Dissolve,
    LinearBurn,
    DarkerColor,
    LinearDodge,
    LighterColor,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
    PassThrough,
}

/// Orientation axis for a document layout [`Guide`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuideOrientation {
    /// Horizontal guide positioned at row `position`.
    Horizontal,
    /// Vertical guide positioned at column `position`.
    Vertical,
}

/// Mask operation applied to a hierarchical [`LayerGroup`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupMaskOp {
    /// Install an all-white mask revealing the entire group.
    RevealAll,
    /// Install an all-black mask hiding the entire group.
    HideAll,
    /// Convert the current selection into the group mask and clear the selection.
    RevealSelection,
    /// Convert the inverse of the current selection into the group mask and clear the selection.
    HideSelection,
    /// Toggle whether the stored group mask participates in compositing.
    Toggle,
    /// Invert every stored sample (`1 - m`) in the group mask.
    Invert,
    /// Delete the stored group mask.
    Remove,
}

/// Internal hierarchical render tree node ordered bottom-to-top.
#[derive(Clone, Debug)]
pub(crate) enum RenderNode {
    /// Single raster, fill, or adjustment layer index in `State::layers`.
    Layer(usize),
    /// Layer group index in `State::groups` with ordered bottom-to-top children.
    Group {
        /// Index of this group in `State::groups`.
        group_idx: usize,
        /// Ordered bottom-to-top child layers and nested subgroups.
        children: Vec<RenderNode>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaintTool {
    Brush,
    Eraser,
    Dodge,
    Burn,
    Mask,
    Reveal,
}

/// Geometry of a soft gradient selection in integer pixel coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GradientShape {
    /// Coverage follows distance projected onto the directed start-to-end segment.
    Linear,
    /// Coverage follows circular distance from the start pixel.
    Radial,
}

/// Extent of a sampled color selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorScope {
    /// Match every eligible pixel in the visible composite.
    All,
    /// Follow strictly positive weights through shared sides, never corners.
    Connected,
}

/// Scalar field inspected separately from the visible composite.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoverageChannel {
    /// Document selection, if present.
    Selection,
    /// Active layer's raw pixel opacity before any layer settings.
    Alpha,
    /// Active layer's white-reveals mask, even when disabled.
    Mask,
}

/// Stored channel of the active layer, independent of compositing settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionSource {
    /// Original alpha, without layer opacity, clipping or the layer mask.
    Alpha,
    /// White-reveals mask, including a disabled one.
    Mask,
}

/// Coverage combination for gradient, color and layer selections.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionOp {
    /// Replace prior coverage.
    Replace,
    /// Keep the greater of prior and new coverage.
    Add,
    /// Multiply prior and new coverage.
    Intersect,
    /// Multiply prior coverage by the inverse of the new coverage.
    Subtract,
}

#[derive(Clone, Debug)]
pub enum Edit {
    Add(String, Rgba32FImage),
    AddMany(Vec<(String, Rgba32FImage)>),
    /// Append the integration result and hide its source layers in one history step.
    Stack(String, Rgba32FImage),
    Align(Vec<Rgba32FImage>),
    Replace(Rgba32FImage),
    /// Replaces the active image or linearly filters its RGB through the selection.
    Filter(Rgba32FImage),
    Select(usize),
    Duplicate,
    Delete,
    Up,
    Down,
    Toggle,
    /// Toggles whether the active layer is clipped to the layer below it.
    ToggleClipping,
    /// Display only the active layer.
    Solo,
    /// Display all layers except the active one, for example the original frames.
    Others,
    Opacity(f32),
    Blend(Blend),
    Rename(String),
    Flatten,
    MergeDown,
    Rotate,
    FlipX,
    FlipY,
    Resize(u32, u32),
    Crop(u32, u32, u32, u32),
    /// Crop all layers to the largest opaque rectangle on the active layer.
    TrimOpaque,
    Rect(u32, u32, u32, u32),
    Ellipse(u32, u32, u32, u32),
    /// Installs soft gradient coverage using integer pixel endpoints and a combination operation.
    GradientSelection((u32, u32), (u32, u32), GradientShape, SelectionOp),
    /// Sample a full-resolution visible pixel. Tolerance and outer falloff are
    /// maximum per-channel differences in straight linear RGB, each in `0..=1`.
    ColorRange((u32, u32), f32, f32, ColorScope, SelectionOp),
    Deselect,
    InvertSelection,
    /// Expands flat selection coverage by an exact closed circular disk.
    ExpandSelection(u32),
    /// Contracts flat selection coverage by an exact closed circular disk.
    ContractSelection(u32),
    /// Keeps original coverage minus the exact circular disk minimum.
    SelectionRim(u32),
    /// Installs owned row-major coverage, optionally intersecting prior coverage.
    Coverage(Vec<f32>, bool),
    /// Selects active-layer linear luminance with optional soft edges and intersection.
    Luminosity(f32, f32, f32, bool),
    /// Stores the exact selection as the active layer's enabled mask and clears it.
    RevealSelection,
    /// Replaces the selection with the active layer's saved mask, even when bypassed.
    LoadMask,
    /// Load a stored layer channel or combine it with the current soft selection.
    LayerSelection(SelectionSource, SelectionOp),
    Mask,
    ClearMask,
    InvertMask,
    LayerMask,
    ToggleMask,
    ReverseMask,
    RemoveMask,
    ApplyMask,
    Curves([[f32; 5]; 4]),
    Move(i32, i32),
    Stroke(Vec<(f32, f32)>, f32, [f32; 4], PaintTool),
    /// Clones original active-layer samples along an integer pixel-center path.
    CloneStamp((u32, u32), Vec<(u32, u32)>, f32, f32, f32),
    Fill([f32; 4]),
    Feather(f32),
    Wand(f32, bool),
    LinearGradient([f32; 4], [f32; 4]),
    RadialGradient([f32; 4], [f32; 4]),
    /// Adds a non-destructive adjustment layer evaluated dynamically during rendering.
    AddAdjustment(String, LayerAdjustment),
    /// Sets or clears the non-destructive adjustment on the active layer.
    SetAdjustment(Option<LayerAdjustment>),
    /// Sets or clears the non-destructive layer style stack on the active layer.
    SetLayerStyle(Option<LayerStyle>),
    /// Toggles transparency lock on the active layer.
    SetLockAlpha(bool),
    /// Toggles pixel edit lock on the active layer.
    SetLockPixels(bool),
    /// Sets fill opacity independently of layer styles in `0..=1`.
    SetFillOpacity(f32),
    /// Sets or clears Blend-If luminance knockout ramps `[black_lo, black_hi, white_lo, white_hi]`.
    SetBlendIf(Option<[f32; 4]>),
    /// Assigns or clears a layer group identifier on the active layer.
    SetGroup(Option<u32>),
    /// Automatically spot-heals a circular blemish at `(x, y)` using surrounding texture.
    SpotHeal((u32, u32), f32, f32),
    /// Gradient-domain seamless healing brush from source origin along a path.
    HealBrush((u32, u32), Vec<(u32, u32)>, f32, f32, f32, bool),
    /// Advanced brush stroke supporting hardness, flow, smudge, blur, sharpen, and sponge.
    RetouchStroke(Vec<(f32, f32)>, f32, f32, f32, [f32; 4], RetouchBrush),
    /// Clone stamp sampling the full visible composite rather than only the active layer.
    CloneStampAll((u32, u32), Vec<(u32, u32)>, f32, f32, f32),
    /// Centered Free Transform (translate, scale, rotate degrees, skew degrees, filter).
    FreeTransform((f64, f64), (f64, f64), f64, (f64, f64), ResampleFilter),
    /// Arbitrary 3x3 perspective homography transform on the active layer.
    PerspectiveTransform([[f64; 3]; 3], ResampleFilter),
    /// Photoshop Liquify displacement brush stroke on the active layer.
    Liquify(Vec<(f32, f32)>, f32, f32, LiquifyMode),
    /// Anchor-aligned Canvas Size change without scaling layer pixels.
    CanvasSize(u32, u32, CanvasAnchor, [f32; 4]),
    /// Premultiplied-alpha Image Size resize with explicit reconstruction filter.
    ResizeFiltered(u32, u32, ResampleFilter),
    /// Freehand or polygonal lasso selection with 4x4 supersampled anti-aliasing.
    Lasso(Vec<(f32, f32)>, SelectionOp),
    /// Coordinate-based Magic Wand selection at `(x, y)`.
    MagicWand((u32, u32), f32, bool, bool, SelectionOp),
    /// Smooths the current selection boundary by the given pixel radius.
    SmoothSelection(u32),
    /// Creates a ring border selection of the given pixel width around the current selection.
    BorderSelection(u32),
    /// Saves the current selection into a named alpha channel.
    SaveChannel(String),
    /// Loads a named saved alpha channel into the selection.
    LoadChannel(String, SelectionOp),
    /// Deletes a named saved alpha channel.
    DeleteChannel(String),
    /// Multi-stop arbitrary gradient fill (start, end, shape, stops, opacity, blend).
    GradientFill(
        (f32, f32),
        (f32, f32),
        GradientFillShape,
        Vec<(f32, [f32; 4])>,
        f32,
        Blend,
    ),
    /// Splits the active layer into a low-frequency color layer and a Linear Light high-frequency texture layer.
    FrequencySeparation(u32),
    /// Refines the active selection along real image edges using a linear-time guided filter (`radius`, `eps`).
    EdgeRefineSelection(u32, f32),
    /// Creates a hierarchical layer group `(name, layer_indices, parent_group_id)`.
    CreateGroup(String, Vec<usize>, Option<u32>),
    /// Dissolves a layer group, reparenting its direct child layers and subgroups to its parent.
    Ungroup(u32),
    /// Updates one or more properties on an existing layer group atomically.
    SetGroupProps(u32, GroupProps),
    /// Toggles the UI expansion disclosure flag on an existing layer group.
    ToggleGroupExpanded(u32),
    /// Creates, modifies, toggles, inverts, or removes a layer group's coverage mask.
    GroupMaskAction(u32, GroupMaskOp),
    /// Sets non-destructive mask density in `0..=1` on the active layer.
    SetMaskDensity(f32),
    /// Sets non-destructive mask feather radius in `0..=512` on the active layer.
    SetMaskFeather(f32),
    /// Sets whether layer-only geometry transforms move the active layer's mask with its pixels.
    SetMaskLinked(bool),
    /// Sets or clears full source + underlying Gray/R/G/B Blend-If configuration on the active layer.
    SetBlendIfConfig(Option<BlendIfConfig>),
    /// Fills the current selection on the active layer using randomized PatchMatch synthesis and Poisson blending.
    ContentAwareFill,
    /// Appends a non-destructive vector shape layer `(name, shape)` rasterized at document dimensions.
    AddShapeLayer(String, ShapeLayer),
    /// Sets or clears the non-destructive resolution-independent vector mask on the active layer.
    SetVectorMask(Option<VectorMask>),
    /// Strokes a cubic Bezier vector path onto the active layer `(path, width, rgba_color)`.
    StrokePath(VectorPath, f32, [f32; 4]),
    /// Converts a closed cubic Bezier vector path into a supersampled soft selection.
    PathToSelection(VectorPath, SelectionOp),
    /// Appends a non-destructive editable text layer `(name, text_data)`.
    AddTextLayer(String, TextLayerData),
    /// Re-renders the active editable text layer with updated typography and copy.
    UpdateTextLayer(TextLayerData),
    /// Permanently rasterizes the active text layer, detaching editable text metadata.
    RasterizeTextLayer,
    /// Wraps the active layer into a non-destructive Smart Object preserving immutable source pixels.
    ConvertToSmartObject,
    /// Appends a re-editable Smart Filter to the active Smart Object layer.
    AddSmartFilter(SmartFilter),
    /// Updates an existing Smart Filter at `index` on the active Smart Object layer.
    UpdateSmartFilter(usize, SmartFilter),
    /// Removes an existing Smart Filter at `index` on the active Smart Object layer.
    RemoveSmartFilter(usize),
    /// Permanently bakes the active Smart Object and its Smart Filters into a standard raster layer.
    RasterizeSmartObject,
    /// Paints a stroke using a commercial [`BrushPreset`] with parallel tiled dab rasterization.
    BrushStroke(Vec<(f32, f32)>, [f32; 4], BrushPreset, RetouchBrush),
    /// Fills pixels matching a seed pixel within tolerance `(seed, color, tolerance, contiguous, opacity, blend)`.
    FloodFill((u32, u32), [f32; 4], f32, bool, f32, Blend),
    /// Paints with a wet paint-reservoir Mixer Brush carrying and blending canvas color.
    MixerBrush(Vec<(f32, f32)>, MixerBrushConfig),
    /// Stamps a repeating tile pattern through a preset brush stroke `(points, preset, w, h, pixels, scale, offset)`.
    PatternStamp(
        Vec<(f32, f32)>,
        BrushPreset,
        u32,
        u32,
        Vec<[f32; 4]>,
        f32,
        (f32, f32),
    ),
    /// Removes background color fringe along semi-transparent or masked edges (`amount` in `0..=1`).
    EdgeDecontaminate(f32),
    /// Runs stroke-seeded OKLab edge-aware region growing selection (`points, radius, op`).
    QuickSelect(Vec<(f32, f32)>, f32, SelectionOp),
    /// Automatically isolates the foreground subject via border-prior saliency and GrabCut/GMM segmentation.
    SelectSubject,
    /// Warps the active layer via a bicubic Catmull-Rom control grid `(cols, rows, control_points, filter)`.
    MeshWarp(u32, u32, Vec<(f32, f32)>, ResampleFilter),
    /// Deforms the active layer via Rigid Moving Least Squares pins `(pins, stiffness, filter)`.
    PuppetWarp(Vec<((f32, f32), (f32, f32))>, f32, ResampleFilter),
    /// Appends a layout alignment guide to the document.
    AddGuide(Guide),
    /// Removes a layout guide at the specified zero-based index.
    RemoveGuide(usize),
    /// Removes all layout guides from the document.
    ClearGuides,
    /// Updates the document grid overlay configuration.
    SetGridConfig(GridConfig),
    /// Appends a named artboard frame to the document.
    AddArtboard(Artboard),
    /// Removes an artboard by its unique positive identifier.
    RemoveArtboard(u32),
    /// Appends an export slice rectangle to the document.
    AddSlice(Slice),
    /// Removes an export slice by its unique positive identifier.
    RemoveSlice(u32),
    /// Toggles non-destructive visibility of the active layer's [`LayerStyle`] without discarding it.
    SetLayerStyleVisible(bool),
    /// Captures current layer visibility, position, and appearance into a named [`LayerComp`].
    SaveLayerComp(String, String, bool, bool, bool),
    /// Restores captured layer states from a named [`LayerComp`].
    ApplyLayerComp(String),
    /// Deletes a named [`LayerComp`] from the document.
    RemoveLayerComp(String),
    /// Selects pixels by perceptual OKLab distance from `target_rgb` with `fuzziness` falloff.
    SelectColorRange([f32; 3], f32, SelectionOp),
    /// Builds a smooth trapezoidal shadow/midtone/highlight luminosity selection mask.
    SelectLuminosityRange(f32, f32, f32, f32, SelectionOp),
    /// Selects sharp in-focus image regions using multi-scale Laplacian/gradient energy.
    SelectFocusArea(f32, f32, SelectionOp),
    /// Applies frequency-separation High Pass filtering centered at `0.5` to the active layer.
    HighPass(f32),
    /// Applies oriented linear Motion Blur (`angle_deg`, `distance`) to the active layer.
    MotionBlur(f32, f32),
    /// Applies spin or zoom Radial Blur (`center`, `amount`, `zoom`) to the active layer.
    RadialBlur((f32, f32), f32, bool),
    /// Applies a 2-channel UV Displacement Map warp `(scale_x, scale_y, wrap, w, h, map_rg)` to the active layer.
    DisplacementMap(f32, f32, bool, u32, u32, Vec<[f32; 2]>),
    /// Applies a multi-stroke commercial Liquify displacement session with explicit resampling filter.
    ApplyLiquify(Vec<LiquifyStroke>, ResampleFilter),
    /// Applies multi-dab aligned or non-aligned Clone Stamp strokes with spacing and source offset.
    CloneStampStroke(Vec<Vec<(f32, f32)>>, StampStrokeConfig),
    /// Applies multi-dab aligned or non-aligned Poisson seamless Healing Brush strokes.
    HealingBrushStroke(Vec<Vec<(f32, f32)>>, StampStrokeConfig),
    /// Applies a pro multi-stop gradient fill supporting OKLab/Linear interpolation and dithering.
    GradientFillPro(GradientFillOptions),
    /// Applies polygonal-bokeh Lens Blur accelerated via 2D FFT convolution `(radius, blades, rotation_deg, specular_brightness, specular_threshold)`.
    LensBlur(f32, u32, f32, f32, f32),
    /// Applies O(1) Van Herk rectangular Minimum morphological filter (`radius` in `0..=64`).
    MinimumFilter(u32),
    /// Applies O(1) Van Herk rectangular Maximum morphological filter (`radius` in `0..=64`).
    MaximumFilter(u32),
    /// Warps the active layer from pixel-center canvas corners `[(0, 0), (w - 1, 0), (w - 1, h - 1), (0, h - 1)]` to `quad` with zero-halo resampling.
    PerspectiveWarp {
        /// Target destination corners `[top_left, top_right, bottom_right, bottom_left]` in pixel-center coordinates (`0..=w-1`, `0..=h-1`).
        quad: [(f32, f32); 4],
        /// Reconstruction resampling kernel.
        filter: ResampleFilter,
    },
    /// Transfers perceptual OKLab luminance and chroma statistics from `reference_layer` onto the active layer.
    MatchColor {
        /// Zero-based index of the reference layer providing target OKLab mean and standard deviation.
        reference_layer: usize,
        /// Luminance transfer multiplier in `0..=2` (`1.0` matches reference luminance).
        luminance: f32,
        /// Color saturation multiplier in `0..=2` (`1.0` matches reference chroma, `0.0` grayscale).
        color_intensity: f32,
        /// Blend back toward original active layer in `0..=1` (`0.0` full match, `1.0` unchanged).
        fade: f32,
    },
}
