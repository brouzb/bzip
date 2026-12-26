use crate::core::cache::IsolatedCache;
use crate::core::model::{ArchiveFormat, ArchiveSummary};
use crate::engine::DualEngine;
use crate::ui::theme::{
    load_saved_theme, save_theme, ThemeMode, BREADCRUMB_HEIGHT, HEADER_HEIGHT, ROW_HEIGHT,
    STATUS_HEIGHT, TOOLBAR_HEIGHT,
};
use crate::ui::tree::{build_visible_rows, format_bytes, parent_virtual_dir, VisibleRow};
use crate::vault::PasswordVault;
use std::collections::HashSet;
use std::sync::Arc;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

pub const BANNER_HEIGHT: f32 = 34.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind { Warning, Error }

#[derive(Debug, Clone)]
pub struct BannerNotice {
    pub kind: NoticeKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlId {
    Open, Extract, Compress, DeleteArchive, ActivePasswordPill, Passwords, ThemeToggle, NavUp,
}

#[derive(Debug, Clone, Copy)]
pub struct HitTarget {
    pub id: ControlId,
    pub rect: D2D_RECT_F,
}

pub struct AppState {
    pub engine: Option<Arc<DualEngine>>,
    pub cache: IsolatedCache,
    pub vault: PasswordVault,
    pub persist_vault: bool,
    pub theme: ThemeMode,
    pub archive: Option<ArchiveSummary>,
    pub current_dir: String,
    pub rows: Vec<VisibleRow>,
    pub selected: HashSet<usize>,
    pub anchor_row: Option<usize>,
    pub hovered_row: Option<usize>,
    pub hovered_ctrl: Option<ControlId>,
    pub hit_targets: Vec<HitTarget>,
    pub scroll_y: f32,
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub copied_badge_active: bool,
    pub busy_label: Option<String>,
    pub notice: Option<BannerNotice>,
    pub status_message: String,
}

impl AppState {
    pub fn new(persist_vault: bool) -> Self {
        let engine = DualEngine::load_discovered().ok().map(Arc::new);
        let vault = PasswordVault::load_default()
            .unwrap_or_else(|_| PasswordVault::load_from_path(std::env::temp_dir().join("bzip_fallback.dat")).unwrap());
        let status_message = if engine.is_some() {
            "Ready — Drop an archive or click Open".to_owned()
        } else {
            "Engine DLLs missing (UnRAR64.dll / 7z.dll)".to_owned()
        };
        Self {
            engine, cache: IsolatedCache::new(), vault, persist_vault,
            theme: load_saved_theme(), archive: None, current_dir: String::new(),
            rows: Vec::new(), selected: HashSet::new(), anchor_row: None,
            hovered_row: None, hovered_ctrl: None, hit_targets: Vec::new(),
            scroll_y: 0.0, viewport_w: 980.0, viewport_h: 640.0,
            copied_badge_active: false, busy_label: None, notice: None, status_message,
        }
    }

    pub fn toggle_theme(&mut self) { self.theme = self.theme.toggled(); save_theme(self.theme); }
    pub fn active_password(&self) -> Option<&str> { self.archive.as_ref().and_then(|a| a.active_password.as_deref()) }
    pub fn banner_height(&self) -> f32 { if self.notice.is_some() { BANNER_HEIGHT } else { 0.0 } }

    pub fn set_error(&mut self, msg: String) {
        self.status_message = msg.clone();
        self.notice = Some(BannerNotice { kind: NoticeKind::Error, text: msg });
    }

    pub fn set_archive(&mut self, summary: ArchiveSummary, status: String) {
        self.notice = summary.warning.as_ref().map(|w| BannerNotice { kind: NoticeKind::Warning, text: w.clone() });
        self.archive = Some(summary);
        self.current_dir.clear();
        self.copied_badge_active = false;
        self.status_message = status;
        self.rebuild_visible_rows();
    }

    pub fn close_archive(&mut self, status: String) {
        self.archive = None;
        self.current_dir.clear();
        self.rows.clear();
        self.selected.clear();
        self.anchor_row = None;
        self.hovered_row = None;
        self.scroll_y = 0.0;
        self.copied_badge_active = false;
        self.notice = None;
        self.status_message = status;
    }

    pub fn rebuild_visible_rows(&mut self) {
        self.rows.clear();
        self.selected.clear();
        self.anchor_row = None;
        self.hovered_row = None;
        self.scroll_y = 0.0;
        if let Some(ref arc) = self.archive { self.rows = build_visible_rows(arc, &self.current_dir); }
    }

    pub fn navigate_up(&mut self) {
        if !self.current_dir.is_empty() {
            self.current_dir = parent_virtual_dir(&self.current_dir);
            self.rebuild_visible_rows();
        }
    }

    pub fn activate_row(&mut self, idx: usize) {
        if let Some(row) = self.rows.get(idx).cloned() {
            if row.is_dir {
                self.current_dir = row.full_path;
                self.rebuild_visible_rows();
            } else {
                self.status_message = format!("Selected: {} ({})", row.name, format_bytes(row.size));
            }
        }
    }

    pub fn list_top(&self) -> f32 { TOOLBAR_HEIGHT + self.banner_height() + BREADCRUMB_HEIGHT + HEADER_HEIGHT }
    pub fn list_height(&self) -> f32 { (self.viewport_h - self.list_top() - STATUS_HEIGHT).max(0.0) }
    pub fn max_scroll(&self) -> f32 { ((self.rows.len() as f32) * ROW_HEIGHT - self.list_height()).max(0.0) }
    pub fn scroll_by(&mut self, delta_px: f32) { self.scroll_y = (self.scroll_y + delta_px).clamp(0.0, self.max_scroll()); }

    pub fn hit_test_control(&self, x: f32, y: f32) -> Option<ControlId> {
        self.hit_targets.iter().find_map(|t| {
            (x >= t.rect.left && x <= t.rect.right && y >= t.rect.top && y <= t.rect.bottom).then_some(t.id)
        })
    }

    pub fn hit_test_row(&self, x: f32, y: f32) -> Option<usize> {
        if self.archive.is_none() || x < 0.0 || x > self.viewport_w - 12.0 { return None; }
        let top = self.list_top();
        let bottom = self.viewport_h - STATUS_HEIGHT;
        if y < top || y >= bottom { return None; }
        let idx = ((y - top + self.scroll_y) / ROW_HEIGHT).floor() as isize;
        (idx >= 0 && (idx as usize) < self.rows.len()).then_some(idx as usize)
    }

    pub fn select_row(&mut self, idx: usize, ctrl: bool, shift: bool) {
        if idx >= self.rows.len() { return; }
        if shift {
            if let Some(anchor) = self.anchor_row {
                self.selected.clear();
                let (lo, hi) = if anchor <= idx { (anchor, idx) } else { (idx, anchor) };
                for i in lo..=hi { self.selected.insert(i); }
                return;
            }
        }
        if ctrl {
            if !self.selected.remove(&idx) { self.selected.insert(idx); }
        } else {
            self.selected.clear();
            self.selected.insert(idx);
        }
        self.anchor_row = Some(idx);
    }

    pub fn format_badge(&self) -> &'static str {
        match self.archive.as_ref().map(|a| &a.format) {
            Some(ArchiveFormat::Rar) => "RAR", Some(ArchiveFormat::Zip) => "ZIP",
            Some(ArchiveFormat::SevenZ) => "7Z", Some(ArchiveFormat::SfxExe) => "SFX",
            Some(ArchiveFormat::Nsis) => "NSIS", Some(ArchiveFormat::Msi) => "MSI",
            Some(ArchiveFormat::Cab) => "CAB", Some(ArchiveFormat::Tar) => "TAR",
            Some(_) => "ARC", None => "",
        }
    }
}