use crate::core::encoding::to_wide_null;
use crate::core::error::{BzipError, BzipResult};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

const DEFAULT_QUIET_MS: u64 = 350;
const DEFAULT_MAX_WAIT_MS: u64 = 6_000;

/// Coalesces rapid concurrent Windows Explorer verb invocations (one process per selected file)
/// into a single leader batch.
///
/// - Follower processes append their path and return `Ok(None)` immediately (exit with no UI).
/// - The single leader waits until no new paths arrive for `quiet_window`, drains the queue
///   atomically, and returns `Ok(Some(all_paths))`.
pub fn coalesce_explorer_batch(action_key: &str, path: &Path) -> BzipResult<Option<Vec<PathBuf>>> {
    coalesce_with_timing(
        action_key,
        path,
        Duration::from_millis(DEFAULT_QUIET_MS),
        Duration::from_millis(DEFAULT_MAX_WAIT_MS),
    )
}

pub fn coalesce_with_timing(
    action_key: &str,
    path: &Path,
    quiet_window: Duration,
    max_wait: Duration,
) -> BzipResult<Option<Vec<PathBuf>>> {
    let safe_key: String = action_key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();

    let io_name = to_wide_null(&format!("Local\\bzip_batch_{safe_key}_io"));
    let leader_name = to_wide_null(&format!("Local\\bzip_batch_{safe_key}_leader"));
    let queue_path = std::env::temp_dir().join(format!("bzip_batch_{safe_key}.queue"));

    let io_mutex = unsafe { CreateMutexW(None, false, PCWSTR(io_name.as_ptr())) }
        .map_err(|e| BzipError::Vault(format!("CreateMutexW(io): {e}")))?;
    let leader_mutex = unsafe { CreateMutexW(None, false, PCWSTR(leader_name.as_ptr())) }
        .map_err(|e| {
            unsafe { let _ = CloseHandle(io_mutex); }
            BzipError::Vault(format!("CreateMutexW(leader): {e}"))
        })?;

    // 1. Lock queue I/O, append our path, and race for leader election.
    unsafe { WaitForSingleObject(io_mutex, 10_000); }
    let append_res = append_queue_path(&queue_path, path);
    let leader_wait = unsafe { WaitForSingleObject(leader_mutex, 0) };
    let is_leader = leader_wait == WAIT_OBJECT_0 || leader_wait == WAIT_ABANDONED;

    if let Err(e) = append_res {
        unsafe {
            if is_leader { let _ = ReleaseMutex(leader_mutex); }
            let _ = ReleaseMutex(io_mutex);
            let _ = CloseHandle(leader_mutex);
            let _ = CloseHandle(io_mutex);
        }
        return Err(e);
    }

    if !is_leader {
        // Another instance is already collecting this batch; exit cleanly.
        unsafe {
            let _ = ReleaseMutex(io_mutex);
            let _ = CloseHandle(leader_mutex);
            let _ = CloseHandle(io_mutex);
        }
        return Ok(None);
    }

    // 2. We are the single leader: release io_mutex so sibling processes can append their paths.
    let mut last_count = read_queue_lines(&queue_path).len();
    unsafe { let _ = ReleaseMutex(io_mutex); }

    let start = Instant::now();
    let mut quiet_since = Instant::now();
    let poll_step = Duration::from_millis(45);

    loop {
        std::thread::sleep(poll_step);
        unsafe { WaitForSingleObject(io_mutex, 5_000); }

        let cur_count = read_queue_lines(&queue_path).len();
        if cur_count > last_count {
            last_count = cur_count;
            quiet_since = Instant::now();
        }

        let settled = quiet_since.elapsed() >= quiet_window || start.elapsed() >= max_wait;
        if !settled {
            unsafe { let _ = ReleaseMutex(io_mutex); }
            continue;
        }

        // Still holding BOTH io_mutex and leader_mutex: atomic drain + cleanup + handoff.
        let mut paths = dedup_paths(read_queue_lines(&queue_path));
        if paths.is_empty() {
            paths.push(path.to_path_buf());
        }
        let _ = fs::remove_file(&queue_path);
        unsafe {
            let _ = ReleaseMutex(leader_mutex);
            let _ = ReleaseMutex(io_mutex);
            let _ = CloseHandle(leader_mutex);
            let _ = CloseHandle(io_mutex);
        }
        return Ok(Some(paths));
    }
}

fn append_queue_path(queue_path: &Path, item: &Path) -> BzipResult<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(queue_path)?;
    let line = item.to_string_lossy();
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")?;
    file.flush()?;
    Ok(())
}

fn read_queue_lines(queue_path: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(queue_path) else { return Vec::new() };
    text.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

fn dedup_paths(lines: Vec<String>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let key = line.to_lowercase();
        if seen.insert(key) {
            out.push(PathBuf::from(line));
        }
    }
    out
}