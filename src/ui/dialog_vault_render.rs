use crate::ui::d2d::D2dContext;
use crate::ui::modal::rect_f;
use crate::ui::theme::ThemeMode;
use crate::vault::VaultEntry;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE;

pub const VAULT_ROW_H: f32 = 30.0;
pub const LIST_TOP: f32 = 84.0;
pub const LIST_BOTTOM_PAD: f32 = 108.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VaultBtn {
    Add,
    Copy,
    Delete,
    ClearAll,
    SaveTimeout,
    Close,
}

#[derive(Default, Clone, Copy)]
pub struct VaultLayout {
    pub add_r: D2D_RECT_F,
    pub copy_r: D2D_RECT_F,
    pub del_r: D2D_RECT_F,
    pub clear_r: D2D_RECT_F,
    pub save_to_r: D2D_RECT_F,
    pub close_r: D2D_RECT_F,
    pub list_r: D2D_RECT_F,
}

pub struct VaultViewProps<'a> {
    pub theme: ThemeMode,
    pub w: f32,
    pub h: f32,
    pub items: &'a [VaultEntry],
    pub user_count: usize,
    pub selected: Option<usize>,
    pub hovered_row: Option<usize>,
    pub hovered_btn: Option<VaultBtn>,
    pub scroll_y: f32,
    pub confirm_clear: bool,
    pub status: &'a str,
}

pub fn render_vault_dialog(d2d: &mut D2dContext, p: &VaultViewProps<'_>) -> VaultLayout {
    let mut lay = VaultLayout::default();
    let Some(rt) = d2d.rt.clone() else { return lay };
    let pal = p.theme.palette();
    let (w, h) = (p.w, p.h);

    unsafe { rt.BeginDraw(); rt.Clear(Some(&pal.window_bg)); }

    // 1. Top manual add bar (surrounding native EDIT)
    let input_frame = rect_f(18.0, 14.0, w - 108.0, 48.0);
    D2dContext::fill_round_rect(&rt, input_frame, 6.0, pal.toolbar_bg, Some(pal.border));

    lay.add_r = rect_f(w - 100.0, 14.0, w - 18.0, 48.0);
    let add_bg = if p.hovered_btn == Some(VaultBtn::Add) { pal.button_hover } else { pal.accent_bg };
    D2dContext::fill_round_rect(&rt, lay.add_r, 6.0, add_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "+ Add", &d2d.font_ui_center, lay.add_r, pal.accent);

    // 2. Column headers
    let hdr_r = rect_f(18.0, 58.0, w - 18.0, LIST_TOP);
    D2dContext::fill_rect(&rt, hdr_r, pal.subbar_bg);
    D2dContext::draw_hline(&rt, 18.0, w - 18.0, LIST_TOP - 0.5, pal.border);
    D2dContext::draw_text(&rt, "#", &d2d.font_small, rect_f(26.0, 58.0, 56.0, LIST_TOP), pal.text_secondary);
    D2dContext::draw_text(&rt, "Password", &d2d.font_small, rect_f(60.0, 58.0, w - 190.0, LIST_TOP), pal.text_secondary);
    D2dContext::draw_text(&rt, "Uses", &d2d.font_small_right, rect_f(w - 186.0, 58.0, w - 118.0, LIST_TOP), pal.text_secondary);
    D2dContext::draw_text(&rt, "Source", &d2d.font_small, rect_f(w - 108.0, 58.0, w - 26.0, LIST_TOP), pal.text_secondary);

    // 3. Scrollable ranked password list
    let list_bottom = (h - LIST_BOTTOM_PAD).max(LIST_TOP + 60.0);
    lay.list_r = rect_f(18.0, LIST_TOP, w - 18.0, list_bottom);
    D2dContext::fill_rect(&rt, lay.list_r, pal.toolbar_bg);
    D2dContext::draw_hline(&rt, 18.0, w - 18.0, list_bottom, pal.border);

    let list_h = list_bottom - LIST_TOP;
    unsafe { rt.PushAxisAlignedClip(&lay.list_r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }
    let first = (p.scroll_y / VAULT_ROW_H).floor().max(0.0) as usize;
    let vis = (list_h / VAULT_ROW_H).ceil() as usize + 2;
    let last = (first + vis).min(p.items.len());

    for idx in first..last {
        let entry = &p.items[idx];
        let ry0 = LIST_TOP + (idx as f32) * VAULT_ROW_H - p.scroll_y;
        let ry1 = ry0 + VAULT_ROW_H;

        if p.selected == Some(idx) {
            D2dContext::fill_rect(&rt, rect_f(18.0, ry0, w - 26.0, ry1), pal.row_selected);
        } else if p.hovered_row == Some(idx) {
            D2dContext::fill_rect(&rt, rect_f(18.0, ry0, w - 26.0, ry1), pal.row_hover);
        }

        let rank_str = format!("{}", idx + 1);
        let text_col = if entry.is_builtin() { pal.text_secondary } else { pal.text_primary };
        D2dContext::draw_text(&rt, &rank_str, &d2d.font_small, rect_f(26.0, ry0, 56.0, ry1), pal.text_muted);
        D2dContext::draw_text(&rt, &entry.password, &d2d.font_mono, rect_f(60.0, ry0, w - 190.0, ry1), text_col);
        D2dContext::draw_text(&rt, &entry.use_count.to_string(), &d2d.font_small_right, rect_f(w - 186.0, ry0, w - 118.0, ry1), pal.text_secondary);

        let src_lbl = if entry.is_builtin() { "Built-in" } else if entry.is_manual() { "Manual" } else { "Auto" };
        let src_col = if entry.is_builtin() { pal.text_muted } else if entry.is_manual() { pal.accent } else { pal.pw_pill_text };
        D2dContext::draw_text(&rt, src_lbl, &d2d.font_small, rect_f(w - 108.0, ry0, w - 28.0, ry1), src_col);
    }

    let total_h = (p.items.len() as f32) * VAULT_ROW_H;
    if total_h > list_h {
        let thumb_h = ((list_h / total_h) * list_h).max(24.0);
        let ratio = p.scroll_y / (total_h - list_h).max(1.0);
        let ty = LIST_TOP + ratio * (list_h - thumb_h);
        D2dContext::fill_round_rect(&rt, rect_f(w - 24.0, ty + 2.0, w - 19.0, ty + thumb_h - 2.0), 2.5, pal.scrollbar_thumb, None);
    }
    unsafe { rt.PopAxisAlignedClip(); }

    // 4. Row action strip (Copy / Delete / Clear User Vault + inline status)
    let ay0 = list_bottom + 12.0;
    let ay1 = ay0 + 30.0;
    let has_sel = p.selected.is_some();
    let can_del = p.selected.and_then(|i| p.items.get(i)).is_some_and(|e| !e.is_builtin());

    lay.copy_r = rect_f(18.0, ay0, 86.0, ay1);
    let cp_bg = if has_sel && p.hovered_btn == Some(VaultBtn::Copy) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, lay.copy_r, 6.0, cp_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Copy", &d2d.font_ui_center, lay.copy_r, if has_sel { pal.text_primary } else { pal.text_muted });

    lay.del_r = rect_f(94.0, ay0, 170.0, ay1);
    let del_bg = if can_del {
        if p.hovered_btn == Some(VaultBtn::Delete) { pal.danger_hover } else { pal.danger_bg }
    } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, lay.del_r, 6.0, del_bg, Some(if can_del { pal.danger_border } else { pal.border }));
    D2dContext::draw_text(&rt, "Delete", &d2d.font_ui_center, lay.del_r, if can_del { pal.danger_text } else { pal.text_muted });

    lay.clear_r = rect_f(178.0, ay0, 304.0, ay1);
    let has_user = p.user_count > 0;
    let clr_bg = if has_user {
        if p.confirm_clear || p.hovered_btn == Some(VaultBtn::ClearAll) { pal.danger_hover } else { pal.danger_bg }
    } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, lay.clear_r, 6.0, clr_bg, Some(if has_user { pal.danger_border } else { pal.border }));
    let clr_lbl = if p.confirm_clear { "Confirm Clear?" } else { "Clear Saved" };
    D2dContext::draw_text(&rt, clr_lbl, &d2d.font_ui_center, lay.clear_r, if has_user { pal.danger_text } else { pal.text_muted });

    D2dContext::draw_text(&rt, p.status, &d2d.font_small_right, rect_f(312.0, ay0, w - 18.0, ay1), pal.text_secondary);

    // 5. Footer: Auto-search timeout + Save + Close
    let fy0 = h - 46.0;
    let fy1 = h - 14.0;
    D2dContext::draw_hline(&rt, 18.0, w - 18.0, fy0 - 8.0, pal.border);
    D2dContext::draw_text(&rt, "Auto-search timeout (sec):", &d2d.font_small, rect_f(18.0, fy0, 172.0, fy1), pal.text_secondary);

    let to_frame = rect_f(176.0, fy0, 238.0, fy1);
    D2dContext::fill_round_rect(&rt, to_frame, 6.0, pal.toolbar_bg, Some(pal.border));

    lay.save_to_r = rect_f(246.0, fy0, 314.0, fy1);
    let sv_bg = if p.hovered_btn == Some(VaultBtn::SaveTimeout) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, lay.save_to_r, 6.0, sv_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Save", &d2d.font_ui_center, lay.save_to_r, pal.text_primary);

    lay.close_r = rect_f(w - 102.0, fy0, w - 18.0, fy1);
    let cl_bg = if p.hovered_btn == Some(VaultBtn::Close) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(&rt, lay.close_r, 6.0, cl_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Close", &d2d.font_ui_center, lay.close_r, pal.text_primary);

    d2d.end_draw();
    lay
}
pub fn hit_vault_btn(l: &VaultLayout, x: f32, y: f32) -> Option<VaultBtn> {
    use crate::ui::modal::hit_rect;
    if hit_rect(l.add_r, x, y) { Some(VaultBtn::Add) }
    else if hit_rect(l.copy_r, x, y) { Some(VaultBtn::Copy) }
    else if hit_rect(l.del_r, x, y) { Some(VaultBtn::Delete) }
    else if hit_rect(l.clear_r, x, y) { Some(VaultBtn::ClearAll) }
    else if hit_rect(l.save_to_r, x, y) { Some(VaultBtn::SaveTimeout) }
    else if hit_rect(l.close_r, x, y) { Some(VaultBtn::Close) }
    else { None }
}

pub fn dip_pos_vault(lparam: windows::Win32::Foundation::LPARAM, dpi: f32) -> (f32, f32) {
    let s = dpi / 96.0;
    ((((lparam.0 & 0xFFFF) as i16) as f32) / s, ((((lparam.0 >> 16) & 0xFFFF) as i16) as f32) / s)
}