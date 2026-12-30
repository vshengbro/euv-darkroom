use super::*;

/// Sample a 3D LUT lattice using cinema-standard tetrahedral interpolation.
///
/// # Arguments
///
/// - `&CubeLut` - Parsed 3D lookup table.
/// - `[f32; 3]` - Display-domain input RGB triplet.
///
/// # Returns
///
/// - `[f32; 3]` - Interpolated RGB output triplet.
pub(crate) fn sample_tetrahedral(lut: &CubeLut, rgb: [f32; 3]) -> [f32; 3] {
    let n: usize = lut.get_size();
    let last: f32 = (n - 1) as f32;
    let dmin: [f32; 3] = lut.get_domain_min();
    let dmax: [f32; 3] = lut.get_domain_max();
    let rx: f32 = ((rgb[0] - dmin[0]) / (dmax[0] - dmin[0]).max(1.0e-6)).clamp(0.0, 1.0) * last;
    let gx: f32 = ((rgb[1] - dmin[1]) / (dmax[1] - dmin[1]).max(1.0e-6)).clamp(0.0, 1.0) * last;
    let bx: f32 = ((rgb[2] - dmin[2]) / (dmax[2] - dmin[2]).max(1.0e-6)).clamp(0.0, 1.0) * last;
    let r0: usize = (rx.floor() as usize).min(n - 1);
    let g0: usize = (gx.floor() as usize).min(n - 1);
    let b0: usize = (bx.floor() as usize).min(n - 1);
    let r1: usize = (r0 + 1).min(n - 1);
    let g1: usize = (g0 + 1).min(n - 1);
    let b1: usize = (b0 + 1).min(n - 1);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let table: &[[f32; 3]] = lut.get_table();
    let idx: &dyn Fn(usize, usize, usize) -> [f32; 3] =
        &|r: usize, g: usize, b: usize| table[(b * n + g) * n + r];
    let c000: [f32; 3] = idx(r0, g0, b0);
    let c111: [f32; 3] = idx(r1, g1, b1);
    let (v1, v2, w1, w2, w3): ([f32; 3], [f32; 3], f32, f32, f32) = if fr >= fg {
        if fg >= fb {
            (idx(r1, g0, b0), idx(r1, g1, b0), fr - fg, fg - fb, fb)
        } else if fr >= fb {
            (idx(r1, g0, b0), idx(r1, g0, b1), fr - fb, fb - fg, fg)
        } else {
            (idx(r0, g0, b1), idx(r1, g0, b1), fb - fr, fr - fg, fg)
        }
    } else if fb > fg {
        (idx(r0, g0, b1), idx(r0, g1, b1), fb - fg, fg - fr, fr)
    } else if fb > fr {
        (idx(r0, g1, b0), idx(r0, g1, b1), fg - fb, fb - fr, fr)
    } else {
        (idx(r0, g1, b0), idx(r1, g1, b0), fg - fr, fr - fb, fb)
    };
    let w0: f32 = 1.0 - (w1 + w2 + w3);
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
}

/// Parse three whitespace-separated finite floats from a `.cube` line.
///
/// # Arguments
///
/// - `&str` - Whitespace-delimited float triple.
///
/// # Returns
///
/// - `Result<[f32; 3], String>` - Parsed finite triple or parse error.
pub(crate) fn parse_triple(text: &str) -> Result<[f32; 3], String> {
    let mut iter: SplitWhitespace<'_> = text.split_whitespace();
    let mut out: [f32; 3] = [0.0; 3];
    for slot in &mut out {
        let token: &str = iter.next().ok_or_else(|| ERROR_INVALID_CUBE.to_owned())?;
        let val: f32 = token
            .parse::<f32>()
            .map_err(|_| ERROR_INVALID_CUBE.to_owned())?;
        if !val.is_finite() {
            return Err(ERROR_INVALID_CUBE.to_owned());
        }
        *slot = val;
    }
    if iter.next().is_some() {
        return Err(ERROR_INVALID_CUBE.to_owned());
    }
    Ok(out)
}
