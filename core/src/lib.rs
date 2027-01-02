//! darkroom-core
//!
//! Shared linear-light math, color spaces, HDR-safe Photoshop blend modes, and premultiplied resampling.

mod blend;
mod color;
mod concurrency;
mod math;
mod resample;

pub use {blend::*, color::*, concurrency::*, math::*, resample::*};

use {
    image::Rgba32FImage,
    lombok_macros::{Data, Getter, Setter},
    rayon::{
        ThreadPool, ThreadPoolBuilder,
        prelude::{
            IndexedParallelIterator, IntoParallelIterator, IntoParallelRefIterator,
            ParallelIterator, ParallelSlice, ParallelSliceMut,
        },
    },
    serde::{Deserialize, Serialize},
    std::{
        array,
        cell::RefCell,
        cmp::Ordering,
        collections::HashMap,
        f32::consts::PI,
        f64::consts,
        fmt::{self, Debug, Formatter},
        hash::{BuildHasher, Hash, Hasher},
        ptr,
        sync::{
            Arc, Condvar, Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard,
            atomic::{self, AtomicU64, AtomicUsize},
        },
        thread::{self, AccessError},
    },
};
