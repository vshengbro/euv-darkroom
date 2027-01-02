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
pub(crate) const RATIONALE_FILM_PORTRA_PORTRAIT: &str = "Run single-pass fused portrait tone shaping, Kodak Portra 400 emulation and subtle highlight Orton glow";
pub(crate) const RATIONALE_ASTRO_SHO_NARROWBAND: &str = "Blend narrowband channels into SHO/HOO palette, apply adaptive Auto-STF stretch and SCNR green neutralization";
pub(crate) const RATIONALE_VIDEO_AUTO_JUMPCUT: &str = "Detect hard scene transitions, split primary clip at editorial cut timestamps and apply clean ACES punch";
pub(crate) const RATIONALE_VIDEO_GRID_2X2: &str = "Arrange multi-camera clips into an atomic 2x2 quadrant grid layout and balance primary feed grade";
pub(crate) const RATIONALE_RAW_TO_DNG_ARCHIVE: &str = "Neutralize scene white balance, preserve linear highlight headroom via fused pass and archive to 16-bit Linear DNG";
pub(crate) const K_STOCK_PLAN: &str = "stock";
pub(crate) const K_OIII_LAYER_IDX_PLAN: &str = "oiii_layer_index";
pub(crate) const K_SII_LAYER_IDX_PLAN: &str = "sii_layer_index";
pub(crate) const K_PALETTE_PLAN: &str = "palette";
pub(crate) const K_HA_WEIGHT_PLAN: &str = "ha_weight";
pub(crate) const K_OIII_WEIGHT_PLAN: &str = "oiii_weight";
pub(crate) const K_SII_WEIGHT_PLAN: &str = "sii_weight";
pub(crate) const K_CONTINUUM_SCALE_PLAN: &str = "continuum_scale";
pub(crate) const K_SCNR_AMOUNT_PLAN: &str = "scnr_amount";
pub(crate) const K_PRESERVE_STAR_COLOR_PLAN: &str = "preserve_star_color";
pub(crate) const K_TARGET_BG_PLAN: &str = "target_background";
pub(crate) const K_SHADOWS_CLIP_PLAN: &str = "shadows_clip";
pub(crate) const K_LINKED_PLAN: &str = "linked";
pub(crate) const K_CHANNEL_PLAN: &str = "channel";
pub(crate) const K_SAMPLE_FPS_PLAN: &str = "sample_fps";
pub(crate) const K_TIMESTAMPS_PLAN: &str = "timestamps";
pub(crate) const K_CLIP_IDS_PLAN: &str = "clip_ids";
pub(crate) const K_LAYOUT_PLAN: &str = "layout";
pub(crate) const K_PERCENTILE_PLAN: &str = "percentile";
pub(crate) const K_INHERIT_META_PLAN: &str = "inherit_source_metadata";
pub(crate) const V_PORTRA_400_PLAN: &str = "portra_400";
pub(crate) const V_SHO_HUBBLE_PLAN: &str = "ShoHubble";
pub(crate) const V_HOO_BICOLOR_PLAN: &str = "HooBicolor";
pub(crate) const V_GREEN_PLAN: &str = "Green";
pub(crate) const V_AVERAGE_NEUTRAL_PLAN: &str = "AverageNeutral";
pub(crate) const V_GRID_2X2_PLAN: &str = "Grid2x2";
pub(crate) const V_NONE_PLAN: &str = "none";
pub(crate) const V_DNG_ARCHIVE_CP: &str = "dng_archive_master";
