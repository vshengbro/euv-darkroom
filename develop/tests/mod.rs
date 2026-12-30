mod adjustments;
mod calibration;
mod commercial;
mod develop;
mod histogram;
mod levels;
mod operations;

use darkroom_develop::*;
use image::{Rgba, Rgba32FImage};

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
