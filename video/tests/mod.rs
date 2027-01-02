mod audio;
mod keyframes;
mod retiming;
mod streaming;
mod subtitles;
mod timeline;

use darkroom_core::ColorMath;
use darkroom_develop::{DenoiseMethod, DenoiseProfile, ImageScopes};
use darkroom_video::*;
use image::{Rgba, Rgba32FImage};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use std::{
    env, fs,
    io::Error,
    path::PathBuf,
    process::{Command, ExitStatus, Output},
    time::Instant,
};
use std::{f32::consts::PI, sync::Arc};
