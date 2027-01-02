use super::*;

/// Inherent implementation of [`AspectPreset`].
impl AspectPreset {
    /// Computes concrete even-aligned canvas dimensions for this aspect preset.
    ///
    /// # Arguments
    /// - `u32` - Reference horizontal width in pixels.
    ///
    /// # Returns
    /// - `(u32, u32)` - Even-aligned `(width, height)`.
    pub fn dimensions_for(self, base_width: u32) -> (u32, u32) {
        let w: u32 = base_width.max(16) & !1;
        let h_raw: u32 = match self {
            Self::Free | Self::Widescreen16x9 => (f64::from(w) * 9.0 / 16.0).round() as u32,
            Self::Vertical9x16 => (f64::from(w) * 16.0 / 9.0).round() as u32,
            Self::Cinema239 => (f64::from(w) / 2.39).round() as u32,
            Self::Classic4x3 => (f64::from(w) * 3.0 / 4.0).round() as u32,
            Self::Square1x1 => w,
        };
        (w, h_raw.max(16) & !1)
    }

    /// Computes a centered normalized [`CropRect`] matching this aspect preset on a source frame.
    ///
    /// # Arguments
    /// - `u32` - Source frame width.
    /// - `u32` - Source frame height.
    ///
    /// # Returns
    /// - `CropRect` - Centered normalized crop bounds.
    pub fn fit_crop(self, src_width: u32, src_height: u32) -> CropRect {
        if self == Self::Free || src_width == 0 || src_height == 0 {
            return CropRect::full();
        }
        let target_ratio: f32 = match self {
            Self::Free => return CropRect::full(),
            Self::Widescreen16x9 => 16.0 / 9.0,
            Self::Vertical9x16 => 9.0 / 16.0,
            Self::Cinema239 => 2.39,
            Self::Classic4x3 => 4.0 / 3.0,
            Self::Square1x1 => 1.0,
        };
        let src_ratio: f32 = src_width as f32 / src_height as f32;
        if (src_ratio - target_ratio).abs() < 1.0e-4 {
            return CropRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
                aspect: self,
            };
        }
        if src_ratio > target_ratio {
            let nw: f32 = (target_ratio / src_ratio).clamp(0.05, 1.0);
            CropRect {
                x: (1.0 - nw) * 0.5,
                y: 0.0,
                width: nw,
                height: 1.0,
                aspect: self,
            }
        } else {
            let nh: f32 = (src_ratio / target_ratio).clamp(0.05, 1.0);
            CropRect {
                x: 0.0,
                y: (1.0 - nh) * 0.5,
                width: 1.0,
                height: nh,
                aspect: self,
            }
        }
    }
}

/// Default text styling for readable centered white titles.
impl Default for TextStyle {
    /// Creates white centered title defaults with anti-aliased black outline and automatic wrap.
    ///
    /// # Returns
    /// - `Self` - Default title style.
    fn default() -> Self {
        Self {
            text: String::new(),
            font_size: 48,
            color: [1.0, 1.0, 1.0, 1.0],
            bg_color: [0.0, 0.0, 0.0, 0.55],
            pos_x: 0.5,
            pos_y: 0.84,
            stroke_px: 2,
            align: TextAlign::Center,
            stroke_color: default_stroke_color(),
            shadow_color: [0.0, 0.0, 0.0, 0.0],
            shadow_offset_x: 0.0,
            shadow_offset_y: 0.0,
            shadow_blur_px: 0.0,
            letter_spacing: 0.0,
            line_height: default_line_height(),
            max_width_frac: default_max_width_frac(),
        }
    }
}

/// Default identity clip transform.
impl Default for ClipTransform {
    /// Creates identity translation, unit scale and zero rotation.
    ///
    /// # Returns
    /// - `Self` - Identity transform.
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
        }
    }
}

/// Default uncropped full-frame rectangle.
impl Default for CropRect {
    /// Creates full-frame `[0, 0, 1, 1]` bounds.
    ///
    /// # Returns
    /// - `Self` - Uncropped rectangle.
    fn default() -> Self {
        Self::full()
    }
}

/// Inherent implementation of [`CropRect`].
impl CropRect {
    /// Constructs a full uncropped normalized rectangle.
    ///
    /// # Returns
    /// - `Self` - Full `[0, 0, 1, 1]` rectangle.
    pub fn full() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
            aspect: AspectPreset::Free,
        }
    }
}

/// Inherent implementation of [`ScalarKeyframe`].
impl ScalarKeyframe {
    /// Constructs one scalar animation keyframe.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    /// - `f32` - Parameter value at `time_sec`.
    /// - `KeyframeInterp` - Outgoing easing curve toward the next keyframe.
    ///
    /// # Returns
    /// - `Self` - Initialized scalar keyframe.
    pub fn new(time_sec: f64, value: f32, interp: KeyframeInterp) -> Self {
        Self {
            time_sec,
            value,
            interp,
        }
    }
}

/// Inherent implementation of [`KeyframeTrack`].
impl KeyframeTrack {
    /// Creates an empty keyframe track.
    ///
    /// # Returns
    /// - `Self` - Empty track.
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
        }
    }

    /// Returns the number of keyframes stored in this track.
    ///
    /// # Returns
    /// - `usize` - Keyframe count.
    pub fn len(&self) -> usize {
        self.get_keyframes().len()
    }

    /// Reports whether this track has zero keyframes.
    ///
    /// # Returns
    /// - `bool` - True when empty.
    pub fn is_empty(&self) -> bool {
        self.get_keyframes().is_empty()
    }

    /// Inserts or replaces a keyframe at its timestamp while keeping knots sorted by ascending time.
    ///
    /// # Arguments
    /// - `ScalarKeyframe` - Keyframe to insert or update.
    pub fn set_keyframe(&mut self, key: ScalarKeyframe) {
        if !key.get_time_sec().is_finite() || !key.get_value().is_finite() {
            return;
        }
        let keys: &mut Vec<ScalarKeyframe> = self.get_mut_keyframes();
        if let Some(existing) = keys
            .iter_mut()
            .find(|k: &&mut ScalarKeyframe| (k.get_time_sec() - key.get_time_sec()).abs() < 1.0e-5)
        {
            *existing = key;
        } else {
            keys.push(key);
            keys.sort_by(|a: &ScalarKeyframe, b: &ScalarKeyframe| {
                a.get_time_sec().total_cmp(&b.get_time_sec())
            });
        }
    }

    /// Removes the keyframe matching `time_sec` within epsilon tolerance.
    ///
    /// # Arguments
    /// - `f64` - Target keyframe timestamp in seconds.
    ///
    /// # Returns
    /// - `bool` - True if a keyframe was removed.
    pub fn remove_keyframe_at(&mut self, time_sec: f64) -> bool {
        let keys: &mut Vec<ScalarKeyframe> = self.get_mut_keyframes();
        let before: usize = keys.len();
        keys.retain(|k: &ScalarKeyframe| (k.get_time_sec() - time_sec).abs() >= 1.0e-5);
        keys.len() != before
    }

    /// Evaluates this keyframe track at `time_sec`, returning exact stored knot bits at endpoints.
    ///
    /// # Arguments
    /// - `f64` - Query timestamp in seconds.
    /// - `f32` - Fallback constant value returned when the track is empty.
    ///
    /// # Returns
    /// - `f32` - Evaluated scalar value.
    pub fn evaluate(&self, time_sec: f64, default_value: f32) -> f32 {
        let keys: &[ScalarKeyframe] = self.get_keyframes();
        if keys.is_empty() {
            return default_value;
        }
        if keys.len() == 1 || time_sec <= keys[0].get_time_sec() {
            return keys[0].get_value();
        }
        let last: usize = keys.len() - 1;
        if time_sec >= keys[last].get_time_sec() {
            return keys[last].get_value();
        }
        for i in 0..last {
            let a: ScalarKeyframe = keys[i];
            let b: ScalarKeyframe = keys[i + 1];
            if time_sec == a.get_time_sec() {
                return a.get_value();
            }
            if time_sec == b.get_time_sec() {
                return b.get_value();
            }
            if time_sec > a.get_time_sec() && time_sec < b.get_time_sec() {
                if matches!(a.get_interp(), KeyframeInterp::Hold) {
                    return a.get_value();
                }
                let span: f64 = (b.get_time_sec() - a.get_time_sec()).max(1.0e-9);
                let raw_t: f32 = ((time_sec - a.get_time_sec()) / span).clamp(0.0, 1.0) as f32;
                let eased: f32 = a.get_interp().evaluate(raw_t);
                return a.get_value() + (b.get_value() - a.get_value()) * eased;
            }
        }
        keys[last].get_value()
    }

    /// Splits this keyframe track cleanly at `split_sec` with an exact evaluated boundary knot on both halves.
    ///
    /// # Arguments
    /// - `f64` - Split timestamp in seconds.
    ///
    /// # Returns
    /// - `(Self, Self)` - Left (`<= split_sec`) and right (`>= split_sec`) keyframe tracks.
    pub fn split_at(&self, split_sec: f64) -> (Self, Self) {
        if self.is_empty() {
            return (Self::new(), Self::new());
        }
        let boundary_val: f32 = self.evaluate(split_sec, 0.0);
        let boundary_interp: KeyframeInterp = self
            .get_keyframes()
            .iter()
            .rev()
            .find(|k: &&ScalarKeyframe| k.get_time_sec() <= split_sec)
            .map_or(KeyframeInterp::Linear, |k: &ScalarKeyframe| k.get_interp());
        let mut left: Self = Self::new();
        let mut right: Self = Self::new();
        for &k in self.get_keyframes() {
            if k.get_time_sec() < split_sec - 1.0e-6 {
                left.set_keyframe(k);
            } else if k.get_time_sec() > split_sec + 1.0e-6 {
                right.set_keyframe(k);
            }
        }
        left.set_keyframe(ScalarKeyframe::new(
            split_sec,
            boundary_val,
            boundary_interp,
        ));
        right.set_keyframe(ScalarKeyframe::new(
            split_sec,
            boundary_val,
            boundary_interp,
        ));
        (left, right)
    }
}

/// Inherent implementation of [`SpeedKeyframe`].
impl SpeedKeyframe {
    /// Creates one speed ramp control knot with speed clamped to `0.05..=16.0`.
    ///
    /// # Arguments
    /// - `f64` - Local clip elapsed timestamp in seconds (`>= 0.0`).
    /// - `f64` - Instantaneous speed multiplier (`0.05..=16.0`).
    ///
    /// # Returns
    /// - `Self` - Validated speed keyframe.
    pub fn new(time_sec: f64, speed: f64) -> Self {
        Self {
            time_sec: time_sec.max(0.0),
            speed: speed.clamp(0.05, 16.0),
        }
    }
}

/// Inherent implementation of [`SpeedRamp`].
impl SpeedRamp {
    /// Creates an empty speed ramp (defers to the clip's constant `speed`).
    ///
    /// # Returns
    /// - `Self` - Empty speed ramp.
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
        }
    }

    /// Reports whether this speed ramp contains no keyframes.
    ///
    /// # Returns
    /// - `bool` - True when empty.
    pub fn is_empty(&self) -> bool {
        self.get_keyframes().is_empty()
    }

    /// Returns the number of speed keyframes.
    ///
    /// # Returns
    /// - `usize` - Knot count.
    pub fn len(&self) -> usize {
        self.get_keyframes().len()
    }

    /// Inserts or updates a speed knot at local timeline offset `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Local elapsed timeline timestamp (`>= 0.0`).
    /// - `f64` - Speed multiplier (`0.05..=16.0`).
    pub fn set_keyframe(&mut self, time_sec: f64, speed: f64) {
        if !time_sec.is_finite() || !speed.is_finite() {
            return;
        }
        let key: SpeedKeyframe = SpeedKeyframe::new(time_sec, speed);
        let keys: &mut Vec<SpeedKeyframe> = self.get_mut_keyframes();
        if let Some(existing) = keys
            .iter_mut()
            .find(|k: &&mut SpeedKeyframe| (k.get_time_sec() - key.get_time_sec()).abs() < 1.0e-5)
        {
            *existing = key;
        } else {
            keys.push(key);
            keys.sort_by(|a: &SpeedKeyframe, b: &SpeedKeyframe| {
                a.get_time_sec().total_cmp(&b.get_time_sec())
            });
        }
    }

    /// Removes the speed knot at local elapsed time `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Target knot timestamp in seconds.
    ///
    /// # Returns
    /// - `bool` - True if a knot was removed.
    pub fn remove_keyframe_at(&mut self, time_sec: f64) -> bool {
        let keys: &mut Vec<SpeedKeyframe> = self.get_mut_keyframes();
        let before: usize = keys.len();
        keys.retain(|k: &SpeedKeyframe| (k.get_time_sec() - time_sec).abs() >= 1.0e-5);
        keys.len() != before
    }

    /// Evaluates the instantaneous playback speed multiplier at `local_time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Elapsed clip timeline time in seconds (`>= 0.0`).
    /// - `f64` - Fallback constant clip speed when the ramp is empty.
    ///
    /// # Returns
    /// - `f64` - Instantaneous speed multiplier in `0.05..=16.0`.
    pub fn speed_at(&self, local_time_sec: f64, base_speed: f64) -> f64 {
        let keys: &[SpeedKeyframe] = self.get_keyframes();
        if keys.is_empty() {
            return base_speed.clamp(0.05, 16.0);
        }
        let t: f64 = local_time_sec.max(0.0);
        if keys.len() == 1 || t <= keys[0].get_time_sec() {
            return keys[0].get_speed().clamp(0.05, 16.0);
        }
        let last: usize = keys.len() - 1;
        if t >= keys[last].get_time_sec() {
            return keys[last].get_speed().clamp(0.05, 16.0);
        }
        for i in 0..last {
            let a: SpeedKeyframe = keys[i];
            let b: SpeedKeyframe = keys[i + 1];
            if t >= a.get_time_sec() && t <= b.get_time_sec() {
                let dt: f64 = (b.get_time_sec() - a.get_time_sec()).max(1.0e-12);
                let u: f64 = ((t - a.get_time_sec()) / dt).clamp(0.0, 1.0);
                let va: f64 = a.get_speed().clamp(0.05, 16.0);
                let vb: f64 = b.get_speed().clamp(0.05, 16.0);
                return va + (vb - va) * u;
            }
        }
        keys[last].get_speed().clamp(0.05, 16.0)
    }

    /// Integrates the exact piecewise-linear speed curve from `0` to `local_time_sec` to get source offset.
    ///
    /// # Arguments
    /// - `f64` - Elapsed clip timeline time in seconds (`>= 0.0`).
    /// - `f64` - Fallback constant clip speed when the ramp is empty.
    ///
    /// # Returns
    /// - `f64` - Exact integrated source duration consumed in seconds.
    pub fn integrate_source_offset(&self, local_time_sec: f64, base_speed: f64) -> f64 {
        let t: f64 = local_time_sec.max(0.0);
        if t <= 0.0 {
            return 0.0;
        }
        let keys: &[SpeedKeyframe] = self.get_keyframes();
        if keys.is_empty() {
            return t * base_speed.clamp(0.05, 16.0);
        }
        let first_t: f64 = keys[0].get_time_sec().max(0.0);
        let first_v: f64 = keys[0].get_speed().clamp(0.05, 16.0);
        if t <= first_t {
            return first_v * t;
        }
        let mut total: f64 = first_v * first_t;
        for i in 0..keys.len() - 1 {
            let t0: f64 = keys[i].get_time_sec().max(0.0);
            let t1: f64 = keys[i + 1].get_time_sec().max(t0);
            let v0: f64 = keys[i].get_speed().clamp(0.05, 16.0);
            let v1: f64 = keys[i + 1].get_speed().clamp(0.05, 16.0);
            let dt: f64 = t1 - t0;
            if dt <= 1.0e-12 {
                continue;
            }
            if t <= t1 {
                let u: f64 = (t - t0).clamp(0.0, dt);
                let slope: f64 = (v1 - v0) / dt;
                return total + v0 * u + 0.5 * slope * u * u;
            }
            total += 0.5 * (v0 + v1) * dt;
        }
        let last: SpeedKeyframe = keys[keys.len() - 1];
        let tail_dt: f64 = (t - last.get_time_sec().max(0.0)).max(0.0);
        total + tail_dt * last.get_speed().clamp(0.05, 16.0)
    }

    /// Computes exact timeline duration needed to consume `source_span_sec` via analytical quadratic inversion.
    ///
    /// # Arguments
    /// - `f64` - Source media span `source_out_sec - source_in_sec` in seconds.
    /// - `f64` - Fallback constant clip speed when the ramp is empty.
    ///
    /// # Returns
    /// - `f64` - Exact timeline duration in seconds.
    pub fn timeline_duration_for_span(&self, source_span_sec: f64, base_speed: f64) -> f64 {
        let span: f64 = source_span_sec.max(0.0);
        if span <= 0.0 {
            return 0.0;
        }
        let keys: &[SpeedKeyframe] = self.get_keyframes();
        if keys.is_empty() {
            return span / base_speed.clamp(0.05, 16.0);
        }
        let mut rem: f64 = span;
        let first_t: f64 = keys[0].get_time_sec().max(0.0);
        let first_v: f64 = keys[0].get_speed().clamp(0.05, 16.0);
        let pre_area: f64 = first_v * first_t;
        if rem <= pre_area {
            return rem / first_v;
        }
        rem -= pre_area;
        for i in 0..keys.len() - 1 {
            let t0: f64 = keys[i].get_time_sec().max(0.0);
            let t1: f64 = keys[i + 1].get_time_sec().max(t0);
            let v0: f64 = keys[i].get_speed().clamp(0.05, 16.0);
            let v1: f64 = keys[i + 1].get_speed().clamp(0.05, 16.0);
            let dt: f64 = t1 - t0;
            if dt <= 1.0e-12 {
                continue;
            }
            let seg_area: f64 = 0.5 * (v0 + v1) * dt;
            if rem <= seg_area + 1.0e-12 {
                let clamped_rem: f64 = rem.clamp(0.0, seg_area);
                let slope: f64 = (v1 - v0) / dt;
                let u: f64 = if slope.abs() < 1.0e-12 {
                    clamped_rem / v0
                } else {
                    let disc: f64 = (v0 * v0 + 2.0 * slope * clamped_rem).max(0.0);
                    ((-v0 + disc.sqrt()) / slope).clamp(0.0, dt)
                };
                return t0 + u;
            }
            rem -= seg_area;
        }
        let last: SpeedKeyframe = keys[keys.len() - 1];
        last.get_time_sec().max(0.0) + rem / last.get_speed().clamp(0.05, 16.0)
    }

    /// Splits this speed ramp at local clip time `local_split_sec`, shifting right knots to origin zero.
    ///
    /// # Arguments
    /// - `f64` - Local timeline offset inside the clip in seconds.
    /// - `f64` - Fallback constant speed when empty.
    ///
    /// # Returns
    /// - `(Self, Self)` - Left and shifted right speed ramps.
    pub fn split_at(&self, local_split_sec: f64, base_speed: f64) -> (Self, Self) {
        if self.is_empty() {
            return (Self::new(), Self::new());
        }
        let cut: f64 = local_split_sec.max(0.0);
        let split_speed: f64 = self.speed_at(cut, base_speed);
        let mut left: Self = Self::new();
        let mut right: Self = Self::new();
        for &k in self.get_keyframes() {
            if k.get_time_sec() < cut - 1.0e-6 {
                left.set_keyframe(k.get_time_sec(), k.get_speed());
            } else if k.get_time_sec() > cut + 1.0e-6 {
                right.set_keyframe((k.get_time_sec() - cut).max(0.0), k.get_speed());
            }
        }
        left.set_keyframe(cut, split_speed);
        right.set_keyframe(0.0, split_speed);
        (left, right)
    }
}

/// Inherent implementation of [`VideoPsGrade`].
impl VideoPsGrade {
    /// Borrows the optional `.cube` 3D LUT string.
    ///
    /// # Returns
    /// - `Option<&str>` - Embedded LUT contents if set.
    pub fn lut_cube(&self) -> Option<&str> {
        let Self { lut_cube, .. } = self;
        lut_cube.as_deref()
    }

    /// Borrows the optional spatial denoise profile.
    ///
    /// # Returns
    /// - `Option<&DenoiseProfile>` - Spatial denoising settings if enabled.
    pub fn denoise(&self) -> Option<&DenoiseProfile> {
        let Self { denoise, .. } = self;
        denoise.as_ref()
    }

    /// Borrows the optional Unsharp Mask pass.
    ///
    /// # Returns
    /// - `Option<&UnsharpMask>` - Sharpening settings if enabled.
    pub fn unsharp(&self) -> Option<&UnsharpMask> {
        let Self { unsharp, .. } = self;
        unsharp.as_ref()
    }

    /// Borrows the optional lens correction pass.
    ///
    /// # Returns
    /// - `Option<&LensCorrection>` - Lens correction settings if enabled.
    pub fn lens(&self) -> Option<&LensCorrection> {
        let Self { lens, .. } = self;
        lens.as_ref()
    }

    /// Reports whether every grading and FX setting is at its neutral identity state.
    ///
    /// # Returns
    /// - `bool` - True when grading is a no-op.
    pub fn is_neutral(&self) -> bool {
        let no_opt: bool = self.lut_cube().is_none()
            && self.denoise().is_none()
            && self.unsharp().is_none()
            && self.lens().is_none();
        let no_fx: bool = self.get_temporal_denoise() <= 0.0
            && self.get_blur_radius() <= 0.0
            && self.get_pixelate_size() <= 1
            && self.get_glitch_amount() <= 0.0;
        let neutral_dev: bool = *self.get_adjustments() == Adjustments::default()
            && *self.get_color_grade() == ColorGrade::default();
        no_opt && no_fx && neutral_dev
    }
}

/// Inherent implementation of [`VideoClip`].
impl VideoClip {
    /// Creates a new video file clip with neutral transform, crop and grading.
    ///
    /// # Arguments
    /// - `u64` - Unique clip identifier.
    /// - `String` - Clip label.
    /// - `String` - Path to source video file.
    /// - `f64` - Timeline start time in seconds.
    /// - `f64` - Source in-point in seconds.
    /// - `f64` - Source out-point in seconds.
    ///
    /// # Returns
    /// - `Self` - Initialized video clip.
    pub fn from_video(
        id: u64,
        name: String,
        path: String,
        timeline_start_sec: f64,
        source_in_sec: f64,
        source_out_sec: f64,
    ) -> Self {
        Self::with_kind(
            id,
            name,
            ClipKind::VideoFile { path },
            timeline_start_sec,
            source_in_sec,
            source_out_sec,
        )
    }

    /// Creates a procedural text overlay clip with default centered styling.
    ///
    /// # Arguments
    /// - `u64` - Unique clip identifier (or `0` to auto-allocate on insert).
    /// - `String` - Clip label.
    /// - `String` - Rendered UTF-8 title string.
    /// - `f64` - Timeline start time in seconds.
    /// - `f64` - Clip duration in seconds.
    ///
    /// # Returns
    /// - `Self` - Initialized text overlay clip.
    pub fn text_clip(
        id: u64,
        name: String,
        text: String,
        timeline_start_sec: f64,
        duration_sec: f64,
    ) -> Self {
        let mut style: TextStyle = TextStyle::default();
        style.set_text(text);
        Self::with_kind(
            id,
            name,
            ClipKind::TextOverlay(style),
            timeline_start_sec,
            0.0,
            duration_sec.max(0.1),
        )
    }

    /// Creates a compound clip wrapping an embedded [`TimelineProject`].
    ///
    /// # Arguments
    /// - `u64` - Unique clip identifier (or `0` to auto-allocate on insert).
    /// - `String` - Compound clip display name.
    /// - `TimelineProject` - Nested timeline sequence rendered recursively.
    /// - `f64` - Timeline start position in seconds on the parent track.
    ///
    /// # Returns
    /// - `Self` - Initialized nested timeline compound clip.
    pub fn compound_clip(
        id: u64,
        name: String,
        project: TimelineProject,
        timeline_start_sec: f64,
    ) -> Self {
        let dur: f64 = project.duration_sec().max(0.1);
        Self::with_kind(
            id,
            name,
            ClipKind::NestedTimeline {
                project: Box::new(project),
            },
            timeline_start_sec,
            0.0,
            dur,
        )
    }

    /// Creates a clip backed by an arbitrary [`ClipKind`].
    ///
    /// # Arguments
    /// - `u64` - Unique clip identifier.
    /// - `String` - Clip label.
    /// - `ClipKind` - Media or generator payload.
    /// - `f64` - Timeline start time in seconds.
    /// - `f64` - Source in-point in seconds.
    /// - `f64` - Source out-point in seconds.
    ///
    /// # Returns
    /// - `Self` - Initialized clip.
    pub fn with_kind(
        id: u64,
        name: String,
        kind: ClipKind,
        timeline_start_sec: f64,
        source_in_sec: f64,
        source_out_sec: f64,
    ) -> Self {
        Self {
            id,
            name,
            kind,
            timeline_start_sec,
            source_in_sec,
            source_out_sec,
            speed: 1.0,
            reversed: false,
            freeze_frame_sec: None,
            opacity: 1.0,
            blend: BlendMode::Normal,
            transform: ClipTransform::default(),
            crop: CropRect::full(),
            grade: VideoPsGrade::default(),
            masks: Vec::new(),
            transition_in: ClipTransition::default(),
            transition_out: ClipTransition::default(),
            muted: false,
            volume: 1.0,
            fade_in_sec: 0.0,
            fade_out_sec: 0.0,
            keyframes: BTreeMap::new(),
            speed_ramp: SpeedRamp::new(),
            retiming: RetimingMode::Nearest,
            effects: Vec::new(),
            proxy_path: None,
            title_preset: None,
        }
    }

    /// Creates an animated motion-graphics title overlay clip configured from a commercial [`TitlePreset`].
    ///
    /// # Arguments
    /// - `u64` - Unique clip identifier (`0` to auto-allocate on insert).
    /// - `TitlePreset` - Motion-graphics layout and keyframe choreography preset.
    /// - `String` - Primary title headline text.
    /// - `String` - Optional secondary subtitle or credit body text.
    /// - `f64` - Timeline start position in seconds.
    /// - `f64` - Clip duration in seconds (`>= 0.1`).
    ///
    /// # Returns
    /// - `Self` - Keyframed title overlay clip ready for timeline compositing and `.dcut` persistence.
    pub fn from_title_preset(
        id: u64,
        preset: TitlePreset,
        title: String,
        subtitle: String,
        timeline_start_sec: f64,
        duration_sec: f64,
    ) -> Self {
        let start: f64 = if timeline_start_sec.is_finite() {
            timeline_start_sec.max(0.0)
        } else {
            0.0
        };
        let dur: f64 = if duration_sec.is_finite() {
            duration_sec.max(0.1)
        } else {
            3.0
        };
        let end: f64 = start + dur;
        let combined: String = if subtitle.trim().is_empty() {
            title.clone()
        } else {
            format!("{title}\n{subtitle}")
        };
        let mut style: TextStyle = TextStyle::default();
        style.set_text(combined);
        let clip_name: String = if title.trim().is_empty() {
            preset.key().to_string()
        } else {
            title
        };
        match preset {
            TitlePreset::LowerThird => {
                style
                    .set_font_size(34)
                    .set_color([1.0, 1.0, 1.0, 1.0])
                    .set_bg_color([0.04, 0.06, 0.10, 0.80])
                    .set_stroke_px(1)
                    .set_stroke_color([0.0, 0.0, 0.0, 0.85])
                    .set_pos_x(0.08)
                    .set_pos_y(0.84)
                    .set_align(TextAlign::Left)
                    .set_max_width_frac(0.82);
            }
            TitlePreset::CenteredCard => {
                style
                    .set_font_size(48)
                    .set_color([1.0, 1.0, 1.0, 1.0])
                    .set_bg_color([0.03, 0.04, 0.06, 0.72])
                    .set_stroke_px(2)
                    .set_stroke_color([0.0, 0.0, 0.0, 0.90])
                    .set_shadow_offset_x(2.0)
                    .set_shadow_offset_y(2.0)
                    .set_shadow_color([0.0, 0.0, 0.0, 0.75])
                    .set_pos_x(0.5)
                    .set_pos_y(0.5)
                    .set_align(TextAlign::Center)
                    .set_max_width_frac(0.86);
            }
            TitlePreset::EndCrawl => {
                style
                    .set_font_size(32)
                    .set_color([0.96, 0.96, 0.98, 1.0])
                    .set_bg_color([0.0, 0.0, 0.0, 0.0])
                    .set_stroke_px(1)
                    .set_stroke_color([0.0, 0.0, 0.0, 0.85])
                    .set_pos_x(0.5)
                    .set_pos_y(0.5)
                    .set_align(TextAlign::Center)
                    .set_line_height(1.4)
                    .set_max_width_frac(0.80);
            }
        }
        let mut clip: Self =
            Self::with_kind(id, clip_name, ClipKind::TextOverlay(style), start, 0.0, dur);
        clip.set_title_preset(Some(preset));
        let intro: f64 = (dur * 0.25).min(0.45);
        let outro: f64 = (dur * 0.20).min(0.35);
        match preset {
            TitlePreset::LowerThird => {
                clip.set_keyframe(
                    AnimParam::Tx,
                    ScalarKeyframe::new(start, -0.35, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Tx,
                    ScalarKeyframe::new(start + intro, 0.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(start, 0.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(start + intro, 1.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(
                        (end - outro).max(start + intro),
                        1.0,
                        KeyframeInterp::Smooth,
                    ),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(end, 0.0, KeyframeInterp::Smooth),
                );
            }
            TitlePreset::CenteredCard => {
                clip.set_keyframe(
                    AnimParam::ScaleX,
                    ScalarKeyframe::new(start, 0.85, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::ScaleX,
                    ScalarKeyframe::new(start + intro, 1.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::ScaleY,
                    ScalarKeyframe::new(start, 0.85, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::ScaleY,
                    ScalarKeyframe::new(start + intro, 1.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(start, 0.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(start + intro, 1.0, KeyframeInterp::Smooth),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(
                        (end - outro).max(start + intro),
                        1.0,
                        KeyframeInterp::Smooth,
                    ),
                );
                clip.set_keyframe(
                    AnimParam::Opacity,
                    ScalarKeyframe::new(end, 0.0, KeyframeInterp::Smooth),
                );
            }
            TitlePreset::EndCrawl => {
                clip.set_keyframe(
                    AnimParam::Ty,
                    ScalarKeyframe::new(start, 0.55, KeyframeInterp::Linear),
                );
                clip.set_keyframe(
                    AnimParam::Ty,
                    ScalarKeyframe::new(end, -0.55, KeyframeInterp::Linear),
                );
            }
        }
        clip
    }

    /// Returns the optional [`TitlePreset`] metadata associated with this clip.
    ///
    /// # Returns
    /// - `Option<TitlePreset>` - Preset tag when constructed via [`VideoClip::from_title_preset`].
    pub fn title_preset(&self) -> Option<TitlePreset> {
        let Self { title_preset, .. } = self;
        *title_preset
    }

    /// Appends a composable [`VideoEffect`] to this clip's non-destructive effect stack.
    ///
    /// # Arguments
    /// - `VideoEffect` - Video effect pass to append.
    pub fn add_effect(&mut self, effect: VideoEffect) {
        self.get_mut_effects().push(effect);
    }

    /// Returns the optional low-resolution proxy media path configured for this clip.
    ///
    /// # Returns
    /// - `Option<&str>` - Proxy file path if configured.
    pub fn proxy_path(&self) -> Option<&str> {
        let Self { proxy_path, .. } = self;
        proxy_path.as_deref()
    }

    /// Returns the optional frozen source timestamp.
    ///
    /// # Returns
    /// - `Option<f64>` - Frozen timestamp in seconds if active.
    pub fn freeze_frame_sec(&self) -> Option<f64> {
        let Self {
            freeze_frame_sec, ..
        } = self;
        *freeze_frame_sec
    }

    /// Inserts or updates a keyframe on the specified [`AnimParam`] track.
    ///
    /// # Arguments
    /// - `AnimParam` - Target animated parameter channel.
    /// - `ScalarKeyframe` - Keyframe to record.
    pub fn set_keyframe(&mut self, param: AnimParam, key: ScalarKeyframe) {
        self.get_mut_keyframes()
            .entry(param)
            .or_default()
            .set_keyframe(key);
    }

    /// Removes a keyframe at `time_sec` from the specified [`AnimParam`] track.
    ///
    /// # Arguments
    /// - `AnimParam` - Target animated parameter channel.
    /// - `f64` - Keyframe timestamp in seconds.
    ///
    /// # Returns
    /// - `bool` - True when a keyframe was removed.
    pub fn remove_keyframe(&mut self, param: AnimParam, time_sec: f64) -> bool {
        if let Some(track) = self.get_mut_keyframes().get_mut(&param) {
            track.remove_keyframe_at(time_sec)
        } else {
            false
        }
    }

    /// Evaluates an animatable scalar parameter at `time_sec`, defaulting to the static clip field value.
    ///
    /// # Arguments
    /// - `AnimParam` - Parameter channel to evaluate.
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `f32` - Effective scalar value at `time_sec`.
    pub fn evaluate_param(&self, param: AnimParam, time_sec: f64) -> f32 {
        let base: f32 = match param {
            AnimParam::Opacity => self.get_opacity(),
            AnimParam::Tx => self.get_transform().get_tx(),
            AnimParam::Ty => self.get_transform().get_ty(),
            AnimParam::ScaleX => self.get_transform().get_scale_x(),
            AnimParam::ScaleY => self.get_transform().get_scale_y(),
            AnimParam::RotationDeg => self.get_transform().get_rotation_deg(),
            AnimParam::CropX => self.get_crop().get_x(),
            AnimParam::CropY => self.get_crop().get_y(),
            AnimParam::CropWidth => self.get_crop().get_width(),
            AnimParam::CropHeight => self.get_crop().get_height(),
            AnimParam::Volume => self.get_volume(),
            AnimParam::Exposure => self.get_grade().get_adjustments().get_exposure(),
            AnimParam::Saturation => self.get_grade().get_adjustments().get_saturation(),
            AnimParam::BlurRadius => self.get_grade().get_blur_radius(),
            AnimParam::Pan => 0.0,
        };
        self.get_keyframes()
            .get(&param)
            .map_or(base, |t: &KeyframeTrack| t.evaluate(time_sec, base))
    }

    /// Evaluates effective clip opacity at `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `f32` - Effective opacity clamped to `0..=1`.
    pub fn effective_opacity_at(&self, time_sec: f64) -> f32 {
        let v: f32 = self.evaluate_param(AnimParam::Opacity, time_sec);
        let fallback: f32 = sanitize_finite_f32(self.get_opacity(), 1.0);
        sanitize_finite_f32(v, fallback).clamp(0.0, 1.0)
    }

    /// Evaluates effective clip 2D affine transform at `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `ClipTransform` - Evaluated transform state with finite parameters.
    pub fn effective_transform_at(&self, time_sec: f64) -> ClipTransform {
        let base: ClipTransform = self.get_transform();
        if self.get_keyframes().is_empty() {
            return ClipTransform {
                tx: sanitize_finite_f32(base.get_tx(), 0.0),
                ty: sanitize_finite_f32(base.get_ty(), 0.0),
                scale_x: sanitize_finite_f32(base.get_scale_x(), 1.0),
                scale_y: sanitize_finite_f32(base.get_scale_y(), 1.0),
                rotation_deg: sanitize_finite_f32(base.get_rotation_deg(), 0.0),
            };
        }
        ClipTransform {
            tx: sanitize_finite_f32(self.evaluate_param(AnimParam::Tx, time_sec), 0.0),
            ty: sanitize_finite_f32(self.evaluate_param(AnimParam::Ty, time_sec), 0.0),
            scale_x: sanitize_finite_f32(self.evaluate_param(AnimParam::ScaleX, time_sec), 1.0),
            scale_y: sanitize_finite_f32(self.evaluate_param(AnimParam::ScaleY, time_sec), 1.0),
            rotation_deg: sanitize_finite_f32(
                self.evaluate_param(AnimParam::RotationDeg, time_sec),
                0.0,
            ),
        }
    }

    /// Evaluates effective normalized crop rectangle at `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `CropRect` - Evaluated crop rectangle.
    pub fn effective_crop_at(&self, time_sec: f64) -> CropRect {
        let base: CropRect = self.get_crop();
        let (cx, cy, cw, ch): (f32, f32, f32, f32) = if self.get_keyframes().is_empty() {
            (
                base.get_x(),
                base.get_y(),
                base.get_width(),
                base.get_height(),
            )
        } else {
            (
                self.evaluate_param(AnimParam::CropX, time_sec),
                self.evaluate_param(AnimParam::CropY, time_sec),
                self.evaluate_param(AnimParam::CropWidth, time_sec),
                self.evaluate_param(AnimParam::CropHeight, time_sec),
            )
        };
        CropRect {
            x: sanitize_finite_f32(cx, 0.0).clamp(0.0, 0.99),
            y: sanitize_finite_f32(cy, 0.0).clamp(0.0, 0.99),
            width: sanitize_finite_f32(cw, 1.0).clamp(0.01, 1.0),
            height: sanitize_finite_f32(ch, 1.0).clamp(0.01, 1.0),
            aspect: base.get_aspect(),
        }
    }

    /// Evaluates effective [`VideoPsGrade`] incorporating animated `exposure`, `saturation` and `blur_radius`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `VideoPsGrade` - Evaluated grading pipeline state.
    pub fn effective_grade_at(&self, time_sec: f64) -> VideoPsGrade {
        let mut grade: VideoPsGrade = self.get_grade().clone();
        if self.get_keyframes().contains_key(&AnimParam::Exposure) {
            let exp: f32 =
                sanitize_finite_f32(self.evaluate_param(AnimParam::Exposure, time_sec), 0.0);
            grade.get_mut_adjustments().set_exposure(exp);
        }
        if self.get_keyframes().contains_key(&AnimParam::Saturation) {
            let sat: f32 =
                sanitize_finite_f32(self.evaluate_param(AnimParam::Saturation, time_sec), 0.0);
            grade.get_mut_adjustments().set_saturation(sat);
        }
        if self.get_keyframes().contains_key(&AnimParam::BlurRadius) {
            let blur: f32 =
                sanitize_finite_f32(self.evaluate_param(AnimParam::BlurRadius, time_sec), 0.0)
                    .max(0.0);
            grade.set_blur_radius(blur);
        }
        grade
    }

    /// Evaluates effective embedded clip audio volume at `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `f32` - Effective linear audio volume (`>= 0.0`).
    pub fn effective_volume_at(&self, time_sec: f64) -> f32 {
        sanitize_finite_f32(self.evaluate_param(AnimParam::Volume, time_sec), 1.0).max(0.0)
    }

    /// Returns the timeline duration of this clip in seconds accounting for constant speed or [`SpeedRamp`].
    ///
    /// # Returns
    /// - `f64` - Positive timeline duration in seconds.
    pub fn timeline_duration_sec(&self) -> f64 {
        let span: f64 = (self.get_source_out_sec() - self.get_source_in_sec()).max(0.0);
        if self.get_speed_ramp().is_empty() {
            let rate: f64 = self.get_speed().clamp(0.1, 16.0);
            span / rate
        } else {
            self.get_speed_ramp()
                .timeline_duration_for_span(span, self.get_speed())
        }
    }

    /// Returns the exclusive end time of this clip on the timeline in seconds.
    ///
    /// # Returns
    /// - `f64` - Timeline out-point in seconds.
    pub fn timeline_end_sec(&self) -> f64 {
        self.get_timeline_start_sec() + self.timeline_duration_sec()
    }

    /// Maps a timeline timestamp inside this clip to its source media timestamp using exact speed integration.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Option<f64>` - Corresponding source time if the clip covers `timeline_sec`.
    pub fn source_time_at(&self, timeline_sec: f64) -> Option<f64> {
        let start: f64 = self.get_timeline_start_sec();
        let end: f64 = self.timeline_end_sec();
        if timeline_sec < start || timeline_sec >= end {
            return None;
        }
        if let Some(frozen) = self.freeze_frame_sec() {
            return Some(frozen.clamp(self.get_source_in_sec(), self.get_source_out_sec()));
        }
        let elapsed: f64 = (timeline_sec - start).max(0.0);
        let local: f64 = if self.get_speed_ramp().is_empty() {
            elapsed * self.get_speed().clamp(0.1, 16.0)
        } else {
            self.get_speed_ramp()
                .integrate_source_offset(elapsed, self.get_speed())
        };
        let src: f64 = if self.get_reversed() {
            (self.get_source_out_sec() - local).max(self.get_source_in_sec())
        } else {
            (self.get_source_in_sec() + local).min(self.get_source_out_sec())
        };
        Some(src)
    }
}

/// Default empty 1080p 30fps timeline project with one video and one audio track.
impl Default for TimelineProject {
    /// Creates a standard 1920x1080 30fps project.
    ///
    /// # Returns
    /// - `Self` - Default timeline project.
    fn default() -> Self {
        Self::new(
            DEFAULT_PROJECT_NAME.to_string(),
            DEFAULT_WIDTH,
            DEFAULT_HEIGHT,
            DEFAULT_FPS,
        )
    }
}

/// Inherent implementation of [`TimelineProject`].
impl TimelineProject {
    /// Creates a new timeline project with one default video track and one audio track.
    ///
    /// # Arguments
    /// - `String` - Project name.
    /// - `u32` - Canvas width in pixels.
    /// - `u32` - Canvas height in pixels.
    /// - `f64` - Timeline frame rate in fps.
    ///
    /// # Returns
    /// - `Self` - Initialized project.
    pub fn new(name: String, width: u32, height: u32, fps: f64) -> Self {
        let w: u32 = width.max(16);
        let h: u32 = height.max(16);
        let rate: f64 = if fps.is_finite() && fps > 0.0 {
            fps
        } else {
            DEFAULT_FPS
        };
        Self {
            name,
            width: w,
            height: h,
            fps: rate,
            aspect: AspectPreset::Widescreen16x9,
            playhead_sec: 0.0,
            next_id: 3,
            video_tracks: vec![VideoTrack {
                id: 1,
                name: DEFAULT_TRACK_VIDEO.to_string(),
                visible: true,
                locked: false,
                opacity: 1.0,
                blend: BlendMode::Normal,
                adjustment_track: false,
                clips: Vec::new(),
            }],
            audio_tracks: vec![AudioTrack {
                id: 2,
                name: DEFAULT_TRACK_AUDIO.to_string(),
                muted: false,
                solo: false,
                gain: 1.0,
                pan: 0.0,
                clips: Vec::new(),
                effects: AudioEffects::standard_3band(),
            }],
            subtitle_tracks: Vec::new(),
            markers: Vec::new(),
            use_proxies: false,
        }
    }

    /// Allocates the next unique entity identifier in this project.
    ///
    /// # Returns
    /// - `u64` - Fresh unique ID.
    pub fn allocate_id(&mut self) -> u64 {
        let id: u64 = self.get_next_id();
        self.set_next_id(id + 1);
        id
    }

    /// Computes total timeline duration in seconds across all video, audio and subtitle tracks.
    ///
    /// # Returns
    /// - `f64` - Maximum timeline end time in seconds.
    pub fn duration_sec(&self) -> f64 {
        let v_max: f64 = self
            .get_video_tracks()
            .iter()
            .flat_map(|t: &VideoTrack| t.get_clips().iter())
            .map(|c: &VideoClip| c.timeline_end_sec())
            .fold(0.0_f64, f64::max);
        let a_max: f64 = self
            .get_audio_tracks()
            .iter()
            .flat_map(|t: &AudioTrack| t.get_clips().iter())
            .map(|c: &AudioClip| c.timeline_end_sec())
            .fold(0.0_f64, f64::max);
        let s_max: f64 = self
            .get_subtitle_tracks()
            .iter()
            .flat_map(|t: &SubtitleTrack| t.get_cues().iter())
            .map(|c: &SubtitleCue| c.get_end_sec())
            .fold(0.0_f64, f64::max);
        v_max.max(a_max).max(s_max)
    }

    /// Serializes this timeline project into pretty `.dvid` JSON.
    ///
    /// # Returns
    /// - `Result<String, String>` - JSON project string or serialization error.
    pub fn to_json(&self) -> Result<String, String> {
        to_string_pretty(self).map_err(|_| ERR_PROJECT_JSON.to_string())
    }

    /// Deserializes a `.dvid` JSON project string.
    ///
    /// # Arguments
    /// - `&str` - Serialized `.dvid` JSON text.
    ///
    /// # Returns
    /// - `Result<Self, String>` - Parsed project or error.
    pub fn from_json(text: &str) -> Result<Self, String> {
        from_str(text).map_err(|_| ERR_PROJECT_JSON.to_string())
    }

    /// Imports a legacy `.dcut` text project into a full multi-track [`TimelineProject`].
    ///
    /// # Arguments
    /// - `&str` - Legacy `.dcut` file text.
    ///
    /// # Returns
    /// - `Result<Self, String>` - Converted timeline project or parse error.
    pub fn from_legacy_dcut(text: &str) -> Result<Self, String> {
        parse_legacy_dcut(text)
    }

    /// Serializes this timeline project into `.dcut` key=value text including temporal effects, timecode burn-in and [`TitlePreset`] directives.
    ///
    /// # Returns
    /// - `String` - Portable `.dcut` project representation.
    pub fn to_legacy_dcut(&self) -> String {
        serialize_legacy_dcut(self)
    }

    /// Exports this timeline project as a CMX 3600 EDL interchange text document.
    ///
    /// # Returns
    /// - `String` - CMX 3600 EDL text interoperable with Premiere, DaVinci Resolve and Avid.
    pub fn to_edl(&self) -> String {
        export_project_edl(self)
    }

    /// Imports a CMX 3600 EDL text document into a multi-track [`TimelineProject`].
    ///
    /// # Arguments
    /// - `&str` - Raw UTF-8 CMX 3600 EDL text.
    ///
    /// # Returns
    /// - `Result<Self, String>` - Parsed timeline project or format error.
    pub fn from_edl(text: &str) -> Result<Self, String> {
        import_project_edl(text)
    }

    /// Exports this timeline project as a well-formed Final Cut Pro FCPXML 1.9 document.
    ///
    /// # Returns
    /// - `String` - Well-formed FCPXML 1.9 XML string.
    pub fn to_fcpxml(&self) -> String {
        export_project_fcpxml(self)
    }

    /// Exports timeline [`TimelineMarker`]s as YouTube / social description chapter timestamps (`MM:SS Title`).
    ///
    /// # Returns
    /// - `String` - Chronological multi-line chapter list text.
    pub fn export_chapters_text(&self) -> String {
        export_project_chapters_text(self)
    }

    /// Exports timeline [`TimelineMarker`]s as an FFmpeg `;FFMETADATA1` chapters metadata document.
    ///
    /// # Returns
    /// - `String` - FFmpeg metadata text with `[CHAPTER]` sections.
    pub fn export_ffmpeg_chapters_metadata(&self) -> String {
        export_project_ffmpeg_chapters(self)
    }

    /// Audits this timeline project for pre-export structural, media, overlap, marker and keyframe issues.
    ///
    /// # Returns
    /// - `ProjectHealthReport` - Structured diagnostic report suitable for pre-export and Agent QA gates.
    pub fn audit_health(&self) -> ProjectHealthReport {
        audit_project_health(self)
    }
}

/// Default empty video editing session.
impl Default for VideoSession {
    /// Creates an empty session with default 1080p 30fps project.
    ///
    /// # Returns
    /// - `Self` - Fresh video session.
    fn default() -> Self {
        Self::new(TimelineProject::default())
    }
}

/// Clones a [`VideoSession`] assigning a fresh unique `project_id` so cloned sessions never collide in a shared [`VideoWorkspaceCache`].
impl Clone for VideoSession {
    /// Clones timeline state, history and shared cache/pool attachments under a fresh unique `project_id`.
    ///
    /// # Returns
    /// - `Self` - Independent session clone with its own unique `project_id`.
    fn clone(&self) -> Self {
        let Self {
            project,
            undo_stack,
            redo_stack,
            revision,
            cache_epoch,
            saved_revision,
            memory_sources,
            frame_cache,
            render_cache,
            shared_cache,
            lut_cache,
            stream_pool,
            ..
        } = self;
        let project_id: u64 = NEXT_VIDEO_PROJECT_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            project_id,
            project: project.clone(),
            undo_stack: undo_stack.clone(),
            redo_stack: redo_stack.clone(),
            revision: *revision,
            cache_epoch: *cache_epoch,
            saved_revision: *saved_revision,
            memory_sources: memory_sources.clone(),
            frame_cache: frame_cache.clone(),
            concurrent_frame_cache: Arc::new(Mutex::new(FrameCache::new(DEFAULT_CACHE_CAPACITY))),
            render_cache: render_cache.clone(),
            shared_cache: shared_cache.as_ref().map(Arc::clone),
            lut_cache: lut_cache.clone(),
            concurrent_lut_cache: Arc::new(Mutex::new(lut_cache.clone())),
            stream_pool: Arc::clone(stream_pool),
        }
    }
}

/// Evicts this session's cached frames from any attached shared [`VideoWorkspaceCache`] when dropped.
impl Drop for VideoSession {
    /// Reclaims resident shared-cache bytes owned by this session on drop.
    fn drop(&mut self) {
        let _: usize = self.evict_shared_cache();
    }
}

/// Inherent implementation of [`VideoSession`].
impl VideoSession {
    /// Creates a new video editing session around a timeline project.
    ///
    /// # Arguments
    /// - `TimelineProject` - Initial project state.
    ///
    /// # Returns
    /// - `Self` - Clean session at revision 0 with a unique `project_id`.
    pub fn new(project: TimelineProject) -> Self {
        let project_id: u64 = NEXT_VIDEO_PROJECT_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            project_id,
            project,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            revision: 0,
            cache_epoch: 0,
            saved_revision: 0,
            memory_sources: BTreeMap::new(),
            frame_cache: FrameCache::new(DEFAULT_CACHE_CAPACITY),
            concurrent_frame_cache: Arc::new(Mutex::new(FrameCache::new(DEFAULT_CACHE_CAPACITY))),
            render_cache: VideoFrameCache::new(DEFAULT_RENDER_CACHE_CAPACITY),
            shared_cache: None,
            lut_cache: BTreeMap::new(),
            concurrent_lut_cache: Arc::new(Mutex::new(BTreeMap::new())),
            stream_pool: Arc::new(StreamingDecoderPool::default()),
        }
    }

    /// Stores the optional shared [`VideoWorkspaceCache`] handle on this session.
    ///
    /// # Arguments
    /// - `Option<Arc<VideoWorkspaceCache>>` - Optional shared cache handle.
    fn set_shared_cache(&mut self, cache: Option<Arc<VideoWorkspaceCache>>) {
        self.shared_cache = cache;
    }

    /// Replaces the [`StreamingDecoderPool`] handle on this session.
    ///
    /// # Arguments
    /// - `Arc<StreamingDecoderPool>` - Shared thread-safe decoder pool handle.
    fn set_stream_pool(&mut self, pool: Arc<StreamingDecoderPool>) {
        self.stream_pool = pool;
    }

    /// Attaches a shared multi-project [`VideoWorkspaceCache`] to this session for sharded cross-project caching.
    ///
    /// # Arguments
    /// - `Arc<VideoWorkspaceCache>` - Shared multi-project workspace frame cache.
    pub fn attach_shared_cache(&mut self, cache: Arc<VideoWorkspaceCache>) {
        if let Some(prev) = self.try_get_shared_cache()
            && !Arc::ptr_eq(&prev, &cache)
        {
            let _: usize = prev.evict_project(self.get_project_id());
        }
        self.set_shared_cache(Some(cache));
    }

    /// Detaches any shared [`VideoWorkspaceCache`] from this session and evicts this project's cached entries.
    pub fn detach_shared_cache(&mut self) {
        let prev: Option<Arc<VideoWorkspaceCache>> = self.try_get_shared_cache();
        self.set_shared_cache(None);
        if let Some(cache) = prev {
            let _: usize = cache.evict_project(self.get_project_id());
        }
    }

    /// Returns the attached shared [`VideoWorkspaceCache`] handle if configured.
    ///
    /// # Returns
    /// - `Option<Arc<VideoWorkspaceCache>>` - Attached shared workspace cache handle.
    pub fn try_get_shared_cache(&self) -> Option<Arc<VideoWorkspaceCache>> {
        let Self { shared_cache, .. } = self;
        shared_cache.as_ref().map(Arc::clone)
    }

    /// Evicts all entries belonging to this session from its attached [`VideoWorkspaceCache`].
    ///
    /// # Returns
    /// - `usize` - Number of frames evicted (`0` if no shared cache is attached).
    pub fn evict_shared_cache(&self) -> usize {
        self.try_get_shared_cache()
            .map_or(0, |c: Arc<VideoWorkspaceCache>| {
                c.evict_project(self.get_project_id())
            })
    }

    /// Attaches a shared process-wide [`StreamingDecoderPool`] so multiple sessions reuse bounded FFmpeg pipes.
    ///
    /// # Arguments
    /// - `Arc<StreamingDecoderPool>` - Shared thread-safe streaming decoder pool.
    pub fn attach_stream_pool(&mut self, pool: Arc<StreamingDecoderPool>) {
        self.set_stream_pool(pool);
    }

    /// Invalidates all cached rendered timeline frames and advances the strictly monotonic cache epoch.
    pub fn invalidate_render_cache(&mut self) {
        let next_epoch: u64 = self.get_cache_epoch().wrapping_add(1);
        self.set_cache_epoch(next_epoch);
        self.get_mut_render_cache().invalidate();
        if let Some(ws_cache) = self.try_get_shared_cache() {
            let _: usize = ws_cache.evict_project_before_epoch(self.get_project_id(), next_epoch);
        }
    }

    /// Toggles project proxy playback mode and invalidates the rendered frame cache.
    ///
    /// # Arguments
    /// - `bool` - True to decode configured low-resolution proxy files when available.
    pub fn set_use_proxies(&mut self, enabled: bool) {
        self.get_mut_project().set_use_proxies(enabled);
        self.invalidate_render_cache();
    }

    /// Computes a lightweight revision key combining monotonic `cache_epoch` with key project geometry and proxy flags.
    ///
    /// # Returns
    /// - `u64` - Combined cache revision tag.
    fn render_cache_revision_key(&self) -> u64 {
        let p: &TimelineProject = self.get_project();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let words: [u64; 8] = [
            self.get_cache_epoch(),
            self.get_revision(),
            u64::from(p.get_use_proxies()),
            u64::from(p.get_width()),
            u64::from(p.get_height()),
            p.get_fps().to_bits(),
            p.get_next_id(),
            ((p.get_video_tracks().len() as u64) << 16) ^ (p.get_subtitle_tracks().len() as u64),
        ];
        for w in words {
            h ^= w;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    /// Returns total FFmpeg streaming decoder process spawns performed by this session's pool.
    ///
    /// # Returns
    /// - `u64` - Cumulative persistent stream spawn count.
    pub fn stream_spawn_count(&self) -> u64 {
        self.get_stream_pool().total_spawns()
    }

    /// Closes all active persistent FFmpeg streaming pipes held by this session.
    pub fn close_streams(&mut self) {
        let _: usize = self.get_stream_pool().close_all();
    }

    /// Reports whether the timeline has uncommitted changes relative to the last save point.
    ///
    /// # Returns
    /// - `bool` - True when modified since save.
    pub fn is_dirty(&self) -> bool {
        self.get_revision() != self.get_saved_revision()
    }

    /// Marks the current revision as cleanly saved.
    pub fn mark_saved(&mut self) {
        let rev: u64 = self.get_revision();
        self.set_saved_revision(rev);
    }

    /// Registers an in-memory sequence of RGBA32F frames for cross-platform editing and testing.
    ///
    /// # Arguments
    /// - `String` - Unique source identifier.
    /// - `Vec<Rgba32FImage>` - Ordered frames.
    pub fn register_memory_source(&mut self, source_id: String, frames: Vec<Rgba32FImage>) {
        self.get_mut_memory_sources()
            .insert(source_id, Arc::new(frames));
        self.get_mut_frame_cache().clear();
        let mut guard: MutexGuard<'_, FrameCache> = self
            .get_concurrent_frame_cache()
            .lock()
            .unwrap_or_else(|e: PoisonError<MutexGuard<'_, FrameCache>>| e.into_inner());
        guard.clear();
        drop(guard);
        self.invalidate_render_cache();
    }

    /// Records a named undo snapshot before applying a project mutation.
    ///
    /// # Arguments
    /// - `&str` - Human-readable operation label.
    pub fn push_undo(&mut self, label: &str) {
        let snapshot: TimelineProject = self.get_project().clone();
        let stack: &mut Vec<(String, TimelineProject)> = self.get_mut_undo_stack();
        if stack.len() >= MAX_UNDO_DEPTH {
            stack.remove(0);
        }
        stack.push((label.to_string(), snapshot));
        self.get_mut_redo_stack().clear();
        let rev: u64 = self.get_revision() + 1;
        self.set_revision(rev);
        self.invalidate_render_cache();
    }

    /// Undoes the most recent timeline edit.
    ///
    /// # Returns
    /// - `Result<String, String>` - Label of the undone operation or an empty-history error.
    pub fn undo(&mut self) -> Result<String, String> {
        let (label, previous): (String, TimelineProject) = self
            .get_mut_undo_stack()
            .pop()
            .ok_or_else(|| ERR_EMPTY_HISTORY.to_string())?;
        let current: TimelineProject = self.get_project().clone();
        self.get_mut_redo_stack().push((label.clone(), current));
        self.set_project(previous);
        let rev: u64 = self.get_revision().saturating_sub(1);
        self.set_revision(rev);
        self.invalidate_render_cache();
        Ok(label)
    }

    /// Redoes the most recently undone timeline edit.
    ///
    /// # Returns
    /// - `Result<String, String>` - Label of the redone operation or an empty-history error.
    pub fn redo(&mut self) -> Result<String, String> {
        let (label, next): (String, TimelineProject) = self
            .get_mut_redo_stack()
            .pop()
            .ok_or_else(|| ERR_EMPTY_HISTORY.to_string())?;
        let current: TimelineProject = self.get_project().clone();
        self.get_mut_undo_stack().push((label.clone(), current));
        self.set_project(next);
        let rev: u64 = self.get_revision() + 1;
        self.set_revision(rev);
        self.invalidate_render_cache();
        Ok(label)
    }

    /// Adds a new video or adjustment track to the top of the track stack.
    ///
    /// # Arguments
    /// - `String` - Track display name.
    /// - `bool` - True to create a non-destructive adjustment track.
    ///
    /// # Returns
    /// - `u64` - Identifier of the newly created track.
    pub fn add_video_track(&mut self, name: String, adjustment_track: bool) -> u64 {
        self.push_undo(DEFAULT_TRACK_VIDEO);
        let id: u64 = self.get_mut_project().allocate_id();
        self.get_mut_project()
            .get_mut_video_tracks()
            .push(VideoTrack {
                id,
                name,
                visible: true,
                locked: false,
                opacity: 1.0,
                blend: BlendMode::Normal,
                adjustment_track,
                clips: Vec::new(),
            });
        id
    }

    /// Adds a new audio track to the timeline mixer.
    ///
    /// # Arguments
    /// - `String` - Audio track display name.
    ///
    /// # Returns
    /// - `u64` - Identifier of the newly created audio track.
    pub fn add_audio_track(&mut self, name: String) -> u64 {
        self.push_undo(DEFAULT_TRACK_AUDIO);
        let id: u64 = self.get_mut_project().allocate_id();
        self.get_mut_project()
            .get_mut_audio_tracks()
            .push(AudioTrack {
                id,
                name,
                muted: false,
                solo: false,
                gain: 1.0,
                pan: 0.0,
                clips: Vec::new(),
                effects: AudioEffects::standard_3band(),
            });
        id
    }

    /// Appends an audio clip to the specified audio track (creating a default track if needed).
    ///
    /// # Arguments
    /// - `u64` - Target audio track ID (or `0` to target the first audio track).
    /// - `AudioClip` - Audio clip to insert (its ID is reassigned if zero).
    ///
    /// # Returns
    /// - `Result<u64, String>` - Assigned audio clip ID or validation error.
    pub fn add_audio_clip(&mut self, track_id: u64, mut clip: AudioClip) -> Result<u64, String> {
        if clip.get_source_out_sec() <= clip.get_source_in_sec()
            || !clip.get_timeline_start_sec().is_finite()
            || clip.get_timeline_start_sec() < 0.0
        {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let target_tid: u64 = if track_id == 0 {
            if let Some(first) = self.get_project().get_audio_tracks().first() {
                first.get_id()
            } else {
                self.add_audio_track(DEFAULT_TRACK_AUDIO.to_string())
            }
        } else {
            let exists: bool = self
                .get_project()
                .get_audio_tracks()
                .iter()
                .any(|t: &AudioTrack| t.get_id() == track_id);
            if !exists {
                return Err(ERR_TRACK_NOT_FOUND.to_string());
            }
            track_id
        };
        self.push_undo(DEFAULT_TRACK_AUDIO);
        if clip.get_id() == 0 {
            let id: u64 = self.get_mut_project().allocate_id();
            clip.set_id(id);
        }
        let assigned: u64 = clip.get_id();
        if let Some(track) = self
            .get_mut_project()
            .get_mut_audio_tracks()
            .iter_mut()
            .find(|t: &&mut AudioTrack| t.get_id() == target_tid)
        {
            track.get_mut_clips().push(clip);
            track
                .get_mut_clips()
                .sort_by(|a: &AudioClip, b: &AudioClip| {
                    a.get_timeline_start_sec()
                        .total_cmp(&b.get_timeline_start_sec())
                });
        }
        Ok(assigned)
    }

    /// Finds an immutable reference to an audio clip by ID across all audio tracks.
    ///
    /// # Arguments
    /// - `u64` - Audio clip identifier.
    ///
    /// # Returns
    /// - `Option<&AudioClip>` - Matching audio clip if present.
    pub fn find_audio_clip(&self, clip_id: u64) -> Option<&AudioClip> {
        self.get_project()
            .get_audio_tracks()
            .iter()
            .flat_map(|t: &AudioTrack| t.get_clips().iter())
            .find(|c: &&AudioClip| c.get_id() == clip_id)
    }

    /// Applies a mutation closure to an audio clip by ID while recording an undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target audio clip ID.
    /// - `F` - Mutation closure receiving `&mut AudioClip`.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or clip-not-found error.
    pub fn mutate_audio_clip<F>(&mut self, clip_id: u64, op: F) -> Result<(), String>
    where
        F: FnOnce(&mut AudioClip),
    {
        if self.find_audio_clip(clip_id).is_none() {
            return Err(ERR_CLIP_NOT_FOUND.to_string());
        }
        self.push_undo(DEFAULT_TRACK_AUDIO);
        for track in self.get_mut_project().get_mut_audio_tracks().iter_mut() {
            if let Some(clip) = track
                .get_mut_clips()
                .iter_mut()
                .find(|c: &&mut AudioClip| c.get_id() == clip_id)
            {
                op(clip);
                return Ok(());
            }
        }
        Err(ERR_CLIP_NOT_FOUND.to_string())
    }

    /// Splits an audio clip at `split_sec` into two contiguous clips, partitioning fades and keyframes.
    ///
    /// # Arguments
    /// - `u64` - Audio clip ID to split.
    /// - `f64` - Split position on the timeline in seconds.
    ///
    /// # Returns
    /// - `Result<(u64, u64), String>` - Left and newly allocated right audio clip IDs.
    pub fn split_audio_clip_at(
        &mut self,
        clip_id: u64,
        split_sec: f64,
    ) -> Result<(u64, u64), String> {
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_audio_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let orig: AudioClip = self.get_project().get_audio_tracks()[ti].get_clips()[ci].clone();
        let start: f64 = orig.get_timeline_start_sec();
        let end: f64 = orig.timeline_end_sec();
        if !split_sec.is_finite() || split_sec <= start + 1.0e-4 || split_sec >= end - 1.0e-4 {
            return Err(ERR_INVALID_SPLIT.to_string());
        }
        self.push_undo(DEFAULT_TRACK_AUDIO);
        let right_id: u64 = self.get_mut_project().allocate_id();
        let cut_src: f64 =
            (orig.get_source_in_sec() + (split_sec - start)).min(orig.get_source_out_sec());
        let mut left_clip: AudioClip = orig.clone();
        let mut right_clip: AudioClip = orig.clone();
        left_clip.set_source_out_sec(cut_src).set_fade_out_sec(0.0);
        right_clip
            .set_id(right_id)
            .set_timeline_start_sec(split_sec)
            .set_source_in_sec(cut_src)
            .set_fade_in_sec(0.0);
        Self::split_param_keyframes(
            left_clip.get_mut_keyframes(),
            right_clip.get_mut_keyframes(),
            split_sec,
        );
        let clips: &mut Vec<AudioClip> =
            self.get_mut_project().get_mut_audio_tracks()[ti].get_mut_clips();
        clips[ci] = left_clip;
        clips.insert(ci + 1, right_clip);
        Ok((clip_id, right_id))
    }

    /// Trims an audio clip's source in/out boundaries with undo tracking.
    ///
    /// # Arguments
    /// - `u64` - Audio clip identifier.
    /// - `f64` - New inclusive source in-point in seconds.
    /// - `f64` - New exclusive source out-point in seconds.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or validation error.
    pub fn trim_audio_clip(
        &mut self,
        clip_id: u64,
        source_in_sec: f64,
        source_out_sec: f64,
    ) -> Result<(), String> {
        let valid: bool = source_in_sec.is_finite()
            && source_out_sec.is_finite()
            && source_in_sec >= 0.0
            && source_out_sec > source_in_sec;
        if !valid {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        self.mutate_audio_clip(clip_id, |clip: &mut AudioClip| {
            clip.set_source_in_sec(source_in_sec)
                .set_source_out_sec(source_out_sec);
        })
    }

    /// Deletes an audio clip and optionally ripples subsequent clips on the same audio track earlier.
    ///
    /// # Arguments
    /// - `u64` - Audio clip identifier to remove.
    /// - `bool` - Shift later clips on the same audio track backward by the removed duration.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or clip-not-found error.
    pub fn remove_audio_clip(&mut self, clip_id: u64, ripple: bool) -> Result<(), String> {
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_audio_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        self.push_undo(DEFAULT_TRACK_AUDIO);
        let clips: &mut Vec<AudioClip> =
            self.get_mut_project().get_mut_audio_tracks()[ti].get_mut_clips();
        let removed: AudioClip = clips.remove(ci);
        if ripple {
            let gap: f64 = removed.timeline_duration_sec();
            let threshold: f64 = removed.get_timeline_start_sec();
            for clip in clips.iter_mut() {
                if clip.get_timeline_start_sec() > threshold {
                    let next: f64 = (clip.get_timeline_start_sec() - gap).max(0.0);
                    clip.set_timeline_start_sec(next);
                }
            }
        }
        Ok(())
    }

    /// Mutates mixer settings on an audio track while recording an undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target audio track ID.
    /// - `F` - Mutation closure receiving `&mut AudioTrack`.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or track-not-found error.
    pub fn mutate_audio_track<F>(&mut self, track_id: u64, op: F) -> Result<(), String>
    where
        F: FnOnce(&mut AudioTrack),
    {
        let exists: bool = self
            .get_project()
            .get_audio_tracks()
            .iter()
            .any(|t: &AudioTrack| t.get_id() == track_id);
        if !exists {
            return Err(ERR_TRACK_NOT_FOUND.to_string());
        }
        self.push_undo(DEFAULT_TRACK_AUDIO);
        for track in self.get_mut_project().get_mut_audio_tracks().iter_mut() {
            if track.get_id() == track_id {
                op(track);
                return Ok(());
            }
        }
        Err(ERR_TRACK_NOT_FOUND.to_string())
    }

    /// Adds a new visible subtitle track to the timeline project.
    ///
    /// # Arguments
    /// - `String` - Track display name.
    ///
    /// # Returns
    /// - `u64` - Newly allocated subtitle track identifier.
    pub fn add_subtitle_track(&mut self, name: String) -> u64 {
        self.push_undo(DEFAULT_SUBTITLE_TRACK_NAME);
        let id: u64 = self.get_mut_project().allocate_id();
        self.get_mut_project()
            .get_mut_subtitle_tracks()
            .push(SubtitleTrack::new(id, name));
        id
    }

    /// Appends a subtitle cue to the specified subtitle track keeping cues sorted by start time.
    ///
    /// # Arguments
    /// - `u64` - Target subtitle track ID.
    /// - `SubtitleCue` - Subtitle cue to insert (ID allocated if zero).
    ///
    /// # Returns
    /// - `Result<u64, String>` - Assigned cue ID or validation error.
    pub fn add_subtitle_cue(&mut self, track_id: u64, mut cue: SubtitleCue) -> Result<u64, String> {
        if !cue.get_start_sec().is_finite()
            || !cue.get_end_sec().is_finite()
            || cue.get_end_sec() <= cue.get_start_sec()
        {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let exists: bool = self
            .get_project()
            .get_subtitle_tracks()
            .iter()
            .any(|t: &SubtitleTrack| t.get_id() == track_id);
        if !exists {
            return Err(ERR_SUBTITLE_TRACK_NOT_FOUND.to_string());
        }
        self.push_undo(DEFAULT_SUBTITLE_TRACK_NAME);
        if cue.get_id() == 0 {
            let id: u64 = self.get_mut_project().allocate_id();
            cue.set_id(id);
        }
        let assigned: u64 = cue.get_id();
        if let Some(track) = self
            .get_mut_project()
            .get_mut_subtitle_tracks()
            .iter_mut()
            .find(|t: &&mut SubtitleTrack| t.get_id() == track_id)
        {
            track.get_mut_cues().push(cue);
            track
                .get_mut_cues()
                .sort_by(|a: &SubtitleCue, b: &SubtitleCue| {
                    a.get_start_sec().total_cmp(&b.get_start_sec())
                });
        }
        Ok(assigned)
    }

    /// Parses an SRT, WebVTT or ASS subtitle document and adds it as a new subtitle track.
    ///
    /// # Arguments
    /// - `String` - Track display label.
    /// - `&str` - Raw UTF-8 subtitle document text.
    /// - `SubtitleFormat` - Format of `content`.
    ///
    /// # Returns
    /// - `Result<u64, String>` - Newly created subtitle track identifier or parse error.
    pub fn import_subtitles(
        &mut self,
        name: String,
        content: &str,
        format: SubtitleFormat,
    ) -> Result<u64, String> {
        let mut parsed: Vec<SubtitleCue> = SubtitleIo::parse(content, format)?;
        self.push_undo(DEFAULT_SUBTITLE_TRACK_NAME);
        let track_id: u64 = self.get_mut_project().allocate_id();
        for cue in parsed.iter_mut() {
            let cid: u64 = self.get_mut_project().allocate_id();
            cue.set_id(cid);
        }
        let mut track: SubtitleTrack = SubtitleTrack::new(track_id, name);
        track.set_cues(parsed);
        self.get_mut_project().get_mut_subtitle_tracks().push(track);
        Ok(track_id)
    }

    /// Serializes a subtitle track's cues into SRT, WebVTT or ASS text.
    ///
    /// # Arguments
    /// - `u64` - Source subtitle track ID.
    /// - `SubtitleFormat` - Desired output format.
    ///
    /// # Returns
    /// - `Result<String, String>` - Serialized subtitle text or track-not-found error.
    pub fn export_subtitles(
        &self,
        track_id: u64,
        format: SubtitleFormat,
    ) -> Result<String, String> {
        let track: &SubtitleTrack = self
            .get_project()
            .get_subtitle_tracks()
            .iter()
            .find(|t: &&SubtitleTrack| t.get_id() == track_id)
            .ok_or_else(|| ERR_SUBTITLE_TRACK_NOT_FOUND.to_string())?;
        Ok(SubtitleIo::serialize(track.get_cues(), format))
    }

    /// Mutates a subtitle track with undo tracking.
    ///
    /// # Arguments
    /// - `u64` - Target subtitle track ID.
    /// - `F` - Mutation closure receiving `&mut SubtitleTrack`.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or track-not-found error.
    pub fn mutate_subtitle_track<F>(&mut self, track_id: u64, op: F) -> Result<(), String>
    where
        F: FnOnce(&mut SubtitleTrack),
    {
        let exists: bool = self
            .get_project()
            .get_subtitle_tracks()
            .iter()
            .any(|t: &SubtitleTrack| t.get_id() == track_id);
        if !exists {
            return Err(ERR_SUBTITLE_TRACK_NOT_FOUND.to_string());
        }
        self.push_undo(DEFAULT_SUBTITLE_TRACK_NAME);
        for track in self.get_mut_project().get_mut_subtitle_tracks().iter_mut() {
            if track.get_id() == track_id {
                op(track);
                return Ok(());
            }
        }
        Err(ERR_SUBTITLE_TRACK_NOT_FOUND.to_string())
    }

    /// Mutates properties on a video track (visibility, lock, opacity, blend) with undo tracking.
    ///
    /// # Arguments
    /// - `u64` - Target video track ID.
    /// - `F` - Mutation closure receiving `&mut VideoTrack`.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or track-not-found error.
    pub fn mutate_video_track<F>(&mut self, track_id: u64, op: F) -> Result<(), String>
    where
        F: FnOnce(&mut VideoTrack),
    {
        let exists: bool = self
            .get_project()
            .get_video_tracks()
            .iter()
            .any(|t: &VideoTrack| t.get_id() == track_id);
        if !exists {
            return Err(ERR_TRACK_NOT_FOUND.to_string());
        }
        self.push_undo(DEFAULT_TRACK_VIDEO);
        for track in self.get_mut_project().get_mut_video_tracks().iter_mut() {
            if track.get_id() == track_id {
                op(track);
                return Ok(());
            }
        }
        Err(ERR_TRACK_NOT_FOUND.to_string())
    }

    /// Appends a video clip to the specified video track.
    ///
    /// # Arguments
    /// - `u64` - Target video track ID.
    /// - `VideoClip` - Clip to insert (its ID is reassigned if zero).
    ///
    /// # Returns
    /// - `Result<u64, String>` - Assigned clip ID or track-not-found/locked error.
    pub fn add_video_clip(&mut self, track_id: u64, mut clip: VideoClip) -> Result<u64, String> {
        if clip.get_source_out_sec() <= clip.get_source_in_sec() || clip.get_speed() <= 0.0 {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let target_track: &VideoTrack = self
            .get_project()
            .get_video_tracks()
            .iter()
            .find(|t: &&VideoTrack| t.get_id() == track_id)
            .ok_or_else(|| ERR_TRACK_NOT_FOUND.to_string())?;
        if target_track.get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        self.push_undo(DEFAULT_CLIP_NAME);
        if clip.get_id() == 0 {
            let id: u64 = self.get_mut_project().allocate_id();
            clip.set_id(id);
        }
        let assigned: u64 = clip.get_id();
        if let Some(track) = self
            .get_mut_project()
            .get_mut_video_tracks()
            .iter_mut()
            .find(|t: &&mut VideoTrack| t.get_id() == track_id)
        {
            track.get_mut_clips().push(clip);
            track
                .get_mut_clips()
                .sort_by(|a: &VideoClip, b: &VideoClip| {
                    a.get_timeline_start_sec()
                        .total_cmp(&b.get_timeline_start_sec())
                });
        }
        Ok(assigned)
    }

    /// Splits an existing video clip cleanly at a timeline timestamp into two contiguous clips.
    ///
    /// # Arguments
    /// - `u64` - Clip identifier to split.
    /// - `f64` - Split position on the timeline in seconds.
    ///
    /// # Returns
    /// - `Result<(u64, u64), String>` - Left and newly created right clip IDs.
    pub fn split_clip_at(&mut self, clip_id: u64, split_sec: f64) -> Result<(u64, u64), String> {
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        let orig: VideoClip = self.get_project().get_video_tracks()[ti].get_clips()[ci].clone();
        let start: f64 = orig.get_timeline_start_sec();
        let end: f64 = orig.timeline_end_sec();
        if !split_sec.is_finite() || split_sec <= start + 1.0e-4 || split_sec >= end - 1.0e-4 {
            return Err(ERR_INVALID_SPLIT.to_string());
        }
        self.push_undo(DEFAULT_CLIP_NAME);
        let right_id: u64 = self.get_mut_project().allocate_id();
        let local_split: f64 = split_sec - start;
        let delta_src: f64 = if orig.get_speed_ramp().is_empty() {
            local_split * orig.get_speed().clamp(0.1, 16.0)
        } else {
            orig.get_speed_ramp()
                .integrate_source_offset(local_split, orig.get_speed())
        };
        let mut left_clip: VideoClip = orig.clone();
        let mut right_clip: VideoClip = orig.clone();
        left_clip
            .set_transition_out(ClipTransition::default())
            .set_fade_out_sec(0.0);
        right_clip
            .set_id(right_id)
            .set_timeline_start_sec(split_sec)
            .set_transition_in(ClipTransition::default())
            .set_fade_in_sec(0.0);
        if orig.get_reversed() {
            let cut_src: f64 =
                (orig.get_source_out_sec() - delta_src).max(orig.get_source_in_sec());
            left_clip.set_source_in_sec(cut_src);
            right_clip.set_source_out_sec(cut_src);
        } else {
            let cut_src: f64 =
                (orig.get_source_in_sec() + delta_src).min(orig.get_source_out_sec());
            left_clip.set_source_out_sec(cut_src);
            right_clip.set_source_in_sec(cut_src);
        }
        if !orig.get_speed_ramp().is_empty() {
            let (left_ramp, right_ramp): (SpeedRamp, SpeedRamp) = orig
                .get_speed_ramp()
                .split_at(local_split, orig.get_speed());
            left_clip.set_speed_ramp(left_ramp);
            right_clip.set_speed_ramp(right_ramp);
        }
        Self::split_mask_keyframes(&mut left_clip, &mut right_clip, split_sec);
        Self::split_param_keyframes(
            left_clip.get_mut_keyframes(),
            right_clip.get_mut_keyframes(),
            split_sec,
        );
        let clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        clips[ci] = left_clip;
        clips.insert(ci + 1, right_clip);
        Ok((clip_id, right_id))
    }

    /// Partitions parameter keyframe maps cleanly at `split_sec` with an exact boundary knot.
    ///
    /// # Arguments
    /// - `&mut BTreeMap<AnimParam, KeyframeTrack>` - Left clip keyframe map updated in place.
    /// - `&mut BTreeMap<AnimParam, KeyframeTrack>` - Right clip keyframe map updated in place.
    /// - `f64` - Split timeline timestamp in seconds.
    fn split_param_keyframes(
        left_map: &mut BTreeMap<AnimParam, KeyframeTrack>,
        right_map: &mut BTreeMap<AnimParam, KeyframeTrack>,
        split_sec: f64,
    ) {
        let params: Vec<AnimParam> = left_map.keys().copied().collect();
        for param in params {
            if let Some(track) = left_map.get(&param) {
                let (l_track, r_track): (KeyframeTrack, KeyframeTrack) = track.split_at(split_sec);
                left_map.insert(param, l_track);
                right_map.insert(param, r_track);
            }
        }
    }

    /// Partitions keyframed mask trajectories cleanly at `split_sec` with an exact boundary knot.
    ///
    /// # Arguments
    /// - `&mut VideoClip` - Left clip half retaining keyframes `<= split_sec`.
    /// - `&mut VideoClip` - Right clip half retaining keyframes `>= split_sec`.
    /// - `f64` - Split timeline timestamp in seconds.
    fn split_mask_keyframes(left_clip: &mut VideoClip, right_clip: &mut VideoClip, split_sec: f64) {
        for mask in left_clip.get_mut_masks().iter_mut() {
            if mask.get_keyframes().is_empty() {
                continue;
            }
            let boundary: MaskKeyframe = sample_mask_keyframe(mask.get_keyframes(), split_sec);
            mask.get_mut_keyframes()
                .retain(|k: &MaskKeyframe| k.get_time_sec() < split_sec - 1.0e-6);
            mask.set_keyframe(boundary);
        }
        for mask in right_clip.get_mut_masks().iter_mut() {
            if mask.get_keyframes().is_empty() {
                continue;
            }
            let boundary: MaskKeyframe = sample_mask_keyframe(mask.get_keyframes(), split_sec);
            mask.get_mut_keyframes()
                .retain(|k: &MaskKeyframe| k.get_time_sec() > split_sec + 1.0e-6);
            mask.set_keyframe(boundary);
        }
    }

    /// Trims a video clip's source in/out points and optional playback speed.
    ///
    /// # Arguments
    /// - `u64` - Clip identifier.
    /// - `f64` - New source in-point in seconds.
    /// - `f64` - New source out-point in seconds.
    /// - `f64` - New playback speed multiplier (`0.1..=16.0`).
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or validation error.
    pub fn trim_clip(
        &mut self,
        clip_id: u64,
        source_in_sec: f64,
        source_out_sec: f64,
        speed: f64,
    ) -> Result<(), String> {
        let valid: bool = source_in_sec.is_finite()
            && source_out_sec.is_finite()
            && speed.is_finite()
            && source_in_sec >= 0.0
            && source_out_sec > source_in_sec
            && (0.1..=16.0).contains(&speed);
        if !valid {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        self.mutate_clip(clip_id, |clip: &mut VideoClip| {
            clip.set_source_in_sec(source_in_sec)
                .set_source_out_sec(source_out_sec)
                .set_speed(speed);
        })
    }

    /// Deletes a clip and optionally ripples subsequent clips on the same track earlier.
    ///
    /// # Arguments
    /// - `u64` - Clip identifier to remove.
    /// - `bool` - Shift later clips on the same track backward by the removed clip's duration.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or clip-not-found error.
    pub fn remove_clip(&mut self, clip_id: u64, ripple: bool) -> Result<(), String> {
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        self.push_undo(DEFAULT_CLIP_NAME);
        let clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        let removed: VideoClip = clips.remove(ci);
        if ripple {
            let gap: f64 = removed.timeline_duration_sec();
            let threshold: f64 = removed.get_timeline_start_sec();
            for clip in clips.iter_mut() {
                if clip.get_timeline_start_sec() > threshold {
                    let next: f64 = (clip.get_timeline_start_sec() - gap).max(0.0);
                    clip.set_timeline_start_sec(next);
                }
            }
        }
        Ok(())
    }

    /// Applies an arbitrary mutation closure to a clip by ID while recording an undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Clip identifier.
    /// - `F` - Mutation closure receiving `&mut VideoClip`.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or clip-not-found error.
    pub fn mutate_clip<F>(&mut self, clip_id: u64, op: F) -> Result<(), String>
    where
        F: FnOnce(&mut VideoClip),
    {
        let mut owner_locked: Option<bool> = None;
        for track in self.get_project().get_video_tracks() {
            if track
                .get_clips()
                .iter()
                .any(|c: &VideoClip| c.get_id() == clip_id)
            {
                owner_locked = Some(track.get_locked());
                break;
            }
        }
        match owner_locked {
            None => return Err(ERR_CLIP_NOT_FOUND.to_string()),
            Some(true) => return Err(ERR_TRACK_LOCKED.to_string()),
            Some(false) => {}
        }
        self.push_undo(DEFAULT_CLIP_NAME);
        for track in self.get_mut_project().get_mut_video_tracks().iter_mut() {
            if let Some(clip) = track
                .get_mut_clips()
                .iter_mut()
                .find(|c: &&mut VideoClip| c.get_id() == clip_id)
            {
                op(clip);
                return Ok(());
            }
        }
        Err(ERR_CLIP_NOT_FOUND.to_string())
    }

    /// Finds an immutable reference to a video clip by ID.
    ///
    /// # Arguments
    /// - `u64` - Clip identifier.
    ///
    /// # Returns
    /// - `Option<&VideoClip>` - Matching clip if present.
    pub fn find_clip(&self, clip_id: u64) -> Option<&VideoClip> {
        self.get_project()
            .get_video_tracks()
            .iter()
            .flat_map(|t: &VideoTrack| t.get_clips().iter())
            .find(|c: &&VideoClip| c.get_id() == clip_id)
    }

    /// Renders the composited multi-track RGBA32F frame at the requested timeline timestamp.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<Rgba32FImage, String>` - Rendered linear RGBA32F frame.
    pub fn render_frame_at(&mut self, time_sec: f64) -> Result<Rgba32FImage, String> {
        render_timeline_frame(self, time_sec)
    }

    /// Renders or returns a revision-and-timestamp-cached linear RGBA32F timeline frame via O(1) [`Arc`] sharing for sub-millisecond scrubbing.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<Arc<Rgba32FImage>, String>` - Shared handle to the rendered timeline frame.
    pub fn render_frame_cached_at(&mut self, time_sec: f64) -> Result<Arc<Rgba32FImage>, String> {
        if !time_sec.is_finite() || time_sec < 0.0 {
            return Err(ERR_RENDER_TIME.to_string());
        }
        let width: u32 = self.get_project().get_width();
        let height: u32 = self.get_project().get_height();
        if let Some(ws_cache) = self.try_get_shared_cache() {
            let pid: u64 = self.get_project_id();
            let epoch: u64 = self.get_cache_epoch();
            if let Some(ts_ms) = timestamp_sec_to_ms(time_sec) {
                if let Some(hit) = ws_cache.get(pid, epoch, ts_ms)
                    && hit.dimensions() == (width, height)
                {
                    return Ok(hit);
                }
                let rendered: Arc<Rgba32FImage> = Arc::new(render_timeline_frame(self, time_sec)?);
                let _: bool = ws_cache.insert(pid, epoch, ts_ms, Arc::clone(&rendered));
                return Ok(rendered);
            }
            return Ok(Arc::new(render_timeline_frame(self, time_sec)?));
        }
        let rev_key: u64 = self.render_cache_revision_key();
        if let Some(hit) = self
            .get_mut_render_cache()
            .get(rev_key, time_sec, width, height)
        {
            return Ok(hit);
        }
        let rendered: Arc<Rgba32FImage> = Arc::new(render_timeline_frame(self, time_sec)?);
        self.get_mut_render_cache()
            .insert(rev_key, time_sec, Arc::clone(&rendered));
        Ok(rendered)
    }

    /// Renders multiple timestamps on this session concurrently via Rayon while honoring attached [`VideoWorkspaceCache`] and [`StreamingDecoderPool`].
    ///
    /// # Arguments
    /// - `&[f64]` - Ordered timeline timestamps in seconds.
    ///
    /// # Returns
    /// - `Result<Vec<Rgba32FImage>, String>` - Rendered linear RGBA32F frames matching `timestamps` order.
    pub fn render_frames_parallel(&self, timestamps: &[f64]) -> Result<Vec<Rgba32FImage>, String> {
        if timestamps.is_empty() {
            return Ok(Vec::new());
        }
        if timestamps.len() == 1 {
            return Ok(vec![render_timeline_frame_shared_cached(
                self,
                timestamps[0],
            )?]);
        }
        timestamps
            .par_iter()
            .map(|&t: &f64| render_timeline_frame_shared_cached(self, t))
            .collect()
    }

    /// Renders multiple independent [`VideoSession`] timelines concurrently in parallel via Rayon while sharing pooled decoders and sharded caches.
    ///
    /// # Arguments
    /// - `&[(&VideoSession, f64)]` - Ordered `(session, timestamp_sec)` render requests across open projects.
    ///
    /// # Returns
    /// - `Result<Vec<Rgba32FImage>, String>` - Rendered linear RGBA32F frames matching `requests` order.
    pub fn render_timelines_parallel(
        requests: &[(&VideoSession, f64)],
    ) -> Result<Vec<Rgba32FImage>, String> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        if requests.len() == 1 {
            return Ok(vec![render_timeline_frame_shared_cached(
                requests[0].0,
                requests[0].1,
            )?]);
        }
        requests
            .par_iter()
            .map(|&(sess, t): &(&VideoSession, f64)| render_timeline_frame_shared_cached(sess, t))
            .collect()
    }

    /// Inserts an animated motion-graphics [`TitlePreset`] clip onto `track_id` inside one atomic undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target video track identifier.
    /// - `TitlePreset` - Preset layout and animation template.
    /// - `String` - Primary headline text.
    /// - `String` - Optional secondary subtitle or credits text.
    /// - `f64` - Timeline start position in seconds.
    /// - `f64` - Duration in seconds (`>= 0.1`).
    ///
    /// # Returns
    /// - `Result<u64, String>` - Assigned clip identifier or validation/lock error.
    pub fn add_title_preset(
        &mut self,
        track_id: u64,
        preset: TitlePreset,
        title: String,
        subtitle: String,
        timeline_start_sec: f64,
        duration_sec: f64,
    ) -> Result<u64, String> {
        if !timeline_start_sec.is_finite()
            || timeline_start_sec < 0.0
            || !duration_sec.is_finite()
            || duration_sec < 0.1
        {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let ti: usize = self
            .get_project()
            .get_video_tracks()
            .iter()
            .position(|t: &VideoTrack| t.get_id() == track_id)
            .ok_or_else(|| ERR_TRACK_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        self.push_undo(UNDO_LABEL_TITLE);
        let id: u64 = self.get_mut_project().allocate_id();
        let clip: VideoClip = VideoClip::from_title_preset(
            id,
            preset,
            title,
            subtitle,
            timeline_start_sec,
            duration_sec,
        );
        let clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        clips.push(clip);
        clips.sort_by(|a: &VideoClip, b: &VideoClip| {
            a.get_timeline_start_sec()
                .total_cmp(&b.get_timeline_start_sec())
        });
        Ok(id)
    }

    /// Renders a single isolated clip (crop, transform and grade) without overlying tracks or alpha masks.
    ///
    /// # Arguments
    /// - `u64` - Target clip identifier.
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<Rgba32FImage, String>` - Isolated linear RGBA32F frame of canvas dimensions.
    pub fn render_clip_frame_at(
        &mut self,
        clip_id: u64,
        time_sec: f64,
    ) -> Result<Rgba32FImage, String> {
        render_single_clip_frame(self, clip_id, time_sec)
    }

    /// Computes complete broadcast/photo scopes (histogram, waveform, parade, vectorscope, zones) on a timeline frame.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<ImageScopes, String>` - Computed multi-dimensional scopes.
    pub fn scopes_at(&mut self, time_sec: f64) -> Result<ImageScopes, String> {
        let frame: Arc<Rgba32FImage> = self.render_frame_cached_at(time_sec)?;
        Ok(Develop::compute_scopes(&frame, 256, 128, 128))
    }

    /// Adds a timeline marker in sorted chronological order and records an undo snapshot.
    ///
    /// # Arguments
    /// - `TimelineMarker` - Marker payload (`id == 0` allocates a new unique ID).
    ///
    /// # Returns
    /// - `Result<u64, String>` - Assigned marker ID or validation error.
    pub fn add_marker(&mut self, mut marker: TimelineMarker) -> Result<u64, String> {
        let valid: bool = marker.get_time_sec().is_finite()
            && marker.get_time_sec() >= 0.0
            && marker.get_duration_sec().is_finite()
            && marker.get_duration_sec() >= 0.0;
        if !valid {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        self.push_undo(UNDO_LABEL_MARKER);
        if marker.get_id() == 0 {
            let id: u64 = self.get_mut_project().allocate_id();
            marker.set_id(id);
        }
        let assigned: u64 = marker.get_id();
        let markers: &mut Vec<TimelineMarker> = self.get_mut_project().get_mut_markers();
        markers.push(marker);
        markers.sort_by(|a: &TimelineMarker, b: &TimelineMarker| {
            a.get_time_sec().total_cmp(&b.get_time_sec())
        });
        Ok(assigned)
    }

    /// Mutates an existing timeline marker by ID while recording an undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target marker identifier.
    /// - `F` - Mutation closure receiving `&mut TimelineMarker`.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or marker-not-found error.
    pub fn update_marker<F>(&mut self, marker_id: u64, op: F) -> Result<(), String>
    where
        F: FnOnce(&mut TimelineMarker),
    {
        if self.find_marker(marker_id).is_none() {
            return Err(ERR_MARKER_NOT_FOUND.to_string());
        }
        self.push_undo(UNDO_LABEL_MARKER);
        let markers: &mut Vec<TimelineMarker> = self.get_mut_project().get_mut_markers();
        if let Some(m) = markers
            .iter_mut()
            .find(|m: &&mut TimelineMarker| m.get_id() == marker_id)
        {
            op(m);
            markers.sort_by(|a: &TimelineMarker, b: &TimelineMarker| {
                a.get_time_sec().total_cmp(&b.get_time_sec())
            });
            return Ok(());
        }
        Err(ERR_MARKER_NOT_FOUND.to_string())
    }

    /// Removes a timeline marker by ID while recording an undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target marker identifier.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or marker-not-found error.
    pub fn remove_marker(&mut self, marker_id: u64) -> Result<(), String> {
        let pos: usize = self
            .get_project()
            .get_markers()
            .iter()
            .position(|m: &TimelineMarker| m.get_id() == marker_id)
            .ok_or_else(|| ERR_MARKER_NOT_FOUND.to_string())?;
        self.push_undo(UNDO_LABEL_MARKER);
        self.get_mut_project().get_mut_markers().remove(pos);
        Ok(())
    }

    /// Finds an immutable reference to a timeline marker by ID.
    ///
    /// # Arguments
    /// - `u64` - Marker identifier.
    ///
    /// # Returns
    /// - `Option<&TimelineMarker>` - Matching marker if present.
    pub fn find_marker(&self, marker_id: u64) -> Option<&TimelineMarker> {
        self.get_project()
            .get_markers()
            .iter()
            .find(|m: &&TimelineMarker| m.get_id() == marker_id)
    }

    /// Returns all timeline markers overlapping the inclusive time range `[start_sec, end_sec]`.
    ///
    /// # Arguments
    /// - `f64` - Inclusive range start in seconds.
    /// - `f64` - Inclusive range end in seconds.
    ///
    /// # Returns
    /// - `Vec<&TimelineMarker>` - Matching markers in chronological order.
    pub fn markers_in_range(&self, start_sec: f64, end_sec: f64) -> Vec<&TimelineMarker> {
        let lo: f64 = start_sec.min(end_sec);
        let hi: f64 = start_sec.max(end_sec);
        self.get_project()
            .get_markers()
            .iter()
            .filter(|m: &&TimelineMarker| {
                let m_start: f64 = m.get_time_sec();
                let m_end: f64 = m_start + m.get_duration_sec().max(0.0);
                m_end >= lo && m_start <= hi
            })
            .collect()
    }

    /// Records a live non-destructive angle switch on a [`ClipKind::MultiCam`] clip at `timeline_sec`.
    ///
    /// # Arguments
    /// - `u64` - Multicam clip identifier.
    /// - `f64` - Timeline timestamp in seconds where the switch takes effect.
    /// - `usize` - Zero-based target camera angle index.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or validation error.
    pub fn switch_multicam_angle(
        &mut self,
        clip_id: u64,
        timeline_sec: f64,
        angle_index: usize,
    ) -> Result<(), String> {
        if !timeline_sec.is_finite() || timeline_sec < 0.0 {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let mut target_loc: Option<(usize, usize, f64)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    if track.get_locked() {
                        return Err(ERR_TRACK_LOCKED.to_string());
                    }
                    let ClipKind::MultiCam { angles, .. } = clip.get_kind() else {
                        return Err(ERR_INVALID_MULTICAM.to_string());
                    };
                    if angle_index >= angles.len() {
                        return Err(ERR_INVALID_MULTICAM.to_string());
                    }
                    target_loc = Some((ti, ci, clip.get_timeline_start_sec()));
                    break;
                }
            }
        }
        let (ti, ci, clip_start): (usize, usize, f64) =
            target_loc.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        self.push_undo(UNDO_LABEL_MULTICAM);
        let local_sec: f64 = (timeline_sec - clip_start).max(0.0);
        let clip: &mut VideoClip =
            &mut self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips()[ci];
        if let ClipKind::MultiCam {
            active_angle, cuts, ..
        } = clip.get_mut_kind()
        {
            if local_sec <= 1.0e-6 {
                *active_angle = angle_index;
            }
            if let Some(existing) = cuts
                .iter_mut()
                .find(|c: &&mut MultiCamCut| (c.get_time_sec() - local_sec).abs() < 1.0e-5)
            {
                existing.set_angle_index(angle_index);
            } else {
                cuts.push(MultiCamCut {
                    time_sec: local_sec,
                    angle_index,
                });
                cuts.sort_by(|a: &MultiCamCut, b: &MultiCamCut| {
                    a.get_time_sec().total_cmp(&b.get_time_sec())
                });
            }
        }
        Ok(())
    }

    /// Performs an NLE slip edit shifting source in/out points equally while keeping timeline position and duration fixed.
    ///
    /// # Arguments
    /// - `u64` - Clip identifier.
    /// - `f64` - Source time offset in seconds.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or validation error.
    pub fn slip_clip(&mut self, clip_id: u64, delta_source_sec: f64) -> Result<(), String> {
        if !delta_source_sec.is_finite() {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let clip: &VideoClip = self
            .find_clip(clip_id)
            .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let new_in: f64 = clip.get_source_in_sec() + delta_source_sec;
        let new_out: f64 = clip.get_source_out_sec() + delta_source_sec;
        if new_in < 0.0 || new_out <= new_in {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        self.mutate_clip(clip_id, |c: &mut VideoClip| {
            c.set_source_in_sec(new_in).set_source_out_sec(new_out);
        })
    }

    /// Performs an NLE slide edit shifting a clip in time while trimming adjacent preceding and following clips to keep them flush.
    ///
    /// # Arguments
    /// - `u64` - Target clip identifier.
    /// - `f64` - Timeline displacement in seconds.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or validation error.
    pub fn slide_clip(&mut self, clip_id: u64, delta_timeline_sec: f64) -> Result<(), String> {
        if !delta_timeline_sec.is_finite() {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let track: &VideoTrack = &self.get_project().get_video_tracks()[ti];
        if track.get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        let clips: &[VideoClip] = track.get_clips();
        let cur: &VideoClip = &clips[ci];
        let cur_start: f64 = cur.get_timeline_start_sec();
        let cur_dur: f64 = cur.timeline_duration_sec();
        let cur_end: f64 = cur_start + cur_dur;
        let new_start: f64 = cur_start + delta_timeline_sec;
        let new_end: f64 = new_start + cur_dur;
        if new_start < 0.0 {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let prev_update: Option<f64> = if ci > 0 {
            let prev: &VideoClip = &clips[ci - 1];
            let prev_end: f64 = prev.timeline_end_sec();
            let adjacent: bool = (prev_end - cur_start).abs() < 1.0e-4 || prev_end > new_start;
            if adjacent {
                let speed: f64 = prev.get_speed().clamp(0.1, 16.0);
                let d_tl: f64 = new_start - prev_end;
                let next_out: f64 = prev.get_source_out_sec() + d_tl * speed;
                if next_out <= prev.get_source_in_sec() + 1.0e-4 {
                    return Err(ERR_INVALID_RANGE.to_string());
                }
                Some(next_out)
            } else {
                None
            }
        } else {
            None
        };
        let next_update: Option<(f64, f64)> = if ci + 1 < clips.len() {
            let next: &VideoClip = &clips[ci + 1];
            let next_start: f64 = next.get_timeline_start_sec();
            let adjacent: bool = (next_start - cur_end).abs() < 1.0e-4 || next_start < new_end;
            if adjacent {
                let speed: f64 = next.get_speed().clamp(0.1, 16.0);
                let d_tl: f64 = new_end - next_start;
                let next_in: f64 = next.get_source_in_sec() + d_tl * speed;
                if next_in < 0.0 || next_in >= next.get_source_out_sec() - 1.0e-4 {
                    return Err(ERR_INVALID_RANGE.to_string());
                }
                Some((new_end, next_in))
            } else {
                None
            }
        } else {
            None
        };
        self.push_undo(UNDO_LABEL_TRIM);
        let mut_clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        if let Some(prev_out) = prev_update {
            mut_clips[ci - 1].set_source_out_sec(prev_out);
        }
        mut_clips[ci].set_timeline_start_sec(new_start);
        if let Some((next_start, next_in)) = next_update {
            mut_clips[ci + 1]
                .set_timeline_start_sec(next_start)
                .set_source_in_sec(next_in);
        }
        Ok(())
    }

    /// Performs an NLE roll edit moving the edit boundary between two clips on the same track by `delta_sec`.
    ///
    /// # Arguments
    /// - `u64` - Outgoing left clip identifier.
    /// - `u64` - Incoming right clip identifier on the same track.
    /// - `f64` - Edit-point displacement in seconds (negative pulls boundary earlier, positive pushes later).
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or validation error.
    pub fn roll_edit(
        &mut self,
        left_clip_id: u64,
        right_clip_id: u64,
        delta_sec: f64,
    ) -> Result<(), String> {
        if !delta_sec.is_finite() || left_clip_id == right_clip_id {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let mut found: Option<(usize, usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            let l_pos: Option<usize> = track
                .get_clips()
                .iter()
                .position(|c: &VideoClip| c.get_id() == left_clip_id);
            let r_pos: Option<usize> = track
                .get_clips()
                .iter()
                .position(|c: &VideoClip| c.get_id() == right_clip_id);
            if let (Some(li), Some(ri)) = (l_pos, r_pos) {
                found = Some((ti, li, ri));
                break;
            }
        }
        let (ti, li, ri): (usize, usize, usize) =
            found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let track: &VideoTrack = &self.get_project().get_video_tracks()[ti];
        if track.get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        let left: &VideoClip = &track.get_clips()[li];
        let right: &VideoClip = &track.get_clips()[ri];
        let l_speed: f64 = left.get_speed().clamp(0.1, 16.0);
        let r_speed: f64 = right.get_speed().clamp(0.1, 16.0);
        let new_left_out: f64 = left.get_source_out_sec() + delta_sec * l_speed;
        let new_right_start: f64 = right.get_timeline_start_sec() + delta_sec;
        let new_right_in: f64 = right.get_source_in_sec() + delta_sec * r_speed;
        let valid: bool = new_left_out > left.get_source_in_sec() + 1.0e-4
            && new_right_start >= 0.0
            && new_right_in >= 0.0
            && new_right_in < right.get_source_out_sec() - 1.0e-4;
        if !valid {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        self.push_undo(UNDO_LABEL_TRIM);
        let mut_clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        mut_clips[li].set_source_out_sec(new_left_out);
        mut_clips[ri]
            .set_timeline_start_sec(new_right_start)
            .set_source_in_sec(new_right_in);
        Ok(())
    }

    /// Inserts a video clip at its timeline start position while rippling subsequent clips later on the track.
    ///
    /// # Arguments
    /// - `u64` - Target video track identifier.
    /// - `VideoClip` - Clip to insert (`id == 0` allocates a new unique ID).
    ///
    /// # Returns
    /// - `Result<u64, String>` - Assigned clip identifier or validation error.
    pub fn ripple_insert_clip(
        &mut self,
        track_id: u64,
        mut clip: VideoClip,
    ) -> Result<u64, String> {
        let valid: bool = clip.get_source_out_sec() > clip.get_source_in_sec()
            && clip.get_speed().is_finite()
            && clip.get_speed() >= 0.1
            && clip.get_speed() <= 16.0
            && clip.get_timeline_start_sec().is_finite()
            && clip.get_timeline_start_sec() >= 0.0;
        if !valid {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let ti: usize = self
            .get_project()
            .get_video_tracks()
            .iter()
            .position(|t: &VideoTrack| t.get_id() == track_id)
            .ok_or_else(|| ERR_TRACK_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        self.push_undo(UNDO_LABEL_TRIM);
        if clip.get_id() == 0 {
            let id: u64 = self.get_mut_project().allocate_id();
            clip.set_id(id);
        }
        let assigned: u64 = clip.get_id();
        let insert_t: f64 = clip.get_timeline_start_sec();
        let insert_dur: f64 = clip.timeline_duration_sec();
        let straddle_idx: Option<usize> = self.get_project().get_video_tracks()[ti]
            .get_clips()
            .iter()
            .position(|c: &VideoClip| {
                c.get_timeline_start_sec() < insert_t - 1.0e-5
                    && c.timeline_end_sec() > insert_t + 1.0e-5
            });
        if let Some(ci) = straddle_idx {
            let right_id: u64 = self.get_mut_project().allocate_id();
            let orig: VideoClip = self.get_project().get_video_tracks()[ti].get_clips()[ci].clone();
            let local_split: f64 = insert_t - orig.get_timeline_start_sec();
            let delta_src: f64 = if orig.get_speed_ramp().is_empty() {
                local_split * orig.get_speed().clamp(0.1, 16.0)
            } else {
                orig.get_speed_ramp()
                    .integrate_source_offset(local_split, orig.get_speed())
            };
            let mut left_half: VideoClip = orig.clone();
            let mut right_half: VideoClip = orig.clone();
            right_half.set_id(right_id).set_timeline_start_sec(insert_t);
            if orig.get_reversed() {
                let cut: f64 =
                    (orig.get_source_out_sec() - delta_src).max(orig.get_source_in_sec());
                left_half.set_source_in_sec(cut);
                right_half.set_source_out_sec(cut);
            } else {
                let cut: f64 =
                    (orig.get_source_in_sec() + delta_src).min(orig.get_source_out_sec());
                left_half.set_source_out_sec(cut);
                right_half.set_source_in_sec(cut);
            }
            let clips: &mut Vec<VideoClip> =
                self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
            clips[ci] = left_half;
            clips.insert(ci + 1, right_half);
        }
        let clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        for existing in clips.iter_mut() {
            if existing.get_timeline_start_sec() >= insert_t - 1.0e-5 {
                let shifted: f64 = existing.get_timeline_start_sec() + insert_dur;
                existing.set_timeline_start_sec(shifted);
            }
        }
        clips.push(clip);
        clips.sort_by(|a: &VideoClip, b: &VideoClip| {
            a.get_timeline_start_sec()
                .total_cmp(&b.get_timeline_start_sec())
        });
        Ok(assigned)
    }

    /// Splits a single video clip at multiple timeline timestamps inside one atomic undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target clip identifier to partition.
    /// - `&[f64]` - Sorted or unsorted timeline split timestamps in seconds.
    ///
    /// # Returns
    /// - `Result<Vec<u64>, String>` - Chronological list of resulting clip IDs (including `clip_id`).
    pub fn split_at_timestamps(
        &mut self,
        clip_id: u64,
        timestamps: &[f64],
    ) -> Result<Vec<u64>, String> {
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        let orig: VideoClip = self.get_project().get_video_tracks()[ti].get_clips()[ci].clone();
        let start: f64 = orig.get_timeline_start_sec();
        let end: f64 = orig.timeline_end_sec();
        let mut cuts: Vec<f64> = timestamps
            .iter()
            .copied()
            .filter(|t: &f64| t.is_finite() && *t > start + 1.0e-4 && *t < end - 1.0e-4)
            .collect();
        cuts.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
        let mut deduped: Vec<f64> = Vec::with_capacity(cuts.len());
        for t in cuts {
            if deduped
                .last()
                .is_none_or(|prev: &f64| (t - *prev).abs() > 1.0e-4)
            {
                deduped.push(t);
            }
        }
        if deduped.is_empty() {
            return Ok(vec![clip_id]);
        }
        self.push_undo(UNDO_LABEL_MULTI_SPLIT);
        let mut result_ids: Vec<u64> = Vec::with_capacity(deduped.len() + 1);
        result_ids.push(clip_id);
        let mut cur_clip: VideoClip = orig;
        let mut pieces: Vec<VideoClip> = Vec::with_capacity(deduped.len() + 1);
        for split_sec in deduped {
            let right_id: u64 = self.get_mut_project().allocate_id();
            let local_split: f64 = split_sec - cur_clip.get_timeline_start_sec();
            let delta_src: f64 = if cur_clip.get_speed_ramp().is_empty() {
                local_split * cur_clip.get_speed().clamp(0.1, 16.0)
            } else {
                cur_clip
                    .get_speed_ramp()
                    .integrate_source_offset(local_split, cur_clip.get_speed())
            };
            let mut left_clip: VideoClip = cur_clip.clone();
            let mut right_clip: VideoClip = cur_clip.clone();
            left_clip
                .set_transition_out(ClipTransition::default())
                .set_fade_out_sec(0.0);
            right_clip
                .set_id(right_id)
                .set_timeline_start_sec(split_sec)
                .set_transition_in(ClipTransition::default())
                .set_fade_in_sec(0.0);
            if cur_clip.get_reversed() {
                let cut_src: f64 =
                    (cur_clip.get_source_out_sec() - delta_src).max(cur_clip.get_source_in_sec());
                left_clip.set_source_in_sec(cut_src);
                right_clip.set_source_out_sec(cut_src);
            } else {
                let cut_src: f64 =
                    (cur_clip.get_source_in_sec() + delta_src).min(cur_clip.get_source_out_sec());
                left_clip.set_source_out_sec(cut_src);
                right_clip.set_source_in_sec(cut_src);
            }
            if !cur_clip.get_speed_ramp().is_empty() {
                let (l_ramp, r_ramp): (SpeedRamp, SpeedRamp) = cur_clip
                    .get_speed_ramp()
                    .split_at(local_split, cur_clip.get_speed());
                left_clip.set_speed_ramp(l_ramp);
                right_clip.set_speed_ramp(r_ramp);
            }
            Self::split_mask_keyframes(&mut left_clip, &mut right_clip, split_sec);
            Self::split_param_keyframes(
                left_clip.get_mut_keyframes(),
                right_clip.get_mut_keyframes(),
                split_sec,
            );
            pieces.push(left_clip);
            result_ids.push(right_id);
            cur_clip = right_clip;
        }
        pieces.push(cur_clip);
        let clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        clips.splice(ci..=ci, pieces);
        Ok(result_ids)
    }

    /// Applies a commercial split-screen or Picture-in-Picture [`SplitLayout`] transform preset across `clip_ids` atomically.
    ///
    /// # Arguments
    /// - `&[u64]` - Ordered target clip identifiers to position.
    /// - `SplitLayout` - Desired multi-clip screen layout preset.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or missing/locked clip error.
    pub fn apply_layout_preset(
        &mut self,
        clip_ids: &[u64],
        layout: SplitLayout,
    ) -> Result<(), String> {
        if clip_ids.is_empty() {
            return Err(ERR_CLIP_NOT_FOUND.to_string());
        }
        let mut locations: Vec<(usize, usize)> = Vec::with_capacity(clip_ids.len());
        for &cid in clip_ids {
            let mut loc: Option<(usize, usize)> = None;
            for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
                if let Some(ci) = track
                    .get_clips()
                    .iter()
                    .position(|c: &VideoClip| c.get_id() == cid)
                {
                    if track.get_locked() {
                        return Err(ERR_TRACK_LOCKED.to_string());
                    }
                    loc = Some((ti, ci));
                    break;
                }
            }
            locations.push(loc.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?);
        }
        self.push_undo(UNDO_LABEL_LAYOUT);
        let tracks: &mut Vec<VideoTrack> = self.get_mut_project().get_mut_video_tracks();
        for (idx, &(ti, ci)) in locations.iter().enumerate() {
            let tf: ClipTransform = match layout {
                SplitLayout::SideBySide => {
                    let tx: f32 = if idx.is_multiple_of(2) { -0.25 } else { 0.25 };
                    ClipTransform {
                        tx,
                        ty: 0.0,
                        scale_x: 0.5,
                        scale_y: 1.0,
                        rotation_deg: 0.0,
                    }
                }
                SplitLayout::TopBottom => {
                    let ty: f32 = if idx.is_multiple_of(2) { -0.25 } else { 0.25 };
                    ClipTransform {
                        tx: 0.0,
                        ty,
                        scale_x: 1.0,
                        scale_y: 0.5,
                        rotation_deg: 0.0,
                    }
                }
                SplitLayout::Grid2x2 => {
                    let slot: usize = idx % 4;
                    let tx: f32 = if slot.is_multiple_of(2) { -0.25 } else { 0.25 };
                    let ty: f32 = if slot < 2 { -0.25 } else { 0.25 };
                    ClipTransform {
                        tx,
                        ty,
                        scale_x: 0.5,
                        scale_y: 0.5,
                        rotation_deg: 0.0,
                    }
                }
                SplitLayout::PipBottomRight => {
                    if idx == 0 {
                        ClipTransform::default()
                    } else {
                        ClipTransform {
                            tx: 0.31,
                            ty: 0.31,
                            scale_x: 0.30,
                            scale_y: 0.30,
                            rotation_deg: 0.0,
                        }
                    }
                }
            };
            tracks[ti].get_mut_clips()[ci].set_transform(tf);
        }
        Ok(())
    }

    /// Shifts all timeline-keyed scalar and mask keyframes on `clip` forward by `delta_sec`.
    ///
    /// # Arguments
    /// - `&mut VideoClip` - Target video clip whose keyframes should be shifted.
    /// - `f64` - Positive timeline offset in seconds.
    fn shift_clip_keyframes(clip: &mut VideoClip, delta_sec: f64) {
        for track in clip.get_mut_keyframes().values_mut() {
            for kf in track.get_mut_keyframes().iter_mut() {
                let next_t: f64 = kf.get_time_sec() + delta_sec;
                kf.set_time_sec(next_t);
            }
        }
        for mask in clip.get_mut_masks().iter_mut() {
            for mk in mask.get_mut_keyframes().iter_mut() {
                let next_t: f64 = mk.get_time_sec() + delta_sec;
                mk.set_time_sec(next_t);
            }
        }
    }

    /// Inserts an atomic undoable freeze-frame hold segment of `hold_sec` at `time_sec` on `clip_id`, rippling subsequent clips forward while preserving transitions and markers.
    ///
    /// # Arguments
    /// - `u64` - Target video clip identifier.
    /// - `f64` - Timeline timestamp in seconds inside `clip_id` to freeze.
    /// - `f64` - Positive hold duration in seconds for the inserted freeze frame.
    ///
    /// # Returns
    /// - `Result<u64, String>` - Newly allocated freeze-frame clip identifier or validation/lock error.
    pub fn insert_freeze_frame(
        &mut self,
        clip_id: u64,
        time_sec: f64,
        hold_sec: f64,
    ) -> Result<u64, String> {
        let valid_args: bool = time_sec.is_finite() && hold_sec.is_finite() && hold_sec > 1.0e-4;
        if !valid_args {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        let orig: VideoClip = self.get_project().get_video_tracks()[ti].get_clips()[ci].clone();
        let start: f64 = orig.get_timeline_start_sec();
        let end: f64 = orig.timeline_end_sec();
        if time_sec < start - 1.0e-5 || time_sec > end + 1.0e-5 {
            return Err(ERR_INVALID_RANGE.to_string());
        }
        let eval_t: f64 = time_sec.clamp(start, (end - 1.0e-6).max(start));
        let frozen_src: f64 = orig
            .source_time_at(eval_t)
            .unwrap_or(orig.get_source_in_sec());
        self.push_undo(UNDO_LABEL_FREEZE);
        let freeze_id: u64 = self.get_mut_project().allocate_id();
        let mut freeze_clip: VideoClip = orig.clone();
        let freeze_name: String = format!("{}{FREEZE_CLIP_SUFFIX}", orig.get_name());
        freeze_clip
            .set_id(freeze_id)
            .set_name(freeze_name)
            .set_source_in_sec(frozen_src)
            .set_source_out_sec(frozen_src + hold_sec)
            .set_speed(1.0)
            .set_speed_ramp(SpeedRamp::default())
            .set_reversed(false)
            .set_freeze_frame_sec(Some(frozen_src))
            .set_muted(true)
            .set_transition_in(ClipTransition::default())
            .set_transition_out(ClipTransition::default())
            .set_fade_in_sec(0.0)
            .set_fade_out_sec(0.0);
        freeze_clip.get_mut_keyframes().clear();
        for mask in freeze_clip.get_mut_masks().iter_mut() {
            mask.get_mut_keyframes().clear();
        }
        if time_sec <= start + 1.0e-4 {
            freeze_clip.set_timeline_start_sec(start);
            let clips: &mut Vec<VideoClip> =
                self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
            for (idx, existing) in clips.iter_mut().enumerate() {
                if idx == ci || existing.get_timeline_start_sec() >= start - 1.0e-6 {
                    let shifted: f64 = existing.get_timeline_start_sec() + hold_sec;
                    existing.set_timeline_start_sec(shifted);
                    Self::shift_clip_keyframes(existing, hold_sec);
                }
            }
            clips.push(freeze_clip);
            clips.sort_by(|a: &VideoClip, b: &VideoClip| {
                a.get_timeline_start_sec()
                    .total_cmp(&b.get_timeline_start_sec())
            });
        } else if time_sec >= end - 1.0e-4 {
            freeze_clip.set_timeline_start_sec(end);
            let clips: &mut Vec<VideoClip> =
                self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
            for (idx, existing) in clips.iter_mut().enumerate() {
                if idx != ci && existing.get_timeline_start_sec() >= end - 1.0e-6 {
                    let shifted: f64 = existing.get_timeline_start_sec() + hold_sec;
                    existing.set_timeline_start_sec(shifted);
                    Self::shift_clip_keyframes(existing, hold_sec);
                }
            }
            clips.push(freeze_clip);
            clips.sort_by(|a: &VideoClip, b: &VideoClip| {
                a.get_timeline_start_sec()
                    .total_cmp(&b.get_timeline_start_sec())
            });
        } else {
            let right_id: u64 = self.get_mut_project().allocate_id();
            let local_split: f64 = time_sec - start;
            let delta_src: f64 = if orig.get_speed_ramp().is_empty() {
                local_split * orig.get_speed().clamp(0.1, 16.0)
            } else {
                orig.get_speed_ramp()
                    .integrate_source_offset(local_split, orig.get_speed())
            };
            let mut left_clip: VideoClip = orig.clone();
            let mut right_clip: VideoClip = orig.clone();
            left_clip
                .set_transition_out(ClipTransition::default())
                .set_fade_out_sec(0.0);
            right_clip
                .set_id(right_id)
                .set_timeline_start_sec(time_sec + hold_sec)
                .set_transition_in(ClipTransition::default())
                .set_fade_in_sec(0.0);
            if orig.get_reversed() {
                let cut_src: f64 =
                    (orig.get_source_out_sec() - delta_src).max(orig.get_source_in_sec());
                left_clip.set_source_in_sec(cut_src);
                right_clip.set_source_out_sec(cut_src);
            } else {
                let cut_src: f64 =
                    (orig.get_source_in_sec() + delta_src).min(orig.get_source_out_sec());
                left_clip.set_source_out_sec(cut_src);
                right_clip.set_source_in_sec(cut_src);
            }
            if !orig.get_speed_ramp().is_empty() {
                let (left_ramp, right_ramp): (SpeedRamp, SpeedRamp) = orig
                    .get_speed_ramp()
                    .split_at(local_split, orig.get_speed());
                left_clip.set_speed_ramp(left_ramp);
                right_clip.set_speed_ramp(right_ramp);
            }
            Self::split_mask_keyframes(&mut left_clip, &mut right_clip, time_sec);
            Self::split_param_keyframes(
                left_clip.get_mut_keyframes(),
                right_clip.get_mut_keyframes(),
                time_sec,
            );
            Self::shift_clip_keyframes(&mut right_clip, hold_sec);
            freeze_clip.set_timeline_start_sec(time_sec);
            let clips: &mut Vec<VideoClip> =
                self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
            for (idx, existing) in clips.iter_mut().enumerate() {
                if idx != ci && existing.get_timeline_start_sec() >= time_sec - 1.0e-6 {
                    let shifted: f64 = existing.get_timeline_start_sec() + hold_sec;
                    existing.set_timeline_start_sec(shifted);
                    Self::shift_clip_keyframes(existing, hold_sec);
                }
            }
            clips[ci] = left_clip;
            clips.push(freeze_clip);
            clips.push(right_clip);
            clips.sort_by(|a: &VideoClip, b: &VideoClip| {
                a.get_timeline_start_sec()
                    .total_cmp(&b.get_timeline_start_sec())
            });
        }
        Ok(freeze_id)
    }

    /// Toggles reverse playback direction on `clip_id` atomically while preserving transitions, markers and speed-ramp duration.
    ///
    /// # Arguments
    /// - `u64` - Target video clip identifier.
    ///
    /// # Returns
    /// - `Result<bool, String>` - Updated `reversed` playback state or clip-not-found/locked error.
    pub fn reverse_clip(&mut self, clip_id: u64) -> Result<bool, String> {
        let mut found: Option<(usize, usize)> = None;
        for (ti, track) in self.get_project().get_video_tracks().iter().enumerate() {
            for (ci, clip) in track.get_clips().iter().enumerate() {
                if clip.get_id() == clip_id {
                    found = Some((ti, ci));
                    break;
                }
            }
        }
        let (ti, ci): (usize, usize) = found.ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        if self.get_project().get_video_tracks()[ti].get_locked() {
            return Err(ERR_TRACK_LOCKED.to_string());
        }
        self.push_undo(UNDO_LABEL_REVERSE);
        let clip: &mut VideoClip =
            &mut self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips()[ci];
        let next_rev: bool = !clip.get_reversed();
        if !clip.get_speed_ramp().is_empty() {
            let dur: f64 = clip.timeline_duration_sec();
            let mut mirrored: SpeedRamp = SpeedRamp::default();
            for sk in clip.get_speed_ramp().get_keyframes() {
                let mt: f64 = (dur - sk.get_time_sec()).clamp(0.0, dur);
                mirrored.set_keyframe(mt, sk.get_speed());
            }
            clip.set_speed_ramp(mirrored);
        }
        clip.set_reversed(next_rev);
        Ok(next_rev)
    }
}

/// Inherent implementation of [`MultiCamAngle`].
impl MultiCamAngle {
    /// Creates a new camera angle entry for a [`ClipKind::MultiCam`] clip.
    ///
    /// # Arguments
    /// - `String` - Human-readable camera label.
    /// - `ClipKind` - Media payload for this angle.
    /// - `f64` - Synchronization offset in seconds.
    ///
    /// # Returns
    /// - `Self` - Initialized camera angle.
    pub fn new(name: String, kind: ClipKind, sync_offset_sec: f64) -> Self {
        Self {
            name,
            kind,
            sync_offset_sec,
        }
    }
}

/// Inherent implementation of [`TimelineMarker`].
impl TimelineMarker {
    /// Creates a new point timeline marker with default cyan display tag.
    ///
    /// # Arguments
    /// - `u64` - Unique marker identifier (`0` to auto-allocate on insert).
    /// - `f64` - Timeline timestamp in seconds.
    /// - `String` - Marker title or label.
    ///
    /// # Returns
    /// - `Self` - Initialized point marker.
    pub fn new(id: u64, time_sec: f64, name: String) -> Self {
        Self {
            id,
            time_sec: time_sec.max(0.0),
            duration_sec: 0.0,
            name,
            comment: String::new(),
            color: [0.2, 0.75, 1.0, 1.0],
        }
    }
}

/// Inherent implementation of [`AudioClip`].
impl AudioClip {
    /// Creates an audio clip referencing a local audio or media container.
    ///
    /// # Arguments
    /// - `u64` - Unique clip identifier (or `0` to auto-allocate on insert).
    /// - `String` - Display label.
    /// - `String` - Path to source audio/media file.
    /// - `f64` - Timeline start position in seconds.
    /// - `f64` - Source trim in-point in seconds.
    /// - `f64` - Source trim out-point in seconds.
    ///
    /// # Returns
    /// - `Self` - Initialized unity-gain audio clip.
    pub fn from_file(
        id: u64,
        name: String,
        source_path: String,
        timeline_start_sec: f64,
        source_in_sec: f64,
        source_out_sec: f64,
    ) -> Self {
        Self {
            id,
            name,
            source_path,
            timeline_start_sec,
            source_in_sec,
            source_out_sec,
            gain: 1.0,
            pan: 0.0,
            fade_in_sec: 0.0,
            fade_out_sec: 0.0,
            muted: false,
            keyframes: BTreeMap::new(),
            effects: AudioEffects::standard_3band(),
        }
    }

    /// Returns the timeline duration of this audio clip in seconds.
    ///
    /// # Returns
    /// - `f64` - Non-negative duration in seconds.
    pub fn timeline_duration_sec(&self) -> f64 {
        (self.get_source_out_sec() - self.get_source_in_sec()).max(0.0)
    }

    /// Returns the exclusive end timestamp of this audio clip on the timeline.
    ///
    /// # Returns
    /// - `f64` - Timeline end timestamp in seconds.
    pub fn timeline_end_sec(&self) -> f64 {
        self.get_timeline_start_sec() + self.timeline_duration_sec()
    }

    /// Inserts or updates a keyframe on an animatable audio parameter channel (`Volume`, `Pan`).
    ///
    /// # Arguments
    /// - `AnimParam` - Target audio parameter.
    /// - `ScalarKeyframe` - Keyframe knot to store.
    pub fn set_keyframe(&mut self, param: AnimParam, key: ScalarKeyframe) {
        self.get_mut_keyframes()
            .entry(param)
            .or_default()
            .set_keyframe(key);
    }

    /// Removes a keyframe at `time_sec` from the specified parameter channel.
    ///
    /// # Arguments
    /// - `AnimParam` - Target audio parameter.
    /// - `f64` - Keyframe timestamp in seconds.
    ///
    /// # Returns
    /// - `bool` - True when a keyframe was removed.
    pub fn remove_keyframe(&mut self, param: AnimParam, time_sec: f64) -> bool {
        if let Some(track) = self.get_mut_keyframes().get_mut(&param) {
            track.remove_keyframe_at(time_sec)
        } else {
            false
        }
    }

    /// Evaluates an animatable audio parameter at timeline timestamp `time_sec`.
    ///
    /// # Arguments
    /// - `AnimParam` - Target audio parameter.
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `f32` - Effective scalar value.
    pub fn evaluate_param(&self, param: AnimParam, time_sec: f64) -> f32 {
        let base: f32 = match param {
            AnimParam::Volume => self.get_gain(),
            AnimParam::Pan => self.get_pan(),
            _ => 0.0,
        };
        self.get_keyframes()
            .get(&param)
            .map_or(base, |t: &KeyframeTrack| t.evaluate(time_sec, base))
    }

    /// Evaluates effective linear audio gain at `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `f32` - Effective gain (`>= 0.0`).
    pub fn effective_gain_at(&self, time_sec: f64) -> f32 {
        sanitize_finite_f32(self.evaluate_param(AnimParam::Volume, time_sec), 1.0).max(0.0)
    }

    /// Evaluates effective stereo pan position at `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `f32` - Effective stereo pan in `-1.0..=1.0`.
    pub fn effective_pan_at(&self, time_sec: f64) -> f32 {
        sanitize_finite_f32(self.evaluate_param(AnimParam::Pan, time_sec), 0.0).clamp(-1.0, 1.0)
    }
}

/// Inherent implementation of [`TitlePreset`].
impl TitlePreset {
    /// Returns the stable ASCII `.dcut` serialization key for this title preset.
    ///
    /// # Returns
    /// - `&'static str` - Preset identifier (`lower_third`, `centered_card`, `end_crawl`).
    pub fn key(&self) -> &'static str {
        match self {
            Self::LowerThird => TITLE_PRESET_KEY_LOWER_THIRD,
            Self::CenteredCard => TITLE_PRESET_KEY_CENTERED_CARD,
            Self::EndCrawl => TITLE_PRESET_KEY_END_CRAWL,
        }
    }

    /// Parses a `.dcut` serialization key into a [`TitlePreset`].
    ///
    /// # Arguments
    /// - `&str` - Preset identifier key (case-insensitive).
    ///
    /// # Returns
    /// - `Option<Self>` - Parsed preset variant if recognized.
    pub fn from_key(key: &str) -> Option<Self> {
        let lower: String = key.trim().to_ascii_lowercase();
        if lower == TITLE_PRESET_KEY_LOWER_THIRD {
            Some(Self::LowerThird)
        } else if lower == TITLE_PRESET_KEY_CENTERED_CARD {
            Some(Self::CenteredCard)
        } else if lower == TITLE_PRESET_KEY_END_CRAWL {
            Some(Self::EndCrawl)
        } else {
            None
        }
    }
}

/// Inherent implementation of [`VideoTrack`].
impl VideoTrack {
    /// Creates an empty visible unlocked video or adjustment track.
    ///
    /// # Arguments
    /// - `u64` - Unique track identifier.
    /// - `String` - User-visible track label.
    /// - `bool` - True for a non-destructive adjustment track.
    ///
    /// # Returns
    /// - `Self` - Initialized empty video track.
    pub fn new(id: u64, name: String, adjustment_track: bool) -> Self {
        Self {
            id,
            name,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend: BlendMode::Normal,
            adjustment_track,
            clips: Vec::new(),
        }
    }
}

/// Inherent implementation of [`HealthIssue`].
impl HealthIssue {
    /// Returns the optional clip, track or marker ID associated with this health issue.
    ///
    /// # Returns
    /// - `Option<u64>` - Associated entity identifier if applicable.
    pub fn get_entity_id(&self) -> Option<u64> {
        self.entity_id
    }
}

/// Inherent implementation of [`ProjectHealthReport`].
impl ProjectHealthReport {
    /// Reports whether the timeline has zero blocking export errors.
    ///
    /// # Returns
    /// - `bool` - True when `error_count == 0`.
    pub fn is_ready_for_export(&self) -> bool {
        self.get_error_count() == 0
    }

    /// Reports whether this audit report contains at least one issue of category `kind`.
    ///
    /// # Arguments
    /// - `HealthIssueKind` - Issue category to query.
    ///
    /// # Returns
    /// - `bool` - True if any diagnostic entry matches `kind`.
    pub fn has_issue(&self, kind: HealthIssueKind) -> bool {
        self.get_issues()
            .iter()
            .any(|i: &HealthIssue| i.get_kind() == kind)
    }
}
