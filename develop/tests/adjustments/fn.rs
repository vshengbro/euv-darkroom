use super::*;

#[test]
fn chroma_noise_defaults_to_zero_and_has_independent_accessors() {
    let mut settings: Adjustments = Adjustments::default();
    assert_eq!(settings.get_chroma_noise(), 0.0);
    settings.set_chroma_noise(0.4);
    assert_eq!(settings.get_chroma_noise(), 0.4);
    assert_eq!(settings.get_denoise(), 0.0);
    settings.set_denoise(0.7);
    assert_eq!(settings.get_chroma_noise(), 0.4);
    assert_eq!(settings.get_denoise(), 0.7);
    let converted: Adjustments = Adjustments::from([0.0; 17]);
    assert_eq!(converted.get_chroma_noise(), 0.0);
}

#[test]
fn default_adjustments_are_neutral() {
    let settings: Adjustments = Adjustments::default();
    let fields: [f32; 17] = [
        settings.get_exposure(),
        settings.get_contrast(),
        settings.get_highlights(),
        settings.get_shadows(),
        settings.get_whites(),
        settings.get_blacks(),
        settings.get_temperature(),
        settings.get_tint(),
        settings.get_saturation(),
        settings.get_vibrance(),
        settings.get_clarity(),
        settings.get_dehaze(),
        settings.get_vignette(),
        settings.get_sharpen(),
        settings.get_denoise(),
        settings.get_stretch(),
        settings.get_gradient(),
    ];
    assert_eq!(fields, [0.0; 17]);
    let expected: [f32; 17] = [
        0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
    ];
    let converted: Adjustments = Adjustments::from(expected);
    assert_eq!(
        [
            converted.get_exposure(),
            converted.get_contrast(),
            converted.get_highlights(),
            converted.get_shadows(),
            converted.get_whites(),
            converted.get_blacks(),
            converted.get_temperature(),
            converted.get_tint(),
            converted.get_saturation(),
            converted.get_vibrance(),
            converted.get_clarity(),
            converted.get_dehaze(),
            converted.get_vignette(),
            converted.get_sharpen(),
            converted.get_denoise(),
            converted.get_stretch(),
            converted.get_gradient(),
        ],
        expected
    );
    let mut copied: Adjustments = settings;
    copied.set_exposure(0.5);
    copied.set_gradient(0.75);
    assert_eq!(copied.get_exposure(), 0.5);
    assert_eq!(copied.get_gradient(), 0.75);
    assert!(format!("{copied:?}").contains("Adjustments"));
}
