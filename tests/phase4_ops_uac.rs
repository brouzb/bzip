use bzip_core::core::model::*;
use bzip_core::core::ops::*;
use bzip_core::core::uac::*;
use bzip_core::engine::DualEngine;
use bzip_core::ui::tree::build_visible_rows;
use bzip_core::vault::dpapi;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn phase4_uac_probe_dpapi_job_and_selective_persian_extract() {
    let engine = DualEngine::load_discovered().expect("DualEngine must load");
    let work = std::env::temp_dir().join("bzip_v2_phase4_ops_e2e");
    let _ = fs::remove_dir_all(&work);
    let f1_dir = work.join("ورودی").join("پوشه_اول");
    let f2_dir = work.join("ورودی").join("پوشه_دوم");
    fs::create_dir_all(&f1_dir).unwrap();
    fs::create_dir_all(&f2_dir).unwrap();
    fs::write(f1_dir.join("مدل_رینو.txt"), "محتوای پوشه اول").unwrap();
    fs::write(f2_dir.join("تست_دوم.txt"), "محتوای پوشه دوم").unwrap();

    // 1. Compress folder into encrypted 7z with Persian names
    let arc_path = work.join("آرشیو_انتخابی.7z");
    compress_archive(&engine, &CompressOptions {
        output: arc_path.clone(),
        inputs: vec![f1_dir.clone(), f2_dir.clone()],
        format: CompressFormat::SevenZ,
        level: 3,
        password: Some("رمز_آزمون_۴".into()),
        encrypt_headers: true,
    }).expect("7z compress");

    // 2. Select ONLY "پوشه_اول" from virtual UI tree and resolve indices recursively
    let summary = engine.open_and_list(&arc_path, Some("رمز_آزمون_۴")).expect("7z list");
    let rows = build_visible_rows(&summary, "");
    let pos_first = rows.iter().position(|r| r.name == "پوشه_اول").expect("پوشه_اول present");
    let mut sel = HashSet::new();
    sel.insert(pos_first);
    let indices = resolve_selected_indices(&summary, &rows, &sel).expect("indices resolved");
    assert!(!indices.is_empty());

    // 3. Extract via smart UAC pipeline to writable temp folder (must NOT elevate)
    let dest = work.join("خروجی_انتخابی");
    assert!(!needs_elevation_for_dir(&dest), "Temp dir must be writable without UAC");
    let outcome = extract_with_smart_uac(&engine, &arc_path, &ExtractOptions {
        destination: dest.clone(),
        password: Some("رمز_آزمون_۴".into()),
        indices: Some(indices.clone()),
        overwrite: true,
    }, None).expect("Selective extract");
    assert!(!outcome.elevated);
    assert!(dest.join("پوشه_اول").join("مدل_رینو.txt").is_file());
    assert!(!dest.join("پوشه_دوم").exists(), "Unselected folder must not be extracted");

    // 4. UAC probe check on protected Program Files path (when running non-elevated)
    let pf_sub = Path::new(r"C:\Program Files\bzip_nonexistent_probe_dir");
    if !is_process_elevated() {
        assert!(needs_elevation_for_dir(pf_sub), "Program Files must trigger Smart UAC");
    }
    println!("UAC_PROBE_OK: is_elevated={}, pf_needs_uac={}", is_process_elevated(), needs_elevation_for_dir(pf_sub));

    // 5. Encrypted UAC worker job end-to-end execution (non-elevated in-process simulation)
    let worker_dest = work.join("خروجی_ورکر");
    let job_file = work.join("uac_job.dat");
    let res_file = work.join("uac_res.txt");
    let job = UacExtractJob {
        archive_path: arc_path.clone(),
        destination: worker_dest.clone(),
        password: Some("رمز_آزمون_۴".into()),
        indices: Some(indices),
        overwrite: true,
        result_path: res_file.clone(),
    };
    let enc = dpapi::protect_local_machine(&encode_job(&job)).expect("DPAPI machine protect");
    fs::write(&job_file, enc).unwrap();
    execute_uac_worker_job(&job_file).expect("UAC worker execution");
    assert!(!job_file.exists(), "Worker must self-delete encrypted job file");
    assert_eq!(fs::read_to_string(&res_file).unwrap(), "OK");
    assert_eq!(fs::read_to_string(worker_dest.join("پوشه_اول").join("مدل_رینو.txt")).unwrap(), "محتوای پوشه اول");

    // 6. Default output path helper check
    assert_eq!(
        default_compress_output(&[PathBuf::from(r"D:\Work\گزارش.pdf")], CompressFormat::Rar),
        PathBuf::from(r"D:\Work\گزارش.rar")
    );

    let _ = fs::remove_dir_all(&work);
    println!("PHASE4_OPS_AND_UAC_E2E_OK");
}