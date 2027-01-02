pub(crate) const K_STARS_SESSION_ID: &str = "stars_session_id";
pub(crate) const K_STARS_LAYER_INDEX: &str = "stars_layer_index";
pub(crate) const K_ADD_STARS_LAYER: &str = "add_stars_layer";
pub(crate) const K_CHANNEL: &str = "channel";
pub(crate) const K_STRETCH_FACTOR: &str = "stretch_factor";
pub(crate) const K_BLACK_POINT: &str = "black_point";
pub(crate) const K_MIDTONES: &str = "midtones";
pub(crate) const K_NEUTRALIZE_BG: &str = "neutralize_background";
pub(crate) const K_NEUTRALIZE_LIMIT: &str = "neutralize_upper_limit";
pub(crate) const K_REF_SESSION_ID: &str = "reference_session_id";
pub(crate) const K_REF_LAYER_INDEX: &str = "reference_layer_index";
pub(crate) const K_ESTIMATE_PSF: &str = "estimate_psf";
pub(crate) const K_PSF_DETECT_SIGMA: &str = "psf_detect_sigma";
pub(crate) const K_ESTIMATED_PSF: &str = "estimated_psf";
pub(crate) const K_ANALYZE_ONLY: &str = "analyze_only";
pub(crate) const K_ALIGNMENT_POINTS: &str = "alignment_points";
pub(crate) const K_AP_COUNT: &str = "ap_count";
pub(crate) const V_STARS_LAYER_NAME: &str = "Stars";
pub(crate) const ERR_STARS_SOURCE: &str =
    "requires stars_session_id or valid stars_layer_index for astro.recompose_stars";
pub(crate) const ERR_REF_SOURCE: &str =
    "requires reference_session_id or valid reference_layer_index for astro.local_normalize";
pub(crate) const K_STACKED_SESSION_ID: &str = "stacked_session_id";
pub(crate) const K_LOW_REJECTION_SESSION_ID: &str = "low_rejection_session_id";
pub(crate) const K_HIGH_REJECTION_SESSION_ID: &str = "high_rejection_session_id";
pub(crate) const K_HA_SESSION_ID: &str = "ha_session_id";
pub(crate) const K_OIII_SESSION_ID: &str = "oiii_session_id";
pub(crate) const K_SII_SESSION_ID: &str = "sii_session_id";
pub(crate) const K_RGB_SESSION_ID: &str = "rgb_session_id";
pub(crate) const K_OIII_LAYER_INDEX: &str = "oiii_layer_index";
pub(crate) const K_SII_LAYER_INDEX: &str = "sii_layer_index";
pub(crate) const K_RGB_LAYER_INDEX: &str = "rgb_layer_index";
pub(crate) const K_PALETTE: &str = "palette";
pub(crate) const PREFIX_REJECT_LOW: &str = "astro-reject-low-";
pub(crate) const PREFIX_REJECT_HIGH: &str = "astro-reject-high-";
pub(crate) const ERR_DUPLICATE_REJECTION_IDS: &str =
    "stacked, low_rejection_session_id and high_rejection_session_id must be distinct";
