use crate::core::error::BzipResult;
use crate::core::model::{ArchiveSummary, CompressFormat, CompressOptions, ExtractOptions};
use crate::core::uac::{needs_elevation_for_dir, run_elevated_extract};
use crate::engine::DualEngine;
use crate::ui::tree::VisibleRow;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractOutcome {
    pub elevated: bool,
}

/// Computes a clean sibling destination folder for an archive, stripping multi-part suffixes
/// such as `.part01.rar`, `.7z.001`, `.zip.001`, or `.rar`.
pub fn default_extract_dir(archive_path: &Path) -> PathBuf {
    let parent = archive_path.parent().unwrap_or_else(|| Path::new("."));
    let fname = archive_path.file_name().and_then(|s| s.to_str()).unwrap_or("Extracted");
    let stem = clean_archive_stem(fname);
    parent.join(if stem.is_empty() { "Extracted" } else { &stem })
}

fn clean_archive_stem(file_name: &str) -> String {
    let lower = file_name.to_lowercase();
    if let Some(without_rar) = lower.strip_suffix(".rar") {
        if let Some(pos) = without_rar.rfind(".part") {
            let digits = &without_rar[pos + 5..];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                return file_name[..pos].to_owned();
            }
        }
    }
    if let Some(dot) = lower.rfind('.') {
        let ext = &lower[dot + 1..];
        if ext.len() == 3 && ext.bytes().all(|b| b.is_ascii_digit()) {
            let inner = &file_name[..dot];
            let inner_low = inner.to_lowercase();
            for suffix in [".7z", ".zip", ".rar", ".tar"] {
                if inner_low.ends_with(suffix) {
                    return inner[..inner.len() - suffix.len()].to_owned();
                }
            }
            return inner.to_owned();
        }
    }
    Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name)
        .to_owned()
}

/// Resolves selected UI rows (files or folders) into concrete archive entry indices.
/// Returns `None` when nothing (or only `..`) is selected, meaning "extract everything".
pub fn resolve_selected_indices(
    arc: &ArchiveSummary,
    rows: &[VisibleRow],
    selected: &HashSet<usize>,
) -> Option<Vec<u32>> {
    if selected.is_empty() {
        return None;
    }
    let mut indices = BTreeSet::new();
    for &row_idx in selected {
        let Some(row) = rows.get(row_idx) else { continue };
        if row.is_parent_link { continue; }
        if row.is_dir {
            let dir_norm = row.full_path.replace('\\', "/").trim_matches('/').to_owned();
            let prefix = format!("{dir_norm}/");
            for entry in &arc.entries {
                let norm = entry.path.replace('\\', "/");
                let trimmed = norm.trim_matches('/');
                if trimmed == dir_norm || trimmed.starts_with(&prefix) {
                    indices.insert(entry.index);
                }
            }
        } else if let Some(idx) = row.entry_index {
            indices.insert(idx);
        }
    }
    if indices.is_empty() {
        None
    } else {
        Some(indices.into_iter().collect())
    }
}

/// Extracts directly when destination is writable, or automatically elevates via Smart UAC Worker
/// when targeting protected locations like `C:\Program Files\`.
pub fn extract_with_smart_uac(
    engine: &DualEngine,
    archive_path: &Path,
    opts: &ExtractOptions,
    owner: Option<HWND>,
) -> BzipResult<ExtractOutcome> {
    if needs_elevation_for_dir(&opts.destination) {
        run_elevated_extract(archive_path, opts, owner)?;
        Ok(ExtractOutcome { elevated: true })
    } else {
        engine.extract(archive_path, opts)?;
        Ok(ExtractOutcome { elevated: false })
    }
}

/// Suggests a default output archive path next to the first input item.
pub fn default_compress_output(inputs: &[PathBuf], format: CompressFormat) -> PathBuf {
    let ext = match format {
        CompressFormat::Zip => "zip",
        CompressFormat::SevenZ => "7z",
        CompressFormat::Rar => "rar",
    };
    let Some(first) = inputs.first() else {
        return std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(format!("Archive.{ext}"));
    };
    let parent = first.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let stem = if inputs.len() == 1 {
        if first.is_dir() {
            first.file_name().and_then(|s| s.to_str()).unwrap_or("Archive")
        } else {
            first.file_stem().and_then(|s| s.to_str()).unwrap_or("Archive")
        }
    } else {
        parent.file_name().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("Archive")
    };
    parent.join(format!("{stem}.{ext}"))
}

pub fn compress_archive(engine: &DualEngine, opts: &CompressOptions) -> BzipResult<()> {
    engine.compress(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_persian_multipart_stems() {
        assert_eq!(default_extract_dir(Path::new(r"D:\Work\پروژه.part01.rar")), PathBuf::from(r"D:\Work\پروژه"));
        assert_eq!(default_extract_dir(Path::new(r"D:\Work\فایل.7z.001")), PathBuf::from(r"D:\Work\فایل"));
        assert_eq!(default_extract_dir(Path::new(r"D:\Work\بسته.zip")), PathBuf::from(r"D:\Work\بسته"));
    }
}