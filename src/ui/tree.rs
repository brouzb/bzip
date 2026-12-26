use crate::core::model::ArchiveSummary;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct VisibleRow {
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub is_parent_link: bool,
    pub size: u64,
    pub packed_size: u64,
    pub is_encrypted: bool,
    pub entry_index: Option<u32>,
    pub kind_label: String,
}

pub fn parent_virtual_dir(dir: &str) -> String {
    match dir.rfind('/') {
        Some(pos) => dir[..pos].to_owned(),
        None => String::new(),
    }
}

pub fn build_visible_rows(arc: &ArchiveSummary, current_dir: &str) -> Vec<VisibleRow> {
    let mut rows = Vec::new();
    if !current_dir.is_empty() {
        rows.push(VisibleRow {
            name: "..".to_owned(),
            full_path: parent_virtual_dir(current_dir),
            is_dir: true,
            is_parent_link: true,
            size: 0,
            packed_size: 0,
            is_encrypted: false,
            entry_index: None,
            kind_label: "Folder".to_owned(),
        });
    }

    let mut dirs: BTreeMap<String, VisibleRow> = BTreeMap::new();
    let mut files: Vec<VisibleRow> = Vec::new();
    let prefix = if current_dir.is_empty() { String::new() } else { format!("{current_dir}/") };

    for e in &arc.entries {
        let norm = e.path.replace('\\', "/");
        let trimmed = norm.trim_matches('/');
        if trimmed.is_empty() { continue; }
        let Some(rest) = trimmed.strip_prefix(&prefix) else { continue };
        if rest.is_empty() { continue; }

        if let Some((dir_name, _)) = rest.split_once('/') {
            let key = dir_name.to_lowercase();
            dirs.entry(key).or_insert_with(|| VisibleRow {
                name: dir_name.to_owned(),
                full_path: if prefix.is_empty() { dir_name.to_owned() } else { format!("{prefix}{dir_name}") },
                is_dir: true,
                is_parent_link: false,
                size: 0,
                packed_size: 0,
                is_encrypted: e.is_encrypted,
                entry_index: None,
                kind_label: "Folder".to_owned(),
            });
        } else if e.is_dir {
            let key = rest.to_lowercase();
            dirs.entry(key).or_insert_with(|| VisibleRow {
                name: rest.to_owned(),
                full_path: trimmed.to_owned(),
                is_dir: true,
                is_parent_link: false,
                size: 0,
                packed_size: 0,
                is_encrypted: e.is_encrypted,
                entry_index: Some(e.index),
                kind_label: "Folder".to_owned(),
            });
        } else {
            let ext = Path::new(rest)
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_uppercase())
                .unwrap_or_else(|| "FILE".to_owned());
            files.push(VisibleRow {
                name: rest.to_owned(),
                full_path: trimmed.to_owned(),
                is_dir: false,
                is_parent_link: false,
                size: e.size,
                packed_size: e.packed_size,
                is_encrypted: e.is_encrypted,
                entry_index: Some(e.index),
                kind_label: ext,
            });
        }
    }

    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    rows.extend(dirs.into_values());
    rows.extend(files);
    rows
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB { format!("{:.2} GB", b / GB) }
    else if b >= MB { format!("{:.1} MB", b / MB) }
    else if b >= KB { format!("{:.1} KB", b / KB) }
    else { format!("{bytes} B") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{ArchiveEntry, ArchiveFormat, EngineKind};
    use std::path::PathBuf;

    #[test]
    fn virtual_tree_groups_persian_folders_and_navigates() {
        let arc = ArchiveSummary {
            path: PathBuf::from("بسته.rar"),
            format: ArchiveFormat::Rar,
            engine: EngineKind::UnRar,
            entries: vec![
                ArchiveEntry { index: 0, path: "پروژه_رینو/طرح_نهایی.3dm".into(), size: 4096, packed_size: 1024, is_dir: false, is_encrypted: true, crc: None, modified_utc: None },
                ArchiveEntry { index: 1, path: "پروژه_رینو/بافت/چوب.png".into(), size: 2048, packed_size: 1800, is_dir: false, is_encrypted: true, crc: None, modified_utc: None },
                ArchiveEntry { index: 2, path: "توضیحات.txt".into(), size: 128, packed_size: 90, is_dir: false, is_encrypted: false, crc: None, modified_utc: None },
            ],
            is_solid: false,
            has_encrypted_headers: true,
            active_password: Some("soft98.ir".into()),
            volumes: vec![PathBuf::from("بسته.rar")], warning: None,
        };
        let root = build_visible_rows(&arc, "");
        assert_eq!(root.len(), 2);
        assert!(root[0].is_dir);
        assert_eq!(root[0].name, "پروژه_رینو");
        assert_eq!(root[1].name, "توضیحات.txt");

        let sub = build_visible_rows(&arc, "پروژه_رینو");
        assert_eq!(sub.len(), 3);
        assert!(sub[0].is_parent_link);
        assert_eq!(sub[1].name, "بافت");
        assert_eq!(sub[2].name, "طرح_نهایی.3dm");
        assert_eq!(parent_virtual_dir("پروژه_رینو/بافت"), "پروژه_رینو");
    }
}