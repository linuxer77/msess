//! Disk usage and deletion: what each session owns on disk, how big it is,
//! and removing it (to the system trash by default).
//!
//! What a session owns, beyond its file:
//! - Claude Code: a sibling `<session-id>/` folder (subagent transcripts,
//!   saved tool results). The library's own delete leaves it behind.
//! - Antigravity: the database's `-wal`/`-shm` side files and its
//!   `brain/<id>/` folder.
//! - OpenCode: rows in one shared database. Its size is the session's message
//!   and part data; deleting goes through `opencode session delete`, and the
//!   trash option archives instead (OpenCode's own reversible removal).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use txcript::HarnessId;

use crate::error::{Error, Result};

/// Files and folders that belong to the session stored at `file`. Never
/// follows symlinks out: a linked folder is not claimed.
#[must_use]
pub fn owned_paths(harness: HarnessId, file: &Path) -> Vec<PathBuf> {
    let mut out = vec![file.to_path_buf()];
    let real_dir = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned());
    match harness {
        HarnessId::ClaudeCode => {
            if let (Some(parent), Some(stem)) = (file.parent(), stem.as_deref()) {
                let side = parent.join(stem);
                if real_dir(&side) {
                    out.push(side);
                }
            }
        }
        HarnessId::Antigravity => {
            for ext in ["db-wal", "db-shm"] {
                let side = file.with_extension(ext);
                if side.is_file() {
                    out.push(side);
                }
            }
            // <root>/conversations/<id>.db → <root>/brain/<id>/
            let conversations = file.parent().filter(|p| p.file_name().is_some_and(|n| n == "conversations"));
            if let (Some(root), Some(stem)) = (conversations.and_then(Path::parent), stem.as_deref()) {
                let brain = root.join("brain").join(stem);
                if real_dir(&brain) {
                    out.push(brain);
                }
            }
        }
        _ => {}
    }
    out
}

/// Bytes under `path`, without following symlinks.
#[must_use]
pub fn tree_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if !meta.is_dir() {
        return meta.len();
    }
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| tree_size(&e.path()))
        .sum()
}

/// Bytes a file-backed session occupies.
#[must_use]
pub fn session_size(harness: HarnessId, file: &Path) -> u64 {
    owned_paths(harness, file).iter().map(|p| tree_size(p)).sum()
}

fn opencode_db() -> Option<PathBuf> {
    txcript::harness::opencode::OpenCodeStore::default_db().map(|s| s.db_path)
}

/// Bytes of each OpenCode session's stored messages and parts. Reads only the
/// named sessions' rows (by index), so a few changed sessions stay cheap.
#[must_use]
pub fn opencode_sizes(ids: &[String]) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    let Some(db) = opencode_db().filter(|p| p.is_file()) else { return out };
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        &db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return out;
    };
    let _ = conn.busy_timeout(std::time::Duration::from_secs(2));
    // OpenCode 2.6 keeps sessions in `session_message`/`session_part`; the
    // old `message`/`part` rows of migrated sessions stay on disk too.
    let present = |table: &str| {
        conn.query_row("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1", [table], |_| Ok(()))
            .is_ok()
    };
    let terms: Vec<String> = ["message", "part", "session_message", "session_part"]
        .into_iter()
        .filter(|t| present(t))
        .map(|t| format!("(SELECT COALESCE(SUM(LENGTH(data)), 0) FROM {t} WHERE session_id = ?1)"))
        .collect();
    if terms.is_empty() {
        return out;
    }
    let Ok(mut stmt) = conn.prepare(&format!("SELECT {}", terms.join(" + "))) else {
        return out;
    };
    for id in ids {
        if let Ok(n) = stmt.query_row([id], |r| r.get::<_, i64>(0)) {
            out.insert(id.clone(), u64::try_from(n).unwrap_or(0));
        }
    }
    out
}

/// Remove a file-backed session's paths: to the system trash, or for good.
///
/// # Errors
/// When a path can't be trashed or removed; earlier paths may already be gone.
pub fn remove_paths(paths: &[PathBuf], permanent: bool) -> Result<()> {
    let present: Vec<&PathBuf> = paths.iter().filter(|p| std::fs::symlink_metadata(p).is_ok()).collect();
    if present.is_empty() {
        return Err(Error::NotFound(paths.first().map(|p| p.display().to_string()).unwrap_or_default()));
    }
    if permanent {
        for p in present {
            let meta = std::fs::symlink_metadata(p)?;
            if meta.is_dir() {
                std::fs::remove_dir_all(p)?;
            } else {
                std::fs::remove_file(p)?;
            }
        }
        Ok(())
    } else {
        trash::delete_all(present).map_err(|e| Error::Internal(format!("couldn't move to trash: {e}")))
    }
}

/// Delete an OpenCode session for good with its own CLI (which also removes
/// child sessions), so its database stays consistent.
///
/// # Errors
/// When `opencode` isn't installed or refuses.
pub fn opencode_delete(id: &str) -> Result<()> {
    let bin = crate::agents::find_on_path("opencode").ok_or_else(|| Error::Launch("opencode is not installed".into()))?;
    let out = std::process::Command::new(bin)
        .args(["session", "delete", id])
        .stdin(std::process::Stdio::null())
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr);
        Err(Error::Internal(format!("opencode session delete failed: {}", msg.trim())))
    }
}
