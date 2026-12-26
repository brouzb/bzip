use bzip_core::core::model::*;
use bzip_core::engine::DualEngine;
use bzip_core::ui::tree::build_visible_rows;
use std::fs;
use std::time::Instant;

#[test]
fn phase6_stress_500_persian_nested_files_roundtrip() {
    let engine = DualEngine::load_discovered().expect("DualEngine loads");
    let work = std::env::temp_dir().join("bzip_v2_phase6_stress");
    let _ = fs::remove_dir_all(&work);
    let src_root = work.join("آرشیو_استرس");

    let folders = [
        "پروژه_رینو", "بافت‌ها", "مدل_۳بعدی", "می\u{200C}خواهم_تست", "اسناد_مالی",
        "assets_2026", "renders/final", "گزارش/فصل_اول", "طرح/نسخه_۲", "misc_items",
    ];
    for (fi, sub) in folders.iter().enumerate() {
        let dir = src_root.join(sub);
        fs::create_dir_all(&dir).unwrap();
        for idx in 0..50 {
            let fname = format!("فایل_{fi:02}_{idx:03}_item.txt");
            fs::write(dir.join(fname), format!("bzip2 stress payload {fi}-{idx} سلام")).unwrap();
        }
    }

    let zip_path = work.join("stress_500.zip");
    let t_cmp = Instant::now();
    engine.compress(&CompressOptions {
        output: zip_path.clone(),
        inputs: vec![src_root.clone()],
        format: CompressFormat::Zip,
        level: 3,
        password: None,
        encrypt_headers: false,
    }).expect("500-file ZIP compress");
    let cmp_ms = t_cmp.elapsed().as_millis();

    let t_open = Instant::now();
    let summary = engine.open_and_list(&zip_path, None).expect("500-file ZIP open");
    let open_ms = t_open.elapsed().as_millis();
    assert_eq!(summary.entries.iter().filter(|e| !e.is_dir).count(), 500);

    let t_tree = Instant::now();
    let root_rows = build_visible_rows(&summary, "آرشیو_استرس");
    let sub_rows = build_visible_rows(&summary, "آرشیو_استرس/پروژه_رینو");
    let tree_us = t_tree.elapsed().as_micros();
    assert!(root_rows.len() >= 10);
    assert_eq!(sub_rows.len(), 51);

    let out_dir = work.join("خروجی_استرس");
    let t_ext = Instant::now();
    engine.extract(&zip_path, &ExtractOptions {
        destination: out_dir.clone(),
        password: None,
        indices: None,
        overwrite: true,
    }).expect("500-file ZIP extract");
    let ext_ms = t_ext.elapsed().as_millis();

    let check_file = out_dir.join("آرشیو_استرس").join("می\u{200C}خواهم_تست").join("فایل_03_049_item.txt");
    assert_eq!(fs::read_to_string(&check_file).unwrap(), "bzip2 stress payload 3-49 سلام");

    let _ = fs::remove_dir_all(&work);
    println!("STRESS_500_OK: compress={}ms, open={}ms, tree={}us, extract={}ms", cmp_ms, open_ms, tree_us, ext_ms);
}