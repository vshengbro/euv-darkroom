use super::*;

/// Inherent implementation of [`AspectPreset`].
impl AspectPreset {
    /// Computes concrete even-aligned canvas dimensions for this aspect preset.
    ///
    /// # Arguments
    /// - `u32` - Reference horizontal width in pixels.
    ///
    /// # Returns
    /// `(u32, u32)` - Even-aligned `(width, height)`.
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
    /// `CropRect` - Centered normalized crop bounds.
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
    /// Creates white centered title defaults.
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

/// Inherent implementation of [`VideoPsGrade`].
impl VideoPsGrade {
    /// Borrows the optional `.cube` 3D LUT string.
    ///
    /// # Returns
    /// `Option<&str>` - Embedded LUT contents if set.
    pub fn lut_cube(&self) -> Option<&str> {
        let Self { lut_cube, .. } = self;
        lut_cube.as_deref()
    }

    /// Borrows the optional spatial denoise profile.
    ///
    /// # Returns
    /// `Option<&DenoiseProfile>` - Spatial denoising settings if enabled.
    pub fn denoise(&self) -> Option<&DenoiseProfile> {
        let Self { denoise, .. } = self;
        denoise.as_ref()
    }

    /// Borrows the optional Unsharp Mask pass.
    ///
    /// # Returns
    /// `Option<&UnsharpMask>` - Sharpening settings if enabled.
    pub fn unsharp(&self) -> Option<&UnsharpMask> {
        let Self { unsharp, .. } = self;
        unsharp.as_ref()
    }

    /// Borrows the optional lens correction pass.
    ///
    /// # Returns
    /// `Option<&LensCorrection>` - Lens correction settings if enabled.
    pub fn lens(&self) -> Option<&LensCorrection> {
        let Self { lens, .. } = self;
        lens.as_ref()
    }

    /// Reports whether every grading and FX setting is at its neutral identity state.
    ///
    /// # Returns
    /// `bool` - True when grading is a no-op.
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
    /// `Self` - Initialized video clip.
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
    /// `Self` - Initialized text overlay clip.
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
    /// `Self` - Initialized clip.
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
        }
    }

    /// Returns the optional frozen source timestamp.
    ///
    /// # Returns
    /// `Option<f64>` - Frozen timestamp in seconds if active.
    pub fn freeze_frame_sec(&self) -> Option<f64> {
        let Self {
            freeze_frame_sec, ..
        } = self;
        *freeze_frame_sec
    }

    /// Returns the timeline duration of this clip in seconds accounting for playback speed.
    ///
    /// # Returns
    /// `f64` - Positive timeline duration in seconds.
    pub fn timeline_duration_sec(&self) -> f64 {
        let span: f64 = (self.get_source_out_sec() - self.get_source_in_sec()).max(0.0);
        let rate: f64 = self.get_speed().clamp(0.1, 16.0);
        span / rate
    }

    /// Returns the exclusive end time of this clip on the timeline in seconds.
    ///
    /// # Returns
    /// `f64` - Timeline out-point in seconds.
    pub fn timeline_end_sec(&self) -> f64 {
        self.get_timeline_start_sec() + self.timeline_duration_sec()
    }

    /// Maps a timeline timestamp inside this clip to its source media timestamp.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// `Option<f64>` - Corresponding source time if the clip covers `timeline_sec`.
    pub fn source_time_at(&self, timeline_sec: f64) -> Option<f64> {
        let start: f64 = self.get_timeline_start_sec();
        let end: f64 = self.timeline_end_sec();
        if timeline_sec < start || timeline_sec >= end {
            return None;
        }
        if let Some(frozen) = self.freeze_frame_sec() {
            return Some(frozen.clamp(self.get_source_in_sec(), self.get_source_out_sec()));
        }
        let local: f64 = (timeline_sec - start) * self.get_speed().clamp(0.1, 16.0);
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
    /// `Self` - Initialized project.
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
            }],
        }
    }

    /// Allocates the next unique entity identifier in this project.
    ///
    /// # Returns
    /// `u64` - Fresh unique ID.
    pub fn allocate_id(&mut self) -> u64 {
        let id: u64 = self.get_next_id();
        self.set_next_id(id + 1);
        id
    }

    /// Computes total timeline duration in seconds across all video and audio clips.
    ///
    /// # Returns
    /// `f64` - Maximum timeline end time in seconds.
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
            .map(|c: &AudioClip| {
                c.get_timeline_start_sec()
                    + (c.get_source_out_sec() - c.get_source_in_sec()).max(0.0)
            })
            .fold(0.0_f64, f64::max);
        v_max.max(a_max)
    }

    /// Serializes this timeline project into pretty `.dvid` JSON.
    ///
    /// # Returns
    /// `Result<String, String>` - JSON project string or serialization error.
    pub fn to_json(&self) -> Result<String, String> {
        to_string_pretty(self).map_err(|_| ERR_PROJECT_JSON.to_string())
    }

    /// Deserializes a `.dvid` JSON project string.
    ///
    /// # Arguments
    /// - `&str` - Serialized `.dvid` JSON text.
    ///
    /// # Returns
    /// `Result<Self, String>` - Parsed project or error.
    pub fn from_json(text: &str) -> Result<Self, String> {
        from_str(text).map_err(|_| ERR_PROJECT_JSON.to_string())
    }

    /// Imports a legacy `.dcut` text project into a full multi-track [`TimelineProject`].
    ///
    /// # Arguments
    /// - `&str` - Legacy `.dcut` file text.
    ///
    /// # Returns
    /// `Result<Self, String>` - Converted timeline project or parse error.
    pub fn from_legacy_dcut(text: &str) -> Result<Self, String> {
        parse_legacy_dcut(text)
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

/// Inherent implementation of [`VideoSession`].
impl VideoSession {
    /// Creates a new video editing session around a timeline project.
    ///
    /// # Arguments
    /// - `TimelineProject` - Initial project state.
    ///
    /// # Returns
    /// `Self` - Clean session at revision 0.
    pub fn new(project: TimelineProject) -> Self {
        Self {
            project,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            revision: 0,
            saved_revision: 0,
            memory_sources: BTreeMap::new(),
            frame_cache: FrameCache::new(DEFAULT_CACHE_CAPACITY),
            lut_cache: BTreeMap::new(),
        }
    }

    /// Reports whether the timeline has uncommitted changes relative to the last save point.
    ///
    /// # Returns
    /// `bool` - True when modified since save.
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
    }

    /// Undoes the most recent timeline edit.
    ///
    /// # Returns
    /// `Result<String, String>` - Label of the undone operation or an empty-history error.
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
        Ok(label)
    }

    /// Redoes the most recently undone timeline edit.
    ///
    /// # Returns
    /// `Result<String, String>` - Label of the redone operation or an empty-history error.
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
        Ok(label)
    }

    /// Adds a new video or adjustment track to the top of the track stack.
    ///
    /// # Arguments
    /// - `String` - Track display name.
    /// - `bool` - True to create a non-destructive adjustment track.
    ///
    /// # Returns
    /// `u64` - Identifier of the newly created track.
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
    /// `u64` - Identifier of the newly created audio track.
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
    /// `Result<u64, String>` - Assigned audio clip ID or validation error.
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

    /// Mutates mixer settings on an audio track while recording an undo snapshot.
    ///
    /// # Arguments
    /// - `u64` - Target audio track ID.
    /// - `F` - Mutation closure receiving `&mut AudioTrack`.
    ///
    /// # Returns
    /// `Result<(), String>` - Success or track-not-found error.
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

    /// Mutates properties on a video track (visibility, lock, opacity, blend) with undo tracking.
    ///
    /// # Arguments
    /// - `u64` - Target video track ID.
    /// - `F` - Mutation closure receiving `&mut VideoTrack`.
    ///
    /// # Returns
    /// `Result<(), String>` - Success or track-not-found error.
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
    /// `Result<u64, String>` - Assigned clip ID or track-not-found/locked error.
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
    /// `Result<(u64, u64), String>` - Left and newly created right clip IDs.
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
        let delta_src: f64 = (split_sec - start) * orig.get_speed().clamp(0.1, 16.0);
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
        Self::split_mask_keyframes(&mut left_clip, &mut right_clip, split_sec);
        let clips: &mut Vec<VideoClip> =
            self.get_mut_project().get_mut_video_tracks()[ti].get_mut_clips();
        clips[ci] = left_clip;
        clips.insert(ci + 1, right_clip);
        Ok((clip_id, right_id))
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
    /// `Result<(), String>` - Success or validation error.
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
    /// `Result<(), String>` - Success or clip-not-found error.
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
    /// `Result<(), String>` - Success or clip-not-found error.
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
    /// `Option<&VideoClip>` - Matching clip if present.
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
    /// `Result<Rgba32FImage, String>` - Rendered linear RGBA32F frame.
    pub fn render_frame_at(&mut self, time_sec: f64) -> Result<Rgba32FImage, String> {
        render_timeline_frame(self, time_sec)
    }

    /// Renders a single isolated clip (crop, transform and grade) without overlying tracks or alpha masks.
    ///
    /// # Arguments
    /// - `u64` - Target clip identifier.
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// `Result<Rgba32FImage, String>` - Isolated linear RGBA32F frame of canvas dimensions.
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
    /// `Result<ImageScopes, String>` - Computed multi-dimensional scopes.
    pub fn scopes_at(&mut self, time_sec: f64) -> Result<ImageScopes, String> {
        let frame: Rgba32FImage = self.render_frame_at(time_sec)?;
        Ok(Develop::compute_scopes(&frame, 256, 128, 128))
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
    /// `Self` - Initialized unity-gain audio clip.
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
        }
    }
}
