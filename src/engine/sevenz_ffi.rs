use crate::core::error::{BzipError, BzipResult};
use crate::core::model::ArchiveFormat;
use libloading::Library;
use std::ffi::c_void;
use std::path::Path;
use windows::core::{GUID, HRESULT};

#[link(name = "oleaut32")]
extern "system" {
    pub fn SysAllocStringLen(str_in: *const u16, ui: u32) -> *mut u16;
    pub fn SysFreeString(bstr: *mut u16);
    pub fn SysStringLen(bstr: *const u16) -> u32;
}

pub const S_OK: HRESULT = HRESULT(0);
pub const E_NOINTERFACE: HRESULT = HRESULT(0x8000_4002u32 as i32);
pub const E_ABORT: HRESULT = HRESULT(0x8000_4004u32 as i32);
pub const E_FAIL: HRESULT = HRESULT(0x8000_4005u32 as i32);

pub const VT_EMPTY: u16 = 0;
pub const VT_BSTR: u16 = 8;
pub const VT_BOOL: u16 = 11;
pub const VT_UI4: u16 = 19;
pub const VT_UI8: u16 = 21;
pub const VT_FILETIME: u16 = 64;

pub const KPID_PATH: u32 = 3;
pub const KPID_IS_DIR: u32 = 6;
pub const KPID_SIZE: u32 = 7;
pub const KPID_PACK_SIZE: u32 = 8;
pub const KPID_ATTRIB: u32 = 9;
pub const KPID_MTIME: u32 = 12;
pub const KPID_SOLID: u32 = 13;
pub const KPID_ENCRYPTED: u32 = 15;
pub const KPID_CRC: u32 = 19;
pub const KPID_IS_ANTI: u32 = 21;

pub const ASK_MODE_EXTRACT: i32 = 0;
pub const ASK_MODE_TEST: i32 = 1;
pub const OP_RES_OK: i32 = 0;
pub const OP_RES_DATA_ERROR: i32 = 2;
pub const OP_RES_CRC_ERROR: i32 = 3;
pub const OP_RES_WRONG_PASSWORD: i32 = 9;

pub const IID_IUNKNOWN: GUID = GUID::from_values(0x0000_0000, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
pub const IID_IPROGRESS: GUID = sz_iid(0x00, 0x05);
pub const IID_ISEQ_IN_STREAM: GUID = sz_iid(0x03, 0x01);
pub const IID_ISEQ_OUT_STREAM: GUID = sz_iid(0x03, 0x02);
pub const IID_IIN_STREAM: GUID = sz_iid(0x03, 0x03);
pub const IID_IOUT_STREAM: GUID = sz_iid(0x03, 0x04);
pub const IID_ICRYPTO_GET_TEXT_PW: GUID = sz_iid(0x05, 0x10);
pub const IID_ICRYPTO_GET_TEXT_PW2: GUID = sz_iid(0x05, 0x11);
pub const IID_ISET_PROPERTIES: GUID = sz_iid(0x06, 0x03);
pub const IID_IARCHIVE_OPEN_CB: GUID = sz_iid(0x06, 0x10);
pub const IID_IARCHIVE_EXTRACT_CB: GUID = sz_iid(0x06, 0x20);
pub const IID_IIN_ARCHIVE: GUID = sz_iid(0x06, 0x60);
pub const IID_IARCHIVE_UPDATE_CB: GUID = sz_iid(0x06, 0x80);
pub const IID_IOUT_ARCHIVE: GUID = sz_iid(0x06, 0xA0);

pub const fn sz_iid(group: u8, sub: u8) -> GUID {
    GUID::from_values(0x2317_0F69, 0x40C1, 0x278A, [0x00, 0x00, 0x00, group, 0x00, sub, 0x00, 0x00])
}
pub const fn sz_clsid(format_id: u8) -> GUID {
    GUID::from_values(0x2317_0F69, 0x40C1, 0x278A, [0x10, 0x00, 0x00, 0x01, 0x10, format_id, 0x00, 0x00])
}

pub const FMT_ZIP: u8 = 0x01;
pub const FMT_BZIP2: u8 = 0x02;
pub const FMT_RAR: u8 = 0x03;
pub const FMT_7Z: u8 = 0x07;
pub const FMT_CAB: u8 = 0x08;
pub const FMT_NSIS: u8 = 0x09;
pub const FMT_XZ: u8 = 0x0C;
pub const FMT_RAR5: u8 = 0xCC;
pub const FMT_PE: u8 = 0xDD;
pub const FMT_COMPOUND: u8 = 0xE5;
pub const FMT_ISO: u8 = 0xE7;
pub const FMT_TAR: u8 = 0xEE;
pub const FMT_GZIP: u8 = 0xEF;

pub fn candidate_format_ids(path: &Path) -> Vec<u8> {
    match path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str() {
        "zip" | "jar" | "docx" | "xlsx" | "apk" => vec![FMT_ZIP, FMT_7Z],
        "7z" => vec![FMT_7Z, FMT_ZIP],
        "exe" => vec![FMT_7Z, FMT_ZIP, FMT_NSIS, FMT_CAB, FMT_RAR5, FMT_RAR, FMT_PE],
        "msi" => vec![FMT_COMPOUND, FMT_CAB],
        "cab" => vec![FMT_CAB],
        "tar" => vec![FMT_TAR],
        "gz" | "tgz" => vec![FMT_GZIP],
        "bz2" => vec![FMT_BZIP2],
        "xz" => vec![FMT_XZ],
        "iso" => vec![FMT_ISO],
        "rar" => vec![FMT_RAR5, FMT_RAR],
        _ => vec![FMT_7Z, FMT_ZIP, FMT_RAR5, FMT_RAR, FMT_TAR, FMT_GZIP, FMT_CAB],
    }
}

pub fn id_to_format(id: u8) -> ArchiveFormat {
    match id {
        FMT_ZIP => ArchiveFormat::Zip, FMT_7Z => ArchiveFormat::SevenZ,
        FMT_RAR | FMT_RAR5 => ArchiveFormat::Rar, FMT_NSIS => ArchiveFormat::Nsis,
        FMT_COMPOUND => ArchiveFormat::Msi, FMT_CAB => ArchiveFormat::Cab,
        FMT_TAR => ArchiveFormat::Tar, FMT_GZIP => ArchiveFormat::Gzip,
        FMT_BZIP2 => ArchiveFormat::Bzip2, FMT_XZ => ArchiveFormat::Xz,
        FMT_ISO => ArchiveFormat::Iso, FMT_PE => ArchiveFormat::SfxExe,
        other => ArchiveFormat::Other(format!("0x{other:02X}")),
    }
}

pub fn format_to_id(fmt: &ArchiveFormat) -> u8 {
    match fmt {
        ArchiveFormat::Zip => FMT_ZIP, ArchiveFormat::SevenZ => FMT_7Z,
        ArchiveFormat::Rar => FMT_RAR5, ArchiveFormat::Nsis => FMT_NSIS,
        ArchiveFormat::Msi => FMT_COMPOUND, ArchiveFormat::Cab => FMT_CAB,
        ArchiveFormat::Tar => FMT_TAR, ArchiveFormat::Gzip => FMT_GZIP,
        ArchiveFormat::Bzip2 => FMT_BZIP2, ArchiveFormat::Xz => FMT_XZ,
        ArchiveFormat::Iso => FMT_ISO, ArchiveFormat::SfxExe => FMT_PE,
        ArchiveFormat::Other(_) => FMT_7Z,
    }
}

#[repr(C)]
pub struct RawPropVariant {
    pub vt: u16, pub r1: u16, pub r2: u16, pub r3: u16,
    pub data: u64,
    pub data2: u64,
}

impl Default for RawPropVariant {
    fn default() -> Self { Self { vt: VT_EMPTY, r1: 0, r2: 0, r3: 0, data: 0, data2: 0 } }
}

impl RawPropVariant {
    pub fn from_bool(v: bool) -> Self { Self { vt: VT_BOOL, data: if v { 0xFFFF } else { 0 }, ..Default::default() } }
    pub fn from_u32(v: u32) -> Self { Self { vt: VT_UI4, data: u64::from(v), ..Default::default() } }
    pub fn from_u64(v: u64) -> Self { Self { vt: VT_UI8, data: v, ..Default::default() } }
    pub fn from_filetime(ft: u64) -> Self { Self { vt: VT_FILETIME, data: ft, ..Default::default() } }
    pub fn from_bstr(s: &str) -> Self { Self { vt: VT_BSTR, data: alloc_bstr(s) as u64, ..Default::default() } }

    pub fn as_bool(&self) -> Option<bool> { (self.vt == VT_BOOL).then(|| (self.data as u16) != 0) }
    pub fn as_u64(&self) -> Option<u64> {
        match self.vt {
            VT_UI8 | VT_FILETIME => Some(self.data),
            VT_UI4 => Some(self.data & 0xFFFF_FFFF),
            _ => None,
        }
    }
    pub fn as_string(&self) -> Option<String> {
        if self.vt != VT_BSTR || self.data == 0 { return None; }
        unsafe {
            let ptr = self.data as *const u16;
            let len = SysStringLen(ptr) as usize;
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)))
        }
    }
    pub fn clear(&mut self) {
        if self.vt == VT_BSTR && self.data != 0 { unsafe { SysFreeString(self.data as *mut u16) }; }
        self.vt = VT_EMPTY; self.r1 = 0; self.r2 = 0; self.r3 = 0; self.data = 0; self.data2 = 0;
    }
}

impl Drop for RawPropVariant {
    fn drop(&mut self) { self.clear(); }
}

pub fn alloc_bstr(s: &str) -> *mut u16 {
    let wide: Vec<u16> = s.encode_utf16().collect();
    unsafe { SysAllocStringLen(wide.as_ptr(), wide.len() as u32) }
}

#[repr(C)]
pub struct IInArchiveVtbl {
    pub query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub open: unsafe extern "system" fn(*mut c_void, *mut c_void, *const u64, *mut c_void) -> HRESULT,
    pub close: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pub get_number_of_items: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    pub get_property: unsafe extern "system" fn(*mut c_void, u32, u32, *mut RawPropVariant) -> HRESULT,
    pub extract: unsafe extern "system" fn(*mut c_void, *const u32, u32, i32, *mut c_void) -> HRESULT,
    pub get_archive_property: unsafe extern "system" fn(*mut c_void, u32, *mut RawPropVariant) -> HRESULT,
}

#[repr(C)]
pub struct IOutArchiveVtbl {
    pub query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub update_items: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut c_void) -> HRESULT,
    pub get_file_time_type: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
}

#[repr(C)]
pub struct ISetPropertiesVtbl {
    pub query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub set_properties: unsafe extern "system" fn(*mut c_void, *const *const u16, *const RawPropVariant, u32) -> HRESULT,
}

type CreateObjectFn = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;

pub struct SevenZLib {
    _lib: Library,
    create_object: CreateObjectFn,
}

unsafe impl Send for SevenZLib {}
unsafe impl Sync for SevenZLib {}

impl SevenZLib {
    pub fn load(dll_path: &Path) -> BzipResult<Self> {
        unsafe {
            let lib = Library::new(dll_path)
                .map_err(|e| BzipError::EngineLoad(format!("7z.dll ({}): {e}", dll_path.display())))?;
            let create_object = *lib
                .get::<CreateObjectFn>(b"CreateObject\0")
                .map_err(|e| BzipError::EngineLoad(format!("CreateObject missing: {e}")))?;
            Ok(Self { _lib: lib, create_object })
        }
    }

    pub unsafe fn create_in_archive(&self, format_id: u8) -> BzipResult<*mut c_void> {
        let clsid = sz_clsid(format_id);
        let mut out: *mut c_void = std::ptr::null_mut();
        let hr = (self.create_object)(&clsid, &IID_IIN_ARCHIVE, &mut out);
        if hr == S_OK && !out.is_null() { Ok(out) }
        else { Err(BzipError::ArchiveFormat(format!("7z.dll CreateObject(in=0x{format_id:02X}) hr=0x{:08X}", hr.0))) }
    }

    pub unsafe fn create_out_archive(&self, format_id: u8) -> BzipResult<*mut c_void> {
        let clsid = sz_clsid(format_id);
        let mut out: *mut c_void = std::ptr::null_mut();
        let hr = (self.create_object)(&clsid, &IID_IOUT_ARCHIVE, &mut out);
        if hr == S_OK && !out.is_null() { Ok(out) }
        else { Err(BzipError::ArchiveFormat(format!("7z.dll CreateObject(out=0x{format_id:02X}) hr=0x{:08X}", hr.0))) }
    }
}