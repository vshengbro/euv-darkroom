//! euv-darkroom
//!
//! A native, linear-light photography studio for planetary and landscape work.
#[cfg(not(target_arch = "wasm32"))]
mod batch;
mod board;
#[cfg(target_arch = "wasm32")]
mod browser;
mod canvas;
mod controls;
mod curves;
mod files;
mod shell;
#[cfg(not(target_arch = "wasm32"))]
mod source;
mod widgets;

#[cfg(target_arch = "wasm32")]
pub use browser::WebStudio;
pub use shell::{Darkroom, Studio};

#[cfg(not(target_arch = "wasm32"))]
use source::*;

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use rfd::FileDialog;
use {
    board::*,
    canvas::*,
    controls::*,
    darkroom_astro::{Astro, Combine, Registration, StackOptions, StackResult},
    darkroom_develop::{Adjustments, Develop},
    darkroom_document::{Blend, Document, Edit, GradientShape, Layer, PaintTool, SelectionOp},
    darkroom_formats::{Formats, PsdBlend, PsdLayer, SerWindow},
    euv::*,
    euv_ui::*,
    files::*,
    image::{Rgba, Rgba32FImage, RgbaImage},
    lombok_macros::Data,
    shell::*,
    std::{
        array::from_fn,
        cell::Cell,
        f32::consts::TAU,
        mem::take,
        num::ParseIntError,
        path::{Path, PathBuf},
        rc::Rc,
        sync::{
            Arc,
            mpsc::{self, Receiver, SyncSender, TryRecvError},
        },
        vec::IntoIter,
    },
    widgets::*,
};
#[cfg(target_arch = "wasm32")]
use {
    js_sys::{Array, Uint8Array},
    wasm_bindgen::{JsCast, prelude::*},
    wasm_bindgen_futures::{JsFuture, spawn_local},
    web_sys::{
        self, Blob, Element, EventTarget, File, FileList, HtmlAnchorElement, HtmlInputElement, Url,
        Window, window,
    },
};
#[cfg(target_arch = "wasm32")]
type WebDocument = web_sys::Document;
#[cfg(target_arch = "wasm32")]
type WebEvent = web_sys::Event;
#[cfg(not(target_arch = "wasm32"))]
use {
    rayon::current_num_threads,
    std::{
        fs::{self, File},
        hint::black_box,
        io::{self, Read, Seek, SeekFrom, Write},
        slice::from_ref,
        str::Split,
        time::Instant,
    },
    tempfile::{NamedTempFile, PersistError},
};
