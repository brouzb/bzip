use crate::core::error::{BzipError, BzipResult};
use crate::core::multiparts::{find_archive_volumes, total_volumes_size};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DeletePlan {
    pub primary_path: PathBuf,
    pub volumes: Vec<PathBuf>,
    pub total_bytes: u64,
    pub cache_dir: PathBuf,
    pub cache_exists: bool,
}

#[derive(Debug, Clone)]
pub struct DeleteReport {
    pub deleted_files: usize,
    pub freed_bytes: u64,
    pub cache_removed: bool,
}

/// Deterministic isolated temp cache directory for a given archive path.
/// Shared by Delete Archive (Phase 3) and Open With / Drag & Drop cache (Phase 5).
pub fn archive_cache_dir(archive_path: &Path) -> PathBuf {
    let norm = archive_path.to_string_lossy().to_lowercase();
    let hash = fnv1a_64(norm.as_bytes());
    std::env::temp_dir().join("bzip_cache").join(format!("{hash:016x}"))
}

/// Builds a complete deletion plan including all sibling multi-part volumes and temp cache.
pub fn build_delete_plan(archive_path: &Path) -> DeletePlan {
    let volumes = find_archive_volumes(archive_path);
    let total_bytes = total_volumes_size(&volumes);
    let cache_dir = archive_cache_dir(archive_path);
    let cache_exists = cache_dir.is_dir();
    DeletePlan {
        primary_path: archive_path.to_path_buf(),
        volumes,
        total_bytes,
        cache_dir,
        cache_exists,
    }
}

/// Permanently removes every volume in the archive and purges its isolated temp cache.
pub fn execute_delete_plan(plan: &DeletePlan) -> BzipResult<DeleteReport> {
    let mut deleted_files = 0usize;
    let mut freed_bytes = 0u64;
    let mut first_err: Option<std::io::Error> = None;

    for vol in &plan.volumes {
        if !vol.exists() {
            continue;
        }
        let sz = fs::metadata(vol).map(|m| m.len()).unwrap_or(0);
        // Clear read-only attribute if set so deletion succeeds cleanly
        if let Ok(meta) = fs::metadata(vol) {
            let mut perms = meta.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = fs::set_permissions(vol, perms);
            }
        }
        match fs::remove_file(vol) {
            Ok(()) => {
                deleted_files += 1;
                freed_bytes += sz;
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }

    let cache_removed = if plan.cache_dir.is_dir() {
        fs::remove_dir_all(&plan.cache_dir).is_ok()
    } else {
        false
    };

    if let Some(err) = first_err {
        return Err(BzipError::Io(err));
    }
    Ok(DeleteReport {
        deleted_files,
        freed_bytes,
        cache_removed,
    })
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_plan_removes_persian_multiparts_and_isolated_cache() {
        let dir = std::env::temp_dir().join("bzip_v2_test_cleanup");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("آرشیو_پروژه.part01.rar");
        let p2 = dir.join("آرشیو_پروژه.part02.rar");
        let keep = dir.join("فایل_جداگانه.txt");
        fs::write(&p1, vec![1u8; 500]).unwrap();
        fs::write(&p2, vec![2u8; 700]).unwrap();
        fs::write(&keep, b"stay").unwrap();

        let cache = archive_cache_dir(&p1);
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("پیش_نمایش.png"), b"cached").unwrap();

        let plan = build_delete_plan(&p1);
        assert_eq!(plan.volumes.len(), 2);
        assert_eq!(plan.total_bytes, 1200);
        assert!(plan.cache_exists);

        let report = execute_delete_plan(&plan).unwrap();
        assert_eq!(report.deleted_files, 2);
        assert_eq!(report.freed_bytes, 1200);
        assert!(report.cache_removed);
        assert!(!p1.exists() && !p2.exists() && !cache.exists());
        assert!(keep.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}