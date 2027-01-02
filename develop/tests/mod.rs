mod adjustments;
mod auto_hdr;
mod calibration;
mod calibration_r24;
mod commercial;
mod creative_fused;
mod develop;
mod diagnostics_lut;
mod filmic;
mod fuzz_hardening;
mod histogram;
mod levels;
mod masking;
mod operations;
mod panorama;
mod perf;
mod wave4;
mod wave5;

use darkroom_core::ColorMath;
use darkroom_develop::*;
use image::{Rgba, Rgba32FImage};
#[cfg(not(debug_assertions))]
use std::env;
use std::{
    f32::consts::PI,
    hint::black_box,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

static BENCH_LOCK: Mutex<()> = Mutex::new(());

fn solid(width: u32, height: u32, rgb: [f32; 3], alpha: f32) -> Rgba32FImage {
    let pixel: Rgba<f32> = Rgba([rgb[0], rgb[1], rgb[2], alpha]);
    Rgba32FImage::from_pixel(width, height, pixel)
}

fn close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}"
    );
}
