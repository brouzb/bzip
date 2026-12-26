use std::fs;
use std::path::{Path, PathBuf};

/// Finds all existing sibling volumes belonging to the same multi-part archive.
/// Supports:
/// - `name.part1.rar`, `name.part01.rar`, `name.part001.rar`
/// - `name.rar` + `name.r00`, `name.r01`, ..., `name.s00`
/// - `name.7z.001` / `name.zip.001` / `name.001` .. `.999`
/// - `name.zip` + `name.z01`, `name.z02`, ...
pub fn find_archive_volumes(archive_path: &Path) -> Vec<PathBuf> {
    let Some(parent) = archive_path.parent() else {
        return vec![archive_path.to_path_buf()];
    };
    let Some(file_name) = archive_path.file_name().and_then(|s| s.to_str()) else {
        return vec![archive_path.to_path_buf()];
    };

    let lower = file_name.to_lowercase();
    let mut results: Vec<PathBuf> = Vec::new();

    if let Some(stem) = extract_part_rar_stem(&lower) {
        collect_matching(parent, |cand_lower| {
            extract_part_rar_stem(cand_lower).as_deref() == Some(stem.as_str())
        }, &mut results);
    } else if let Some(base) = extract_numeric_split_base(&lower) {
        collect_matching(parent, |cand_lower| {
            extract_numeric_split_base(cand_lower).as_deref() == Some(base.as_str())
        }, &mut results);
    } else if let Some(base) = extract_old_rar_base(&lower) {
        collect_matching(parent, |cand_lower| {
            extract_old_rar_base(cand_lower).as_deref() == Some(base.as_str())
        }, &mut results);
    } else if let Some(base) = extract_split_zip_base(&lower) {
        collect_matching(parent, |cand_lower| {
            extract_split_zip_base(cand_lower).as_deref() == Some(base.as_str())
        }, &mut results);
    }

    if results.is_empty() {
        results.push(archive_path.to_path_buf());
    } else {
        results.sort_by(|a, b| a.to_string_lossy().to_lowercase().cmp(&b.to_string_lossy().to_lowercase()));
    }
    results
}

pub fn total_volumes_size(volumes: &[PathBuf]) -> u64 {
    volumes
        .iter()
        .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
        .sum()
}

fn collect_matching<F: Fn(&str) -> bool>(dir: &Path, predicate: F, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            if predicate(&name.to_lowercase()) {
                out.push(p);
            }
        }
    }
}

fn extract_part_rar_stem(lower: &str) -> Option<String> {
    let without_rar = lower.strip_suffix(".rar")?;
    let idx = without_rar.rfind(".part")?;
    let digits = &without_rar[idx + 5..];
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        Some(without_rar[..idx].to_owned())
    } else {
        None
    }
}

fn extract_numeric_split_base(lower: &str) -> Option<String> {
    let dot = lower.rfind('.')?;
    let ext = &lower[dot + 1..];
    if ext.len() == 3 && ext.bytes().all(|b| b.is_ascii_digit()) {
        Some(lower[..dot].to_owned())
    } else {
        None
    }
}

fn extract_old_rar_base(lower: &str) -> Option<String> {
    if let Some(base) = lower.strip_suffix(".rar") {
        return Some(base.to_owned());
    }
    let dot = lower.rfind('.')?;
    let ext = &lower[dot + 1..];
    let bytes = ext.as_bytes();
    if bytes.len() == 3
        && (bytes[0] == b'r' || bytes[0] == b's')
        && bytes[1].is_ascii_digit()
        && bytes[2].is_ascii_digit()
    {
        Some(lower[..dot].to_owned())
    } else {
        None
    }
}

fn extract_split_zip_base(lower: &str) -> Option<String> {
    if let Some(base) = lower.strip_suffix(".zip") {
        return Some(base.to_owned());
    }
    let dot = lower.rfind('.')?;
    let ext = &lower[dot + 1..];
    let bytes = ext.as_bytes();
    if bytes.len() == 3 && bytes[0] == b'z' && bytes[1].is_ascii_digit() && bytes[2].is_ascii_digit() {
        Some(lower[..dot].to_owned())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_part_rar_and_numeric_volumes() {
        let dir = std::env::temp_dir().join("bzip_test_multiparts");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("پروژه.part01.rar");
        let p2 = dir.join("پروژه.part02.rar");
        let unrelated = dir.join("دیگر.part01.rar");
        fs::write(&p1, b"1234").unwrap();
        fs::write(&p2, b"56789").unwrap();
        fs::write(&unrelated, b"x").unwrap();

        let vols = find_archive_volumes(&p1);
        assert_eq!(vols.len(), 2);
        assert_eq!(total_volumes_size(&vols), 9);

        let _ = fs::remove_dir_all(&dir);
    }
}