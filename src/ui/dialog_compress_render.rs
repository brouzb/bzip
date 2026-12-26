use crate::core::model::CompressFormat;
use crate::ui::d2d::D2dContext;
use crate::ui::icons;
use crate::ui::modal::{hit_rect, rect_f};
use crate::ui::theme::ThemeMode;
use std::path::PathBuf;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CmpBtn {
    AddFiles,
    AddFolder,
    ClearInputs,
    FmtZip,
    Fmt7z,
    FmtRar,
    Lvl0,
    Lvl3,
    Lvl5,
    Lvl9,
    SaveAs,
    EncHeaders,
    Cancel,
    Create,
}

#[derive(Default, Clone, Copy)]
pub struct CmpLayout {
    pub add_files_r: D2D_RECT_F,
    pub add_folder_r: D2D_RECT_F,
    pub clear_r: D2D_RECT_F,
    pub fmt_zip_r: D2D_RECT_F,
    pub fmt_7z_r: D2D_RECT_F,
    pub fmt_rar_r: D2D_RECT_F,
    pub lvl0_r: D2D_RECT_F,
    pub lvl3_r: D2D_RECT_F,
    pub lvl5_r: D2D_RECT_F,
    pub lvl9_r: D2D_RECT_F,
    pub save_as_r: D2D_RECT_F,
    pub enc_hdr_r: D2D_RECT_F,
    pub cancel_r: D2D_RECT_F,
    pub create_r: D2D_RECT_F,
}

pub struct CmpViewProps<'a> {
    pub theme: ThemeMode,
    pub w: f32,
    pub h: f32,
    pub inputs: &'a [PathBuf],
    pub format: CompressFormat,
    pub rar_available: bool,
    pub level: u8,
    pub encrypt_headers: bool,
    pub hovered: Option<CmpBtn>,
    pub error: &'a str,
}

pub fn render_compress_dlg(d2d: &mut D2dContext, p: &CmpViewProps<'_>) -> CmpLayout {
    let mut lay = CmpLayout::default();
    let Some(rt) = d2d.rt.clone() else { return lay };
    let pal = p.theme.palette();
    let (w, h) = (p.w, p.h);

    unsafe { rt.BeginDraw(); rt.Clear(Some(&pal.window_bg)); }

    icons::draw_compress(&rt, 18.0, 18.0, pal.accent, d2d.round_stroke.as_ref());
    D2dContext::draw_text(&rt, "Create Archive", &d2d.font_ui_med, rect_f(40.0, 15.0, 220.0, 34.0), pal.text_primary);

    // Input picker strip
    lay.add_files_r = rect_f(18.0, 44.0, 110.0, 74.0);
    lay.add_folder_r = rect_f(118.0, 44.0, 218.0, 74.0);
    lay.clear_r = rect_f(226.0, 44.0, 294.0, 74.0);
    draw_btn(&rt, d2d, &pal, lay.add_files_r, "+ Files", true, p.hovered == Some(CmpBtn::AddFiles));
    draw_btn(&rt, d2d, &pal, lay.add_folder_r, "+ Folder", true, p.hovered == Some(CmpBtn::AddFolder));
    draw_btn(&rt, d2d, &pal, lay.clear_r, "Clear", !p.inputs.is_empty(), p.hovered == Some(CmpBtn::ClearInputs));

    let summary = if p.inputs.is_empty() {
        "No files or folders selected".to_owned()
    } else if p.inputs.len() == 1 {
        p.inputs[0].file_name().and_then(|s| s.to_str()).unwrap_or("1 item").to_owned()
    } else {
        format!("{} items selected", p.inputs.len())
    };
    D2dContext::draw_text(&rt, &summary, &d2d.font_small_right, rect_f(302.0, 44.0, w - 18.0, 74.0), pal.text_secondary);

    // Format selector (ZIP / 7z / smart RAR)
    D2dContext::draw_text(&rt, "Format", &d2d.font_small, rect_f(18.0, 88.0, 84.0, 118.0), pal.text_secondary);
    lay.fmt_zip_r = rect_f(88.0, 88.0, 162.0, 118.0);
    lay.fmt_7z_r = rect_f(170.0, 88.0, 244.0, 118.0);
    lay.fmt_rar_r = rect_f(252.0, 88.0, 366.0, 118.0);
    draw_pill(&rt, d2d, &pal, lay.fmt_zip_r, "ZIP", p.format == CompressFormat::Zip, true, p.hovered == Some(CmpBtn::FmtZip));
    draw_pill(&rt, d2d, &pal, lay.fmt_7z_r, "7z", p.format == CompressFormat::SevenZ, true, p.hovered == Some(CmpBtn::Fmt7z));
    let rar_lbl = if p.rar_available { "RAR5 (Rar.exe)" } else { "RAR (no Rar.exe)" };
    draw_pill(&rt, d2d, &pal, lay.fmt_rar_r, rar_lbl, p.format == CompressFormat::Rar, p.rar_available, p.hovered == Some(CmpBtn::FmtRar));

    // Level selector
    D2dContext::draw_text(&rt, "Level", &d2d.font_small, rect_f(18.0, 128.0, 84.0, 158.0), pal.text_secondary);
    lay.lvl0_r = rect_f(88.0, 128.0, 156.0, 158.0);
    lay.lvl3_r = rect_f(164.0, 128.0, 232.0, 158.0);
    lay.lvl5_r = rect_f(240.0, 128.0, 318.0, 158.0);
    lay.lvl9_r = rect_f(326.0, 128.0, 398.0, 158.0);
    draw_pill(&rt, d2d, &pal, lay.lvl0_r, "Store", p.level == 0, true, p.hovered == Some(CmpBtn::Lvl0));
    draw_pill(&rt, d2d, &pal, lay.lvl3_r, "Fast", p.level == 3, true, p.hovered == Some(CmpBtn::Lvl3));
    draw_pill(&rt, d2d, &pal, lay.lvl5_r, "Normal", p.level == 5, true, p.hovered == Some(CmpBtn::Lvl5));
    draw_pill(&rt, d2d, &pal, lay.lvl9_r, "Max", p.level == 9, true, p.hovered == Some(CmpBtn::Lvl9));

    // Output path frame + Save As button
    D2dContext::draw_text(&rt, "Output", &d2d.font_small, rect_f(18.0, 172.0, 84.0, 206.0), pal.text_secondary);
    D2dContext::fill_round_rect(&rt, rect_f(88.0, 172.0, w - 106.0, 206.0), 6.0, pal.toolbar_bg, Some(pal.border));
    lay.save_as_r = rect_f(w - 98.0, 172.0, w - 18.0, 206.0);
    draw_btn(&rt, d2d, &pal, lay.save_as_r, "Browse…", true, p.hovered == Some(CmpBtn::SaveAs));

    // Optional Password frame + Encrypt file names toggle
    D2dContext::draw_text(&rt, "Password", &d2d.font_small, rect_f(18.0, 218.0, 84.0, 252.0), pal.text_secondary);
    D2dContext::fill_round_rect(&rt, rect_f(88.0, 218.0, w - 178.0, 252.0), 6.0, pal.toolbar_bg, Some(pal.border));
    let can_hdr = p.format != CompressFormat::Zip;
    lay.enc_hdr_r = rect_f(w - 170.0, 218.0, w - 18.0, 252.0);
    let hdr_lbl = if p.encrypt_headers && can_hdr { "✓ Encrypt names" } else { "Encrypt names" };
    draw_pill(&rt, d2d, &pal, lay.enc_hdr_r, hdr_lbl, p.encrypt_headers && can_hdr, can_hdr, p.hovered == Some(CmpBtn::EncHeaders));

    if !p.error.is_empty() {
        D2dContext::draw_text(&rt, p.error, &d2d.font_small, rect_f(18.0, 258.0, w - 18.0, 276.0), pal.danger_text);
    }

    // Footer buttons
    let (by0, by1) = (h - 44.0, h - 14.0);
    lay.create_r = rect_f(w - 146.0, by0, w - 18.0, by1);
    lay.cancel_r = rect_f(lay.create_r.left - 90.0, by0, lay.create_r.left - 10.0, by1);
    draw_btn(&rt, d2d, &pal, lay.cancel_r, "Cancel", true, p.hovered == Some(CmpBtn::Cancel));
    let cr_bg = if p.hovered == Some(CmpBtn::Create) { pal.button_hover } else { pal.accent_bg };
    D2dContext::fill_round_rect(&rt, lay.create_r, 6.0, cr_bg, Some(pal.border));
    D2dContext::draw_text(&rt, "Create Archive", &d2d.font_ui_center, lay.create_r, pal.accent);

    d2d.end_draw();
    lay
}

fn draw_btn(rt: &windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget, d2d: &D2dContext, pal: &crate::ui::theme::Palette, r: D2D_RECT_F, lbl: &str, en: bool, hov: bool) {
    let bg = if !en { pal.subbar_bg } else if hov { pal.button_hover } else { pal.button_bg };
    D2dContext::fill_round_rect(rt, r, 6.0, bg, Some(pal.border));
    D2dContext::draw_text(rt, lbl, &d2d.font_ui_center, r, if en { pal.text_primary } else { pal.text_muted });
}

fn draw_pill(rt: &windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget, d2d: &D2dContext, pal: &crate::ui::theme::Palette, r: D2D_RECT_F, lbl: &str, act: bool, en: bool, hov: bool) {
    let bg = if !en { pal.subbar_bg } else if act { pal.accent_bg } else if hov { pal.button_hover } else { pal.button_bg };
    let fg = if !en { pal.text_muted } else if act { pal.accent } else { pal.text_primary };
    let bd = if act && en { pal.accent } else { pal.border };
    D2dContext::fill_round_rect(rt, r, 6.0, bg, Some(bd));
    D2dContext::draw_text(rt, lbl, &d2d.font_ui_center, r, fg);
}

pub fn hit_cmp_btn(l: &CmpLayout, x: f32, y: f32) -> Option<CmpBtn> {
    if hit_rect(l.add_files_r, x, y) { Some(CmpBtn::AddFiles) }
    else if hit_rect(l.add_folder_r, x, y) { Some(CmpBtn::AddFolder) }
    else if hit_rect(l.clear_r, x, y) { Some(CmpBtn::ClearInputs) }
    else if hit_rect(l.fmt_zip_r, x, y) { Some(CmpBtn::FmtZip) }
    else if hit_rect(l.fmt_7z_r, x, y) { Some(CmpBtn::Fmt7z) }
    else if hit_rect(l.fmt_rar_r, x, y) { Some(CmpBtn::FmtRar) }
    else if hit_rect(l.lvl0_r, x, y) { Some(CmpBtn::Lvl0) }
    else if hit_rect(l.lvl3_r, x, y) { Some(CmpBtn::Lvl3) }
    else if hit_rect(l.lvl5_r, x, y) { Some(CmpBtn::Lvl5) }
    else if hit_rect(l.lvl9_r, x, y) { Some(CmpBtn::Lvl9) }
    else if hit_rect(l.save_as_r, x, y) { Some(CmpBtn::SaveAs) }
    else if hit_rect(l.enc_hdr_r, x, y) { Some(CmpBtn::EncHeaders) }
    else if hit_rect(l.cancel_r, x, y) { Some(CmpBtn::Cancel) }
    else if hit_rect(l.create_r, x, y) { Some(CmpBtn::Create) }
    else { None }
}