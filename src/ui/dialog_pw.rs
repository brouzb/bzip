use crate::core::error::BzipError;
use crate::ui::d2d::D2dContext;
use crate::ui::icons;
use crate::ui::modal::*;
use crate::ui::theme::ThemeMode;
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, SetBkColor, SetTextColor, HDC, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const DLG_W: f32 = 430.0;
const DLG_H: f32 = 204.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PwBtn { ToggleShow, Cancel, Unlock }

struct PwModalState<'a, T> {
    owner: HWND,
    d2d: D2dContext,
    theme: ThemeMode,
    archive_name: String,
    edit_hwnd: HWND,
    edit_res: Option<EditStyleResources>,
    show_password: bool,
    error_text: String,
    verifier: &'a mut dyn FnMut(&str) -> Result<T, BzipError>,
    result: Option<(String, T)>,
    dpi: f32,
    w: f32,
    h: f32,
    hovered: Option<PwBtn>,
    tracking: bool,
    toggle_r: D2D_RECT_F,
    cancel_r: D2D_RECT_F,
    unlock_r: D2D_RECT_F,
    done: bool,
}

/// Opens a frictionless password dialog:
/// - Show Password is ON by default so users see typos immediately.
/// - Wrong passwords show inline red feedback and select text for instant retry (zero popups).
pub fn prompt_password_frictionless<T, F>(
    owner: HWND,
    theme: ThemeMode,
    archive_name: &str,
    mut verifier: F,
) -> Option<(String, T)>
where
    F: FnMut(&str) -> Result<T, BzipError>,
{
    let Ok(d2d) = D2dContext::new() else { return None };
    let mut state = Box::new(PwModalState::<T> {
        owner, d2d, theme,
        archive_name: archive_name.to_owned(),
        edit_hwnd: HWND::default(),
        edit_res: None,
        show_password: true, // Default ON per bzip v2.0 spec
        error_text: String::new(),
        verifier: &mut verifier,
        result: None,
        dpi: 96.0, w: DLG_W, h: DLG_H,
        hovered: None, tracking: false,
        toggle_r: rect_f(0.0, 0.0, 0.0, 0.0),
        cancel_r: rect_f(0.0, 0.0, 0.0, 0.0),
        unlock_r: rect_f(0.0, 0.0, 0.0, 0.0),
        done: false,
    });
    let ptr = (&mut *state as *mut PwModalState<T>) as *mut c_void;

    unsafe {
        let Some((hwnd, dpi)) = create_modal_window(
            owner, "BzipPasswordPromptModal", "Unlock Archive", DLG_W, DLG_H, theme, Some(pw_wnd_proc::<T>), ptr,
        ) else { return None };
        state.dpi = dpi;

        let pal = theme.palette();
        let res = EditStyleResources::new(dpi, pal.toolbar_bg, pal.text_primary);
        let edit_r = rect_f(26.0, 76.0, DLG_W - 92.0, 100.0);
        if let Some(ed) = create_themed_edit(hwnd, edit_r, dpi, res.font, 0) {
            state.edit_hwnd = ed;
            // Show Password ON by default -> password char = 0
            SendMessageW(ed, EM_SETPASSWORDCHAR_MSG, WPARAM(0), LPARAM(0));
            let _ = SetFocus(ed);
        }
        state.edit_res = Some(res);
        let _ = InvalidateRect(hwnd, None, false);

        let mut msg = MSG::default();
        while !state.done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                let vk = msg.wParam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    close_modal_window(hwnd, owner);
                    continue;
                } else if vk == VK_RETURN.0 {
                    try_submit_password(hwnd, &mut state);
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    state.result.take()
}

unsafe fn try_submit_password<T>(hwnd: HWND, st: &mut PwModalState<T>) {
    let pw = read_edit_text(st.edit_hwnd);
    if pw.is_empty() {
        st.error_text = "Enter a password to unlock".to_owned();
        let _ = SetFocus(st.edit_hwnd);
        let _ = InvalidateRect(hwnd, None, false);
        return;
    }
    match (st.verifier)(&pw) {
        Ok(val) => {
            st.result = Some((pw, val));
            close_modal_window(hwnd, st.owner);
        }
        Err(BzipError::WrongPassword | BzipError::PasswordRequired) => {
            st.error_text = "Incorrect password — try again".to_owned();
            let _ = SetFocus(st.edit_hwnd);
            select_all_edit(st.edit_hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
        Err(e) => {
            st.error_text = format!("Could not unlock: {e}");
            let _ = SetFocus(st.edit_hwnd);
            select_all_edit(st.edit_hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

unsafe extern "system" fn pw_wnd_proc<T>(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PwModalState<T>;
    if ptr.is_null() { return DefWindowProcW(hwnd, msg, wparam, lparam); }
    let st = &mut *ptr;

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_CTLCOLOREDIT => {
            if let Some(ref res) = st.edit_res {
                let hdc = HDC(wparam.0 as *mut c_void);
                SetTextColor(hdc, res.fg_ref);
                SetBkColor(hdc, res.bg_ref);
                return LRESULT(res.bg_brush.0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let w_px = (rc.right - rc.left).max(1) as u32;
            let h_px = (rc.bottom - rc.top).max(1) as u32;
            let scale = st.dpi / 96.0;
            st.w = (w_px as f32) / scale;
            st.h = (h_px as f32) / scale;
            if st.d2d.ensure_target(hwnd, w_px, h_px, st.dpi).is_ok() {
                render_pw_dialog(st);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !st.tracking {
                let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
                st.tracking = true;
            }
            let (x, y) = dip_pos(lparam, st.dpi);
            let hov = if hit_rect(st.toggle_r, x, y) { Some(PwBtn::ToggleShow) }
                      else if hit_rect(st.unlock_r, x, y) { Some(PwBtn::Unlock) }
                      else if hit_rect(st.cancel_r, x, y) { Some(PwBtn::Cancel) }
                      else { None };
            if hov != st.hovered { st.hovered = hov; let _ = InvalidateRect(hwnd, None, false); }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            st.tracking = false;
            if st.hovered.is_some() { st.hovered = None; let _ = InvalidateRect(hwnd, None, false); }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT && st.hovered.is_some() {
                if let Ok(hand) = LoadCursorW(None, IDC_HAND) { SetCursor(hand); }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = dip_pos(lparam, st.dpi);
            if hit_rect(st.toggle_r, x, y) {
                st.show_password = !st.show_password;
                let ch = if st.show_password { 0usize } else { '●' as usize };
                SendMessageW(st.edit_hwnd, EM_SETPASSWORDCHAR_MSG, WPARAM(ch), LPARAM(0));
                let _ = InvalidateRect(st.edit_hwnd, None, true);
                let _ = SetFocus(st.edit_hwnd);
                let _ = InvalidateRect(hwnd, None, false);
            } else if hit_rect(st.unlock_r, x, y) {
                try_submit_password(hwnd, st);
            } else if hit_rect(st.cancel_r, x, y) {
                close_modal_window(hwnd, st.owner);
            }
            LRESULT(0)
        }
        WM_CLOSE => { close_modal_window(hwnd, st.owner); LRESULT(0) }
        WM_DESTROY => { st.done = true; LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn render_pw_dialog<T>(st: &mut PwModalState<T>) {
    let Some(rt) = st.d2d.rt.clone() else { return };
    let pal = st.theme.palette();
    let (w, h) = (st.w, st.h);

    unsafe { rt.BeginDraw(); rt.Clear(Some(&pal.window_bg)); }

    icons::draw_key(&rt, 20.0, 22.0, pal.accent, st.d2d.round_stroke.as_ref());
    D2dContext::draw_text(&rt, "Password Required", &st.d2d.font_ui_med, rect_f(42.0, 18.0, w - 20.0, 36.0), pal.text_primary);
    D2dContext::draw_text(&rt, &st.archive_name, &st.d2d.font_small, rect_f(20.0, 40.0, w - 20.0, 58.0), pal.text_secondary);

    // Input frame surrounding native EDIT + Show/Hide toggle button
    let input_frame = rect_f(18.0, 68.0, w - 84.0, 108.0);
    let border = if st.error_text.is_empty() { pal.border } else { pal.danger_border };
    D2dContext::fill_round_rect(&rt, input_frame, 6.0, pal.toolbar_bg, Some(border));

    st.toggle_r = rect_f(w - 76.0, 68.0, w - 18.0, 108.0);
    let tog_bg = if st.hovered == Some(PwBtn::ToggleShow) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, st.toggle_r, 6.0, tog_bg, Some(pal.border));
    let tog_lbl = if st.show_password { "Hide" } else { "Show" };
    D2dContext::draw_text(&rt, tog_lbl, &st.d2d.font_ui_center, st.toggle_r, pal.text_primary);

    // Inline feedback line (zero popup!)
    if !st.error_text.is_empty() {
        D2dContext::draw_text(&rt, &st.error_text, &st.d2d.font_small, rect_f(20.0, 114.0, w - 20.0, 136.0), pal.danger_text);
    } else {
        let hint = "Show Password is on by default · Successful passwords are saved to Smart Vault";
        D2dContext::draw_text(&rt, hint, &st.d2d.font_small, rect_f(20.0, 114.0, w - 20.0, 136.0), pal.text_muted);
    }

    // Footer buttons
    let by0 = h - 46.0;
    let by1 = h - 14.0;
    st.unlock_r = rect_f(w - 114.0, by0, w - 18.0, by1);
    st.cancel_r = rect_f(st.unlock_r.left - 92.0, by0, st.unlock_r.left - 10.0, by1);

    let c_bg = if st.hovered == Some(PwBtn::Cancel) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, st.cancel_r, 6.0, c_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Cancel", &st.d2d.font_ui_center, st.cancel_r, pal.text_primary);

    let u_bg = if st.hovered == Some(PwBtn::Unlock) { pal.button_hover } else { pal.accent_bg };
    D2dContext::fill_round_rect(&rt, st.unlock_r, 6.0, u_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Unlock", &st.d2d.font_ui_center, st.unlock_r, pal.accent);

    st.d2d.end_draw();
}

fn dip_pos(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let s = dpi / 96.0;
    ((((lparam.0 & 0xFFFF) as i16) as f32) / s, ((((lparam.0 >> 16) & 0xFFFF) as i16) as f32) / s)
}