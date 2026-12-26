use crate::core::model::{CompressFormat, CompressOptions};
use crate::core::ops::default_compress_output;
use crate::ui::d2d::D2dContext;
use crate::ui::dialog_compress_render::*;
use crate::ui::file_dialogs::{pick_files_for_compress, pick_folder_dialog, pick_save_archive_dialog};
use crate::ui::modal::*;
use crate::ui::theme::ThemeMode;
use std::ffi::c_void;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, SetBkColor, SetTextColor, HDC, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const DLG_W: f32 = 540.0;
const DLG_H: f32 = 326.0;

struct CmpModalState {
    owner: HWND,
    d2d: D2dContext,
    theme: ThemeMode,
    inputs: Vec<PathBuf>,
    format: CompressFormat,
    rar_available: bool,
    level: u8,
    encrypt_headers: bool,
    out_edit: HWND,
    pw_edit: HWND,
    edit_res: Option<EditStyleResources>,
    layout: CmpLayout,
    hovered: Option<CmpBtn>,
    error: String,
    result: Option<CompressOptions>,
    dpi: f32,
    w: f32,
    h: f32,
    tracking: bool,
    done: bool,
}

pub fn show_compress_dialog(owner: HWND, theme: ThemeMode, rar_available: bool, initial_inputs: Vec<PathBuf>) -> Option<CompressOptions> {
    let Ok(d2d) = D2dContext::new() else { return None };
    let mut state = Box::new(CmpModalState {
        owner, d2d, theme,
        inputs: initial_inputs,
        format: CompressFormat::Zip,
        rar_available,
        level: 5,
        encrypt_headers: true,
        out_edit: HWND::default(),
        pw_edit: HWND::default(),
        edit_res: None,
        layout: CmpLayout::default(),
        hovered: None,
        error: String::new(),
        result: None,
        dpi: 96.0, w: DLG_W, h: DLG_H, tracking: false, done: false,
    });
    let ptr = (&mut *state as *mut CmpModalState) as *mut c_void;

    unsafe {
        let Some((hwnd, dpi)) = create_modal_window(
            owner, "BzipCompressModal", "Create Archive", DLG_W, DLG_H, theme, Some(cmp_wnd_proc), ptr,
        ) else { return None };
        state.dpi = dpi;

        let pal = theme.palette();
        let res = EditStyleResources::new(dpi, pal.toolbar_bg, pal.text_primary);
        if let Some(ed) = create_themed_edit(hwnd, rect_f(96.0, 179.0, DLG_W - 114.0, 200.0), dpi, res.font, 0) {
            state.out_edit = ed;
            if !state.inputs.is_empty() { sync_output_ext(&mut state); }
        }
        if let Some(pw) = create_themed_edit(hwnd, rect_f(96.0, 225.0, DLG_W - 186.0, 246.0), dpi, res.font, 0) {
            state.pw_edit = pw;
            SendMessageW(pw, EM_SETPASSWORDCHAR_MSG, WPARAM(0), LPARAM(0));
        }
        state.edit_res = Some(res);
        let _ = InvalidateRect(hwnd, None, false);

        let mut msg = MSG::default();
        while !state.done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                let vk = msg.wParam.0 as u16;
                if vk == VK_ESCAPE.0 { close_modal_window(hwnd, owner); continue; }
                if vk == VK_RETURN.0 { submit_compress(hwnd, &mut state); continue; }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    state.result.take()
}

unsafe fn submit_compress(hwnd: HWND, st: &mut CmpModalState) {
    if st.inputs.is_empty() {
        st.error = "Add at least one file or folder first".to_owned();
        let _ = InvalidateRect(hwnd, None, false);
        return;
    }
    let out_raw = read_edit_text(st.out_edit);
    let out_trimmed = out_raw.trim();
    if out_trimmed.is_empty() {
        st.error = "Specify an output archive path".to_owned();
        let _ = InvalidateRect(hwnd, None, false);
        return;
    }
    let pw_raw = read_edit_text(st.pw_edit);
    let password = (!pw_raw.is_empty()).then_some(pw_raw);
    let level = if st.format == CompressFormat::Rar {
        match st.level { 0 => 0, 3 => 2, 5 => 3, _ => 5 }
    } else {
        st.level
    };
    st.result = Some(CompressOptions {
        output: PathBuf::from(out_trimmed),
        inputs: st.inputs.clone(),
        format: st.format,
        level,
        password,
        encrypt_headers: st.encrypt_headers && st.format != CompressFormat::Zip,
    });
    close_modal_window(hwnd, st.owner);
}

unsafe fn sync_output_ext(st: &mut CmpModalState) {
    let cur = read_edit_text(st.out_edit);
    let trimmed = cur.trim();
    let next = if trimmed.is_empty() {
        if st.inputs.is_empty() { return; }
        default_compress_output(&st.inputs, st.format)
    } else {
        let mut p = PathBuf::from(trimmed);
        let ext = match st.format { CompressFormat::Zip => "zip", CompressFormat::SevenZ => "7z", CompressFormat::Rar => "rar" };
        p.set_extension(ext);
        p
    };
    set_edit_text(st.out_edit, &next.to_string_lossy());
}

unsafe extern "system" fn cmp_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CmpModalState;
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
            let (w_px, h_px) = ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32);
            let scale = st.dpi / 96.0;
            st.w = (w_px as f32) / scale;
            st.h = (h_px as f32) / scale;
            if st.d2d.ensure_target(hwnd, w_px, h_px, st.dpi).is_ok() {
                let props = CmpViewProps {
                    theme: st.theme, w: st.w, h: st.h, inputs: &st.inputs,
                    format: st.format, rar_available: st.rar_available,
                    level: st.level, encrypt_headers: st.encrypt_headers,
                    hovered: st.hovered, error: &st.error,
                };
                st.layout = render_compress_dlg(&mut st.d2d, &props);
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
            let hov = hit_cmp_btn(&st.layout, x, y);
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
            if let Some(btn) = hit_cmp_btn(&st.layout, x, y) {
                st.error.clear();
                match btn {
                    CmpBtn::AddFiles => {
                        for f in pick_files_for_compress(hwnd) {
                            if !st.inputs.contains(&f) { st.inputs.push(f); }
                        }
                        if read_edit_text(st.out_edit).trim().is_empty() && !st.inputs.is_empty() {
                            sync_output_ext(st);
                        }
                    }
                    CmpBtn::AddFolder => {
                        if let Some(dir) = pick_folder_dialog(hwnd, "Add Folder to Archive") {
                            if !st.inputs.contains(&dir) { st.inputs.push(dir); }
                            if read_edit_text(st.out_edit).trim().is_empty() { sync_output_ext(st); }
                        }
                    }
                    CmpBtn::ClearInputs => st.inputs.clear(),
                    CmpBtn::FmtZip => { st.format = CompressFormat::Zip; sync_output_ext(st); }
                    CmpBtn::Fmt7z => { st.format = CompressFormat::SevenZ; sync_output_ext(st); }
                    CmpBtn::FmtRar if st.rar_available => { st.format = CompressFormat::Rar; sync_output_ext(st); }
                    CmpBtn::Lvl0 => st.level = 0,
                    CmpBtn::Lvl3 => st.level = 3,
                    CmpBtn::Lvl5 => st.level = 5,
                    CmpBtn::Lvl9 => st.level = 9,
                    CmpBtn::SaveAs => {
                        let cur = read_edit_text(st.out_edit);
                        let sug = if cur.trim().is_empty() { default_compress_output(&st.inputs, st.format) } else { PathBuf::from(cur.trim()) };
                        if let Some(p) = pick_save_archive_dialog(hwnd, st.format, &sug) {
                            set_edit_text(st.out_edit, &p.to_string_lossy());
                        }
                    }
                    CmpBtn::EncHeaders if st.format != CompressFormat::Zip => st.encrypt_headers = !st.encrypt_headers,
                    CmpBtn::Cancel => { close_modal_window(hwnd, st.owner); return LRESULT(0); }
                    CmpBtn::Create => { submit_compress(hwnd, st); return LRESULT(0); }
                    _ => {}
                }
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_CLOSE => { close_modal_window(hwnd, st.owner); LRESULT(0) }
        WM_DESTROY => { st.done = true; LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn dip_pos(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let s = dpi / 96.0;
    ((((lparam.0 & 0xFFFF) as i16) as f32) / s, ((((lparam.0 >> 16) & 0xFFFF) as i16) as f32) / s)
}