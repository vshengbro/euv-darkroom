//! darkroom-video
//!
//! Cross-platform multi-track video editing, Video PS grading, masking, tracking, audio DSP, subtitles and high-speed streaming export engine.

mod audio;
mod cache;
mod effect;
mod interchange;
mod io;
mod mask;
mod project;
mod render;
mod subtitle;
mod track;

pub use {
    audio::*, cache::*, effect::*, io::*, mask::*, project::*, render::*, subtitle::*, track::*,
};

pub use darkroom_core::BlendMode;

use interchange::*;

use darkroom_core::{
    ColorMath, ConnectedComponent, ConnectedComponentsResult, ImageMath, ResampleFilter, Resampler,
    TransferFunction,
};
use darkroom_develop::{
    Adjustments, ColorGrade, CubeLut, DenoiseMethod, DenoiseProfile, Develop, ImageScopes,
    LensCorrection, UnsharpMask,
};
use darkroom_formats::Formats;
use image::{Rgba, Rgba32FImage};
use lombok_macros::{Data, Getter};
use rayon::{join, prelude::*};
use serde::{Deserialize, Serialize};
use serde_json::{from_str, to_string_pretty};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::{
    array::from_fn,
    collections::{BTreeMap, HashMap, VecDeque},
    f64::consts::PI,
    mem::size_of,
    str::SplitWhitespace,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    thread,
};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use std::{
    env,
    io::{Error, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Output, Stdio},
    str::Split,
    sync::Condvar,
    thread::ThreadId,
    time::Instant,
};
