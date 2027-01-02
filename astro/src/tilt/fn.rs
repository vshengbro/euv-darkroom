use super::*;

/// Inspects optical sensor tilt and field curvature across a 3x3 star-field grid.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha starfield image.
/// - `f32` - Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
///
/// # Returns
///
/// - `Result<StarTiltReport, String>` - Nine-zone FWHM/HFR/eccentricity metrics, tilt% and curvature%.
pub(crate) fn analyze_star_tilt(
    image: &Rgba32FImage,
    sigma: f32,
) -> Result<StarTiltReport, String> {
    let report: StarFieldReport = masters::measure_stars(image, sigma)?;
    let (width, height): (u32, u32) = image.dimensions();
    let w_f: f32 = (width as f32).max(1.0);
    let h_f: f32 = (height as f32).max(1.0);
    let mut zone_fwhm: [Vec<f64>; 9] = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut zone_hfr: [Vec<f64>; 9] = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut zone_ecc: [Vec<f64>; 9] = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    for star in report.get_stars() {
        let gx: usize = ((star.get_x() / w_f * 3.0).floor().max(0.0) as usize).min(2);
        let gy: usize = ((star.get_y() / h_f * 3.0).floor().max(0.0) as usize).min(2);
        let idx: usize = gy * 3 + gx;
        zone_fwhm[idx].push(f64::from(star.get_fwhm()));
        zone_hfr[idx].push(f64::from(star.get_hfr()));
        zone_ecc[idx].push(f64::from(star.get_eccentricity()));
    }
    let mut zones: [TiltZoneMetric; 9] = [TiltZoneMetric::default(); 9];
    for idx in 0..9 {
        let count: usize = zone_fwhm[idx].len();
        if count > 0 {
            zones[idx] = TiltZoneMetric {
                count,
                median_fwhm: combine::median(&mut zone_fwhm[idx]) as f32,
                median_hfr: combine::median(&mut zone_hfr[idx]) as f32,
                median_eccentricity: combine::median(&mut zone_ecc[idx]) as f32,
            };
        }
    }
    let total_stars: usize = report.get_count();
    let center_fwhm: f32 = if zones[4].get_count() > 0 {
        zones[4].get_median_fwhm()
    } else {
        report.get_median_fwhm()
    };
    let mut corner_fwhm_sum: f32 = 0.0;
    let mut corner_hfr_sum: f32 = 0.0;
    let mut corner_hfr_min: f32 = f32::INFINITY;
    let mut corner_hfr_max: f32 = f32::NEG_INFINITY;
    let mut corner_count: usize = 0;
    for &idx in &CORNER_INDICES {
        if zones[idx].get_count() > 0 {
            let fwhm: f32 = zones[idx].get_median_fwhm();
            let hfr: f32 = zones[idx].get_median_hfr();
            corner_fwhm_sum += fwhm;
            corner_hfr_sum += hfr;
            corner_hfr_min = corner_hfr_min.min(hfr);
            corner_hfr_max = corner_hfr_max.max(hfr);
            corner_count += 1;
        }
    }
    let corner_mean_fwhm: f32 = if corner_count > 0 {
        corner_fwhm_sum / corner_count as f32
    } else {
        center_fwhm
    };
    let corner_mean_hfr: f32 = if corner_count > 0 {
        corner_hfr_sum / corner_count as f32
    } else {
        0.0
    };
    let tilt_percent: f32 = if corner_count >= 2 && corner_mean_hfr > MIN_DENOM {
        (corner_hfr_max - corner_hfr_min) / corner_mean_hfr * 100.0
    } else {
        0.0
    };
    let field_curvature_percent: f32 = if center_fwhm > MIN_DENOM && corner_count > 0 {
        (corner_mean_fwhm - center_fwhm) / center_fwhm * 100.0
    } else {
        0.0
    };
    let left_hfr: Option<f32> = mean_zone_hfr(&zones, &LEFT_INDICES);
    let right_hfr: Option<f32> = mean_zone_hfr(&zones, &RIGHT_INDICES);
    let top_hfr: Option<f32> = mean_zone_hfr(&zones, &TOP_INDICES);
    let bottom_hfr: Option<f32> = mean_zone_hfr(&zones, &BOTTOM_INDICES);
    let tilt_x_hfr: f32 = match (right_hfr, left_hfr) {
        (Some(r), Some(l)) => r - l,
        _ => 0.0,
    };
    let tilt_y_hfr: f32 = match (bottom_hfr, top_hfr) {
        (Some(b), Some(t)) => b - t,
        _ => 0.0,
    };
    Ok(StarTiltReport {
        zones,
        total_stars,
        center_fwhm,
        corner_mean_fwhm,
        tilt_percent,
        field_curvature_percent,
        tilt_x_hfr,
        tilt_y_hfr,
    })
}

/// Computes the arithmetic mean median-HFR over populated zones in an index subset.
///
/// # Arguments
///
/// - `&[TiltZoneMetric; 9]` - All nine grid zone metrics.
/// - `&[usize]` - Zone indices belonging to one border edge.
///
/// # Returns
///
/// - `Option<f32>` - Mean HFR across populated zones, or `None` when all zones are empty.
fn mean_zone_hfr(zones: &[TiltZoneMetric; 9], indices: &[usize]) -> Option<f32> {
    let mut sum: f32 = 0.0;
    let mut count: usize = 0;
    for &idx in indices {
        if zones[idx].get_count() > 0 {
            sum += zones[idx].get_median_hfr();
            count += 1;
        }
    }
    if count > 0 {
        Some(sum / count as f32)
    } else {
        None
    }
}
