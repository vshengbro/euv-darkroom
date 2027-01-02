//! darkroom-core
//!
//! Shared linear-light math, color spaces, HDR-safe Photoshop blend modes, and premultiplied resampling.

mod blend;
mod color;
mod math;
mod resample;

pub use {blend::*, color::*, math::*, resample::*};

use {
    image::Rgba32FImage,
    lombok_macros::Getter,
    rayon::prelude::{
        IndexedParallelIterator, IntoParallelIterator, ParallelIterator, ParallelSlice,
        ParallelSliceMut,
    },
    serde::{Deserialize, Serialize},
    std::{cmp::Ordering, f32::consts::PI, f64::consts, ptr, sync::OnceLock},
};
