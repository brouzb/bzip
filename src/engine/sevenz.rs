use crate::core::encoding::{repair_persian_zip_mojibake, to_wide_null};
use crate::core::error::{BzipError, BzipResult};
use crate::core::model::*;
use crate::core::multiparts::find_archive_volumes;
use crate::engine::sevenz_cb::*;
use crate::engine::sevenz_ffi::*;
use crate::engine::sevenz_stream::{FileInStream, FileOutStream};
use std::ffi::c_void;
use std::fs::{self, File};
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

pub struct SevenZEngine {
    lib: Arc<SevenZLib>,
}

impl SevenZEngine {
    pub fn load(dll_path: &Path) -> BzipResult<Self> {
        Ok(Self { lib: Arc::new(SevenZLib::load(dll_path)?) })
    }

    pub fn open_and_list(&self, path: &Path, password: Option<&str>) -> BzipResult<ArchiveSummary> {
        let mut last_err = BzipError::ArchiveFormat(path.display().to_string());
        for fmt_id in candidate_format_ids(path) {
            match self.try_open_format(path, fmt_id, password) {
                Ok(summary) => return Ok(summary),
                Err(e @ (BzipError::PasswordRequired | BzipError::WrongPassword)) => return Err(e),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    pub fn test_password(&self, path: &Path, password: &str) -> BzipResult<bool> {
        let summary = match self.open_and_list(path, Some(password)) {
            Ok(s) => s,
            Err(BzipError::WrongPassword | BzipError::PasswordRequired) => return Ok(false),
            Err(e) => return Err(e),
        };
        let Some(target) = summary.entries.iter().find(|e| !e.is_dir && e.is_encrypted) else {
            return Ok(summary.has_encrypted_headers && !summary.entries.is_empty());
        };

        let fmt_id = format_to_id(&summary.format);
        unsafe {
            let (arc, stream, open_cb) = self.open_raw(path, fmt_id, Some(password))?;
            let vtbl = &*(*(arc as *mut *const IInArchiveVtbl));
            let ext_cb = ExtractCallback::into_raw(std::env::temp_dir(), Vec::new(), Some(password.to_owned()), false);
            let idx = target.index;
            let hr = (vtbl.extract)(arc, &idx, 1, ASK_MODE_TEST, ext_cb as *mut c_void);
            let op_res = (*ext_cb).any_error.unwrap_or((*ext_cb).last_op_res);
            release_raw(ext_cb as *mut c_void);
            let _ = (vtbl.close)(arc);
            release_raw(arc);
            release_raw(stream);
            release_raw(open_cb as *mut c_void);
            Ok(hr == S_OK && op_res == OP_RES_OK)
        }
    }

    pub fn extract(&self, path: &Path, opts: &ExtractOptions) -> BzipResult<()> {
        let summary = self.open_and_list(path, opts.password.as_deref())?;
        let fmt_id = format_to_id(&summary.format);
        let entry_paths: Vec<(String, bool)> = summary.entries.iter().map(|e| (e.path.clone(), e.is_dir)).collect();
        fs::create_dir_all(&opts.destination)?;

        unsafe {
            let (arc, stream, open_cb) = self.open_raw(path, fmt_id, opts.password.as_deref())?;
            let vtbl = &*(*(arc as *mut *const IInArchiveVtbl));
            let ext_cb = ExtractCallback::into_raw(opts.destination.clone(), entry_paths, opts.password.clone(), opts.overwrite);
            let (idx_ptr, count) = match &opts.indices {
                Some(v) => (v.as_ptr(), v.len() as u32),
                None => (std::ptr::null(), u32::MAX),
            };
            let hr = (vtbl.extract)(arc, idx_ptr, count, ASK_MODE_EXTRACT, ext_cb as *mut c_void);
            let any_err = (*ext_cb).any_error;
            let pw_asked = (*ext_cb).password_asked;
            release_raw(ext_cb as *mut c_void);
            let _ = (vtbl.close)(arc);
            release_raw(arc);
            release_raw(stream);
            release_raw(open_cb as *mut c_void);

            if let Some(code) = any_err {
                return Err(match code {
                    OP_RES_WRONG_PASSWORD => BzipError::WrongPassword,
                    OP_RES_DATA_ERROR | OP_RES_CRC_ERROR if pw_asked => BzipError::WrongPassword,
                    _ => BzipError::ArchiveOpen(format!("7z.dll extract error code {code}")),
                });
            }
            if hr != S_OK {
                if pw_asked && opts.password.is_none() { return Err(BzipError::PasswordRequired); }
                return Err(BzipError::ArchiveOpen(format!("7z.dll extract hr=0x{:08X}", hr.0)));
            }
            Ok(())
        }
    }

    pub fn compress(&self, opts: &CompressOptions) -> BzipResult<()> {
        let fmt_id = match opts.format {
            CompressFormat::Zip => FMT_ZIP,
            CompressFormat::SevenZ => FMT_7Z,
            CompressFormat::Rar => return Err(BzipError::Unsupported("Use RarCli for RAR creation".into())),
        };
        let items = collect_update_items(&opts.inputs)?;
        if let Some(parent) = opts.output.parent() { fs::create_dir_all(parent)?; }
        let out_file = File::create(&opts.output)?;

        unsafe {
            let arc = self.lib.create_out_archive(fmt_id)?;
            apply_compress_properties(arc, opts);
            let out_stream = FileOutStream::into_raw(out_file);
            let upd_cb = UpdateCallback::into_raw(items, opts.password.clone());
            let vtbl = &*(*(arc as *mut *const IOutArchiveVtbl));
            let hr = (vtbl.update_items)(arc, out_stream, (*upd_cb).len_items(), upd_cb as *mut c_void);
            release_raw(upd_cb as *mut c_void);
            release_raw(out_stream);
            release_raw(arc);
            if hr != S_OK {
                return Err(BzipError::ArchiveOpen(format!("7z.dll compress hr=0x{:08X}", hr.0)));
            }
            Ok(())
        }
    }

    fn try_open_format(&self, path: &Path, fmt_id: u8, password: Option<&str>) -> BzipResult<ArchiveSummary> {
        unsafe {
            let (arc, stream, open_cb) = self.open_raw(path, fmt_id, password)?;
            let vtbl = &*(*(arc as *mut *const IInArchiveVtbl));
            let mut count = 0u32;
            let _ = (vtbl.get_number_of_items)(arc, &mut count);

            let mut solid_prop = RawPropVariant::default();
            let _ = (vtbl.get_archive_property)(arc, KPID_SOLID, &mut solid_prop);
            let is_solid = solid_prop.as_bool().unwrap_or(false);

            let mut entries = Vec::with_capacity(count as usize);
            let is_zip = fmt_id == FMT_ZIP;

            for i in 0..count {
                let (mut p_path, mut p_dir, mut p_size, mut p_pack) =
                    (RawPropVariant::default(), RawPropVariant::default(), RawPropVariant::default(), RawPropVariant::default());
                let (mut p_enc, mut p_crc, mut p_mtime) =
                    (RawPropVariant::default(), RawPropVariant::default(), RawPropVariant::default());

                let _ = (vtbl.get_property)(arc, i, KPID_PATH, &mut p_path);
                let _ = (vtbl.get_property)(arc, i, KPID_IS_DIR, &mut p_dir);
                let _ = (vtbl.get_property)(arc, i, KPID_SIZE, &mut p_size);
                let _ = (vtbl.get_property)(arc, i, KPID_PACK_SIZE, &mut p_pack);
                let _ = (vtbl.get_property)(arc, i, KPID_ENCRYPTED, &mut p_enc);
                let _ = (vtbl.get_property)(arc, i, KPID_CRC, &mut p_crc);
                let _ = (vtbl.get_property)(arc, i, KPID_MTIME, &mut p_mtime);

                let raw_name = p_path.as_string().unwrap_or_else(|| format!("item_{i}"));
                entries.push(ArchiveEntry {
                    index: i,
                    path: if is_zip { repair_persian_zip_mojibake(&raw_name) } else { raw_name },
                    size: p_size.as_u64().unwrap_or(0),
                    packed_size: p_pack.as_u64().unwrap_or(0),
                    is_dir: p_dir.as_bool().unwrap_or(false),
                    is_encrypted: p_enc.as_bool().unwrap_or(false),
                    crc: p_crc.as_u64().map(|v| v as u32),
                    modified_utc: p_mtime.as_u64(),
                });
            }

            let pw_asked = (*open_cb).password_asked;
            let _ = (vtbl.close)(arc);
            release_raw(arc);
            release_raw(stream);
            release_raw(open_cb as *mut c_void);

            Ok(ArchiveSummary {
                path: path.to_path_buf(),
                format: id_to_format(fmt_id),
                engine: EngineKind::SevenZ,
                entries,
                is_solid,
                has_encrypted_headers: pw_asked,
                active_password: if pw_asked { password.map(str::to_owned) } else { None },
                volumes: find_archive_volumes(path),
                warning: None,
            })
        }
    }

    unsafe fn open_raw(&self, path: &Path, fmt_id: u8, password: Option<&str>) -> BzipResult<(*mut c_void, *mut c_void, *mut OpenCallback)> {
        let file = File::open(path)?;
        let arc = self.lib.create_in_archive(fmt_id)?;
        let stream = FileInStream::into_raw(file);
        let open_cb = OpenCallback::into_raw(password.map(str::to_owned));
        let max_check: u64 = 1 << 23;
        let vtbl = &*(*(arc as *mut *const IInArchiveVtbl));
        let hr = (vtbl.open)(arc, stream, &max_check, open_cb as *mut c_void);
        if hr == S_OK {
            Ok((arc, stream, open_cb))
        } else {
            let pw_asked = (*open_cb).password_asked;
            release_raw(arc);
            release_raw(stream);
            release_raw(open_cb as *mut c_void);
            if pw_asked {
                Err(if password.is_some() { BzipError::WrongPassword } else { BzipError::PasswordRequired })
            } else {
                Err(BzipError::ArchiveOpen(format!("7z.dll Open(0x{fmt_id:02X}) hr=0x{:08X}", hr.0)))
            }
        }
    }
}

unsafe fn release_raw(obj: *mut c_void) {
    if !obj.is_null() {
        let vtbl = &*(*(obj as *mut *const IInArchiveVtbl));
        (vtbl.release)(obj);
    }
}

unsafe fn apply_compress_properties(arc: *mut c_void, opts: &CompressOptions) {
    let vtbl = &*(*(arc as *mut *const IOutArchiveVtbl));
    let mut set_props: *mut c_void = std::ptr::null_mut();
    if (vtbl.query_interface)(arc, &IID_ISET_PROPERTIES, &mut set_props) != S_OK || set_props.is_null() { return; }

    let mut names_w = vec![to_wide_null("x")];
    let mut vals = vec![RawPropVariant::from_u32(u32::from(opts.level.min(9)))];

    if opts.format == CompressFormat::Zip {
        names_w.push(to_wide_null("cu"));
        vals.push(RawPropVariant::from_bool(true));
        if opts.password.as_deref().is_some_and(|p| !p.is_empty()) {
            names_w.push(to_wide_null("em"));
            vals.push(RawPropVariant::from_bstr("AES256"));
        }
    } else if opts.format == CompressFormat::SevenZ && opts.encrypt_headers && opts.password.is_some() {
        names_w.push(to_wide_null("he"));
        vals.push(RawPropVariant::from_bool(true));
    }

    let name_ptrs: Vec<*const u16> = names_w.iter().map(|v| v.as_ptr()).collect();
    let sp_vtbl = &*(*(set_props as *mut *const ISetPropertiesVtbl));
    let _ = (sp_vtbl.set_properties)(set_props, name_ptrs.as_ptr(), vals.as_ptr(), vals.len() as u32);
    (sp_vtbl.release)(set_props);
}

fn collect_update_items(inputs: &[std::path::PathBuf]) -> BzipResult<Vec<UpdateItem>> {
    let mut items = Vec::new();
    for root in inputs {
        let base = root.file_name().ok_or_else(|| BzipError::InvalidPath(root.display().to_string()))?;
        walk_input(root, Path::new(base), &mut items)?;
    }
    Ok(items)
}

fn walk_input(disk: &Path, arc_rel: &Path, out: &mut Vec<UpdateItem>) -> BzipResult<()> {
    let meta = fs::metadata(disk)?;
    let mtime_ft = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| 116_444_736_000_000_000u64 + d.as_secs() * 10_000_000).unwrap_or(0);
    let is_dir = meta.is_dir();
    out.push(UpdateItem {
        archive_path: arc_rel.to_string_lossy().replace('\\', "/"),
        disk_path: disk.to_path_buf(), is_dir, size: if is_dir { 0 } else { meta.len() }, mtime_ft,
    });
    if is_dir {
        for entry in fs::read_dir(disk)? {
            let e = entry?;
            walk_input(&e.path(), &arc_rel.join(e.file_name()), out)?;
        }
    }
    Ok(())
}