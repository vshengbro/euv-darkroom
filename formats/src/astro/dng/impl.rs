use super::*;

/// Default DNG 1.4 LinearRaw options calibrated to CIE XYZ D50 -> Linear sRGB.
impl Default for DngEncodeOptions {
    /// Creates neutral Linear sRGB DNG 1.4 encoding defaults.
    ///
    /// # Returns
    /// - `Self` - Default DNG 1.4 encoding configuration.
    fn default() -> Self {
        Self {
            camera_make: DNG_DEFAULT_MAKE.to_string(),
            camera_model: DNG_DEFAULT_MODEL.to_string(),
            software: DNG_DEFAULT_SOFTWARE.to_string(),
            lens_model: String::new(),
            datetime: String::new(),
            orientation: 1,
            baseline_exposure: 0.0,
            as_shot_neutral: [1.0, 1.0, 1.0],
            color_matrix_1: d50_xyz_to_linear_srgb_matrix(),
            calibration_illuminant_1: DNG_ILLUM_D65,
            iso: 0,
            exposure_sec: 0.0,
            f_number: 0.0,
            focal_length_mm: 0.0,
            xmp_xml: String::new(),
        }
    }
}

/// Inherent implementation of [`DngEncodeOptions`].
impl DngEncodeOptions {
    /// Populate DNG camera, lens, exposure, and timestamp tags from inspected [`MediaMetadata`].
    ///
    /// # Arguments
    /// - `&MediaMetadata` - Source camera/file metadata snapshot.
    ///
    /// # Returns
    /// `Self` - DNG encoding options populated with parsed EXIF metadata.
    pub fn from_metadata(meta: &MediaMetadata) -> Self {
        let mut opts: Self = Self::default();
        let cam: &str = meta.get_camera().trim();
        if !cam.is_empty() {
            if let Some((make, model)) = cam.split_once(' ') {
                opts.set_camera_make(make.trim().to_string());
                opts.set_camera_model(model.trim().to_string());
            } else {
                opts.set_camera_model(cam.to_string());
            }
        }
        if !meta.get_software().trim().is_empty() {
            opts.set_software(meta.get_software().trim().to_string());
        }
        if !meta.get_lens().trim().is_empty() {
            opts.set_lens_model(meta.get_lens().trim().to_string());
        }
        if !meta.get_datetime().trim().is_empty() {
            opts.set_datetime(meta.get_datetime().trim().to_string());
        }
        let iso_str: &str = meta
            .get_iso()
            .trim()
            .strip_prefix(DNG_ISO_PREFIX)
            .unwrap_or(meta.get_iso().trim());
        if let Ok(iso_val) = iso_str.trim().parse::<u32>() {
            opts.set_iso(iso_val);
        }
        if let Some(sec) = parse_exposure_seconds(meta.get_exposure()) {
            opts.set_exposure_sec(sec);
        }
        let ap_str: &str = meta
            .get_aperture()
            .trim()
            .strip_prefix(DNG_APERTURE_PREFIX)
            .unwrap_or(meta.get_aperture().trim());
        if let Ok(fnum) = ap_str.trim().parse::<f32>()
            && fnum.is_finite()
            && fnum > 0.0
        {
            opts.set_f_number(fnum);
        }
        let fl_str: &str = meta
            .get_focal_length()
            .trim()
            .strip_suffix(DNG_FOCAL_SUFFIX)
            .unwrap_or(meta.get_focal_length().trim());
        if let Ok(fl) = fl_str.trim().parse::<f32>()
            && fl.is_finite()
            && fl > 0.0
        {
            opts.set_focal_length_mm(fl);
        }
        opts
    }

    /// Attach an [`XmpSidecar`] serialized as UTF-8 RDF/XML for DNG tag `0x02BC` embedding.
    ///
    /// # Arguments
    /// - `&XmpSidecar` - Structured XMP metadata sidecar.
    ///
    /// # Returns
    /// `Self` - Updated DNG encoding options with embedded XMP packet.
    pub fn with_xmp_sidecar(mut self, sidecar: &XmpSidecar) -> Self {
        self.set_xmp_xml(sidecar.to_xml());
        self
    }
}
