mod closing;
mod commercial;
mod curves;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
mod movie;
mod replace;
#[cfg(not(target_arch = "wasm32"))]
mod source;
mod studio;
mod studio_ui_w1;
mod studio_ui_w2;
mod studio_ui_w3;
#[cfg(not(target_arch = "wasm32"))]
mod workflow;

#[cfg(not(target_arch = "wasm32"))]
use {
    darkroom_document::{Blend, Document, Edit, GradientShape, Layer, SelectionOp},
    darkroom_formats::{Formats, PsdBlend, PsdLayer},
    darkroom_video::{ClipKind, TimelineProject, VideoClip, VideoSession},
    image::{ColorType, DynamicImage, ImageBuffer, ImageError, Rgba, Rgba32FImage, open},
    std::{
        fs,
        io::{Error, Seek, SeekFrom, Write},
        path::{Path, PathBuf},
    },
    tempfile::{TempDir, tempdir},
};
use {
    euv::{App, DrawCommand, KeyCode, KeyEvent, Modifiers, SystemEvent, WindowEvent, WindowId},
    euv_automation::{
        AutomationError, UiAnomalyFinding, UiAnomalyReport, UiAnomalyRule, UiAutomator, UiSelector,
    },
    euv_darkroom::{Darkroom, Studio},
    serde_json::{Value, from_str, json},
    std::{
        thread::sleep,
        time::{Duration, Instant},
    },
};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use {
    euv::{ResourceIsolationPool, ResourcePriority},
    std::{
        env::{current_exe, var_os},
        process::{Command, ExitStatus, Output},
        sync::mpsc::{self, Receiver, Sender},
    },
};
