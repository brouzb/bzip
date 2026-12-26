use crate::core::encoding::to_wide_null;
use crate::core::model::CompressFormat;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_HIDEREADONLY, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItem, ShellExecuteW, FOS_FORCEFILESYSTEM,
    FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Opens the modern Windows folder picker (`IFileOpenDialog` + `FOS_PICKFOLDERS`).
pub fn pick_folder_dialog(owner: HWND, title: &str) -> Option<PathBuf> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();
        let result = (|| -> Option<PathBuf> {
            let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let opts = dlg.GetOptions().ok()?;
            dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            let title_w = to_wide_null(title);
            let _ = dlg.SetTitle(PCWSTR(title_w.as_ptr()));
            dlg.Show(owner).ok()?;
            let item: IShellItem = dlg.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(pwstr.0 as *const _));
            path
        })();
        if need_uninit {
            CoUninitialize();
        }
        result
    }
}

/// Opens a native multi-file selector for creating archives.
pub fn pick_files_for_compress(owner: HWND) -> Vec<PathBuf> {
    let filter: Vec<u16> = "All Files (*.*)\0*.*\0\0".encode_utf16().collect();
    let mut buf = vec![0u16; 32_768];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        Flags: OFN_EXPLORER | OFN_ALLOWMULTISELECT | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };

    if !unsafe { GetOpenFileNameW(&mut ofn).as_bool() } {
        return Vec::new();
    }

    let mut parts = Vec::new();
    let mut start = 0usize;
    while start < buf.len() {
        let Some(rel_end) = buf[start..].iter().position(|&c| c == 0) else { break };
        if rel_end == 0 { break; }
        parts.push(String::from_utf16_lossy(&buf[start..start + rel_end]));
        start += rel_end + 1;
    }

    match parts.len() {
        0 => Vec::new(),
        1 => vec![PathBuf::from(&parts[0])],
        _ => {
            let dir = PathBuf::from(&parts[0]);
            parts[1..].iter().map(|name| dir.join(name)).collect()
        }
    }
}

/// Opens a native Save As dialog for choosing the output archive filename.
pub fn pick_save_archive_dialog(owner: HWND, format: CompressFormat, suggested: &Path) -> Option<PathBuf> {
    let (filter_str, def_ext) = match format {
        CompressFormat::Zip => ("ZIP Archive (*.zip)\0*.zip\0All Files (*.*)\0*.*\0\0", "zip"),
        CompressFormat::SevenZ => ("7z Archive (*.7z)\0*.7z\0All Files (*.*)\0*.*\0\0", "7z"),
        CompressFormat::Rar => ("RAR Archive (*.rar)\0*.rar\0All Files (*.*)\0*.*\0\0", "rar"),
    };
    let filter: Vec<u16> = filter_str.encode_utf16().collect();
    let def_ext_w = to_wide_null(def_ext);
    let mut buf = vec![0u16; 4096];
    let sug_w: Vec<u16> = suggested.to_string_lossy().encode_utf16().collect();
    let copy_len = sug_w.len().min(buf.len() - 1);
    buf[..copy_len].copy_from_slice(&sug_w[..copy_len]);

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrDefExt: PCWSTR(def_ext_w.as_ptr()),
        Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    if unsafe { GetSaveFileNameW(&mut ofn).as_bool() } {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        if len > 0 {
            return Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
        }
    }
    None
}

/// Opens a folder in Windows Explorer (used for "Open folder after extract").
pub fn open_folder_in_explorer(owner: HWND, dir: &Path) {
    let path_w = to_wide_null(&dir.to_string_lossy());
    unsafe {
        let _ = ShellExecuteW(owner, w!("open"), PCWSTR(path_w.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}