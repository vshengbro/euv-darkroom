use super::*;

#[test]
fn smart_object_preserves_source_across_scale_roundtrip_and_all_smart_filters_and_v4() {
    let sharp: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if x == 32 && y == 32 {
            Rgba([0.95, 0.95, 0.95, 1.0])
        } else if ((x / 4) + (y / 4)).is_multiple_of(2) {
            Rgba([0.85, 0.25, 0.15, 1.0])
        } else {
            Rgba([0.15, 0.30, 0.80, 1.0])
        }
    });
    let mut smart_doc: Document = Document::new(sharp.clone()).unwrap();
    let mut raster_doc: Document = Document::new(sharp.clone()).unwrap();
    smart_doc.edit(Edit::ConvertToSmartObject).unwrap();
    assert!(smart_doc.edit(Edit::ConvertToSmartObject).is_err());
    smart_doc
        .edit(Edit::FreeTransform(
            (0.0, 0.0),
            (0.25, 0.25),
            0.0,
            (0.0, 0.0),
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    smart_doc
        .edit(Edit::FreeTransform(
            (0.0, 0.0),
            (4.0, 4.0),
            0.0,
            (0.0, 0.0),
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    raster_doc
        .edit(Edit::FreeTransform(
            (0.0, 0.0),
            (0.25, 0.25),
            0.0,
            (0.0, 0.0),
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    raster_doc
        .edit(Edit::FreeTransform(
            (0.0, 0.0),
            (4.0, 4.0),
            0.0,
            (0.0, 0.0),
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    let mae: fn(&Rgba32FImage, &Rgba32FImage) -> f64 = |a: &Rgba32FImage, b: &Rgba32FImage| {
        let mut s: f64 = 0.0;
        let mut n: f64 = 0.0;
        for y in 12..52 {
            for x in 12..52 {
                for c in 0..3 {
                    s += f64::from((a.get_pixel(x, y).0[c] - b.get_pixel(x, y).0[c]).abs());
                    n += 1.0;
                }
            }
        }
        s / n
    };
    let smart_err: f64 = mae(smart_doc.active_image(), &sharp);
    let raster_err: f64 = mae(raster_doc.active_image(), &sharp);
    assert!(smart_err < 1.0e-5, "smart_err={smart_err}");
    assert!(
        raster_err > 0.05,
        "raster control should degrade: raster_err={raster_err}"
    );
    let mut doc: Document = Document::new(sharp.clone()).unwrap();
    doc.edit(Edit::ConvertToSmartObject).unwrap();
    let all_kinds: [SmartFilterKind; 8] = [
        SmartFilterKind::GaussianBlur { radius: 4.0 },
        SmartFilterKind::UnsharpMask {
            amount: 1.5,
            radius: 2.0,
            threshold: 0.01,
        },
        SmartFilterKind::HighPass { radius: 3.0 },
        SmartFilterKind::MotionBlur {
            angle_deg: 30.0,
            distance: 8.0,
        },
        SmartFilterKind::RadialBlur {
            center: (0.5, 0.5),
            amount: 25.0,
            zoom: true,
        },
        SmartFilterKind::AddNoise {
            amount: 0.08,
            gaussian: true,
            monochromatic: false,
            seed: 42,
        },
        SmartFilterKind::Median { radius: 1 },
        SmartFilterKind::Emboss {
            angle_deg: 45.0,
            height: 2,
            amount: 1.5,
        },
    ];
    for kind in all_kinds {
        let f: SmartFilter = SmartFilter::enabled(kind);
        doc.edit(Edit::AddSmartFilter(f)).unwrap();
        assert_ne!(doc.active_image().as_raw(), sharp.as_raw());
        doc.edit(Edit::RemoveSmartFilter(0)).unwrap();
        assert_eq!(doc.active_image().as_raw(), sharp.as_raw());
    }
    let spike_img: Rgba32FImage = Rgba32FImage::from_fn(24, 24, |x: u32, y: u32| {
        if x == 12 && y == 12 {
            Rgba([1.0, 1.0, 1.0, 1.0])
        } else {
            Rgba([0.2, 0.2, 0.2, 1.0])
        }
    });
    let mut med_doc: Document = Document::new(spike_img).unwrap();
    med_doc.edit(Edit::ConvertToSmartObject).unwrap();
    med_doc
        .edit(Edit::AddSmartFilter(SmartFilter::enabled(
            SmartFilterKind::Median { radius: 1 },
        )))
        .unwrap();
    assert!((med_doc.active_image().get_pixel(12, 12).0[0] - 0.2).abs() < 1.0e-5);
    doc.edit(Edit::AddSmartFilter(SmartFilter::new(
        SmartFilterKind::GaussianBlur { radius: 5.0 },
        Blend::Normal,
        0.8,
        true,
    )))
    .unwrap();
    let blurred_raw: Vec<f32> = doc.active_image().as_raw().to_vec();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let mut decoded: Document = Document::decode(&encoded).unwrap();
    assert!(decoded.layers()[0].get_smart_object().is_some());
    assert_eq!(decoded.render().as_raw(), doc.render().as_raw());
    decoded
        .edit(Edit::UpdateSmartFilter(
            0,
            SmartFilter::new(
                SmartFilterKind::GaussianBlur { radius: 5.0 },
                Blend::Normal,
                0.8,
                false,
            ),
        ))
        .unwrap();
    assert_eq!(decoded.active_image().as_raw(), sharp.as_raw());
    decoded
        .edit(Edit::UpdateSmartFilter(
            0,
            SmartFilter::new(
                SmartFilterKind::GaussianBlur { radius: 5.0 },
                Blend::Normal,
                0.8,
                true,
            ),
        ))
        .unwrap();
    assert_eq!(decoded.active_image().as_raw(), blurred_raw.as_slice());
    decoded.edit(Edit::RasterizeSmartObject).unwrap();
    assert!(decoded.layers()[0].get_smart_object().is_none());
    assert_eq!(decoded.active_image().as_raw(), blurred_raw.as_slice());
    assert!(decoded.edit(Edit::RemoveSmartFilter(0)).is_err());
}

#[test]
fn smart_object_preserves_geometry_across_crop_canvas_size_resize_rotate_flip_and_filters() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (44..52).contains(&x) && (44..52).contains(&y) {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else if (8..16).contains(&x) && (44..52).contains(&y) {
            Rgba([0.0, 0.0, 1.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 1.0])
        }
    });
    let tiny_blur: SmartFilter =
        SmartFilter::enabled(SmartFilterKind::GaussianBlur { radius: 0.5 });
    let mut crop_doc: Document = Document::new(base.clone()).unwrap();
    crop_doc.edit(Edit::ConvertToSmartObject).unwrap();
    crop_doc.edit(Edit::Crop(32, 32, 32, 32)).unwrap();
    assert!(crop_doc.render().get_pixel(16, 16).0[0] > 0.95);
    crop_doc
        .edit(Edit::AddSmartFilter(tiny_blur.clone()))
        .unwrap();
    assert!(crop_doc.render().get_pixel(16, 16).0[0] > 0.9);
    let mut cs_doc: Document = Document::new(base.clone()).unwrap();
    cs_doc.edit(Edit::ConvertToSmartObject).unwrap();
    cs_doc
        .edit(Edit::CanvasSize(128, 128, CanvasAnchor::Center, [0.0; 4]))
        .unwrap();
    assert!(cs_doc.render().get_pixel(80, 80).0[0] > 0.95);
    cs_doc
        .edit(Edit::AddSmartFilter(tiny_blur.clone()))
        .unwrap();
    assert!(cs_doc.render().get_pixel(80, 80).0[0] > 0.9);
    let mut rs_doc: Document = Document::new(base.clone()).unwrap();
    rs_doc.edit(Edit::ConvertToSmartObject).unwrap();
    rs_doc.edit(Edit::Resize(32, 32)).unwrap();
    assert!(rs_doc.render().get_pixel(24, 24).0[0] > 0.9);
    rs_doc
        .edit(Edit::AddSmartFilter(tiny_blur.clone()))
        .unwrap();
    assert!(rs_doc.render().get_pixel(24, 24).0[0] > 0.85);
    let mut rot_doc: Document = Document::new(base.clone()).unwrap();
    rot_doc.edit(Edit::ConvertToSmartObject).unwrap();
    rot_doc.edit(Edit::Rotate).unwrap();
    assert!(rot_doc.render().get_pixel(15, 48).0[0] > 0.95);
    assert!(rot_doc.render().get_pixel(15, 12).0[2] > 0.95);
    rot_doc
        .edit(Edit::AddSmartFilter(tiny_blur.clone()))
        .unwrap();
    assert!(rot_doc.render().get_pixel(15, 48).0[0] > 0.9);
    assert!(rot_doc.render().get_pixel(15, 12).0[2] > 0.9);
    let mut fx_doc: Document = Document::new(base.clone()).unwrap();
    fx_doc.edit(Edit::ConvertToSmartObject).unwrap();
    fx_doc.edit(Edit::FlipX).unwrap();
    assert!(fx_doc.render().get_pixel(15, 48).0[0] > 0.95);
    assert!(fx_doc.render().get_pixel(51, 48).0[2] > 0.95);
    fx_doc
        .edit(Edit::AddSmartFilter(tiny_blur.clone()))
        .unwrap();
    assert!(fx_doc.render().get_pixel(15, 48).0[0] > 0.9);
    assert!(fx_doc.render().get_pixel(51, 48).0[2] > 0.9);
    let mut fy_doc: Document = Document::new(base.clone()).unwrap();
    fy_doc.edit(Edit::ConvertToSmartObject).unwrap();
    fy_doc.edit(Edit::FlipY).unwrap();
    assert!(fy_doc.render().get_pixel(48, 15).0[0] > 0.95);
    fy_doc
        .edit(Edit::AddSmartFilter(tiny_blur.clone()))
        .unwrap();
    assert!(fy_doc.render().get_pixel(48, 15).0[0] > 0.9);
    let mut mv_doc: Document = Document::new(base).unwrap();
    mv_doc.edit(Edit::ConvertToSmartObject).unwrap();
    mv_doc.edit(Edit::Move(-20, -16)).unwrap();
    assert!(mv_doc.render().get_pixel(28, 32).0[0] > 0.95);
    mv_doc.edit(Edit::AddSmartFilter(tiny_blur)).unwrap();
    assert!(mv_doc.render().get_pixel(28, 32).0[0] > 0.9);
}
