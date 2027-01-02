mod align;
mod calibration;
mod channel_shift;
mod color_cal;
mod combine;
mod commercial;
mod dispersion;
mod local_norm;
mod luma_wavelets;
mod mosaic;
mod perf;
mod selection;
mod stack;
mod starless;
mod stretch;
mod wavelets;

use darkroom_astro::*;
use image::{Rgba, Rgba32FImage, metadata::Cicp};
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    time::Instant,
};
