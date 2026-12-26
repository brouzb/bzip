use crate::core::error::{BzipError, BzipResult};
use crate::core::model::CompressOptions;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Detects an installed official WinRAR `Rar.exe` on the user's system.
pub fn detect_rar_exe() -> Option<PathBuf> {
    let standard = [
        r"C:\Program Files\WinRAR\Rar.exe",
        r"C:\Program Files (x86)\WinRAR\Rar.exe",
    ];
    for p in standard {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let cand = dir.join("Rar.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Creates a RAR5 archive using the system's installed `Rar.exe`.
pub fn compress_rar(rar_exe: &Path, opts: &CompressOptions) -> BzipResult<()> {
    let mut cmd = Command::new(rar_exe);
    let level = opts.level.min(5); // RAR compression levels are 0..=5
    cmd.arg("a")
        .arg("-ma5")      // RAR5 format (full UTF-8 Unicode support)
        .arg("-ep1")      // Strip base folder prefix cleanly
        .arg("-r")        // Recurse subdirectories
        .arg("-y")        // Assume Yes on prompts
        .arg("-inul")     // Quiet output
        .arg(format!("-m{level}"));

    if let Some(pw) = opts.password.as_deref().filter(|p| !p.is_empty()) {
        if opts.encrypt_headers {
            cmd.arg(format!("-hp{pw}"));
        } else {
            cmd.arg(format!("-p{pw}"));
        }
    }

    cmd.arg(&opts.output);
    for input in &opts.inputs {
        cmd.arg(input);
    }

    let status = cmd.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(BzipError::ArchiveOpen(format!("Rar.exe exited with status {status}")))
    }
}