use super::*;

#[test]
fn srgb_luts_match_exact_color_math_for_8bit_and_16bit() {
    for raw in 0..=255u8 {
        let lut_val: f32 = VideoIo::srgb_u8_to_linear_fast(raw);
        let exact_val: f32 = ColorMath::srgb_to_linear(f32::from(raw) / 255.0);
        assert!(
            (lut_val - exact_val).abs() <= 1.0e-7,
            "srgb u8 lut mismatch at {raw}: lut={lut_val} exact={exact_val}"
        );
    }
    assert_eq!(VideoIo::linear_to_srgb_u8_fast(0.0), 0);
    assert_eq!(VideoIo::linear_to_srgb_u8_fast(1.0), 255);
    assert_eq!(VideoIo::linear_to_srgb_u16_fast(0.0), 0);
    assert_eq!(VideoIo::linear_to_srgb_u16_fast(1.0), 65535);
    for step in 0..=1000usize {
        let lin: f32 = step as f32 / 1000.0;
        let fast8: u8 = VideoIo::linear_to_srgb_u8_fast(lin);
        let exact8: u8 = ColorMath::linear_to_srgb_u8(lin);
        assert!(
            fast8.abs_diff(exact8) <= 1,
            "linear->u8 mismatch at {lin}: fast={fast8} exact={exact8}"
        );
        let fast16: u16 = VideoIo::linear_to_srgb_u16_fast(lin);
        let exact16: u16 = ColorMath::linear_to_srgb_u16(lin);
        assert!(
            fast16.abs_diff(exact16) <= 2,
            "linear->u16 mismatch at {lin}: fast={fast16} exact={exact16}"
        );
    }
    let img: Rgba32FImage = Rgba32FImage::from_fn(16, 8, |x: u32, y: u32| {
        let r: f32 = x as f32 / 15.0;
        let g: f32 = y as f32 / 7.0;
        Rgba([r, g, 0.5, 1.0])
    });
    let rgba8: Vec<u8> = VideoIo::linear_image_to_rgba_u8(&img);
    assert_eq!(rgba8.len(), 16 * 8 * 4);
    let roundtrip: Rgba32FImage = VideoIo::rgba_u8_to_linear_image(&rgba8, 16, 8).unwrap();
    for y in 0..8u32 {
        for x in 0..16u32 {
            let a: [f32; 4] = img.get_pixel(x, y).0;
            let b: [f32; 4] = roundtrip.get_pixel(x, y).0;
            for c in 0..4 {
                assert!(
                    (a[c] - b[c]).abs() < 0.02,
                    "roundtrip pixel ({x},{y}) ch {c}: {a:?} vs {b:?}"
                );
            }
        }
    }
    let rgb48_sdr: Vec<u8> = VideoIo::linear_image_to_rgb48le(&img, false);
    assert_eq!(rgb48_sdr.len(), 16 * 8 * 6);
    let rgb48_hdr: Vec<u8> = VideoIo::linear_image_to_rgb48le(&img, true);
    assert_eq!(rgb48_hdr.len(), 16 * 8 * 6);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn streaming_decoder_matches_direct_decode_and_accelerates_ride_mp4() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    let probe: MediaProbe = VideoIo::probe_file(media_path).unwrap();
    assert_eq!(probe.get_width(), 1920);
    assert_eq!(probe.get_height(), 1080);
    let fps: f64 = probe.fps().unwrap_or(30.0);
    let start_sec: f64 = 5.0;
    let stream_count: usize = 60;
    let t_stream_0: Instant = Instant::now();
    let mut decoder: StreamingDecoder =
        StreamingDecoder::open(media_path, start_sec, fps, Some((1920, 1080))).unwrap();
    let mut first_frame: Option<Rgba32FImage> = None;
    let mut mid_frame: Option<Rgba32FImage> = None;
    let mut last_frame: Option<Rgba32FImage> = None;
    for idx in 0..stream_count {
        let frame: Rgba32FImage = decoder.next_frame().unwrap().unwrap();
        assert_eq!(frame.dimensions(), (1920, 1080));
        if idx == 0 {
            first_frame = Some(frame);
        } else if idx == 30 {
            mid_frame = Some(frame);
        } else if idx == stream_count - 1 {
            last_frame = Some(frame);
        }
    }
    let stream_ms: f64 = t_stream_0.elapsed().as_secs_f64() * 1000.0;
    let stream_per_frame_ms: f64 = stream_ms / stream_count as f64;
    assert_eq!(decoder.get_spawn_count(), 1);
    let direct_count: usize = 6;
    let t_direct_0: Instant = Instant::now();
    let mut direct_0: Option<Rgba32FImage> = None;
    for idx in 0..direct_count {
        let ts: f64 = start_sec + idx as f64 / fps;
        let frame: Rgba32FImage =
            VideoIo::decode_frame_from_file(media_path, ts, Some((1920, 1080))).unwrap();
        if idx == 0 {
            direct_0 = Some(frame);
        }
    }
    let direct_ms: f64 = t_direct_0.elapsed().as_secs_f64() * 1000.0;
    let direct_per_frame_ms: f64 = direct_ms / direct_count as f64;
    let speedup: f64 = direct_per_frame_ms / stream_per_frame_ms.max(0.001);
    let t_stream360_0: Instant = Instant::now();
    let mut dec360: StreamingDecoder =
        StreamingDecoder::open(media_path, start_sec, fps, Some((640, 360))).unwrap();
    for _ in 0..stream_count {
        let frame: Rgba32FImage = dec360.next_frame().unwrap().unwrap();
        assert_eq!(frame.dimensions(), (640, 360));
    }
    let stream360_ms: f64 = t_stream360_0.elapsed().as_secs_f64() * 1000.0 / stream_count as f64;
    println!(
        "[R48 BENCH ride.mp4] 1080p direct={direct_per_frame_ms:.2} ms/f | 1080p streaming={stream_per_frame_ms:.2} ms/f ({:.1} fps, {speedup:.1}x) | 360p streaming={stream360_ms:.2} ms/f ({:.1} fps)",
        1000.0 / stream_per_frame_ms,
        1000.0 / stream360_ms
    );
    let strict_perf: bool = env::var_os("DARKROOM_PERF_ASSERT").is_some();
    let min_speedup: f64 = if cfg!(debug_assertions) || !strict_perf {
        1.5
    } else {
        5.0
    };
    assert!(
        speedup > min_speedup,
        "streaming decoder should be dramatically faster than per-frame spawn: speedup={speedup:.2}x (min={min_speedup}x)"
    );
    let s0: &Rgba32FImage = first_frame.as_ref().unwrap();
    let d0: &Rgba32FImage = direct_0.as_ref().unwrap();
    let mut diff_sum: f64 = 0.0;
    let mut samples: usize = 0;
    for y in (0..1080u32).step_by(90) {
        for x in (0..1920u32).step_by(160) {
            let sp: [f32; 4] = s0.get_pixel(x, y).0;
            let dp: [f32; 4] = d0.get_pixel(x, y).0;
            diff_sum +=
                f64::from((sp[0] - dp[0]).abs() + (sp[1] - dp[1]).abs() + (sp[2] - dp[2]).abs());
            samples += 3;
        }
    }
    let mae: f64 = diff_sum / (samples as f64);
    assert!(
        mae < 0.05,
        "streamed frame 0 diverged from direct decode: mae={mae}"
    );
    assert!(mid_frame.is_some());
    assert!(last_frame.is_some());
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "RideStream".to_string(),
        640,
        360,
        fps,
    ));
    let tid: u64 = session.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip =
        VideoClip::from_video(0, "Ride".to_string(), media_path.to_string(), 0.0, 2.0, 4.0);
    session.add_video_clip(tid, clip).unwrap();
    for i in 0..10usize {
        let rendered: Rgba32FImage = session.render_frame_at(i as f64 / fps).unwrap();
        assert_eq!(rendered.dimensions(), (640, 360));
    }
    assert_eq!(session.stream_spawn_count(), 1);
    let skipped: Rgba32FImage = session.render_frame_at(14.0 / fps).unwrap();
    assert_eq!(skipped.dimensions(), (640, 360));
    assert_eq!(session.stream_spawn_count(), 1);
    let rewound: Rgba32FImage = session.render_frame_at(0.0).unwrap();
    assert_eq!(rewound.dimensions(), (640, 360));
    session.close_streams();
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn pro_export_10bit_hdr_av1_dnxhr_hwaccel_audio_only_and_cancel() {
    let src_path: PathBuf = env::temp_dir().join("darkroom_r48_pro_src.mp4");
    let src_str: &str = src_path.to_str().unwrap();
    let status: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=256x144:r=10:d=1.0",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1.0",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            src_str,
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "ProExport".to_string(),
        256,
        144,
        10.0,
    ));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip =
        VideoClip::from_video(0, "Src".to_string(), src_str.to_string(), 0.0, 0.0, 0.6);
    session.add_video_clip(vt, clip).unwrap();
    let hw_path: PathBuf = env::temp_dir().join("darkroom_r48_hw.mp4");
    let mut hw_opts: VideoExportOptions = VideoExportOptions::default();
    hw_opts
        .set_codec(VideoCodec::H264)
        .set_hw_accel(HwAccel::Auto)
        .set_preset(EncodePreset::Ultrafast)
        .set_video_bitrate_kbps(Some(800))
        .set_include_audio(true);
    let mut reported: Vec<VideoExportProgress> = Vec::new();
    let count: usize = VideoIo::export_to_file_with_progress(
        &mut session,
        hw_path.to_str().unwrap(),
        &hw_opts,
        |p: VideoExportProgress| {
            reported.push(p);
            true
        },
    )
    .unwrap();
    assert_eq!(count, 6);
    assert_eq!(reported.len(), 6);
    for (idx, p) in reported.iter().enumerate() {
        assert_eq!(p.get_frames_done(), idx + 1);
    }
    assert!((reported.last().unwrap().get_progress() - 1.0).abs() < 1.0e-5);
    assert!(
        VideoIo::probe_file(hw_path.to_str().unwrap())
            .unwrap()
            .get_has_audio()
    );
    let cancel_path: PathBuf = env::temp_dir().join("darkroom_r48_cancel.mp4");
    let cancel_res: Result<usize, String> = VideoIo::export_to_file_with_progress(
        &mut session,
        cancel_path.to_str().unwrap(),
        &hw_opts,
        |p: VideoExportProgress| p.get_frames_done() < 2,
    );
    assert!(cancel_res.is_err());
    assert!(!cancel_path.exists());
    for hw_mode in [HwAccel::Nvenc, HwAccel::Vaapi] {
        let fallback_path: PathBuf = env::temp_dir().join("darkroom_r48_hw_fb.mp4");
        let mut fb_opts: VideoExportOptions = VideoExportOptions::default();
        fb_opts
            .set_codec(VideoCodec::H264)
            .set_hw_accel(hw_mode)
            .set_include_audio(false);
        let mut fb_ticks: Vec<usize> = Vec::new();
        let fb_count: usize = VideoIo::export_to_file_with_progress(
            &mut session,
            fallback_path.to_str().unwrap(),
            &fb_opts,
            |p: VideoExportProgress| {
                fb_ticks.push(p.get_frames_done());
                true
            },
        )
        .unwrap();
        assert_eq!(fb_count, 6);
        assert_eq!(fb_ticks, vec![1, 2, 3, 4, 5, 6]);
        assert!(fallback_path.exists());
        let _: Result<(), Error> = fs::remove_file(&fallback_path);
    }
    let hdr_path: PathBuf = env::temp_dir().join("darkroom_r48_hdr10.mp4");
    let mut hdr_opts: VideoExportOptions = VideoExportOptions::default();
    hdr_opts
        .set_codec(VideoCodec::H265)
        .set_bit_depth(ExportBitDepth::Bit10Hdr)
        .set_preset(EncodePreset::Ultrafast)
        .set_include_audio(false);
    let hdr_count: usize =
        VideoIo::export_to_file(&mut session, hdr_path.to_str().unwrap(), &hdr_opts).unwrap();
    assert_eq!(hdr_count, 6);
    let probe_out: Output = Command::new("ffmpeg")
        .args(["-nostdin", "-i", hdr_path.to_str().unwrap()])
        .output()
        .unwrap();
    let probe_stderr: String = String::from_utf8_lossy(&probe_out.stderr).into_owned();
    assert!(
        probe_stderr.contains("yuv420p10le"),
        "expected 10-bit pixel format in HDR export: {probe_stderr}"
    );
    let av1_path: PathBuf = env::temp_dir().join("darkroom_r48_av1.mp4");
    let mut av1_opts: VideoExportOptions = VideoExportOptions::default();
    av1_opts
        .set_codec(VideoCodec::Av1)
        .set_preset(EncodePreset::Ultrafast)
        .set_include_audio(false);
    av1_opts.set_range(Some(0.0), Some(0.3));
    let av1_count: usize =
        VideoIo::export_to_file(&mut session, av1_path.to_str().unwrap(), &av1_opts).unwrap();
    assert_eq!(av1_count, 3);
    assert_eq!(
        VideoIo::probe_file(av1_path.to_str().unwrap())
            .unwrap()
            .get_width(),
        256
    );
    let dnx_path: PathBuf = env::temp_dir().join("darkroom_r48_dnxhr.mov");
    let mut dnx_opts: VideoExportOptions = VideoExportOptions::default();
    dnx_opts
        .set_codec(VideoCodec::DnxHr)
        .set_include_audio(false);
    dnx_opts.set_range(Some(0.0), Some(0.3));
    let dnx_count: usize =
        VideoIo::export_to_file(&mut session, dnx_path.to_str().unwrap(), &dnx_opts).unwrap();
    assert_eq!(dnx_count, 3);
    assert_eq!(
        VideoIo::probe_file(dnx_path.to_str().unwrap())
            .unwrap()
            .get_width(),
        256
    );
    let wav_path: PathBuf = env::temp_dir().join("darkroom_r48_out.wav");
    let aac_path: PathBuf = env::temp_dir().join("darkroom_r48_out.m4a");
    let flac_path: PathBuf = env::temp_dir().join("darkroom_r48_out.flac");
    for (codec, path) in [
        (VideoCodec::AudioWav, &wav_path),
        (VideoCodec::AudioAac, &aac_path),
        (VideoCodec::AudioFlac, &flac_path),
    ] {
        let mut aopts: VideoExportOptions = VideoExportOptions::default();
        aopts.set_codec(codec).set_include_audio(true);
        let exported: usize =
            VideoIo::export_to_file(&mut session, path.to_str().unwrap(), &aopts).unwrap();
        assert!(exported >= 1);
        let ap: MediaProbe = VideoIo::probe_file(path.to_str().unwrap()).unwrap();
        assert!(ap.get_has_audio());
        let loud: LoudnessReport = AudioIo::measure_loudness(path.to_str().unwrap()).unwrap();
        assert!(loud.get_rms_dbfs() > -30.0);
    }
    for p in [
        &src_path,
        &hw_path,
        &cancel_path,
        &hdr_path,
        &av1_path,
        &dnx_path,
        &wav_path,
        &aac_path,
        &flac_path,
    ] {
        let _: Result<(), Error> = fs::remove_file(p);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn export_render_error_reaps_child_and_removes_partial_output() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("ErrCleanup".to_string(), 64, 48, 10.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "Good".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.2, 0.4, 0.6, 1.0],
                },
                0.0,
                0.0,
                0.2,
            ),
        )
        .unwrap();
    session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "Missing".to_string(),
                ClipKind::MemoryFrames {
                    source_id: "does_not_exist".to_string(),
                    fps: 10.0,
                },
                0.2,
                0.0,
                0.3,
            ),
        )
        .unwrap();
    let out_path: PathBuf = env::temp_dir().join("darkroom_r48_mid_err.mp4");
    let _: Result<(), Error> = fs::remove_file(&out_path);
    let mut opts: VideoExportOptions = VideoExportOptions::default();
    opts.set_codec(VideoCodec::H264).set_include_audio(false);
    let res: Result<usize, String> =
        VideoIo::export_to_file(&mut session, out_path.to_str().unwrap(), &opts);
    assert!(res.is_err());
    assert!(!out_path.exists());
}
