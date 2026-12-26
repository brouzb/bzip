use bzip_core::core::error::BzipError;
use bzip_core::core::model::*;
use bzip_core::engine::DualEngine;
use bzip_core::vault::PasswordVault;
use std::fs;
use std::process::Command;

#[test]
fn full_phase1_dual_engine_persian_encrypted_and_multipart_e2e() {
    let engine = DualEngine::load_discovered().expect("DualEngine must load both DLLs");
    assert!(engine.unrar.is_some(), "UnRAR64.dll required");
    assert!(engine.sevenz.is_some(), "7z.dll required");
    println!("UNRAR_API_VERSION={}", engine.unrar.as_ref().unwrap().api_version());

    let work = std::env::temp_dir().join("bzip_v2_phase1_full_e2e");
    let _ = fs::remove_dir_all(&work);
    let src_dir = work.join("ورودی_فارسی");
    fs::create_dir_all(&src_dir).unwrap();
    let sample = src_dir.join("گزارش_پروژه_نهایی.txt");
    let payload = "سلام دنیا — تست کامل دو موتوره bzip v2.0 با نام فایل فارسی و رمزنگاری!\n".repeat(120);
    fs::write(&sample, &payload).unwrap();

    let mut vault = PasswordVault::load_from_path(work.join("test_vault.dat")).unwrap();
    vault.record_success("www.soft98.ir");
    vault.record_success("p30download.com");
    vault.record_success("soft98.ir");

    // 1) ZIP (AES256 + UTF-8 Persian)
    let zip_path = work.join("بسته.zip");
    engine.compress(&CompressOptions {
        output: zip_path.clone(),
        inputs: vec![sample.clone()],
        format: CompressFormat::Zip,
        level: 5,
        password: Some("www.soft98.ir".into()),
        encrypt_headers: false,
    }).expect("ZIP compress");
    let pw_zip = engine.crack_password(&zip_path, &vault, 15, None).unwrap();
    assert_eq!(pw_zip.as_deref(), Some("www.soft98.ir"));
    let out_zip = work.join("خروجی_zip");
    engine.extract(&zip_path, &ExtractOptions {
        destination: out_zip.clone(), password: pw_zip, indices: None, overwrite: true,
    }).expect("ZIP extract");
    assert_eq!(fs::read_to_string(out_zip.join("گزارش_پروژه_نهایی.txt")).unwrap(), payload);
    println!("ZIP_PERSIAN_AES256_VAULT_OK");

    // 2) 7z (Header-encrypted + Persian folder & file)
    let sz_path = work.join("بسته.7z");
    engine.compress(&CompressOptions {
        output: sz_path.clone(),
        inputs: vec![src_dir.clone()],
        format: CompressFormat::SevenZ,
        level: 3,
        password: Some("p30download.com".into()),
        encrypt_headers: true,
    }).expect("7z compress");
    assert!(matches!(engine.open_and_list(&sz_path, None), Err(BzipError::PasswordRequired)));
    let pw_7z = engine.crack_password(&sz_path, &vault, 15, None).unwrap();
    assert_eq!(pw_7z.as_deref(), Some("p30download.com"));
    let out_7z = work.join("خروجی_7z");
    engine.extract(&sz_path, &ExtractOptions {
        destination: out_7z.clone(), password: pw_7z, indices: None, overwrite: true,
    }).expect("7z extract");
    assert_eq!(fs::read_to_string(out_7z.join("ورودی_فارسی").join("گزارش_پروژه_نهایی.txt")).unwrap(), payload);
    println!("SEVENZ_PERSIAN_HEADER_ENCRYPTED_OK");

    // 3) RAR5 (Header-encrypted + Persian) via Rar.exe -> UnRAR64.dll
    if engine.can_create_rar() {
        let rar_path = work.join("بسته_رمزدار.rar");
        engine.compress(&CompressOptions {
            output: rar_path.clone(),
            inputs: vec![sample.clone()],
            format: CompressFormat::Rar,
            level: 3,
            password: Some("soft98.ir".into()),
            encrypt_headers: true,
        }).expect("RAR5 compress");

        assert_eq!(engine.select_engine(&rar_path), EngineKind::UnRar);
        assert!(matches!(engine.open_and_list(&rar_path, None), Err(BzipError::PasswordRequired)));

        let pw_rar = engine.crack_password(&rar_path, &vault, 15, None).unwrap();
        assert_eq!(pw_rar.as_deref(), Some("soft98.ir"));

        let summary = engine.open_and_list(&rar_path, pw_rar.as_deref()).expect("RAR5 list");
        assert_eq!(summary.entries.len(), 1);
        assert_eq!(summary.entries[0].path, "گزارش_پروژه_نهایی.txt");

        let out_rar = work.join("خروجی_rar");
        engine.extract(&rar_path, &ExtractOptions {
            destination: out_rar.clone(), password: pw_rar, indices: None, overwrite: true,
        }).expect("RAR5 extract");
        assert_eq!(fs::read_to_string(out_rar.join("گزارش_پروژه_نهایی.txt")).unwrap(), payload);

        // 4) Multi-part RAR5 (.part1.rar + .part2.rar)
        let mp_src = work.join("داده_چندتکه.bin");
        let mut raw_data = Vec::with_capacity(8192);
        let mut seed: u32 = 0x1234_5678;
        for _ in 0..8192 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            raw_data.push((seed >> 16) as u8);
        }
        fs::write(&mp_src, &raw_data).unwrap();

        let mp_base = work.join("آرشیو_چندتکه.rar");
        let status = Command::new(engine.rar_exe.as_ref().unwrap())
            .args(["a", "-ma5", "-m0", "-v5k", "-ep1", "-y", "-inul"])
            .arg(&mp_base)
            .arg(&mp_src)
            .status()
            .unwrap();
        assert!(status.success());

        let part1 = work.join("آرشیو_چندتکه.part1.rar");
        let mp_summary = engine.open_and_list(&part1, None).expect("Multi-part RAR open");
        assert!(mp_summary.volumes.len() >= 2, "Expected >=2 volumes, got {}", mp_summary.volumes.len());

        let out_mp = work.join("خروجی_چندتکه");
        engine.extract(&part1, &ExtractOptions {
            destination: out_mp.clone(), password: None, indices: None, overwrite: true,
        }).expect("Multi-part RAR extract");
        assert_eq!(fs::read(out_mp.join("داده_چندتکه.bin")).unwrap(), raw_data);
        println!("RAR5_ENCRYPTED_AND_MULTIPART_OK (volumes={})", mp_summary.volumes.len());
    }

    let _ = fs::remove_dir_all(&work);
    println!("FULL_PHASE1_DUAL_ENGINE_E2E_OK");
}