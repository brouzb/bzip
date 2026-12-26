use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use crate::core::model::ExtractOptions;
use crate::engine::DualEngine;
use crate::vault::dpapi;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE, HWND};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject, INFINITE,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const JOB_MAGIC: &[u8; 4] = b"BZUJ";
const JOB_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UacExtractJob {
    pub archive_path: PathBuf,
    pub destination: PathBuf,
    pub password: Option<String>,
    pub indices: Option<Vec<u32>>,
    pub overwrite: bool,
    pub result_path: PathBuf,
}

/// Returns true if the current process already runs with an elevated admin token.
pub fn is_process_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut TOKEN_ELEVATION as *mut c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(token);
        ok.is_ok() && elev.TokenIsElevated != 0
    }
}

/// Probes the destination (or its nearest existing ancestor) for actual write access.
/// Returns true when writing requires UAC elevation (e.g., `C:\Program Files\...`).
pub fn needs_elevation_for_dir(dest: &Path) -> bool {
    if is_process_elevated() {
        return false;
    }
    let Some(probe_dir) = nearest_existing_dir(dest) else {
        return false;
    };
    let nonce = unique_nonce();
    let probe_file = probe_dir.join(format!(".bzip_uac_probe_{nonce}.tmp"));
    match OpenOptions::new().write(true).create_new(true).open(&probe_file) {
        Ok(f) => {
            drop(f);
            let _ = fs::remove_file(&probe_file);
            false
        }
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    }
}

fn nearest_existing_dir(path: &Path) -> Option<PathBuf> {
    let mut cur = path.to_path_buf();
    loop {
        if cur.is_dir() {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Spawns an elevated worker (`bzip.exe --uac-extract-job <dpapi_file>`) via `runas`
/// and waits for completion, keeping passwords off the command line.
pub fn run_elevated_extract(archive_path: &Path, opts: &ExtractOptions, owner: Option<HWND>) -> BzipResult<()> {
    let exe_path = std::env::current_exe()?;
    let nonce = unique_nonce();
    let job_path = std::env::temp_dir().join(format!("bzip_uac_job_{nonce}.dat"));
    let result_path = std::env::temp_dir().join(format!("bzip_uac_res_{nonce}.txt"));

    let job = UacExtractJob {
        archive_path: archive_path.to_path_buf(),
        destination: opts.destination.clone(),
        password: opts.password.clone(),
        indices: opts.indices.clone(),
        overwrite: opts.overwrite,
        result_path: result_path.clone(),
    };

    let mut plain = encode_job(&job);
    let encrypted = dpapi::protect_local_machine(&plain);
    dpapi::zeroize(&mut plain);
    fs::write(&job_path, encrypted?)?;

    let verb_w = to_wide_null("runas");
    let file_w = to_wide_null(&exe_path.to_string_lossy());
    let params = format!("--uac-extract-job \"{}\"", job_path.display());
    let params_w = to_wide_null(&params);

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: owner.unwrap_or_default(),
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };

    let launch_res = unsafe { ShellExecuteExW(&mut sei) };
    if let Err(e) = launch_res {
        let _ = fs::remove_file(&job_path);
        let _ = fs::remove_file(&result_path);
        let cancelled = e.code() == ERROR_CANCELLED.to_hresult() || unsafe { GetLastError() == ERROR_CANCELLED };
        return Err(if cancelled {
            BzipError::Cancelled
        } else {
            BzipError::ArchiveOpen(format!("UAC elevation failed: {e}"))
        });
    }

    let mut exit_code = 1u32;
    unsafe {
        if !sei.hProcess.is_invalid() {
            let _ = WaitForSingleObject(sei.hProcess, INFINITE);
            let _ = GetExitCodeProcess(sei.hProcess, &mut exit_code);
            let _ = CloseHandle(sei.hProcess);
        }
    }

    let _ = fs::remove_file(&job_path);
    let msg = fs::read_to_string(&result_path).unwrap_or_default();
    let _ = fs::remove_file(&result_path);

    if exit_code == 0 {
        Ok(())
    } else if msg.contains("WRONG_PASSWORD") {
        Err(BzipError::WrongPassword)
    } else if msg.contains("PASSWORD_REQUIRED") {
        Err(BzipError::PasswordRequired)
    } else {
        Err(BzipError::ArchiveOpen(if msg.trim().is_empty() {
            format!("Elevated worker exited with code {exit_code}")
        } else {
            msg.trim().to_owned()
        }))
    }
}

/// Entrypoint executed inside the elevated `--uac-extract-job <file>` worker process.
pub fn execute_uac_worker_job(job_path: &Path) -> BzipResult<()> {
    let encrypted = fs::read(job_path)?;
    let _ = fs::remove_file(job_path);
    let mut plain = dpapi::unprotect(&encrypted)?;
    let job = decode_job(&plain);
    dpapi::zeroize(&mut plain);
    let job = job?;

    let engine = DualEngine::load_discovered()?;
    let opts = ExtractOptions {
        destination: job.destination,
        password: job.password,
        indices: job.indices,
        overwrite: job.overwrite,
    };

    let res = engine.extract(&job.archive_path, &opts);
    match &res {
        Ok(()) => { let _ = fs::write(&job.result_path, "OK"); }
        Err(BzipError::WrongPassword) => { let _ = fs::write(&job.result_path, "WRONG_PASSWORD"); }
        Err(BzipError::PasswordRequired) => { let _ = fs::write(&job.result_path, "PASSWORD_REQUIRED"); }
        Err(e) => { let _ = fs::write(&job.result_path, format!("ERROR: {e}")); }
    }
    res
}

pub fn encode_job(job: &UacExtractJob) -> Vec<u8> {
    let mut buf = Vec::with_capacity(256);
    buf.extend_from_slice(JOB_MAGIC);
    buf.extend_from_slice(&JOB_VERSION.to_le_bytes());
    write_str(&mut buf, &job.archive_path.to_string_lossy());
    write_str(&mut buf, &job.destination.to_string_lossy());
    write_str(&mut buf, &job.result_path.to_string_lossy());
    buf.push(u8::from(job.overwrite));
    match &job.password {
        Some(pw) => { buf.push(1); write_str(&mut buf, pw); }
        None => buf.push(0),
    }
    match &job.indices {
        Some(list) => {
            buf.push(1);
            buf.extend_from_slice(&(list.len() as u32).to_le_bytes());
            for &idx in list { buf.extend_from_slice(&idx.to_le_bytes()); }
        }
        None => buf.push(0),
    }
    buf
}

pub fn decode_job(data: &[u8]) -> BzipResult<UacExtractJob> {
    if data.len() < 8 || &data[..4] != JOB_MAGIC {
        return Err(BzipError::Vault("Invalid UAC job magic".into()));
    }
    let mut off = 4usize;
    let ver = read_u32(data, &mut off)?;
    if ver != JOB_VERSION {
        return Err(BzipError::Vault(format!("Unsupported UAC job version {ver}")));
    }
    let archive_path = PathBuf::from(read_str(data, &mut off)?);
    let destination = PathBuf::from(read_str(data, &mut off)?);
    let result_path = PathBuf::from(read_str(data, &mut off)?);
    let overwrite = read_u8(data, &mut off)? != 0;
    let password = if read_u8(data, &mut off)? != 0 { Some(read_str(data, &mut off)?) } else { None };
    let indices = if read_u8(data, &mut off)? != 0 {
        let count = read_u32(data, &mut off)? as usize;
        let mut v = Vec::with_capacity(count.min(100_000));
        for _ in 0..count { v.push(read_u32(data, &mut off)?); }
        Some(v)
    } else {
        None
    };
    Ok(UacExtractJob { archive_path, destination, password, indices, overwrite, result_path })
}

fn write_str(buf: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
    buf.extend_from_slice(b);
}
fn read_u8(data: &[u8], off: &mut usize) -> BzipResult<u8> {
    let b = *data.get(*off).ok_or_else(|| BzipError::Vault("Truncated UAC job".into()))?;
    *off += 1;
    Ok(b)
}
fn read_u32(data: &[u8], off: &mut usize) -> BzipResult<u32> {
    let bytes: [u8; 4] = data.get(*off..*off + 4).ok_or_else(|| BzipError::Vault("Truncated UAC job".into()))?.try_into().unwrap();
    *off += 4;
    Ok(u32::from_le_bytes(bytes))
}
fn read_str(data: &[u8], off: &mut usize) -> BzipResult<String> {
    let len = read_u32(data, off)? as usize;
    let slice = data.get(*off..*off + len).ok_or_else(|| BzipError::Vault("Truncated UAC job string".into()))?;
    *off += len;
    String::from_utf8(slice.to_vec()).map_err(|_| BzipError::Vault("Invalid UTF-8 in UAC job".into()))
}
fn unique_nonce() -> u128 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    nanos ^ (u128::from(std::process::id()) << 64)
}