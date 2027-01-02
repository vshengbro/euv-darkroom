//! darkroom-develop
//!
//! Linear-light photography development, commercial color grading, film emulation, optical filters, denoising, lens optics, computational HDR/panorama, display diagnostics, and visual scopes.

mod adjustments;
mod auto;
mod calibration;
mod camera_calibration;
mod creative;
mod denoise;
mod develop;
mod diagnostics;
mod grading;
mod histogram;
mod levels;
mod lut;
mod masking;
mod operations;
mod optics;
mod panorama;
mod pipeline;
mod scopes;
mod spatial;
mod tone_curve;
mod utils;
mod values;

pub use {
    adjustments::*,
    camera_calibration::CameraCalibration,
    creative::FilmStock,
    denoise::{DenoiseMethod, DenoiseProfile, UnsharpMask},
    develop::Develop,
    grading::{
        ChannelMixer, ColorGrade, ColorWheel, ColorWheels, FilmGrain, HslMixer, ToneMapOperator,
    },
    histogram::{LinearRange, RangeSide},
    lut::CubeLut,
    masking::{BrushDab, LocalAdjustment, LocalMask},
    optics::{LensCorrection, PostCropVignette},
    panorama::{PanoramaBlendMode, PanoramaOptions, PanoramaProjection},
    scopes::ImageScopes,
    tone_curve::{ParametricCurve, PointCurve},
};
pub use {
    darkroom_core::{ColorSample, WorkingColorSpace},
    image::{Rgba, Rgba32FImage},
    rayon::prelude::*,
};

pub(crate) use darkroom_core::{ColorMath, ImageMath, ResampleFilter, Resampler};
pub(crate) use lombok_macros::{Data, Getter, Setter};
pub(crate) use rayon::{current_num_threads, join};
pub(crate) use serde::{Deserialize, Serialize};
pub(crate) use std::{
    cmp::Reverse,
    collections::VecDeque,
    f32::consts::{LN_2, LOG2_E, PI},
    fmt::Write,
    mem::swap,
    str::SplitWhitespace,
    sync::OnceLock,
};
pub(crate) use {
    camera_calibration::{SHADOW_TINT_CUTOFF, SHADOW_TINT_GAIN},
    creative::apply_film_stock_pointwise,
    denoise::{guided_filter_plane, guided_filter_with_guide},
    develop::{
        GlobalDevelopParams, build_global_params, develop_global_pixel_into, fast_exp2_clamped,
        grade_is_neutral, neutral_gains,
    },
    grading::{HSL_BAND_CENTERS, apply_tone_map_pixel, organic_film_grain},
    levels::*,
    lut::{
        FAST_LUT_N33_LEN, MAX_LUT_SIZE, MIN_LUT_SIZE, SRGB_LUT_SEGMENTS,
        branchless_lin_to_srgb_unit, branchless_lut_4k_arr, build_baked_3d_lut, fast_lin_to_srgb,
        fast_srgb_to_lin, lin_to_srgb_32_arr, lin_to_srgb_lut, sample_1d_table,
        sample_tet_aligned_33, sample_tet_aligned_33_arr, sample_tetrahedral_norm,
        sanitize_lut_coord, srgb_to_lin_lut,
    },
    optics::solve_linear,
    spatial::*,
    tone_curve::build_curve_tables,
    utils::*,
    values::*,
};
