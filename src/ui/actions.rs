use crate::core::cleanup::{build_delete_plan, execute_delete_plan};
use crate::core::encoding::to_wide_null;
use crate::core::error::BzipError;
use crate::core::model::{EngineKind, ExtractOptions};
use crate::core::ops::{compress_archive, default_extract_dir, extract_with_smart_uac, resolve_selected_indices};
use crate::ui::dialog_compress::show_compress_dialog;
use crate::ui::dialog_delete::confirm_delete_archive;
use crate::ui::dialog_extract::show_extract_dialog;
use crate::ui::dialog_pw::prompt_password_frictionless;
use crate::ui::dialog_vault::open_vault_manager;
use crate::ui::file_dialogs::open_folder_in_explorer;
use crate::ui::state::{AppState, ControlId};
use crate::ui::theme::apply_window_titlebar_theme;
use crate::ui::tree::format_bytes;
use crate::ui::win_helpers::{copy_text_to_clipboard, pick_archive_dialog};
use crate::vault::read_timeout_seconds;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetTimer, SetWindowTextW};

pub const TIMER_COPIED_BADGE: usize = 1;

#[derive(Debug, Clone)]
pub enum LaunchMode {
    Empty,
    Open(PathBuf),
    ExtractDialog(PathBuf),
    CompressDialog(Vec<PathBuf>),
    ShowError(Option<PathBuf>, String),
}

pub unsafe fn handle_initial_launch(hwnd: HWND, state: &mut AppState, mode: LaunchMode, allow_prompt: bool) {
    match mode {
        LaunchMode::Empty => update_window_title(hwnd, state),
        LaunchMode::Open(p) => open_archive_interactive(hwnd, state, &p, allow_prompt),
        LaunchMode::ExtractDialog(p) => {
            open_archive_interactive(hwnd, state, &p, allow_prompt);
            if state.archive.is_some() { extract_current_archive(hwnd, state); }
        }
        LaunchMode::CompressDialog(paths) => {
            update_window_title(hwnd, state);
            create_new_archive_with_inputs(hwnd, state, paths);
        }
        LaunchMode::ShowError(opt_path, msg) => {
            if let Some(p) = opt_path { open_archive_interactive(hwnd, state, &p, false); }
            else { update_window_title(hwnd, state); }
            state.set_error(msg);
        }
    }
}

pub unsafe fn handle_control_click(hwnd: HWND, state: &mut AppState, ctrl: ControlId) {
    match ctrl {
        ControlId::Open => if let Some(p) = pick_archive_dialog(hwnd) { open_archive_interactive(hwnd, state, &p, true); },
        ControlId::Extract => extract_current_archive(hwnd, state),
        ControlId::Compress => create_new_archive_with_inputs(hwnd, state, Vec::new()),
        ControlId::ThemeToggle => { state.toggle_theme(); apply_window_titlebar_theme(hwnd, state.theme); }
        ControlId::ActivePasswordPill => {
            if let Some(pw) = state.active_password().map(str::to_owned) {
                if copy_text_to_clipboard(hwnd, &pw) {
                    state.copied_badge_active = true;
                    state.status_message = "Active password copied to clipboard".to_owned();
                    SetTimer(hwnd, TIMER_COPIED_BADGE, 1600, None);
                }
            }
        }
        ControlId::Passwords => {
            open_vault_manager(hwnd, state.theme, &mut state.vault);
            state.status_message = format!("Smart Vault: {} saved passwords", state.vault.entries().len());
        }
        ControlId::DeleteArchive => delete_current_archive(hwnd, state),
        ControlId::NavUp => state.navigate_up(),
    }
}

pub(crate) unsafe fn extract_current_archive(hwnd: HWND, state: &mut AppState) {
    let Some(ref arc) = state.archive else { return };
    let arc_path = arc.path.clone();
    let arc_name = arc_path.file_name().and_then(|s| s.to_str()).unwrap_or("Archive").to_owned();
    let default_dest = default_extract_dir(&arc_path);
    let total_items = arc.entries.len();
    let selected_indices = resolve_selected_indices(arc, &state.rows, &state.selected);
    let sel_count = selected_indices.as_ref().map_or(0, Vec::len);

    let Some(dlg) = show_extract_dialog(hwnd, state.theme, &arc_name, &default_dest, total_items, sel_count) else { return };
    if !ensure_archive_unlocked(hwnd, state) { return; }

    let password = state.active_password().map(str::to_owned);
    let indices = if dlg.only_selected { selected_indices } else { None };
    let opts = ExtractOptions { destination: dlg.destination.clone(), password, indices, overwrite: dlg.overwrite };

    let Some(ref engine) = state.engine else { return };
    match extract_with_smart_uac(engine, &arc_path, &opts, Some(hwnd)) {
        Ok(outcome) => {
            state.notice = None;
            let tag = if outcome.elevated { " (Elevated via UAC)" } else { "" };
            state.status_message = format!("Extracted to {}{tag}", dlg.destination.display());
            if dlg.open_folder { open_folder_in_explorer(hwnd, &dlg.destination); }
        }
        Err(BzipError::Cancelled) => state.status_message = "Extraction cancelled".to_owned(),
        Err(e) => state.set_error(format!("Extraction failed: {e}")),
    }
}

unsafe fn create_new_archive_with_inputs(hwnd: HWND, state: &mut AppState, initial_inputs: Vec<PathBuf>) {
    let rar_ok = state.engine.as_ref().is_some_and(|e| e.can_create_rar());
    let Some(opts) = show_compress_dialog(hwnd, state.theme, rar_ok, initial_inputs) else { return };
    let Some(ref engine) = state.engine else { state.set_error("Archive engines not loaded".to_owned()); return; };

    match compress_archive(engine, &opts) {
        Ok(()) => {
            state.notice = None;
            let sz = std::fs::metadata(&opts.output).map(|m| format_bytes(m.len())).unwrap_or_default();
            if let Some(ref pw) = opts.password { record_pw_if_enabled(state, pw); }
            let name = opts.output.file_name().and_then(|s| s.to_str()).unwrap_or("Archive");
            state.status_message = format!("Created {name} ({sz})");
        }
        Err(e) => state.set_error(format!("Compression failed: {e}")),
    }
}

pub unsafe fn open_archive_interactive(hwnd: HWND, state: &mut AppState, path: &Path, allow_prompt: bool) {
    let Some(ref engine) = state.engine else { state.set_error("Archive engines not loaded".to_owned()); return; };
    let arc_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("Archive");
    let timeout = read_timeout_seconds();

    match engine.open_and_list(path, None) {
        Ok(mut summary) => {
            let has_enc = summary.entries.iter().any(|e| !e.is_dir && e.is_encrypted);
            let mut unlocked_note = String::new();
            if has_enc {
                if let Ok(Some(pw)) = engine.crack_password(path, &state.vault, timeout, None) {
                    record_pw_if_enabled(state, &pw);
                    summary.active_password = Some(pw);
                    unlocked_note = "Unlocked via Smart Vault · ".to_owned();
                } else if allow_prompt {
                    if let Some((pw, ())) = prompt_password_frictionless(hwnd, state.theme, arc_name, |cand| {
                        match engine.test_password(path, cand) {
                            Ok(true) => Ok(()), Ok(false) => Err(BzipError::WrongPassword), Err(e) => Err(e),
                        }
                    }) {
                        record_pw_if_enabled(state, &pw);
                        summary.active_password = Some(pw);
                        unlocked_note = "Unlocked · ".to_owned();
                    } else {
                        unlocked_note = "Locked (password skipped) · ".to_owned();
                    }
                }
            }
            let status = format!("{unlocked_note}{} items · {}", summary.entries.len(), engine_name(summary.engine));
            state.set_archive(summary, status);
            update_window_title(hwnd, state);
        }
        Err(BzipError::PasswordRequired) => {
            if let Ok(Some(pw)) = engine.crack_password(path, &state.vault, timeout, None) {
                if let Ok(mut summary) = engine.open_and_list(path, Some(&pw)) {
                    record_pw_if_enabled(state, &pw);
                    summary.active_password = Some(pw);
                    let status = format!("Unlocked via Smart Vault ({} items · {})", summary.entries.len(), engine_name(summary.engine));
                    state.set_archive(summary, status);
                    update_window_title(hwnd, state);
                    return;
                }
            }
            if !allow_prompt { state.set_error("Password required (not found in Smart Vault)".to_owned()); return; }
            if let Some((pw, mut summary)) = prompt_password_frictionless(hwnd, state.theme, arc_name, |cand| {
                engine.open_and_list(path, Some(cand))
            }) {
                record_pw_if_enabled(state, &pw);
                summary.active_password = Some(pw);
                let status = format!("Unlocked ({} items · {})", summary.entries.len(), engine_name(summary.engine));
                state.set_archive(summary, status);
                update_window_title(hwnd, state);
            } else {
                state.status_message = "Unlock cancelled".to_owned();
            }
        }
        Err(e) => state.set_error(format!("{e}")),
    }
}

pub(crate) unsafe fn ensure_archive_unlocked(hwnd: HWND, state: &mut AppState) -> bool {
    let Some(ref arc) = state.archive else { return false };
    let needs_pw = arc.entries.iter().any(|e| !e.is_dir && e.is_encrypted) && arc.active_password.is_none();
    if !needs_pw { return true; }
    let arc_path = arc.path.clone();
    let arc_name = arc_path.file_name().and_then(|s| s.to_str()).unwrap_or("Archive").to_owned();
    let Some(ref engine) = state.engine else { return false };

    if let Some((pw, ())) = prompt_password_frictionless(hwnd, state.theme, &arc_name, |cand| {
        match engine.test_password(&arc_path, cand) {
            Ok(true) => Ok(()), Ok(false) => Err(BzipError::WrongPassword), Err(e) => Err(e),
        }
    }) {
        record_pw_if_enabled(state, &pw);
        if let Some(ref mut a) = state.archive { a.active_password = Some(pw); }
        true
    } else {
        state.status_message = "Action cancelled (password required)".to_owned();
        false
    }
}

pub(crate) unsafe fn delete_current_archive(hwnd: HWND, state: &mut AppState) {
    let Some(arc_path) = state.archive.as_ref().map(|a| a.path.clone()) else { return };
    let plan = build_delete_plan(&arc_path);
    if !confirm_delete_archive(hwnd, state.theme, &plan) { return; }
    state.close_archive("Deleting archive...".to_owned());
    update_window_title(hwnd, state);

    match execute_delete_plan(&plan) {
        Ok(rep) => {
            let cache_note = if rep.cache_removed { " & temp cache" } else { "" };
            state.status_message = format!("Deleted {} file(s){} — freed {}", rep.deleted_files, cache_note, format_bytes(rep.freed_bytes));
        }
        Err(e) => state.set_error(format!("Delete failed: {e}")),
    }
}

fn record_pw_if_enabled(state: &mut AppState, pw: &str) {
    if state.persist_vault { state.vault.record_success(pw); let _ = state.vault.save(); }
}

fn engine_name(kind: EngineKind) -> &'static str {
    match kind { EngineKind::UnRar => "UnRAR64", EngineKind::SevenZ => "7z.dll", EngineKind::RarCli => "Rar.exe" }
}

pub unsafe fn update_window_title(hwnd: HWND, state: &AppState) {
    let text = match &state.archive {
        Some(arc) => format!("{} — bzip 2.0", arc.path.file_name().and_then(|s| s.to_str()).unwrap_or("Archive")),
        None => "bzip 2.0".to_owned(),
    };
    let w = to_wide_null(&text);
    let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
}