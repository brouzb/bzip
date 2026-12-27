use bzip_core::core::batch::coalesce_with_timing;
use bzip_core::core::model::CompressFormat;
use bzip_core::core::shell_reg::run_quick_compress_many;
use bzip_core::engine::DualEngine;
use std::fs;
use std::sync::{Arc, Barrier};
use std::time::Duration;

#[test]
fn v202_concurrent_explorer_invocations_coalesce_into_single_leader_batch() {
    let work = std::env::temp_dir().join("bzip_v202_coalesce_test");
    let _ = fs::remove_dir_all(&work);
    let folder = work.join("پروژه_انتخاب_چندتایی");
    fs::create_dir_all(&folder).unwrap();

    let files: Vec<_> = (1..=5)
        .map(|i| {
            let p = folder.join(format!("فایل_{i}.txt"));
            fs::write(&p, format!("payload-{i}")).unwrap();
            p
        })
        .collect();

    let barrier = Arc::new(Barrier::new(files.len()));
    let mut handles = Vec::new();

    for (idx, p) in files.iter().cloned().enumerate() {
        let b = barrier.clone();
        handles.push(std::thread::spawn(move || {
            b.wait();
            if idx > 0 {
                std::thread::sleep(Duration::from_millis((idx as u64) * 15));
            }
            coalesce_with_timing(
                "unit_test_zip_batch",
                &p,
                Duration::from_millis(180),
                Duration::from_secs(3),
            )
            .expect("coalesce succeeds")
        }));
    }

    let mut leaders = Vec::new();
    let mut followers = 0usize;
    for h in handles {
        match h.join().unwrap() {
            Some(batch) => leaders.push(batch),
            None => followers += 1,
        }
    }

    assert_eq!(leaders.len(), 1, "Exactly ONE leader must execute the batch");
    assert_eq!(followers, files.len() - 1, "All other instances must exit silently");
    assert_eq!(leaders[0].len(), files.len(), "Leader must collect ALL selected files");

    let _ = fs::remove_dir_all(&work);
    println!("MULTISELECT_COALESCE_OK: 1 leader collected {} files, {} followers exited", files.len(), followers);
}

#[test]
fn v202_quick_compress_many_creates_single_archive_named_after_parent_folder() {
    let engine = DualEngine::load_discovered().expect("DualEngine loads");
    let work = std::env::temp_dir().join("bzip_v202_single_archive_test");
    let _ = fs::remove_dir_all(&work);
    let folder = work.join("بسته_گروهی");
    let sub = folder.join("زیرپوشه");
    fs::create_dir_all(&sub).unwrap();

    let f1 = folder.join("SKILL.md");
    let f2 = folder.join("گزارش.txt");
    let f3 = sub.join("مدل.txt");
    fs::write(&f1, "skill content").unwrap();
    fs::write(&f2, "persian report").unwrap();
    fs::write(&f3, "nested file").unwrap();

    let inputs = vec![f1, f2, sub];

    // 1. Single ZIP containing all selected files + subfolder
    let out_zip = run_quick_compress_many(&inputs, CompressFormat::Zip).expect("multi-select zip");
    assert_eq!(out_zip.file_name().unwrap().to_string_lossy(), "بسته_گروهی.zip");
    let zip_summary = engine.open_and_list(&out_zip, None).expect("open multi zip");
    let zip_files: Vec<_> = zip_summary.entries.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
    assert_eq!(zip_files.len(), 3, "ZIP must contain all 3 files: {zip_files:?}");

    // 2. Single 7z containing all selected files + subfolder
    let out_7z = run_quick_compress_many(&inputs, CompressFormat::SevenZ).expect("multi-select 7z");
    assert_eq!(out_7z.file_name().unwrap().to_string_lossy(), "بسته_گروهی.7z");
    let sz_summary = engine.open_and_list(&out_7z, None).expect("open multi 7z");
    let sz_files: Vec<_> = sz_summary.entries.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
    assert_eq!(sz_files.len(), 3, "7z must contain all 3 files: {sz_files:?}");

    // 3. Single RAR5 if Rar.exe is present
    if engine.can_create_rar() {
        let out_rar = run_quick_compress_many(&inputs, CompressFormat::Rar).expect("multi-select rar");
        assert_eq!(out_rar.file_name().unwrap().to_string_lossy(), "بسته_گروهی.rar");
        let rar_summary = engine.open_and_list(&out_rar, None).expect("open multi rar");
        let rar_files: Vec<_> = rar_summary.entries.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
        assert_eq!(rar_files.len(), 3, "RAR must contain all 3 files: {rar_files:?}");
    }

    let _ = fs::remove_dir_all(&work);
    println!("MULTISELECT_SINGLE_ARCHIVE_OK");
}