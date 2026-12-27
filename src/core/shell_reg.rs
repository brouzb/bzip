use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use crate::core::model::{CompressFormat, CompressOptions, ExtractOptions};
use crate::core::ops::{compress_archive, default_compress_output, default_extract_dir, extract_with_smart_uac};
use crate::engine::rar_cli::detect_rar_exe;
use crate::engine::DualEngine;
use crate::vault::{read_timeout_seconds, PasswordVault};
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};

const LEGACY_EXTS: &[&str] = &[".rar", ".zip", ".7z", ".cab", ".tar", ".gz", ".tgz", ".bz2", ".xz", ".iso"];
const ECF_SEPARATOR_BEFORE: u32 = 0x20;

/// Registers ONE clean cascading `bzip ▶` submenu for Windows Explorer with MultiSelectModel=Player
/// so multi-selected files/folders (>15 items supported) coalesce into a single archive or dialog.
pub fn register_explorer_context_menu(exe_path: &Path, all_users: bool) -> BzipResult<()> {
    unregister_explorer_context_menu();

    let root = if all_users { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let exe = exe_path.to_string_lossy();
    let icon = format!("{exe},0");
    let has_rar = detect_rar_exe().is_some();

    // 1. Files submenu (*\shell\bzipMenu)
    let file_menu = r"Software\Classes\*\shell\bzipMenu";
    init_cascading_root(root, file_menu, "bzip", &icon)?;
    add_sub_verb(root, &format!(r"{file_menu}\shell\01_open"), "Open archive", Some(&icon), &format!("\"{exe}\" \"%1\""), None)?;
    add_sub_verb(root, &format!(r"{file_menu}\shell\02_extract_here"), "Extract Here", None, &format!("\"{exe}\" --extract-here \"%1\""), None)?;
    add_sub_verb(root, &format!(r"{file_menu}\shell\03_extract_folder"), "Extract to subfolder", None, &format!("\"{exe}\" --extract-to-folder \"%1\""), None)?;
    add_sub_verb(root, &format!(r"{file_menu}\shell\04_extract_dialog"), "Extract files…", None, &format!("\"{exe}\" --extract-dialog \"%1\""), None)?;
    add_sub_verb(root, &format!(r"{file_menu}\shell\05_cmp_zip"), "Compress to .zip", None, &format!("\"{exe}\" --compress-zip \"%1\""), Some(ECF_SEPARATOR_BEFORE))?;
    add_sub_verb(root, &format!(r"{file_menu}\shell\06_cmp_7z"), "Compress to .7z", None, &format!("\"{exe}\" --compress-7z \"%1\""), None)?;
    if has_rar {
        add_sub_verb(root, &format!(r"{file_menu}\shell\07_cmp_rar"), "Compress to .rar", None, &format!("\"{exe}\" --compress-rar \"%1\""), None)?;
    }
    add_sub_verb(root, &format!(r"{file_menu}\shell\08_cmp_dialog"), "Add to archive…", None, &format!("\"{exe}\" --compress-dialog \"%1\""), None)?;

    // 2. Folders submenu (Directory\shell\bzipMenu) — matching compress verb keys for mixed selections
    let dir_menu = r"Software\Classes\Directory\shell\bzipMenu";
    init_cascading_root(root, dir_menu, "bzip", &icon)?;
    add_sub_verb(root, &format!(r"{dir_menu}\shell\05_cmp_zip"), "Compress to .zip", None, &format!("\"{exe}\" --compress-zip \"%1\""), None)?;
    add_sub_verb(root, &format!(r"{dir_menu}\shell\06_cmp_7z"), "Compress to .7z", None, &format!("\"{exe}\" --compress-7z \"%1\""), None)?;
    if has_rar {
        add_sub_verb(root, &format!(r"{dir_menu}\shell\07_cmp_rar"), "Compress to .rar", None, &format!("\"{exe}\" --compress-rar \"%1\""), None)?;
    }
    add_sub_verb(root, &format!(r"{dir_menu}\shell\08_cmp_dialog"), "Add to archive…", None, &format!("\"{exe}\" --compress-dialog \"%1\""), None)?;
    Ok(())
}

/// Removes both cascading `bzipMenu` and legacy flat `bzip2_*` entries from HKCU and HKLM.
pub fn unregister_explorer_context_menu() {
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        delete_tree(root, r"Software\Classes\*\shell\bzipMenu");
        delete_tree(root, r"Software\Classes\Directory\shell\bzipMenu");
        for ext in LEGACY_EXTS {
            let base = format!(r"Software\Classes\SystemFileAssociations\{ext}\shell");
            for verb in ["bzip2_open", "bzip2_extract_here", "bzip2_extract_folder", "bzipMenu"] {
                delete_tree(root, &format!(r"{base}\{verb}"));
            }
        }
    }
}

pub fn run_quick_extract(archive_path: &Path, into_subfolder: bool) -> BzipResult<PathBuf> {
    run_quick_extract_with_vault(archive_path, into_subfolder, None)
}

pub fn run_quick_extract_with_vault(
    archive_path: &Path,
    into_subfolder: bool,
    custom_vault: Option<&Path>,
) -> BzipResult<PathBuf> {
    let engine = DualEngine::load_discovered()?;
    let mut vault = match custom_vault {
        Some(p) => PasswordVault::load_from_path(p.to_path_buf())?,
        None => PasswordVault::load_default()?,
    };
    let timeout = read_timeout_seconds();

    let password = match engine.open_and_list(archive_path, None) {
        Ok(summary) => {
            if summary.entries.iter().any(|e| !e.is_dir && e.is_encrypted) {
                let found = engine.crack_password(archive_path, &vault, timeout, None)?;
                if found.is_none() { return Err(BzipError::PasswordRequired); }
                found
            } else {
                None
            }
        }
        Err(BzipError::PasswordRequired) => {
            let found = engine.crack_password(archive_path, &vault, timeout, None)?;
            if found.is_none() { return Err(BzipError::PasswordRequired); }
            found
        }
        Err(e) => return Err(e),
    };

    if let Some(ref pw) = password {
        vault.record_success(pw);
        let _ = vault.save();
    }

    let destination = if into_subfolder {
        default_extract_dir(archive_path)
    } else {
        archive_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
    };

    extract_with_smart_uac(
        &engine,
        archive_path,
        &ExtractOptions { destination: destination.clone(), password, indices: None, overwrite: true },
        None,
    )?;
    Ok(destination)
}

/// Executes headless quick compression for a single path.
pub fn run_quick_compress(input_path: &Path, format: CompressFormat) -> BzipResult<PathBuf> {
    run_quick_compress_many(&[input_path.to_path_buf()], format)
}

/// Executes headless quick compression combining ALL selected files/folders into ONE archive.
pub fn run_quick_compress_many(inputs: &[PathBuf], format: CompressFormat) -> BzipResult<PathBuf> {
    if inputs.is_empty() {
        return Err(BzipError::InvalidPath("No files selected to compress".into()));
    }
    let engine = DualEngine::load_discovered()?;
    let output = unique_output_path(default_compress_output(inputs, format));
    let level = if format == CompressFormat::Rar { 3 } else { 5 };
    compress_archive(&engine, &CompressOptions {
        output: output.clone(),
        inputs: inputs.to_vec(),
        format,
        level,
        password: None,
        encrypt_headers: false,
    })?;
    Ok(output)
}

fn unique_output_path(base: PathBuf) -> PathBuf {
    if !base.exists() { return base; }
    let parent = base.parent().unwrap_or_else(|| Path::new("."));
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("Archive");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("zip");
    for n in 2..1000 {
        let cand = parent.join(format!("{stem} ({n}).{ext}"));
        if !cand.exists() { return cand; }
    }
    base
}

fn init_cascading_root(root: HKEY, key_path: &str, label: &str, icon: &str) -> BzipResult<()> {
    write_reg_sz(root, key_path, Some("MUIVerb"), label)?;
    write_reg_sz(root, key_path, Some("Icon"), icon)?;
    write_reg_sz(root, key_path, Some("SubCommands"), "")?;
    write_reg_sz(root, key_path, Some("MultiSelectModel"), "Player")?;
    Ok(())
}

fn add_sub_verb(root: HKEY, key_path: &str, label: &str, icon: Option<&str>, command: &str, flags: Option<u32>) -> BzipResult<()> {
    write_reg_sz(root, key_path, Some("MUIVerb"), label)?;
    write_reg_sz(root, key_path, Some("MultiSelectModel"), "Player")?;
    if let Some(ic) = icon { write_reg_sz(root, key_path, Some("Icon"), ic)?; }
    if let Some(fl) = flags { write_reg_dword(root, key_path, "CommandFlags", fl)?; }
    write_reg_sz(root, &format!(r"{key_path}\command"), None, command)?;
    Ok(())
}

fn delete_tree(root: HKEY, subkey: &str) {
    let w = to_wide_null(subkey);
    unsafe { let _ = RegDeleteTreeW(root, PCWSTR(w.as_ptr())); }
}

fn write_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>, data: &str) -> BzipResult<()> {
    let subkey_w = to_wide_null(subkey);
    let val_w = value_name.map(to_wide_null);
    let data_w = to_wide_null(data);
    let bytes = unsafe { std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2) };
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hkey, None).is_err() {
            return Err(BzipError::Vault(format!("Failed to create registry key {subkey}")));
        }
        let name_ptr = val_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
        let res = RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(bytes));
        let _ = RegCloseKey(hkey);
        if res.is_err() { return Err(BzipError::Vault(format!("Failed to write {subkey}"))); }
    }
    Ok(())
}

fn write_reg_dword(root: HKEY, subkey: &str, value_name: &str, val: u32) -> BzipResult<()> {
    let subkey_w = to_wide_null(subkey);
    let val_w = to_wide_null(value_name);
    let bytes = val.to_le_bytes();
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hkey, None).is_err() {
            return Err(BzipError::Vault(format!("Failed to create registry key {subkey}")));
        }
        let res = RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), 0, REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(hkey);
        if res.is_err() { return Err(BzipError::Vault(format!("Failed to write DWORD {subkey}"))); }
    }
    Ok(())
}