use super::*;

#[test]
fn passthrough_group_adjustment_affects_backdrop_while_isolated_group_contains_it() {
    let bg: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.25, 0.25, 0.25, 1.0]));
    let patch: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, _: u32| {
        if x < 4 {
            Rgba([0.2, 0.4, 0.1, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut doc: Document = Document::new(bg).unwrap();
    doc.edit(Edit::Add("Patch".into(), patch)).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Exp+1".into(),
        LayerAdjustment::Exposure {
            exposure: 1.0,
            offset: 0.0,
            gamma: 1.0,
        },
    ))
    .unwrap();
    doc.edit(Edit::CreateGroup("Folder".into(), vec![1, 2], None))
        .unwrap();
    assert_eq!(doc.groups().len(), 1);
    let gid: u32 = doc.groups()[0].get_id();
    assert_eq!(doc.groups()[0].get_blend(), Blend::PassThrough);
    let pt_img: Rgba32FImage = doc.render();
    assert!((pt_img.get_pixel(6, 4).0[0] - 0.5).abs() < 1.0e-4);
    assert!((pt_img.get_pixel(2, 4).0[1] - 0.8).abs() < 1.0e-4);
    let pt_sample: [f32; 4] = doc.sample_composite(6, 4).unwrap();
    assert!((pt_sample[0] - 0.5).abs() < 1.0e-4);
    let mut iso_props: GroupProps = GroupProps::default();
    iso_props.set_blend(Some(Blend::Normal));
    doc.edit(Edit::SetGroupProps(gid, iso_props)).unwrap();
    let iso_img: Rgba32FImage = doc.render();
    assert!((iso_img.get_pixel(6, 4).0[0] - 0.25).abs() < 1.0e-4);
    assert!((iso_img.get_pixel(2, 4).0[1] - 0.8).abs() < 1.0e-4);
    let iso_sample: [f32; 4] = doc.sample_composite(6, 4).unwrap();
    assert!((iso_sample[0] - 0.25).abs() < 1.0e-4);
    let iso_sample_in: [f32; 4] = doc.sample_composite(2, 4).unwrap();
    assert!((iso_sample_in[1] - 0.8).abs() < 1.0e-4);
}

#[test]
fn passthrough_group_opacity_and_mask_crossfade_and_match_render_region() {
    let bg: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.2, 0.2, 0.2, 1.0]));
    let mut doc: Document = Document::new(bg).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Exp+1".into(),
        LayerAdjustment::Exposure {
            exposure: 1.0,
            offset: 0.0,
            gamma: 1.0,
        },
    ))
    .unwrap();
    doc.edit(Edit::CreateGroup("PT".into(), vec![1], None))
        .unwrap();
    let gid: u32 = doc.groups()[0].get_id();
    let mut props: GroupProps = GroupProps::default();
    props.set_opacity(Some(0.5));
    doc.edit(Edit::SetGroupProps(gid, props)).unwrap();
    doc.edit(Edit::Rect(0, 0, 4, 8)).unwrap();
    doc.edit(Edit::GroupMaskAction(gid, GroupMaskOp::RevealSelection))
        .unwrap();
    let full: Rgba32FImage = doc.render();
    assert!((full.get_pixel(2, 4).0[0] - 0.3).abs() < 1.0e-4);
    assert!((full.get_pixel(6, 4).0[0] - 0.2).abs() < 1.0e-4);
    let tile: Rgba32FImage = doc.render_region(1, 2, 6, 4).unwrap();
    for ty in 0..4 {
        for tx in 0..6 {
            let a: [f32; 4] = tile.get_pixel(tx, ty).0;
            let b: [f32; 4] = full.get_pixel(1 + tx, 2 + ty).0;
            for c in 0..4 {
                assert!((a[c] - b[c]).abs() < 1.0e-5);
            }
        }
    }
    let s_in: [f32; 4] = doc.sample_composite(2, 4).unwrap();
    let s_out: [f32; 4] = doc.sample_composite(6, 4).unwrap();
    assert!((s_in[0] - 0.3).abs() < 1.0e-4);
    assert!((s_out[0] - 0.2).abs() < 1.0e-4);
}

#[test]
fn nested_groups_visibility_clipping_ungroup_mask_ops_and_v4_roundtrip() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, _: u32| {
        if x < 4 {
            Rgba([0.1, 0.2, 0.3, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let top: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.9, 0.1, 0.1, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    doc.edit(Edit::CreateGroup("Outer".into(), vec![], None))
        .unwrap();
    let outer_id: u32 = doc.groups()[0].get_id();
    doc.edit(Edit::CreateGroup("Inner".into(), vec![1], Some(outer_id)))
        .unwrap();
    let inner_id: u32 = doc.groups()[1].get_id();
    let mut cycle_props: GroupProps = GroupProps::default();
    cycle_props.set_parent_group_id(Some(Some(inner_id)));
    assert!(
        doc.edit(Edit::SetGroupProps(outer_id, cycle_props))
            .is_err()
    );
    let mut clip_props: GroupProps = GroupProps::default();
    clip_props.set_blend(Some(Blend::Normal));
    clip_props.set_clipped(Some(true));
    doc.edit(Edit::SetGroupProps(outer_id, clip_props)).unwrap();
    let clipped_render: Rgba32FImage = doc.render();
    assert!((clipped_render.get_pixel(2, 4).0[0] - 0.9).abs() < 1.0e-4);
    assert_eq!(clipped_render.get_pixel(6, 4).0[3], 0.0);
    doc.edit(Edit::ToggleGroupExpanded(outer_id)).unwrap();
    assert!(!doc.group(outer_id).unwrap().get_expanded());
    doc.edit(Edit::GroupMaskAction(inner_id, GroupMaskOp::HideAll))
        .unwrap();
    assert!((doc.render().get_pixel(2, 4).0[0] - 0.1).abs() < 1.0e-4);
    doc.edit(Edit::GroupMaskAction(inner_id, GroupMaskOp::Invert))
        .unwrap();
    assert!((doc.render().get_pixel(2, 4).0[0] - 0.9).abs() < 1.0e-4);
    doc.edit(Edit::GroupMaskAction(inner_id, GroupMaskOp::Toggle))
        .unwrap();
    assert!(!doc.group(inner_id).unwrap().get_mask_enabled());
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.groups().len(), 2);
    assert!(decoded.group(outer_id).unwrap().get_clipped());
    assert!(!decoded.group(outer_id).unwrap().get_expanded());
    assert_eq!(
        decoded.group(inner_id).unwrap().get_parent_group_id(),
        Some(outer_id)
    );
    assert_eq!(decoded.render().as_raw(), doc.render().as_raw());
    let mut hide_outer: GroupProps = GroupProps::default();
    hide_outer.set_visible(Some(false));
    doc.edit(Edit::SetGroupProps(outer_id, hide_outer)).unwrap();
    assert!((doc.render().get_pixel(2, 4).0[0] - 0.1).abs() < 1.0e-4);
    doc.edit(Edit::Ungroup(inner_id)).unwrap();
    assert_eq!(doc.groups().len(), 1);
    assert_eq!(doc.layers()[1].get_group_id(), Some(outer_id));
    doc.edit(Edit::Ungroup(outer_id)).unwrap();
    assert!(doc.groups().is_empty());
    assert_eq!(doc.layers()[1].get_group_id(), None);
}
