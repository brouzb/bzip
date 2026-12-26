use crate::core::cache::IsolatedCache;
use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use crate::ui::actions::{handle_control_click, handle_initial_launch, open_archive_interactive, LaunchMode, TIMER_COPIED_BADGE};
use crate::ui::context_menu::{open_row_direct, show_list_context_menu, stage_selected_for_drag};
use crate::ui::d2d::D2dContext;
use crate::ui::drag_drop::start_file_drag;
use crate::ui::render::render_frame;
use crate::ui::state::AppState;
use crate::ui::theme::apply_window_titlebar_theme;
use crate::ui::win_helpers::{current_memory_mb, enable_per_monitor_dpi, window_dpi};
use crate::ui::worker::{handle_bg_done, WM_BG_DONE};
use std::path::PathBuf;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CONTROL, VK_DOWN,
    VK_RETURN, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_SMOKE_EXIT: usize = 2;
const WM_MOUSELEAVE_ID: u32 = 0x02A3;
const MK_LBUTTON_FLAG: usize = 0x0001;
const DRAG_THRESHOLD_DIP: f32 = 10.0;

struct WindowRuntime {
    d2d: D2dContext,
    state: AppState,
    dpi: f32,
    tracking_mouse: bool,
    drag_origin: Option<(f32, f32)>,
    smoke_mode: bool, smoke_report: Option<PathBuf>, smoke_frames: u32,
}

pub fn run_gui(launch: LaunchMode, smoke_mode: bool, smoke_report: Option<PathBuf>) -> BzipResult<()> {
    enable_per_monitor_dpi();
    let _ = IsolatedCache::purge_stale_caches(Duration::from_secs(24 * 3600));
    let ole_ok = unsafe { OleInitialize(None).is_ok() };

    let d2d = D2dContext::new()?;
    let state = AppState::new(!smoke_mode);
    let runtime = Box::new(WindowRuntime {
        d2d, state, dpi: 96.0, tracking_mouse: false, drag_origin: None, smoke_mode, smoke_report, smoke_frames: 0,
    });
    let runtime_ptr = Box::into_raw(runtime);

    let class_name = to_wide_null("BzipV2MainWindow");
    let title = to_wide_null("bzip 2.0");

    unsafe {
        let hinst = GetModuleHandleW(None)
            .map_err(|e| BzipError::EngineLoad(format!("GetModuleHandleW: {e}")))?;
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hIcon: LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class_name.as_ptr()), PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT, CW_USEDEFAULT, 980, 640,
            None, None, hinst, Some(runtime_ptr as *const _),
        )
        .map_err(|e| BzipError::EngineLoad(format!("CreateWindowExW: {e}")))?;

        DragAcceptFiles(hwnd, true);
        let rt = &mut *runtime_ptr;
        rt.dpi = window_dpi(hwnd);
        apply_window_titlebar_theme(hwnd, rt.state.theme);
        let _ = ShowWindow(hwnd, SW_SHOW);

        handle_initial_launch(hwnd, &mut rt.state, launch, !smoke_mode);
        let _ = InvalidateRect(hwnd, None, false);

        if smoke_mode { SetTimer(hwnd, TIMER_SMOKE_EXIT, 180, None); }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if ole_ok { OleUninitialize(); }
    }
    Ok(())
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowRuntime;
    if ptr.is_null() { return DefWindowProcW(hwnd, msg, wparam, lparam); }
    let rt = &mut *ptr;

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            let (w_px, h_px) = ((lparam.0 & 0xFFFF) as u32, ((lparam.0 >> 16) & 0xFFFF) as u32);
            let scale = rt.dpi / 96.0;
            rt.state.viewport_w = (w_px as f32) / scale;
            rt.state.viewport_h = (h_px as f32) / scale;
            rt.d2d.resize(w_px, h_px, rt.dpi);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            rt.dpi = (wparam.0 & 0xFFFF) as f32;
            let r = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (w_px, h_px) = ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32);
            let scale = rt.dpi / 96.0;
            rt.state.viewport_w = (w_px as f32) / scale;
            rt.state.viewport_h = (h_px as f32) / scale;
            if rt.d2d.ensure_target(hwnd, w_px, h_px, rt.dpi).is_ok() {
                render_frame(&mut rt.d2d, &mut rt.state);
                rt.smoke_frames = rt.smoke_frames.saturating_add(1);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !rt.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
                rt.tracking_mouse = true;
            }
            let (x, y) = mouse_dip(lparam, rt.dpi);
            if let Some((ox, oy)) = rt.drag_origin {
                if (wparam.0 & MK_LBUTTON_FLAG) != 0 && ((x - ox).hypot(y - oy) >= DRAG_THRESHOLD_DIP) {
                    rt.drag_origin = None;
                    let staged = stage_selected_for_drag(hwnd, &mut rt.state);
                    if !staged.is_empty() {
                        let cnt = staged.len();
                        let dropped = start_file_drag(staged);
                        rt.state.status_message = if dropped { format!("Dragged {cnt} item(s) to target app") } else { "Drag cancelled".to_owned() };
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
            }
            let nc = rt.state.hit_test_control(x, y);
            let nr = if nc.is_none() { rt.state.hit_test_row(x, y) } else { None };
            if nc != rt.state.hovered_ctrl || nr != rt.state.hovered_row {
                rt.state.hovered_ctrl = nc;
                rt.state.hovered_row = nr;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_ID => {
            rt.tracking_mouse = false;
            if rt.state.hovered_ctrl.is_some() || rt.state.hovered_row.is_some() {
                rt.state.hovered_ctrl = None;
                rt.state.hovered_row = None;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT && rt.state.hovered_ctrl.is_some() {
                if let Ok(hand) = LoadCursorW(None, IDC_HAND) { SetCursor(hand); }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_dip(lparam, rt.dpi);
            rt.drag_origin = None;
            if let Some(ctrl) = rt.state.hit_test_control(x, y) {
                handle_control_click(hwnd, &mut rt.state, ctrl);
            } else if let Some(row) = rt.state.hit_test_row(x, y) {
                let ctrl_down = GetKeyState(VK_CONTROL.0 as i32) < 0;
                let shift_down = GetKeyState(VK_SHIFT.0 as i32) < 0;
                if ctrl_down || shift_down || !rt.state.selected.contains(&row) {
                    rt.state.select_row(row, ctrl_down, shift_down);
                }
                if rt.state.rows.get(row).is_some_and(|r| !r.is_parent_link) {
                    rt.drag_origin = Some((x, y));
                }
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONUP => { rt.drag_origin = None; LRESULT(0) }
        WM_LBUTTONDBLCLK => {
            rt.drag_origin = None;
            let (x, y) = mouse_dip(lparam, rt.dpi);
            if let Some(row) = rt.state.hit_test_row(x, y) {
                open_row_direct(hwnd, &mut rt.state, row, false);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            rt.drag_origin = None;
            let (x, y) = mouse_dip(lparam, rt.dpi);
            let row = rt.state.hit_test_row(x, y);
            if let Some(r) = row {
                if !rt.state.selected.contains(&r) { rt.state.select_row(r, false, false); }
                let _ = InvalidateRect(hwnd, None, false);
            }
            show_list_context_menu(hwnd, &mut rt.state, row);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            rt.state.scroll_by(-(delta / 120.0) * 64.0);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_BACK.0 { rt.state.navigate_up(); }
            else if vk == VK_DOWN.0 && !rt.state.rows.is_empty() {
                let next = rt.state.anchor_row.map_or(0, |i| (i + 1).min(rt.state.rows.len() - 1));
                rt.state.select_row(next, false, false);
            } else if vk == VK_UP.0 && !rt.state.rows.is_empty() {
                let prev = rt.state.anchor_row.map_or(0, |i| i.saturating_sub(1));
                rt.state.select_row(prev, false, false);
            } else if vk == VK_RETURN.0 {
                if let Some(i) = rt.state.anchor_row { open_row_direct(hwnd, &mut rt.state, i, false); }
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let mut buf = vec![0u16; 2048];
            let len = DragQueryFileW(hdrop, 0, Some(&mut buf)) as usize;
            DragFinish(hdrop);
            if len > 0 {
                open_archive_interactive(hwnd, &mut rt.state, &PathBuf::from(String::from_utf16_lossy(&buf[..len])), true);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_COPIED_BADGE {
                let _ = KillTimer(hwnd, TIMER_COPIED_BADGE);
                rt.state.copied_badge_active = false;
                let _ = InvalidateRect(hwnd, None, false);
            } else if wparam.0 == TIMER_SMOKE_EXIT && rt.smoke_mode {
                let _ = KillTimer(hwnd, TIMER_SMOKE_EXIT);
                let first_theme = rt.state.theme;
                rt.state.toggle_theme();
                apply_window_titlebar_theme(hwnd, rt.state.theme);
                render_frame(&mut rt.d2d, &mut rt.state);
                let second_theme = rt.state.theme;
                rt.state.toggle_theme();
                let (priv_mb, ws_mb) = current_memory_mb();
                let summary = format!(
                    "SMOKE_WINDOW_OK: frames={}, themes={:?}->{:?}\nSMOKE_ARCHIVE_OK: rows={}, active_pw_present={}\nSMOKE_RAM_PRIVATE_MB={:.2}\nSMOKE_RAM_WORKING_SET_MB={:.2}\n",
                    rt.smoke_frames + 1, first_theme, second_theme, rt.state.rows.len(), rt.state.active_password().is_some(), priv_mb, ws_mb
                );
                print!("{summary}");
                if let Some(ref rp) = rt.smoke_report { let _ = std::fs::write(rp, &summary); }
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_BG_DONE => { handle_bg_done(hwnd, &mut rt.state); let _ = InvalidateRect(hwnd, None, false); LRESULT(0) }
        WM_DESTROY => { let _ = rt.state.cache.cleanup_session(); PostQuitMessage(0); LRESULT(0) }
        WM_NCDESTROY => { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0); drop(Box::from_raw(ptr)); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn mouse_dip(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let s = dpi / 96.0;
    ((((lparam.0 & 0xFFFF) as i16) as f32) / s, ((((lparam.0 >> 16) & 0xFFFF) as i16) as f32) / s)
}