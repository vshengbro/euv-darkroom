use super::*;

#[test]
fn text_layer_renders_wraps_aligns_updates_rasterizes_and_persists_v4() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(240, 120, Rgba([0.0, 0.0, 0.0, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    assert!(doc.edit(Edit::RasterizeTextLayer).is_err());
    let mut data: TextLayerData = TextLayerData::simple(
        "HELLO WORLD".into(),
        (12.0, 12.0),
        24.0,
        [1.0, 0.2, 0.1, 1.0],
    );
    data.set_stroke_color(Some([0.1, 0.9, 0.2, 1.0]));
    data.set_stroke_width(2.0);
    data.set_wrap_width(Some(100.0));
    assert!(data.layout_lines().len() >= 2);
    doc.edit(Edit::AddTextLayer("Title".into(), data.clone()))
        .unwrap();
    assert_eq!(doc.layers()[1].get_text_layer(), Some(&data));
    let img: &Rgba32FImage = doc.active_image();
    let mut fill_pixels: usize = 0;
    let mut stroke_pixels: usize = 0;
    let mut line1_ink: usize = 0;
    let mut line2_ink: usize = 0;
    for y in 0..120 {
        for x in 0..240 {
            let p: [f32; 4] = img.get_pixel(x, y).0;
            if p[3] > 0.3 {
                if p[0] > 0.7 {
                    fill_pixels += 1;
                }
                if p[1] > 0.6 && p[0] < 0.4 {
                    stroke_pixels += 1;
                }
                if y < 38 {
                    line1_ink += 1;
                } else if y > 40 {
                    line2_ink += 1;
                }
            }
        }
    }
    assert!(fill_pixels > 40, "fill_pixels={fill_pixels}");
    assert!(stroke_pixels > 40, "stroke_pixels={stroke_pixels}");
    assert!(line1_ink > 20 && line2_ink > 20);
    let centroid_x: fn(&Rgba32FImage) -> f64 = |im: &Rgba32FImage| -> f64 {
        let mut sx: f64 = 0.0;
        let mut sw: f64 = 0.0;
        for (x, _, p) in im.enumerate_pixels() {
            let a: f64 = f64::from(p.0[3]);
            sx += f64::from(x) * a;
            sw += a;
        }
        sx / sw.max(1.0e-6)
    };
    let mut left_d: TextLayerData =
        TextLayerData::simple("HI".into(), (20.0, 20.0), 20.0, [1.0; 4]);
    left_d.set_wrap_width(Some(180.0));
    left_d.set_align(TextAlign::Left);
    let mut ctr_d: TextLayerData = left_d.clone();
    ctr_d.set_align(TextAlign::Center);
    let mut right_d: TextLayerData = left_d.clone();
    right_d.set_align(TextAlign::Right);
    let lx: f64 = centroid_x(&left_d.rasterize((240, 80)));
    let cx: f64 = centroid_x(&ctr_d.rasterize((240, 80)));
    let rx: f64 = centroid_x(&right_d.rasterize((240, 80)));
    assert!(lx + 40.0 < cx && cx + 40.0 < rx, "lx={lx} cx={cx} rx={rx}");
    let cjk_a: Rgba32FImage =
        TextLayerData::simple("暗".into(), (10.0, 10.0), 28.0, [1.0; 4]).rasterize((64, 64));
    let cjk_b: Rgba32FImage =
        TextLayerData::simple("房".into(), (10.0, 10.0), 28.0, [1.0; 4]).rasterize((64, 64));
    assert!(cjk_a.pixels().any(|p: &Rgba<f32>| p.0[3] > 0.5));
    assert_ne!(cjk_a.as_raw(), cjk_b.as_raw());
    let updated: TextLayerData =
        TextLayerData::simple("NEW".into(), (10.0, 10.0), 24.0, [0.1, 0.3, 1.0, 1.0]);
    doc.edit(Edit::UpdateTextLayer(updated.clone())).unwrap();
    assert_eq!(doc.layers()[1].get_text_layer(), Some(&updated));
    assert!(
        doc.active_image()
            .pixels()
            .any(|p: &Rgba<f32>| p.0[2] > 0.8 && p.0[3] > 0.5)
    );
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.layers()[1].get_text_layer(), Some(&updated));
    assert_eq!(decoded.render().as_raw(), doc.render().as_raw());
    let before_rast: Vec<f32> = doc.active_image().as_raw().to_vec();
    doc.edit(Edit::RasterizeTextLayer).unwrap();
    assert!(doc.layers()[1].get_text_layer().is_none());
    assert_eq!(doc.active_image().as_raw(), before_rast.as_slice());
    assert!(doc.edit(Edit::UpdateTextLayer(updated)).is_err());
    let bad: TextLayerData = TextLayerData::simple("".into(), (0.0, 0.0), 20.0, [1.0; 4]);
    assert!(doc.edit(Edit::AddTextLayer("Bad".into(), bad)).is_err());
}
