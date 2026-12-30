use super::*;

/// Default construction for [`MovieEffect`].
impl Default for MovieEffect {
    /// Constructs a default [`MovieEffect`] value.
    fn default() -> Self {
        ORIGINAL
    }
}

/// Canonical project and renderer encoding for the selected effect.
impl EffectMix {
    /// Preserve legacy records at full strength and keep the chosen preset at zero.
    ///
    /// # Returns
    ///
    /// - `String` - One trusted preset token with an optional percentage.
    pub(crate) fn argument(&self) -> String {
        let token: &str = self.get_preset().token;
        match self.get_intensity() {
            Intensity::Fixed(FULL_STRENGTH) => token.into(),
            Intensity::Fixed(percent) => format!("{token}{MIX_MARKER}{percent}"),
            Intensity::Track(keys) => {
                let mut text: String = token.into();
                let mut separator: char = MIX_MARKER;
                for key in keys {
                    text.push_str(&format!(
                        "{separator}{}{KEY_VALUE}{}",
                        key.time, key.percent
                    ));
                    separator = COLON;
                }
                text
            }
        }
    }
}

/// Bounds that guarantee at least one full-strength pixel at the center.
impl PixelRect {
    /// Format unscaled coordinates for the inspector or the command line.
    ///
    /// # Returns
    ///
    /// - `String` - Left, top, width and height, without a path or a feather.
    pub(crate) fn coordinates(&self) -> String {
        format!(
            "{},{},{},{}",
            self.get_x(),
            self.get_y(),
            self.get_width(),
            self.get_height()
        )
    }

    /// Return the largest inward feather supported by this rectangle.
    ///
    /// # Returns
    ///
    /// - `u32` - Maximum integer width in post-crop pixels.
    pub(crate) fn feather_limit(&self) -> u32 {
        self.get_width().min(self.get_height()).saturating_sub(1) / 2
    }
}

/// Operations shared by the interactive editor and the command representation.
impl EffectMask {
    /// Locate a key or the index at which a new one should be inserted.
    ///
    /// # Arguments
    ///
    /// - `f64` - Playhead time in seconds from the source start.
    ///
    /// # Returns
    ///
    /// - `Result<usize, usize>` - Existing key index or insertion point.
    pub(crate) fn locate(&self, time: f64) -> Result<usize, usize> {
        self.get_points()
            .binary_search_by(|key: &MaskPoint| key.time.total_cmp(&time))
    }

    /// Encode both static and animated masks without emitting a pending anchor.
    ///
    /// # Returns
    ///
    /// - `String` - Canonical renderer argument; hard edges retain legacy syntax.
    pub(crate) fn argument(&self) -> String {
        let mut mask: String = self.get_area().coordinates();
        if self.get_outside() {
            mask.insert_str(0, OUTSIDE_PREFIX);
        }
        if self.get_feather() != 0 {
            mask.push(FEATHER_MARKER);
            mask.push_str(&self.get_feather().to_string());
        }
        let points: &[MaskPoint] = self.get_points();
        if points.len() < 2 {
            return mask;
        }
        let origin: MaskPoint = points[0];
        let rest: &[MaskPoint] = &points[1..];
        mask.push(MOTION_MARKER);
        match self.get_curve() {
            MotionCurve::Linear => (),
            MotionCurve::Smooth => mask.push_str(SMOOTH_PREFIX),
            MotionCurve::Hold => mask.push_str(HOLD_PREFIX),
        }
        mask.push_str(&origin.time.to_string());
        for point in rest {
            mask.push_str(&format!(":{}:{},{}", point.time, point.x, point.y));
        }
        mask
    }
}

/// A reversible audio edit shared by project records, the CLI and the editor.
impl ClipAudio {
    /// Parse an exact sound record with bounded ASCII integer fields.
    ///
    /// # Arguments
    ///
    /// - `&str` - Single audio setting.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Validated parameters or a format error.
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        if value == MUTE {
            return Ok(Self {
                muted: true,
                ..ORIGINAL_AUDIO
            });
        }
        let mut parts: Split<'_, char> = value.split(':');
        let muted: bool = match parts.next() {
            Some(AUDIO) => false,
            Some(MUTE) => true,
            _ => return Err(AUDIO_ERROR.into()),
        };
        let (Some(volume), Some(attack), Some(release), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(AUDIO_ERROR.into());
        };
        Self::from_fields(muted, volume, attack, release)
    }

    /// Read the same bounded integer fields from an editor or serialized edit.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether to remove audio on export.
    /// - `&str` - Linear volume percent.
    /// - `&str` - Fade-in milliseconds.
    /// - `&str` - Fade-out milliseconds.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Normalized settings or invalid field error.
    pub(crate) fn from_fields(
        muted: bool,
        volume: &str,
        attack: &str,
        release: &str,
    ) -> Result<Self, String> {
        let number = move |s: &str, limit: u32| -> Result<u32, String> {
            if s.len() > 6 || !s.bytes().all(|b: u8| b.is_ascii_digit()) {
                return Err(AUDIO_ERROR.into());
            }
            s.parse::<u32>()
                .ok()
                .filter(|n: &u32| *n <= limit)
                .ok_or_else(|| AUDIO_ERROR.into())
        };
        Ok(Self {
            muted,
            volume: number(volume, MAX_VOLUME)?,
            fade_in: number(attack, MAX_FADE_MS)?,
            fade_out: number(release, MAX_FADE_MS)?,
        })
    }

    /// Check fade lengths against the cut, including open-ended clips with a measured length.
    ///
    /// # Arguments
    ///
    /// - `f64` - Inclusive source start.
    /// - `Option<f64>` - Explicit out point, required for a release.
    /// - `Option<&Probe>` - Original metadata, when already available.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or an actionable source or range error.
    pub(crate) fn validate(
        &self,
        start: f64,
        end: Option<f64>,
        source: Option<&Probe>,
    ) -> Result<(), String> {
        if !self.custom() {
            return Ok(());
        }
        if source.is_some_and(|info: &Probe| !info.has_audio) {
            return Err(AUDIO_MISSING.into());
        }
        if end.is_none() && self.get_fade_out() > 0 {
            return Err(AUDIO_NO_END.into());
        }
        if let Some(stop) = end.or_else(|| source.and_then(|info: &Probe| info.duration)) {
            let seconds: f64 = f64::from(self.get_fade_in() + self.get_fade_out()) / 1000.0;
            if start + seconds > stop + 2.0 * f64::EPSILON * stop {
                return Err(AUDIO_OVERLAP.into());
            }
        }
        Ok(())
    }

    /// Determine whether a gain or fade needs the extended project record.
    ///
    /// # Returns
    ///
    /// - `bool` - True even for a customized track temporarily muted for export.
    fn custom(&self) -> bool {
        self.get_volume() != ORIGINAL_AUDIO.volume
            || self.get_fade_in() != 0
            || self.get_fade_out() != 0
    }

    /// Encode unchanged sound using the original project spelling.
    ///
    /// # Returns
    ///
    /// - `String` - Canonical sound record.
    pub(crate) fn argument(&self) -> String {
        let Self {
            muted,
            volume,
            fade_in,
            fade_out,
        } = *self;
        if !self.custom() {
            return if muted { MUTE } else { KEEP_AUDIO }.into();
        }
        let name: &str = if muted { MUTE } else { AUDIO };
        format!("{name}:{volume}:{fade_in}:{fade_out}")
    }

    /// Apply fades on the shared input clock so a late track stays late.
    ///
    /// # Arguments
    ///
    /// - `f64` - First included source time.
    /// - `Option<f64>` - Exclusive out point when set.
    ///
    /// # Returns
    ///
    /// - `String` - Audio graph, empty for an unmodified open-ended cut.
    fn filter(&self, start: f64, end: Option<f64>) -> String {
        let Self {
            volume,
            fade_in,
            fade_out,
            ..
        } = *self;
        let mut filters: Vec<String> = Vec::new();
        if let Some(stop) = end {
            filters.push(format!("atrim=end={stop}"));
        }
        if volume != ORIGINAL_AUDIO.volume {
            filters.push(format!("volume={volume}/100"));
        }
        if fade_in > 0 {
            filters.push(format!("afade=t=in:st={start:.9}:d={fade_in}ms"));
        }
        if fade_out > 0
            && let Some(stop) = end
        {
            let at: f64 = (stop - f64::from(fade_out) / 1000.0).max(0.0);
            filters.push(format!("afade=t=out:st={at:.9}:d={fade_out}ms"));
        }
        filters.join(",")
    }
}

/// Inherent execution implementation for validated movie jobs.
impl MovieJob {
    /// Decode a bounded prefix for temporal stills. An empty candidate permits a retry.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Private staging file.
    /// - `(u32, u32)` - Post-crop output dimensions.
    /// - `f64` - Actual input seek, never earlier than the cut.
    /// - `Option<f64>` - Exclusive end in the source clock.
    ///
    /// # Returns
    ///
    /// - `Result<process::Output, String>` - Successful encoder process or its diagnostic.
    fn encode(
        &self,
        target: &Path,
        (width, height): (u32, u32),
        seek: f64,
        limit: Option<f64>,
    ) -> Result<process::Output, String> {
        let MovieJob {
            input,
            kind,
            start,
            context,
            audio,
            ..
        } = self;
        let mut command: process::Command = ffmpeg()?;
        command.args(match kind {
            OutputKind::Mp4 => RENDER,
            OutputKind::Png => STILL_DIAGNOSTICS,
        });
        // Decode a small guard interval because the demuxer rounds its time limit.
        // Video and audio filters enforce the actual end on the original timeline.
        command.args(SOURCE_CLOCK).arg(SEEK).arg(seek.to_string());
        if let Some(limit) = limit {
            command
                .arg(LENGTH)
                .arg((limit - seek + DURATION_PRECISION).to_string());
        }
        // Shift both tracks together so a delayed audio track stays delayed.
        command
            .arg(INPUT_OPTION)
            .arg(input)
            .arg(SEEK)
            .arg(seek.to_string());
        let window: String = trim_window(*context, limit);
        let mut graph: String = video_filter(self, width, height);
        if context < start {
            let tick: String = boundary_tick(*start);
            // A sparse seek may land on the target without enough history. Keep
            // that candidate tagged until after trim so a later frame cannot win.
            let candidate: String = if seek > *context {
                format!("if(lt(N,{HISTORY_FRAMES}),-2,PTS)")
            } else {
                "PTS".into()
            };
            graph.push_str(&format!(
                ",setpts='if(gte(PTS,{tick}),{candidate},-1)',select='not(eq(pts,-1))',trim=end_frame=1,select='gte(pts,0)'"
            ));
        }
        command
            .arg(FILTER_COMPLEX)
            .arg(format!("[0:V:0]{window}{graph}[video]"));
        command.args(VIDEO_TRACK);
        match kind {
            OutputKind::Mp4 => {
                if !audio.muted {
                    command.args(AUDIO_TRACK);
                    let filters: String = audio.filter(*start, limit);
                    if !filters.is_empty() {
                        command.arg(AUDIO_FILTER).arg(filters);
                    }
                }
                let format: &str = if width.is_multiple_of(2) && height.is_multiple_of(2) {
                    YUV420P
                } else {
                    YUV444P
                };
                command.args(MP4_FLAGS).arg(format);
            }
            OutputKind::Png => {
                command.args(PNG_FLAGS);
            }
        }
        let result: process::Output = command
            .args(WRITE_TEMP)
            .arg(target)
            .output()
            .map_err(spawn_error)?;
        if !result.status.success() {
            return Err(format!("{FFMPEG_FAILED} {}", diagnostic(&result.stderr)));
        }
        Ok(result)
    }

    /// Render one preview frame or trimmed MP4 through a private temporary file.
    ///
    /// # Arguments
    ///
    /// - `Option<f64>` - Saved source time requiring strict project bounds.
    ///
    /// # Returns
    ///
    /// - `Result<(String, Probe), String>`: Render report or media processing error.
    pub(super) fn run(&self, project_head: Option<f64>) -> Result<(String, Probe), String> {
        let MovieJob {
            input,
            output,
            kind,
            start,
            context,
            end,
            crop,
            audio,
            ..
        } = self;
        let started: Instant = Instant::now();
        let mut source: Probe = probe(input)?;
        validate_geometry(self, &source)?;
        audio.validate(*start, *end, Some(&source))?;
        if let Some(head) = project_head {
            validate_time(head, end.unwrap_or(head), &source)?;
        }
        // A still uses a finite END as a search window, including the initial duration probe.
        let limit: Option<f64> = match kind {
            OutputKind::Png => {
                (*end).map(|end: f64| source.duration.map_or(end, |seconds: f64| end.min(seconds)))
            }
            OutputKind::Mp4 => *end,
        };
        validate_time(*start, limit.unwrap_or(*start), &source)?;
        let width: u32 = crop.map_or(source.width, |rectangle: PixelRect| rectangle.width);
        let height: u32 = crop.map_or(source.height, |rectangle: PixelRect| rectangle.height);
        let parent: &Path = output.parent().ok_or(OUTPUT_ERROR)?;
        // The encoder reopens its output. Protect its name before creation,
        // on the same volume as the atomic, no-overwrite publication.
        let mut builder: Builder<'_, '_> = Builder::new();
        #[cfg(unix)]
        builder.permissions(fs::Permissions::from_mode(0o700));
        let staging: TempDir = builder
            .prefix(STAGING)
            .tempdir_in(parent)
            .map_err(|error: io::Error| error.to_string())?;
        let temporary: NamedTempFile =
            NamedTempFile::new_in(staging.path()).map_err(|error: io::Error| error.to_string())?;
        // The seek hint is not a frame-count assumption. Retry from the true
        // in point if a variable-rate gap hid either of the two prior frames.
        let seek: f64 = context.max(*start - HISTORY_SECONDS);
        let mut result: process::Output =
            self.encode(temporary.path(), (width, height), seek, limit)?;
        if seek > *context && frame_count(&result.stdout) == 0 {
            result = self.encode(temporary.path(), (width, height), *context, limit)?;
        }
        let frames: u64 = frame_count(&result.stdout);
        if frames == 0 {
            return Err(empty_render(&result.stderr).into());
        }
        let metadata: fs::Metadata = temporary
            .reopen()
            .and_then(|file: File| file.metadata())
            .map_err(|error: io::Error| error.to_string())?;
        if metadata.len() == 0 {
            return Err(EMPTY_OUTPUT.into());
        }
        // Encoder progress can end on a reordered frame. Read the muxed duration
        // and audio stream before publishing, without a second decode for PNG.
        let summary: String = match kind {
            OutputKind::Png => {
                source.fps = frame_rate(&result.stderr, source.fps);
                format!("preview at {start:.3}s")
            }
            OutputKind::Mp4 => {
                let rendered: Probe = probe(temporary.path())?;
                let audio: &str = if audio.muted {
                    "muted"
                } else if rendered.has_audio {
                    "audio"
                } else {
                    "silent"
                };
                match rendered.duration {
                    Some(duration) => format!("{duration:.3}s   {audio}"),
                    None => audio.to_owned(),
                }
            }
        };
        temporary
            .as_file()
            .sync_all()
            .map_err(|error: io::Error| error.to_string())?;
        temporary
            .persist_noclobber(output)
            .map_err(|error: PersistError| error.to_string())?;
        Ok((
            format!(
                "{kind:?} {width} × {height}   {frames} frame(s)   {summary}   {} bytes   {:?}   {}",
                metadata.len(),
                started.elapsed(),
                output.display()
            ),
            source,
        ))
    }
}
