use crate::core::error::{BzipError, BzipResult};
use libloading::Library;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::sync::Mutex;

pub const ERAR_SUCCESS: i32 = 0;
pub const ERAR_END_ARCHIVE: i32 = 10;
pub const ERAR_BAD_DATA: i32 = 12;
pub const ERAR_BAD_ARCHIVE: i32 = 13;
pub const ERAR_UNKNOWN_FORMAT: i32 = 14;
pub const ERAR_EOPEN: i32 = 15;
pub const ERAR_MISSING_PASSWORD: i32 = 22;
pub const ERAR_BAD_PASSWORD: i32 = 24;

pub const RAR_OM_LIST: u32 = 0;
pub const RAR_OM_EXTRACT: u32 = 1;
pub const RAR_OM_LIST_INCSPLIT: u32 = 2;

pub const RAR_SKIP: i32 = 0;
pub const RAR_TEST: i32 = 1;
pub const RAR_EXTRACT: i32 = 2;

pub const RAR_VOL_ASK: isize = 0;
pub const RAR_VOL_NOTIFY: isize = 1;

pub const RHDF_ENCRYPTED: u32 = 0x04;
pub const RHDF_SOLID: u32 = 0x10;
pub const RHDF_DIRECTORY: u32 = 0x20;

pub const ROADF_SOLID: u32 = 0x0008;
pub const ROADF_ENCHEADERS: u32 = 0x0080;
pub const ROADOF_SHARED: u32 = 0x0002;

pub const UCM_CHANGEVOLUME: u32 = 0;
pub const UCM_PROCESSDATA: u32 = 1;
pub const UCM_NEEDPASSWORD: u32 = 2;
pub const UCM_CHANGEVOLUMEW: u32 = 3;
pub const UCM_NEEDPASSWORDW: u32 = 4;
pub const UCM_LARGEDICT: u32 = 5;

pub type UnrarCallback = unsafe extern "system" fn(msg: u32, user_data: isize, p1: isize, p2: isize) -> i32;

#[repr(C, packed(1))]
pub struct RarOpenArchiveDataEx {
    pub arc_name: *mut u8, pub arc_name_w: *mut u16,
    pub open_mode: u32, pub open_result: u32,
    pub cmt_buf: *mut u8, pub cmt_buf_size: u32, pub cmt_size: u32, pub cmt_state: u32,
    pub flags: u32, pub callback: Option<UnrarCallback>, pub user_data: isize,
    pub op_flags: u32, pub cmt_buf_w: *mut u16, pub mark_of_the_web: *mut u16,
    pub max_disk_write: u32, pub max_allocate: u32, pub max_runtime: u32,
    pub reserved: [u32; 20],
}

#[repr(C, packed(1))]
pub struct RarHeaderDataEx {
    pub arc_name: [u8; 1024], pub arc_name_w: [u16; 1024],
    pub file_name: [u8; 1024], pub file_name_w: [u16; 1024],
    pub flags: u32, pub pack_size: u32, pub pack_size_high: u32,
    pub unp_size: u32, pub unp_size_high: u32, pub host_os: u32,
    pub file_crc: u32, pub file_time: u32, pub unp_ver: u32, pub method: u32, pub file_attr: u32,
    pub cmt_buf: *mut u8, pub cmt_buf_size: u32, pub cmt_size: u32, pub cmt_state: u32,
    pub dict_size: u32, pub hash_type: u32, pub hash: [u8; 32],
    pub redir_type: u32, pub redir_name: *mut u16, pub redir_name_size: u32, pub dir_target: u32,
    pub mtime_low: u32, pub mtime_high: u32, pub ctime_low: u32, pub ctime_high: u32,
    pub atime_low: u32, pub atime_high: u32,
    pub arc_name_ex: *mut u16, pub arc_name_ex_size: u32,
    pub file_name_ex: *mut u16, pub file_name_ex_size: u32,
    pub reserved: [u32; 982],
}

impl RarOpenArchiveDataEx {
    pub fn zeroed() -> Self { unsafe { std::mem::zeroed() } }
}

impl RarHeaderDataEx {
    pub fn boxed_zeroed() -> Box<Self> { unsafe { Box::<Self>::new_zeroed().assume_init() } }
}

pub struct CallbackState {
    pub password: Option<String>,
    pub password_asked: bool,
    pub pw_attempts_for_item: u32,
    pub missing_volume: Option<String>,
}

pub unsafe extern "system" fn unrar_callback(msg: u32, user_data: isize, p1: isize, p2: isize) -> i32 {
    let state = &mut *(user_data as *mut CallbackState);
    match msg {
        UCM_NEEDPASSWORDW => {
            state.password_asked = true;
            if state.pw_attempts_for_item >= 1 { return -1; }
            state.pw_attempts_for_item += 1;
            let Some(ref pw) = state.password else { return -1; };
            let cap = p2 as usize;
            if cap == 0 || p1 == 0 { return -1; }
            let buf = std::slice::from_raw_parts_mut(p1 as *mut u16, cap);
            let wide: Vec<u16> = pw.encode_utf16().collect();
            let n = wide.len().min(cap - 1);
            buf[..n].copy_from_slice(&wide[..n]);
            buf[n] = 0;
            1
        }
        UCM_NEEDPASSWORD => {
            state.password_asked = true;
            if state.pw_attempts_for_item >= 1 { return -1; }
            state.pw_attempts_for_item += 1;
            let Some(ref pw) = state.password else { return -1; };
            let cap = p2 as usize;
            if cap == 0 || p1 == 0 { return -1; }
            let buf = std::slice::from_raw_parts_mut(p1 as *mut u8, cap);
            let bytes = pw.as_bytes();
            let n = bytes.len().min(cap - 1);
            buf[..n].copy_from_slice(&bytes[..n]);
            buf[n] = 0;
            1
        }
        UCM_CHANGEVOLUMEW => {
            if p2 == RAR_VOL_NOTIFY {
                1
            } else {
                if p1 != 0 {
                    let mut len = 0usize;
                    let ptr_w = p1 as *const u16;
                    while len < 1024 && *ptr_w.add(len) != 0 { len += 1; }
                    let vol = String::from_utf16_lossy(std::slice::from_raw_parts(ptr_w, len));
                    let name = Path::new(&vol).file_name().and_then(|s| s.to_str()).unwrap_or(&vol).to_owned();
                    state.missing_volume = Some(name);
                }
                -1
            }
        }
        UCM_CHANGEVOLUME => if p2 == RAR_VOL_NOTIFY { 1 } else { -1 },
        UCM_PROCESSDATA | UCM_LARGEDICT => 1,
        _ => 1,
    }
}

pub fn extract_wide_name(header: &RarHeaderDataEx) -> String {
    let raw: [u16; 1024] = unsafe { ptr::addr_of!(header.file_name_w).read_unaligned() };
    let len = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..len])
}

pub fn map_unrar_error(code: i32, cb: &CallbackState, had_password: bool) -> BzipError {
    if let Some(ref vol) = cb.missing_volume { return BzipError::MissingVolume(vol.clone()); }
    match code {
        ERAR_MISSING_PASSWORD => BzipError::PasswordRequired,
        ERAR_BAD_PASSWORD => BzipError::WrongPassword,
        ERAR_BAD_DATA if cb.password_asked => if had_password { BzipError::WrongPassword } else { BzipError::PasswordRequired },
        ERAR_UNKNOWN_FORMAT | ERAR_BAD_ARCHIVE => BzipError::ArchiveFormat(format!("Corrupted or unsupported RAR (code {code})")),
        ERAR_EOPEN => BzipError::ArchiveOpen("Cannot open archive or a required multi-part volume is missing".into()),
        other => BzipError::ArchiveOpen(format!("UnRAR error code {other}")),
    }
}

type OpenExFn = unsafe extern "system" fn(*mut RarOpenArchiveDataEx) -> *mut c_void;
type CloseFn = unsafe extern "system" fn(*mut c_void) -> i32;
type ReadHeaderExFn = unsafe extern "system" fn(*mut c_void, *mut RarHeaderDataEx) -> i32;
type ProcessFileWFn = unsafe extern "system" fn(*mut c_void, i32, *mut u16, *mut u16) -> i32;
type GetDllVersionFn = unsafe extern "system" fn() -> i32;

pub struct UnRarLib {
    _lib: Library,
    pub open_archive_ex: OpenExFn,
    pub close_archive: CloseFn,
    pub read_header_ex: ReadHeaderExFn,
    pub process_file_w: ProcessFileWFn,
    pub get_dll_version: GetDllVersionFn,
    pub call_lock: Mutex<()>,
}

unsafe impl Send for UnRarLib {}
unsafe impl Sync for UnRarLib {}

impl UnRarLib {
    pub fn load(dll_path: &Path) -> BzipResult<Self> {
        unsafe {
            let lib = Library::new(dll_path)
                .map_err(|e| BzipError::EngineLoad(format!("UnRAR64.dll ({}): {e}", dll_path.display())))?;
            let open_archive_ex = *lib.get::<OpenExFn>(b"RAROpenArchiveEx\0").map_err(|e| BzipError::EngineLoad(format!("RAROpenArchiveEx: {e}")))?;
            let close_archive = *lib.get::<CloseFn>(b"RARCloseArchive\0").map_err(|e| BzipError::EngineLoad(format!("RARCloseArchive: {e}")))?;
            let read_header_ex = *lib.get::<ReadHeaderExFn>(b"RARReadHeaderEx\0").map_err(|e| BzipError::EngineLoad(format!("RARReadHeaderEx: {e}")))?;
            let process_file_w = *lib.get::<ProcessFileWFn>(b"RARProcessFileW\0").map_err(|e| BzipError::EngineLoad(format!("RARProcessFileW: {e}")))?;
            let get_dll_version = *lib.get::<GetDllVersionFn>(b"RARGetDllVersion\0").map_err(|e| BzipError::EngineLoad(format!("RARGetDllVersion: {e}")))?;
            Ok(Self { _lib: lib, open_archive_ex, close_archive, read_header_ex, process_file_w, get_dll_version, call_lock: Mutex::new(()) })
        }
    }

    pub fn api_version(&self) -> i32 { unsafe { (self.get_dll_version)() } }
}