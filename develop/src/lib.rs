//! darkroom-develop
//!
//! Linear-light photography development, commercial color grading, denoising, lens optics, and visual scopes.

mod adjustments;
mod calibration;
mod camera_calibration;
mod denoise;
mod develop;
mod grading;
mod histogram;
mod levels;
mod lut;
mod masking;
mod operations;
mod optics;
mod scopes;
mod spatial;
mod tone_curve;
mod utils;
mod values;

pub use {
    adjustments::*,
    camera_calibration::CameraCalibration,
    denoise::{DenoiseMethod, DenoiseProfile, UnsharpMask},
    develop::Develop,
    grading::{
        ChannelMixer, ColorGrade, ColorWheel, ColorWheels, FilmGrain, HslMixer, ToneMapOperator,
    },
    histogram::{LinearRange, RangeSide},
    lut::CubeLut,
    masking::{BrushDab, LocalAdjustment, LocalMask},
    optics::{LensCorrection, PostCropVignette},
    scopes::ImageScopes,
    tone_curve::{ParametricCurve, PointCurve},
};
pub use {
    darkroom_core::ColorSample,
    image::{Rgba, Rgba32FImage},
    rayon::prelude::*,
};

pub(crate) use darkroom_core::{ColorMath, ImageMath, ResampleFilter, Resampler};
pub(crate) use lombok_macros::{Data, Getter, Setter};
pub(crate) use rayon::{current_num_threads, join};
pub(crate) use serde::{Deserialize, Serialize};
pub(crate) use std::{
    collections::VecDeque,
    f32::consts::{LOG2_E, PI},
    mem::swap,
    str::SplitWhitespace,
    sync::OnceLock,
};
pub(crate) use {
    denoise::{guided_filter_plane, guided_filter_with_guide},
    levels::*,
    spatial::*,
    utils::*,
    values::*,
};
