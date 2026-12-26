use crate::core::cache::{open_file_default, open_file_with_dialog, IsolatedCache};
use crate::core::error::BzipResult;
use crate::core::model::ArchiveSummary;
use crate::engine::DualEngine;
use crate::ui::state::AppState;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_BG_DONE: u32 = WM_APP + 10;

pub enum BgTaskResult {
    StagedForLaunch {
        name: String,
        use_open_with: bool,
        outcome: BzipResult<Vec<PathBuf>>,
    },
}

static PENDING_RESULT: Mutex<Option<BgTaskResult>> = Mutex::new(None);

pub fn spawn_stage_and_open(
    hwnd: HWND,
    engine: Arc<DualEngine>,
    arc: ArchiveSummary,
    entry_idx: u32,
    full_path: String,
    display_name: String,
    use_open_with: bool,
) {
    let hwnd_raw = hwnd.0 as usize;
    std::thread::spawn(move || {
        let mut temp_cache = IsolatedCache::new();
        let outcome = temp_cache.stage_entries(&engine, &arc, &[entry_idx], &[full_path]);
        if let Ok(mut guard) = PENDING_RESULT.lock() {
            *guard = Some(BgTaskResult::StagedForLaunch {
                name: display_name,
                use_open_with,
                outcome,
            });
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_BG_DONE, WPARAM(0), LPARAM(0));
        }
    });
}

pub unsafe fn handle_bg_done(hwnd: HWND, state: &mut AppState) {
    state.busy_label = None;
    let res = PENDING_RESULT.lock().ok().and_then(|mut g| g.take());
    let Some(BgTaskResult::StagedForLaunch { name, use_open_with, outcome }) = res else { return };

    match outcome {
        Ok(paths) if !paths.is_empty() => {
            if let Some(dir) = paths[0].parent() {
                state.cache.track_dir(dir.to_path_buf());
            }
            let launch = if use_open_with {
                open_file_with_dialog(hwnd, &paths[0])
            } else {
                open_file_default(hwnd, &paths[0])
            };
            match launch {
                Ok(()) => {
                    state.notice = None;
                    state.status_message = format!("{}: {name}", if use_open_with { "Open With" } else { "Opened" });
                }
                Err(e) => state.set_error(format!("Could not open {name}: {e}")),
            }
        }
        Ok(_) => state.set_error(format!("File '{name}' was not found after extraction")),
        Err(e) => state.set_error(format!("Cannot open '{name}': {e}")),
    }
}