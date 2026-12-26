use crate::core::cleanup::archive_cache_dir;
use crate::core::encoding::{sanitize_extract_relative_path, to_wide_null};
use crate::core::error::{BzipError, BzipResult};
use crate::core::model::{ArchiveSummary, ExtractOptions};
use crate::engine::DualEngine;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::core::{w, HRESULT, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const OAIF_ALLOW_REGISTRATION: u32 = 0x0000_0001;
const OAIF_EXEC: u32 = 0x0000_0004;

#[repr(C)]
struct RawOpenAsInfo {
    pcsz_file: *const u16,
    pcsz_class: *const u16,
    oaif_in_flags: u32,
}

#[link(name = "shell32")]
extern "system" {
    fn SHOpenWithDialog(hwnd_parent: HWND, poainfo: *const RawOpenAsInfo) -> HRESULT;
}

#[derive(Default)]
pub struct IsolatedCache {
    session_dirs: HashSet<PathBuf>,
}

impl IsolatedCache {
    pub fn new() -> Self { Self::default() }

    pub fn track_dir(&mut self, dir: PathBuf) {
        self.session_dirs.insert(dir);
    }

    pub fn stage_entries(
        &mut self,
        engine: &DualEngine,
        arc: &ArchiveSummary,
        indices: &[u32],
        top_relative_paths: &[String],
    ) -> BzipResult<Vec<PathBuf>> {
        if indices.is_empty() || top_relative_paths.is_empty() {
            return Err(BzipError::InvalidPath("No items selected to stage".into()));
        }

        let cache_root = archive_cache_dir(&arc.path);
        fs::create_dir_all(&cache_root)?;
        self.session_dirs.insert(cache_root.clone());

        let mut expected_paths = Vec::with_capacity(top_relative_paths.len());
        let mut all_present = true;
        for raw_rel in top_relative_paths {
            let safe_rel = sanitize_extract_relative_path(raw_rel)?;
            let target = cache_root.join(safe_rel);
            if !target.exists() { all_present = false; }
            expected_paths.push(target);
        }

        if !all_present {
            engine.extract(
                &arc.path,
                &ExtractOptions {
                    destination: cache_root.clone(),
                    password: arc.active_password.clone(),
                    indices: Some(indices.to_vec()),
                    overwrite: true,
                },
            )?;
        }

        let existing: Vec<PathBuf> = expected_paths.into_iter().filter(|p| p.exists()).collect();
        if existing.is_empty() {
            return Err(BzipError::ArchiveOpen("Staged cache item not found after extraction".into()));
        }
        Ok(existing)
    }

    pub fn cleanup_session(&mut self) -> usize {
        let mut removed = 0usize;
        for dir in self.session_dirs.drain() {
            if dir.is_dir() && fs::remove_dir_all(&dir).is_ok() { removed += 1; }
        }
        removed
    }

    pub fn purge_stale_caches(max_age: Duration) -> usize {
        let root = std::env::temp_dir().join("bzip_cache");
        let Ok(entries) = fs::read_dir(&root) else { return 0 };
        let now = SystemTime::now();
        let mut removed = 0usize;

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() { continue; }
            let stale = fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age >= max_age);
            if stale && fs::remove_dir_all(&path).is_ok() { removed += 1; }
        }
        removed
    }
}

pub fn open_file_default(owner: HWND, path: &Path) -> BzipResult<()> {
    let path_w = to_wide_null(&path.to_string_lossy());
    let dir_w = path.parent().map(|p| to_wide_null(&p.to_string_lossy()));
    let hinst = unsafe {
        ShellExecuteW(
            owner,
            w!("open"),
            PCWSTR(path_w.as_ptr()),
            None,
            dir_w.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            SW_SHOWNORMAL,
        )
    };
    let code = hinst.0 as isize;
    if code == 31 {
        open_file_with_dialog(owner, path)
    } else if code <= 32 {
        Err(BzipError::ArchiveOpen(format!("Could not open file (Windows error code {code})")))
    } else {
        Ok(())
    }
}

pub fn open_file_with_dialog(owner: HWND, path: &Path) -> BzipResult<()> {
    let path_w = to_wide_null(&path.to_string_lossy());
    let info = RawOpenAsInfo {
        pcsz_file: path_w.as_ptr(),
        pcsz_class: std::ptr::null(),
        oaif_in_flags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC,
    };
    let hr = unsafe { SHOpenWithDialog(owner, &info) };
    if hr.is_ok() { Ok(()) } else { Err(BzipError::ArchiveOpen(format!("SHOpenWithDialog hr=0x{:08X}", hr.0))) }
}