use super::*;

/// Small epsilon guarding division in HDR dodge, burn, and divide modes.
pub(crate) const BLEND_EPSILON: f32 = 1.0e-6;
/// Upper finite magnitude cap for HDR divide blend results.
pub(crate) const BLEND_DIVIDE_CAP: f32 = 65536.0;
/// Ordered list of all 27 Photoshop-compatible blend modes.
pub(crate) const ALL_BLEND_MODES: [BlendMode; 27] = [
    BlendMode::Normal,
    BlendMode::Dissolve,
    BlendMode::Darken,
    BlendMode::Multiply,
    BlendMode::ColorBurn,
    BlendMode::LinearBurn,
    BlendMode::DarkerColor,
    BlendMode::Lighten,
    BlendMode::Screen,
    BlendMode::ColorDodge,
    BlendMode::LinearDodge,
    BlendMode::LighterColor,
    BlendMode::Overlay,
    BlendMode::SoftLight,
    BlendMode::HardLight,
    BlendMode::VividLight,
    BlendMode::LinearLight,
    BlendMode::PinLight,
    BlendMode::HardMix,
    BlendMode::Difference,
    BlendMode::Exclusion,
    BlendMode::Subtract,
    BlendMode::Divide,
    BlendMode::Hue,
    BlendMode::Saturation,
    BlendMode::Color,
    BlendMode::Luminosity,
];
/// Ordered list of all 28 group blend modes including PassThrough.
pub(crate) const ALL_GROUP_BLEND_MODES: [BlendMode; 28] = [
    BlendMode::PassThrough,
    BlendMode::Normal,
    BlendMode::Dissolve,
    BlendMode::Darken,
    BlendMode::Multiply,
    BlendMode::ColorBurn,
    BlendMode::LinearBurn,
    BlendMode::DarkerColor,
    BlendMode::Lighten,
    BlendMode::Screen,
    BlendMode::ColorDodge,
    BlendMode::LinearDodge,
    BlendMode::LighterColor,
    BlendMode::Overlay,
    BlendMode::SoftLight,
    BlendMode::HardLight,
    BlendMode::VividLight,
    BlendMode::LinearLight,
    BlendMode::PinLight,
    BlendMode::HardMix,
    BlendMode::Difference,
    BlendMode::Exclusion,
    BlendMode::Subtract,
    BlendMode::Divide,
    BlendMode::Hue,
    BlendMode::Saturation,
    BlendMode::Color,
    BlendMode::Luminosity,
];
/// Key name for normal blend mode.
pub(crate) const KEY_NORMAL: &str = "normal";
/// Key name for dissolve blend mode.
pub(crate) const KEY_DISSOLVE: &str = "dissolve";
/// Key name for darken blend mode.
pub(crate) const KEY_DARKEN: &str = "darken";
/// Key name for multiply blend mode.
pub(crate) const KEY_MULTIPLY: &str = "multiply";
/// Key name for color burn blend mode.
pub(crate) const KEY_COLOR_BURN: &str = "color_burn";
/// Key name for linear burn blend mode.
pub(crate) const KEY_LINEAR_BURN: &str = "linear_burn";
/// Key name for darker color blend mode.
pub(crate) const KEY_DARKER_COLOR: &str = "darker_color";
/// Key name for lighten blend mode.
pub(crate) const KEY_LIGHTEN: &str = "lighten";
/// Key name for screen blend mode.
pub(crate) const KEY_SCREEN: &str = "screen";
/// Key name for color dodge blend mode.
pub(crate) const KEY_COLOR_DODGE: &str = "color_dodge";
/// Key name for linear dodge blend mode.
pub(crate) const KEY_LINEAR_DODGE: &str = "linear_dodge";
/// Key name for lighter color blend mode.
pub(crate) const KEY_LIGHTER_COLOR: &str = "lighter_color";
/// Key name for overlay blend mode.
pub(crate) const KEY_OVERLAY: &str = "overlay";
/// Key name for soft light blend mode.
pub(crate) const KEY_SOFT_LIGHT: &str = "soft_light";
/// Key name for hard light blend mode.
pub(crate) const KEY_HARD_LIGHT: &str = "hard_light";
/// Key name for vivid light blend mode.
pub(crate) const KEY_VIVID_LIGHT: &str = "vivid_light";
/// Key name for linear light blend mode.
pub(crate) const KEY_LINEAR_LIGHT: &str = "linear_light";
/// Key name for pin light blend mode.
pub(crate) const KEY_PIN_LIGHT: &str = "pin_light";
/// Key name for hard mix blend mode.
pub(crate) const KEY_HARD_MIX: &str = "hard_mix";
/// Key name for difference blend mode.
pub(crate) const KEY_DIFFERENCE: &str = "difference";
/// Key name for exclusion blend mode.
pub(crate) const KEY_EXCLUSION: &str = "exclusion";
/// Key name for subtract blend mode.
pub(crate) const KEY_SUBTRACT: &str = "subtract";
/// Key name for divide blend mode.
pub(crate) const KEY_DIVIDE: &str = "divide";
/// Key name for hue blend mode.
pub(crate) const KEY_HUE: &str = "hue";
/// Key name for saturation blend mode.
pub(crate) const KEY_SATURATION: &str = "saturation";
/// Key name for color blend mode.
pub(crate) const KEY_COLOR: &str = "color";
/// Key name for luminosity blend mode.
pub(crate) const KEY_LUMINOSITY: &str = "luminosity";
/// Key name for pass-through group blend mode.
pub(crate) const KEY_PASS_THROUGH: &str = "pass_through";
