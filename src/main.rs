#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bzip_core::core::batch::coalesce_explorer_batch;
use bzip_core::core::error::BzipError;
use bzip_core::core::model::CompressFormat;
use bzip_core::core::shell_reg::{
    register_explorer_context_menu, run_quick_compress_many, run_quick_extract,
    unregister_explorer_context_menu,
};
use bzip_core::core::uac::execute_uac_worker_job;
use bzip_core::engine::discover_engines;
use bzip_core::ui::actions::LaunchMode;
use bzip_core::ui::window::run_gui;
use bzip_core::vault::{read_timeout_seconds, PasswordVault};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(pos) = args.iter().position(|a| a == "--uac-extract-job") {
        if let Some(job_arg) = args.get(pos + 1) {
            if let Err(e) = execute_uac_worker_job(&PathBuf::from(job_arg)) {
                eprintln!("UAC worker error: {e}");
                std::process::exit(2);
            }
            return;
        }
        std::process::exit(3);
    }

    if args.iter().any(|a| a == "--register-shell") {
        let all_users = args.iter().any(|a| a == "--all-users");
        if let Ok(exe) = std::env::current_exe() {
            if let Err(e) = register_explorer_context_menu(&exe, all_users) {
                eprintln!("Shell registration failed: {e}");
                std::process::exit(4);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--unregister-shell") {
        unregister_explorer_context_menu();
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--extract-here" || a == "--extract-to-folder") {
        let into_subfolder = args[pos] == "--extract-to-folder";
        if let Some(arc_arg) = args.get(pos + 1) {
            let p = PathBuf::from(arc_arg);
            match run_quick_extract(&p, into_subfolder) {
                Ok(_) => return,
                Err(BzipError::PasswordRequired) => {
                    let _ = run_gui(LaunchMode::ExtractDialog(p), false, None);
                    return;
                }
                Err(e) => {
                    let _ = run_gui(LaunchMode::ShowError(Some(p), format!("{e}")), false, None);
                    return;
                }
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--compress-zip" || a == "--compress-7z" || a == "--compress-rar") {
        let (key, fmt) = match args[pos].as_str() {
            "--compress-7z" => ("compress_7z", CompressFormat::SevenZ),
            "--compress-rar" => ("compress_rar", CompressFormat::Rar),
            _ => ("compress_zip", CompressFormat::Zip),
        };
        let cli_paths: Vec<PathBuf> = args[pos + 1..].iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
        if cli_paths.is_empty() { return; }

        let batch = if cli_paths.len() == 1 {
            match coalesce_explorer_batch(key, &cli_paths[0]) {
                Ok(Some(all)) => all,
                Ok(None) => return, // Handed off to the single leader process
                Err(_) => cli_paths,
            }
        } else {
            cli_paths
        };

        if let Err(e) = run_quick_compress_many(&batch, fmt) {
            let _ = run_gui(LaunchMode::ShowError(None, format!("Quick compress failed: {e}")), false, None);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--extract-dialog") {
        if let Some(arc_arg) = args.get(pos + 1) {
            let _ = run_gui(LaunchMode::ExtractDialog(PathBuf::from(arc_arg)), false, None);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--compress-dialog") {
        let cli_paths: Vec<PathBuf> = args[pos + 1..].iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
        if cli_paths.is_empty() { return; }

        let batch = if cli_paths.len() == 1 {
            match coalesce_explorer_batch("compress_dialog", &cli_paths[0]) {
                Ok(Some(all)) => all,
                Ok(None) => return, // Handed off to the single leader process -> only ONE dialog opens!
                Err(_) => cli_paths,
            }
        } else {
            cli_paths
        };

        let _ = run_gui(LaunchMode::CompressDialog(batch), false, None);
        return;
    }

    if args.iter().any(|a| a == "--diag") {
        let paths = discover_engines();
        println!("bzip v2.0.2 — Core Diagnostics");
        println!("  UnRAR64.dll : {}", paths.unrar_dll.as_ref().map_or("MISSING".into(), |p| p.display().to_string()));
        println!("  7z.dll      : {}", paths.sevenz_dll.as_ref().map_or("MISSING".into(), |p| p.display().to_string()));
        println!("  Rar.exe     : {}", paths.rar_exe.as_ref().map_or("NOT INSTALLED".into(), |p| p.display().to_string()));
        match PasswordVault::load_default() {
            Ok(v) => println!(
                "  Vault       : OK ({} saved passwords, timeout={}s)",
                v.entries().len(), read_timeout_seconds()
            ),
            Err(e) => println!("  Vault       : ERROR ({e})"),
        }
        return;
    }

    let smoke = args.iter().any(|a| a == "--smoke-test");
    let mut smoke_report: Option<PathBuf> = None;
    let mut archive_arg: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--smoke-report" && i + 1 < args.len() {
            smoke_report = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i].starts_with("--") {
            i += 1;
        } else {
            archive_arg = Some(PathBuf::from(&args[i]));
            i += 1;
        }
    }

    let launch = match archive_arg {
        Some(p) => LaunchMode::Open(p),
        None => LaunchMode::Empty,
    };
    if let Err(e) = run_gui(launch, smoke, smoke_report) {
        eprintln!("bzip startup error: {e}");
        std::process::exit(1);
    }
}