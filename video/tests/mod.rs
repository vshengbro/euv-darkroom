mod audio;
mod dcut_parity;
mod effects;
mod fuzz_hardening;
mod interchange;
mod keyframes;
mod nle_pro;
mod retiming;
mod scene_audio;
mod streaming;
mod subtitles;
mod timeline;
mod transitions;
mod wave4_audio_fuzz;
mod wave4_cache_fx;
mod wave5_audio_beats;
mod wave5_cinema_delivery;
mod wave6_core_synergy;
mod wave6_nle_finishing;
mod wave7_multiproj;

use darkroom_core::ColorMath;
use darkroom_develop::{Adjustments, DenoiseMethod, DenoiseProfile, Develop, ImageScopes};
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
use std::{
    f32::consts::PI,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
};
