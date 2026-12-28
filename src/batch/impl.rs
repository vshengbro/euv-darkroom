use super::*;

/// Inherent implementation of [`Darkroom`].
impl Darkroom {
    /// Run one offline image job without overwriting an existing file.
    ///
    /// # Arguments
    ///
    /// - `&[String]` - Command and parameters without the executable name.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>`: Processing report or input and output error.
    pub fn batch(args: &[String]) -> Result<String, String> {
        let [op, out, rest @ ..] = args else {
            return Err(USAGE.into());
        };
        let path: &Path = Path::new(out);
        if path.exists() {
            return Err(ALREADY.into());
        }
        let start: Instant = Instant::now();
        let ext: String = suffix(path);
        let (doc, summary): (Document, String) = match op.as_str() {
            SER_SOURCE if rest.len() == 4 => {
                let (path, selection): (&Path, SerSelection) = ser_arguments(rest)?;
                if selection.0 != selection.1 && ext != PROJECT {
                    return Err(SER_PROJECT.into());
                }
                let frames: Vec<Rgba32FImage> = read_ser(path, selection)?;
                let doc: Document = ser_document(path, selection.0, frames)?;
                (doc, format!("ser {}–{}", selection.0, selection.1))
            }
            DO_SER_STACK if rest.len() == 7 => ser_stack(rest, ext == PROJECT)?,
            DO_STACK if rest.len() >= 4 => integration(rest, false)?,
            DO_ALIGN if rest.len() >= 2 && ext == PROJECT => integration(rest, true)?,
            DO_LAYERS if !rest.is_empty() && ext == PROJECT => (open_sequence(rest)?, op.clone()),
            DO_TRIM if rest.len() == 1 => {
                let mut doc: Document = open_sequence(rest)?;
                doc.edit(Edit::TrimOpaque)?;
                (doc, op.clone())
            }
            DO_LUMA if rest.len() == 5 && ext == PROJECT => (luminosity(rest)?, op.clone()),
            DO_STARS if rest.len() == 5 && ext == PROJECT => star_project(rest)?,
            DO_GRADIENT if rest.len() == 7 && ext == PROJECT => gradient_project(rest)?,
            DO_STAMP if rest.len() >= 8 && rest.len() % 2 == 0 => (clone_stamp(rest)?, op.clone()),
            DO_RGB_ALIGN if rest.len() == 2 || rest.len() == 5 => rgb_align(rest)?,
            DO_REFINE if rest.len() == 3 && ext == PROJECT => refine_project(rest)?,
            DO_LEVELS if rest.len() == 1 => {
                let mut doc: Document = open_sequence(rest)?;
                let mapped: Rgba32FImage = Develop::auto_levels(doc.active_image());
                doc.edit(Edit::Filter(mapped))?;
                (doc, op.clone())
            }
            DO_CONVERT if rest.len() == 1 => (open_sequence(rest)?, op.clone()),
            action
                if [DO_GRADE, DO_WAVE, DO_LUMA_WAVE, DO_CAL].contains(&action)
                    && rest.len() >= 2 =>
            {
                let mut doc: Document = open_sequence(&rest[..1])?;
                let frame: &Rgba32FImage = doc.active_image();
                let image: Rgba32FImage = match op.as_str() {
                    DO_GRADE => Develop::develop(frame, &adjustments(&rest[1..])?),
                    DO_CAL if rest.len() == 4 => Develop::calibrate(
                        frame,
                        master(&rest[1])?.as_ref(),
                        master(&rest[2])?.as_ref(),
                        master(&rest[3])?.as_ref(),
                    )?,
                    DO_WAVE if rest.len() == 3 => {
                        Astro::wavelets(frame, bands(&rest[1], -1.0)?, number(&rest[2], 0.0, 1.0)?)
                    }
                    DO_LUMA_WAVE if rest.len() == 4 => Astro::luma_wavelets(
                        frame,
                        bands(&rest[1], -1.0)?,
                        bands(&rest[2], 0.0)?,
                        number(&rest[3], 0.0, 1.0)?,
                    )?,
                    _ => return Err(INVALID.into()),
                };
                doc.edit(Edit::Filter(image))?;
                (doc, op.clone())
            }
            _ => return Err(USAGE.into()),
        };
        let data: Vec<u8> = serialize(&doc, &ext)?;
        write_new(path, &data)?;
        Ok(format!(
            "{summary}   {} × {}   {} bytes   {:?}   {out}",
            doc.active_image().width(),
            doc.active_image().height(),
            data.len(),
            start.elapsed()
        ))
    }

    /// Launch the editor or run the requested command-line operation.
    ///
    /// # Arguments
    ///
    /// - `Vec<String>` - Arguments without the executable name.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>`: Completion status or diagnostic.
    pub fn launch(args: Vec<String>) -> Result<(), String> {
        match args.first().map(String::as_str) {
            Some(HELP) => println!("{USAGE}"),
            Some(BENCH) => println!("{}", benchmark()?),
            None | Some(HEADLESS) | Some(OPEN_INPUT) => {
                let headless: bool = args.first().is_some_and(|s: &String| s == HEADLESS);
                let mut remaining: &[String] = &args[usize::from(headless)..];
                if headless && remaining.first().is_some_and(|s: &String| s == SOFTWARE) {
                    remaining = &remaining[1..];
                }
                let mut studio: Studio = match remaining {
                    [] => Darkroom::session(1380, 888, headless)?,
                    [flag, paths @ ..] if flag == OPEN_INPUT && paths.len() == 1 => {
                        let doc: Document = open_sequence(paths)?;
                        Darkroom::session_with_document(1380, 888, headless, doc)?
                    }
                    _ => return Err(INVALID.into()),
                };
                loop {
                    let _: FrameStats = studio
                        .get_mut_app()
                        .run_frames(headless.then_some(3))
                        .map_err(|e: PlatformError| format!("{e:?}"))?;
                    if headless || !studio.protect_close() {
                        break;
                    }
                }
                if headless {
                    let frame: &Framebuffer =
                        studio.get_app().get_renderer().framebuffer().ok_or(ABORT)?;
                    println!(
                        "euv: {} × {} · {} rendered bytes",
                        frame.get_width(),
                        frame.get_height(),
                        frame.get_pixels().len()
                    );
                }
            }
            _ => println!("{}", Darkroom::batch(&args)?),
        }
        Ok(())
    }
}
