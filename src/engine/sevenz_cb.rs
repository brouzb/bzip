use crate::core::encoding::sanitize_extract_relative_path;
use crate::engine::sevenz_ffi::*;
use crate::engine::sevenz_stream::{FileInStream, FileOutStream};
use std::ffi::c_void;
use std::fs::{self, File};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{GUID, HRESULT};

#[repr(C)]
struct ICryptoPwVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_pw: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT,
}

#[repr(C)]
struct ICryptoPw2Vtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_pw2: unsafe extern "system" fn(*mut c_void, *mut i32, *mut *mut u16) -> HRESULT,
}
// ---------- IArchiveOpenCallback + ICryptoGetTextPassword ----------
#[repr(C)]
struct IOpenCbVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set_total: unsafe extern "system" fn(*mut c_void, *const u64, *const u64) -> HRESULT,
    set_completed: unsafe extern "system" fn(*mut c_void, *const u64, *const u64) -> HRESULT,
}

#[repr(C)]
pub struct OpenCallback {
    vtbl_main: *const IOpenCbVtbl,
    vtbl_crypto: *const ICryptoPwVtbl,
    refs: AtomicU32,
    pub password: Option<String>,
    pub password_asked: bool,
}
static OPEN_MAIN_VTBL: IOpenCbVtbl = IOpenCbVtbl {
    qi: open_qi, add_ref: open_add_ref, release: open_release, set_total: open_noop, set_completed: open_noop,
};
static OPEN_CRYPTO_VTBL: ICryptoPwVtbl = ICryptoPwVtbl {
    qi: open_c_qi, add_ref: open_c_add_ref, release: open_c_release, get_pw: open_c_get_pw,
};

impl OpenCallback {
    pub fn into_raw(password: Option<String>) -> *mut OpenCallback {
        Box::into_raw(Box::new(Self {
            vtbl_main: &OPEN_MAIN_VTBL,
            vtbl_crypto: &OPEN_CRYPTO_VTBL,
            refs: AtomicU32::new(1),
            password,
            password_asked: false,
        }))
    }
}

unsafe fn open_from_crypto(p: *mut c_void) -> *mut OpenCallback { (p as *mut u8).sub(8) as *mut OpenCallback }
unsafe extern "system" fn open_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_IARCHIVE_OPEN_CB {
        open_add_ref(this); *out = this; S_OK
    } else if g == IID_ICRYPTO_GET_TEXT_PW {
        open_add_ref(this); *out = (this as *mut u8).add(8) as *mut c_void; S_OK
    } else { *out = ptr::null_mut(); E_NOINTERFACE }
}
unsafe extern "system" fn open_add_ref(this: *mut c_void) -> u32 { (*(this as *mut OpenCallback)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn open_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut OpenCallback)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut OpenCallback)); }
    prev - 1
}
unsafe extern "system" fn open_noop(_: *mut c_void, _: *const u64, _: *const u64) -> HRESULT { S_OK }
unsafe extern "system" fn open_c_qi(p: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT { open_qi(open_from_crypto(p) as *mut c_void, iid, out) }
unsafe extern "system" fn open_c_add_ref(p: *mut c_void) -> u32 { open_add_ref(open_from_crypto(p) as *mut c_void) }
unsafe extern "system" fn open_c_release(p: *mut c_void) -> u32 { open_release(open_from_crypto(p) as *mut c_void) }
unsafe extern "system" fn open_c_get_pw(p: *mut c_void, out_pw: *mut *mut u16) -> HRESULT {
    let s = &mut *open_from_crypto(p);
    s.password_asked = true;
    match &s.password {
        Some(pw) => { *out_pw = alloc_bstr(pw); S_OK }
        None => { *out_pw = ptr::null_mut(); E_ABORT }
    }
}
// ---------- IArchiveExtractCallback + ICryptoGetTextPassword ----------
#[repr(C)]
struct IExtractCbVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set_total: unsafe extern "system" fn(*mut c_void, u64) -> HRESULT,
    set_completed: unsafe extern "system" fn(*mut c_void, *const u64) -> HRESULT,
    get_stream: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void, i32) -> HRESULT,
    prepare_op: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
    set_op_res: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
}

#[repr(C)]
pub struct ExtractCallback {
    vtbl_main: *const IExtractCbVtbl,
    vtbl_crypto: *const ICryptoPwVtbl,
    refs: AtomicU32,
    dest: PathBuf,
    paths: Vec<(String, bool)>,
    password: Option<String>,
    overwrite: bool,
    pub password_asked: bool,
    pub last_op_res: i32,
    pub any_error: Option<i32>,
}
static EXT_MAIN_VTBL: IExtractCbVtbl = IExtractCbVtbl {
    qi: ext_qi, add_ref: ext_add_ref, release: ext_release,
    set_total: prog_total, set_completed: prog_comp,
    get_stream: ext_get_stream, prepare_op: ext_prep, set_op_res: ext_op_res,
};
static EXT_CRYPTO_VTBL: ICryptoPwVtbl = ICryptoPwVtbl {
    qi: ext_c_qi, add_ref: ext_c_add_ref, release: ext_c_release, get_pw: ext_c_get_pw,
};

impl ExtractCallback {
    pub fn into_raw(dest: PathBuf, paths: Vec<(String, bool)>, password: Option<String>, overwrite: bool) -> *mut ExtractCallback {
        Box::into_raw(Box::new(Self {
            vtbl_main: &EXT_MAIN_VTBL,
            vtbl_crypto: &EXT_CRYPTO_VTBL,
            refs: AtomicU32::new(1),
            dest, paths, password, overwrite,
            password_asked: false, last_op_res: OP_RES_OK, any_error: None,
        }))
    }
}

unsafe fn ext_from_crypto(p: *mut c_void) -> *mut ExtractCallback { (p as *mut u8).sub(8) as *mut ExtractCallback }
unsafe extern "system" fn ext_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_IPROGRESS || g == IID_IARCHIVE_EXTRACT_CB {
        ext_add_ref(this); *out = this; S_OK
    } else if g == IID_ICRYPTO_GET_TEXT_PW {
        ext_add_ref(this); *out = (this as *mut u8).add(8) as *mut c_void; S_OK
    } else { *out = ptr::null_mut(); E_NOINTERFACE }
}
unsafe extern "system" fn ext_add_ref(this: *mut c_void) -> u32 { (*(this as *mut ExtractCallback)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn ext_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut ExtractCallback)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut ExtractCallback)); }
    prev - 1
}
unsafe extern "system" fn prog_total(_: *mut c_void, _: u64) -> HRESULT { S_OK }
unsafe extern "system" fn prog_comp(_: *mut c_void, _: *const u64) -> HRESULT { S_OK }
unsafe extern "system" fn ext_prep(_: *mut c_void, _: i32) -> HRESULT { S_OK }
unsafe extern "system" fn ext_op_res(this: *mut c_void, res: i32) -> HRESULT {
    let s = &mut *(this as *mut ExtractCallback);
    s.last_op_res = res;
    if res != OP_RES_OK && s.any_error.is_none() { s.any_error = Some(res); }
    S_OK
}
unsafe extern "system" fn ext_get_stream(this: *mut c_void, idx: u32, out_stream: *mut *mut c_void, mode: i32) -> HRESULT {
    *out_stream = ptr::null_mut();
    if mode != ASK_MODE_EXTRACT { return S_OK; }
    let s = &mut *(this as *mut ExtractCallback);
    let Some((raw_path, is_dir)) = s.paths.get(idx as usize) else { return S_OK; };
    let Ok(rel) = sanitize_extract_relative_path(raw_path) else { return E_FAIL; };
    let target = s.dest.join(rel);
    if *is_dir { let _ = fs::create_dir_all(&target); return S_OK; }
    if let Some(parent) = target.parent() {
        if fs::create_dir_all(parent).is_err() { return E_FAIL; }
    }
    if !s.overwrite && target.exists() { return S_OK; }
    match File::create(&target) {
        Ok(f) => { *out_stream = FileOutStream::into_raw(f); S_OK }
        Err(_) => E_FAIL,
    }
}
unsafe extern "system" fn ext_c_qi(p: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT { ext_qi(ext_from_crypto(p) as *mut c_void, iid, out) }
unsafe extern "system" fn ext_c_add_ref(p: *mut c_void) -> u32 { ext_add_ref(ext_from_crypto(p) as *mut c_void) }
unsafe extern "system" fn ext_c_release(p: *mut c_void) -> u32 { ext_release(ext_from_crypto(p) as *mut c_void) }
unsafe extern "system" fn ext_c_get_pw(p: *mut c_void, out_pw: *mut *mut u16) -> HRESULT {
    let s = &mut *ext_from_crypto(p);
    s.password_asked = true;
    match &s.password {
        Some(pw) => { *out_pw = alloc_bstr(pw); S_OK }
        None => { *out_pw = ptr::null_mut(); E_ABORT }
    }
}
// ---------- IArchiveUpdateCallback + ICryptoGetTextPassword2 ----------
pub struct UpdateItem {
    pub archive_path: String,
    pub disk_path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub mtime_ft: u64,
}

#[repr(C)]
struct IUpdateCbVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set_total: unsafe extern "system" fn(*mut c_void, u64) -> HRESULT,
    set_completed: unsafe extern "system" fn(*mut c_void, *const u64) -> HRESULT,
    get_update_info: unsafe extern "system" fn(*mut c_void, u32, *mut i32, *mut i32, *mut u32) -> HRESULT,
    get_property: unsafe extern "system" fn(*mut c_void, u32, u32, *mut RawPropVariant) -> HRESULT,
    get_stream: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    set_op_res: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
}

#[repr(C)]
pub struct UpdateCallback {
    vtbl_main: *const IUpdateCbVtbl,
    vtbl_crypto2: *const ICryptoPw2Vtbl,
    refs: AtomicU32,
    items: Vec<UpdateItem>,
    password: Option<String>,
}
static UPD_MAIN_VTBL: IUpdateCbVtbl = IUpdateCbVtbl {
    qi: upd_qi, add_ref: upd_add_ref, release: upd_release,
    set_total: prog_total, set_completed: prog_comp,
    get_update_info: upd_info, get_property: upd_prop, get_stream: upd_stream, set_op_res: upd_op_res,
};
static UPD_CRYPTO2_VTBL: ICryptoPw2Vtbl = ICryptoPw2Vtbl {
    qi: upd_c_qi, add_ref: upd_c_add_ref, release: upd_c_release, get_pw2: upd_c_get_pw2,
};

impl UpdateCallback {
    pub fn len_items(&self) -> u32 { self.items.len() as u32 }
    pub fn into_raw(items: Vec<UpdateItem>, password: Option<String>) -> *mut UpdateCallback {
        Box::into_raw(Box::new(Self {
            vtbl_main: &UPD_MAIN_VTBL,
            vtbl_crypto2: &UPD_CRYPTO2_VTBL,
            refs: AtomicU32::new(1),
            items, password,
        }))
    }
}

unsafe fn upd_from_crypto(p: *mut c_void) -> *mut UpdateCallback { (p as *mut u8).sub(8) as *mut UpdateCallback }
unsafe extern "system" fn upd_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_IPROGRESS || g == IID_IARCHIVE_UPDATE_CB {
        upd_add_ref(this); *out = this; S_OK
    } else if g == IID_ICRYPTO_GET_TEXT_PW2 {
        upd_add_ref(this); *out = (this as *mut u8).add(8) as *mut c_void; S_OK
    } else { *out = ptr::null_mut(); E_NOINTERFACE }
}
unsafe extern "system" fn upd_add_ref(this: *mut c_void) -> u32 { (*(this as *mut UpdateCallback)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn upd_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut UpdateCallback)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut UpdateCallback)); }
    prev - 1
}
unsafe extern "system" fn upd_info(_: *mut c_void, _: u32, new_data: *mut i32, new_props: *mut i32, idx_in_arc: *mut u32) -> HRESULT {
    if !new_data.is_null() { *new_data = 1; }
    if !new_props.is_null() { *new_props = 1; }
    if !idx_in_arc.is_null() { *idx_in_arc = u32::MAX; }
    S_OK
}
unsafe extern "system" fn upd_prop(this: *mut c_void, idx: u32, prop_id: u32, val: *mut RawPropVariant) -> HRESULT {
    let s = &*(this as *mut UpdateCallback);
    let Some(item) = s.items.get(idx as usize) else { return E_FAIL; };
    let prop = match prop_id {
        KPID_PATH => RawPropVariant::from_bstr(&item.archive_path),
        KPID_IS_DIR => RawPropVariant::from_bool(item.is_dir),
        KPID_SIZE => RawPropVariant::from_u64(if item.is_dir { 0 } else { item.size }),
        KPID_ATTRIB => RawPropVariant::from_u32(if item.is_dir { 0x10 } else { 0x20 }),
        KPID_MTIME => RawPropVariant::from_filetime(item.mtime_ft),
        KPID_IS_ANTI => RawPropVariant::from_bool(false),
        _ => RawPropVariant::default(),
    };
    ptr::write(val, prop);
    S_OK
}
unsafe extern "system" fn upd_stream(this: *mut c_void, idx: u32, in_stream: *mut *mut c_void) -> HRESULT {
    *in_stream = ptr::null_mut();
    let s = &*(this as *mut UpdateCallback);
    let Some(item) = s.items.get(idx as usize) else { return E_FAIL; };
    if item.is_dir { return S_OK; }
    match File::open(&item.disk_path) {
        Ok(f) => { *in_stream = FileInStream::into_raw(f); S_OK }
        Err(_) => E_FAIL,
    }
}
unsafe extern "system" fn upd_op_res(_: *mut c_void, _: i32) -> HRESULT { S_OK }
unsafe extern "system" fn upd_c_qi(p: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT { upd_qi(upd_from_crypto(p) as *mut c_void, iid, out) }
unsafe extern "system" fn upd_c_add_ref(p: *mut c_void) -> u32 { upd_add_ref(upd_from_crypto(p) as *mut c_void) }
unsafe extern "system" fn upd_c_release(p: *mut c_void) -> u32 { upd_release(upd_from_crypto(p) as *mut c_void) }
unsafe extern "system" fn upd_c_get_pw2(p: *mut c_void, defined: *mut i32, out_pw: *mut *mut u16) -> HRESULT {
    let s = &*upd_from_crypto(p);
    match &s.password {
        Some(pw) if !pw.is_empty() => { *defined = 1; *out_pw = alloc_bstr(pw); S_OK }
        _ => { *defined = 0; *out_pw = ptr::null_mut(); S_OK }
    }
}