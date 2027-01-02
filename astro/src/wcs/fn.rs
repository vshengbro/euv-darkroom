use super::*;

/// Projects a pixel coordinate to celestial coordinates via FITS WCS TAN+SIP.
///
/// # Arguments
///
/// - `&WcsSolution` - Validated FITS WCS TAN+SIP plate solution.
/// - `f64` - Horizontal pixel coordinate.
/// - `f64` - Vertical pixel coordinate.
///
/// # Returns
///
/// - `Result<(f64, f64), String>` - Celestial `(ra_deg, dec_deg)` with RA in `[0, 360)` and Dec in `[-90, 90]`.
pub(crate) fn wcs_pixel_to_sky(wcs: &WcsSolution, x: f64, y: f64) -> Result<(f64, f64), String> {
    let _det: f64 = validate_wcs(wcs)?;
    if !x.is_finite() || !y.is_finite() {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    let u: f64 = x - wcs.get_crpix1();
    let v: f64 = y - wcs.get_crpix2();
    let a_coeffs: &[(u32, u32, f64)] = wcs.get_a_coeffs();
    let b_coeffs: &[(u32, u32, f64)] = wcs.get_b_coeffs();
    let u_p: f64 = if a_coeffs.is_empty() {
        u
    } else {
        u + eval_sip_poly(u, v, a_coeffs)
    };
    let v_p: f64 = if b_coeffs.is_empty() {
        v
    } else {
        v + eval_sip_poly(u, v, b_coeffs)
    };
    if !u_p.is_finite() || !v_p.is_finite() {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    let xi_deg: f64 = wcs.get_cd1_1() * u_p + wcs.get_cd1_2() * v_p;
    let eta_deg: f64 = wcs.get_cd2_1() * u_p + wcs.get_cd2_2() * v_p;
    let xi: f64 = xi_deg.to_radians();
    let eta: f64 = eta_deg.to_radians();
    if !xi.is_finite() || !eta.is_finite() {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    let ra0: f64 = wcs.get_crval1().to_radians();
    let dec0: f64 = wcs.get_crval2().to_radians();
    let (sin_d0, cos_d0): (f64, f64) = dec0.sin_cos();
    let xp: f64 = cos_d0 - eta * sin_d0;
    let yp: f64 = xi;
    let zp: f64 = sin_d0 + eta * cos_d0;
    let rho: f64 = xp.hypot(yp);
    let ra_rad: f64 = ra0 + yp.atan2(xp);
    let dec_rad: f64 = zp.atan2(rho);
    let mut ra_deg: f64 = ra_rad.to_degrees().rem_euclid(360.0);
    if ra_deg >= 360.0 {
        ra_deg = 0.0;
    }
    let dec_deg: f64 = dec_rad.to_degrees().clamp(-90.0, 90.0);
    Ok((ra_deg, dec_deg))
}

/// Projects celestial coordinates to pixel coordinates via FITS WCS TAN+SIP.
///
/// # Arguments
///
/// - `&WcsSolution` - Validated FITS WCS TAN+SIP plate solution.
/// - `f64` - Right Ascension in degrees.
/// - `f64` - Declination in degrees, in `-90.0..=90.0`.
///
/// # Returns
///
/// - `Result<(f64, f64), String>` - Pixel `(x, y)` coordinate or projection error.
pub(crate) fn wcs_sky_to_pixel(
    wcs: &WcsSolution,
    ra_deg: f64,
    dec_deg: f64,
) -> Result<(f64, f64), String> {
    let det: f64 = validate_wcs(wcs)?;
    if !ra_deg.is_finite() {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    if !dec_deg.is_finite() || !(-90.0..=90.0).contains(&dec_deg) {
        return Err(String::from(WCS_DEC_ERROR));
    }
    let ra: f64 = ra_deg.to_radians();
    let dec: f64 = dec_deg.to_radians();
    let ra0: f64 = wcs.get_crval1().to_radians();
    let dec0: f64 = wcs.get_crval2().to_radians();
    let (sin_d, cos_d): (f64, f64) = dec.sin_cos();
    let (sin_d0, cos_d0): (f64, f64) = dec0.sin_cos();
    let (sin_da, cos_da): (f64, f64) = (ra - ra0).sin_cos();
    let denom: f64 = sin_d * sin_d0 + cos_d * cos_d0 * cos_da;
    if !denom.is_finite() || denom <= WCS_HORIZON_EPSILON {
        return Err(String::from(WCS_HEMISPHERE_ERROR));
    }
    let xi_deg: f64 = (cos_d * sin_da / denom).to_degrees();
    let eta_deg: f64 = ((sin_d * cos_d0 - cos_d * sin_d0 * cos_da) / denom).to_degrees();
    let u_p: f64 = (wcs.get_cd2_2() * xi_deg - wcs.get_cd1_2() * eta_deg) / det;
    let v_p: f64 = (-wcs.get_cd2_1() * xi_deg + wcs.get_cd1_1() * eta_deg) / det;
    if !u_p.is_finite() || !v_p.is_finite() {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    let a_coeffs: &[(u32, u32, f64)] = wcs.get_a_coeffs();
    let b_coeffs: &[(u32, u32, f64)] = wcs.get_b_coeffs();
    let ap_coeffs: &[(u32, u32, f64)] = wcs.get_ap_coeffs();
    let bp_coeffs: &[(u32, u32, f64)] = wcs.get_bp_coeffs();
    let mut u: f64 = if ap_coeffs.is_empty() {
        u_p
    } else {
        u_p + eval_sip_poly(u_p, v_p, ap_coeffs)
    };
    let mut v: f64 = if bp_coeffs.is_empty() {
        v_p
    } else {
        v_p + eval_sip_poly(u_p, v_p, bp_coeffs)
    };
    if !u.is_finite() || !v.is_finite() {
        return Err(String::from(WCS_SIP_CONVERGE_ERROR));
    }
    if !a_coeffs.is_empty() || !b_coeffs.is_empty() {
        (u, v) = invert_forward_sip(u_p, v_p, u, v, a_coeffs, b_coeffs)?;
    }
    let x: f64 = u + wcs.get_crpix1();
    let y: f64 = v + wcs.get_crpix2();
    if !x.is_finite() || !y.is_finite() {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    Ok((x, y))
}

/// Validates WCS scalar parameters, CD matrix nonsingularity and SIP coefficient tables.
///
/// # Arguments
///
/// - `&WcsSolution` - Plate solution to validate.
///
/// # Returns
///
/// - `Result<f64, String>` - Nonsingular CD matrix determinant or validation error.
pub(crate) fn validate_wcs(wcs: &WcsSolution) -> Result<f64, String> {
    let ref_ok: bool = wcs.get_crval1().is_finite()
        && wcs.get_crval2().is_finite()
        && wcs.get_crpix1().is_finite()
        && wcs.get_crpix2().is_finite();
    let cd_ok: bool = wcs.get_cd1_1().is_finite()
        && wcs.get_cd1_2().is_finite()
        && wcs.get_cd2_1().is_finite()
        && wcs.get_cd2_2().is_finite();
    if !ref_ok || !cd_ok {
        return Err(String::from(WCS_NONFINITE_ERROR));
    }
    if !(-90.0..=90.0).contains(&wcs.get_crval2()) {
        return Err(String::from(WCS_DEC_ERROR));
    }
    let det: f64 = wcs.get_cd1_1() * wcs.get_cd2_2() - wcs.get_cd1_2() * wcs.get_cd2_1();
    if !det.is_finite() || det.abs() <= WCS_DET_EPSILON {
        return Err(String::from(WCS_SINGULAR_CD_ERROR));
    }
    validate_sip_table(wcs.get_a_order(), wcs.get_a_coeffs())?;
    validate_sip_table(wcs.get_b_order(), wcs.get_b_coeffs())?;
    validate_sip_table(wcs.get_ap_order(), wcs.get_ap_coeffs())?;
    validate_sip_table(wcs.get_bp_order(), wcs.get_bp_coeffs())?;
    Ok(det)
}

/// Validates a single SIP polynomial order and its sparse `(p, q, coeff)` term list.
///
/// # Arguments
///
/// - `u32` - Declared polynomial order.
/// - `&[(u32, u32, f64)]` - Sparse polynomial terms.
///
/// # Returns
///
/// - `Result<(), String>` - Unit ok or validation error.
fn validate_sip_table(order: u32, coeffs: &[(u32, u32, f64)]) -> Result<(), String> {
    if order > WCS_MAX_SIP_ORDER {
        return Err(String::from(WCS_SIP_ORDER_ERROR));
    }
    for &(p, q, c) in coeffs {
        if !c.is_finite() || p.saturating_add(q) > order {
            return Err(String::from(WCS_SIP_COEFF_ERROR));
        }
    }
    Ok(())
}

/// Evaluates a sparse bivariate SIP polynomial at relative pixel coordinates `(u, v)`.
///
/// # Arguments
///
/// - `f64` - Horizontal offset `u = x - CRPIX1`.
/// - `f64` - Vertical offset `v = y - CRPIX2`.
/// - `&[(u32, u32, f64)]` - Sparse `(p, q, coeff)` terms with `p + q <= 9`.
///
/// # Returns
///
/// - `f64` - Polynomial distortion value.
pub(crate) fn eval_sip_poly(u: f64, v: f64, coeffs: &[(u32, u32, f64)]) -> f64 {
    let mut u_pow: [f64; 10] = [1.0; 10];
    let mut v_pow: [f64; 10] = [1.0; 10];
    for k in 1..10 {
        u_pow[k] = u_pow[k - 1] * u;
        v_pow[k] = v_pow[k - 1] * v;
    }
    let mut sum: f64 = 0.0;
    for &(p, q, c) in coeffs {
        sum += c * u_pow[p as usize] * v_pow[q as usize];
    }
    sum
}

/// Evaluates a sparse bivariate SIP polynomial together with its analytical partial derivatives.
///
/// # Arguments
///
/// - `f64` - Horizontal offset `u`.
/// - `f64` - Vertical offset `v`.
/// - `&[(u32, u32, f64)]` - Sparse `(p, q, coeff)` terms with `p + q <= 9`.
///
/// # Returns
///
/// - `(f64, f64, f64)` - Tuple `(val, d_val_du, d_val_dv)`.
fn eval_sip_poly_and_derivs(u: f64, v: f64, coeffs: &[(u32, u32, f64)]) -> (f64, f64, f64) {
    let mut u_pow: [f64; 10] = [1.0; 10];
    let mut v_pow: [f64; 10] = [1.0; 10];
    for k in 1..10 {
        u_pow[k] = u_pow[k - 1] * u;
        v_pow[k] = v_pow[k - 1] * v;
    }
    let mut val: f64 = 0.0;
    let mut du: f64 = 0.0;
    let mut dv: f64 = 0.0;
    for &(p, q, c) in coeffs {
        let pu: usize = p as usize;
        let qu: usize = q as usize;
        val += c * u_pow[pu] * v_pow[qu];
        if p > 0 {
            du += c * f64::from(p) * u_pow[pu - 1] * v_pow[qu];
        }
        if q > 0 {
            dv += c * f64::from(q) * u_pow[pu] * v_pow[qu - 1];
        }
    }
    (val, du, dv)
}

/// Inverts forward SIP distortion `(u + f(u,v) = u_p, v + g(u,v) = v_p)` via 2D Newton-Raphson.
///
/// # Arguments
///
/// - `f64` - Target undistorted horizontal offset `u_p`.
/// - `f64` - Target undistorted vertical offset `v_p`.
/// - `f64` - Initial horizontal estimate `u0`.
/// - `f64` - Initial vertical estimate `v0`.
/// - `&[(u32, u32, f64)]` - Forward SIP X polynomial terms.
/// - `&[(u32, u32, f64)]` - Forward SIP Y polynomial terms.
///
/// # Returns
///
/// - `Result<(f64, f64), String>` - Converged `(u, v)` pixel offset or solver error.
pub(crate) fn invert_forward_sip(
    u_p: f64,
    v_p: f64,
    u0: f64,
    v0: f64,
    a_coeffs: &[(u32, u32, f64)],
    b_coeffs: &[(u32, u32, f64)],
) -> Result<(f64, f64), String> {
    let mut u: f64 = u0;
    let mut v: f64 = v0;
    for _ in 0..WCS_SIP_MAX_ITERS {
        let (f_val, df_du, df_dv): (f64, f64, f64) = eval_sip_poly_and_derivs(u, v, a_coeffs);
        let (g_val, dg_du, dg_dv): (f64, f64, f64) = eval_sip_poly_and_derivs(u, v, b_coeffs);
        let res_u: f64 = u + f_val - u_p;
        let res_v: f64 = v + g_val - v_p;
        let err: f64 = res_u.hypot(res_v);
        if !err.is_finite() {
            return Err(String::from(WCS_SIP_CONVERGE_ERROR));
        }
        if err <= WCS_SIP_TOL {
            return Ok((u, v));
        }
        let j11: f64 = 1.0 + df_du;
        let j12: f64 = df_dv;
        let j21: f64 = dg_du;
        let j22: f64 = 1.0 + dg_dv;
        let j_det: f64 = j11 * j22 - j12 * j21;
        if !j_det.is_finite() || j_det.abs() <= 1.0e-18 {
            return Err(String::from(WCS_SIP_CONVERGE_ERROR));
        }
        let step_u: f64 = (j22 * res_u - j12 * res_v) / j_det;
        let step_v: f64 = (-j21 * res_u + j11 * res_v) / j_det;
        u -= step_u;
        v -= step_v;
        if !u.is_finite() || !v.is_finite() {
            return Err(String::from(WCS_SIP_CONVERGE_ERROR));
        }
        if step_u.hypot(step_v) <= WCS_SIP_TOL {
            break;
        }
    }
    let final_u: f64 = u + eval_sip_poly(u, v, a_coeffs) - u_p;
    let final_v: f64 = v + eval_sip_poly(u, v, b_coeffs) - v_p;
    let final_err: f64 = final_u.hypot(final_v);
    if !final_err.is_finite() || final_err > WCS_SIP_VERIFY_TOL {
        return Err(String::from(WCS_SIP_CONVERGE_ERROR));
    }
    Ok((u, v))
}
