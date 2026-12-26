use crate::ui::d2d::D2dContext;
use crate::ui::dialog_vault_render::*;
use crate::ui::modal::*;
use crate::ui::theme::ThemeMode;
use crate::ui::win_helpers::copy_text_to_clipboard;
use crate::vault::{read_timeout_seconds, write_timeout_seconds, PasswordVault, VaultEntry};
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, SetBkColor, SetTextColor, HDC, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const DLG_W: f32 = 580.0;
const DLG_H: f32 = 476.0;

struct VaultModalState<'a> {
    owner: HWND,
    d2d: D2dContext,
    theme: ThemeMode,
    vault: &'a mut PasswordVault,
    items: Vec<VaultEntry>,
    add_edit: HWND, timeout_edit: HWND, edit_res: Option<EditStyleResources>,
    dpi: f32, w: f32, h: f32,
    layout: VaultLayout,
    selected: Option<usize>, hovered_row: Option<usize>, hovered_btn: Option<VaultBtn>,
    scroll_y: f32, confirm_clear: bool, status: String, tracking: bool, done: bool,
}

impl VaultModalState<'_> {
    fn refresh_items(&mut self) {
        self.items = self.vault.all_candidates();
        if let Some(sel) = self.selected {
            if sel >= self.items.len() { self.selected = None; }
        }
        let list_h = (self.h - LIST_BOTTOM_PAD - LIST_TOP).max(1.0);
        let max_s = ((self.items.len() as f32) * VAULT_ROW_H - list_h).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_s);
    }

    fn max_scroll(&self) -> f32 {
        let list_h = (self.h - LIST_BOTTOM_PAD - LIST_TOP).max(1.0);
        ((self.items.len() as f32) * VAULT_ROW_H - list_h).max(0.0)
    }
}

pub fn open_vault_manager(owner: HWND, theme: ThemeMode, vault: &mut PasswordVault) {
    let Ok(d2d) = D2dContext::new() else { return };
    let items = vault.all_candidates();
    let status = format!("{} saved · {} total", vault.entries().len(), items.len());

    let mut state = Box::new(VaultModalState {
        owner, d2d, theme, vault, items,
        add_edit: HWND::default(),
        timeout_edit: HWND::default(),
        edit_res: None,
        dpi: 96.0, w: DLG_W, h: DLG_H,
        layout: VaultLayout::default(),
        selected: None, hovered_row: None, hovered_btn: None,
        scroll_y: 0.0, confirm_clear: false, status, tracking: false, done: false,
    });
    let ptr = (&mut *state as *mut VaultModalState) as *mut c_void;

    unsafe {
        let Some((hwnd, dpi)) = create_modal_window(
            owner, "BzipPasswordVaultModal", "Smart Password Vault", DLG_W, DLG_H, theme, Some(vault_wnd_proc), ptr,
        ) else { return };
        state.dpi = dpi;

        let pal = theme.palette();
        let res = EditStyleResources::new(dpi, pal.toolbar_bg, pal.text_primary);
        if let Some(ed) = create_themed_edit(hwnd, rect_f(26.0, 22.0, DLG_W - 116.0, 42.0), dpi, res.font, 0) {
            state.add_edit = ed;
            let _ = SetFocus(ed);
        }
        if let Some(to) = create_themed_edit(hwnd, rect_f(184.0, DLG_H - 40.0, 232.0, DLG_H - 20.0), dpi, res.font, ES_NUMBER_STYLE) {
            state.timeout_edit = to;
            set_edit_text(to, &read_timeout_seconds().to_string());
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
                    let focused = GetFocus();
                    if focused == state.timeout_edit {
                        save_timeout(hwnd, &mut state);
                    } else if focused == state.add_edit {
                        add_manual_password(hwnd, &mut state);
                    }
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn add_manual_password(hwnd: HWND, st: &mut VaultModalState<'_>) {
    let pw = read_edit_text(st.add_edit);
    let trimmed = pw.trim();
    if trimmed.is_empty() {
        st.status = "Type a password first".to_owned();
        let _ = InvalidateRect(hwnd, None, false);
        return;
    }
    let added = st.vault.add_manual(trimmed);
    match st.vault.save() {
        Ok(()) => {
            set_edit_text(st.add_edit, "");
            st.refresh_items();
            st.selected = st.items.iter().position(|e| e.password == trimmed);
            st.confirm_clear = false;
            st.status = if added { "Added manually (UseCount=0)".to_owned() } else { "Already in vault (marked manual)".to_owned() };
        }
        Err(e) => st.status = format!("Save failed: {e}"),
    }
    let _ = SetFocus(st.add_edit);
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe fn save_timeout(hwnd: HWND, st: &mut VaultModalState<'_>) {
    let raw = read_edit_text(st.timeout_edit);
    match raw.trim().parse::<u32>() {
        Ok(secs) if secs >= 1 => {
            let clamped = secs.clamp(1, 3600);
            if write_timeout_seconds(clamped).is_ok() {
                set_edit_text(st.timeout_edit, &clamped.to_string());
                st.status = format!("Timeout saved ({clamped}s)");
            } else {
                st.status = "Failed to save timeout".to_owned();
            }
        }
        _ => st.status = "Enter 1–3600 seconds".to_owned(),
    }
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe extern "system" fn vault_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut VaultModalState;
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
                let props = VaultViewProps {
                    theme: st.theme, w: st.w, h: st.h,
                    items: &st.items, user_count: st.vault.entries().len(),
                    selected: st.selected, hovered_row: st.hovered_row, hovered_btn: st.hovered_btn,
                    scroll_y: st.scroll_y, confirm_clear: st.confirm_clear, status: &st.status,
                };
                st.layout = render_vault_dialog(&mut st.d2d, &props);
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
            let (x, y) = dip_pos_vault(lparam, st.dpi);
            let btn = hit_vault_btn(&st.layout, x, y);
            let row = if btn.is_none() { hit_list_row(st, x, y) } else { None };
            if btn != st.hovered_btn || row != st.hovered_row {
                st.hovered_btn = btn;
                st.hovered_row = row;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            st.tracking = false;
            if st.hovered_btn.is_some() || st.hovered_row.is_some() {
                st.hovered_btn = None;
                st.hovered_row = None;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT && st.hovered_btn.is_some() {
                if let Ok(hand) = LoadCursorW(None, IDC_HAND) { SetCursor(hand); }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            st.scroll_y = (st.scroll_y - (delta / 120.0) * 60.0).clamp(0.0, st.max_scroll());
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = dip_pos_vault(lparam, st.dpi);
            if let Some(btn) = hit_vault_btn(&st.layout, x, y) {
                if btn != VaultBtn::ClearAll { st.confirm_clear = false; }
                handle_vault_btn(hwnd, st, btn);
            } else if let Some(row) = hit_list_row(st, x, y) {
                st.confirm_clear = false;
                st.selected = Some(row);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = dip_pos_vault(lparam, st.dpi);
            if let Some(row) = hit_list_row(st, x, y) {
                st.selected = Some(row);
                handle_vault_btn(hwnd, st, VaultBtn::Copy);
            }
            LRESULT(0)
        }
        WM_CLOSE => { close_modal_window(hwnd, st.owner); LRESULT(0) }
        WM_DESTROY => { st.done = true; LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_vault_btn(hwnd: HWND, st: &mut VaultModalState<'_>, btn: VaultBtn) {
    match btn {
        VaultBtn::Add => add_manual_password(hwnd, st),
        VaultBtn::Copy => {
            if let Some(pw) = st.selected.and_then(|i| st.items.get(i)).map(|e| e.password.clone()) {
                if copy_text_to_clipboard(hwnd, &pw) {
                    st.status = "Copied to clipboard!".to_owned();
                }
            }
        }
        VaultBtn::Delete => {
            if let Some(entry) = st.selected.and_then(|i| st.items.get(i)).cloned() {
                if !entry.is_builtin() && st.vault.remove(&entry.password) {
                    let _ = st.vault.save();
                    st.refresh_items();
                    st.status = "Removed password".to_owned();
                }
            }
        }
        VaultBtn::ClearAll => {
            if st.vault.entries().is_empty() { return; }
            if !st.confirm_clear {
                st.confirm_clear = true;
                st.status = "Click again to clear all saved passwords".to_owned();
            } else {
                st.vault.clear();
                let _ = st.vault.save();
                st.confirm_clear = false;
                st.refresh_items();
                st.status = "Saved vault cleared".to_owned();
            }
        }
        VaultBtn::SaveTimeout => save_timeout(hwnd, st),
        VaultBtn::Close => { close_modal_window(hwnd, st.owner); return; }
    }
    let _ = InvalidateRect(hwnd, None, false);
}

fn hit_list_row(st: &VaultModalState<'_>, x: f32, y: f32) -> Option<usize> {
    if !hit_rect(st.layout.list_r, x, y) { return None; }
    let idx = ((y - LIST_TOP + st.scroll_y) / VAULT_ROW_H).floor() as isize;
    (idx >= 0 && (idx as usize) < st.items.len()).then_some(idx as usize)
}