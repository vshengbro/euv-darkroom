use super::*;

/// A validated PSD layer with straight-alpha linear RGBA32F samples.
#[derive(Clone, Debug, Getter)]
pub struct PsdLayer {
    /// User-visible layer name.
    pub(crate) name: String,
    /// Whether the layer is visible when opened.
    #[get(type(copy))]
    pub(crate) visible: bool,
    /// Layer opacity in the inclusive range 0..=1.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Layer fill opacity (`iOpa`) in the inclusive range 0..=1.
    #[get(type(copy))]
    pub(crate) fill_opacity: f32,
    /// Photoshop blend mode.
    #[get(type(copy))]
    pub(crate) blend: PsdBlend,
    /// Full-canvas straight-alpha linear image.
    pub(crate) image: Rgba32FImage,
    /// Optional full-canvas layer mask in the inclusive range 0..=1.
    #[get(skip)]
    pub(crate) mask: Option<Vec<f32>>,
    /// Whether the layer mask affects compositing.
    #[get(type(copy))]
    pub(crate) mask_enabled: bool,
    /// Whether compositing is restricted by the underlying layer alpha.
    #[get(type(copy))]
    pub(crate) clipped: bool,
    /// Layer folder group section divider type (`lsct`).
    #[get(type(copy))]
    pub(crate) section_divider: PsdSectionDivider,
    /// Whether a folder group uses Photoshop Pass Through blending.
    #[get(type(copy))]
    pub(crate) section_pass_through: bool,
}

#[derive(Getter, Setter)]
pub(crate) struct Reader<'a> {
    #[get(pub(crate))]
    #[set(skip)]
    pub(crate) bytes: &'a [u8],
    #[get(pub(crate), type(copy))]
    pub(crate) position: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct PsdDocInfo {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) depth: u16,
    pub(crate) color_mode: u16,
    pub(crate) version: u16,
    pub(crate) compat: bool,
}

pub(crate) struct PsdLayerExtra {
    pub(crate) name: String,
    pub(crate) mask: Option<PsdMaskRecord>,
    pub(crate) fill_opacity: f32,
    pub(crate) section_divider: PsdSectionDivider,
    pub(crate) section_pass_through: bool,
}

pub(crate) struct PsdLayerRecord {
    pub(crate) name: String,
    pub(crate) visible: bool,
    pub(crate) opacity: f32,
    pub(crate) fill_opacity: f32,
    pub(crate) blend: PsdBlend,
    pub(crate) rect: [i32; 4],
    pub(crate) ids: Vec<i16>,
    pub(crate) lengths: Vec<u64>,
    pub(crate) mask: Option<PsdMaskRecord>,
    pub(crate) clipped: bool,
    pub(crate) has_alpha: bool,
    pub(crate) section_divider: PsdSectionDivider,
    pub(crate) section_pass_through: bool,
}

pub(crate) struct PsdMaskRecord {
    pub(crate) samples: Vec<f32>,
    pub(crate) enabled: bool,
    pub(crate) invert: bool,
    pub(crate) rect: [i32; 4],
}
