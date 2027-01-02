use super::*;

#[test]
fn ebu_r128_loudness_true_peak_and_waveform_peaks_match_oracles() {
    let sr: u32 = 48_000;
    let total_frames: usize = sr as usize * 2;
    let amp: f32 = 0.1;
    let mut stereo_sine: Vec<f32> = Vec::with_capacity(total_frames * 2);
    for n in 0..total_frames {
        let s: f32 = amp * (2.0 * PI * 1000.0 * n as f32 / sr as f32).sin();
        stereo_sine.push(s);
        stereo_sine.push(s);
    }
    let report: LoudnessReport = AudioIo::measure_loudness_pcm(&stereo_sine, 2, sr).unwrap();
    let expected_rms_db: f64 = 20.0 * (0.1_f64 / 2.0_f64.sqrt()).log10();
    let expected_peak_db: f64 = 20.0 * 0.1_f64.log10();
    assert!(
        (report.get_rms_dbfs() - expected_rms_db).abs() < 0.05,
        "rms={} expected={expected_rms_db}",
        report.get_rms_dbfs()
    );
    assert!(
        (report.get_sample_peak_dbfs() - expected_peak_db).abs() < 0.05,
        "peak={} expected={expected_peak_db}",
        report.get_sample_peak_dbfs()
    );
    assert!(
        (report.get_true_peak_dbtp() - expected_peak_db).abs() < 0.15,
        "true_peak={} expected={expected_peak_db}",
        report.get_true_peak_dbtp()
    );
    assert!(
        (report.get_integrated_lufs() - (-20.0)).abs() < 0.4,
        "integrated_lufs={}",
        report.get_integrated_lufs()
    );
    assert!((report.get_short_term_max_lufs() - report.get_integrated_lufs()).abs() < 0.5);
    assert!((report.get_momentary_max_lufs() - report.get_integrated_lufs()).abs() < 0.5);

    let half_sqrt2: f32 = 0.5_f32.sqrt();
    let mut inter_sample: Vec<f32> = Vec::with_capacity(sr as usize);
    for n in 0..sr as usize {
        let phase: usize = n % 4;
        let v: f32 = if phase < 2 { half_sqrt2 } else { -half_sqrt2 };
        inter_sample.push(v);
    }
    let isp: LoudnessReport = AudioIo::measure_loudness_pcm(&inter_sample, 1, sr).unwrap();
    assert!(
        isp.get_true_peak_dbtp() > isp.get_sample_peak_dbfs() + 2.0,
        "4x true peak must exceed inter-sample peak: tp={} sp={}",
        isp.get_true_peak_dbtp(),
        isp.get_sample_peak_dbfs()
    );

    let silence: Vec<f32> = vec![0.0; 48_000];
    let silent_report: LoudnessReport = AudioIo::measure_loudness_pcm(&silence, 1, sr).unwrap();
    assert!(silent_report.get_integrated_lufs() <= -100.0);
    assert!(silent_report.get_rms_dbfs() <= -100.0);

    let mut split_sig: Vec<f32> = vec![0.0; sr as usize * 2];
    for (n, slot) in split_sig.iter_mut().enumerate().skip(sr as usize) {
        *slot = 0.8 * (2.0 * PI * 440.0 * n as f32 / sr as f32).sin();
    }
    let peaks: WaveformPeaks = AudioIo::extract_waveform_peaks_pcm(&split_sig, 1, sr, 100).unwrap();
    assert_eq!(peaks.get_max_peaks().len(), 100);
    assert_eq!(peaks.get_min_peaks().len(), 100);
    assert_eq!(peaks.get_rms_peaks().len(), 100);
    for i in 0..45usize {
        assert!(peaks.get_max_peaks()[i].abs() < 0.01);
        assert!(peaks.get_rms_peaks()[i] < 0.01);
    }
    for i in 55..100usize {
        assert!(peaks.get_max_peaks()[i] > 0.75);
        assert!(peaks.get_min_peaks()[i] < -0.75);
        assert!((peaks.get_rms_peaks()[i] - 0.8 / 2.0_f32.sqrt()).abs() < 0.05);
    }
    let mip: WaveformPeaks = peaks.downsample(2);
    assert_eq!(mip.get_max_peaks().len(), 50);
    assert!(mip.get_max_peaks()[40] > 0.75);
    assert!(mip.get_max_peaks()[5] < 0.01);
}

#[test]
fn audio_clip_split_trim_remove_ripple_and_undo_redo_work() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("AudioEdit".to_string(), 64, 36, 30.0));
    let at: u64 = session.get_project().get_audio_tracks()[0].get_id();
    let mut aclip: AudioClip = AudioClip::from_file(
        0,
        "Narration".to_string(),
        "/tmp/voice.wav".to_string(),
        0.0,
        0.0,
        6.0,
    );
    aclip.set_fade_in_sec(0.5).set_fade_out_sec(0.5);
    aclip.set_keyframe(
        AnimParam::Volume,
        ScalarKeyframe::new(0.0, 0.2, KeyframeInterp::Linear),
    );
    aclip.set_keyframe(
        AnimParam::Volume,
        ScalarKeyframe::new(6.0, 1.0, KeyframeInterp::Linear),
    );
    let cid: u64 = session.add_audio_clip(at, aclip).unwrap();
    let (left_id, right_id): (u64, u64) = session.split_audio_clip_at(cid, 3.0).unwrap();
    assert_eq!(left_id, cid);
    assert_ne!(right_id, cid);
    let left: &AudioClip = session.find_audio_clip(left_id).unwrap();
    let right: &AudioClip = session.find_audio_clip(right_id).unwrap();
    assert!((left.get_source_out_sec() - 3.0).abs() < 1.0e-5);
    assert!((right.get_source_in_sec() - 3.0).abs() < 1.0e-5);
    assert!((left.get_fade_in_sec() - 0.5).abs() < 1.0e-5);
    assert!(left.get_fade_out_sec().abs() < 1.0e-5);
    assert!(right.get_fade_in_sec().abs() < 1.0e-5);
    assert!((right.get_fade_out_sec() - 0.5).abs() < 1.0e-5);
    assert!((left.effective_gain_at(3.0) - 0.6).abs() < 1.0e-4);
    assert!((right.effective_gain_at(3.0) - 0.6).abs() < 1.0e-4);

    session.trim_audio_clip(right_id, 3.5, 5.5).unwrap();
    assert!(
        (session
            .find_audio_clip(right_id)
            .unwrap()
            .timeline_duration_sec()
            - 2.0)
            .abs()
            < 1.0e-5
    );

    session.remove_audio_clip(left_id, true).unwrap();
    assert!(session.find_audio_clip(left_id).is_none());
    assert!(
        session
            .find_audio_clip(right_id)
            .unwrap()
            .get_timeline_start_sec()
            .abs()
            < 1.0e-5
    );
    session.undo().unwrap();
    assert!(session.find_audio_clip(left_id).is_some());
    session.redo().unwrap();
    assert!(session.find_audio_clip(left_id).is_none());
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn audio_dsp_eq_compressor_limiter_gate_and_sidechain_ducking_export_cleanly() {
    let voice_path: PathBuf = env::temp_dir().join("darkroom_r43_voice.wav");
    let music_path: PathBuf = env::temp_dir().join("darkroom_r43_music.wav");
    let out_duck_path: PathBuf = env::temp_dir().join("darkroom_r43_ducked.wav");
    let out_dry_path: PathBuf = env::temp_dir().join("darkroom_r43_dry.wav");
    let s1: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=800:sample_rate=48000:duration=1.0",
            "-af",
            "volume=0.8",
            voice_path.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    let s2: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=220:sample_rate=48000:duration=1.0",
            "-af",
            "volume=0.6",
            music_path.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(s1.success() && s2.success());

    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("DSP".to_string(), 64, 36, 10.0));
    let voice_track: u64 = session.get_project().get_audio_tracks()[0].get_id();
    let music_track: u64 = session.add_audio_track("Music".to_string());
    session
        .add_audio_clip(
            voice_track,
            AudioClip::from_file(
                0,
                "Voice".to_string(),
                voice_path.to_str().unwrap().to_string(),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let mut music_clip: AudioClip = AudioClip::from_file(
        0,
        "Music".to_string(),
        music_path.to_str().unwrap().to_string(),
        0.0,
        0.0,
        1.0,
    );
    music_clip
        .get_mut_effects()
        .get_mut_eq_low()
        .set_gain_db(3.0);
    music_clip
        .get_mut_effects()
        .get_mut_eq_mid()
        .set_gain_db(-2.0);
    music_clip
        .get_mut_effects()
        .get_mut_eq_high()
        .set_gain_db(1.5);
    music_clip
        .get_mut_effects()
        .get_mut_compressor()
        .set_enabled(true);
    music_clip
        .get_mut_effects()
        .get_mut_limiter()
        .set_enabled(true);
    music_clip
        .get_mut_effects()
        .get_mut_noise_gate()
        .set_enabled(true)
        .set_threshold_db(-50.0);
    session.add_audio_clip(music_track, music_clip).unwrap();

    let mut opts: VideoExportOptions = VideoExportOptions::default();
    opts.set_codec(VideoCodec::AudioWav).set_include_audio(true);
    VideoIo::export_to_file(&mut session, out_dry_path.to_str().unwrap(), &opts).unwrap();

    session
        .mutate_audio_track(music_track, |t: &mut AudioTrack| {
            t.get_mut_effects()
                .get_mut_sidechain()
                .set_enabled(true)
                .set_key_track_id(voice_track)
                .set_threshold_db(-24.0)
                .set_ratio(8.0)
                .set_attack_ms(5.0)
                .set_release_ms(80.0);
        })
        .unwrap();
    let graph: String = VideoIo::audio_filter_graph(session.get_project(), 0.0, 1.0);
    assert!(graph.contains("equalizer="));
    assert!(graph.contains("acompressor="));
    assert!(graph.contains("alimiter="));
    assert!(graph.contains("agate="));
    assert!(graph.contains("sidechaincompress="));
    VideoIo::export_to_file(&mut session, out_duck_path.to_str().unwrap(), &opts).unwrap();

    let dry_loud: LoudnessReport =
        AudioIo::measure_loudness(out_dry_path.to_str().unwrap()).unwrap();
    let duck_loud: LoudnessReport =
        AudioIo::measure_loudness(out_duck_path.to_str().unwrap()).unwrap();
    assert!(
        duck_loud.get_rms_dbfs() < dry_loud.get_rms_dbfs() - 0.3,
        "sidechain ducking should reduce overall mix level: duck={} dry={}",
        duck_loud.get_rms_dbfs(),
        dry_loud.get_rms_dbfs()
    );
    let pyramid: Vec<WaveformPeaks> =
        AudioIo::extract_waveform_pyramid(out_duck_path.to_str().unwrap(), &[64, 16]).unwrap();
    assert_eq!(pyramid.len(), 2);
    assert_eq!(pyramid[0].get_max_peaks().len(), 64);
    assert_eq!(pyramid[1].get_max_peaks().len(), 16);

    for p in [&voice_path, &music_path, &out_duck_path, &out_dry_path] {
        let _: Result<(), Error> = fs::remove_file(p);
    }
}
