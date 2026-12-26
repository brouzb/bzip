use crate::ui::d2d::D2dContext;
use crate::ui::icons;
use crate::ui::state::{AppState, ControlId, HitTarget, NoticeKind, BANNER_HEIGHT};
use crate::ui::theme::*;
use crate::ui::tree::format_bytes;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1HwndRenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: r, bottom: b } }

pub fn render_frame(d2d: &mut D2dContext, state: &mut AppState) {
    state.hit_targets.clear();
    let Some(rt) = d2d.rt.clone() else { return };
    let pal = state.theme.palette();
    let (w, h) = (state.viewport_w.max(320.0), state.viewport_h.max(240.0));

    unsafe { rt.BeginDraw(); rt.Clear(Some(&pal.window_bg)); }

    draw_toolbar(&rt, d2d, state, &pal, w);
    let content_top = TOOLBAR_HEIGHT + draw_notice_banner(&rt, d2d, state, &pal, w);
    if state.archive.is_some() {
        draw_breadcrumb(&rt, d2d, state, &pal, w, content_top);
        draw_column_header(&rt, d2d, &pal, w, content_top + BREADCRUMB_HEIGHT);
        draw_file_list(&rt, d2d, state, &pal, w, h);
    } else {
        draw_empty_state(&rt, d2d, state, &pal, w, h, content_top);
    }
    draw_status_bar(&rt, d2d, state, &pal, w, h);

    d2d.end_draw();
}

fn draw_notice_banner(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, state: &AppState, pal: &Palette, w: f32) -> f32 {
    let Some(ref notice) = state.notice else { return 0.0 };
    let (y0, y1) = (TOOLBAR_HEIGHT, TOOLBAR_HEIGHT + BANNER_HEIGHT);
    let (bg, fg, tag) = match notice.kind {
        NoticeKind::Error => (pal.danger_bg, pal.danger_text, "Error: "),
        NoticeKind::Warning => (pal.accent_bg, pal.accent, "Notice: "),
    };
    D2dContext::fill_rect(rt, rect(0.0, y0, w, y1), bg);
    D2dContext::draw_hline(rt, 0.0, w, y1 - 0.5, pal.border);
    let line = format!("{tag}{}", notice.text);
    D2dContext::draw_text(rt, &line, &d2d.font_ui_med, rect(14.0, y0, w - 14.0, y1), fg);
    BANNER_HEIGHT
}

fn draw_toolbar(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, state: &mut AppState, pal: &Palette, w: f32) {
    D2dContext::fill_rect(rt, rect(0.0, 0.0, w, TOOLBAR_HEIGHT), pal.toolbar_bg);
    D2dContext::draw_hline(rt, 0.0, w, TOOLBAR_HEIGHT - 0.5, pal.border);

    let (y0, y1) = (10.0, TOOLBAR_HEIGHT - 10.0);
    let stroke = d2d.round_stroke.as_ref();
    let mut x = 14.0;

    let open_r = rect(x, y0, x + 78.0, y1);
    let open_bg = if state.hovered_ctrl == Some(ControlId::Open) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(rt, open_r, 6.0, open_bg, Some(pal.border));
    icons::draw_folder(rt, x + 10.0, y0 + 8.0, pal.folder_icon, stroke);
    D2dContext::draw_text(rt, "Open", &d2d.font_ui_med, rect(x + 30.0, y0, open_r.right - 6.0, y1), pal.text_primary);
    state.hit_targets.push(HitTarget { id: ControlId::Open, rect: open_r });
    x = open_r.right + 8.0;

    let has_arc = state.archive.is_some();
    let ext_r = rect(x, y0, x + 90.0, y1);
    let ext_bg = if has_arc { if state.hovered_ctrl == Some(ControlId::Extract) { pal.button_hover } else { pal.accent_bg } } else { pal.button_bg };
    let ext_fg = if has_arc { pal.accent } else { pal.text_muted };
    D2dContext::fill_round_rect(rt, ext_r, 6.0, ext_bg, Some(pal.border));
    icons::draw_extract(rt, x + 10.0, y0 + 8.5, ext_fg, stroke);
    D2dContext::draw_text(rt, "Extract", &d2d.font_ui_med, rect(x + 30.0, y0, ext_r.right - 6.0, y1), ext_fg);
    if has_arc { state.hit_targets.push(HitTarget { id: ControlId::Extract, rect: ext_r }); }
    x = ext_r.right + 8.0;

    let cmp_r = rect(x, y0, x + 98.0, y1);
    let cmp_bg = if state.hovered_ctrl == Some(ControlId::Compress) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(rt, cmp_r, 6.0, cmp_bg, Some(pal.border));
    icons::draw_compress(rt, x + 9.0, y0 + 8.5, pal.text_secondary, stroke);
    D2dContext::draw_text(rt, "Compress", &d2d.font_ui_med, rect(x + 28.0, y0, cmp_r.right - 6.0, y1), pal.text_primary);
    state.hit_targets.push(HitTarget { id: ControlId::Compress, rect: cmp_r });
    x = cmp_r.right + 8.0;

    let del_r = rect(x, y0, x + 132.0, y1);
    let (del_bg, del_border, del_fg) = if has_arc {
        (if state.hovered_ctrl == Some(ControlId::DeleteArchive) { pal.danger_hover } else { pal.danger_bg }, pal.danger_border, pal.danger_text)
    } else {
        (pal.button_bg, pal.border, pal.text_muted)
    };
    D2dContext::fill_round_rect(rt, del_r, 6.0, del_bg, Some(del_border));
    icons::draw_trash(rt, x + 10.0, y0 + 8.5, del_fg, stroke);
    D2dContext::draw_text(rt, "Delete Archive", &d2d.font_ui_med, rect(x + 29.0, y0, del_r.right - 6.0, y1), del_fg);
    if has_arc { state.hit_targets.push(HitTarget { id: ControlId::DeleteArchive, rect: del_r }); }

    let mut rx = w - 14.0;
    let theme_r = rect(rx - 34.0, y0, rx, y1);
    let theme_bg = if state.hovered_ctrl == Some(ControlId::ThemeToggle) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(rt, theme_r, 6.0, theme_bg, Some(pal.border));
    let (cx, cy) = ((theme_r.left + theme_r.right) * 0.5, (theme_r.top + theme_r.bottom) * 0.5);
    if state.theme.is_dark() { icons::draw_sun(rt, cx, cy, pal.text_primary, stroke); }
    else { icons::draw_moon(rt, cx, cy, pal.text_primary, theme_bg); }
    state.hit_targets.push(HitTarget { id: ControlId::ThemeToggle, rect: theme_r });
    rx = theme_r.left - 8.0;

    let pw_btn_r = rect(rx - 104.0, y0, rx, y1);
    let pw_btn_bg = if state.hovered_ctrl == Some(ControlId::Passwords) { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(rt, pw_btn_r, 6.0, pw_btn_bg, Some(pal.border));
    icons::draw_lock(rt, pw_btn_r.left + 10.0, y0 + 8.5, pal.text_secondary, stroke);
    D2dContext::draw_text(rt, "Passwords", &d2d.font_ui_med, rect(pw_btn_r.left + 28.0, y0, pw_btn_r.right - 6.0, y1), pal.text_primary);
    state.hit_targets.push(HitTarget { id: ControlId::Passwords, rect: pw_btn_r });
    rx = pw_btn_r.left - 8.0;

    if let Some(active_pw) = state.active_password().map(str::to_owned) {
        let label = if state.copied_badge_active { "Copied!".to_owned() } else { active_pw };
        let text_w = d2d.measure_text_width(&label, &d2d.font_mono);
        let pill_w = (text_w + 38.0).clamp(84.0, (rx - del_r.right - 12.0).max(84.0));
        if rx - pill_w > del_r.right + 6.0 {
            let pill_r = rect(rx - pill_w, y0 + 1.0, rx, y1 - 1.0);
            let pill_bg = if state.copied_badge_active || state.hovered_ctrl == Some(ControlId::ActivePasswordPill) { pal.pw_copied_bg } else { pal.pw_pill_bg };
            D2dContext::fill_round_rect(rt, pill_r, 6.0, pill_bg, Some(pal.pw_pill_border));
            icons::draw_key(rt, pill_r.left + 9.0, y0 + 8.5, pal.pw_pill_text, stroke);
            D2dContext::draw_text(rt, &label, &d2d.font_mono, rect(pill_r.left + 28.0, pill_r.top, pill_r.right - 8.0, pill_r.bottom), pal.pw_pill_text);
            state.hit_targets.push(HitTarget { id: ControlId::ActivePasswordPill, rect: pill_r });
        }
    }
}

fn draw_breadcrumb(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, state: &mut AppState, pal: &Palette, w: f32, y0: f32) {
    let y1 = y0 + BREADCRUMB_HEIGHT;
    D2dContext::fill_rect(rt, rect(0.0, y0, w, y1), pal.subbar_bg);
    D2dContext::draw_hline(rt, 0.0, w, y1 - 0.5, pal.border);

    let up_r = rect(14.0, y0 + 5.0, 40.0, y1 - 5.0);
    let can_up = !state.current_dir.is_empty();
    let up_bg = if can_up && state.hovered_ctrl == Some(ControlId::NavUp) { pal.button_hover } else { pal.subbar_bg };
    D2dContext::fill_round_rect(rt, up_r, 5.0, up_bg, None);
    icons::draw_arrow_up(rt, up_r.left + 6.0, up_r.top + 4.5, if can_up { pal.text_primary } else { pal.text_muted }, d2d.round_stroke.as_ref());
    if can_up { state.hit_targets.push(HitTarget { id: ControlId::NavUp, rect: up_r }); }

    let badge_r = rect(48.0, y0 + 7.0, 90.0, y1 - 7.0);
    D2dContext::fill_round_rect(rt, badge_r, 4.0, pal.accent_bg, None);
    D2dContext::draw_text(rt, state.format_badge(), &d2d.font_ui_center, badge_r, pal.accent);

    let arc = state.archive.as_ref().unwrap();
    let fname = arc.path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let crumb = if state.current_dir.is_empty() { fname.to_owned() } else { format!("{fname}  /  {}", state.current_dir.replace('/', "  /  ")) };
    D2dContext::draw_text(rt, &crumb, &d2d.font_ui_med, rect(100.0, y0, w - 140.0, y1), pal.text_primary);

    let meta = if arc.volumes.len() > 1 { format!("{} items · {} parts", arc.entries.len(), arc.volumes.len()) } else { format!("{} items", arc.entries.len()) };
    D2dContext::draw_text(rt, &meta, &d2d.font_small_right, rect(w - 138.0, y0, w - 14.0, y1), pal.text_secondary);
}

fn draw_column_header(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, pal: &Palette, w: f32, y0: f32) {
    let y1 = y0 + HEADER_HEIGHT;
    D2dContext::fill_rect(rt, rect(0.0, y0, w, y1), pal.window_bg);
    D2dContext::draw_hline(rt, 0.0, w, y1 - 0.5, pal.border);
    let (col_type, col_size, col_pack) = column_x(w);
    D2dContext::draw_text(rt, "Name", &d2d.font_small, rect(42.0, y0, col_type - 10.0, y1), pal.text_secondary);
    D2dContext::draw_text(rt, "Type", &d2d.font_small, rect(col_type, y0, col_size - 8.0, y1), pal.text_secondary);
    D2dContext::draw_text(rt, "Size", &d2d.font_small_right, rect(col_size, y0, col_pack - 10.0, y1), pal.text_secondary);
    D2dContext::draw_text(rt, "Packed", &d2d.font_small_right, rect(col_pack, y0, w - 20.0, y1), pal.text_secondary);
}

fn draw_file_list(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, state: &AppState, pal: &Palette, w: f32, h: f32) {
    let (top, bottom) = (state.list_top(), h - STATUS_HEIGHT);
    let list_h = (bottom - top).max(0.0);
    if list_h <= 1.0 { return; }

    let clip = rect(0.0, top, w, bottom);
    unsafe { rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); }

    let first = (state.scroll_y / ROW_HEIGHT).floor().max(0.0) as usize;
    let last = (first + (list_h / ROW_HEIGHT).ceil() as usize + 2).min(state.rows.len());
    let (col_type, col_size, col_pack) = column_x(w);
    let stroke = d2d.round_stroke.as_ref();

    for idx in first..last {
        let row = &state.rows[idx];
        let ry0 = top + (idx as f32) * ROW_HEIGHT - state.scroll_y;
        let ry1 = ry0 + ROW_HEIGHT;

        if state.selected.contains(&idx) {
            D2dContext::fill_rect(rt, rect(0.0, ry0, w - SCROLLBAR_WIDTH, ry1), pal.row_selected);
        } else if state.hovered_row == Some(idx) {
            D2dContext::fill_rect(rt, rect(0.0, ry0, w - SCROLLBAR_WIDTH, ry1), pal.row_hover);
        }

        if row.is_dir { icons::draw_folder(rt, 16.0, ry0 + 8.0, pal.folder_icon, stroke); }
        else { icons::draw_file(rt, 16.0, ry0 + 8.0, pal.text_secondary, stroke); }

        let name_right = if row.is_encrypted { col_type - 26.0 } else { col_type - 10.0 };
        D2dContext::draw_text(rt, &row.name, &d2d.font_ui, rect(42.0, ry0, name_right, ry1), pal.text_primary);
        if row.is_encrypted && !row.is_parent_link { icons::draw_lock(rt, col_type - 22.0, ry0 + 9.0, pal.text_muted, stroke); }

        D2dContext::draw_text(rt, &row.kind_label, &d2d.font_small, rect(col_type, ry0, col_size - 8.0, ry1), pal.text_secondary);
        if !row.is_dir {
            D2dContext::draw_text(rt, &format_bytes(row.size), &d2d.font_small_right, rect(col_size, ry0, col_pack - 10.0, ry1), pal.text_primary);
            D2dContext::draw_text(rt, &format_bytes(row.packed_size), &d2d.font_small_right, rect(col_pack, ry0, w - 20.0, ry1), pal.text_secondary);
        }
    }

    let total_h = (state.rows.len() as f32) * ROW_HEIGHT;
    if total_h > list_h {
        let thumb_h = ((list_h / total_h) * list_h).max(28.0);
        let ty = top + (state.scroll_y / (total_h - list_h).max(1.0)) * (list_h - thumb_h);
        D2dContext::fill_round_rect(rt, rect(w - 8.0, ty + 2.0, w - 2.0, ty + thumb_h - 2.0), 3.0, pal.scrollbar_thumb, None);
    }
    unsafe { rt.PopAxisAlignedClip(); }
}

fn draw_empty_state(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, state: &AppState, pal: &Palette, w: f32, h: f32, top: f32) {
    let cy = top + (h - top - STATUS_HEIGHT) * 0.45;
    let card_w = (w - 80.0).clamp(260.0, 440.0);
    let card_r = rect((w - card_w) * 0.5, cy - 72.0, (w + card_w) * 0.5, cy + 72.0);
    D2dContext::fill_round_rect(rt, card_r, 12.0, pal.toolbar_bg, Some(pal.border));

    D2dContext::draw_text(rt, "bzip 2.0", &d2d.font_title, rect(card_r.left, card_r.top + 24.0, card_r.right, card_r.top + 54.0), pal.text_primary);
    D2dContext::draw_text(rt, "Drop a RAR, ZIP, 7z, or SFX archive here — or click Open", &d2d.font_ui_center, rect(card_r.left + 16.0, card_r.top + 58.0, card_r.right - 16.0, card_r.top + 88.0), pal.text_secondary);

    let rar_tag = if state.engine.as_ref().is_some_and(|e| e.can_create_rar()) { " · Rar.exe" } else { "" };
    let info = format!("UnRAR64 · 7z.dll{rar_tag} · Smart Vault ({} saved)", state.vault.entries().len());
    D2dContext::draw_text(rt, &info, &d2d.font_ui_center, rect(card_r.left + 12.0, card_r.top + 96.0, card_r.right - 12.0, card_r.top + 122.0), pal.text_muted);
}

fn draw_status_bar(rt: &ID2D1HwndRenderTarget, d2d: &D2dContext, state: &AppState, pal: &Palette, w: f32, h: f32) {
    let y0 = h - STATUS_HEIGHT;
    D2dContext::fill_rect(rt, rect(0.0, y0, w, h), pal.subbar_bg);
    D2dContext::draw_hline(rt, 0.0, w, y0 + 0.5, pal.border);
    let left_msg = state.busy_label.as_deref().unwrap_or(&state.status_message);
    let left_col = if state.busy_label.is_some() { pal.accent } else { pal.text_secondary };
    D2dContext::draw_text(rt, left_msg, &d2d.font_small, rect(14.0, y0, w - 210.0, h), left_col);

    let right_info = if !state.selected.is_empty() {
        let sel_bytes: u64 = state.selected.iter().filter_map(|&i| state.rows.get(i)).map(|r| r.size).sum();
        format!("{} selected · {}", state.selected.len(), format_bytes(sel_bytes))
    } else if let Some(ref arc) = state.archive {
        format!("Total: {}", format_bytes(arc.entries.iter().map(|e| e.size).sum()))
    } else {
        "Native Rust · Direct2D".to_owned()
    };
    D2dContext::draw_text(rt, &right_info, &d2d.font_small_right, rect(w - 205.0, y0, w - 14.0, h), pal.text_muted);
}

fn column_x(w: f32) -> (f32, f32, f32) {
    let col_pack = (w - 115.0).max(260.0);
    let col_size = (col_pack - 95.0).max(190.0);
    let col_type = (col_size - 78.0).max(130.0);
    (col_type, col_size, col_pack)
}