use bzip_core::core::cache::IsolatedCache;
use bzip_core::core::model::*;
use bzip_core::core::shell_reg::run_quick_extract_with_vault;
use bzip_core::vault::PasswordVault;
use bzip_core::engine::DualEngine;
use bzip_core::ui::drag_drop::{FileDataObject, IDataObjectVtbl, RawFormatEtc, RawStgMedium};
use std::fs;
use std::path::PathBuf;
use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

#[test]
fn phase5_isolated_cache_com_hdrop_persian_and_quick_extract() {
    let engine = DualEngine::load_discovered().expect("DualEngine loads");
    let work = std::env::temp_dir().join("bzip_v2_phase5_e2e");
    let _ = fs::remove_dir_all(&work);
    let src_dir = work.join("مدل_رینو");
    fs::create_dir_all(&src_dir).unwrap();
    let f1 = src_dir.join("طرح_نهایی.3dm");
    let f2 = src_dir.join("بافت_چوب.png");
    fs::write(&f1, "RHINO_3DM_MOCK_DATA").unwrap();
    fs::write(&f2, "PNG_TEXTURE_MOCK").unwrap();

    // 1. Create encrypted ZIP with built-in password so quick_extract unlocks automatically
    let zip_path = work.join("بسته_طراحی.zip");
    engine.compress(&CompressOptions {
        output: zip_path.clone(),
        inputs: vec![src_dir.clone()],
        format: CompressFormat::Zip,
        level: 3,
        password: Some("www.soft98.ir".into()),
        encrypt_headers: false,
    }).expect("ZIP compress");

    let mut summary = engine.open_and_list(&zip_path, None).expect("ZIP open");
    summary.active_password = Some("www.soft98.ir".into());
    let file_entry = summary.entries.iter().find(|e| e.path.ends_with("طرح_نهایی.3dm")).expect("3dm entry");

    // 2. Stage single Persian file into IsolatedCache
    let mut cache = IsolatedCache::new();
    let staged = cache.stage_entries(&engine, &summary, &[file_entry.index], &[file_entry.path.clone()]).expect("Stage to cache");
    assert_eq!(staged.len(), 1);
    assert!(staged[0].is_file());
    assert_eq!(fs::read_to_string(&staged[0]).unwrap(), "RHINO_3DM_MOCK_DATA");

    // 3. Verify real Win32 COM IDataObject -> CF_HDROP -> DragQueryFileW preserves Persian path verbatim!
    let data_obj = FileDataObject::into_raw(staged.clone());
    unsafe {
        let vtbl = &*(*(data_obj as *mut *const IDataObjectVtbl));
        let fmt = RawFormatEtc { cf_format: 15, ptd: std::ptr::null_mut(), dw_aspect: 1, lindex: -1, tymed: 1 };
        assert!((vtbl.query_get_data)(data_obj, &fmt).is_ok());
        let mut med = RawStgMedium { tymed: 0, hglobal: std::ptr::null_mut(), punk_for_release: std::ptr::null_mut() };
        assert!((vtbl.get_data)(data_obj, &fmt, &mut med).is_ok());
        assert_eq!(med.tymed, 1);
        assert!(!med.hglobal.is_null());

        let hdrop = HDROP(med.hglobal);
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        assert_eq!(count, 1);
        let mut buf = vec![0u16; 1024];
        let len = DragQueryFileW(hdrop, 0, Some(&mut buf)) as usize;
        let decoded = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
        assert_eq!(decoded, staged[0], "Win32 DragQueryFileW must decode exact Persian path");

        let _ = GlobalFree(HGLOBAL(med.hglobal));
        (vtbl.release)(data_obj);
    }
    println!("COM_IDATAOBJECT_CF_HDROP_PERSIAN_OK");

    // 4. Auto-cleanup removes staged cache completely
    let removed = cache.cleanup_session();
    assert_eq!(removed, 1);
    assert!(!staged[0].exists());

    // 5. Headless Explorer quick extract (`--extract-to-folder`) with Smart Vault unlock
    let iso_vault = work.join("isolated_vault.dat");
    let mut v = PasswordVault::load_from_path(iso_vault.clone()).unwrap();
    v.record_success("www.soft98.ir");
    v.save().unwrap();
    let dest = run_quick_extract_with_vault(&zip_path, true, Some(&iso_vault)).expect("Quick extract to folder");
    assert_eq!(fs::read_to_string(dest.join("مدل_رینو").join("طرح_نهایی.3dm")).unwrap(), "RHINO_3DM_MOCK_DATA");
    assert_eq!(fs::read_to_string(dest.join("مدل_رینو").join("بافت_چوب.png")).unwrap(), "PNG_TEXTURE_MOCK");

    let _ = fs::remove_dir_all(&work);
    println!("PHASE5_CACHE_DRAG_AND_QUICK_EXTRACT_OK");
}