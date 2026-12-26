pub mod codec;
pub mod cracker;
pub mod dpapi;

pub use codec::{read_timeout_seconds, write_timeout_seconds};

use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use crate::vault::codec::{current_windows_filetime, parse_vault_plain, serialize_vault_plain, sort_entries};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

pub const VAULT_MAGIC: u32 = 0x5650_5A4E; // 'NZPV'
pub const VAULT_VERSION_1: u32 = 1;
pub const VAULT_VERSION_2: u32 = 2;
pub const VAULT_FLAG_MANUAL: u32 = 0x0000_0001;
pub const VAULT_FLAG_BUILTIN: u32 = 0x0000_0002;
pub const DEFAULT_TIMEOUT_SECS: u32 = 30;
pub const MAX_TIMEOUT_SECS: u32 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultEntry {
    pub password: String,
    pub use_count: u64,
    pub last_used_utc: u64,
    pub flags: u32,
}

impl VaultEntry {
    pub fn is_manual(&self) -> bool { (self.flags & VAULT_FLAG_MANUAL) != 0 }
    pub fn is_builtin(&self) -> bool { (self.flags & VAULT_FLAG_BUILTIN) != 0 }
}

#[derive(Debug, Clone)]
pub struct PasswordVault {
    path: PathBuf,
    entries: Vec<VaultEntry>,
}

impl PasswordVault {
    pub fn default_vault_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("bzip").join("SmartPasswordVault.dat")
    }

    pub fn load_default() -> BzipResult<Self> {
        Self::load_from_path(Self::default_vault_path())
    }

    pub fn load_from_path(path: PathBuf) -> BzipResult<Self> {
        if !path.exists() {
            return Ok(Self { path, entries: Vec::new() });
        }
        let encrypted = fs::read(&path)?;
        if encrypted.is_empty() || encrypted.len() > 16 * 1024 * 1024 {
            return Err(BzipError::Vault("Vault file size out of bounds".into()));
        }
        let mut plain = dpapi::unprotect(&encrypted)?;
        let entries = parse_vault_plain(&plain)?;
        dpapi::zeroize(&mut plain);
        Ok(Self { path, entries })
    }

    pub fn entries(&self) -> &[VaultEntry] { &self.entries }
    pub fn path(&self) -> &Path { &self.path }

    /// Returns only the user's own saved passwords, ranked by highest UseCount first.
    pub fn all_candidates(&self) -> Vec<VaultEntry> {
        self.entries.clone()
    }

    pub fn record_success(&mut self, password: &str) {
        if password.is_empty() { return; }
        let now = current_windows_filetime();
        if let Some(existing) = self.entries.iter_mut().find(|e| e.password == password) {
            existing.use_count = existing.use_count.saturating_add(1);
            existing.last_used_utc = now;
        } else {
            self.entries.push(VaultEntry {
                password: password.to_owned(), use_count: 1, last_used_utc: now, flags: 0,
            });
        }
        sort_entries(&mut self.entries);
    }

    pub fn add_manual(&mut self, password: &str) -> bool {
        if password.is_empty() { return false; }
        if let Some(existing) = self.entries.iter_mut().find(|e| e.password == password) {
            existing.flags |= VAULT_FLAG_MANUAL;
            return false;
        }
        self.entries.push(VaultEntry {
            password: password.to_owned(), use_count: 0, last_used_utc: current_windows_filetime(), flags: VAULT_FLAG_MANUAL,
        });
        sort_entries(&mut self.entries);
        true
    }

    pub fn remove(&mut self, password: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.password != password);
        self.entries.len() != before
    }

    pub fn clear(&mut self) { self.entries.clear(); }

    pub fn save(&self) -> BzipResult<()> {
        if let Some(parent) = self.path.parent() { fs::create_dir_all(parent)?; }
        let mut plain = serialize_vault_plain(&self.entries);
        let encrypted = dpapi::protect(&plain);
        dpapi::zeroize(&mut plain);
        let encrypted = encrypted?;

        let tmp_path = PathBuf::from(format!("{}.tmp", self.path.display()));
        {
            let mut f = File::create(&tmp_path)?;
            f.write_all(&encrypted)?;
            f.sync_all()?;
        }

        let src_w = to_wide_null(&tmp_path.to_string_lossy());
        let dst_w = to_wide_null(&self.path.to_string_lossy());
        unsafe {
            if let Err(e) = MoveFileExW(
                PCWSTR(src_w.as_ptr()),
                PCWSTR(dst_w.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            ) {
                let _ = fs::remove_file(&tmp_path);
                return Err(BzipError::Vault(format!("Atomic vault save failed: {e}")));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_temp_vault_preserves_manual_and_ranking() {
        let tmp = std::env::temp_dir().join("bzip_v2_test_vault.dat");
        let _ = fs::remove_file(&tmp);

        let mut v = PasswordVault::load_from_path(tmp.clone()).unwrap();
        v.add_manual("رمز_دستی_۰");
        v.record_success("soft98.ir");
        v.record_success("soft98.ir");
        v.record_success("www.p30download.com");
        v.save().unwrap();

        let reloaded = PasswordVault::load_from_path(tmp.clone()).unwrap();
        assert_eq!(reloaded.entries().len(), 3);
        assert_eq!(reloaded.entries()[0].password, "soft98.ir");
        assert_eq!(reloaded.entries()[0].use_count, 2);
        assert_eq!(reloaded.entries()[2].password, "رمز_دستی_۰");
        assert_eq!(reloaded.entries()[2].use_count, 0);
        assert!(reloaded.entries()[2].is_manual());
        assert_eq!(reloaded.all_candidates().len(), 3);
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn readonly_decrypts_live_v140_vault_if_present() {
        let live_path = PasswordVault::default_vault_path();
        if live_path.exists() {
            let v = PasswordVault::load_from_path(live_path).expect("Must decrypt live v1.4.0 DPAPI vault");
            println!(
                "LIVE_VAULT_OK: user_entries={}, manual_entries={}, max_use_count={}, total_candidates={}",
                v.entries().len(),
                v.entries().iter().filter(|e| e.is_manual()).count(),
                v.entries().iter().map(|e| e.use_count).max().unwrap_or(0),
                v.all_candidates().len(),
            );
        }
    }
}