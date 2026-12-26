use crate::engine::sevenz_ffi::*;
use std::ffi::c_void;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{GUID, HRESULT};

#[repr(C)]
struct IInStreamVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    read: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut u32) -> HRESULT,
    seek: unsafe extern "system" fn(*mut c_void, i64, u32, *mut u64) -> HRESULT,
}

#[repr(C)]
pub struct FileInStream {
    vtbl: *const IInStreamVtbl,
    refs: AtomicU32,
    file: File,
}

static IN_STREAM_VTBL: IInStreamVtbl = IInStreamVtbl {
    qi: in_qi, add_ref: in_add_ref, release: in_release, read: in_read, seek: in_seek,
};

impl FileInStream {
    pub fn into_raw(file: File) -> *mut c_void {
        Box::into_raw(Box::new(Self { vtbl: &IN_STREAM_VTBL, refs: AtomicU32::new(1), file })) as *mut c_void
    }
}

unsafe extern "system" fn in_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_ISEQ_IN_STREAM || g == IID_IIN_STREAM {
        in_add_ref(this);
        *out = this;
        S_OK
    } else {
        *out = std::ptr::null_mut();
        E_NOINTERFACE
    }
}
unsafe extern "system" fn in_add_ref(this: *mut c_void) -> u32 {
    (*(this as *mut FileInStream)).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn in_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut FileInStream)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut FileInStream)); }
    prev - 1
}
unsafe extern "system" fn in_read(this: *mut c_void, buf: *mut c_void, size: u32, processed: *mut u32) -> HRESULT {
    let s = &mut *(this as *mut FileInStream);
    let slice = std::slice::from_raw_parts_mut(buf as *mut u8, size as usize);
    match s.file.read(slice) {
        Ok(n) => { if !processed.is_null() { *processed = n as u32; } S_OK }
        Err(_) => E_FAIL,
    }
}
unsafe extern "system" fn in_seek(this: *mut c_void, off: i64, origin: u32, new_pos: *mut u64) -> HRESULT {
    let s = &mut *(this as *mut FileInStream);
    let pos = match origin {
        0 => SeekFrom::Start(off as u64),
        1 => SeekFrom::Current(off),
        2 => SeekFrom::End(off),
        _ => return E_FAIL,
    };
    match s.file.seek(pos) {
        Ok(p) => { if !new_pos.is_null() { *new_pos = p; } S_OK }
        Err(_) => E_FAIL,
    }
}

#[repr(C)]
struct IOutStreamVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    write: unsafe extern "system" fn(*mut c_void, *const c_void, u32, *mut u32) -> HRESULT,
    seek: unsafe extern "system" fn(*mut c_void, i64, u32, *mut u64) -> HRESULT,
    set_size: unsafe extern "system" fn(*mut c_void, u64) -> HRESULT,
}

#[repr(C)]
pub struct FileOutStream {
    vtbl: *const IOutStreamVtbl,
    refs: AtomicU32,
    file: File,
}

static OUT_STREAM_VTBL: IOutStreamVtbl = IOutStreamVtbl {
    qi: out_qi, add_ref: out_add_ref, release: out_release, write: out_write, seek: out_seek, set_size: out_set_size,
};

impl FileOutStream {
    pub fn into_raw(file: File) -> *mut c_void {
        Box::into_raw(Box::new(Self { vtbl: &OUT_STREAM_VTBL, refs: AtomicU32::new(1), file })) as *mut c_void
    }
}

unsafe extern "system" fn out_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    let g = *iid;
    if g == IID_IUNKNOWN || g == IID_ISEQ_OUT_STREAM || g == IID_IOUT_STREAM {
        out_add_ref(this);
        *out = this;
        S_OK
    } else {
        *out = std::ptr::null_mut();
        E_NOINTERFACE
    }
}
unsafe extern "system" fn out_add_ref(this: *mut c_void) -> u32 {
    (*(this as *mut FileOutStream)).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn out_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut FileOutStream)).refs.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 { drop(Box::from_raw(this as *mut FileOutStream)); }
    prev - 1
}
unsafe extern "system" fn out_write(this: *mut c_void, data: *const c_void, size: u32, processed: *mut u32) -> HRESULT {
    let s = &mut *(this as *mut FileOutStream);
    let slice = std::slice::from_raw_parts(data as *const u8, size as usize);
    match s.file.write(slice) {
        Ok(n) => { if !processed.is_null() { *processed = n as u32; } S_OK }
        Err(_) => E_FAIL,
    }
}
unsafe extern "system" fn out_seek(this: *mut c_void, off: i64, origin: u32, new_pos: *mut u64) -> HRESULT {
    let s = &mut *(this as *mut FileOutStream);
    let pos = match origin {
        0 => SeekFrom::Start(off as u64),
        1 => SeekFrom::Current(off),
        2 => SeekFrom::End(off),
        _ => return E_FAIL,
    };
    match s.file.seek(pos) {
        Ok(p) => { if !new_pos.is_null() { *new_pos = p; } S_OK }
        Err(_) => E_FAIL,
    }
}
unsafe extern "system" fn out_set_size(this: *mut c_void, new_size: u64) -> HRESULT {
    let s = &mut *(this as *mut FileOutStream);
    if s.file.set_len(new_size).is_ok() { S_OK } else { E_FAIL }
}