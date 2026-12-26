use crate::core::cleanup::DeletePlan;
use crate::ui::d2d::D2dContext;
use crate::ui::icons;
use crate::ui::modal::*;
use crate::ui::theme::ThemeMode;
use crate::ui::tree::format_bytes;
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const DLG_W: f32 = 470.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Btn { Cancel, Confirm }

struct DeleteModalState<'a> {
    owner: HWND,
    d2d: D2dContext,
    theme: ThemeMode,
    plan: &'a DeletePlan,
    dpi: f32,
    w: f32,
    h: f32,
    hovered: Option<Btn>,
    tracking: bool,
    cancel_r: D2D_RECT_F,
    confirm_r: D2D_RECT_F,
    confirmed: bool,
    done: bool,
}

pub fn confirm_delete_archive(owner: HWND, theme: ThemeMode, plan: &DeletePlan) -> bool {
    let Ok(d2d) = D2dContext::new() else { return false };
    let extra_rows = plan.volumes.len().min(6) as f32;
    let dlg_h = if plan.volumes.len() > 1 { 210.0 + extra_rows * 20.0 } else { 205.0 };

    let mut state = Box::new(DeleteModalState {
        owner, d2d, theme, plan, dpi: 96.0, w: DLG_W, h: dlg_h,
        hovered: None, tracking: false,
        cancel_r: rect_f(0.0, 0.0, 0.0, 0.0),
        confirm_r: rect_f(0.0, 0.0, 0.0, 0.0),
        confirmed: false, done: false,
    });
    let ptr = (&mut *state as *mut DeleteModalState) as *mut c_void;

    unsafe {
        let Some((hwnd, dpi)) = create_modal_window(
            owner, "BzipDeleteConfirmModal", "Delete Archive", DLG_W, dlg_h, theme, Some(del_wnd_proc), ptr,
        ) else { return false };
        state.dpi = dpi;

        let mut msg = MSG::default();
        while !state.done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                let vk = msg.wParam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    close_modal_window(hwnd, owner);
                    continue;
                } else if vk == VK_RETURN.0 {
                    state.confirmed = true;
                    close_modal_window(hwnd, owner);
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    state.confirmed
}

unsafe extern "system" fn del_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DeleteModalState;
    if ptr.is_null() { return DefWindowProcW(hwnd, msg, wparam, lparam); }
    let st = &mut *ptr;

    match msg {
        WM_ERASEBKGND => LRESULT(1),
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
                render_delete_dialog(st);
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
            let hov = if hit_rect(st.confirm_r, x, y) { Some(Btn::Confirm) }
                      else if hit_rect(st.cancel_r, x, y) { Some(Btn::Cancel) }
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
            if hit_rect(st.confirm_r, x, y) {
                st.confirmed = true;
                close_modal_window(hwnd, st.owner);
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

fn render_delete_dialog(st: &mut DeleteModalState) {
    let Some(rt) = st.d2d.rt.clone() else { return };
    let pal = st.theme.palette();
    let (w, h) = (st.w, st.h);

    unsafe { rt.BeginDraw(); rt.Clear(Some(&pal.window_bg)); }

    // Header banner
    let icon_box = rect_f(18.0, 18.0, 48.0, 48.0);
    D2dContext::fill_round_rect(&rt, icon_box, 8.0, pal.danger_bg, Some(pal.danger_border));
    icons::draw_trash(&rt, 25.5, 25.0, pal.danger_text, st.d2d.round_stroke.as_ref());

    let heading = if st.plan.volumes.len() > 1 {
        format!("Permanently delete {} archive parts?", st.plan.volumes.len())
    } else {
        "Permanently delete this archive?".to_owned()
    };
    D2dContext::draw_text(&rt, &heading, &st.d2d.font_ui_med, rect_f(60.0, 18.0, w - 18.0, 36.0), pal.text_primary);
    let sub = format!("Total size: {} · Also clears isolated temp cache", format_bytes(st.plan.total_bytes));
    D2dContext::draw_text(&rt, &sub, &st.d2d.font_small, rect_f(60.0, 36.0, w - 18.0, 52.0), pal.text_secondary);

    // Path & multi-part list card
    let card_bottom = h - 62.0;
    let card_r = rect_f(18.0, 62.0, w - 18.0, card_bottom);
    D2dContext::fill_round_rect(&rt, card_r, 8.0, pal.toolbar_bg, Some(pal.border));

    let path_str = st.plan.primary_path.display().to_string();
    D2dContext::draw_text(&rt, &path_str, &st.d2d.font_small_wrap, rect_f(28.0, 72.0, w - 28.0, 112.0), pal.text_primary);

    if st.plan.volumes.len() > 1 {
        D2dContext::draw_hline(&rt, 28.0, w - 28.0, 114.0, pal.border);
        let mut y = 120.0;
        for (i, vol) in st.plan.volumes.iter().take(5).enumerate() {
            let vname = vol.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let line = format!("• {vname}");
            D2dContext::draw_text(&rt, &line, &st.d2d.font_small, rect_f(30.0, y, w - 28.0, y + 18.0), pal.text_secondary);
            y += 19.0;
            if i == 4 && st.plan.volumes.len() > 5 {
                let rem = format!("… and {} more parts", st.plan.volumes.len() - 5);
                D2dContext::draw_text(&rt, &rem, &st.d2d.font_small, rect_f(30.0, y, w - 28.0, y + 18.0), pal.text_muted);
            }
        }
    } else {
        let note = "This removes the archive directly from disk and cannot be undone.";
        D2dContext::draw_text(&rt, note, &st.d2d.font_small, rect_f(28.0, card_bottom - 26.0, w - 28.0, card_bottom - 6.0), pal.text_muted);
    }

    // Footer buttons
    let by0 = h - 46.0;
    let by1 = h - 14.0;
    st.confirm_r = rect_f(w - 166.0, by0, w - 18.0, by1);
    st.cancel_r = rect_f(st.confirm_r.left - 92.0, by0, st.confirm_r.left - 10.0, by1);

    let c_bg = if st.hovered == Some(Btn::Cancel) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, st.cancel_r, 6.0, c_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Cancel", &st.d2d.font_ui_center, st.cancel_r, pal.text_primary);

    let d_bg = if st.hovered == Some(Btn::Confirm) { pal.danger_hover } else { pal.danger_bg };
    D2dContext::fill_round_rect(&rt, st.confirm_r, 6.0, d_bg, Some(pal.danger_border));
    D2dContext::draw_text(&rt, "Delete Permanently", &st.d2d.font_ui_center, st.confirm_r, pal.danger_text);

    st.d2d.end_draw();
}

fn dip_pos(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let s = dpi / 96.0;
    ((((lparam.0 & 0xFFFF) as i16) as f32) / s, ((((lparam.0 >> 16) & 0xFFFF) as i16) as f32) / s)
}