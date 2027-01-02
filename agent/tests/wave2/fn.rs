use super::*;

fn decode_b64_wave2(input: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        let val: u32 = match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            other => panic!("unexpected base64 byte: {other}"),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn scalar_qa_oracle(
    img_a: &Rgba32FImage,
    img_b: &Rgba32FImage,
) -> (f64, f64, f64, f64, f64, f64, f64) {
    let (w, h): (u32, u32) = img_a.dimensions();
    let count: usize = (w as usize) * (h as usize);
    let mut sq_sum: f64 = 0.0;
    let mut abs_sum: f64 = 0.0;
    let mut max_delta: f64 = 0.0;
    let mut luma_a: Vec<f64> = Vec::with_capacity(count);
    let mut luma_b: Vec<f64> = Vec::with_capacity(count);
    let mut des: Vec<f64> = Vec::with_capacity(count);
    let mut de_sum: f64 = 0.0;
    for y in 0..h {
        for x in 0..w {
            let pa: [f32; 4] = img_a.get_pixel(x, y).0;
            let pb: [f32; 4] = img_b.get_pixel(x, y).0;
            let sa: [f64; 3] = [
                f64::from(ColorMath::linear_to_srgb(pa[0].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pa[1].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pa[2].clamp(0.0, 1.0))),
            ];
            let sb: [f64; 3] = [
                f64::from(ColorMath::linear_to_srgb(pb[0].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pb[1].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pb[2].clamp(0.0, 1.0))),
            ];
            for c in 0..3_usize {
                let d: f64 = (sa[c] - sb[c]).abs();
                sq_sum += d * d;
                abs_sum += d;
                if d > max_delta {
                    max_delta = d;
                }
            }
            luma_a.push(0.2126 * sa[0] + 0.7152 * sa[1] + 0.0722 * sa[2]);
            luma_b.push(0.2126 * sb[0] + 0.7152 * sb[1] + 0.0722 * sb[2]);
            let de: f64 = f64::from(ColorMath::delta_e_2000(
                ColorMath::linear_to_lab([pa[0], pa[1], pa[2]]),
                ColorMath::linear_to_lab([pb[0], pb[1], pb[2]]),
            ));
            de_sum += de;
            des.push(de);
        }
    }
    let mse: f64 = sq_sum / ((count * 3) as f64);
    let mae: f64 = abs_sum / ((count * 3) as f64);
    let psnr: f64 = if mse <= 1.0e-12 {
        999.0
    } else {
        (10.0 * (1.0 / mse).log10()).min(999.0)
    };
    let win: usize = 8.min(w as usize).min(h as usize).max(1);
    let stride: usize = if w <= 64 && h <= 64 { 1 } else { 8 };
    let n: f64 = (win * win) as f64;
    let mut sum_ssim: f64 = 0.0;
    let mut windows: usize = 0;
    let mut wy: usize = 0;
    while wy + win <= h as usize {
        let mut wx: usize = 0;
        while wx + win <= w as usize {
            let mut sa: f64 = 0.0;
            let mut sb: f64 = 0.0;
            let mut sa2: f64 = 0.0;
            let mut sb2: f64 = 0.0;
            let mut sab: f64 = 0.0;
            for dy in 0..win {
                let row: usize = (wy + dy) * (w as usize) + wx;
                for dx in 0..win {
                    let va: f64 = luma_a[row + dx];
                    let vb: f64 = luma_b[row + dx];
                    sa += va;
                    sb += vb;
                    sa2 += va * va;
                    sb2 += vb * vb;
                    sab += va * vb;
                }
            }
            let mu_a: f64 = sa / n;
            let mu_b: f64 = sb / n;
            let var_a: f64 = (sa2 / n - mu_a * mu_a).max(0.0);
            let var_b: f64 = (sb2 / n - mu_b * mu_b).max(0.0);
            let cov: f64 = sab / n - mu_a * mu_b;
            let num: f64 = (2.0 * mu_a * mu_b + 0.0001) * (2.0 * cov + 0.0009);
            let den: f64 = (mu_a * mu_a + mu_b * mu_b + 0.0001) * (var_a + var_b + 0.0009);
            sum_ssim += if den.abs() > 1.0e-12 { num / den } else { 1.0 };
            windows += 1;
            wx += stride;
        }
        wy += stride;
    }
    let ssim: f64 = if windows == 0 {
        1.0
    } else {
        sum_ssim / (windows as f64)
    };
    des.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let de_mean: f64 = de_sum / (count as f64);
    let p95_idx: usize = (((des.len().saturating_sub(1)) as f64) * 0.95).round() as usize;
    let de_p95: f64 = des[p95_idx];
    let de_max: f64 = des[des.len() - 1];
    (psnr, ssim, mae, max_delta, de_mean, de_p95, de_max)
}

fn build_textured_photo(w: u32, h: u32) -> Document {
    let mut base: Rgba32FImage = Rgba32FImage::new(w, h);
    let cx: f32 = (w as f32) * 0.5;
    let cy: f32 = (h as f32) * 0.5;
    let rad: f32 = (w.min(h) as f32) * 0.35;
    for y in 0..h {
        for x in 0..w {
            let dx: f32 = (x as f32) - cx;
            let dy: f32 = (y as f32) - cy;
            let dist: f32 = (dx * dx + dy * dy).sqrt();
            let disk: f32 = if dist < rad {
                0.55 * (1.0 - (dist / rad) * 0.4)
            } else {
                0.08 + 0.04 * ((x as f32) / (w.max(1) as f32))
            };
            let g_val: f32 =
                (disk * 0.9 + 0.03 * ((y as f32) / (h.max(1) as f32))).clamp(0.01, 0.95);
            let b_val: f32 = (disk * 0.7 + 0.05).clamp(0.01, 0.95);
            base.put_pixel(x, y, Rgba([disk.clamp(0.01, 0.95), g_val, b_val, 1.0]));
        }
    }
    let mut doc: Document = Document::new(base).expect("create doc");
    let mut second: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let dx: f32 = (x as f32) - cx;
            let dy: f32 = (y as f32) - cy;
            let dist: f32 = (dx * dx + dy * dy).sqrt();
            let ring: f32 = if (dist - rad * 0.6).abs() < 3.5 {
                0.75
            } else if dist < rad {
                0.35 + 0.15 * ((dx * 0.35).sin() * (dy * 0.35).cos())
            } else {
                0.05
            };
            second.put_pixel(
                x,
                y,
                Rgba([
                    ring.clamp(0.01, 0.95),
                    (ring * 0.95).clamp(0.01, 0.95),
                    (ring * 0.8).clamp(0.01, 0.95),
                    1.0,
                ]),
            );
        }
    }
    doc.edit(Edit::Add("FocusPlane2".to_string(), second))
        .expect("add layer");
    doc
}

#[test]
fn wave2_catalog_search_filters_by_category_keyword_and_schema() {
    let mut engine: AgentEngine = AgentEngine::new();
    let all_resp: AgentResponse = engine.call(AgentRequest::new(
        "catalog.search".to_string(),
        None,
        json!({}),
    ));
    assert!(
        all_resp.get_ok(),
        "all search error: {:?}",
        all_resp.error()
    );
    assert_eq!(all_resp.get_result()["total_catalog"].as_u64(), Some(204));
    assert_eq!(all_resp.get_result()["matched"].as_u64(), Some(204));
    let tools_all: &Vec<Value> = all_resp.get_result()["tools"]
        .as_array()
        .expect("tools array");
    assert_eq!(tools_all.len(), 204);
    assert!(tools_all[0].get("input_schema").is_none());
    let astro_resp: AgentResponse = engine.call(AgentRequest::new(
        "catalog.search".to_string(),
        None,
        json!({"category": "astro"}),
    ));
    assert!(astro_resp.get_ok());
    let astro_tools: &Vec<Value> = astro_resp.get_result()["tools"]
        .as_array()
        .expect("astro tools");
    assert_eq!(astro_tools.len(), 30);
    for item in astro_tools {
        assert_eq!(item["category"].as_str(), Some("astro"));
    }
    let cp_resp: AgentResponse = engine.call(AgentRequest::new(
        "catalog.search".to_string(),
        None,
        json!({"keyword": "checkpoint", "include_schema": true}),
    ));
    assert!(cp_resp.get_ok());
    let cp_tools: &Vec<Value> = cp_resp.get_result()["tools"].as_array().expect("cp tools");
    assert!(cp_tools.len() >= 4);
    assert!(
        cp_tools
            .iter()
            .any(|t: &Value| t["name"].as_str() == Some("checkpoint.save"))
    );
    for item in cp_tools {
        assert!(item.get("input_schema").is_some_and(Value::is_object));
    }
    let lim_resp: AgentResponse = engine.call(AgentRequest::new(
        "catalog.search".to_string(),
        None,
        json!({"category": "session", "keyword": "clone", "limit": 1}),
    ));
    assert!(lim_resp.get_ok());
    let lim_tools: &Vec<Value> = lim_resp.get_result()["tools"]
        .as_array()
        .expect("limited tools");
    assert_eq!(lim_tools.len(), 1);
    assert_eq!(lim_tools[0]["name"].as_str(), Some("session.clone"));
    let empty_resp: AgentResponse = engine.call(AgentRequest::new(
        "catalog.search".to_string(),
        None,
        json!({"keyword": "no_such_tool_match_999"}),
    ));
    assert!(empty_resp.get_ok());
    assert_eq!(empty_resp.get_result()["matched"].as_u64(), Some(0));
}

#[test]
fn wave2_session_clone_duplicates_photo_and_video_independently_with_budgets() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_create: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("src_p".to_string()),
        json!({"width": 16, "height": 12, "fill_rgba": [0.2, 0.3, 0.4, 1.0]}),
    ));
    assert!(r_create.get_ok());
    let r_add: AgentResponse = engine.call(AgentRequest::new(
        "layer.add".to_string(),
        Some("src_p".to_string()),
        json!({"name": "Overlay", "fill_rgba": [0.5, 0.2, 0.1, 0.5]}),
    ));
    assert!(r_add.get_ok());
    let r_cp: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.save".to_string(),
        Some("src_p".to_string()),
        json!({"name": "cp1"}),
    ));
    assert!(r_cp.get_ok());
    let r_clone: AgentResponse = engine.call(AgentRequest::new(
        "session.clone".to_string(),
        Some("src_p".to_string()),
        json!({"target_session_id": "dst_p", "include_checkpoints": true}),
    ));
    assert!(r_clone.get_ok(), "clone failed: {:?}", r_clone.error());
    assert_eq!(r_clone.get_result()["session_id"].as_str(), Some("dst_p"));
    assert_eq!(r_clone.get_result()["checkpoint_count"].as_u64(), Some(1));
    let r_adj: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("dst_p".to_string()),
        json!({"adjustments": {"exposure": 1.5}}),
    ));
    assert!(r_adj.get_ok());
    let r_cmp: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "src_p", "target_session_id": "dst_p"}),
    ));
    assert!(r_cmp.get_ok());
    assert_eq!(r_cmp.get_result()["is_identical"].as_bool(), Some(false));
    let r_vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("src_v".to_string()),
        json!({"width": 32, "height": 24, "fps": 24.0}),
    ));
    assert!(r_vc.get_ok());
    let r_vclip: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("src_v".to_string()),
        json!({"kind": {"SolidColor": {"rgba": [0.2, 0.6, 0.3, 1.0]}}, "start_sec": 0.0, "duration_sec": 2.0}),
    ));
    assert!(r_vclip.get_ok());
    let r_vclone: AgentResponse = engine.call(AgentRequest::new(
        "session.clone".to_string(),
        Some("src_v".to_string()),
        json!({"target_session_id": "dst_v"}),
    ));
    assert!(
        r_vclone.get_ok(),
        "video clone failed: {:?}",
        r_vclone.error()
    );
    assert_eq!(r_vclone.get_result()["kind"].as_str(), Some("video"));
    let r_vadd2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("dst_v".to_string()),
        json!({"kind": {"SolidColor": {"rgba": [0.8, 0.1, 0.1, 1.0]}}, "start_sec": 2.0, "duration_sec": 1.0}),
    ));
    assert!(r_vadd2.get_ok());
    let src_v_sum: AgentResponse = engine.call(AgentRequest::new(
        "inspect.summary".to_string(),
        Some("src_v".to_string()),
        json!({}),
    ));
    let dst_v_sum: AgentResponse = engine.call(AgentRequest::new(
        "inspect.summary".to_string(),
        Some("dst_v".to_string()),
        json!({}),
    ));
    assert_eq!(src_v_sum.get_result()["duration_sec"].as_f64(), Some(2.0));
    assert_eq!(dst_v_sum.get_result()["duration_sec"].as_f64(), Some(3.0));
    let mut strict_sb: AgentSandboxConfig = AgentSandboxConfig::default();
    strict_sb.set_max_sessions(1);
    let mut bounded: AgentEngine = AgentEngine::with_sandbox(strict_sb);
    let r_b1: AgentResponse = bounded.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("only1".to_string()),
        json!({"width": 8, "height": 8}),
    ));
    assert!(r_b1.get_ok());
    let r_bclone: AgentResponse = bounded.call(AgentRequest::new(
        "session.clone".to_string(),
        Some("only1".to_string()),
        json!({"target_session_id": "overflow"}),
    ));
    assert!(!r_bclone.get_ok());
    let mut mem_sb: AgentSandboxConfig = AgentSandboxConfig::default();
    mem_sb.set_max_memory_bytes(2048);
    let mut mem_eng: AgentEngine = AgentEngine::with_sandbox(mem_sb);
    let r_m1: AgentResponse = mem_eng.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("m1".to_string()),
        json!({"width": 10, "height": 10}),
    ));
    assert!(r_m1.get_ok());
    let r_mclone: AgentResponse = mem_eng.call(AgentRequest::new(
        "session.clone".to_string(),
        Some("m1".to_string()),
        json!({"target_session_id": "m2"}),
    ));
    assert!(!r_mclone.get_ok());
}

#[test]
fn wave2_session_diff_summary_reports_photo_and_video_structural_diffs() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_p1: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("pa".to_string()),
        json!({"width": 16, "height": 12, "fill_rgba": [0.3, 0.3, 0.3, 1.0]}),
    ));
    assert!(r_p1.get_ok());
    let r_cl: AgentResponse = engine.call(AgentRequest::new(
        "session.clone".to_string(),
        Some("pa".to_string()),
        json!({"target_session_id": "pb"}),
    ));
    assert!(r_cl.get_ok());
    let r_same: AgentResponse = engine.call(AgentRequest::new(
        "session.diff_summary".to_string(),
        None,
        json!({"source_session_id": "pa", "target_session_id": "pb"}),
    ));
    assert!(r_same.get_ok(), "diff failed: {:?}", r_same.error());
    assert_eq!(r_same.get_result()["has_changes"].as_bool(), Some(false));
    assert_eq!(r_same.get_result()["pixels_changed"].as_bool(), Some(false));
    let r_cp: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.save".to_string(),
        Some("pb".to_string()),
        json!({"name": "before"}),
    ));
    assert!(r_cp.get_ok());
    let r_props: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_props".to_string(),
        Some("pb".to_string()),
        json!({"name": "RenamedBase", "opacity": 0.6}),
    ));
    assert!(r_props.get_ok());
    let r_adj: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("pb".to_string()),
        json!({"adjustments": {"exposure": 0.8}}),
    ));
    assert!(r_adj.get_ok());
    let r_add: AgentResponse = engine.call(AgentRequest::new(
        "layer.add".to_string(),
        Some("pb".to_string()),
        json!({"name": "TopLayer", "fill_rgba": [0.1, 0.5, 0.8, 1.0]}),
    ));
    assert!(r_add.get_ok());
    let r_diff: AgentResponse = engine.call(AgentRequest::new(
        "session.diff_summary".to_string(),
        None,
        json!({"source_session_id": "pb", "source_checkpoint": "before", "target_session_id": "pb"}),
    ));
    assert!(r_diff.get_ok());
    assert_eq!(r_diff.get_result()["has_changes"].as_bool(), Some(true));
    assert_eq!(r_diff.get_result()["pixels_changed"].as_bool(), Some(true));
    assert_eq!(
        r_diff.get_result()["added_layers"].as_array().map(Vec::len),
        Some(1)
    );
    let mods: &Vec<Value> = r_diff.get_result()["modified_layers"]
        .as_array()
        .expect("modified_layers");
    assert_eq!(mods.len(), 1);
    let fields: Vec<&str> = mods[0]["changed_fields"]
        .as_array()
        .expect("changed_fields")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(fields.contains(&"name"));
    assert!(fields.contains(&"opacity"));
    assert!(fields.contains(&"pixels"));
    let r_va: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("va".to_string()),
        json!({"width": 32, "height": 24, "fps": 24.0}),
    ));
    assert!(r_va.get_ok());
    let r_c1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("va".to_string()),
        json!({"name": "Intro", "kind": {"SolidColor": {"rgba": [0.2, 0.4, 0.6, 1.0]}}, "start_sec": 0.0, "duration_sec": 1.0}),
    ));
    assert!(r_c1.get_ok());
    let clip1_id: u64 = r_c1.get_result()["clip_id"].as_u64().expect("clip1 id");
    let r_vcl: AgentResponse = engine.call(AgentRequest::new(
        "session.clone".to_string(),
        Some("va".to_string()),
        json!({"target_session_id": "vb"}),
    ));
    assert!(r_vcl.get_ok());
    let r_c2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vb".to_string()),
        json!({"name": "Outro", "kind": {"SolidColor": {"rgba": [0.8, 0.2, 0.2, 1.0]}}, "start_sec": 1.0, "duration_sec": 1.5}),
    ));
    assert!(r_c2.get_ok());
    let r_gr: AgentResponse = engine.call(AgentRequest::new(
        "video.set_clip_grade".to_string(),
        Some("vb".to_string()),
        json!({"clip_id": clip1_id, "grade": {"adjustments": {"exposure": 0.5}}}),
    ));
    assert!(r_gr.get_ok());
    let r_vdiff: AgentResponse = engine.call(AgentRequest::new(
        "session.diff_summary".to_string(),
        None,
        json!({"source_session_id": "va", "target_session_id": "vb"}),
    ));
    assert!(r_vdiff.get_ok(), "video diff failed: {:?}", r_vdiff.error());
    assert_eq!(r_vdiff.get_result()["kind"].as_str(), Some("video"));
    assert_eq!(r_vdiff.get_result()["has_changes"].as_bool(), Some(true));
    assert_eq!(
        r_vdiff.get_result()["added_clips"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(
        r_vdiff.get_result()["modified_clips"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    let r_mismatch: AgentResponse = engine.call(AgentRequest::new(
        "session.diff_summary".to_string(),
        None,
        json!({"source_session_id": "pa", "target_session_id": "va"}),
    ));
    assert!(!r_mismatch.get_ok());
}

#[test]
fn wave2_pipeline_benchmark_measures_steps_and_restores_state() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_p: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("bench".to_string()),
        json!({"width": 32, "height": 24, "fill_rgba": [0.25, 0.35, 0.45, 1.0]}),
    ));
    assert!(r_p.get_ok());
    let r_cp: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.save".to_string(),
        Some("bench".to_string()),
        json!({"name": "base"}),
    ));
    assert!(r_cp.get_ok());
    let steps: Value = json!([
        {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.6}}},
        {"tool": "develop.sharpen", "args": {"mode": "unsharp", "radius": 1.0, "amount": 0.5}}
    ]);
    let r_bench: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.benchmark".to_string(),
        Some("bench".to_string()),
        json!({"steps": steps, "iterations": 3, "restore_after": true}),
    ));
    assert!(r_bench.get_ok(), "benchmark failed: {:?}", r_bench.error());
    assert_eq!(r_bench.get_result()["iterations"].as_u64(), Some(3));
    assert_eq!(r_bench.get_result()["restore_after"].as_bool(), Some(true));
    let total_ms: f64 = r_bench.get_result()["total_ms"].as_f64().expect("total_ms");
    let cum_ms: f64 = r_bench.get_result()["cumulative_ms"]
        .as_f64()
        .expect("cumulative_ms");
    assert!(total_ms >= 0.0 && cum_ms >= total_ms * 0.99);
    let step_rows: &Vec<Value> = r_bench.get_result()["steps"].as_array().expect("step rows");
    assert_eq!(step_rows.len(), 2);
    for row in step_rows {
        let dur: f64 = row["duration_ms"].as_f64().expect("duration_ms");
        let min_v: f64 = row["min_ms"].as_f64().expect("min_ms");
        let max_v: f64 = row["max_ms"].as_f64().expect("max_ms");
        assert!(dur >= 0.0 && min_v <= dur + 1.0e-9 && dur <= max_v + 1.0e-9);
        assert_eq!(row["ok"].as_bool(), Some(true));
    }
    let r_same: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "bench", "source_checkpoint": "base", "target_session_id": "bench"}),
    ));
    assert!(r_same.get_ok());
    assert_eq!(r_same.get_result()["is_identical"].as_bool(), Some(true));
    let r_keep: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.benchmark".to_string(),
        Some("bench".to_string()),
        json!({"steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 1.0}}}], "iterations": 1, "restore_after": false}),
    ));
    assert!(r_keep.get_ok());
    let r_changed: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "bench", "source_checkpoint": "base", "target_session_id": "bench"}),
    ));
    assert!(r_changed.get_ok());
    assert_eq!(
        r_changed.get_result()["is_identical"].as_bool(),
        Some(false)
    );
    let r_fail: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.benchmark".to_string(),
        Some("bench".to_string()),
        json!({"steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.2}}}, {"tool": "layer.select", "args": {"index": 99}}]}),
    ));
    assert!(!r_fail.get_ok());
    assert_eq!(r_fail.get_result()["failed_step"].as_u64(), Some(1));
    assert_eq!(r_fail.get_result()["rolled_back"].as_bool(), Some(true));
}

#[test]
fn wave2_plan_recipe_covers_all_12_commercial_recipes_deterministically() {
    let mut engine: AgentEngine = AgentEngine::new();
    engine.attach_photo("photo_master".to_string(), build_textured_photo(72, 64));
    let photo_goals: [&str; 10] = [
        "portrait_studio",
        "raw_landscape_hdr",
        "astro_narrowband",
        "astro_planetary",
        "product_white_bg",
        "batch_web_export",
        "low_light_denoise",
        "print_soft_proof",
        "focus_macro_stack",
        "social_thumbnails",
    ];
    for goal in photo_goals {
        let p1: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("photo_master".to_string()),
            json!({"goal": goal, "intensity": 0.9}),
        ));
        assert!(
            p1.get_ok(),
            "plan_recipe failed for {goal}: {:?}",
            p1.error()
        );
        let p2: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("photo_master".to_string()),
            json!({"goal": goal, "intensity": 0.9}),
        ));
        assert!(p2.get_ok());
        assert_eq!(p1.get_result()["steps"], p2.get_result()["steps"]);
        assert_eq!(p1.get_result()["validated"].as_bool(), Some(true));
        let steps: Value = p1.get_result()["steps"].clone();
        assert!(!steps.as_array().expect("steps array").is_empty());
        let clone_sid: String = format!("run_{goal}");
        let r_cl: AgentResponse = engine.call(AgentRequest::new(
            "session.clone".to_string(),
            Some("photo_master".to_string()),
            json!({"target_session_id": clone_sid}),
        ));
        assert!(r_cl.get_ok());
        let r_exec: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some(clone_sid.clone()),
            json!({"steps": steps}),
        ));
        assert!(
            r_exec.get_ok(),
            "planned steps failed execution for {goal}: {:?}",
            r_exec.error()
        );
    }
    let r_vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vid_master".to_string()),
        json!({"width": 48, "height": 36, "fps": 24.0}),
    ));
    assert!(r_vc.get_ok());
    let r_vclip: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid_master".to_string()),
        json!({"kind": {"SolidColor": {"rgba": [0.3, 0.4, 0.5, 1.0]}}, "start_sec": 0.0, "duration_sec": 2.0}),
    ));
    assert!(r_vclip.get_ok());
    for vgoal in ["video_cinema_grade", "video_shorts_9x16"] {
        let vp1: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("vid_master".to_string()),
            json!({"goal": vgoal, "intensity": 1.0}),
        ));
        assert!(
            vp1.get_ok(),
            "video plan failed for {vgoal}: {:?}",
            vp1.error()
        );
        let vp2: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("vid_master".to_string()),
            json!({"goal": vgoal, "intensity": 1.0}),
        ));
        assert_eq!(vp1.get_result()["steps"], vp2.get_result()["steps"]);
        assert_eq!(vp1.get_result()["validated"].as_bool(), Some(true));
        let vsteps: Value = vp1.get_result()["steps"].clone();
        let vclone: String = format!("run_{vgoal}");
        let r_vcl: AgentResponse = engine.call(AgentRequest::new(
            "session.clone".to_string(),
            Some("vid_master".to_string()),
            json!({"target_session_id": vclone}),
        ));
        assert!(r_vcl.get_ok());
        let r_vexec: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some(vclone),
            json!({"steps": vsteps}),
        ));
        assert!(
            r_vexec.get_ok(),
            "video planned steps failed for {vgoal}: {:?}",
            r_vexec.error()
        );
    }
    let dir: TempDir = tempdir().expect("tempdir");
    let in_png: String = dir.path().join("item1.png").to_string_lossy().to_string();
    let out_dir: String = dir.path().join("web_out").to_string_lossy().to_string();
    let r_exp: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("photo_master".to_string()),
        json!({"path": in_png}),
    ));
    assert!(r_exp.get_ok());
    let r_bp: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("photo_master".to_string()),
        json!({"goal": "batch_web_export", "inputs": [in_png], "output_dir": out_dir}),
    ));
    assert!(
        r_bp.get_ok(),
        "batch_web_export plan failed: {:?}",
        r_bp.error()
    );
    let r_bexec: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({"steps": r_bp.get_result()["steps"]}),
    ));
    assert!(
        r_bexec.get_ok(),
        "batch_web_export exec failed: {:?}",
        r_bexec.error()
    );
}

#[test]
fn wave2_compare_snapshots_matches_independent_scalar_oracle_across_sizes() {
    let mut engine: AgentEngine = AgentEngine::new();
    let img_1a: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.2, 0.4, 0.6, 1.0]));
    let img_1b: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.3, 0.35, 0.55, 1.0]));
    engine.attach_photo(
        "one_a".to_string(),
        Document::new(img_1a.clone()).expect("1a"),
    );
    engine.attach_photo(
        "one_b".to_string(),
        Document::new(img_1b.clone()).expect("1b"),
    );
    let (e_psnr, e_ssim, e_mae, e_max, e_dem, e_p95, e_demax): (f64, f64, f64, f64, f64, f64, f64) =
        scalar_qa_oracle(&img_1a, &img_1b);
    let r_1: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "one_a", "target_session_id": "one_b"}),
    ));
    assert!(r_1.get_ok());
    assert!((r_1.get_result()["psnr_db"].as_f64().expect("psnr") - e_psnr).abs() < 0.02);
    assert!((r_1.get_result()["ssim"].as_f64().expect("ssim") - e_ssim).abs() < 1.0e-4);
    assert!((r_1.get_result()["mae"].as_f64().expect("mae") - e_mae).abs() < 1.0e-4);
    assert!((r_1.get_result()["max_delta"].as_f64().expect("max") - e_max).abs() < 1.0e-4);
    assert!((r_1.get_result()["ciede2000_mean"].as_f64().expect("dem") - e_dem).abs() < 0.05);
    assert!((r_1.get_result()["ciede2000_p95"].as_f64().expect("p95") - e_p95).abs() < 0.05);
    assert!((r_1.get_result()["ciede2000_max"].as_f64().expect("demax") - e_demax).abs() < 0.05);
    let (lw, lh): (u32, u32) = (300, 260);
    let mut big_a: Rgba32FImage = Rgba32FImage::new(lw, lh);
    let mut big_b: Rgba32FImage = Rgba32FImage::new(lw, lh);
    for y in 0..lh {
        for x in 0..lw {
            let u: f32 = (x as f32) / (lw as f32);
            let v: f32 = (y as f32) / (lh as f32);
            let pa: [f32; 4] = [0.1 + 0.6 * u, 0.15 + 0.5 * v, 0.2 + 0.4 * (1.0 - u), 1.0];
            let pb: [f32; 4] = if x < 30 && y < 130 {
                [(pa[0] + 0.22).min(1.0), (pa[1] - 0.12).max(0.0), pa[2], 1.0]
            } else {
                [
                    (pa[0] + 0.025).min(1.0),
                    (pa[1] + 0.015).min(1.0),
                    pa[2],
                    1.0,
                ]
            };
            big_a.put_pixel(x, y, Rgba(pa));
            big_b.put_pixel(x, y, Rgba(pb));
        }
    }
    engine.attach_photo(
        "big_a".to_string(),
        Document::new(big_a.clone()).expect("ba"),
    );
    engine.attach_photo(
        "big_b".to_string(),
        Document::new(big_b.clone()).expect("bb"),
    );
    let (o_psnr, o_ssim, o_mae, o_max, o_dem, o_p95, o_demax): (f64, f64, f64, f64, f64, f64, f64) =
        scalar_qa_oracle(&big_a, &big_b);
    let r_big: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "big_a", "target_session_id": "big_b"}),
    ));
    assert!(r_big.get_ok());
    let g_psnr: f64 = r_big.get_result()["psnr_db"].as_f64().expect("psnr");
    let g_ssim: f64 = r_big.get_result()["ssim"].as_f64().expect("ssim");
    let g_mae: f64 = r_big.get_result()["mae"].as_f64().expect("mae");
    let g_max: f64 = r_big.get_result()["max_delta"].as_f64().expect("max");
    let g_dem: f64 = r_big.get_result()["ciede2000_mean"].as_f64().expect("dem");
    let g_p95: f64 = r_big.get_result()["ciede2000_p95"].as_f64().expect("p95");
    let g_demax: f64 = r_big.get_result()["ciede2000_max"].as_f64().expect("demax");
    assert!((g_psnr - o_psnr).abs() < 0.05, "psnr {g_psnr} vs {o_psnr}");
    assert!((g_ssim - o_ssim).abs() < 0.01, "ssim {g_ssim} vs {o_ssim}");
    assert!((g_mae - o_mae).abs() < 2.0e-4, "mae {g_mae} vs {o_mae}");
    assert!((g_max - o_max).abs() < 2.0e-4, "max {g_max} vs {o_max}");
    assert!((g_dem - o_dem).abs() < 0.05, "de_mean {g_dem} vs {o_dem}");
    assert!((g_p95 - o_p95).abs() < 0.15, "de_p95 {g_p95} vs {o_p95}");
    assert!(
        (g_demax - o_demax).abs() < 0.05,
        "de_max {g_demax} vs {o_demax}"
    );
    let hidden_a: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.9, 0.2, 0.7, 0.0]));
    let hidden_b: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.0, 0.0, 0.0, 0.0]));
    engine.attach_photo("hid_a".to_string(), Document::new(hidden_a).expect("ha"));
    engine.attach_photo("hid_b".to_string(), Document::new(hidden_b).expect("hb"));
    let r_hid_cmp: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "hid_a", "target_session_id": "hid_b", "include_alpha": true}),
    ));
    assert!(r_hid_cmp.get_ok());
    assert_eq!(r_hid_cmp.get_result()["is_identical"].as_bool(), Some(true));
    let r_hid_prev: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("hid_a".to_string()),
        json!({"max_dim": 16, "format": "png"}),
    ));
    assert!(r_hid_prev.get_ok());
    let hbytes: Vec<u8> = decode_b64_wave2(
        r_hid_prev.get_result()["data_base64"]
            .as_str()
            .expect("hid b64"),
    );
    let hdec: DynamicImage = load_from_memory(&hbytes).expect("decode hid png");
    assert_eq!(hdec.to_rgba8().get_pixel(8, 8).0, [0, 0, 0, 0]);
}

#[test]
fn wave2_preview_decoding_and_scopes_cache_invalidation() {
    let mut engine: AgentEngine = AgentEngine::new();
    let lin_rgb: [f32; 4] = [0.214, 0.522, 0.082, 1.0];
    let r_p: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("prev".to_string()),
        json!({"width": 64, "height": 32, "fill_rgba": lin_rgb}),
    ));
    assert!(r_p.get_ok());
    let r_png: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("prev".to_string()),
        json!({"max_dim": 32, "format": "png", "include_scopes_overlay": false}),
    ));
    assert!(r_png.get_ok());
    assert_eq!(r_png.get_result()["width"].as_u64(), Some(32));
    assert_eq!(r_png.get_result()["height"].as_u64(), Some(16));
    let png_bytes: Vec<u8> =
        decode_b64_wave2(r_png.get_result()["data_base64"].as_str().expect("png b64"));
    let dec_png: DynamicImage = load_from_memory(&png_bytes).expect("decode preview png");
    assert_eq!(dec_png.dimensions(), (32, 16));
    let px: [u8; 4] = dec_png.to_rgba8().get_pixel(16, 8).0;
    let exp_r: i32 = (ColorMath::linear_to_srgb(lin_rgb[0]) * 255.0).round() as i32;
    let exp_g: i32 = (ColorMath::linear_to_srgb(lin_rgb[1]) * 255.0).round() as i32;
    let exp_b: i32 = (ColorMath::linear_to_srgb(lin_rgb[2]) * 255.0).round() as i32;
    assert!((i32::from(px[0]) - exp_r).abs() <= 1);
    assert!((i32::from(px[1]) - exp_g).abs() <= 1);
    assert!((i32::from(px[2]) - exp_b).abs() <= 1);
    let r_jpg: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("prev".to_string()),
        json!({"max_dim": 32, "format": "jpeg", "jpeg_quality": 92, "include_scopes_overlay": true}),
    ));
    assert!(r_jpg.get_ok());
    let jpg_bytes: Vec<u8> =
        decode_b64_wave2(r_jpg.get_result()["data_base64"].as_str().expect("jpg b64"));
    let dec_jpg: DynamicImage = load_from_memory(&jpg_bytes).expect("decode preview jpg");
    assert_eq!(dec_jpg.dimensions().0, 32);
    assert!(dec_jpg.dimensions().1 > 16);
    let sc1: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("prev".to_string()),
        json!({}),
    ));
    let sc2: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("prev".to_string()),
        json!({}),
    ));
    assert!(sc1.get_ok() && sc2.get_ok());
    assert_eq!(sc1.get_result(), sc2.get_result());
    let p50_before: f64 = sc1.get_result()["percentiles_luma"][3]
        .as_f64()
        .expect("p50 before");
    let r_cp: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.save".to_string(),
        Some("prev".to_string()),
        json!({"name": "dark"}),
    ));
    assert!(r_cp.get_ok());
    let r_bright: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("prev".to_string()),
        json!({"adjustments": {"exposure": 1.8}}),
    ));
    assert!(r_bright.get_ok());
    let sc_bright: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("prev".to_string()),
        json!({}),
    ));
    assert!(sc_bright.get_ok());
    let p50_bright: f64 = sc_bright.get_result()["percentiles_luma"][3]
        .as_f64()
        .expect("p50 bright");
    assert!(p50_bright > p50_before + 0.1);
    let r_undo: AgentResponse = engine.call(AgentRequest::new(
        "session.undo".to_string(),
        Some("prev".to_string()),
        json!({}),
    ));
    assert!(r_undo.get_ok());
    let sc_undone: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("prev".to_string()),
        json!({}),
    ));
    let p50_undone: f64 = sc_undone.get_result()["percentiles_luma"][3]
        .as_f64()
        .expect("p50 undone");
    assert!((p50_undone - p50_before).abs() < 1.0e-5);
    let r_bright2: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("prev".to_string()),
        json!({"adjustments": {"exposure": 1.8}}),
    ));
    assert!(r_bright2.get_ok());
    let r_rest: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.restore".to_string(),
        Some("prev".to_string()),
        json!({"name": "dark"}),
    ));
    assert!(r_rest.get_ok());
    let sc_rest: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("prev".to_string()),
        json!({}),
    ));
    let p50_rest: f64 = sc_rest.get_result()["percentiles_luma"][3]
        .as_f64()
        .expect("p50 rest");
    assert!((p50_rest - p50_before).abs() < 1.0e-5);
    let r_vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vsc".to_string()),
        json!({"width": 16, "height": 12, "fps": 24.0}),
    ));
    assert!(r_vc.get_ok());
    let r_vc1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vsc".to_string()),
        json!({"kind": {"SolidColor": {"rgba": [0.05, 0.05, 0.05, 1.0]}}, "start_sec": 0.0, "duration_sec": 1.0}),
    ));
    assert!(r_vc1.get_ok());
    let r_vc2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vsc".to_string()),
        json!({"kind": {"SolidColor": {"rgba": [0.85, 0.85, 0.85, 1.0]}}, "start_sec": 1.0, "duration_sec": 1.0}),
    ));
    assert!(r_vc2.get_ok());
    let vsc_t0: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("vsc".to_string()),
        json!({"time_sec": 0.25}),
    ));
    let vsc_t1: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("vsc".to_string()),
        json!({"time_sec": 1.25}),
    ));
    let vl0: f64 = vsc_t0.get_result()["percentiles_luma"][3]
        .as_f64()
        .expect("vl0");
    let vl1: f64 = vsc_t1.get_result()["percentiles_luma"][3]
        .as_f64()
        .expect("vl1");
    assert!(vl1 > vl0 + 0.4);
}

#[test]
fn wave2_r60_hardening_fuzz_malformed_recursion_budgets_and_tiny_edges() {
    let mut engine: AgentEngine = AgentEngine::new();
    let bad_rpc_lines: [&str; 6] = [
        "{not valid json",
        "",
        "12345",
        "[]",
        "null",
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"develop.adjust","arguments":{"adjustments":{"exposure":1e309}}}}"#,
    ];
    for line in bad_rpc_lines {
        let reply: Option<String> = McpServer::handle_line(&mut engine, line);
        let text: String = reply.unwrap_or_else(|| panic!("expected rpc error for {line}"));
        let parsed: Value = from_str(&text).expect("valid rpc error json");
        assert!(parsed.get("error").is_some(), "expected error for {line}");
    }
    let bad_dispatch_jsons: [&str; 4] = [
        "not json",
        "{}",
        r#"{"tool":"develop.adjust","args":{"adjustments":{"exposure":1e309}}}"#,
        r#"{"tool":"session.create_photo","args":{"width":-5,"height":10}}"#,
    ];
    for payload in bad_dispatch_jsons {
        let out: String = engine.dispatch_json(payload);
        let parsed: Value = from_str(&out).expect("valid response json");
        assert_eq!(parsed["ok"].as_bool(), Some(false));
    }
    let mut nested_val: Value = json!(1);
    for _ in 0..48_usize {
        nested_val = json!({"a": nested_val});
    }
    let deep_resp: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        None,
        json!({"adjustments": nested_val}),
    ));
    assert!(!deep_resp.get_ok());
    let mut nested_pipe: Value = json!({"tool": "system.capabilities", "args": {}});
    for _ in 0..12_usize {
        nested_pipe = json!({"tool": "pipeline.run", "args": {"steps": [nested_pipe]}});
    }
    let r_rec_live: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({"steps": [nested_pipe.clone()]}),
    ));
    assert!(!r_rec_live.get_ok());
    assert!(
        r_rec_live
            .error()
            .is_some_and(|e: &str| e.to_ascii_lowercase().contains("depth")),
        "expected depth error, got: {:?}",
        r_rec_live.error()
    );
    let r_rec_dry: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({"dry_run": true, "steps": [nested_pipe]}),
    ));
    assert!(!r_rec_dry.get_ok());
    let r_psave: AgentResponse = engine.call(AgentRequest::new(
        "preset.save".to_string(),
        None,
        json!({"name": "self_loop", "steps": [{"tool": "preset.apply", "args": {"name": "self_loop"}}]}),
    ));
    assert!(r_psave.get_ok());
    let r_pcycle: AgentResponse = engine.call(AgentRequest::new(
        "preset.apply".to_string(),
        None,
        json!({"name": "self_loop"}),
    ));
    assert!(!r_pcycle.get_ok());
    assert!(
        r_pcycle
            .error()
            .is_some_and(|e: &str| e.to_ascii_lowercase().contains("depth")),
        "expected depth error on preset cycle, got: {:?}",
        r_pcycle.error()
    );
    let r_huge: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("huge".to_string()),
        json!({"width": u32::MAX, "height": u32::MAX}),
    ));
    assert!(!r_huge.get_ok());
    let r_tiny: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("tiny".to_string()),
        json!({"width": 1, "height": 1, "fill_rgba": [0.4, 0.5, 0.6, 1.0]}),
    ));
    assert!(r_tiny.get_ok());
    let r_huge_resize: AgentResponse = engine.call(AgentRequest::new(
        "transform.resize".to_string(),
        Some("tiny".to_string()),
        json!({"width": 100000, "height": 100000}),
    ));
    assert!(!r_huge_resize.get_ok());
    let r_tprev_png: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("tiny".to_string()),
        json!({"max_dim": 64, "format": "png", "include_scopes_overlay": true}),
    ));
    assert!(r_tprev_png.get_ok());
    let tpng: Vec<u8> = decode_b64_wave2(
        r_tprev_png.get_result()["data_base64"]
            .as_str()
            .expect("tpng b64"),
    );
    assert!(load_from_memory(&tpng).is_ok());
    let r_tprev_jpg: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("tiny".to_string()),
        json!({"max_dim": 64, "format": "jpeg", "include_scopes_overlay": false}),
    ));
    assert!(r_tprev_jpg.get_ok());
    let tjpg: Vec<u8> = decode_b64_wave2(
        r_tprev_jpg.get_result()["data_base64"]
            .as_str()
            .expect("tjpg b64"),
    );
    assert!(load_from_memory(&tjpg).is_ok());
    let r_tscopes: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("tiny".to_string()),
        json!({}),
    ));
    assert!(r_tscopes.get_ok());
    let r_tcmp: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "tiny", "target_session_id": "tiny"}),
    ));
    assert!(r_tcmp.get_ok());
    assert_eq!(r_tcmp.get_result()["is_identical"].as_bool(), Some(true));
    assert_eq!(r_tcmp.get_result()["ssim"].as_f64(), Some(1.0));
    let preview_uri: String = ["darkroom:", "", "session", "tiny", "preview.png"].join("/");
    let scopes_uri: String = ["darkroom:", "", "session", "tiny", "scopes.png"].join("/");
    for uri in [preview_uri, scopes_uri] {
        let req: String = json!({
            "jsonrpc": "2.0",
            "id": 99,
            "method": "resources/read",
            "params": {"uri": uri}
        })
        .to_string();
        let line: String = McpServer::handle_line(&mut engine, &req).expect("resource reply");
        let parsed: Value = from_str(&line).expect("valid resource json");
        let blob: &str = parsed["result"]["contents"][0]["blob"]
            .as_str()
            .expect("png blob");
        let raw: Vec<u8> = decode_b64_wave2(blob);
        assert!(load_from_memory(&raw).is_ok());
    }
}

#[test]
fn wave2_4k_compare_preview_and_scopes_cache_correctness_and_metrics() {
    let (w, h): (u32, u32) = (3840, 2160);
    let mut raw_a: Vec<f32> = vec![0.0_f32; (w as usize) * (h as usize) * 4];
    let mut raw_b: Vec<f32> = vec![0.0_f32; (w as usize) * (h as usize) * 4];
    for y in 0..(h as usize) {
        let vf: f32 = (y as f32) / (h as f32);
        let row: usize = y * (w as usize) * 4;
        for x in 0..(w as usize) {
            let uf: f32 = (x as f32) / (w as f32);
            let i: usize = row + x * 4;
            let r: f32 = 0.1 + 0.55 * uf;
            let g: f32 = 0.15 + 0.45 * vf;
            let b: f32 = 0.2 + 0.35 * (1.0 - uf);
            raw_a[i] = r;
            raw_a[i + 1] = g;
            raw_a[i + 2] = b;
            raw_a[i + 3] = 1.0;
            raw_b[i] = r + 0.03;
            raw_b[i + 1] = g + 0.015;
            raw_b[i + 2] = b;
            raw_b[i + 3] = 1.0;
        }
    }
    let img_a: Rgba32FImage = Rgba32FImage::from_raw(w, h, raw_a).expect("4k a");
    let img_b: Rgba32FImage = Rgba32FImage::from_raw(w, h, raw_b).expect("4k b");
    let mut engine: AgentEngine = AgentEngine::new();
    engine.attach_photo("k4_a".to_string(), Document::new(img_a).expect("doc a"));
    engine.attach_photo("k4_b".to_string(), Document::new(img_b).expect("doc b"));
    let warm: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "k4_a", "target_session_id": "k4_b"}),
    ));
    assert!(warm.get_ok());
    let t_cmp_diff: Instant = Instant::now();
    let r_cmp_diff: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "k4_a", "target_session_id": "k4_b"}),
    ));
    let cmp_diff_ms: f64 = t_cmp_diff.elapsed().as_secs_f64() * 1000.0;
    assert!(r_cmp_diff.get_ok());
    assert_eq!(
        r_cmp_diff.get_result()["is_identical"].as_bool(),
        Some(false)
    );
    let ssim: f64 = r_cmp_diff.get_result()["ssim"].as_f64().expect("4k ssim");
    assert!(ssim > 0.9 && ssim < 1.0);
    let t_cmp_same: Instant = Instant::now();
    let r_cmp_same: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "k4_a", "target_session_id": "k4_a"}),
    ));
    let cmp_same_ms: f64 = t_cmp_same.elapsed().as_secs_f64() * 1000.0;
    assert!(r_cmp_same.get_ok());
    assert_eq!(
        r_cmp_same.get_result()["is_identical"].as_bool(),
        Some(true)
    );
    let t_prev_png: Instant = Instant::now();
    let r_prev_png: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("k4_a".to_string()),
        json!({"max_dim": 512, "format": "png"}),
    ));
    let prev_png_ms: f64 = t_prev_png.elapsed().as_secs_f64() * 1000.0;
    assert!(r_prev_png.get_ok());
    assert_eq!(r_prev_png.get_result()["width"].as_u64(), Some(512));
    assert_eq!(r_prev_png.get_result()["height"].as_u64(), Some(288));
    let t_prev_jpg: Instant = Instant::now();
    let r_prev_jpg: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("k4_a".to_string()),
        json!({"max_dim": 512, "format": "jpeg", "jpeg_quality": 85}),
    ));
    let prev_jpg_ms: f64 = t_prev_jpg.elapsed().as_secs_f64() * 1000.0;
    assert!(r_prev_jpg.get_ok());
    let t_sc_cold: Instant = Instant::now();
    let r_sc_cold: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("k4_a".to_string()),
        json!({}),
    ));
    let sc_cold_ms: f64 = t_sc_cold.elapsed().as_secs_f64() * 1000.0;
    assert!(r_sc_cold.get_ok());
    let t_sc_hot: Instant = Instant::now();
    let r_sc_hot: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("k4_a".to_string()),
        json!({}),
    ));
    let sc_hot_ms: f64 = t_sc_hot.elapsed().as_secs_f64() * 1000.0;
    assert!(r_sc_hot.get_ok());
    assert_eq!(r_sc_cold.get_result(), r_sc_hot.get_result());
    println!(
        "[bench:agent-4k] compare_diff={cmp_diff_ms:.2}ms compare_same={cmp_same_ms:.2}ms preview_png={prev_png_ms:.2}ms preview_jpg={prev_jpg_ms:.2}ms scopes_cold={sc_cold_ms:.2}ms scopes_hot={sc_hot_ms:.3}ms"
    );
}

fn attach_solid_video_frame(
    engine: &mut AgentEngine,
    session_id: &str,
    width: u32,
    height: u32,
    pixel: [f32; 4],
) {
    let mut vs: VideoSession = VideoSession::new(TimelineProject::new(
        session_id.to_string(),
        width,
        height,
        10.0,
    ));
    vs.register_memory_source(
        "seq".to_string(),
        vec![Rgba32FImage::from_pixel(width, height, Rgba(pixel))],
    );
    let track_id: u64 = vs.get_project().get_video_tracks()[0].get_id();
    let clip_id: u64 = vs
        .add_video_clip(
            track_id,
            VideoClip::with_kind(
                0,
                "Clip".to_string(),
                ClipKind::MemoryFrames {
                    source_id: "seq".to_string(),
                    fps: 10.0,
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .expect("add solid video clip");
    assert!(clip_id > 0);
    engine.attach_video(session_id.to_string(), vs);
}

#[test]
fn wave2_compare_snapshots_large_nan_and_inf_match_small_path() {
    let mut engine: AgentEngine = AgentEngine::new();
    attach_solid_video_frame(&mut engine, "nan_64", 64, 64, [f32::NAN, 0.5, 0.5, 1.0]);
    attach_solid_video_frame(&mut engine, "ref_64", 64, 64, [0.85, 0.5, 0.5, 1.0]);
    attach_solid_video_frame(&mut engine, "nan_264", 264, 264, [f32::NAN, 0.5, 0.5, 1.0]);
    attach_solid_video_frame(
        &mut engine,
        "nan_264_b",
        264,
        264,
        [f32::NAN, 0.5, 0.5, 1.0],
    );
    attach_solid_video_frame(&mut engine, "ref_264", 264, 264, [0.85, 0.5, 0.5, 1.0]);
    attach_solid_video_frame(&mut engine, "nan_265", 265, 265, [f32::NAN, 0.5, 0.5, 1.0]);
    attach_solid_video_frame(&mut engine, "ref_265", 265, 265, [0.85, 0.5, 0.5, 1.0]);
    attach_solid_video_frame(
        &mut engine,
        "pinf_264",
        264,
        264,
        [f32::INFINITY, 0.5, 0.5, 1.0],
    );
    attach_solid_video_frame(
        &mut engine,
        "ninf_264",
        264,
        264,
        [f32::NEG_INFINITY, 0.5, 0.5, 1.0],
    );
    let r64: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "nan_64", "target_session_id": "ref_64"}),
    ));
    assert!(r64.get_ok());
    let mse64: f64 = r64.get_result()["mse"].as_f64().expect("mse64");
    let psnr64: f64 = r64.get_result()["psnr_db"].as_f64().expect("psnr64");
    let de64: f64 = r64.get_result()["ciede2000_mean"].as_f64().expect("de64");
    let de_max64: f64 = r64.get_result()["ciede2000_max"]
        .as_f64()
        .expect("de_max64");
    assert_eq!(r64.get_result()["is_identical"].as_bool(), Some(false));
    assert!(mse64 > 0.25 && de64 > 40.0);
    for (src, dst) in [
        ("nan_264", "ref_264"),
        ("nan_265", "ref_265"),
        ("pinf_264", "ref_264"),
        ("ninf_264", "ref_264"),
    ] {
        let resp: AgentResponse = engine.call(AgentRequest::new(
            "inspect.compare_snapshots".to_string(),
            None,
            json!({"source_session_id": src, "target_session_id": dst}),
        ));
        assert!(resp.get_ok(), "compare failed for {src} vs {dst}");
        let res: &Value = resp.get_result();
        assert_eq!(
            res["is_identical"].as_bool(),
            Some(false),
            "{src} vs {dst} must not report identical"
        );
        let mse: f64 = res["mse"].as_f64().expect("mse");
        let psnr: f64 = res["psnr_db"].as_f64().expect("psnr");
        let de_mean: f64 = res["ciede2000_mean"].as_f64().expect("de_mean");
        let de_p95: f64 = res["ciede2000_p95"].as_f64().expect("de_p95");
        let de_max: f64 = res["ciede2000_max"].as_f64().expect("de_max");
        assert!(mse.is_finite() && (mse - mse64).abs() < 1.0e-3);
        assert!(psnr.is_finite() && (psnr - psnr64).abs() < 0.05);
        assert!(de_mean.is_finite() && (de_mean - de64).abs() < 0.05);
        assert!(de_p95.is_finite() && (de_p95 - de64).abs() < 0.1);
        assert!(de_max.is_finite() && (de_max - de_max64).abs() < 0.05);
    }
    let r_both_nan: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "nan_264", "target_session_id": "nan_264_b"}),
    ));
    assert!(r_both_nan.get_ok());
    assert_eq!(
        r_both_nan.get_result()["is_identical"].as_bool(),
        Some(true)
    );
    assert_eq!(r_both_nan.get_result()["mse"].as_f64(), Some(0.0));
    assert_eq!(r_both_nan.get_result()["ssim"].as_f64(), Some(1.0));
    assert_eq!(
        r_both_nan.get_result()["ciede2000_mean"].as_f64(),
        Some(0.0)
    );
}

#[test]
fn wave2_compare_snapshots_thin_large_strips_compute_non_trivial_ssim() {
    let mut engine: AgentEngine = AgentEngine::new();
    let black_h: Rgba32FImage = Rgba32FImage::from_pixel(70_000, 1, Rgba([0.0, 0.0, 0.0, 1.0]));
    let white_h: Rgba32FImage = Rgba32FImage::from_pixel(70_000, 1, Rgba([1.0, 1.0, 1.0, 1.0]));
    let gray_h1: Rgba32FImage = Rgba32FImage::from_pixel(70_000, 1, Rgba([0.4, 0.4, 0.4, 1.0]));
    let gray_h2: Rgba32FImage = Rgba32FImage::from_pixel(70_000, 1, Rgba([0.4, 0.4, 0.4, 1.0]));
    let black_v: Rgba32FImage = Rgba32FImage::from_pixel(1, 70_000, Rgba([0.0, 0.0, 0.0, 1.0]));
    let white_v: Rgba32FImage = Rgba32FImage::from_pixel(1, 70_000, Rgba([1.0, 1.0, 1.0, 1.0]));
    let mut grad_a: Rgba32FImage = Rgba32FImage::new(20_000, 4);
    let mut grad_b: Rgba32FImage = Rgba32FImage::new(20_000, 4);
    for y in 0..4_u32 {
        for x in 0..20_000_u32 {
            let v: f32 = ((x % 16) as f32) / 15.0;
            grad_a.put_pixel(x, y, Rgba([v, v, v, 1.0]));
            grad_b.put_pixel(x, y, Rgba([1.0 - v, 1.0 - v, 1.0 - v, 1.0]));
        }
    }
    engine.attach_photo("bh".to_string(), Document::new(black_h).expect("bh"));
    engine.attach_photo("wh".to_string(), Document::new(white_h).expect("wh"));
    engine.attach_photo("gh1".to_string(), Document::new(gray_h1).expect("gh1"));
    engine.attach_photo("gh2".to_string(), Document::new(gray_h2).expect("gh2"));
    engine.attach_photo("bv".to_string(), Document::new(black_v).expect("bv"));
    engine.attach_photo("wv".to_string(), Document::new(white_v).expect("wv"));
    engine.attach_photo("ga".to_string(), Document::new(grad_a).expect("ga"));
    engine.attach_photo("gb".to_string(), Document::new(grad_b).expect("gb"));
    for (src, dst) in [("bh", "wh"), ("bv", "wv")] {
        let resp: AgentResponse = engine.call(AgentRequest::new(
            "inspect.compare_snapshots".to_string(),
            None,
            json!({"source_session_id": src, "target_session_id": dst}),
        ));
        assert!(resp.get_ok());
        let res: &Value = resp.get_result();
        let mse: f64 = res["mse"].as_f64().expect("strip mse");
        let ssim: f64 = res["ssim"].as_f64().expect("strip ssim");
        let de_mean: f64 = res["ciede2000_mean"].as_f64().expect("strip de");
        assert_eq!(res["is_identical"].as_bool(), Some(false));
        assert!((mse - 1.0).abs() < 1.0e-5);
        assert!(de_mean > 99.0);
        assert!(
            ssim.is_finite() && ssim < 0.01,
            "{src} vs {dst} expected ssim < 0.01, got {ssim}"
        );
    }
    let r_grad: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "ga", "target_session_id": "gb"}),
    ));
    assert!(r_grad.get_ok());
    let grad_ssim: f64 = r_grad.get_result()["ssim"].as_f64().expect("grad ssim");
    assert!(
        grad_ssim.is_finite() && grad_ssim < 0.2,
        "20000x4 inverted gradient expected ssim < 0.2, got {grad_ssim}"
    );
    let r_same: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "gh1", "target_session_id": "gh2"}),
    ));
    assert!(r_same.get_ok());
    assert_eq!(r_same.get_result()["is_identical"].as_bool(), Some(true));
    assert_eq!(r_same.get_result()["ssim"].as_f64(), Some(1.0));
}
