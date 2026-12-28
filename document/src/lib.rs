//! darkroom-document
//!
//! Linear-light HDR layer documents, selections, painting, and lossless projects.

mod clone_stamp;
mod codec;
mod document;
mod morphology;
mod paint;
mod raster;

pub use document::{Blend, Document, Edit, GradientShape, Layer, PaintTool, SelectionOp};

pub(crate) use {
    clone_stamp::*,
    document::{
        ERROR_COVERAGE_DIMENSIONS, ERROR_FILTER_DIMENSIONS, ERROR_PROJECT_SIZE,
        ERROR_RECTANGLE_OVERFLOW, ERROR_TRUNCATED, History, IDENTITY_CURVES, MAX_LAYERS,
        MAX_NAME_BYTES, MAX_PIXELS, MAX_PROJECT_BYTES, MAX_STROKE_POINTS, PROJECT_MAGIC,
        PROJECT_VERSION, State, Tone, validate_color, validate_image, validate_name,
    },
    morphology::{SelectionMorphology, morphology_selection},
    paint::*,
    raster::*,
};

pub(crate) use lombok_macros::{Data, Getter};

use {
    image::{
        ImageBuffer, Luma, Rgba, Rgba32FImage,
        imageops::{FilterType, crop_imm, flip_horizontal, flip_vertical, resize, rotate90},
    },
    rayon::prelude::*,
    std::{collections::VecDeque, sync::Arc},
};
