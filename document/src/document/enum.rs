use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

/// Coverage combination used when installing a gradient selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionOp {
    /// Replace prior coverage with the gradient.
    Replace,
    /// Keep the greater of prior and gradient coverage.
    Add,
    /// Multiply prior and gradient coverage.
    Intersect,
    /// Multiply prior coverage by the inverse gradient.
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
}
