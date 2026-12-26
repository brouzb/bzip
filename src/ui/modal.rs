use crate::core::encoding::to_wide_null;
use crate::ui::theme::{apply_window_titlebar_theme, ThemeMode};
use crate::ui::win_helpers::window_dpi;
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, HBRUSH, HFONT, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const EM_SETSEL_MSG: u32 = 0x00B1;
pub const EM_SETPASSWORDCHAR_MSG: u32 = 0x00CC;
pub const ES_AUTOHSCROLL_STYLE: u32 = 0x0080;
pub const ES_NUMBER_STYLE: u32 = 0x2000;
pub const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

pub fn rect_f(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
}

pub fn hit_rect(r: D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

pub fn colorref_from_d2d(c: D2D1_COLOR_F) -> COLORREF {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    COLORREF(r | (g << 8) | (b << 16))
}

pub struct EditStyleResources {
    pub font: HFONT,
    pub bg_brush: HBRUSH,
    pub bg_ref: COLORREF,
    pub fg_ref: COLORREF,
}

impl EditStyleResources {
    pub fn new(dpi: f32, bg: D2D1_COLOR_F, fg: D2D1_COLOR_F) -> Self {
        let px_h = -((13.5 * dpi / 96.0).round() as i32);
        let face = to_wide_null("Segoe UI");
        let font = unsafe {
            CreateFontW(px_h, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, PCWSTR(face.as_ptr()))
        };
        let bg_ref = colorref_from_d2d(bg);
        let fg_ref = colorref_from_d2d(fg);
        let bg_brush = unsafe { CreateSolidBrush(bg_ref) };
        Self { font, bg_brush, bg_ref, fg_ref }
    }
}

impl Drop for EditStyleResources {
    fn drop(&mut self) {
        unsafe {
            if !self.font.0.is_null() { let _ = DeleteObject(HGDIOBJ(self.font.0)); }
            if !self.bg_brush.0.is_null() { let _ = DeleteObject(HGDIOBJ(self.bg_brush.0)); }
        }
    }
}

pub unsafe fn create_modal_window(
    owner: HWND,
    class_name: &str,
    title: &str,
    dip_w: f32,
    dip_h: f32,
    theme: ThemeMode,
    wnd_proc: WNDPROC,
    user_ptr: *mut c_void,
) -> Option<(HWND, f32)> {
    let hinst = GetModuleHandleW(None).ok()?;
    let cls_w = to_wide_null(class_name);
    let title_w = to_wide_null(title);

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: wnd_proc,
        hInstance: hinst.into(),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        lpszClassName: PCWSTR(cls_w.as_ptr()),
        ..Default::default()
    };
    RegisterClassExW(&wc);

    let dpi = window_dpi(owner);
    let scale = dpi / 96.0;
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let mut wr = RECT {
        left: 0,
        top: 0,
        right: (dip_w * scale).round() as i32,
        bottom: (dip_h * scale).round() as i32,
    };
    let _ = AdjustWindowRectEx(&mut wr, style, false, WS_EX_DLGMODALFRAME);
    let win_w = wr.right - wr.left;
    let win_h = wr.bottom - wr.top;

    let mut owner_rc = RECT::default();
    let (x, y) = if GetWindowRect(owner, &mut owner_rc).is_ok() {
        let ox = owner_rc.left + ((owner_rc.right - owner_rc.left) - win_w) / 2;
        let oy = owner_rc.top + ((owner_rc.bottom - owner_rc.top) - win_h) / 2;
        (ox.max(20), oy.max(20))
    } else {
        (CW_USEDEFAULT, CW_USEDEFAULT)
    };

    let hwnd = CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        PCWSTR(cls_w.as_ptr()),
        PCWSTR(title_w.as_ptr()),
        style,
        x, y, win_w, win_h,
        owner,
        None,
        hinst,
        Some(user_ptr),
    ).ok()?;

    apply_window_titlebar_theme(hwnd, theme);
    let _ = EnableWindow(owner, false);
    let _ = ShowWindow(hwnd, SW_SHOW);
    Some((hwnd, dpi))
}

pub unsafe fn close_modal_window(hwnd: HWND, owner: HWND) {
    let _ = EnableWindow(owner, true);
    let _ = SetForegroundWindow(owner);
    let _ = DestroyWindow(hwnd);
}

pub unsafe fn create_themed_edit(
    parent: HWND,
    dip_rect: D2D_RECT_F,
    dpi: f32,
    font: HFONT,
    extra_style: u32,
) -> Option<HWND> {
    let scale = dpi / 96.0;
    let cls = to_wide_null("EDIT");
    let empty = to_wide_null("");
    let hinst = GetModuleHandleW(None).ok()?;
    let style = WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL_STYLE | extra_style);
    let edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        PCWSTR(cls.as_ptr()),
        PCWSTR(empty.as_ptr()),
        style,
        (dip_rect.left * scale).round() as i32,
        (dip_rect.top * scale).round() as i32,
        ((dip_rect.right - dip_rect.left) * scale).round() as i32,
        ((dip_rect.bottom - dip_rect.top) * scale).round() as i32,
        parent,
        None,
        hinst,
        None,
    ).ok()?;
    SendMessageW(edit, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    Some(edit)
}

pub unsafe fn read_edit_text(edit: HWND) -> String {
    let len = GetWindowTextLengthW(edit);
    if len <= 0 { return String::new(); }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(edit, &mut buf) as usize;
    String::from_utf16_lossy(&buf[..copied])
}

pub unsafe fn set_edit_text(edit: HWND, text: &str) {
    let w = to_wide_null(text);
    let _ = SetWindowTextW(edit, PCWSTR(w.as_ptr()));
}

pub unsafe fn select_all_edit(edit: HWND) {
    SendMessageW(edit, EM_SETSEL_MSG, WPARAM(0), LPARAM(-1));
}