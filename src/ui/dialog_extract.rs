use crate::core::uac::needs_elevation_for_dir;
use crate::ui::d2d::D2dContext;
use crate::ui::icons;
use crate::ui::file_dialogs::pick_folder_dialog;
use crate::ui::modal::*;
use crate::ui::theme::ThemeMode;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, SetBkColor, SetTextColor, HDC, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const DLG_W: f32 = 500.0;
const DLG_H: f32 = 258.0;
const EN_CHANGE_CODE: u16 = 0x0300;

#[derive(Debug, Clone)]
pub struct ExtractDialogResult {
    pub destination: PathBuf,
    pub only_selected: bool,
    pub overwrite: bool,
    pub open_folder: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExtBtn { Browse, ScopeAll, ScopeSel, Overwrite, OpenFolder, Cancel, Confirm }

struct ExtModalState {
    owner: HWND,
    d2d: D2dContext,
    theme: ThemeMode,
    archive_name: String,
    total_items: usize,
    selected_count: usize,
    dest_edit: HWND,
    edit_res: Option<EditStyleResources>,
    only_selected: bool, overwrite: bool, open_folder: bool, needs_uac: bool,
    error_text: String,
    result: Option<ExtractDialogResult>,
    dpi: f32, w: f32, h: f32, hovered: Option<ExtBtn>, tracking: bool,
    browse_r: D2D_RECT_F, scope_all_r: D2D_RECT_F, scope_sel_r: D2D_RECT_F,
    overwrite_r: D2D_RECT_F, open_dir_r: D2D_RECT_F, cancel_r: D2D_RECT_F, confirm_r: D2D_RECT_F,
    done: bool,
}

pub fn show_extract_dialog(
    owner: HWND,
    theme: ThemeMode,
    archive_name: &str,
    default_dest: &Path,
    total_items: usize,
    selected_count: usize,
) -> Option<ExtractDialogResult> {
    let Ok(d2d) = D2dContext::new() else { return None };
    let mut state = Box::new(ExtModalState {
        owner, d2d, theme,
        archive_name: archive_name.to_owned(),
        total_items, selected_count,
        dest_edit: HWND::default(), edit_res: None,
        only_selected: selected_count > 0,
        overwrite: true, open_folder: true,
        needs_uac: needs_elevation_for_dir(default_dest),
        error_text: String::new(), result: None,
        dpi: 96.0, w: DLG_W, h: DLG_H, hovered: None, tracking: false,
        browse_r: rect_f(0.0, 0.0, 0.0, 0.0),
        scope_all_r: rect_f(0.0, 0.0, 0.0, 0.0),
        scope_sel_r: rect_f(0.0, 0.0, 0.0, 0.0),
        overwrite_r: rect_f(0.0, 0.0, 0.0, 0.0),
        open_dir_r: rect_f(0.0, 0.0, 0.0, 0.0),
        cancel_r: rect_f(0.0, 0.0, 0.0, 0.0),
        confirm_r: rect_f(0.0, 0.0, 0.0, 0.0),
        done: false,
    });
    let ptr = (&mut *state as *mut ExtModalState) as *mut c_void;

    unsafe {
        let Some((hwnd, dpi)) = create_modal_window(
            owner, "BzipExtractModal", "Extract Archive", DLG_W, DLG_H, theme, Some(ext_wnd_proc), ptr,
        ) else { return None };
        state.dpi = dpi;

        let pal = theme.palette();
        let res = EditStyleResources::new(dpi, pal.toolbar_bg, pal.text_primary);
        if let Some(ed) = create_themed_edit(hwnd, rect_f(26.0, 74.0, DLG_W - 118.0, 96.0), dpi, res.font, 0) {
            state.dest_edit = ed;
            set_edit_text(ed, &default_dest.to_string_lossy());
            let _ = SetFocus(ed);
            select_all_edit(ed);
        }
        state.edit_res = Some(res);
        let _ = InvalidateRect(hwnd, None, false);

        let mut msg = MSG::default();
        while !state.done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                let vk = msg.wParam.0 as u16;
                if vk == VK_ESCAPE.0 { close_modal_window(hwnd, owner); continue; }
                if vk == VK_RETURN.0 { submit_extract(hwnd, &mut state); continue; }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    state.result.take()
}

unsafe fn submit_extract(hwnd: HWND, st: &mut ExtModalState) {
    let raw = read_edit_text(st.dest_edit);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        st.error_text = "Choose a destination folder".to_owned();
        let _ = InvalidateRect(hwnd, None, false);
        return;
    }
    st.result = Some(ExtractDialogResult {
        destination: PathBuf::from(trimmed),
        only_selected: st.only_selected && st.selected_count > 0,
        overwrite: st.overwrite,
        open_folder: st.open_folder,
    });
    close_modal_window(hwnd, st.owner);
}

unsafe extern "system" fn ext_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ExtModalState;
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
        WM_COMMAND => {
            if ((wparam.0 >> 16) as u16) == EN_CHANGE_CODE && lparam.0 == st.dest_edit.0 as isize {
                let txt = read_edit_text(st.dest_edit);
                st.needs_uac = !txt.trim().is_empty() && needs_elevation_for_dir(Path::new(txt.trim()));
                st.error_text.clear();
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (w_px, h_px) = ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32);
            let scale = st.dpi / 96.0;
            st.w = (w_px as f32) / scale;
            st.h = (h_px as f32) / scale;
            if st.d2d.ensure_target(hwnd, w_px, h_px, st.dpi).is_ok() { render_extract_dlg(st); }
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
            let hov = hit_ext_btn(st, x, y);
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
            match hit_ext_btn(st, x, y) {
                Some(ExtBtn::Browse) => {
                    if let Some(dir) = pick_folder_dialog(hwnd, "Select Extraction Folder") {
                        set_edit_text(st.dest_edit, &dir.to_string_lossy());
                        st.needs_uac = needs_elevation_for_dir(&dir);
                    }
                }
                Some(ExtBtn::ScopeAll) => st.only_selected = false,
                Some(ExtBtn::ScopeSel) if st.selected_count > 0 => st.only_selected = true,
                Some(ExtBtn::Overwrite) => st.overwrite = !st.overwrite,
                Some(ExtBtn::OpenFolder) => st.open_folder = !st.open_folder,
                Some(ExtBtn::Cancel) => { close_modal_window(hwnd, st.owner); return LRESULT(0); }
                Some(ExtBtn::Confirm) => { submit_extract(hwnd, st); return LRESULT(0); }
                _ => {}
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_CLOSE => { close_modal_window(hwnd, st.owner); LRESULT(0) }
        WM_DESTROY => { st.done = true; LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn render_extract_dlg(st: &mut ExtModalState) {
    let Some(rt) = st.d2d.rt.clone() else { return };
    let pal = st.theme.palette();
    let (w, h) = (st.w, st.h);

    unsafe { rt.BeginDraw(); rt.Clear(Some(&pal.window_bg)); }

    icons::draw_extract(&rt, 18.0, 19.0, pal.accent, st.d2d.round_stroke.as_ref());
    D2dContext::draw_text(&rt, "Extract Destination", &st.d2d.font_ui_med, rect_f(40.0, 16.0, w - 20.0, 34.0), pal.text_primary);
    D2dContext::draw_text(&rt, &st.archive_name, &st.d2d.font_small, rect_f(18.0, 38.0, w - 20.0, 56.0), pal.text_secondary);

    D2dContext::fill_round_rect(&rt, rect_f(18.0, 66.0, w - 110.0, 104.0), 6.0, pal.toolbar_bg, Some(pal.border));
    st.browse_r = rect_f(w - 102.0, 66.0, w - 18.0, 104.0);
    let br_bg = if st.hovered == Some(ExtBtn::Browse) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, st.browse_r, 6.0, br_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Browse…", &st.d2d.font_ui_center, st.browse_r, pal.text_primary);

    // Scope selector pills
    st.scope_all_r = rect_f(18.0, 118.0, 178.0, 148.0);
    st.scope_sel_r = rect_f(186.0, 118.0, 358.0, 148.0);
    let all_lbl = format!("All items ({})", st.total_items);
    let sel_lbl = format!("Selected ({})", st.selected_count);
    draw_pill(&rt, &st.d2d, &pal, st.scope_all_r, &all_lbl, !st.only_selected, true, st.hovered == Some(ExtBtn::ScopeAll));
    draw_pill(&rt, &st.d2d, &pal, st.scope_sel_r, &sel_lbl, st.only_selected && st.selected_count > 0, st.selected_count > 0, st.hovered == Some(ExtBtn::ScopeSel));

    // Option toggles
    st.overwrite_r = rect_f(18.0, 158.0, 198.0, 186.0);
    st.open_dir_r = rect_f(206.0, 158.0, 412.0, 186.0);
    draw_pill(&rt, &st.d2d, &pal, st.overwrite_r, if st.overwrite { "✓ Overwrite existing" } else { "Skip existing" }, st.overwrite, true, st.hovered == Some(ExtBtn::Overwrite));
    draw_pill(&rt, &st.d2d, &pal, st.open_dir_r, if st.open_folder { "✓ Open folder after extract" } else { "Keep window only" }, st.open_folder, true, st.hovered == Some(ExtBtn::OpenFolder));

    // Smart UAC status / error line
    if !st.error_text.is_empty() {
        D2dContext::draw_text(&rt, &st.error_text, &st.d2d.font_small, rect_f(18.0, 192.0, w - 18.0, 210.0), pal.danger_text);
    } else if st.needs_uac {
        D2dContext::draw_text(&rt, "Protected folder detected — Smart UAC will request Admin permission", &st.d2d.font_small, rect_f(18.0, 192.0, w - 18.0, 210.0), pal.accent);
    }

    let (by0, by1) = (h - 44.0, h - 14.0);
    let conf_w = if st.needs_uac { 156.0 } else { 116.0 };
    st.confirm_r = rect_f(w - 18.0 - conf_w, by0, w - 18.0, by1);
    st.cancel_r = rect_f(st.confirm_r.left - 90.0, by0, st.confirm_r.left - 10.0, by1);
    let c_bg = if st.hovered == Some(ExtBtn::Cancel) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, st.cancel_r, 6.0, c_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Cancel", &st.d2d.font_ui_center, st.cancel_r, pal.text_primary);

    let ok_bg = if st.hovered == Some(ExtBtn::Confirm) { pal.button_hover } else { pal.accent_bg };
    D2dContext::fill_round_rect(&rt, st.confirm_r, 6.0, ok_bg, Some(pal.border));
    D2dContext::draw_text(&rt, if st.needs_uac { "Extract (Admin)" } else { "Extract" }, &st.d2d.font_ui_center, st.confirm_r, pal.accent);

    st.d2d.end_draw();
}

fn draw_pill(rt: &windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget, d2d: &D2dContext, pal: &crate::ui::theme::Palette, r: D2D_RECT_F, label: &str, active: bool, enabled: bool, hovered: bool) {
    let bg = if !enabled { pal.subbar_bg } else if active { pal.accent_bg } else if hovered { pal.button_hover } else { pal.button_bg };
    let fg = if !enabled { pal.text_muted } else if active { pal.accent } else { pal.text_primary };
    let bd = if active && enabled { pal.accent } else { pal.border };
    D2dContext::fill_round_rect(rt, r, 6.0, bg, Some(bd));
    D2dContext::draw_text(rt, label, &d2d.font_ui_center, r, fg);
}

fn hit_ext_btn(st: &ExtModalState, x: f32, y: f32) -> Option<ExtBtn> {
    if hit_rect(st.browse_r, x, y) { Some(ExtBtn::Browse) }
    else if hit_rect(st.scope_all_r, x, y) { Some(ExtBtn::ScopeAll) }
    else if hit_rect(st.scope_sel_r, x, y) { Some(ExtBtn::ScopeSel) }
    else if hit_rect(st.overwrite_r, x, y) { Some(ExtBtn::Overwrite) }
    else if hit_rect(st.open_dir_r, x, y) { Some(ExtBtn::OpenFolder) }
    else if hit_rect(st.cancel_r, x, y) { Some(ExtBtn::Cancel) }
    else if hit_rect(st.confirm_r, x, y) { Some(ExtBtn::Confirm) }
    else { None }
}

fn dip_pos(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let s = dpi / 96.0;
    ((((lparam.0 & 0xFFFF) as i16) as f32) / s, ((((lparam.0 >> 16) & 0xFFFF) as i16) as f32) / s)
}