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
}

#[derive(Getter, Setter)]
pub(crate) struct Reader<'a> {
    #[get(pub(crate))]
    #[set(skip)]
    pub(crate) bytes: &'a [u8],
    #[get(pub(crate), type(copy))]
    pub(crate) position: usize,
}

pub(crate) struct PsdLayerRecord {
    pub(crate) name: String,
    pub(crate) visible: bool,
    pub(crate) opacity: f32,
    pub(crate) blend: PsdBlend,
    pub(crate) rect: [i32; 4],
    pub(crate) ids: Vec<i16>,
    pub(crate) lengths: Vec<u64>,
    pub(crate) mask: Option<PsdMaskRecord>,
    pub(crate) clipped: bool,
    pub(crate) has_alpha: bool,
}

pub(crate) struct PsdMaskRecord {
    pub(crate) samples: Vec<f32>,
    pub(crate) enabled: bool,
    pub(crate) invert: bool,
    pub(crate) rect: [i32; 4],
}
