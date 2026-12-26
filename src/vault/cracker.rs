use crate::core::error::{BzipError, BzipResult};
use crate::vault::VaultEntry;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct CrackOutcome {
    pub password: Option<String>,
    pub tried_count: usize,
    pub elapsed: Duration,
    pub timed_out: bool,
}

/// Tests ranked password candidates in parallel using Rayon with instant early-stop
/// and a strict timeout budget (default 30s). Top-ranked user entries are checked first.
pub fn find_password_parallel<F>(
    candidates: &[VaultEntry],
    timeout: Duration,
    cancel_flag: Option<Arc<AtomicBool>>,
    verifier: F,
) -> BzipResult<CrackOutcome>
where
    F: Fn(&str) -> bool + Sync,
{
    let start = Instant::now();
    let found_flag = AtomicBool::new(false);
    let timed_out_flag = AtomicBool::new(false);
    let tried = std::sync::atomic::AtomicUsize::new(0);
    let winner: Mutex<Option<String>> = Mutex::new(None);

    let is_stopped = || -> bool {
        if found_flag.load(Ordering::Relaxed) {
            return true;
        }
        if let Some(ref c) = cancel_flag {
            if c.load(Ordering::Relaxed) {
                return true;
            }
        }
        if start.elapsed() >= timeout {
            timed_out_flag.store(true, Ordering::Relaxed);
            return true;
        }
        false
    };

    // Stage 1: Test the top 4 most-frequent passwords first in priority order
    let fast_cut = candidates.len().min(4);
    for entry in &candidates[..fast_cut] {
        if is_stopped() {
            break;
        }
        tried.fetch_add(1, Ordering::Relaxed);
        if verifier(&entry.password) {
            *winner.lock().unwrap() = Some(entry.password.clone());
            found_flag.store(true, Ordering::Relaxed);
            break;
        }
    }

    // Stage 2: Parallel scan across remaining candidates
    if !found_flag.load(Ordering::Relaxed) && fast_cut < candidates.len() {
        candidates[fast_cut..].par_iter().for_each(|entry| {
            if is_stopped() {
                return;
            }
            tried.fetch_add(1, Ordering::Relaxed);
            if verifier(&entry.password) {
                let mut guard = winner.lock().unwrap();
                if guard.is_none() {
                    *guard = Some(entry.password.clone());
                }
                found_flag.store(true, Ordering::Relaxed);
            }
        });
    }

    if let Some(ref c) = cancel_flag {
        if c.load(Ordering::Relaxed) && winner.lock().unwrap().is_none() {
            return Err(BzipError::Cancelled);
        }
    }

    let password = winner.into_inner().unwrap();
    let timed_out = password.is_none() && timed_out_flag.load(Ordering::Relaxed);
    Ok(CrackOutcome {
        password,
        tried_count: tried.load(Ordering::Relaxed),
        elapsed: start.elapsed(),
        timed_out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_cracker_finds_target_and_stops() {
        let sample_pws = ["123", "alpha", "beta", "gamma", "www.soft98.ir", "delta"];
        let cands: Vec<VaultEntry> = sample_pws
            .iter()
            .map(|&p| VaultEntry {
                password: p.to_owned(),
                use_count: 0,
                last_used_utc: 0,
                flags: 0,
            })
            .collect();

        let res = find_password_parallel(&cands, Duration::from_secs(5), None, |pw| pw == "www.soft98.ir").unwrap();
        assert_eq!(res.password.as_deref(), Some("www.soft98.ir"));
        assert!(!res.timed_out);
    }
}