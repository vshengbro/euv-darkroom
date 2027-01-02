use super::*;

/// Reprojects overlapping WCS-solved FITS panels onto a shared tangent plane with feathered seams.
///
/// # Arguments
///
/// - `&[(&Rgba32FImage, &WcsSolution)]` - Non-empty slice of `(panel_image, panel_wcs)` pairs.
/// - `&WcsMosaicOptions` - Optional target WCS, output dimensions, feathering, background matching and filter.
///
/// # Returns
///
/// - `Result<(Rgba32FImage, WcsSolution), String>` - Reprojected mosaic image and output plate solution.
pub(crate) fn reproject_wcs_mosaic(
    panels: &[(&Rgba32FImage, &WcsSolution)],
    options: &WcsMosaicOptions,
) -> Result<(Rgba32FImage, WcsSolution), String> {
    if panels.is_empty() {
        return Err(String::from(WCS_MOSAIC_EMPTY_ERROR));
    }
    let feather_px: f32 = options.get_feather_px();
    if !feather_px.is_finite() || !(4.0..=512.0).contains(&feather_px) {
        return Err(String::from(WCS_MOSAIC_FEATHER_ERROR));
    }
    let mut panel_dets: Vec<f64> = Vec::with_capacity(panels.len());
    for &(img, panel_wcs) in panels {
        let (pw, ph): (u32, u32) = img.dimensions();
        if pw < 2 || ph < 2 {
            return Err(String::from(WCS_MOSAIC_PANEL_SIZE_ERROR));
        }
        let len: usize = pw as usize * ph as usize * 4;
        if !img.as_raw()[..len].iter().all(|v: &f32| v.is_finite()) {
            return Err(String::from(WCS_MOSAIC_FINITE_ERROR));
        }
        let det: f64 = wcs::validate_wcs(panel_wcs)?;
        panel_dets.push(det);
    }
    let (out_wcs, out_w, out_h): (WcsSolution, u32, u32) =
        resolve_output_canvas(panels, &panel_dets, options)?;
    let _out_det: f64 = wcs::validate_wcs(&out_wcs)?;
    let out_basis: TangentBasis = tangent_basis(out_wcs.get_crval1(), out_wcs.get_crval2());
    let out_has_sip: bool =
        !out_wcs.get_a_coeffs().is_empty() || !out_wcs.get_b_coeffs().is_empty();
    let ow: usize = out_w as usize;
    let oh: usize = out_h as usize;
    let mut projs: Vec<PanelProj<'_>> = Vec::with_capacity(panels.len());
    for (idx, &(img, panel_wcs)) in panels.iter().enumerate() {
        let (pw, ph): (u32, u32) = img.dimensions();
        let (min_x, max_x, min_y, max_y): (usize, usize, usize, usize) =
            panel_output_bbox(pw, ph, panel_wcs, &out_wcs, ow, oh);
        let p_count: usize = pw as usize * ph as usize;
        projs.push(PanelProj {
            pixels: &img.as_raw().as_chunks::<4>().0[..p_count],
            width: pw as usize,
            height: ph as usize,
            wcs: panel_wcs,
            inv_det: 1.0 / panel_dets[idx],
            basis: tangent_basis(panel_wcs.get_crval1(), panel_wcs.get_crval2()),
            has_fwd_sip: !panel_wcs.get_a_coeffs().is_empty()
                || !panel_wcs.get_b_coeffs().is_empty(),
            has_inv_sip: !panel_wcs.get_ap_coeffs().is_empty()
                || !panel_wcs.get_bp_coeffs().is_empty(),
            min_x,
            max_x,
            min_y,
            max_y,
            bg_offset: [0.0; 3],
        });
    }
    if options.get_match_background() && projs.len() > 1 {
        let offsets: Vec<[f64; 3]> =
            solve_background_offsets(&projs, &out_wcs, out_basis, out_has_sip, ow, oh);
        for (proj, off) in projs.iter_mut().zip(offsets) {
            proj.bg_offset = off;
        }
    }
    let resample: ResampleFilter = options.get_resample();
    let inv_feather: f64 = 1.0 / f64::from(feather_px);
    let mut output: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..ow * oh];
    let max_f32: f64 = f64::from(f32::MAX);
    dst_px
        .par_chunks_mut(ow)
        .enumerate()
        .for_each(|(oy, out_row): (usize, &mut [[f32; 4]])| {
            let oy_f: f64 = oy as f64;
            for (ox, slot) in out_row.iter_mut().enumerate() {
                let ox_f: f64 = ox as f64;
                let ray: [f64; 3] = output_pixel_ray(&out_wcs, out_basis, out_has_sip, ox_f, oy_f);
                let mut sum_rgb: [f64; 3] = [0.0; 3];
                let mut sum_w: f64 = 0.0;
                let mut max_alpha: f32 = 0.0;
                for proj in &projs {
                    let in_box: bool = oy >= proj.min_y
                        && oy <= proj.max_y
                        && ox >= proj.min_x
                        && ox <= proj.max_x;
                    if !in_box {
                        continue;
                    }
                    let Some((px, py)) = ray_to_panel_pixel(proj, ray) else {
                        continue;
                    };
                    let pw_lim: f64 = (proj.width - 1) as f64;
                    let ph_lim: f64 = (proj.height - 1) as f64;
                    let in_panel: bool = px >= 0.0 && px <= pw_lim && py >= 0.0 && py <= ph_lim;
                    if !in_panel {
                        continue;
                    }
                    let sampled: [f32; 4] = surface_align::sample_rgba_filtered(
                        proj.pixels,
                        proj.width,
                        proj.height,
                        px,
                        py,
                        resample,
                    );
                    if sampled[3] <= 0.0 {
                        continue;
                    }
                    let edge: f64 = px.min(pw_lim - px).min(py).min(ph_lim - py).max(0.0);
                    let u: f64 = (edge * inv_feather).clamp(0.0, 1.0);
                    let smooth: f64 = (u * u * (3.0 - 2.0 * u)).max(1.0e-4);
                    let weight: f64 = smooth * f64::from(sampled[3].clamp(0.0, 1.0));
                    for ch in 0..3 {
                        let val: f64 = f64::from(sampled[ch]) + proj.bg_offset[ch];
                        sum_rgb[ch] += val * weight;
                    }
                    sum_w += weight;
                    if sampled[3] > max_alpha {
                        max_alpha = sampled[3];
                    }
                }
                if sum_w > 0.0 {
                    let inv_w: f64 = 1.0 / sum_w;
                    *slot = [
                        (sum_rgb[0] * inv_w).clamp(-max_f32, max_f32) as f32,
                        (sum_rgb[1] * inv_w).clamp(-max_f32, max_f32) as f32,
                        (sum_rgb[2] * inv_w).clamp(-max_f32, max_f32) as f32,
                        max_alpha.clamp(0.0, 1.0),
                    ];
                } else {
                    *slot = [0.0; 4];
                }
            }
        });
    Ok((output, out_wcs))
}

/// Projects celestial catalog objects onto image pixel coordinates with local angular scale.
///
/// # Arguments
///
/// - `&WcsSolution` - Validated FITS WCS TAN+SIP plate solution.
/// - `u32` - Image width in pixels (`> 0`).
/// - `u32` - Image height in pixels (`> 0`).
/// - `&[SkyCatalogEntry]` - Celestial catalog entries to project.
///
/// # Returns
///
/// - `Result<Vec<AnnotatedObject>, String>` - Same-hemisphere projected annotations or error.
pub(crate) fn project_catalog_objects(
    wcs_sol: &WcsSolution,
    width: u32,
    height: u32,
    entries: &[SkyCatalogEntry],
) -> Result<Vec<AnnotatedObject>, String> {
    if width == 0 || height == 0 {
        return Err(String::from(WCS_CATALOG_DIM_ERROR));
    }
    let det: f64 = wcs::validate_wcs(wcs_sol)?;
    let fallback_scale: f64 = det.abs().sqrt() * 3600.0;
    let w_f64: f64 = f64::from(width);
    let h_f64: f64 = f64::from(height);
    let mut results: Vec<AnnotatedObject> = Vec::with_capacity(entries.len());
    for entry in entries {
        let ra: f64 = entry.get_ra_deg();
        let dec: f64 = entry.get_dec_deg();
        let rad_arcmin: f64 = entry.get_radius_arcmin();
        let valid_coords: bool = ra.is_finite()
            && dec.is_finite()
            && (-90.0..=90.0).contains(&dec)
            && rad_arcmin.is_finite()
            && rad_arcmin >= 0.0;
        if !valid_coords {
            return Err(String::from(WCS_CATALOG_ENTRY_ERROR));
        }
        let Ok((px, py)) = wcs::wcs_sky_to_pixel(wcs_sol, ra, dec) else {
            continue;
        };
        let scale: f64 = local_arcsec_per_px(wcs_sol, px, py, fallback_scale);
        let radius_px: f64 = if scale > 1.0e-12 {
            (rad_arcmin * 60.0) / scale
        } else {
            0.0
        };
        let in_bounds: bool = px >= 0.0 && px < w_f64 && py >= 0.0 && py < h_f64;
        results.push(AnnotatedObject {
            id: entry.get_id().clone(),
            name: entry.get_name().clone(),
            x: px,
            y: py,
            radius_px,
            arcsec_per_px: scale,
            in_bounds,
            magnitude: entry.get_magnitude(),
        });
    }
    Ok(results)
}

/// Resolves output WCS and canvas dimensions from options or auto-fitted spherical bounds.
///
/// # Arguments
///
/// - `&[(&Rgba32FImage, &WcsSolution)]` - Validated input panels.
/// - `&[f64]` - Precomputed CD determinants for each panel.
/// - `&WcsMosaicOptions` - Mosaic configuration.
///
/// # Returns
///
/// - `Result<(WcsSolution, u32, u32), String>` - Output `(wcs, width, height)` or error.
fn resolve_output_canvas(
    panels: &[(&Rgba32FImage, &WcsSolution)],
    dets: &[f64],
    options: &WcsMosaicOptions,
) -> Result<(WcsSolution, u32, u32), String> {
    let req_w: u32 = options.get_output_width();
    let req_h: u32 = options.get_output_height();
    let mut base_wcs: WcsSolution = if let Some(user_wcs) = options.try_get_output_wcs() {
        let _d: f64 = wcs::validate_wcs(user_wcs)?;
        user_wcs.clone()
    } else {
        auto_center_tan_wcs(panels, dets)?
    };
    if req_w > 0 || req_h > 0 {
        let valid_dims: bool = req_w >= 2
            && req_h >= 2
            && req_w <= WCS_MOSAIC_MAX_DIM
            && req_h <= WCS_MOSAIC_MAX_DIM
            && u64::from(req_w) * u64::from(req_h) <= WCS_MOSAIC_MAX_PIXELS;
        if !valid_dims {
            return Err(String::from(WCS_MOSAIC_BOUNDS_ERROR));
        }
        return Ok((base_wcs, req_w, req_h));
    }
    let mut min_x: f64 = f64::INFINITY;
    let mut max_x: f64 = f64::NEG_INFINITY;
    let mut min_y: f64 = f64::INFINITY;
    let mut max_y: f64 = f64::NEG_INFINITY;
    for &(img, panel_wcs) in panels {
        let (pw, ph): (u32, u32) = img.dimensions();
        for (px, py) in panel_border_points(pw, ph) {
            let (ra, dec): (f64, f64) = wcs::wcs_pixel_to_sky(panel_wcs, px, py)?;
            let (ox, oy): (f64, f64) = wcs::wcs_sky_to_pixel(&base_wcs, ra, dec)
                .map_err(|_: String| String::from(WCS_MOSAIC_HEMISPHERE_ERROR))?;
            min_x = min_x.min(ox);
            max_x = max_x.max(ox);
            min_y = min_y.min(oy);
            max_y = max_y.max(oy);
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return Err(String::from(WCS_MOSAIC_BOUNDS_ERROR));
    }
    let x0: f64 = min_x.floor();
    let y0: f64 = min_y.floor();
    let span_x: f64 = max_x.ceil() - x0 + 1.0;
    let span_y: f64 = max_y.ceil() - y0 + 1.0;
    if span_x < 2.0
        || span_y < 2.0
        || span_x > f64::from(WCS_MOSAIC_MAX_DIM)
        || span_y > f64::from(WCS_MOSAIC_MAX_DIM)
    {
        return Err(String::from(WCS_MOSAIC_BOUNDS_ERROR));
    }
    let out_w: u32 = span_x as u32;
    let out_h: u32 = span_y as u32;
    if u64::from(out_w) * u64::from(out_h) > WCS_MOSAIC_MAX_PIXELS {
        return Err(String::from(WCS_MOSAIC_BOUNDS_ERROR));
    }
    if options.try_get_output_wcs().is_none() {
        let new_crpix1: f64 = base_wcs.get_crpix1() - x0;
        let new_crpix2: f64 = base_wcs.get_crpix2() - y0;
        base_wcs.set_crpix1(new_crpix1).set_crpix2(new_crpix2);
    }
    Ok((base_wcs, out_w, out_h))
}

/// Constructs an auto-centered North-up East-left TAN plate solution from panel sky footprints.
///
/// # Arguments
///
/// - `&[(&Rgba32FImage, &WcsSolution)]` - Input panels and WCS solutions.
/// - `&[f64]` - Precomputed CD determinants.
///
/// # Returns
///
/// - `Result<WcsSolution, String>` - Auto-centered TAN plate solution or hemisphere error.
fn auto_center_tan_wcs(
    panels: &[(&Rgba32FImage, &WcsSolution)],
    dets: &[f64],
) -> Result<WcsSolution, String> {
    let mut sum_vec: [f64; 3] = [0.0; 3];
    for &(img, panel_wcs) in panels {
        let (pw, ph): (u32, u32) = img.dimensions();
        let max_x: f64 = (pw - 1) as f64;
        let max_y: f64 = (ph - 1) as f64;
        for gy in 0..5_usize {
            let py: f64 = max_y * (gy as f64 / 4.0);
            for gx in 0..5_usize {
                let px: f64 = max_x * (gx as f64 / 4.0);
                let (ra, dec): (f64, f64) = wcs::wcs_pixel_to_sky(panel_wcs, px, py)?;
                let v: [f64; 3] = sky_to_unit_vec(ra, dec);
                sum_vec[0] += v[0];
                sum_vec[1] += v[1];
                sum_vec[2] += v[2];
            }
        }
    }
    let norm: f64 =
        (sum_vec[0] * sum_vec[0] + sum_vec[1] * sum_vec[1] + sum_vec[2] * sum_vec[2]).sqrt();
    if !norm.is_finite() || norm <= 1.0e-9 {
        return Err(String::from(WCS_MOSAIC_HEMISPHERE_ERROR));
    }
    let cx: f64 = sum_vec[0] / norm;
    let cy: f64 = sum_vec[1] / norm;
    let cz: f64 = sum_vec[2] / norm;
    let ra0: f64 = cy.atan2(cx).to_degrees().rem_euclid(360.0);
    let dec0: f64 = cz.atan2(cx.hypot(cy)).to_degrees().clamp(-90.0, 90.0);
    let mut scales: Vec<f32> = dets.iter().map(|&d: &f64| d.abs().sqrt() as f32).collect();
    let med_scale: f64 = f64::from(ImageMath::quantile_plane_fast(&scales, &[0.5])[0]).max(1.0e-9);
    scales.clear();
    let mut wcs_out: WcsSolution = WcsSolution::default();
    wcs_out
        .set_crval1(ra0)
        .set_crval2(dec0)
        .set_crpix1(0.0)
        .set_crpix2(0.0)
        .set_cd1_1(-med_scale)
        .set_cd1_2(0.0)
        .set_cd2_1(0.0)
        .set_cd2_2(med_scale);
    Ok(wcs_out)
}

/// Computes the inclusive output pixel bounding box covered by one panel.
///
/// # Arguments
///
/// - `u32` - Panel width.
/// - `u32` - Panel height.
/// - `&WcsSolution` - Panel WCS.
/// - `&WcsSolution` - Output mosaic WCS.
/// - `usize` - Output canvas width.
/// - `usize` - Output canvas height.
///
/// # Returns
///
/// - `(usize, usize, usize, usize)` - Inclusive `(min_x, max_x, min_y, max_y)` bounds.
fn panel_output_bbox(
    pw: u32,
    ph: u32,
    panel_wcs: &WcsSolution,
    out_wcs: &WcsSolution,
    out_w: usize,
    out_h: usize,
) -> (usize, usize, usize, usize) {
    let mut min_x: f64 = f64::INFINITY;
    let mut max_x: f64 = f64::NEG_INFINITY;
    let mut min_y: f64 = f64::INFINITY;
    let mut max_y: f64 = f64::NEG_INFINITY;
    for (px, py) in panel_border_points(pw, ph) {
        if let Ok((ra, dec)) = wcs::wcs_pixel_to_sky(panel_wcs, px, py)
            && let Ok((ox, oy)) = wcs::wcs_sky_to_pixel(out_wcs, ra, dec)
        {
            min_x = min_x.min(ox);
            max_x = max_x.max(ox);
            min_y = min_y.min(oy);
            max_y = max_y.max(oy);
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return (0, out_w.saturating_sub(1), 0, out_h.saturating_sub(1));
    }
    let lo_x: usize = (min_x.floor() - 2.0).clamp(0.0, (out_w - 1) as f64) as usize;
    let hi_x: usize = (max_x.ceil() + 2.0).clamp(0.0, (out_w - 1) as f64) as usize;
    let lo_y: usize = (min_y.floor() - 2.0).clamp(0.0, (out_h - 1) as f64) as usize;
    let hi_y: usize = (max_y.ceil() + 2.0).clamp(0.0, (out_h - 1) as f64) as usize;
    (lo_x, hi_x, lo_y, hi_y)
}

/// Samples perimeter coordinates around a panel border for footprint projection.
///
/// # Arguments
///
/// - `u32` - Panel width.
/// - `u32` - Panel height.
///
/// # Returns
///
/// - `Vec<(f64, f64)>` - Perimeter `(x, y)` coordinates covering all four edges.
fn panel_border_points(pw: u32, ph: u32) -> Vec<(f64, f64)> {
    let max_x: f64 = (pw - 1) as f64;
    let max_y: f64 = (ph - 1) as f64;
    let steps: usize = WCS_BORDER_SAMPLES;
    let inv: f64 = 1.0 / steps as f64;
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(steps * 4 + 1);
    for i in 0..=steps {
        let t: f64 = i as f64 * inv;
        pts.push((max_x * t, 0.0));
        pts.push((max_x * t, max_y));
        pts.push((0.0, max_y * t));
        pts.push((max_x, max_y * t));
    }
    pts
}

/// Builds the exact orthonormal celestial tangent-plane basis `(center, east, north)`.
///
/// # Arguments
///
/// - `f64` - Reference Right Ascension in degrees.
/// - `f64` - Reference Declination in degrees.
///
/// # Returns
///
/// - `TangentBasis` - Right-handed 3D basis matching FITS TAN `(xi, eta)` sign conventions.
fn tangent_basis(ra0_deg: f64, dec0_deg: f64) -> TangentBasis {
    let (sin_a, cos_a): (f64, f64) = ra0_deg.to_radians().sin_cos();
    let (sin_d, cos_d): (f64, f64) = dec0_deg.to_radians().sin_cos();
    TangentBasis {
        center: [cos_d * cos_a, cos_d * sin_a, sin_d],
        east: [-sin_a, cos_a, 0.0],
        north: [-sin_d * cos_a, -sin_d * sin_a, cos_d],
    }
}

/// Converts celestial `(ra_deg, dec_deg)` to a 3D unit vector on the celestial sphere.
///
/// # Arguments
///
/// - `f64` - Right Ascension in degrees.
/// - `f64` - Declination in degrees.
///
/// # Returns
///
/// - `[f64; 3]` - Cartesian unit vector `(x, y, z)`.
fn sky_to_unit_vec(ra_deg: f64, dec_deg: f64) -> [f64; 3] {
    let (sin_a, cos_a): (f64, f64) = ra_deg.to_radians().sin_cos();
    let (sin_d, cos_d): (f64, f64) = dec_deg.to_radians().sin_cos();
    [cos_d * cos_a, cos_d * sin_a, sin_d]
}

/// Computes the unnormalized 3D celestial ray corresponding to output pixel `(ox, oy)`.
///
/// # Arguments
///
/// - `&WcsSolution` - Output mosaic plate solution.
/// - `TangentBasis` - Precomputed output tangent basis.
/// - `bool` - Whether the output WCS contains forward SIP terms.
/// - `f64` - Output horizontal pixel coordinate.
/// - `f64` - Output vertical pixel coordinate.
///
/// # Returns
///
/// - `[f64; 3]` - Celestial direction vector along the line of sight.
fn output_pixel_ray(
    out_wcs: &WcsSolution,
    basis: TangentBasis,
    has_sip: bool,
    ox: f64,
    oy: f64,
) -> [f64; 3] {
    let u: f64 = ox - out_wcs.get_crpix1();
    let v: f64 = oy - out_wcs.get_crpix2();
    let (u_p, v_p): (f64, f64) = if has_sip {
        let du: f64 = wcs::eval_sip_poly(u, v, out_wcs.get_a_coeffs());
        let dv: f64 = wcs::eval_sip_poly(u, v, out_wcs.get_b_coeffs());
        (u + du, v + dv)
    } else {
        (u, v)
    };
    let xi: f64 = (out_wcs.get_cd1_1() * u_p + out_wcs.get_cd1_2() * v_p).to_radians();
    let eta: f64 = (out_wcs.get_cd2_1() * u_p + out_wcs.get_cd2_2() * v_p).to_radians();
    [
        basis.center[0] + xi * basis.east[0] + eta * basis.north[0],
        basis.center[1] + xi * basis.east[1] + eta * basis.north[1],
        basis.center[2] + xi * basis.east[2] + eta * basis.north[2],
    ]
}

/// Projects a 3D celestial ray directly into a panel's pixel coordinates with optional SIP inversion.
///
/// # Arguments
///
/// - `&PanelProj<'_>` - Precomputed panel tangent basis, CD matrix and SIP tables.
/// - `[f64; 3]` - Celestial direction ray from the output tangent plane.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Exact `(px, py)` coordinate in the panel, or `None` behind the horizon.
fn ray_to_panel_pixel(proj: &PanelProj<'_>, ray: [f64; 3]) -> Option<(f64, f64)> {
    let denom: f64 = ray[0] * proj.basis.center[0]
        + ray[1] * proj.basis.center[1]
        + ray[2] * proj.basis.center[2];
    if !denom.is_finite() || denom <= WCS_HORIZON_EPS {
        return None;
    }
    let inv_d: f64 = 1.0 / denom;
    let xi_rad: f64 =
        (ray[0] * proj.basis.east[0] + ray[1] * proj.basis.east[1] + ray[2] * proj.basis.east[2])
            * inv_d;
    let eta_rad: f64 = (ray[0] * proj.basis.north[0]
        + ray[1] * proj.basis.north[1]
        + ray[2] * proj.basis.north[2])
        * inv_d;
    let xi_deg: f64 = xi_rad.to_degrees();
    let eta_deg: f64 = eta_rad.to_degrees();
    let u_p: f64 = (proj.wcs.get_cd2_2() * xi_deg - proj.wcs.get_cd1_2() * eta_deg) * proj.inv_det;
    let v_p: f64 = (-proj.wcs.get_cd2_1() * xi_deg + proj.wcs.get_cd1_1() * eta_deg) * proj.inv_det;
    if !u_p.is_finite() || !v_p.is_finite() {
        return None;
    }
    let (u, v): (f64, f64) = if proj.has_fwd_sip {
        let init_u: f64 = if proj.has_inv_sip {
            u_p + wcs::eval_sip_poly(u_p, v_p, proj.wcs.get_ap_coeffs())
        } else {
            u_p
        };
        let init_v: f64 = if proj.has_inv_sip {
            v_p + wcs::eval_sip_poly(u_p, v_p, proj.wcs.get_bp_coeffs())
        } else {
            v_p
        };
        wcs::invert_forward_sip(
            u_p,
            v_p,
            init_u,
            init_v,
            proj.wcs.get_a_coeffs(),
            proj.wcs.get_b_coeffs(),
        )
        .ok()?
    } else if proj.has_inv_sip {
        (
            u_p + wcs::eval_sip_poly(u_p, v_p, proj.wcs.get_ap_coeffs()),
            v_p + wcs::eval_sip_poly(u_p, v_p, proj.wcs.get_bp_coeffs()),
        )
    } else {
        (u_p, v_p)
    };
    let px: f64 = u + proj.wcs.get_crpix1();
    let py: f64 = v + proj.wcs.get_crpix2();
    if px.is_finite() && py.is_finite() {
        Some((px, py))
    } else {
        None
    }
}

/// Computes per-panel additive RGB background offsets anchored to panel zero across overlaps.
///
/// # Arguments
///
/// - `&[PanelProj<'_>]` - Precomputed panel projections.
/// - `&WcsSolution` - Output mosaic plate solution.
/// - `TangentBasis` - Output tangent basis.
/// - `bool` - Whether the output WCS has forward SIP terms.
/// - `usize` - Output mosaic width.
/// - `usize` - Output mosaic height.
///
/// # Returns
///
/// - `Vec<[f64; 3]>` - Additive RGB sky pedestal adjustments per panel.
fn solve_background_offsets(
    projs: &[PanelProj<'_>],
    out_wcs: &WcsSolution,
    out_basis: TangentBasis,
    out_has_sip: bool,
    out_w: usize,
    out_h: usize,
) -> Vec<[f64; 3]> {
    let n: usize = projs.len();
    let mut offsets: Vec<[f64; 3]> = vec![[0.0; 3]; n];
    let mut settled: Vec<bool> = vec![false; n];
    settled[0] = true;
    for _ in 1..n {
        let mut best_target: Option<usize> = None;
        let mut best_count: usize = 0;
        let mut best_delta: [f64; 3] = [0.0; 3];
        for cand in 1..n {
            if settled[cand] {
                continue;
            }
            for anchor in 0..n {
                if !settled[anchor] {
                    continue;
                }
                let x0: usize = projs[cand].min_x.max(projs[anchor].min_x);
                let x1: usize = projs[cand].max_x.min(projs[anchor].max_x).min(out_w - 1);
                let y0: usize = projs[cand].min_y.max(projs[anchor].min_y);
                let y1: usize = projs[cand].max_y.min(projs[anchor].max_y).min(out_h - 1);
                if x0 > x1 || y0 > y1 {
                    continue;
                }
                let mut diffs: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
                let mut oy: usize = y0;
                while oy <= y1 {
                    let mut ox: usize = x0;
                    while ox <= x1 {
                        let ray: [f64; 3] =
                            output_pixel_ray(out_wcs, out_basis, out_has_sip, ox as f64, oy as f64);
                        if let (Some((ax, ay)), Some((cx, cy))) = (
                            ray_to_panel_pixel(&projs[anchor], ray),
                            ray_to_panel_pixel(&projs[cand], ray),
                        ) {
                            let pa: [f32; 4] = surface_align::sample_rgba_filtered(
                                projs[anchor].pixels,
                                projs[anchor].width,
                                projs[anchor].height,
                                ax,
                                ay,
                                ResampleFilter::Bilinear,
                            );
                            let pc: [f32; 4] = surface_align::sample_rgba_filtered(
                                projs[cand].pixels,
                                projs[cand].width,
                                projs[cand].height,
                                cx,
                                cy,
                                ResampleFilter::Bilinear,
                            );
                            if pa[3] > 0.5 && pc[3] > 0.5 {
                                for ch in 0..3 {
                                    let d: f64 = (f64::from(pa[ch]) + offsets[anchor][ch])
                                        - f64::from(pc[ch]);
                                    if d.is_finite() {
                                        diffs[ch].push(d as f32);
                                    }
                                }
                            }
                        }
                        ox += WCS_BG_STRIDE;
                    }
                    oy += WCS_BG_STRIDE;
                }
                if diffs[0].len() > best_count && diffs[0].len() >= 16 {
                    best_count = diffs[0].len();
                    best_target = Some(cand);
                    for ch in 0..3 {
                        best_delta[ch] =
                            f64::from(ImageMath::quantile_plane_fast(&diffs[ch], &[0.5])[0]);
                    }
                }
            }
        }
        let Some(target_idx) = best_target else {
            break;
        };
        settled[target_idx] = true;
        offsets[target_idx] = best_delta;
    }
    offsets
}

/// Computes exact local astrometric plate scale in arcseconds per pixel at `(x, y)`.
///
/// # Arguments
///
/// - `&WcsSolution` - Plate solution.
/// - `f64` - Horizontal pixel coordinate.
/// - `f64` - Vertical pixel coordinate.
/// - `f64` - Fallback CD determinant scale in arcseconds per pixel.
///
/// # Returns
///
/// - `f64` - Local geometric-mean angular plate scale in arcseconds per pixel.
fn local_arcsec_per_px(wcs_sol: &WcsSolution, x: f64, y: f64, fallback: f64) -> f64 {
    let Ok((ra_xm, dec_xm)) = wcs::wcs_pixel_to_sky(wcs_sol, x - 0.5, y) else {
        return fallback;
    };
    let Ok((ra_xp, dec_xp)) = wcs::wcs_pixel_to_sky(wcs_sol, x + 0.5, y) else {
        return fallback;
    };
    let Ok((ra_ym, dec_ym)) = wcs::wcs_pixel_to_sky(wcs_sol, x, y - 0.5) else {
        return fallback;
    };
    let Ok((ra_yp, dec_yp)) = wcs::wcs_pixel_to_sky(wcs_sol, x, y + 0.5) else {
        return fallback;
    };
    let sep_x: f64 = angular_sep_deg(ra_xm, dec_xm, ra_xp, dec_xp) * 3600.0;
    let sep_y: f64 = angular_sep_deg(ra_ym, dec_ym, ra_yp, dec_yp) * 3600.0;
    let scale: f64 = (sep_x * sep_y).sqrt();
    if scale.is_finite() && scale > 1.0e-9 {
        scale
    } else {
        fallback
    }
}

/// Computes exact spherical angular separation in degrees between two sky positions.
///
/// # Arguments
///
/// - `f64` - First point Right Ascension in degrees.
/// - `f64` - First point Declination in degrees.
/// - `f64` - Second point Right Ascension in degrees.
/// - `f64` - Second point Declination in degrees.
///
/// # Returns
///
/// - `f64` - Great-circle angular separation in degrees in `[0, 180]`.
fn angular_sep_deg(ra1: f64, dec1: f64, ra2: f64, dec2: f64) -> f64 {
    let v1: [f64; 3] = sky_to_unit_vec(ra1, dec1);
    let v2: [f64; 3] = sky_to_unit_vec(ra2, dec2);
    let cx: f64 = v1[1] * v2[2] - v1[2] * v2[1];
    let cy: f64 = v1[2] * v2[0] - v1[0] * v2[2];
    let cz: f64 = v1[0] * v2[1] - v1[1] * v2[0];
    let cross_norm: f64 = (cx * cx + cy * cy + cz * cz).sqrt();
    let dot: f64 = (v1[0] * v2[0] + v1[1] * v2[1] + v1[2] * v2[2]).clamp(-1.0, 1.0);
    cross_norm.atan2(dot).to_degrees()
}
