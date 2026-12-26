use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{GUID, HRESULT};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_HDROP_ID: u16 = 15;
const TYMED_HGLOBAL_ID: u32 = 1;
const DVASPECT_CONTENT_ID: u32 = 1;
const DATADIR_GET_ID: u32 = 1;
const DROPEFFECT_COPY_ID: u32 = 1;
const MK_LBUTTON_ID: u32 = 0x0001;

const S_OK: HRESULT = HRESULT(0);
const S_FALSE: HRESULT = HRESULT(1);
const E_NOTIMPL: HRESULT = HRESULT(0x8000_4001u32 as i32);
const E_NOINTERFACE: HRESULT = HRESULT(0x8000_4002u32 as i32);
const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057u32 as i32);
const E_OUTOFMEMORY: HRESULT = HRESULT(0x8007_000Eu32 as i32);
const DV_E_FORMATETC: HRESULT = HRESULT(0x8004_0064u32 as i32);
const OLE_E_ADVISENOTSUPPORTED: HRESULT = HRESULT(0x8004_0003u32 as i32);
const DRAGDROP_S_DROP: HRESULT = HRESULT(0x0004_0100);
const DRAGDROP_S_CANCEL: HRESULT = HRESULT(0x0004_0101);
const DRAGDROP_S_USEDEFAULTCURSORS: HRESULT = HRESULT(0x0004_0102);

const IID_IUNKNOWN: GUID = GUID::from_values(0x0000_0000, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
const IID_IDATAOBJECT: GUID = GUID::from_values(0x0000_010E, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
const IID_IDROPSOURCE: GUID = GUID::from_values(0x0000_0121, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
const IID_IENUMFORMATETC: GUID = GUID::from_values(0x0000_0103, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);

#[link(name = "ole32")]
extern "system" {
    fn DoDragDrop(p_data_obj: *mut c_void, p_drop_source: *mut c_void, dw_ok_effects: u32, pdw_effect: *mut u32) -> HRESULT;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawFormatEtc { pub cf_format: u16, pub ptd: *mut c_void, pub dw_aspect: u32, pub lindex: i32, pub tymed: u32 }

#[repr(C)]
pub struct RawStgMedium { pub tymed: u32, pub hglobal: *mut c_void, pub punk_for_release: *mut c_void }

#[repr(C)]
struct RawDropFiles { p_files: u32, pt_x: i32, pt_y: i32, f_nc: i32, f_wide: i32 }

/// Builds a Windows UTF-16 `DROPFILES` byte buffer (`CF_HDROP`) supporting Persian paths.
pub fn build_hdrop_bytes(paths: &[PathBuf]) -> Vec<u8> {
    let hdr_size = std::mem::size_of::<RawDropFiles>();
    let mut wide_chars: Vec<u16> = Vec::new();
    for p in paths {
        wide_chars.extend(p.as_os_str().encode_wide());
        wide_chars.push(0);
    }
    wide_chars.push(0); // Double-null terminator

    let hdr = RawDropFiles { p_files: hdr_size as u32, pt_x: 0, pt_y: 0, f_nc: 0, f_wide: 1 };
    let mut out = Vec::with_capacity(hdr_size + wide_chars.len() * 2);
    let hdr_bytes = unsafe { std::slice::from_raw_parts(&hdr as *const RawDropFiles as *const u8, hdr_size) };
    out.extend_from_slice(hdr_bytes);
    for ch in wide_chars {
        out.extend_from_slice(&ch.to_le_bytes());
    }
    out
}

pub fn alloc_hdrop_hglobal(paths: &[PathBuf]) -> Option<*mut c_void> {
    let bytes = build_hdrop_bytes(paths);
    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let dst = GlobalLock(hmem) as *mut u8;
        if dst.is_null() { return None; }
        ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
        let _ = GlobalUnlock(hmem);
        Some(hmem.0)
    }
}

/// Initiates an authentic Windows OLE `DoDragDrop` operation (`CF_HDROP`, `DROPEFFECT_COPY`)
/// so files can be dropped directly into Rhino, Photoshop, Explorer, or any Windows app.
pub fn start_file_drag(paths: Vec<PathBuf>) -> bool {
    if paths.is_empty() { return false; }
    let data_obj = FileDataObject::into_raw(paths);
    let drop_src = FileDropSource::into_raw();
    let mut effect = 0u32;
    let hr = unsafe { DoDragDrop(data_obj, drop_src, DROPEFFECT_COPY_ID, &mut effect) };
    unsafe {
        let do_vtbl = &*(*(data_obj as *mut *const IDataObjectVtbl));
        (do_vtbl.release)(data_obj);
        let ds_vtbl = &*(*(drop_src as *mut *const IDropSourceVtbl));
        (ds_vtbl.release)(drop_src);
    }
    hr == DRAGDROP_S_DROP && effect != 0
}

// ---------- IEnumFORMATETC ----------
#[repr(C)]
struct IEnumFormatEtcVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    next: unsafe extern "system" fn(*mut c_void, u32, *mut RawFormatEtc, *mut u32) -> HRESULT,
    skip: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
    reset: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    clone: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct SingleFormatEnum { vtbl: *const IEnumFormatEtcVtbl, refs: AtomicU32, index: u32 }

static ENUM_VTBL: IEnumFormatEtcVtbl = IEnumFormatEtcVtbl {
    qi: ef_qi, add_ref: ef_add_ref, release: ef_release,
    next: ef_next, skip: ef_skip, reset: ef_reset, clone: ef_clone,
};

fn hdrop_formatetc() -> RawFormatEtc {
    RawFormatEtc { cf_format: CF_HDROP_ID, ptd: ptr::null_mut(), dw_aspect: DVASPECT_CONTENT_ID, lindex: -1, tymed: TYMED_HGLOBAL_ID }
}

impl SingleFormatEnum {
    fn into_raw(index: u32) -> *mut c_void {
        Box::into_raw(Box::new(Self { vtbl: &ENUM_VTBL, refs: AtomicU32::new(1), index })) as *mut c_void
    }
}

unsafe extern "system" fn ef_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_IENUMFORMATETC { ef_add_ref(this); *out = this; S_OK }
    else { *out = ptr::null_mut(); E_NOINTERFACE }
}
unsafe extern "system" fn ef_add_ref(this: *mut c_void) -> u32 { (*(this as *mut SingleFormatEnum)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn ef_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut SingleFormatEnum)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut SingleFormatEnum)); }
    prev - 1
}
unsafe extern "system" fn ef_next(this: *mut c_void, celt: u32, rgelt: *mut RawFormatEtc, fetched: *mut u32) -> HRESULT {
    if rgelt.is_null() { return E_INVALIDARG; }
    let s = &mut *(this as *mut SingleFormatEnum);
    if celt >= 1 && s.index == 0 {
        *rgelt = hdrop_formatetc();
        s.index = 1;
        if !fetched.is_null() { *fetched = 1; }
        if celt == 1 { S_OK } else { S_FALSE }
    } else {
        if !fetched.is_null() { *fetched = 0; }
        S_FALSE
    }
}
unsafe extern "system" fn ef_skip(this: *mut c_void, celt: u32) -> HRESULT {
    let s = &mut *(this as *mut SingleFormatEnum);
    s.index = s.index.saturating_add(celt).min(1);
    if s.index == 0 { S_OK } else { S_FALSE }
}
unsafe extern "system" fn ef_reset(this: *mut c_void) -> HRESULT { (*(this as *mut SingleFormatEnum)).index = 0; S_OK }
unsafe extern "system" fn ef_clone(this: *mut c_void, out: *mut *mut c_void) -> HRESULT {
    *out = SingleFormatEnum::into_raw((*(this as *mut SingleFormatEnum)).index);
    S_OK
}

// ---------- IDataObject ----------
#[repr(C)]
pub struct IDataObjectVtbl {
    pub qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub get_data: unsafe extern "system" fn(*mut c_void, *const RawFormatEtc, *mut RawStgMedium) -> HRESULT,
    pub get_data_here: unsafe extern "system" fn(*mut c_void, *const RawFormatEtc, *mut RawStgMedium) -> HRESULT,
    pub query_get_data: unsafe extern "system" fn(*mut c_void, *const RawFormatEtc) -> HRESULT,
    pub get_canonical: unsafe extern "system" fn(*mut c_void, *const RawFormatEtc, *mut RawFormatEtc) -> HRESULT,
    pub set_data: unsafe extern "system" fn(*mut c_void, *const RawFormatEtc, *const RawStgMedium, i32) -> HRESULT,
    pub enum_format_etc: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    pub d_advise: unsafe extern "system" fn(*mut c_void, *const RawFormatEtc, u32, *mut c_void, *mut u32) -> HRESULT,
    pub d_unadvise: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
    pub enum_d_advise: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct FileDataObject {
    vtbl: *const IDataObjectVtbl,
    refs: AtomicU32,
    paths: Vec<PathBuf>,
}

static DATA_OBJ_VTBL: IDataObjectVtbl = IDataObjectVtbl {
    qi: do_qi, add_ref: do_add_ref, release: do_release,
    get_data: do_get_data, get_data_here: do_not_impl_2, query_get_data: do_query_get_data,
    get_canonical: do_canonical, set_data: do_set_data, enum_format_etc: do_enum_fmt,
    d_advise: do_advise, d_unadvise: do_unadvise, enum_d_advise: do_enum_advise,
};

impl FileDataObject {
    pub fn into_raw(paths: Vec<PathBuf>) -> *mut c_void {
        Box::into_raw(Box::new(Self { vtbl: &DATA_OBJ_VTBL, refs: AtomicU32::new(1), paths })) as *mut c_void
    }
}

fn is_hdrop_request(f: &RawFormatEtc) -> bool {
    f.cf_format == CF_HDROP_ID && (f.tymed & TYMED_HGLOBAL_ID) != 0 && (f.dw_aspect & DVASPECT_CONTENT_ID) != 0
}

unsafe extern "system" fn do_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_IDATAOBJECT { do_add_ref(this); *out = this; S_OK }
    else { *out = ptr::null_mut(); E_NOINTERFACE }
}
unsafe extern "system" fn do_add_ref(this: *mut c_void) -> u32 { (*(this as *mut FileDataObject)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn do_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut FileDataObject)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut FileDataObject)); }
    prev - 1
}
unsafe extern "system" fn do_query_get_data(_: *mut c_void, fmt: *const RawFormatEtc) -> HRESULT {
    if fmt.is_null() { return E_INVALIDARG; }
    if is_hdrop_request(&*fmt) { S_OK } else { DV_E_FORMATETC }
}
unsafe extern "system" fn do_get_data(this: *mut c_void, fmt: *const RawFormatEtc, med: *mut RawStgMedium) -> HRESULT {
    if fmt.is_null() || med.is_null() { return E_INVALIDARG; }
    if !is_hdrop_request(&*fmt) { return DV_E_FORMATETC; }
    let s = &*(this as *mut FileDataObject);
    let Some(hglobal) = alloc_hdrop_hglobal(&s.paths) else { return E_OUTOFMEMORY; };
    *med = RawStgMedium { tymed: TYMED_HGLOBAL_ID, hglobal, punk_for_release: ptr::null_mut() };
    S_OK
}
unsafe extern "system" fn do_not_impl_2(_: *mut c_void, _: *const RawFormatEtc, _: *mut RawStgMedium) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn do_canonical(_: *mut c_void, _: *const RawFormatEtc, out: *mut RawFormatEtc) -> HRESULT {
    if !out.is_null() { (*out).ptd = ptr::null_mut(); }
    HRESULT(0x0004_0130) // DATA_S_SAMEFORMATETC
}
unsafe extern "system" fn do_set_data(_: *mut c_void, _: *const RawFormatEtc, _: *const RawStgMedium, _: i32) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn do_enum_fmt(_: *mut c_void, dir: u32, out: *mut *mut c_void) -> HRESULT {
    if out.is_null() { return E_INVALIDARG; }
    if dir == DATADIR_GET_ID { *out = SingleFormatEnum::into_raw(0); S_OK } else { *out = ptr::null_mut(); E_NOTIMPL }
}
unsafe extern "system" fn do_advise(_: *mut c_void, _: *const RawFormatEtc, _: u32, _: *mut c_void, _: *mut u32) -> HRESULT { OLE_E_ADVISENOTSUPPORTED }
unsafe extern "system" fn do_unadvise(_: *mut c_void, _: u32) -> HRESULT { OLE_E_ADVISENOTSUPPORTED }
unsafe extern "system" fn do_enum_advise(_: *mut c_void, out: *mut *mut c_void) -> HRESULT { if !out.is_null() { *out = ptr::null_mut(); } OLE_E_ADVISENOTSUPPORTED }

// ---------- IDropSource ----------
#[repr(C)]
struct IDropSourceVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    query_continue: unsafe extern "system" fn(*mut c_void, i32, u32) -> HRESULT,
    give_feedback: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
}

#[repr(C)]
struct FileDropSource { vtbl: *const IDropSourceVtbl, refs: AtomicU32 }

static DROP_SRC_VTBL: IDropSourceVtbl = IDropSourceVtbl {
    qi: ds_qi, add_ref: ds_add_ref, release: ds_release,
    query_continue: ds_query_continue, give_feedback: ds_give_feedback,
};

impl FileDropSource {
    fn into_raw() -> *mut c_void {
        Box::into_raw(Box::new(Self { vtbl: &DROP_SRC_VTBL, refs: AtomicU32::new(1) })) as *mut c_void
    }
}

unsafe extern "system" fn ds_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_IDROPSOURCE { ds_add_ref(this); *out = this; S_OK }
    else { *out = ptr::null_mut(); E_NOINTERFACE }
}
unsafe extern "system" fn ds_add_ref(this: *mut c_void) -> u32 { (*(this as *mut FileDropSource)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn ds_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut FileDropSource)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut FileDropSource)); }
    prev - 1
}
unsafe extern "system" fn ds_query_continue(_: *mut c_void, esc_pressed: i32, key_state: u32) -> HRESULT {
    if esc_pressed != 0 { DRAGDROP_S_CANCEL }
    else if (key_state & MK_LBUTTON_ID) == 0 { DRAGDROP_S_DROP }
    else { S_OK }
}
unsafe extern "system" fn ds_give_feedback(_: *mut c_void, _: u32) -> HRESULT { DRAGDROP_S_USEDEFAULTCURSORS }