use bzip_core::core::model::*;
use bzip_core::engine::DualEngine;
use std::fs;
use std::process::Command;

#[test]
fn v201_incomplete_multipart_rar_opens_with_clear_warning_and_fast_single_extract() {
    let engine = DualEngine::load_discovered().expect("DualEngine loads");
    if !engine.can_create_rar() { return; }

    let work = std::env::temp_dir().join("bzip_v201_realworld_reg");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();

    // 1. 2-part RAR5 with part2 deleted -> must open cleanly with clear warning
    let big_bin = work.join("بزرگ.bin");
    let mut raw = Vec::with_capacity(12_000);
    let mut seed: u32 = 0x55AA_1234;
    for _ in 0..12_000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        raw.push((seed >> 16) as u8);
    }
    fs::write(&big_bin, &raw).unwrap();

    let mp_base = work.join("ویندوز.rar");
    let st = Command::new(engine.rar_exe.as_ref().unwrap())
        .args(["a", "-ma5", "-m0", "-v5k", "-ep1", "-y", "-inul"])
        .arg(&mp_base)
        .arg(&big_bin)
        .status()
        .unwrap();
    assert!(st.success());

    let part1 = work.join("ویندوز.part1.rar");
    let part2 = work.join("ویندوز.part2.rar");
    assert!(part1.is_file() && part2.is_file());
    fs::remove_file(&part2).unwrap();

    let summary = engine.open_and_list(&part1, None).expect("Incomplete RAR must still open with warning");
    assert!(!summary.entries.is_empty());
    let warn = summary.warning.expect("Must include clear missing-volume warning");
    assert!(warn.contains("part2.rar") || warn.contains("Partial") || warn.contains("Incomplete"), "Unexpected warning: {warn}");
    println!("INCOMPLETE_MULTIPART_WARNING_OK: {warn}");

    // 2. Multi-file encrypted RAR5 (non-encrypted headers): fast selective single-file extract
    let f1 = work.join("فایل_کوچک_۱.txt");
    let f2 = work.join("فایل_کوچک_۲.txt");
    let f3 = work.join("فایل_کوچک_۳.txt");
    fs::write(&f1, "محتوای فایل اول").unwrap();
    fs::write(&f2, "محتوای فایل دوم").unwrap();
    fs::write(&f3, "محتوای فایل سوم").unwrap();

    let enc_rar = work.join("چندفایل_رمزدار.rar");
    engine.compress(&CompressOptions {
        output: enc_rar.clone(),
        inputs: vec![f1, f2, f3],
        format: CompressFormat::Rar,
        level: 3,
        password: Some("test-pw-201".into()),
        encrypt_headers: false,
    }).expect("Multi-file RAR compress");

    let list = engine.open_and_list(&enc_rar, None).expect("List multi-file RAR");
    assert_eq!(list.entries.len(), 3);
    let idx_second = list.entries.iter().find(|e| e.path.contains("۲")).unwrap().index;

    let out_single = work.join("تکی");
    engine.extract(&enc_rar, &ExtractOptions {
        destination: out_single.clone(),
        password: Some("test-pw-201".into()),
        indices: Some(vec![idx_second]),
        overwrite: true,
    }).expect("Selective single-file encrypted RAR extract must succeed");
    assert_eq!(fs::read_to_string(out_single.join("فایل_کوچک_۲.txt")).unwrap(), "محتوای فایل دوم");
    assert!(!out_single.join("فایل_کوچک_۳.txt").exists(), "Must stop early and not extract other files");

    let _ = fs::remove_dir_all(&work);
    println!("V201_REALWORLD_REGRESSION_OK");
}
#[test]
fn v201_quick_compress_persian_zip_and_7z() {
    use bzip_core::core::shell_reg::run_quick_compress;
    let work = std::env::temp_dir().join("bzip_v201_quick_cmp");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();
    let src = work.join("فایل_آزمون.txt");
    fs::write(&src, "quick compress test").unwrap();

    let out_zip = run_quick_compress(&src, CompressFormat::Zip).expect("quick zip");
    assert!(out_zip.is_file());
    let out_zip2 = run_quick_compress(&src, CompressFormat::Zip).expect("quick zip non-clobber");
    assert_ne!(out_zip, out_zip2);
    assert!(out_zip2.is_file());

    let out_7z = run_quick_compress(&src, CompressFormat::SevenZ).expect("quick 7z");
    assert!(out_7z.is_file());

    let _ = fs::remove_dir_all(&work);
    println!("QUICK_COMPRESS_CONTEXT_MENU_OK");
}