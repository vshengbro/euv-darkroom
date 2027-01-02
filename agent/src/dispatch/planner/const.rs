pub(crate) const RATIONALE_PORTRAIT_DENOISE: &str =
    "Preserve fine skin micro-contrast with edge-aware guided filter";
pub(crate) const RATIONALE_PORTRAIT_STUDIO: &str =
    "Separate skin tone and pore texture via radius-4 frequency separation after filmic grading";
pub(crate) const RATIONALE_PRODUCT_CLEAN: &str =
    "Normalize product white/black points via auto_levels followed by crisp edge USM";
pub(crate) const RATIONALE_PRODUCT_WHITE_BG: &str =
    "Lift highlights and whites for pure studio white background with clean guided denoise and USM";
pub(crate) const RATIONALE_CINEMATIC: &str =
    "Apply ACES filmic tone mapping with controlled cinematic contrast";
pub(crate) const RATIONALE_HDR_AGX: &str =
    "Compress HDR highlights cleanly via AgX filmic shoulder and shadow recovery";
pub(crate) const RATIONALE_RAW_LANDSCAPE_HDR: &str =
    "Apply AgX HDR rolloff, optical vignette/CA lens correction and crisp landscape USM";
pub(crate) const RATIONALE_ASTRO_NARROWBAND: &str = "Run polynomial sky subtraction, asinh stretch with star reduction, RL deconvolution and OKLab wavelets";
pub(crate) const RATIONALE_ASTRO_PLANETARY: &str = "Correct atmospheric RGB dispersion, apply Richardson-Lucy PSF deconvolution and 4-scale OKLab wavelets";
pub(crate) const RATIONALE_BATCH_WEB_EXPORT: &str = "Normalize levels, resize via Lanczos3 for web delivery bounds and apply crisp sRGB output sharpening";
pub(crate) const RATIONALE_PRINT_SOFT_PROOF: &str =
    "Lift deep shadow floor, apply filmic paper-gamut rolloff and ink-spread output sharpening";
pub(crate) const RATIONALE_FOCUS_MACRO_STACK: &str = "Merge focus-bracketed layers via sharpness pyramid, denoise gently and apply high-pass micro-detail";
pub(crate) const RATIONALE_FOCUS_MACRO_SINGLE: &str = "Apply guided micro-denoise and high-pass clarity polish (multi-layer focus merge activates on >=2 layers)";
pub(crate) const RATIONALE_SOCIAL_THUMBNAILS: &str =
    "Boost thumbnail contrast/vibrance/USM and resize cleanly to target social aspect dimensions";
