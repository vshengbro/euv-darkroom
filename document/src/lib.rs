//! darkroom-document
//!
//! Linear-light HDR layer documents, selections, painting, retouching, transforms, and lossless projects.

mod clone_stamp;
mod codec;
mod document;
mod effects;
mod lasso;
mod morphology;
mod paint;
mod raster;
mod retouch;
mod transform;

pub use {
    darkroom_core::{BlendMode, ResampleFilter},
    document::{
        Blend, BlendIfChannel, BlendIfConfig, ColorScope, CoverageChannel, CoverageStats, Document,
        Edit, GradientShape, GroupMaskOp, GroupProps, Layer, LayerGroup, LightMeter, LightStats,
        PaintTool, SelectionOp, SelectionSource,
    },
    effects::{
        BevelEmbossStyle, ColorOverlayStyle, DropShadowStyle, GlobalLight, GlowStyle,
        GradientOverlayStyle, InnerGlowStyle, InnerShadowStyle, LayerAdjustment, LayerStyle,
        PatternOverlayStyle, SatinStyle, StrokePosition, StrokeStyle,
    },
    lasso::GradientFillShape,
    retouch::RetouchBrush,
    transform::{CanvasAnchor, LiquifyMode},
};

pub(crate) use {
    clone_stamp::*,
    document::{
        ERROR_COVERAGE_DIMENSIONS, ERROR_FILTER_DIMENSIONS, ERROR_MASK_DENSITY, ERROR_PROJECT_SIZE,
        ERROR_RECTANGLE_OVERFLOW, ERROR_TRUNCATED, HISTORY_INITIAL, History, IDENTITY_CURVES,
        MAX_LAYERS, MAX_NAME_BYTES, MAX_PIXELS, MAX_PROJECT_BYTES, MAX_STROKE_POINTS,
        PROJECT_MAGIC, PROJECT_VERSION, PROJECT_VERSION_V4, State, Tone, validate_color,
        validate_group_hierarchy, validate_image, validate_name,
    },
    effects::*,
    lasso::*,
    morphology::{SelectionMorphology, morphology_selection},
    paint::*,
    raster::*,
    retouch::*,
    transform::*,
};

pub(crate) use lombok_macros::{Data, Getter, New};

use {
    darkroom_core::{ColorMath, Resampler},
    flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder},
    image::{
        ImageBuffer, Luma, Rgba, Rgba32FImage, RgbaImage,
        imageops::{FilterType, crop_imm, flip_horizontal, flip_vertical, resize, rotate90},
    },
    rayon::prelude::*,
    serde::{Deserialize, Serialize},
    std::{
        collections::{BTreeMap, VecDeque},
        f32::consts::{PI, TAU},
        io::{Read, Write},
        mem::swap,
        num::{ParseFloatError, ParseIntError},
        sync::Arc,
    },
};
