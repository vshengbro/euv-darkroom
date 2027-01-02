/// False-color linear RGB for crushed blacks (`0..2.5 IRE`, purple).
pub(crate) const FC_CRUSHED: [f32; 3] = [0.25, 0.0, 0.65];
/// False-color linear RGB for deep shadows (`2.5..10 IRE`, deep blue).
pub(crate) const FC_DEEP_SHADOW: [f32; 3] = [0.0, 0.05, 0.85];
/// False-color linear RGB for shadows (`10..20 IRE`, cyan-blue).
pub(crate) const FC_SHADOW: [f32; 3] = [0.0, 0.45, 0.90];
/// False-color linear RGB for 18% middle gray (`42..48 IRE`, cinema green).
pub(crate) const FC_MID_GRAY: [f32; 3] = [0.05, 0.80, 0.10];
/// False-color linear RGB for key skin tones (`52..58 IRE`, cinema pink).
pub(crate) const FC_SKIN_KEY: [f32; 3] = [0.95, 0.35, 0.55];
/// False-color linear RGB for bright highlights (`78..92 IRE`, yellow).
pub(crate) const FC_HIGHLIGHT: [f32; 3] = [0.95, 0.85, 0.05];
/// False-color linear RGB for near-clipping highlights (`92..99 IRE`, orange).
pub(crate) const FC_NEAR_CLIP: [f32; 3] = [1.0, 0.35, 0.0];
/// False-color linear RGB for clipped highlights (`>= 99 IRE`, red).
pub(crate) const FC_CLIPPED: [f32; 3] = [1.0, 0.0, 0.0];
/// Stripe half-period in pixels for diagonal broadcast exposure zebra overlays.
pub(crate) const ZEBRA_STRIPE_WIDTH: usize = 4;
/// Bright zebra stripe linear RGB value.
pub(crate) const ZEBRA_LIGHT: [f32; 3] = [1.0, 1.0, 1.0];
/// Dark zebra stripe linear RGB value.
pub(crate) const ZEBRA_DARK: [f32; 3] = [0.04, 0.04, 0.04];
/// Tolerance margin around `[0, 1]` when testing target color-space gamut membership.
pub(crate) const GAMUT_TOLERANCE: f32 = 1.0e-4;
