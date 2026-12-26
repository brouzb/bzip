use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use crate::vault::{VaultEntry, DEFAULT_TIMEOUT_SECS, MAX_TIMEOUT_SECS, VAULT_FLAG_MANUAL, VAULT_MAGIC, VAULT_VERSION_1, VAULT_VERSION_2};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
};

const MAX_ENTRIES: usize = 10_000;
const REG_PATH: &str = r"Software\bzip\FM";
const REG_TIMEOUT_VALUE: &str = "AutoPasswordTimeoutSeconds";

pub fn current_windows_filetime() -> u64 {
    const EPOCH_DIFF_TICKS: u64 = 116_444_736_000_000_000;
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    EPOCH_DIFF_TICKS + dur.as_secs() * 10_000_000 + u64::from(dur.subsec_nanos() / 100)
}

pub fn sort_entries(entries: &mut [VaultEntry]) {
    entries.sort_by(|a, b| {
        b.use_count
            .cmp(&a.use_count)
            .then_with(|| b.last_used_utc.cmp(&a.last_used_utc))
            .then_with(|| a.password.cmp(&b.password))
    });
}

fn read_u32(data: &[u8], off: &mut usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(*off..*off + 4)?.try_into().ok()?;
    *off += 4;
    Some(u32::from_le_bytes(bytes))
}

fn read_u64(data: &[u8], off: &mut usize) -> Option<u64> {
    let bytes: [u8; 8] = data.get(*off..*off + 8)?.try_into().ok()?;
    *off += 8;
    Some(u64::from_le_bytes(bytes))
}

pub fn parse_vault_plain(data: &[u8]) -> BzipResult<Vec<VaultEntry>> {
    let mut off = 0usize;
    let magic = read_u32(data, &mut off).ok_or_else(|| BzipError::Vault("Truncated magic".into()))?;
    let version = read_u32(data, &mut off).ok_or_else(|| BzipError::Vault("Truncated version".into()))?;
    let count = read_u32(data, &mut off).ok_or_else(|| BzipError::Vault("Truncated count".into()))?;

    if magic != VAULT_MAGIC || (version != VAULT_VERSION_1 && version != VAULT_VERSION_2) || count as usize > MAX_ENTRIES {
        return Err(BzipError::Vault(format!("Invalid vault header (magic=0x{magic:08X}, ver={version}, count={count})")));
    }

    let mut entries: Vec<VaultEntry> = Vec::with_capacity(count as usize);
    let mut dedup: HashMap<String, usize> = HashMap::with_capacity(count as usize);

    for _ in 0..count {
        let Some(use_count) = read_u64(data, &mut off) else { break };
        let Some(last_used_utc) = read_u64(data, &mut off) else { break };
        let flags = if version >= VAULT_VERSION_2 {
            let Some(f) = read_u32(data, &mut off) else { break };
            f
        } else {
            0
        };
        let Some(pw_len) = read_u32(data, &mut off) else { break };
        if pw_len == 0 || pw_len > 65_536 || off + pw_len as usize > data.len() { break; }
        let pw_bytes = &data[off..off + pw_len as usize];
        off += pw_len as usize;
        let Ok(password) = std::str::from_utf8(pw_bytes) else { continue };

        let is_manual = (flags & VAULT_FLAG_MANUAL) != 0;
        if !password.is_empty() && (use_count > 0 || is_manual) {
            if let Some(&idx) = dedup.get(password) {
                let ex = &mut entries[idx];
                ex.use_count = ex.use_count.saturating_add(use_count);
                ex.flags |= flags & VAULT_FLAG_MANUAL;
                ex.last_used_utc = ex.last_used_utc.max(last_used_utc);
            } else {
                dedup.insert(password.to_owned(), entries.len());
                entries.push(VaultEntry {
                    password: password.to_owned(),
                    use_count,
                    last_used_utc,
                    flags: flags & VAULT_FLAG_MANUAL,
                });
            }
        }
    }

    sort_entries(&mut entries);
    Ok(entries)
}

pub fn serialize_vault_plain(entries: &[VaultEntry]) -> Vec<u8> {
    let count = entries.len().min(MAX_ENTRIES) as u32;
    let mut buf = Vec::with_capacity(12 + entries.len() * 36);
    buf.extend_from_slice(&VAULT_MAGIC.to_le_bytes());
    buf.extend_from_slice(&VAULT_VERSION_2.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());

    for e in entries.iter().take(count as usize) {
        let utf8 = e.password.as_bytes();
        let flags = e.flags & VAULT_FLAG_MANUAL;
        buf.extend_from_slice(&e.use_count.to_le_bytes());
        buf.extend_from_slice(&e.last_used_utc.to_le_bytes());
        buf.extend_from_slice(&flags.to_le_bytes());
        buf.extend_from_slice(&(utf8.len() as u32).to_le_bytes());
        buf.extend_from_slice(utf8);
    }
    buf
}

pub fn read_timeout_seconds() -> u32 {
    let subkey = to_wide_null(REG_PATH);
    let val_name = to_wide_null(REG_TIMEOUT_VALUE);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return DEFAULT_TIMEOUT_SECS;
        }
        let mut reg_type = REG_VALUE_TYPE::default();
        let mut data = [0u8; 4];
        let mut size = 4u32;
        let res = RegQueryValueExW(
            hkey, PCWSTR(val_name.as_ptr()), None, Some(&mut reg_type), Some(data.as_mut_ptr()), Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if res.is_ok() && reg_type == REG_DWORD && size == 4 {
            return u32::from_le_bytes(data).clamp(1, MAX_TIMEOUT_SECS);
        }
    }
    DEFAULT_TIMEOUT_SECS
}

pub fn write_timeout_seconds(secs: u32) -> BzipResult<()> {
    let clamped = secs.clamp(1, MAX_TIMEOUT_SECS);
    let subkey = to_wide_null(REG_PATH);
    let val_name = to_wide_null(REG_TIMEOUT_VALUE);
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, PCWSTR::null(),
            REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hkey, None,
        ).is_err() {
            return Err(BzipError::Vault("Failed to open registry key".into()));
        }
        let bytes = clamped.to_le_bytes();
        let res = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(hkey);
        if res.is_err() {
            return Err(BzipError::Vault("Failed to save timeout value".into()));
        }
    }
    Ok(())
}