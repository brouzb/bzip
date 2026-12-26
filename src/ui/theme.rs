use crate::core::encoding::to_wide_null;
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
};

const REG_PATH: &str = r"Software\bzip\FM";
const REG_DARK_VALUE: &str = "DarkMode";

pub const TOOLBAR_HEIGHT: f32 = 52.0;
pub const BREADCRUMB_HEIGHT: f32 = 34.0;
pub const HEADER_HEIGHT: f32 = 30.0;
pub const ROW_HEIGHT: f32 = 32.0;
pub const STATUS_HEIGHT: f32 = 28.0;
pub const SCROLLBAR_WIDTH: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Light => Palette::light(),
            Self::Dark => Palette::dark(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub window_bg: D2D1_COLOR_F,
    pub toolbar_bg: D2D1_COLOR_F,
    pub subbar_bg: D2D1_COLOR_F,
    pub row_hover: D2D1_COLOR_F,
    pub row_selected: D2D1_COLOR_F,
    pub button_bg: D2D1_COLOR_F,
    pub button_hover: D2D1_COLOR_F,
    pub border: D2D1_COLOR_F,
    pub text_primary: D2D1_COLOR_F,
    pub text_secondary: D2D1_COLOR_F,
    pub text_muted: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub accent_bg: D2D1_COLOR_F,
    pub folder_icon: D2D1_COLOR_F,
    pub pw_pill_bg: D2D1_COLOR_F,
    pub pw_pill_border: D2D1_COLOR_F,
    pub pw_pill_text: D2D1_COLOR_F,
    pub pw_copied_bg: D2D1_COLOR_F,
    pub danger_bg: D2D1_COLOR_F,
    pub danger_hover: D2D1_COLOR_F,
    pub danger_border: D2D1_COLOR_F,
    pub danger_text: D2D1_COLOR_F,
    pub scrollbar_thumb: D2D1_COLOR_F,
}

pub const fn rgb(hex: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

impl Palette {
    pub const fn light() -> Self {
        Self {
            window_bg: rgb(0xF7F7F8),
            toolbar_bg: rgb(0xFFFFFF),
            subbar_bg: rgb(0xFAFAFB),
            row_hover: rgb(0xEFEFF3),
            row_selected: rgb(0xE6F0FA),
            button_bg: rgb(0xF3F3F6),
            button_hover: rgb(0xE6E6EB),
            border: rgb(0xE2E2E7),
            text_primary: rgb(0x161618),
            text_secondary: rgb(0x5E5E66),
            text_muted: rgb(0x8C8C94),
            accent: rgb(0x0066CC),
            accent_bg: rgb(0xEAF3FD),
            folder_icon: rgb(0xC98A2B),
            pw_pill_bg: rgb(0xEBF7EF),
            pw_pill_border: rgb(0xB8E0C5),
            pw_pill_text: rgb(0x156834),
            pw_copied_bg: rgb(0xD3F0DC),
            danger_bg: rgb(0xFDF2F2),
            danger_hover: rgb(0xFBE4E4),
            danger_border: rgb(0xF1C0C0),
            danger_text: rgb(0xB42318),
            scrollbar_thumb: rgb(0xC8C8D0),
        }
    }

    pub const fn dark() -> Self {
        Self {
            window_bg: rgb(0x161617),
            toolbar_bg: rgb(0x1D1D1F),
            subbar_bg: rgb(0x1A1A1C),
            row_hover: rgb(0x252528),
            row_selected: rgb(0x1E3349),
            button_bg: rgb(0x28282C),
            button_hover: rgb(0x333338),
            border: rgb(0x2E2E33),
            text_primary: rgb(0xF2F2F4),
            text_secondary: rgb(0xA1A1AA),
            text_muted: rgb(0x71717A),
            accent: rgb(0x4DA3FF),
            accent_bg: rgb(0x1A2D42),
            folder_icon: rgb(0xD9A441),
            pw_pill_bg: rgb(0x152B1E),
            pw_pill_border: rgb(0x245238),
            pw_pill_text: rgb(0x6EE7A0),
            pw_copied_bg: rgb(0x1D402C),
            danger_bg: rgb(0x2B1618),
            danger_hover: rgb(0x3A1D20),
            danger_border: rgb(0x5B282D),
            danger_text: rgb(0xF87171),
            scrollbar_thumb: rgb(0x44444C),
        }
    }
}

pub fn apply_window_titlebar_theme(hwnd: HWND, mode: ThemeMode) {
    let val: i32 = if mode.is_dark() { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &val as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

pub fn load_saved_theme() -> ThemeMode {
    let subkey = to_wide_null(REG_PATH);
    let val_name = to_wide_null(REG_DARK_VALUE);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return ThemeMode::Light;
        }
        let mut reg_type = REG_VALUE_TYPE::default();
        let mut data = [0u8; 4];
        let mut size = 4u32;
        let res = RegQueryValueExW(
            hkey, PCWSTR(val_name.as_ptr()), None, Some(&mut reg_type), Some(data.as_mut_ptr()), Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if res.is_ok() && reg_type == REG_DWORD && size == 4 && u32::from_le_bytes(data) != 0 {
            return ThemeMode::Dark;
        }
    }
    ThemeMode::Light
}

pub fn save_theme(mode: ThemeMode) {
    let subkey = to_wide_null(REG_PATH);
    let val_name = to_wide_null(REG_DARK_VALUE);
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, PCWSTR::null(),
            REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hkey, None,
        ).is_ok() {
            let bytes = (if mode.is_dark() { 1u32 } else { 0u32 }).to_le_bytes();
            let _ = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_DWORD, Some(&bytes));
            let _ = RegCloseKey(hkey);
        }
    }
}