use bzip_core::core::cleanup::{archive_cache_dir, build_delete_plan, execute_delete_plan};
use bzip_core::vault::PasswordVault;
use std::fs;

#[test]
fn phase3_vault_manual_zero_usecount_lifecycle_and_multipart_delete() {
    let work = std::env::temp_dir().join("bzip_v2_phase3_e2e");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();

    // 1. Vault manual add (UseCount=0) -> save -> reload -> record_success -> delete -> clear
    let vault_file = work.join("SmartPasswordVault.dat");
    let mut v = PasswordVault::load_from_path(vault_file.clone()).unwrap();
    assert!(v.add_manual("رمز_دستی_تست"));
    assert!(v.add_manual("my-custom-pw"));
    v.save().unwrap();

    let mut v2 = PasswordVault::load_from_path(vault_file.clone()).unwrap();
    assert_eq!(v2.entries().len(), 2);
    assert!(v2.entries().iter().all(|e| e.use_count == 0 && e.is_manual()));

    v2.record_success("my-custom-pw");
    v2.save().unwrap();
    let mut v3 = PasswordVault::load_from_path(vault_file.clone()).unwrap();
    assert_eq!(v3.entries()[0].password, "my-custom-pw");
    assert_eq!(v3.entries()[0].use_count, 1);

    assert!(v3.remove("رمز_دستی_تست"));
    v3.save().unwrap();
    let mut v4 = PasswordVault::load_from_path(vault_file.clone()).unwrap();
    assert_eq!(v4.entries().len(), 1);

    v4.clear();
    v4.save().unwrap();
    let v5 = PasswordVault::load_from_path(vault_file).unwrap();
    assert_eq!(v5.entries().len(), 0);
    assert_eq!(v5.all_candidates().len(), 0); // No built-in defaults

    // 2. Multi-part archive + isolated temp cache permanent delete
    let p1 = work.join("فایل_فارسی.7z.001");
    let p2 = work.join("فایل_فارسی.7z.002");
    fs::write(&p1, vec![0xABu8; 1024]).unwrap();
    fs::write(&p2, vec![0xCDu8; 2048]).unwrap();
    let cache = archive_cache_dir(&p1);
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("temp.dat"), b"cache").unwrap();

    let plan = build_delete_plan(&p1);
    assert_eq!(plan.volumes.len(), 2);
    assert_eq!(plan.total_bytes, 3072);
    let rep = execute_delete_plan(&plan).unwrap();
    assert_eq!(rep.deleted_files, 2);
    assert_eq!(rep.freed_bytes, 3072);
    assert!(rep.cache_removed);
    assert!(!p1.exists() && !p2.exists() && !cache.exists());

    let _ = fs::remove_dir_all(&work);
    println!("PHASE3_VAULT_AND_CLEANUP_E2E_OK");
}