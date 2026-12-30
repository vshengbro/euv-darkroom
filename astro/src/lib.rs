//! darkroom-astro
//!
//! Linear-light imaging services for Darkroom.

mod api;
mod channel_shift;
mod combine;
mod comet;
mod deconvolution;
mod derotation;
mod dispersion;
mod drizzle;
mod luma_wavelets;
mod masters;
mod registration;
mod selection;
mod wavelets;

pub use api::*;
pub use darkroom_core::ResampleFilter;

pub(crate) use api::r#const::*;

use darkroom_core::{ColorMath, Resampler};
use image::{Rgb, Rgb32FImage, Rgba, Rgba32FImage};
use lombok_macros::Data;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
