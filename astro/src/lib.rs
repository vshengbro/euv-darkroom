//! darkroom-astro
//!
//! Linear-light imaging services for Darkroom.

mod api;
mod calibration;
mod channel_shift;
mod color_cal;
mod combine;
mod comet;
mod deconvolution;
mod derotation;
mod dispersion;
mod drizzle;
mod local_norm;
mod lucky;
mod luma_wavelets;
mod masters;
mod mosaic;
mod narrowband;
mod psf_deconv;
mod registration;
mod selection;
mod starless;
mod stretch;
mod tilt;
mod wavelets;

pub use api::*;
pub use darkroom_core::ResampleFilter;

pub(crate) use api::r#const::*;

use darkroom_core::{ColorMath, Resampler};
use image::{Rgba, Rgba32FImage};
use lombok_macros::Data;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, f32::consts::TAU, mem::swap};
