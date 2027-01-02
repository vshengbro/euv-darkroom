mod closing;
mod commercial;
mod curves;
mod milestone10_certification;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
mod movie;
mod multiproject_studio;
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
    darkroom_agent::ToolCatalog,
    darkroom_document::{Blend, Document, Edit, GradientShape, Layer, SelectionOp},
    darkroom_formats::{Formats, PsdBlend, PsdLayer},
    darkroom_video::{ClipKind, TimelineProject, VideoClip, VideoSession, WorkspaceCacheStats},
    image::{ColorType, DynamicImage, ImageBuffer, ImageError, Rgba, Rgba32FImage, open},
    std::{
        fs,
        io::{Error, Seek, SeekFrom, Write},
        path::{Path, PathBuf},
    },
    tempfile::{TempDir, tempdir},
};
use {
    euv::{
        App, DrawCommand, FrameStats, KeyCode, KeyEvent, Modifiers, SystemEvent, WindowEvent,
        WindowId,
    },
    euv_automation::{
        AiLayoutNode, AiRect, AutomationError, UiAnomalyFinding, UiAnomalyReport, UiAnomalyRule,
        UiAutomator, UiE2eFlowV1, UiE2eLocator, UiE2eRecorder, UiE2eReplayer, UiE2eResultV1,
        UiE2eTargetV1, UiE2eVerdict, UiSelector, VerifyProtocolReportV1, VerifySuiteFilter,
        VerifyVerdict,
    },
    euv_darkroom::{Darkroom, Studio},
    serde_json::{Value, from_str, json, to_string_pretty},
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
