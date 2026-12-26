use crate::core::encoding::{sanitize_extract_relative_path, to_long_windows_path};
use crate::core::error::BzipResult;
use crate::core::model::*;
use crate::core::multiparts::find_archive_volumes;
use crate::engine::unrar_ffi::*;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::ptr;
use std::sync::Arc;

pub struct UnRarEngine {
    lib: Arc<UnRarLib>,
}

impl UnRarEngine {
    pub fn load(dll_path: &Path) -> BzipResult<Self> {
        Ok(Self { lib: Arc::new(UnRarLib::load(dll_path)?) })
    }

    pub fn api_version(&self) -> i32 { self.lib.api_version() }

    pub fn open_and_list(&self, path: &Path, password: Option<&str>) -> BzipResult<ArchiveSummary> {
        let _guard = self.lib.call_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut path_w = to_long_windows_path(path);
        let mut cb_state = Box::new(CallbackState {
            password: password.map(str::to_owned),
            password_asked: false, pw_attempts_for_item: 0, missing_volume: None,
        });

        let mut open_data = RarOpenArchiveDataEx::zeroed();
        open_data.arc_name_w = path_w.as_mut_ptr();
        open_data.open_mode = RAR_OM_LIST_INCSPLIT;
        open_data.op_flags = ROADOF_SHARED;
        open_data.callback = Some(unrar_callback);
        open_data.user_data = (&mut *cb_state as *mut CallbackState) as isize;

        let handle = unsafe { (self.lib.open_archive_ex)(&mut open_data) };
        if handle.is_null() {
            return Err(map_unrar_error(open_data.open_result as i32, &cb_state, password.is_some()));
        }

        let arc_flags = open_data.flags;
        let has_enc_headers = (arc_flags & ROADF_ENCHEADERS) != 0;
        let is_solid = (arc_flags & ROADF_SOLID) != 0;
        let mut header = RarHeaderDataEx::boxed_zeroed();
        let mut entries = Vec::new();
        let mut seen_names: HashSet<String> = HashSet::new();
        let mut idx = 0u32;

        loop {
            cb_state.pw_attempts_for_item = 0;
            let rh = unsafe { (self.lib.read_header_ex)(handle, &mut *header) };
            match rh {
                ERAR_SUCCESS => {
                    let h_flags = header.flags;
                    let name = extract_wide_name(&header);
                    if seen_names.insert(name.clone()) {
                        let size = (u64::from(header.unp_size_high) << 32) | u64::from(header.unp_size);
                        let packed = (u64::from(header.pack_size_high) << 32) | u64::from(header.pack_size);
                        let mtime = (u64::from(header.mtime_high) << 32) | u64::from(header.mtime_low);
                        entries.push(ArchiveEntry {
                            index: idx, path: name, size, packed_size: packed,
                            is_dir: (h_flags & RHDF_DIRECTORY) != 0,
                            is_encrypted: (h_flags & RHDF_ENCRYPTED) != 0 || has_enc_headers,
                            crc: Some(header.file_crc), modified_utc: (mtime != 0).then_some(mtime),
                        });
                    }
                    idx += 1;
                    let pr = unsafe { (self.lib.process_file_w)(handle, RAR_SKIP, ptr::null_mut(), ptr::null_mut()) };
                    if pr != ERAR_SUCCESS && pr != ERAR_END_ARCHIVE {
                        if cb_state.missing_volume.is_some() && !entries.is_empty() { break; }
                        unsafe { (self.lib.close_archive)(handle) };
                        return Err(map_unrar_error(pr, &cb_state, password.is_some()));
                    }
                }
                ERAR_END_ARCHIVE => break,
                err_code => {
                    if cb_state.missing_volume.is_some() && !entries.is_empty() { break; }
                    unsafe { (self.lib.close_archive)(handle) };
                    return Err(map_unrar_error(err_code, &cb_state, password.is_some()));
                }
            }
        }

        unsafe { (self.lib.close_archive)(handle) };
        let fmt = if path.extension().and_then(|s| s.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            ArchiveFormat::SfxExe
        } else {
            ArchiveFormat::Rar
        };
        let warning = cb_state.missing_volume.as_ref().map(|v| {
            format!("Incomplete multi-part archive — missing volume: {v} (all parts are required to extract)")
        });

        Ok(ArchiveSummary {
            path: path.to_path_buf(), format: fmt, engine: EngineKind::UnRar, entries, is_solid,
            has_encrypted_headers: has_enc_headers || cb_state.password_asked,
            active_password: if cb_state.password_asked { password.map(str::to_owned) } else { None },
            volumes: find_archive_volumes(path), warning,
        })
    }

    pub fn test_password(&self, path: &Path, password: &str) -> BzipResult<bool> {
        let _guard = self.lib.call_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut path_w = to_long_windows_path(path);
        let mut cb_state = Box::new(CallbackState {
            password: Some(password.to_owned()),
            password_asked: false, pw_attempts_for_item: 0, missing_volume: None,
        });

        let mut open_data = RarOpenArchiveDataEx::zeroed();
        open_data.arc_name_w = path_w.as_mut_ptr();
        open_data.open_mode = RAR_OM_EXTRACT;
        open_data.op_flags = ROADOF_SHARED;
        open_data.callback = Some(unrar_callback);
        open_data.user_data = (&mut *cb_state as *mut CallbackState) as isize;

        let handle = unsafe { (self.lib.open_archive_ex)(&mut open_data) };
        if handle.is_null() {
            return match open_data.open_result as i32 {
                ERAR_BAD_PASSWORD | ERAR_MISSING_PASSWORD | ERAR_BAD_DATA => Ok(false),
                code => Err(map_unrar_error(code, &cb_state, true)),
            };
        }

        let has_enc_headers = (open_data.flags & ROADF_ENCHEADERS) != 0;
        let mut header = RarHeaderDataEx::boxed_zeroed();
        let verified;

        loop {
            cb_state.pw_attempts_for_item = 0;
            let rh = unsafe { (self.lib.read_header_ex)(handle, &mut *header) };
            match rh {
                ERAR_SUCCESS => {
                    let h_flags = header.flags;
                    if (h_flags & RHDF_DIRECTORY) != 0 {
                        let pr = unsafe { (self.lib.process_file_w)(handle, RAR_SKIP, ptr::null_mut(), ptr::null_mut()) };
                        if pr != ERAR_SUCCESS { verified = false; break; }
                        continue;
                    }
                    if (h_flags & RHDF_ENCRYPTED) != 0 || has_enc_headers {
                        let pr = unsafe { (self.lib.process_file_w)(handle, RAR_TEST, ptr::null_mut(), ptr::null_mut()) };
                        verified = pr == ERAR_SUCCESS;
                        break;
                    }
                    let pr = unsafe { (self.lib.process_file_w)(handle, RAR_SKIP, ptr::null_mut(), ptr::null_mut()) };
                    if pr != ERAR_SUCCESS { verified = false; break; }
                }
                ERAR_END_ARCHIVE => { verified = has_enc_headers; break; }
                _ => { verified = false; break; }
            }
        }

        unsafe { (self.lib.close_archive)(handle) };
        Ok(verified)
    }

    pub fn extract(&self, path: &Path, opts: &ExtractOptions) -> BzipResult<()> {
        let _guard = self.lib.call_lock.lock().unwrap_or_else(|e| e.into_inner());
        fs::create_dir_all(&opts.destination)?;
        let selected: Option<HashSet<u32>> = opts.indices.as_ref().map(|v| v.iter().copied().collect());
        let mut remaining = selected.as_ref().map(HashSet::len);

        let mut path_w = to_long_windows_path(path);
        let mut cb_state = Box::new(CallbackState {
            password: opts.password.clone(),
            password_asked: false, pw_attempts_for_item: 0, missing_volume: None,
        });

        let mut open_data = RarOpenArchiveDataEx::zeroed();
        open_data.arc_name_w = path_w.as_mut_ptr();
        open_data.open_mode = RAR_OM_EXTRACT;
        open_data.op_flags = ROADOF_SHARED;
        open_data.callback = Some(unrar_callback);
        open_data.user_data = (&mut *cb_state as *mut CallbackState) as isize;

        let handle = unsafe { (self.lib.open_archive_ex)(&mut open_data) };
        if handle.is_null() {
            return Err(map_unrar_error(open_data.open_result as i32, &cb_state, opts.password.is_some()));
        }

        let mut header = RarHeaderDataEx::boxed_zeroed();
        let mut idx = 0u32;
        let result = loop {
            if remaining == Some(0) { break Ok(()); }
            cb_state.pw_attempts_for_item = 0;
            let rh = unsafe { (self.lib.read_header_ex)(handle, &mut *header) };
            match rh {
                ERAR_SUCCESS => {
                    let want = selected.as_ref().map_or(true, |set| set.contains(&idx));
                    idx += 1;
                    if !want {
                        let pr = unsafe { (self.lib.process_file_w)(handle, RAR_SKIP, ptr::null_mut(), ptr::null_mut()) };
                        if pr != ERAR_SUCCESS && pr != ERAR_END_ARCHIVE {
                            break Err(map_unrar_error(pr, &cb_state, opts.password.is_some()));
                        }
                        continue;
                    }
                    let name = extract_wide_name(&header);
                    let rel = match sanitize_extract_relative_path(&name) { Ok(r) => r, Err(e) => break Err(e) };
                    let target = opts.destination.join(rel);
                    let is_dir = (header.flags & RHDF_DIRECTORY) != 0;
                    if is_dir {
                        if let Err(e) = fs::create_dir_all(&target) { break Err(e.into()); }
                        let pr = unsafe { (self.lib.process_file_w)(handle, RAR_SKIP, ptr::null_mut(), ptr::null_mut()) };
                        if pr != ERAR_SUCCESS && pr != ERAR_END_ARCHIVE {
                            break Err(map_unrar_error(pr, &cb_state, opts.password.is_some()));
                        }
                    } else if !opts.overwrite && target.exists() {
                        let pr = unsafe { (self.lib.process_file_w)(handle, RAR_SKIP, ptr::null_mut(), ptr::null_mut()) };
                        if pr != ERAR_SUCCESS && pr != ERAR_END_ARCHIVE {
                            break Err(map_unrar_error(pr, &cb_state, opts.password.is_some()));
                        }
                    } else {
                        if let Some(parent) = target.parent() {
                            if let Err(e) = fs::create_dir_all(parent) { break Err(e.into()); }
                        }
                        let mut target_w = to_long_windows_path(&target);
                        let pr = unsafe { (self.lib.process_file_w)(handle, RAR_EXTRACT, ptr::null_mut(), target_w.as_mut_ptr()) };
                        if pr != ERAR_SUCCESS {
                            break Err(map_unrar_error(pr, &cb_state, opts.password.is_some()));
                        }
                    }
                    if let Some(ref mut rem) = remaining { *rem = rem.saturating_sub(1); }
                }
                ERAR_END_ARCHIVE => break Ok(()),
                code => break Err(map_unrar_error(code, &cb_state, opts.password.is_some())),
            }
        };

        unsafe { (self.lib.close_archive)(handle) };
        result
    }
}