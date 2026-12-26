use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use std::ptr;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_LOCAL_MACHINE, CRYPTPROTECT_UI_FORBIDDEN,
    CRYPT_INTEGER_BLOB,
};

const VAULT_DESCR: &str = "bzip Smart Password Vault";

pub fn protect(plaintext: &[u8]) -> BzipResult<Vec<u8>> {
    protect_with_flags(plaintext, CRYPTPROTECT_UI_FORBIDDEN)
}

/// Encrypts short-lived IPC payloads so an elevated worker (even under a separate admin account)
/// can decrypt them without ever passing secrets on the command line.
pub fn protect_local_machine(plaintext: &[u8]) -> BzipResult<Vec<u8>> {
    protect_with_flags(plaintext, CRYPTPROTECT_UI_FORBIDDEN | CRYPTPROTECT_LOCAL_MACHINE)
}

fn protect_with_flags(plaintext: &[u8], flags: u32) -> BzipResult<Vec<u8>> {
    let descr_w = to_wide_null(VAULT_DESCR);
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: plaintext.len() as u32,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &in_blob,
            PCWSTR(descr_w.as_ptr()),
            None,
            None,
            None,
            flags,
            &mut out_blob,
        )
        .map_err(|e| BzipError::Vault(format!("CryptProtectData failed: {e}")))?;

        let result = if !out_blob.pbData.is_null() && out_blob.cbData > 0 {
            std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec()
        } else {
            Vec::new()
        };

        if !out_blob.pbData.is_null() {
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        }
        Ok(result)
    }
}

pub fn unprotect(ciphertext: &[u8]) -> BzipResult<Vec<u8>> {
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: ciphertext.len() as u32,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .map_err(|e| BzipError::Vault(format!("CryptUnprotectData failed: {e}")))?;

        let result = if !out_blob.pbData.is_null() && out_blob.cbData > 0 {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let vec = slice.to_vec();
            ptr::write_bytes(out_blob.pbData, 0, out_blob.cbData as usize);
            vec
        } else {
            Vec::new()
        };

        if !out_blob.pbData.is_null() {
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        }
        Ok(result)
    }
}

pub fn zeroize(buf: &mut [u8]) {
    unsafe {
        ptr::write_bytes(buf.as_mut_ptr(), 0, buf.len());
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}