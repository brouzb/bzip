use crate::core::error::{BzipError, BzipResult};
use encoding_rs::{WINDOWS_1252, WINDOWS_1256};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

/// Returns true if `c` is a Persian/Arabic script letter or ZWNJ (U+200C).
fn is_persian_letter(c: char) -> bool {
    matches!(
        c,
        '\u{0621}'..='\u{064A}'
            | '\u{067E}' // پ
            | '\u{0686}' // چ
            | '\u{0698}' // ژ
            | '\u{06A9}' // ک
            | '\u{06AF}' // گ
            | '\u{06CC}' // ی
            | '\u{06F0}'..='\u{06F9}' // ۰-۹
            | '\u{200C}' // ZWNJ
    )
}

/// Decodes raw archive filename bytes with smart UTF-8 vs Windows-1256 detection.
pub fn decode_archive_bytes(raw: &[u8], utf8_flag: bool) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if utf8_flag {
        return String::from_utf8_lossy(raw).into_owned();
    }
    if raw.is_ascii() {
        return String::from_utf8_lossy(raw).into_owned();
    }
    if let Ok(valid_utf8) = std::str::from_utf8(raw) {
        return valid_utf8.to_owned();
    }
    let (decoded, _, _) = WINDOWS_1256.decode(raw);
    decoded.into_owned()
}

/// Repairs legacy Persian ZIP filenames that were wrongly decoded as Windows-1252
/// by an upstream engine running on an English-locale Windows system.
pub fn repair_persian_zip_mojibake(input: &str) -> String {
    if input.is_ascii() || input.chars().any(is_persian_letter) {
        return input.to_owned();
    }

    let (re_bytes, _, had_unmappable) = WINDOWS_1252.encode(input);
    if had_unmappable {
        return input.to_owned();
    }

    let non_ascii_count = re_bytes.iter().filter(|&&b| b >= 0x80).count();
    if non_ascii_count < 2 {
        return input.to_owned();
    }

    let (candidate, _, had_errors) = WINDOWS_1256.decode(&re_bytes);
    if had_errors {
        return input.to_owned();
    }

    let mut persian_total = 0usize;
    let mut max_run = 0usize;
    let mut current_run = 0usize;

    for ch in candidate.chars() {
        if is_persian_letter(ch) {
            persian_total += 1;
            current_run += 1;
            if current_run > max_run {
                max_run = current_run;
            }
        } else {
            current_run = 0;
        }
    }

    // Require at least one contiguous run of 2+ Persian letters and >=75% match
    // so genuine French/German names like "Café" or "Über_Straße" remain intact.
    if max_run >= 2 && persian_total * 4 >= non_ascii_count * 3 {
        candidate.into_owned()
    } else {
        input.to_owned()
    }
}

/// Sanitizes an archive member path against Zip-Slip traversal and invalid Windows chars
/// while fully preserving Persian Unicode characters and ZWNJ.
pub fn sanitize_extract_relative_path(raw: &str) -> BzipResult<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let mut out = PathBuf::new();

    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(part) => {
                let s = part.to_string_lossy();
                let cleaned: String = s
                    .chars()
                    .map(|c| match c {
                        '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\0' => '_',
                        _ => c,
                    })
                    .collect();
                let trimmed = cleaned.trim_end_matches([' ', '.']);
                if !trimmed.is_empty() {
                    out.push(trimmed);
                }
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(BzipError::InvalidPath(raw.to_owned()));
            }
        }
    }

    if out.as_os_str().is_empty() {
        return Err(BzipError::InvalidPath(raw.to_owned()));
    }
    Ok(out)
}

/// Converts a Rust &str into a null-terminated UTF-16 buffer for Win32 APIs.
pub fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Converts a Path into a null-terminated UTF-16 buffer, automatically prepending
/// `\\?\` for long paths (> 240 UTF-16 code units) so deep Persian paths never fail.
pub fn to_long_windows_path(path: &Path) -> Vec<u16> {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    let s = path.to_string_lossy();
    if raw.len() > 240 && !s.starts_with(r"\\?\") && path.is_absolute() {
        let prefixed = if let Some(unc) = s.strip_prefix(r"\\") {
            format!(r"\\?\UNC\{unc}")
        } else {
            format!(r"\\?\{s}")
        };
        to_wide_null(&prefixed)
    } else {
        raw.into_iter().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_persian_utf8_and_cp1256() {
        let persian_utf8 = "گزارش_پروژه_نهایی.pdf";
        assert_eq!(decode_archive_bytes(persian_utf8.as_bytes(), true), persian_utf8);
        assert_eq!(decode_archive_bytes(persian_utf8.as_bytes(), false), persian_utf8);

        // Authentic legacy Windows-1256 bytes: "پچژگک_گزارش.txt"
        // (0x81=پ, 0x8D=چ, 0x8E=ژ, 0x90=گ, 0x98=ک)
        let persian_cp1256_text = "پچژگک_گزارش.txt";
        let (cp1256_bytes, _, had_unmappable) = WINDOWS_1256.encode(persian_cp1256_text);
        assert!(!had_unmappable);
        assert_eq!(decode_archive_bytes(&cp1256_bytes, false), persian_cp1256_text);
    }

    #[test]
    fn repairs_cp1252_mojibake_without_hurting_european_names() {
        let persian = "سلام_گزارش_پروژه.txt";
        let (cp1256_bytes, _, _) = WINDOWS_1256.encode(persian);
        let (mojibake, _, _) = WINDOWS_1252.decode(&cp1256_bytes);
        assert_ne!(mojibake, persian);
        assert_eq!(repair_persian_zip_mojibake(&mojibake), persian);

        assert_eq!(repair_persian_zip_mojibake("Café_2026.pdf"), "Café_2026.pdf");
        assert_eq!(repair_persian_zip_mojibake("Über_Straße.docx"), "Über_Straße.docx");
        assert_eq!(repair_persian_zip_mojibake("پوشه_فارسی/فایل.txt"), "پوشه_فارسی/فایل.txt");
    }

    #[test]
    fn blocks_zip_slip_and_keeps_persian_zwnj() {
        assert!(sanitize_extract_relative_path("../evil.exe").is_err());
        assert!(sanitize_extract_relative_path(r"C:\Windows\a.dll").is_err());
        let ok = sanitize_extract_relative_path("می\u{200C}خواهم/طرح_نهایی.3dm").unwrap();
        assert_eq!(ok, PathBuf::from("می\u{200C}خواهم").join("طرح_نهایی.3dm"));
    }
}