pub mod rar_cli;
pub mod sevenz;
pub mod sevenz_cb;
pub mod sevenz_ffi;
pub mod sevenz_stream;
pub mod unrar;
pub mod unrar_ffi;

use crate::core::error::{BzipError, BzipResult};
use crate::core::model::*;
use crate::engine::sevenz::SevenZEngine;
use crate::engine::unrar::UnRarEngine;
use crate::vault::cracker::find_password_parallel;
use crate::vault::PasswordVault;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct EnginePaths {
    pub unrar_dll: Option<PathBuf>,
    pub sevenz_dll: Option<PathBuf>,
    pub rar_exe: Option<PathBuf>,
}

pub fn discover_engines() -> EnginePaths {
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            search_dirs.push(dir.to_path_buf());
            search_dirs.push(dir.join("engines"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        search_dirs.push(cwd.join("engines"));
        search_dirs.push(cwd);
    }
    search_dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("engines"));

    let find_dll = |name: &str| -> Option<PathBuf> {
        search_dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())
    };

    EnginePaths {
        unrar_dll: find_dll("UnRAR64.dll"),
        sevenz_dll: find_dll("7z.dll"),
        rar_exe: rar_cli::detect_rar_exe(),
    }
}

pub struct DualEngine {
    pub unrar: Option<UnRarEngine>,
    pub sevenz: Option<SevenZEngine>,
    pub rar_exe: Option<PathBuf>,
}

impl DualEngine {
    pub fn load_discovered() -> BzipResult<Self> {
        let paths = discover_engines();
        let unrar = match paths.unrar_dll {
            Some(p) => Some(UnRarEngine::load(&p)?),
            None => None,
        };
        let sevenz = match paths.sevenz_dll {
            Some(p) => Some(SevenZEngine::load(&p)?),
            None => None,
        };
        if unrar.is_none() && sevenz.is_none() {
            return Err(BzipError::EngineNotFound("Neither UnRAR64.dll nor 7z.dll found".into()));
        }
        Ok(Self { unrar, sevenz, rar_exe: paths.rar_exe })
    }

    pub fn can_create_rar(&self) -> bool {
        self.rar_exe.is_some()
    }

    pub fn select_engine(&self, path: &Path) -> EngineKind {
        if is_rar_signature(path) && self.unrar.is_some() {
            return EngineKind::UnRar;
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if (ext == "rar" || (ext.len() == 3 && ext.starts_with('r') && ext[1..].bytes().all(|b| b.is_ascii_digit())))
            && self.unrar.is_some()
        {
            return EngineKind::UnRar;
        }
        if ext == "exe" && self.unrar.is_some() && contains_rar_sfx_marker(path) {
            return EngineKind::UnRar;
        }
        if self.sevenz.is_some() { EngineKind::SevenZ } else { EngineKind::UnRar }
    }

    pub fn open_and_list(&self, path: &Path, password: Option<&str>) -> BzipResult<ArchiveSummary> {
        match self.select_engine(path) {
            EngineKind::UnRar => {
                let u = self.unrar.as_ref().ok_or_else(|| BzipError::EngineNotFound("UnRAR64.dll".into()))?;
                match u.open_and_list(path, password) {
                    Ok(summary) if !summary.entries.is_empty() => Ok(summary),
                    Ok(empty_summary) => {
                        if let Some(ref sz) = self.sevenz {
                            if let Ok(mut fallback) = sz.open_and_list(path, password) {
                                if !fallback.entries.is_empty() {
                                    fallback.warning = Some("Opened middle/partial RAR volume via 7z.dll — open part1 with all volumes present to extract".into());
                                    return Ok(fallback);
                                }
                            }
                        }
                        Ok(empty_summary)
                    }
                    Err(e @ (BzipError::PasswordRequired | BzipError::WrongPassword)) => Err(e),
                    Err(unrar_err) => {
                        if let Some(ref sz) = self.sevenz {
                            if let Ok(mut fallback) = sz.open_and_list(path, password) {
                                fallback.warning = Some(match &unrar_err {
                                    BzipError::MissingVolume(v) => format!("Incomplete multi-part archive — missing volume: {v} (showing partial view)"),
                                    _ => format!("Partial archive view — {unrar_err}"),
                                });
                                return Ok(fallback);
                            }
                        }
                        Err(unrar_err)
                    }
                }
            }
            _ => self.sevenz.as_ref().ok_or_else(|| BzipError::EngineNotFound("7z.dll".into()))?.open_and_list(path, password),
        }
    }

    pub fn test_password(&self, path: &Path, password: &str) -> BzipResult<bool> {
        match self.select_engine(path) {
            EngineKind::UnRar => self.unrar.as_ref().ok_or_else(|| BzipError::EngineNotFound("UnRAR64.dll".into()))?.test_password(path, password),
            _ => self.sevenz.as_ref().ok_or_else(|| BzipError::EngineNotFound("7z.dll".into()))?.test_password(path, password),
        }
    }

    pub fn crack_password(
        &self,
        path: &Path,
        vault: &PasswordVault,
        timeout_secs: u32,
        cancel: Option<Arc<AtomicBool>>,
    ) -> BzipResult<Option<String>> {
        let candidates = vault.all_candidates();
        if candidates.is_empty() {
            return Ok(None);
        }
        let outcome = find_password_parallel(&candidates, Duration::from_secs(u64::from(timeout_secs)), cancel, |pw| {
            self.test_password(path, pw).unwrap_or(false)
        })?;
        if outcome.timed_out {
            return Err(BzipError::Timeout(timeout_secs));
        }
        Ok(outcome.password)
    }

    pub fn extract(&self, path: &Path, opts: &ExtractOptions) -> BzipResult<()> {
        match self.select_engine(path) {
            EngineKind::UnRar => self.unrar.as_ref().ok_or_else(|| BzipError::EngineNotFound("UnRAR64.dll".into()))?.extract(path, opts),
            _ => self.sevenz.as_ref().ok_or_else(|| BzipError::EngineNotFound("7z.dll".into()))?.extract(path, opts),
        }
    }

    pub fn compress(&self, opts: &CompressOptions) -> BzipResult<()> {
        match opts.format {
            CompressFormat::Rar => {
                let exe = self.rar_exe.as_ref().ok_or_else(|| BzipError::EngineNotFound("Rar.exe".into()))?;
                rar_cli::compress_rar(exe, opts)
            }
            CompressFormat::Zip | CompressFormat::SevenZ => {
                self.sevenz.as_ref().ok_or_else(|| BzipError::EngineNotFound("7z.dll".into()))?.compress(opts)
            }
        }
    }
}

fn is_rar_signature(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else { return false };
    let mut sig = [0u8; 8];
    let Ok(n) = f.read(&mut sig) else { return false };
    n >= 7 && &sig[..6] == b"Rar!\x1A\x07"
}

fn contains_rar_sfx_marker(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else { return false };
    let mut buf = vec![0u8; 512 * 1024];
    let Ok(n) = f.read(&mut buf) else { return false };
    buf[..n].windows(6).any(|w| w == b"Rar!\x1A\x07")
}