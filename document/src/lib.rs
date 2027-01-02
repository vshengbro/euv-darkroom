//! darkroom-document
//!
//! Linear-light HDR layer documents, selections, painting, retouching, transforms, and lossless projects.

mod brush;
mod cache;
mod clone_stamp;
mod codec;
mod comp;
mod document;
mod effects;
mod lasso;
mod morphology;
mod paint;
mod raster;
mod retouch;
mod smart;
mod text;
mod transform;
mod vector;

pub use {
    brush::{BrushPreset, MixerBrushConfig, TonalRange},
    cache::RenderCacheStats,
    comp::{LayerComp, LayerCompEntry},
    darkroom_core::{BlendMode, ResampleFilter},
    document::{
        Artboard, Blend, BlendIfChannel, BlendIfConfig, ColorScope, CoverageChannel, CoverageStats,
        Document, Edit, GradientShape, GridConfig, GroupMaskOp, GroupProps, Guide,
        GuideOrientation, Layer, LayerGroup, LightMeter, LightStats, PaintTool, SelectionOp,
        SelectionSource, Slice,
    },
    effects::{
        BevelEmbossStyle, ColorOverlayStyle, DropShadowStyle, GlobalLight, GlowStyle,
        GradientOverlayStyle, InnerGlowStyle, InnerShadowStyle, LayerAdjustment, LayerStyle,
        PatternOverlayStyle, SatinStyle, StrokePosition, StrokeStyle,
    },
    lasso::{GradientFillOptions, GradientFillShape, GradientInterpolation, GradientType},
    retouch::{RetouchBrush, StampStrokeConfig},
    smart::{SmartFilter, SmartFilterKind, SmartObject},
    text::{TextAlign, TextLayerData},
    transform::{CanvasAnchor, LiquifyMode, LiquifyStroke},
    vector::{BezierNode, PathBoolOp, ShapeLayer, VectorMask, VectorPath},
};

pub(crate) use {
    brush::*,
    cache::*,
    clone_stamp::*,
    comp::*,
    document::{
        ERROR_COVERAGE_DIMENSIONS, ERROR_FILTER_DIMENSIONS, ERROR_LAYER_INDEX, ERROR_MASK_DENSITY,
        ERROR_PROJECT_SIZE, ERROR_RECTANGLE_OVERFLOW, ERROR_TRUNCATED, HISTORY_INITIAL, History,
        IDENTITY_CURVES, MAX_ARTBOARDS, MAX_FEATHER_RADIUS, MAX_GUIDES, MAX_LAYERS, MAX_NAME_BYTES,
        MAX_PIXELS, MAX_PROJECT_BYTES, MAX_SLICES, MAX_STROKE_POINTS, PROJECT_MAGIC,
        PROJECT_VERSION, PROJECT_VERSION_V4, State, Tone, validate_color, validate_group_hierarchy,
        validate_image, validate_name,
    },
    effects::*,
    lasso::*,
    morphology::{SelectionMorphology, morphology_selection},
    paint::*,
    raster::*,
    retouch::*,
    smart::*,
    text::*,
    transform::*,
    vector::*,
};

pub(crate) use lombok_macros::{Data, Getter, New};

use {
    darkroom_core::{ColorMath, ImageMath, Resampler},
    flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder},
    image::{
        ImageBuffer, Luma, Rgba, Rgba32FImage, RgbaImage,
        imageops::{FilterType, crop_imm, flip_horizontal, flip_vertical, resize, rotate90},
    },
    rayon::prelude::*,
    serde::{Deserialize, Serialize},
    std::{
        array::from_fn,
        collections::{BTreeMap, HashSet, VecDeque},
        f32::consts::{PI, TAU},
        io::{Read, Write},
        mem::{size_of, swap},
        num::{ParseFloatError, ParseIntError},
        sync::{
            Arc, Mutex, MutexGuard, OnceLock,
            atomic::{AtomicU64, AtomicUsize, Ordering},
        },
    },
};
