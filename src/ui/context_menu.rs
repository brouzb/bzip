use crate::core::encoding::to_wide_null;
use crate::core::ops::resolve_selected_indices;
use crate::ui::actions::{delete_current_archive, ensure_archive_unlocked, extract_current_archive, handle_control_click};
use crate::ui::state::{AppState, ControlId};
use crate::ui::win_helpers::copy_text_to_clipboard;
use crate::ui::worker::spawn_stage_and_open;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;

const CMD_OPEN: i32 = 1001;
const CMD_OPEN_WITH: i32 = 1002;
const CMD_EXTRACT_SEL: i32 = 1003;
const CMD_COPY_NAME: i32 = 1004;
const CMD_COPY_PATH: i32 = 1005;
const CMD_PASSWORDS: i32 = 1006;
const CMD_DELETE_ARC: i32 = 1007;

pub unsafe fn open_row_direct(hwnd: HWND, state: &mut AppState, row_idx: usize, use_open_with: bool) {
    let Some(row) = state.rows.get(row_idx).cloned() else { return };
    if row.is_dir { state.activate_row(row_idx); return; }
    if state.busy_label.is_some() {
        state.status_message = "Please wait — another file is currently extracting…".to_owned();
        return;
    }
    let Some(entry_idx) = row.entry_index else { return };
    if !ensure_archive_unlocked(hwnd, state) { return; }
    let (Some(engine), Some(arc)) = (state.engine.clone(), state.archive.clone()) else { return };
    state.busy_label = Some(format!("Extracting {}…", row.name));
    state.status_message = format!("Extracting {}…", row.name);
    spawn_stage_and_open(hwnd, engine, arc, entry_idx, row.full_path, row.name, use_open_with);
}

pub unsafe fn stage_selected_for_drag(hwnd: HWND, state: &mut AppState) -> Vec<PathBuf> {
    if state.selected.is_empty() { return Vec::new(); }
    let top_paths: Vec<String> = state
        .selected
        .iter()
        .filter_map(|&idx| state.rows.get(idx))
        .filter(|r| !r.is_parent_link)
        .map(|r| r.full_path.clone())
        .collect();
    if top_paths.is_empty() { return Vec::new(); }
    if !ensure_archive_unlocked(hwnd, state) { return Vec::new(); }

    let indices = {
        let Some(ref arc) = state.archive else { return Vec::new() };
        match resolve_selected_indices(arc, &state.rows, &state.selected) {
            Some(v) => v,
            None => return Vec::new(),
        }
    };

    let staged = {
        let (Some(ref engine), Some(ref arc)) = (&state.engine, &state.archive) else { return Vec::new() };
        state.cache.stage_entries(engine, arc, &indices, &top_paths)
    };

    match staged {
        Ok(paths) => paths,
        Err(e) => {
            state.set_error(format!("Drag failed: {e}"));
            Vec::new()
        }
    }
}

pub unsafe fn show_list_context_menu(hwnd: HWND, state: &mut AppState, row_idx: Option<usize>) {
    if state.archive.is_none() { return; }
    let Ok(hmenu) = CreatePopupMenu() else { return };

    let clicked_row = row_idx.and_then(|i| state.rows.get(i).cloned()).filter(|r| !r.is_parent_link);
    if let Some(ref row) = clicked_row {
        if row.is_dir {
            append_item(hmenu, CMD_OPEN, "Open Folder");
        } else {
            append_item(hmenu, CMD_OPEN, "Open");
            append_item(hmenu, CMD_OPEN_WITH, "Open With…");
        }
        append_item(hmenu, CMD_EXTRACT_SEL, "Extract Selected…");
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        append_item(hmenu, CMD_COPY_NAME, "Copy Name");
        append_item(hmenu, CMD_COPY_PATH, "Copy Archive Path");
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        append_item(hmenu, CMD_DELETE_ARC, "Delete Archive…");
    } else {
        append_item(hmenu, CMD_EXTRACT_SEL, "Extract All…");
        append_item(hmenu, CMD_PASSWORDS, "Smart Password Vault…");
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        append_item(hmenu, CMD_DELETE_ARC, "Delete Archive…");
    }

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let flags = (TPM_RETURNCMD | TPM_RIGHTBUTTON).0;
    let chosen = TrackPopupMenuEx(hmenu, flags, pt.x, pt.y, hwnd, None).0;
    let _ = DestroyMenu(hmenu);

    match chosen {
        CMD_OPEN => if let Some(i) = row_idx { open_row_direct(hwnd, state, i, false); },
        CMD_OPEN_WITH => if let Some(i) = row_idx { open_row_direct(hwnd, state, i, true); },
        CMD_EXTRACT_SEL => extract_current_archive(hwnd, state),
        CMD_COPY_NAME => if let Some(r) = clicked_row {
            if copy_text_to_clipboard(hwnd, &r.name) { state.status_message = format!("Copied name: {}", r.name); }
        },
        CMD_COPY_PATH => if let Some(r) = clicked_row {
            if copy_text_to_clipboard(hwnd, &r.full_path) { state.status_message = format!("Copied path: {}", r.full_path); }
        },
        CMD_PASSWORDS => handle_control_click(hwnd, state, ControlId::Passwords),
        CMD_DELETE_ARC => delete_current_archive(hwnd, state),
        _ => {}
    }
}

unsafe fn append_item(hmenu: HMENU, id: i32, label: &str) {
    let w = to_wide_null(label);
    let _ = AppendMenuW(hmenu, MF_STRING, id as usize, PCWSTR(w.as_ptr()));
}