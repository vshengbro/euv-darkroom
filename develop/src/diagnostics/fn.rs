use super::*;

/// Map one scene-linear RGB pixel to its broadcast/cinema False Color IRE diagnostic RGB value.
///
/// # Arguments
///
/// - `[f32; 3]` - Linear sRGB pixel triplet.
///
/// # Returns
///
/// - `[f32; 3]` - Diagnostic linear RGB color representing the IRE exposure zone.
pub(crate) fn false_color_ire_pixel(rgb: [f32; 3]) -> [f32; 3] {
    if !rgb[0].is_finite() || !rgb[1].is_finite() || !rgb[2].is_finite() {
        return FC_CLIPPED;
    }
    let peak: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
    let luma: f32 = ColorMath::luminance([rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)]);
    if peak >= 1.0 || luma >= 1.0 {
        return FC_CLIPPED;
    }
    if luma <= 0.0 {
        return FC_CRUSHED;
    }
    let ire: f32 = ColorMath::linear_to_srgb(luma.clamp(0.0, 1.0)) * 100.0;
    if ire < 2.5 {
        FC_CRUSHED
    } else if ire < 10.0 {
        FC_DEEP_SHADOW
    } else if ire < 20.0 {
        FC_SHADOW
    } else if (42.0..48.0).contains(&ire) {
        FC_MID_GRAY
    } else if (52.0..58.0).contains(&ire) {
        FC_SKIN_KEY
    } else if ire >= 99.0 {
        FC_CLIPPED
    } else if ire >= 92.0 {
        FC_NEAR_CLIP
    } else if ire >= 78.0 {
        FC_HIGHLIGHT
    } else {
        let gray: f32 = luma.clamp(0.0, 1.0);
        [gray, gray, gray]
    }
}
